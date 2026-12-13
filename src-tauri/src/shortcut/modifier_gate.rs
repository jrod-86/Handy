//! Fork: makes a modifier-only hotkey (such as Right Ctrl on its own) fire
//! only on a deliberate press.
//!
//! handy-keys reports a modifier-only hotkey the instant the modifier goes
//! down, so using that modifier in an ordinary shortcut (Right Ctrl+C, +Z,
//! +Backspace...) or a key event injected by another program toggled
//! dictation on as if it were a tap. The gate holds the press back and
//! decides once it knows more:
//!
//! - a tap (released before the hold threshold, no other key in between)
//!   is passed on as a press and release;
//! - a hold (still down at the threshold, no other key yet) is passed on
//!   as a press then, and its release later, so push-to-talk still works;
//! - a press that another key joins before the threshold, an injected
//!   press, or a press right after the previous release (a bounce) is
//!   dropped.

use std::time::{Duration, Instant};

/// How long a modifier must be held before it counts as a hold.
pub const HOLD_AFTER: Duration = Duration::from_millis(300);
/// A press this soon after the hotkey's last release is treated as a bounce.
pub const BOUNCE: Duration = Duration::from_millis(600);

/// What the gate passes on to the shortcut handler.
#[derive(Debug, PartialEq, Eq, Clone, Copy)]
pub enum GateEvent {
    Press,
    Release,
}

#[derive(Default)]
pub struct ModifierGate {
    /// When the pending press went down, and the other-key count then.
    pending: Option<(Instant, u64)>,
    /// The press was already passed on as a hold.
    held: bool,
    last_release: Option<Instant>,
}

impl ModifierGate {
    /// The modifier went down. `other_keys` counts every non-modifier key
    /// pressed so far; `injected` says another program sent this press.
    pub fn press(&mut self, now: Instant, other_keys: u64, injected: bool) -> Vec<GateEvent> {
        if injected {
            return vec![];
        }
        if self
            .last_release
            .is_some_and(|t| now.duration_since(t) < BOUNCE)
        {
            return vec![];
        }
        self.pending = Some((now, other_keys));
        self.held = false;
        vec![]
    }

    /// Called regularly while the modifier may be down.
    pub fn tick(&mut self, now: Instant, other_keys: u64) -> Vec<GateEvent> {
        match self.pending {
            Some((at, seen)) if !self.held => {
                if other_keys != seen {
                    // Another key joined: part of a shortcut, not a hold.
                    self.pending = None;
                    vec![]
                } else if now.duration_since(at) >= HOLD_AFTER {
                    self.held = true;
                    vec![GateEvent::Press]
                } else {
                    vec![]
                }
            }
            _ => vec![],
        }
    }

    /// The modifier came up.
    pub fn release(&mut self, now: Instant, other_keys: u64) -> Vec<GateEvent> {
        let Some((_, seen)) = self.pending.take() else {
            return vec![];
        };
        self.last_release = Some(now);
        if self.held {
            self.held = false;
            vec![GateEvent::Release]
        } else if other_keys == seen {
            vec![GateEvent::Press, GateEvent::Release]
        } else {
            vec![]
        }
    }
}

/* ── Windows: count other keys and spot injected presses ─────────────── */

#[cfg(windows)]
mod hook {
    use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
    use std::sync::Once;
    use windows::Win32::Foundation::{LPARAM, LRESULT, WPARAM};
    use windows::Win32::UI::Input::KeyboardAndMouse::{
        VK_CONTROL, VK_LCONTROL, VK_LMENU, VK_LSHIFT, VK_LWIN, VK_MENU, VK_RCONTROL, VK_RMENU,
        VK_RSHIFT, VK_RWIN, VK_SHIFT,
    };
    use windows::Win32::UI::WindowsAndMessaging::{
        CallNextHookEx, GetMessageW, SetWindowsHookExW, KBDLLHOOKSTRUCT, LLKHF_INJECTED, MSG,
        WH_KEYBOARD_LL, WM_KEYDOWN, WM_SYSKEYDOWN,
    };

    pub static OTHER_KEYS: AtomicU64 = AtomicU64::new(0);
    pub static LAST_MODIFIER_INJECTED: AtomicBool = AtomicBool::new(false);
    static START: Once = Once::new();

    const MODIFIERS: [u16; 11] = [
        VK_CONTROL.0,
        VK_LCONTROL.0,
        VK_RCONTROL.0,
        VK_SHIFT.0,
        VK_LSHIFT.0,
        VK_RSHIFT.0,
        VK_MENU.0,
        VK_LMENU.0,
        VK_RMENU.0,
        VK_LWIN.0,
        VK_RWIN.0,
    ];

    unsafe extern "system" fn proc(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
        if code >= 0 && matches!(wparam.0 as u32, WM_KEYDOWN | WM_SYSKEYDOWN) {
            let kb = &*(lparam.0 as *const KBDLLHOOKSTRUCT);
            let injected = (kb.flags.0 & LLKHF_INJECTED.0) != 0;
            if MODIFIERS.contains(&(kb.vkCode as u16)) {
                LAST_MODIFIER_INJECTED.store(injected, Ordering::SeqCst);
            } else if !injected {
                OTHER_KEYS.fetch_add(1, Ordering::SeqCst);
            }
        }
        CallNextHookEx(None, code, wparam, lparam)
    }

    /// Installs the observing hook once. It never blocks or changes a key.
    /// Installed after handy-keys' hook, so it sees each key first.
    pub fn start() {
        START.call_once(|| {
            std::thread::Builder::new()
                .name("modifier-gate-hook".into())
                .spawn(|| unsafe {
                    if SetWindowsHookExW(WH_KEYBOARD_LL, Some(proc), None, 0).is_err() {
                        log::warn!("Modifier gate: keyboard hook unavailable");
                        return;
                    }
                    let mut msg = MSG::default();
                    while GetMessageW(&mut msg, None, 0, 0).as_bool() {}
                })
                .ok();
        });
    }
}

/// Starts watching the keyboard (Windows). Elsewhere a no-op.
pub fn start_watching() {
    #[cfg(windows)]
    hook::start();
}

/// Non-modifier keys pressed by the user so far.
pub fn other_keys() -> u64 {
    #[cfg(windows)]
    return hook::OTHER_KEYS.load(std::sync::atomic::Ordering::SeqCst);
    #[cfg(not(windows))]
    0
}

/// Whether the most recent modifier press was sent by a program.
pub fn last_modifier_injected() -> bool {
    #[cfg(windows)]
    return hook::LAST_MODIFIER_INJECTED.load(std::sync::atomic::Ordering::SeqCst);
    #[cfg(not(windows))]
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ms(base: Instant, n: u64) -> Instant {
        base + Duration::from_millis(n)
    }

    #[test]
    fn a_clean_tap_passes_as_press_and_release() {
        let t = Instant::now();
        let mut g = ModifierGate::default();
        assert!(g.press(t, 5, false).is_empty());
        assert!(g.tick(ms(t, 40), 5).is_empty());
        assert_eq!(
            g.release(ms(t, 70), 5),
            vec![GateEvent::Press, GateEvent::Release]
        );
    }

    #[test]
    fn ctrl_used_in_a_shortcut_is_ignored() {
        // Right Ctrl down, C pressed, Right Ctrl up: Ctrl+C, not a toggle.
        let t = Instant::now();
        let mut g = ModifierGate::default();
        g.press(t, 5, false);
        assert!(g.tick(ms(t, 50), 6).is_empty());
        assert!(g.release(ms(t, 90), 6).is_empty());
    }

    #[test]
    fn a_key_pressed_before_release_without_a_tick_is_still_ignored() {
        let t = Instant::now();
        let mut g = ModifierGate::default();
        g.press(t, 5, false);
        assert!(g.release(ms(t, 60), 7).is_empty());
    }

    #[test]
    fn an_injected_press_is_ignored() {
        let t = Instant::now();
        let mut g = ModifierGate::default();
        assert!(g.press(t, 5, true).is_empty());
        assert!(g.tick(ms(t, 400), 5).is_empty());
        assert!(g.release(ms(t, 450), 5).is_empty());
    }

    #[test]
    fn a_hold_starts_at_the_threshold_and_ends_on_release() {
        let t = Instant::now();
        let mut g = ModifierGate::default();
        g.press(t, 5, false);
        assert!(g.tick(ms(t, 200), 5).is_empty());
        assert_eq!(g.tick(ms(t, 300), 5), vec![GateEvent::Press]);
        assert!(g.tick(ms(t, 800), 9).is_empty()); // typing while held is fine
        assert_eq!(g.release(ms(t, 2000), 9), vec![GateEvent::Release]);
    }

    #[test]
    fn a_bounce_right_after_release_is_ignored() {
        let t = Instant::now();
        let mut g = ModifierGate::default();
        g.press(t, 5, false);
        g.release(ms(t, 60), 5);
        // A second press 200 ms later: a bounce, not a new tap.
        assert!(g.press(ms(t, 260), 5, false).is_empty());
        assert!(g.release(ms(t, 300), 5).is_empty());
        // A deliberate tap a second later works again.
        g.press(ms(t, 1300), 5, false);
        assert_eq!(
            g.release(ms(t, 1360), 5),
            vec![GateEvent::Press, GateEvent::Release]
        );
    }
}
