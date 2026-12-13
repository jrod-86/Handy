//! Fork: "Type live into app". While a streaming model decodes, the words it
//! has settled on are typed straight into the focused window, instead of
//! being shown in the overlay and pasted at the end. When the final text is
//! ready, only the tail that differs from what was typed is corrected.
//!
//! Typing happens on one worker thread per recording. It never types while a
//! modifier key is held (Ctrl from Ctrl+Space would turn letters into
//! shortcuts); it waits for the keys to lift instead.

use std::collections::VecDeque;
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::sync::Mutex;
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use log::{debug, warn};
use tauri::AppHandle;

/// A tentative word counts as settled once this many partials in a row
/// agree on it.
pub const STABLE_PARTIALS: usize = 2;

/// How long the final correction waits for held modifiers to lift.
const FINAL_KEY_WAIT: Duration = Duration::from_secs(3);
const POLL: Duration = Duration::from_millis(40);

/* ── pure logic (unit tested) ─────────────────────────────────────────── */

/// The words of `committed + tentative` that are settled: every word the
/// model committed, plus tentative words that the last [`STABLE_PARTIALS`]
/// partials agree on. The newest partial's last word is never taken from
/// the tentative part, because it may still be growing.
#[derive(Default)]
pub struct StableText {
    history: VecDeque<Vec<String>>,
}

impl StableText {
    pub fn push(&mut self, committed: &str, tentative: &str) -> String {
        let full = format!("{committed}{tentative}");
        let words: Vec<String> = full.split_whitespace().map(str::to_string).collect();

        // A committed word is complete only if the tentative part doesn't
        // continue it (committed "hel" + tentative "lo").
        let committed_words = committed.split_whitespace().count();
        let committed_complete = if tentative.is_empty()
            || committed.ends_with(char::is_whitespace)
            || tentative.starts_with(char::is_whitespace)
        {
            committed_words
        } else {
            committed_words.saturating_sub(1)
        };

        self.history.push_back(words);
        while self.history.len() > STABLE_PARTIALS {
            self.history.pop_front();
        }
        let newest = self.history.back().expect("just pushed");

        let mut agreed = if self.history.len() < STABLE_PARTIALS {
            0
        } else {
            let mut n = newest.len();
            for older in self.history.iter() {
                n = n.min(
                    older
                        .iter()
                        .zip(newest.iter())
                        .take_while(|(a, b)| a == b)
                        .count(),
                );
            }
            n
        };
        if agreed == newest.len() {
            agreed = agreed.saturating_sub(1);
        }
        let settled = agreed.max(committed_complete).min(newest.len());
        newest[..settled].join(" ")
    }
}

/// The keystrokes that turn `typed` into `target`: how many characters to
/// delete from the end, then what to type. Keeps the shared prefix.
#[derive(Debug, PartialEq, Eq)]
pub struct Edit {
    pub backspaces: usize,
    pub insert: String,
}

pub fn edit_between(typed: &str, target: &str) -> Edit {
    let common_bytes: usize = typed
        .chars()
        .zip(target.chars())
        .take_while(|(a, b)| a == b)
        .map(|(a, _)| a.len_utf8())
        .sum();
    Edit {
        backspaces: typed[common_bytes..].chars().count(),
        insert: target[common_bytes..].to_string(),
    }
}

/// During streaming only grow the typed text, never shrink it: a partial
/// that drops words (a revision, or post-processing like filler removal
/// seeing more context) waits for the final correction instead of
/// flickering in the user's document.
pub fn streaming_target<'a>(typed: &str, settled: &'a str) -> Option<&'a str> {
    let edit = edit_between(typed, settled);
    if edit.insert.is_empty() {
        return None;
    }
    // Allow small tail corrections (e.g. capitalisation or a fixed word),
    // but not wholesale rewrites.
    if edit.backspaces > 12 {
        return None;
    }
    Some(settled)
}

/// The text a finished take leaves in the document. Each take is typed
/// where the cursor is, right after the previous one, and Parakeet often
/// ends a take without punctuation, so takes ran together ("againSomething").
/// A take therefore ends as a sentence ("." unless it already ends in
/// . ! ? or …; a trailing , or ; becomes ".") followed by one space, so the
/// next take starts cleanly. Empty stays empty.
pub fn finish_take(text: &str) -> String {
    let text = text.trim_end();
    if text.is_empty() {
        return String::new();
    }
    let mut out = text.to_string();
    match out.chars().last() {
        Some('.' | '!' | '?' | '…' | '"' | '\'' | ')' | ']') => {}
        Some(',' | ';' | ':') => {
            out.pop();
            out.push('.');
        }
        _ => out.push('.'),
    }
    out.push(' ');
    out
}

/* ── keyboard ─────────────────────────────────────────────────────────── */

#[cfg(windows)]
pub(crate) fn modifiers_held() -> bool {
    use windows::Win32::UI::Input::KeyboardAndMouse::{
        GetAsyncKeyState, VK_CONTROL, VK_LWIN, VK_MENU, VK_RWIN, VK_SHIFT,
    };
    [VK_CONTROL, VK_SHIFT, VK_MENU, VK_LWIN, VK_RWIN]
        .iter()
        // The high bit is set while the key is down.
        .any(|vk| unsafe { GetAsyncKeyState(vk.0 as i32) } as u16 & 0x8000 != 0)
}

#[cfg(not(windows))]
pub(crate) fn modifiers_held() -> bool {
    false
}

fn apply(app: &AppHandle, typed: &mut String, target: &str) -> Result<(), String> {
    let edit = edit_between(typed, target);
    if edit.backspaces == 0 && edit.insert.is_empty() {
        return Ok(());
    }
    let Edit { backspaces, insert } = edit;
    crate::clipboard::with_enigo(app, move |enigo| {
        use enigo::{Direction, Key, Keyboard};
        for _ in 0..backspaces {
            enigo
                .key(Key::Backspace, Direction::Click)
                .map_err(|e| format!("Failed to send Backspace: {e}"))?;
        }
        if !insert.is_empty() {
            enigo
                .text(&insert)
                .map_err(|e| format!("Failed to type text: {e}"))?;
        }
        Ok(())
    })?;
    *typed = target.to_string();
    Ok(())
}

/* ── per-recording session ────────────────────────────────────────────── */

enum Msg {
    Partial {
        committed: String,
        tentative: String,
    },
    Finish {
        text: String,
        done: Option<Sender<Result<(), String>>>,
    },
}

struct Session {
    tx: Sender<Msg>,
    worker: JoinHandle<()>,
}

static ACTIVE: Mutex<Option<Session>> = Mutex::new(None);

/// Turns a settled raw transcript into the text that would be pasted
/// (custom words, filler removal, normalisation), so the final correction
/// stays small.
pub type Format = Box<dyn Fn(String) -> String + Send>;

/// Starts typing for a new recording. Any earlier session is finished as
/// it stood (its typed text is kept).
pub fn start(app: &AppHandle, format: Format) {
    let (tx, rx) = mpsc::channel();
    let app = app.clone();
    let worker = std::thread::Builder::new()
        .name("live-typing".into())
        .spawn(move || run(app, rx, format));
    let worker = match worker {
        Ok(w) => w,
        Err(e) => {
            warn!("Live typing unavailable: {e}");
            return;
        }
    };
    let previous = ACTIVE
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .replace(Session { tx, worker });
    if let Some(previous) = previous {
        // Drop the sender: the old worker stops without correcting.
        drop(previous.tx);
    }
}

/// A partial from the stream. Cheap; never blocks on typing.
pub fn partial(committed: &str, tentative: &str) {
    if let Some(session) = ACTIVE.lock().unwrap_or_else(|e| e.into_inner()).as_ref() {
        let _ = session.tx.send(Msg::Partial {
            committed: committed.to_string(),
            tentative: tentative.to_string(),
        });
    }
}

pub fn is_active() -> bool {
    ACTIVE.lock().unwrap_or_else(|e| e.into_inner()).is_some()
}

/// Corrects the typed text to `text` and ends the session, waiting until
/// it is done. `None` when no session was typing, so the caller pastes as
/// usual. Never call on the main thread (typing hops to it).
pub fn finish(text: &str) -> Option<Result<(), String>> {
    let session = ACTIVE.lock().unwrap_or_else(|e| e.into_inner()).take()?;
    let (done_tx, done_rx) = mpsc::channel();
    let _ = session.tx.send(Msg::Finish {
        text: text.to_string(),
        done: Some(done_tx),
    });
    let result = done_rx
        .recv()
        .unwrap_or_else(|_| Err("Live typing stopped unexpectedly".to_string()));
    let _ = session.worker.join();
    Some(result)
}

/// Ends the session without waiting, removing what it typed (a cancelled
/// or empty recording). Safe on any thread.
pub fn discard() {
    if let Some(session) = ACTIVE.lock().unwrap_or_else(|e| e.into_inner()).take() {
        let _ = session.tx.send(Msg::Finish {
            text: String::new(),
            done: None,
        });
    }
}

fn run(app: AppHandle, rx: Receiver<Msg>, format: Format) {
    let mut stable = StableText::default();
    let mut typed = String::new();
    let mut pending: Option<String> = None;
    loop {
        let msg = match rx.recv_timeout(POLL) {
            Ok(msg) => Some(msg),
            Err(RecvTimeoutError::Timeout) => None,
            Err(RecvTimeoutError::Disconnected) => return,
        };
        match msg {
            Some(Msg::Partial {
                committed,
                tentative,
            }) => {
                let settled = stable.push(&committed, &tentative);
                if !settled.is_empty() {
                    pending = Some(format(settled));
                }
            }
            Some(Msg::Finish { text, done }) => {
                let deadline = Instant::now() + FINAL_KEY_WAIT;
                while modifiers_held() && Instant::now() < deadline {
                    std::thread::sleep(POLL);
                }
                let result = apply(&app, &mut typed, &text);
                if let Err(e) = &result {
                    warn!("Live typing final correction failed: {e}");
                }
                debug!("Live typing finished ({} chars)", text.chars().count());
                if let Some(done) = done {
                    let _ = done.send(result);
                }
                return;
            }
            None => {}
        }
        if let Some(target) = pending.as_deref() {
            if modifiers_held() {
                continue; // try again once the keys lift
            }
            if let Some(target) = streaming_target(&typed, target) {
                let target = target.to_string();
                if let Err(e) = apply(&app, &mut typed, &target) {
                    warn!("Live typing failed: {e}");
                }
            }
            pending = None;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn edit_keeps_shared_prefix() {
        assert_eq!(
            edit_between("hello wor", "hello world"),
            Edit {
                backspaces: 0,
                insert: "ld".into()
            }
        );
        assert_eq!(
            edit_between("hello word", "hello world"),
            Edit {
                backspaces: 1,
                insert: "ld".into()
            }
        );
        assert_eq!(
            edit_between("um hello", "Hello"),
            Edit {
                backspaces: 8,
                insert: "Hello".into()
            }
        );
        assert_eq!(
            edit_between("same", "same"),
            Edit {
                backspaces: 0,
                insert: String::new()
            }
        );
    }

    #[test]
    fn edit_counts_characters_not_bytes() {
        let e = edit_between("café au", "café olé");
        assert_eq!(e.backspaces, 2);
        assert_eq!(e.insert, "olé");
    }

    #[test]
    fn committed_words_are_settled_at_once() {
        let mut s = StableText::default();
        assert_eq!(s.push("hello world ", "how"), "hello world");
    }

    #[test]
    fn tentative_words_settle_after_agreeing_partials() {
        let mut s = StableText::default();
        assert_eq!(s.push("", "the quick"), "");
        // Second partial agrees on "the quick"; "brown" is the growing tail.
        assert_eq!(s.push("", "the quick brown"), "the quick");
        assert_eq!(s.push("", "the quick brown fox"), "the quick brown");
    }

    #[test]
    fn changed_tentative_words_are_not_settled() {
        let mut s = StableText::default();
        s.push("", "I scream for");
        assert_eq!(s.push("", "ice cream for you"), "");
    }

    #[test]
    fn a_word_split_across_committed_and_tentative_waits() {
        let mut s = StableText::default();
        assert_eq!(s.push("good hel", "lo there"), "good");
    }

    /// Jarrod's takes from 2 Dec 2026: two in a row ran together with no
    /// full stop or space ("Okay, so testing againSomething I noticed").
    #[test]
    fn consecutive_takes_become_separate_sentences() {
        let first = finish_take("Okay, so testing again");
        let second = finish_take(
            "Something I noticed is sometimes it's not putting a full stop at the end of your sentence",
        );
        assert_eq!(
            format!("{first}{second}"),
            "Okay, so testing again. Something I noticed is sometimes it's not \
             putting a full stop at the end of your sentence. "
        );
    }

    #[test]
    fn finish_take_keeps_existing_punctuation() {
        assert_eq!(finish_take("Seems to be working."), "Seems to be working. ");
        assert_eq!(finish_take("Is it on?"), "Is it on? ");
        assert_eq!(finish_take("Wow!  "), "Wow! ");
        assert_eq!(finish_take("then the shop,"), "then the shop. ");
        assert_eq!(finish_take("   "), "");
    }

    #[test]
    fn final_correction_only_adds_the_ending() {
        // Typed live: "Seems to be working"; final adds ". " only.
        let e = edit_between("Seems to be working", &finish_take("Seems to be working"));
        assert_eq!(e.backspaces, 0);
        assert_eq!(e.insert, ". ");
    }

    #[test]
    fn streaming_only_grows_or_makes_small_fixes() {
        assert_eq!(
            streaming_target("hello", "hello world"),
            Some("hello world")
        );
        assert_eq!(streaming_target("hello world", "hello"), None);
        assert_eq!(streaming_target("hello world", "hello world"), None);
        assert_eq!(
            streaming_target("Hello word", "Hello world again"),
            Some("Hello world again")
        );
        assert_eq!(
            streaming_target(
                "um so this is a long sentence",
                "So this is a long sentence now"
            ),
            None
        );
    }
}
