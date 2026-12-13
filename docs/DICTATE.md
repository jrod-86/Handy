# Dictate — master index

Last updated: 13 December 2026

## 1. What Dictate is

Dictate is Jarrod's own fork of **Handy** (https://github.com/cjpais/Handy, MIT), the free, offline, open-source dictation app. It is used instead of Wispr Flow, which is closed source, so it can be changed freely: live typing into any text box, the noise handling tuned in the Oboard keyboard, a custom look, and a better dictation box. Wispr Flow is still installed and untouched.

Everything runs locally. Speech is turned into text by **Parakeet Unified (English, 0.6B, Q8)** on this PC; nothing is sent to the cloud.

## 2. This folder (`C:\AI\tools\Dictate`)

| Path | What it is |
|---|---|
| `MASTER_INDEX.md` | This file |
| `build-and-install.ps1` | One command to rebuild the fork and install it over Dictate, keeping settings (see §4) |
| `tauri.fork.override.json` | Build override: no code signing, no updater files (both need the upstream author's keys) |
| `Handy\` | The fork's source code (git). `origin` = github.com/jrod-86/Handy, `upstream` = github.com/cjpais/Handy |
| `backup\` | Settings backups taken before each install (`settings_store-*.json`) and a full copy of the app data folder from before the switch (`com.pais.handy-20261202-1603`) |
| `logs\` | Build and test logs from 2 Dec 2026 |

(No `installers\` folder: the official Handy was installed with winget and has since been replaced by the fork's own installer, built into `Handy\src-tauri\target\release\bundle\nsis\`.)

## 3. Where things live on the PC

| What | Where |
|---|---|
| Installed app | `C:\Users\jrodb\AppData\Local\Handy\handy.exe` (the fork; Windows still lists it as "Handy") |
| Desktop shortcut | `C:\Users\jrodb\OneDrive\Desktop\Dictate.lnk` |
| Settings (auto-saved) | `%APPDATA%\com.pais.handy\settings_store.json` |
| Downloaded speech models | `%APPDATA%\com.pais.handy\models\` |
| Dictation history + recordings | `%APPDATA%\com.pais.handy\history.db`, `...\recordings\` |
| App log | `%LOCALAPPDATA%\com.pais.handy\logs\handy.log` |

Every setting saves the moment it is changed; there is no Save button.

## 4. GitHub and rebuilding

- Fork: https://github.com/jrod-86/Handy. **`main` is the full Dictate version** (what is installed).
- Feature branches, kept for history (each builds on the one before):
  - `oboard-vad`: noise-robust speech detection setting
  - `live-typing`: type live into the app, plus the full-stop/space fix
  - `theme-colour`: theme colour picker
  - `overlay-behaviour`: draggable, lingering dictation box with animations; 20 colours; light/dark moved to Appearance
  - `noise-cleaner`: GTCRN "Reduce Background Noise" toggle; Hardware Acceleration moved to Transcription; README section (= `main` = `dictate`)
  - `gtcrn-cleaner`: the original stand-alone GTCRN work
- Nothing has been sent to the upstream Handy project.

**Pull in a new upstream Handy release and rebuild:**

```powershell
cd C:\AI\tools\Dictate\Handy
git fetch upstream
git merge upstream/main        # fix any conflicts, then commit
bun install
& "C:\AI\tools\Dictate\build-and-install.ps1"
git push origin main
```

`build-and-install.ps1` builds the installer (`bun run tauri build --bundles nsis --config ..\tauri.fork.override.json`, about 11 min), backs up the settings to `backup\`, closes Dictate, installs silently with `/S /NS` (`/NS` = don't add a "Handy" desktop shortcut) and reopens Dictate.

Build tools on this PC: Rust 1.96, Bun 1.4.5, Visual Studio 2022 C++, CMake, Ninja, Vulkan SDK 1.4.363 (Bun and Vulkan SDK installed with winget on 2 Dec 2026).

## 5. Features and where to find them

| Feature | Where in Settings | Notes |
|---|---|---|
| **Type live into app** | Advanced › Output › "Type Live Into App" (on) | Words type into whichever box you clicked as you speak. Typing pauses while Ctrl/Shift/Alt/Win is held. At the end only the differing tail is corrected. |
| **Full-stop fix** | automatic with live typing | Each take ends with a full stop (unless it already ends in . ! ?) and one space, so takes don't run together. |
| **Start/stop sounds** | General › Sound › Audio Feedback, sound theme, volume | On. Start and stop are different sounds (Marimba; Pop or custom also available). |
| **Appearance** | General › Appearance | Application Theme: System / Light / Dark. Theme Colour: 20 swatches (original pink, rose, red, orange, amber, yellow, lime, green, emerald, teal, cyan, sky, blue, indigo, violet, purple, fuchsia, gold, brown, slate) plus a custom picker. Buttons use a darker shade so white text stays readable (WCAG 4.5:1). Colours the app and the dictation box. Current: green. |
| **Dictation box** | General › Appearance | Animation: Bars, Wave line, Pulsing dot, Ripple rings, Glow line. Drag the box anywhere on either monitor; the position is remembered and the box never takes focus. "Stay Visible After Use" 5–60 s (default 15; dragging or dictating restarts it). "Keep Dictation Box Visible" switch. "Reset position" button. Overlay style "None" (Advanced) still hides it completely. |
| **Noise-robust speech detection** | Advanced › Transcription (on) | Oboard tuning: Silero threshold **0.5** and **250 ms** speech onset. Handy's defaults (switch off): 0.3 and 60 ms. |
| **Reduce Background Noise** | Advanced › Transcription (**off**) | GTCRN cleaner, 60% cleaned + 40% original (Oboard's tested blend). The model only loads when switched on. When on, the final text comes from the cleaned audio. |
| **Hardware Acceleration** | Advanced › Transcription | Auto / NVIDIA RTX A4500 / NVIDIA GeForce RTX 3090 / CPU. **CPU chosen** to keep VRAM free. Measured: CPU (Xeon W-2155) 0.7–0.8 s after stopping for a 5–7 s take (about 7–9× real time); A4500 0.06 s for a 5 s take (about 79×). On a GPU the model uses about 0.7 GB of weights, around 0.8–1 GB in total. Picking a GPU pins it by PCI address (A4500 = `0000:17:00.0`, 3090 = `0000:65:00.0`). |
| **Unload model** | Advanced › Unload Model | 5 minutes idle, then the model's memory is freed; the next take reloads it in about a second. |
| **Update checks** | Advanced › (update checks) **off** | The official updater would replace the fork with upstream Handy. Update by merging upstream instead (§4). |

Hotkey: **Ctrl** tapped once to start and again to stop (toggle). Ctrl+Shift+Space = transcribe with AI post-processing (not set up). Esc = cancel (removes what was live-typed in that take).

## 6. Gotchas

- **Don't use "Uninstall Handy" in Windows Settings.** That entry is now the fork, so it would remove Dictate.
- The installer is **unsigned**, so Windows SmartScreen may warn if it is run by hand.
- The official updater is off on purpose (see §5).
- Live typing goes to wherever the cursor is. Clicking somewhere else mid-take sends the rest there.
- When the hotkey is held (push-to-talk), live words wait until Ctrl is released, by design.
- Windows still calls the app "Handy" (Start menu, Apps list, app data folder `com.pais.handy`). Only the desktop shortcut is called Dictate.

## 7. Where the noise work came from (Oboard)

Oboard / Open Keyboard: `C:\AI\tools\open-keyboard\open-keyboard`, GitHub `jrod-86/open-keyboard` (Android, Kotlin, sherpa-onnx).

- `app/src/main/java/helium314/keyboard/voice/VoiceEngine.kt`: Silero settings and the GTCRN 60/40 blend (`CLEAN_SHARE = 0.6`)
- `app/src/main/java/helium314/keyboard/voice/VoiceInputController.kt`: Silero cutting sentences
- Commits: `d56314d` (11 Nov 2026, noise reduction + GTCRN) and `773b2aa` (15 Nov 2026, Silero cuts sentences, 60/40 blend; truck noise at 5 dB went from 10.3% to 5.5% wrong words)
- In the fork: `src-tauri/src/audio_toolkit/denoise.rs` (a Rust port of sherpa-onnx's GTCRN STFT and cache handling), `src-tauri/src/managers/audio.rs` and `audio_toolkit/vad/mod.rs` (VAD values)

## 8. Parked ideas

- A small local language model (e.g. Qwen 2.5 3B / Llama 3.2 3B via Ollama) for punctuation tidy-up, on the Ctrl+Shift+Space hotkey or always. On hold while testing.
- Rename the app itself to "Dictate" (needs care to keep `com.pais.handy` and the install folder).
- A hands-free mode that splits sentences at 0.8 s pauses (Oboard's continuous dictation).

## 9. Changelog — 2 December 2026

- Installed official Handy 0.10.2 (winget), checked GPUs (RTX A4500 + RTX 3090), forked to jrod-86/Handy and cloned here.
- Studied Oboard's noise handling and compared it with Handy's.
- Installed Bun and the Vulkan SDK; first build from source (8 min) launched fine.
- Added noise-robust speech detection; pinned transcription to the A4500.
- Built the release version; uninstalled official Handy; installed the fork with the "Dictate" desktop shortcut; update checks off.
- Downloaded Parakeet Unified; confirmed it loads on the A4500.
- Built the GTCRN noise cleaner (parked, off).
- Added live typing into the focused app; installed.
- Fixed takes running together without a full stop or space; added the theme colour picker; installed.
- Dictation box: drag and remember, linger timer, keep visible, five animations; installed.
- 20 theme colours, light/dark beside them in General › Appearance; installed.
- Switched transcription to CPU after comparing timings; Hardware Acceleration moved to Advanced › Transcription; Reduce Background Noise toggle added (off).
- Removed the duplicate "Handy" desktop shortcut.
- Pushed everything to GitHub; fork `main` = Dictate; README describes the fork.

## Changelog — 3 December 2026

- **Settings appeared to reset after a PC restart** (hotkey, audio feedback, box position). The saved file was fine. Dictate starts at sign-in (Run key "Handy"), and at that moment Windows briefly refused to let it read its files; the settings library silently ignores a failed read, so the app ran on defaults. Fixed: an unreadable settings file is retried for up to 10 s, is never overwritten with defaults, and every change is written to disk immediately. Tested by locking the file during startup: it loaded on the 8th retry with all settings intact and the file unchanged. Added tests for older/partial settings files and a full round-trip.

## Changelog — 13 December 2026

- **Dictation seemed to switch itself back on.** The logs showed every start came from a Right Ctrl press. Cause: with a Ctrl-only hotkey, the app reacted as soon as Right Ctrl went down, so using Right Ctrl in a shortcut (Ctrl+C, Ctrl+Z, Ctrl+Backspace) or a Ctrl sent by another program toggled dictation. Fixed with a modifier gate (src-tauri/src/shortcut/modifier_gate.rs): only a clean tap toggles; holding still works as push-to-talk after 0.3 s; Ctrl used in a shortcut, injected Ctrl presses and a press within 0.6 s of the last release are ignored. 6 new tests. Note: the app log only keeps roughly the last 15 minutes.
- **Auto-stop after silence.** Dictation now turns itself off, exactly like a Right Ctrl tap, when speech detection has heard nothing for 20 s (General › Auto-Stop After Silence, on; slider 5–120 s). Background noise doesn't count as speech, and it never stops while the hotkey is held. Code: src-tauri/src/auto_stop.rs. 3 new tests.
- **Regression, fixed the same day:** the gate also ignored Ctrl presses marked as injected, but on this PC every real Right Ctrl press arrives marked as injected (probably keyboard/remapping software), so the hotkey stopped working. That filter was removed; the clean-tap and bounce checks stay. Confirmed working from the log.
