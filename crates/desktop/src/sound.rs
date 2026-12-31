//! Optional key click sound (KBoard port K3: `keyboard.key_sounds`, off by
//! default).
//!
//! The click is a short project-generated WAV (`data/sounds/click.wav`, CC0).
//! Playback uses the first available session player (`canberra-gtk-play`,
//! `paplay`, `pw-play`, `aplay`, `afplay` on macOS). When none is installed or
//! the file is not found, nothing is played; the keyboard never fails because
//! of sound.

#[cfg(not(target_os = "windows"))]
use std::path::PathBuf;
#[cfg(not(target_os = "windows"))]
use std::process::{Command, Stdio};
#[cfg(not(target_os = "windows"))]
use std::sync::OnceLock;

#[cfg(not(target_os = "windows"))]
type Player = (&'static str, &'static [&'static str]);

#[cfg(not(target_os = "windows"))]
fn which(program: &str) -> bool {
    std::env::var_os("PATH")
        .is_some_and(|paths| std::env::split_paths(&paths).any(|dir| dir.join(program).is_file()))
}

#[cfg(not(target_os = "windows"))]
fn player() -> Option<Player> {
    static PLAYER: OnceLock<Option<Player>> = OnceLock::new();
    *PLAYER.get_or_init(|| {
        if which("canberra-gtk-play") {
            Some(("canberra-gtk-play", &["-f"]))
        } else if which("paplay") {
            Some(("paplay", &[]))
        } else if which("pw-play") {
            Some(("pw-play", &[]))
        } else if which("aplay") {
            Some(("aplay", &["-q"]))
        } else if which("afplay") {
            Some(("afplay", &[]))
        } else {
            None
        }
    })
}

/// Resolved click sound, cached after the first lookup so a key click never
/// touches the filesystem.
#[cfg(not(target_os = "windows"))]
fn sound_path() -> Option<&'static PathBuf> {
    static PATH: OnceLock<Option<PathBuf>> = OnceLock::new();
    PATH.get_or_init(resolve_sound_path).as_ref()
}

/// First existing click sound: `$KIBO_DATA_DIR`, the XDG data directories,
/// then `data/sounds/click.wav` next to the binary or the working directory.
#[cfg(not(target_os = "windows"))]
fn resolve_sound_path() -> Option<PathBuf> {
    let mut candidates = Vec::new();
    if let Some(dir) = std::env::var_os("KIBO_DATA_DIR").filter(|value| !value.is_empty()) {
        candidates.push(PathBuf::from(dir).join("sounds/click.wav"));
    }
    if let Some(data) = std::env::var_os("XDG_DATA_HOME").filter(|value| !value.is_empty()) {
        candidates.push(PathBuf::from(data).join("kibo/data/sounds/click.wav"));
    }
    let home = std::env::var_os("HOME").filter(|value| !value.is_empty());
    #[cfg(target_os = "windows")]
    let home = home.or_else(|| std::env::var_os("USERPROFILE").filter(|value| !value.is_empty()));
    if let Some(home) = home {
        candidates.push(PathBuf::from(home).join(".local/share/kibo/data/sounds/click.wav"));
    }
    candidates.push(PathBuf::from("/usr/share/kibo/data/sounds/click.wav"));
    candidates.push(PathBuf::from("/usr/local/share/kibo/data/sounds/click.wav"));
    if let Ok(exe) = std::env::current_exe()
        && let Some(dir) = exe.parent()
    {
        candidates.push(dir.join("data/sounds/click.wav"));
        candidates.push(dir.join("../share/kibo/data/sounds/click.wav"));
    }
    candidates.push(PathBuf::from("data/sounds/click.wav"));
    candidates.into_iter().find(|path| path.is_file())
}

/// Resolve the sound file and the player once when the keyboard starts.
pub(crate) fn warm_up() {
    #[cfg(not(target_os = "windows"))]
    {
        let _ = sound_path();
        let _ = player();
    }
}

/// Windows playback through winmm `PlaySoundW` with the click WAV embedded in
/// the executable: no external player is installed on a stock Windows system,
/// so the session-player lookup above never found anything there. `SND_ASYNC`
/// returns at once and the sound never blocks the GTK loop.
#[cfg(target_os = "windows")]
mod windows_click {
    use windows_sys::Win32::Media::Audio::{PlaySoundW, SND_ASYNC, SND_MEMORY, SND_NODEFAULT};

    static CLICK: &[u8] = include_bytes!("../../../data/sounds/click.wav");

    pub(super) fn play() {
        if CLICK.len() < 44 {
            return;
        }
        // SAFETY: `PlaySoundW` with `SND_MEMORY` reads the RIFF image at the
        // pointer until it returns; the static bytes stay alive forever and
        // `SND_ASYNC` makes the call return immediately.
        unsafe {
            PlaySoundW(
                CLICK.as_ptr().cast::<u16>(),
                std::ptr::null_mut(),
                SND_MEMORY | SND_ASYNC | SND_NODEFAULT,
            );
        }
    }
}

/// Play one click when the caller has `keyboard.key_sounds` enabled. On
/// Windows the embedded WAV plays through winmm; elsewhere it spawns the
/// first available session player with silent stdio and reaps it on a helper
/// thread, so the GTK loop never waits for the sound.
pub(crate) fn play_click() {
    #[cfg(target_os = "windows")]
    windows_click::play();
    #[cfg(not(target_os = "windows"))]
    play_click_external();
}

#[cfg(not(target_os = "windows"))]
fn play_click_external() {
    let Some((program, prefix)) = player() else {
        return;
    };
    let Some(path) = sound_path() else {
        return;
    };
    let mut command = Command::new(program);
    command
        .args(prefix)
        .arg(path)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    if let Ok(mut child) = command.spawn() {
        std::thread::spawn(move || {
            let _ = child.wait();
        });
    }
}
