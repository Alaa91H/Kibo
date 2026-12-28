# Design Decisions

Short records of the decisions that shape Kibo. Each entry states the context, the decision and its consequences.

## 1. GTK4 and native window hints

**Context.** Kibo needs a floating, focus-free window with full Arabic shaping and RTL support on both wlroots Wayland and X11.

**Decision.** Use GTK4 with plain CSS, `gtk4-layer-shell` on wlroots Wayland and `gdk4-x11` with `x11rb` hints on X11.

**Consequences.** Wayland uses the `top` layer with `keyboard_mode=none`, `exclusive_zone=0` and bottom/left anchors. X11 sets `WM_HINTS.input=False`, removes `WM_TAKE_FOCUS`, marks the window utility/above and restores focus after first map. GNOME/KDE Wayland lack layer-shell and are reported as unsupported for full operation.

## 2. Runtime backend selection and no privileged input

**Context.** Desktops differ in available protocols, and Kibo must not require root or kernel interfaces.

**Decision.** Select injection from the real session type and protocol probes: one persistent `zwp_virtual_keyboard_v1` connection on wlroots Wayland, XTest on X11. Never use `uinput`, `ydotool`, udev rules or root.

**Consequences.** Injection runs as a normal user. Missing capabilities are reported by `doctor` as `partial` or `unsupported` with a reason. A background worker sends actions and can be cancelled on hide or quit.

## 3. Logical text and layout keys

**Context.** Raw Arabic layout keysyms can produce presentation forms, while characters outside the active layout are not reachable with layout key codes alone.

**Decision.** Decompose Arabic lam-alef forms, separate text from key events, remap up to 100 distinct characters on Wayland or one spare keycode on X11, and send complex emoji through clipboard paste with clipboard restoration.

**Consequences.** Focused applications receive logical Unicode text; direct key events still handle shortcuts and control keys.

## 4. GPL-3.0-only

**Context.** Kibo is a desktop application that uses and shares data and behavior from GPL-3.0 projects.

**Decision.** License the workspace and crates under GPL-3.0-only and record third-party data and notices in `THIRD_PARTY_NOTICES.md` and the `SOURCES.md` files.

**Consequences.** Redistributions and derivatives remain free software under the same license. Dependencies are MIT, Apache-2.0 or LGPL-compatible; `deny.toml` documents the cargo-deny policy.

## 5. Lenient, atomic configuration

**Context.** Users edit `config.json` by hand, and one mistyped field must not break unrelated settings.

**Decision.** Validate each field independently, fall back to the default for rejected values, report rejected field names in the status line and stderr, preserve unknown top-level fields, save atomically and refuse to overwrite a corrupt file.

**Consequences.** Manual edits survive live changes. Settings windows and `kibo set` share the same validation path.

## 6. Privacy boundary

**Context.** A virtual keyboard sees everything typed, so storage must stay minimal and local.

**Decision.** Do not log keystrokes or translations. Store only accepted-word usage counts, the personal dictionary and encrypted clipboard history, all under `$XDG_DATA_HOME/kibo/` with owner-only permissions.

**Consequences.** Suggestions use Kibo key presses only, never the target application. Clipboard history can be paused, persisted, expired or cleared, and password-marked clipboard offers are skipped.

## 7. Encrypted clipboard store

**Context.** Persistent clipboard history can contain sensitive text.

**Decision.** Encrypt `clipboard.json` at rest with ChaCha20-Poly1305 using a random 256-bit key stored in `clipboard.key` (0600). Pinned entries persist; unpinned entries live in memory for one hour unless persistence is enabled. Legacy plaintext stores are rewritten encrypted.

**Consequences.** Stored text is not readable in plaintext. Protection depends on the user account's filesystem permissions rather than a system keyring.

## 8. Clipboard usability

**Context.** A hidden clipboard page must stay discoverable and safe to paste from.

**Decision.** Detect text, links, OTP codes, emails and phones; show a 20-second quick-paste chip; type short entries key by key and paste long entries through the clipboard with restoration; provide a focusable manager with paging, multi-select delete, pause and local-only reminder.

**Consequences.** OTPs and links are easy to reach while raw clipboard content stays under explicit user action. Thumbnails and in-keyboard GIF browsing are not provided.

## 9. Online-only translation with explicit consent

**Context.** Bundling translation models adds size, licensing and privacy concerns.

**Decision.** Use free keyless online providers only, with no local engine or model downloads. Require persistent config consent or `--allow-network` for user text. Allow only an explicit availability check with the fixed word `hello` before consent.

**Consequences.** Translation quality and availability depend on third-party endpoints that may change, rate-limit or block traffic. Responses are sanitised, redirects refused, HTTPS required for remote hosts, results cached in memory only and never written to history.

## 10. Provider registry and per-provider adapters

**Context.** Public endpoints differ in language codes, transport and error formats.

**Decision.** Define provider ids and labels once in core metadata, keep one adapter per transport in `kibo-platform`, map language codes inside each adapter, and key cache, backoff and probe state by provider plus configured URL.

**Consequences.** UI pickers, CLI lists and `doctor` stay consistent. Custom Lingva, Mozhi and LibreTranslate URLs remain configurable, and one rate-limited provider does not block another.

## 11. Digits style

**Context.** Users want Western digits by default while Arabic-script keyboard users may want Arabic-Indic digits.

**Decision.** Default to Latin digits. Enable Arabic-Indic digits only when `digit_style = "arabic"`, the active layout is Arabic-script and the key is a pure digit key. Normalize all internal text to Latin digits.

**Consequences.** Key labels always match typed text; mixed labels such as `F1` stay Latin, and translation, clipboard, dictionary, voice and suggestion data stay consistent.

## 12. Local writing data and dictionaries

**Context.** Suggestions must work offline and handle Arabic spelling variation.

**Decision.** Keep word lists, frequency/n-gram tables, emoji data, kaomoji and Hunspell dictionaries in `data/` with compiled-in fallback, strict runtime file validation and source notices. Fold Arabic hamza, alef maqsura, teh marbuta, harakat and tatweel during matching while preserving display spelling.

**Consequences.** Suggestions, corrections, predictions and emoji search work without network access and remain testable. Profanity filtering applies to all candidates and personal dictionary input.

## 13. Embedded 75-language interface

**Context.** Interface text should follow the desktop language without shipping external translation files at runtime.

**Decision.** Embed JSON catalogs (`data/i18n/<code>.json`, 235 keys per locale) at build time, cache parsed strings per language, fall back to English and enable RTL for Arabic-script languages and Hebrew.

**Consequences.** One binary carries 75 locales. Catalog parity and content checks run as unit tests.

## 14. Custom layouts and the layout editor

**Context.** Some users need key arrangements that XKB does not describe.

**Decision.** Allow a validated JSON layout in `keyboard.layout_file` (up to 8 rows × 16 keys) with a focusable drag-and-drop editor that can swap, edit, add and delete keys and rows, save under `<config>/layouts/` and apply immediately. While active, the custom layout controls rows and digit styling and blocks system layout switching.

**Consequences.** Saved layouts reload when the file changes. Keyboard-only users can swap keys with Alt+Left/Right.

## 15. Voice, haptics, gamepad and GIF stay external

**Context.** Speech models and device integrations add large dependencies and hardware assumptions.

**Decision.** Keep voice transcription in external `whisper-cli`, recording through available PipeWire/PulseAudio/ALSA tools, haptics through `fbcli`, gamepad through Linux evdev, and GIF search through an optional keyed KLIPY CLI. Missing tools report unavailable instead of failing silently.

**Consequences.** The default install stays small. Each feature is opt-in and requires its external tool, model or API key.

## 16. Tag-only versioning and unified packaging

**Context.** Hardcoded versions drift across manifests, packages and binaries.

**Decision.** Derive the version only from `vMAJOR.MINOR.PATCH` tags; keep `0.0.0` in the repository; update `Cargo.toml` and `Cargo.lock` together in CI. Build release binaries with an `$ORIGIN/../lib/kibo` runpath and bundle `libgtk4-layer-shell.so.0` in native packages.

**Consequences.** Packages from one tag always report that tag's version. Native packages work on distributions that do not package `gtk4-layer-shell`, while Flatpak builds the library inside the sandbox.

## 17. One CI workflow

**Context.** Multiple overlapping workflows with older action versions and partial packaging obscure release status.

**Decision.** Keep a single workflow file using current action releases, a check job, x86_64/aarch64 packaging, native Alpine packaging, Flatpak verification and a tag-gated release job that uploads checksummed artifacts.

**Consequences.** Branch and pull-request runs verify build and packaging health; only tag pushes publish releases.

## 18. Windows and macOS ports without layer-shell

**Context.** Windows and macOS have no wlr-layer-shell or X11, and MSYS2/Homebrew do not provide `libxkbcommon`.

**Decision.** Keep GTK4 and the shared UI, embed generated key rows for non-Linux builds, and add cfg-gated platform modules: Win32 `SendInput`, clipboard polling and foreground-window lookup on Windows; CoreGraphics `CGEvent` and `pbpaste`/`pbcopy` on macOS. Native window helpers set a no-activate tool window on Windows and a floating `NSWindow` on macOS. Unimplemented Linux-only integrations (tray, layout switching, haptics, evdev gamepad) are reported as `unsupported` by `kibo doctor`.

**Consequences.** The desktop app compiles and packages for Windows and macOS without Linux libraries. Injection and clipboard work on real desktops, while focus behavior is best-effort, macOS needs Accessibility permission, and layout switching on Windows/macOS remains unimplemented.

## 19. Standalone Android IME without Gradle or AndroidX

**Context.** Android packaging must stay reproducible with the existing release tooling and include all architectures in one artifact.

**Decision.** Implement the Android keyboard as a pure Java `InputMethodService` with a custom Canvas-drawn view, and build it with `aapt2`, `javac`, `d8`, `zipalign` and `apksigner` into one universal APK (minSdk 21, targetSdk 35). CI signs with an ephemeral key unless a release keystore is provided through environment variables.

**Consequences.** No Gradle daemon, AndroidX dependency or per-ABI split is needed. The Android app provides the core on-screen keyboard (Arabic/English, numbers, symbols, Shift, Backspace, Space, Enter) and does not include the desktop translation, clipboard-history, writing-aid, tray or voice features.

## 20. Native Windows tray and per-user Inno Setup installer

**Context.** Windows users need a normal installed application that starts at sign-in, keeps running after the keyboard window closes and exposes a working notification-area icon, without requiring UAC or a separate GTK installation.

**Decision.** Implement the tray icon with Win32 `Shell_NotifyIconW` on a dedicated message-loop thread: left click toggles the keyboard, right click opens a localized show/hide and quit menu, the icon is restored on `TaskbarCreated`, and the initial add retries briefly while Explorer loads at sign-in. Hide the main window on `close-request` while the tray is active on Windows only. Add a global `--minimized` flag that starts hidden on Windows when the tray registers and falls back to a visible window otherwise; other platforms keep their existing startup and close behavior. Implement Windows single-instance election with a session-scoped named mutex and a local named pipe (`PIPE_REJECT_REMOTE_CLIENTS`): the first process serves length-prefixed argv on the GTK main thread and returns the handler status, later invocations forward and exit. Run GtkApplication with `NON_UNIQUE`, do not bundle `gdbus.exe`, and point an unset `DBUS_SESSION_BUS_ADDRESS` at a closed local port so GIO's unconditional GApplication session-bus probe never searches for or spawns a session-wide helper. Build the installer with Inno Setup from `packaging/windows/kibo.iss`: per-user install (`PrivilegesRequired=lowest`, `{autopf}` under LocalAppData, no UAC), x86_64 (`x64compatible`) and arm64 variants, Start Menu and optional desktop shortcuts, an optional startup task (`HKCU\...\Run` with `--minimized`), an application icon and manifest, runtime environment bootstrap in `kibo-app`, and install/uninstall code that stops a running tray instance (`kibo.exe quit`), waits for the tray process PID to exit and the `Kibo.TrayWindow` window to disappear before files are touched. Generate the gdk-pixbuf loader cache relative to the application root so the portable stage and installed copy work from any path and working directory. Disable clap's default color feature to avoid a duplicate raw-dylib `kernel32` import descriptor under GNU ld.

**Consequences.** The portable ZIP and the installer share one payload. Single-instance coordination is private to Kibo and never spawns or terminates a shared GLib D-Bus daemon, so closing or uninstalling Kibo cannot disrupt other GLib applications. Uninstall and upgrades stop the running tray process deterministically and wait for it to release file handles. The installer does not modify machine-wide settings without an explicit per-user choice. The x86_64 build, tray messages and installer were exercised under Wine 12 on Linux; real Windows Explorer rendering, sign-in autostart and arm64 still need verification on Windows runners or hardware.
