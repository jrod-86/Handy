//! Fork: turn dictation off by itself after a stretch with no speech.
//!
//! The capture VAD (Silero, with the noise-robust profile when that is on)
//! passes on only speech frames, so `speech_heard` is called for speech and
//! not for background noise. A watcher started with each recording stops it,
//! exactly like a tap of the hotkey, once nothing was said for
//! `auto_stop_silence_secs`.

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::OnceLock;
use std::time::{Duration, Instant};

use log::info;
use tauri::AppHandle;

/// Milliseconds since `EPOCH` at the last speech frame, or 0 for none yet.
static LAST_SPEECH_MS: AtomicU64 = AtomicU64::new(0);
static EPOCH: OnceLock<Instant> = OnceLock::new();

fn epoch() -> Instant {
    *EPOCH.get_or_init(Instant::now)
}

/// Called for every frame the VAD kept as speech.
pub fn speech_heard() {
    let ms = epoch().elapsed().as_millis() as u64;
    LAST_SPEECH_MS.store(ms.max(1), Ordering::Relaxed);
}

fn last_speech() -> Option<Instant> {
    match LAST_SPEECH_MS.load(Ordering::Relaxed) {
        0 => None,
        ms => Some(epoch() + Duration::from_millis(ms)),
    }
}

/// Whether a recording that began at `started` should stop at `now`: no
/// speech since `started` (or since the last speech) for `limit`.
pub fn should_stop(
    now: Instant,
    started: Instant,
    last_speech: Option<Instant>,
    limit: Duration,
) -> bool {
    let since = match last_speech {
        Some(t) if t > started => t,
        _ => started,
    };
    now.saturating_duration_since(since) >= limit
}

/// Watches one recording. `still_this_recording` says whether the session
/// it was started for is still recording; `stop` ends it like a hotkey tap.
pub fn watch(
    app: AppHandle,
    still_this_recording: impl Fn() -> bool + Send + 'static,
    stop: impl FnOnce() + Send + 'static,
) {
    let started = Instant::now();
    std::thread::Builder::new()
        .name("auto-stop".into())
        .spawn(move || loop {
            std::thread::sleep(Duration::from_millis(500));
            if !still_this_recording() {
                return;
            }
            let settings = crate::settings::get_settings(&app);
            if !settings.auto_stop_enabled {
                continue;
            }
            let limit = Duration::from_secs(settings.auto_stop_silence_secs.clamp(5, 120) as u64);
            // Hold-to-talk: the key is still down, so the user decides.
            if crate::live_typing::modifiers_held() {
                continue;
            }
            if should_stop(Instant::now(), started, last_speech(), limit) {
                info!("No speech for {}s; stopping dictation", limit.as_secs());
                stop();
                return;
            }
        })
        .ok();
}

#[cfg(test)]
mod tests {
    use super::*;

    const LIMIT: Duration = Duration::from_secs(20);

    fn at(base: Instant, secs: u64) -> Instant {
        base + Duration::from_secs(secs)
    }

    #[test]
    fn stops_after_twenty_seconds_without_speech() {
        let t = Instant::now();
        assert!(!should_stop(at(t, 19), t, None, LIMIT));
        assert!(should_stop(at(t, 20), t, None, LIMIT));
    }

    #[test]
    fn speech_restarts_the_count() {
        let t = Instant::now();
        let spoke = Some(at(t, 15));
        assert!(!should_stop(at(t, 30), t, spoke, LIMIT));
        assert!(should_stop(at(t, 35), t, spoke, LIMIT));
    }

    #[test]
    fn speech_from_an_earlier_recording_does_not_count() {
        let t = Instant::now();
        let earlier = Some(t - Duration::from_secs(5));
        assert!(!should_stop(at(t, 10), t, earlier, LIMIT));
        assert!(should_stop(at(t, 20), t, earlier, LIMIT));
    }
}
