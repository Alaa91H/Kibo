# Design Decisions

Short records of the decisions that shape Kibo. Each entry states the context, the decision and its consequences.

## 1. GTK4 and native window hints

**Context.** Kibo needs a floating, focus-free window with full Arabic shaping and RTL support on both wlroots Wayland and X11.

**Decision.** Use GTK4 with plain CSS, `gtk4-layer-shell` on wlroots Wayland and `gdk4-x11` with `x11rb` hints on X11.

**Consequences.** Wayland uses the `top` layer with `keyboard_mode=none`, `exclusive_zone=0` and bottom/left anchors. X11 sets `WM_HINTS.input=False`, removes `WM_TAKE_FOCUS`, marks the window utility/above and restores focus after first map. GNOME Wayland lacks layer-shell and exposes no virtual-keyboard protocol Kibo uses; KWin supports layer-shell but likewise exposes no supported virtual-keyboard protocol, so both are reported as unsupported for full injection.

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

**Consequences.** Manual edits survive live changes. Settings windows and `kibo set` share the same typed parser, which also derives reposition/always-on-top effects and log visibility from the parsed value rather than key strings.

## 6. Privacy boundary, private mode and log hygiene

**Context.** A virtual keyboard sees everything typed, so storage, logs and network use must stay minimal and explicit.

**Decision.** Do not log keystrokes or translations. Store only accepted-word usage counts, the personal dictionary and encrypted clipboard history, all under `$XDG_DATA_HOME/kibo/` with owner-only permissions. Provide one-touch private mode in the engine: an effective `Sensitive` policy disables learning, suggestions, clipboard capture, network, sounds, haptics, long-press preview and grammar hints, clears the tracked word, suggestions, undo and one-shot modifiers, and stays active across context changes until toggled off. The desktop clears one owned GTK-free `TransientState` (session text, probe tracker, translation state, worker channels and voice state behind private fields and focused methods) and cancels or drops active voice work and late results. `kibo wipe [--yes]` removes the resolved Kibo data and config roots with safe-path checks. Runtime logs omit typed text, key labels, suggestion words, emoji pick/favorite glyphs, bubble and alternate values, autocorrect/shortcut text, layout-editor text and paths, sensitive setting values and config-directory paths in errors.

**Consequences.** Suggestions use Kibo key presses only, never the target application. Clipboard history can be paused, persisted, expired or cleared, and password-marked clipboard offers are skipped. Private mode has no background leaks across in-flight worker replies; the hidden `--test-io` geometry harness and explicit CLI commands remain documented test/output exceptions.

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

**Decision.** Define provider ids and labels once in domain metadata, keep one adapter per transport in `platform`, map language codes inside each adapter, and key cache, backoff and probe state by provider plus configured URL.

**Consequences.** UI pickers, CLI lists and `doctor` stay consistent. Custom Lingva, Mozhi and LibreTranslate URLs remain configurable, and one rate-limited provider does not block another.

## 11. Digits style

**Context.** Users want Western digits by default while Arabic-script keyboard users may want Arabic-Indic digits.

**Decision.** Default to Latin digits. Enable Arabic-Indic digits only when `digit_style = "arabic"`, the active layout is Arabic-script and the key is a pure digit key. Normalize all internal text to Latin digits.

**Consequences.** Key labels always match typed text; mixed labels such as `F1` stay Latin, and translation, clipboard, dictionary, suggestions, emoji/kaomoji, voice and user-added text obey the same rule.

## 12. Local writing data and dictionaries

**Context.** Suggestions, spelling protection and corrections must work offline and respect Arabic spelling.

**Decision.** Combine built-in word lists, frequency and n-gram tables, learned usage counts, a personal dictionary, profanity filtering, Arabic spelling folding, bundled Hunspell English/Arabic dictionaries and local autocorrect, nearby-key, middle-slot, next-word and grammar helpers in `domain` and the host-free `engine`.

**Consequences.** Typing aids work without network access and use only Kibo key presses. Learned data is optional and owner-only; autocorrect changes record a one-step Backspace undo.

## 13. Embedded 75-language interface

**Context.** The keyboard should be usable in many languages without external translation files at runtime.

**Decision.** Embed JSON catalogs (`data/i18n/<code>.json`, 238 keys each) into `Strings` with English fallback and RTL layout for Arabic-script languages and Hebrew; keep every user-visible string in the catalogs.

**Consequences.** All 75 locale catalogs are compiled into the binary. Secondary windows inherit the same locale and RTL direction.

## 14. Custom layouts and the layout editor

**Context.** Some users need key arrangements that XKB does not describe.

**Decision.** Allow a validated JSON layout in `keyboard.layout_file` (up to 8 rows × 16 keys) with a focusable drag-and-drop editor that can swap, edit, add and delete keys and rows, save under `<config>/layouts/` and apply immediately. While active, the custom layout controls rows and digit styling and blocks system layout switching.

**Consequences.** Saved layouts reload when the file changes. Keyboard-only users can swap keys with Alt+Left/Right.

## 15. Voice, haptics, gamepad and GIF stay external

**Context.** Speech models and device integrations add large dependencies and hardware assumptions.

**Decision.** Keep voice transcription in external `whisper-cli`, recording through available PipeWire/PulseAudio/ALSA tools, haptics through `fbcli`, gamepad through Linux evdev, and GIF search through an optional keyed KLIPY CLI. Missing tools report unavailable instead of failing silently.

**Consequences.** The default install stays small. Each feature is opt-in and requires its external tool, model or API key.

## 16. Tag-only versioning and unified packaging

**Context.** Hardcoded versions drift across manifests, packages and binaries, and overlapping workflow files obscure release status.

**Decision.** Derive the version only from `vMAJOR.MINOR.PATCH` tags; keep `0.0.0` in the repository; update `Cargo.toml` and all four workspace entries in `Cargo.lock` together in CI. Build release binaries with an `$ORIGIN/../lib/kibo` runpath and bundle `libgtk4-layer-shell.so.0` in native Linux packages. Keep one CI workflow file (`.github/workflows/ci.yml`) with current action versions, check and package jobs for every supported OS/distribution/architecture, and a tag-gated release job that downloads artifacts and uploads checksums.

**Consequences.** Packages from one tag always report that tag's version. Native packages work on distributions that do not package `gtk4-layer-shell`, Flatpak builds the library in its sandbox, and only tag pushes publish releases while branch and pull-request runs validate build and package health.

## 17. Windows and macOS ports without layer-shell

**Context.** Windows and macOS have no wlr-layer-shell or X11, and MSYS2/Homebrew do not provide `libxkbcommon`.

**Decision.** Keep GTK4 and the shared UI, embed generated key rows for non-Linux builds, and add cfg-gated platform modules: Win32 `SendInput`, clipboard polling and foreground-window lookup on Windows; CoreGraphics `CGEvent` and `pbpaste`/`pbcopy` on macOS. Native window helpers set a no-activate tool window on Windows and a floating `NSWindow` on macOS. Unimplemented Linux-only integrations (tray, layout switching, haptics, evdev gamepad) are reported as `unsupported` by `kibo doctor`.

**Consequences.** The desktop app compiles and packages for Windows and macOS without Linux libraries. Injection and clipboard work on real desktops, while focus behavior is best-effort, macOS needs Accessibility permission, and layout switching on Windows/macOS remains unavailable.

## 18. Standalone Android IME without Gradle or AndroidX

**Context.** Android packaging must stay reproducible with the existing release tooling and include all architectures in one artifact.

**Decision.** Implement the Android keyboard as a pure Java `InputMethodService` with a custom Canvas-drawn view, and build it with `aapt2`, `javac`, `d8`, `zipalign` and `apksigner` into one universal APK (minSdk 21, targetSdk 35). CI signs with an ephemeral key unless a release keystore is provided through environment variables.

**Consequences.** No Gradle daemon, AndroidX dependency or per-ABI split is needed. The Android app provides the core on-screen keyboard (Arabic/English, numbers, symbols, Shift, Backspace, Space, Enter) and does not include the desktop translation, clipboard-history, writing-aid, tray or voice features.

## 19. Native Windows tray and per-user Inno Setup installer

**Context.** Windows users need a normal installed application that starts at sign-in, keeps running after the keyboard window closes and exposes a working notification-area icon, without requiring UAC or a separate GTK installation.

**Decision.** Implement the tray icon with Win32 `Shell_NotifyIconW` on a dedicated message-loop thread: left click toggles the keyboard, right click opens a localized show/hide and quit menu, the icon is restored on `TaskbarCreated`, and the initial add retries briefly while Explorer loads at sign-in. Hide the main window on `close-request` while the tray is active on Windows only. Add a global `--minimized` flag that starts hidden on Windows when the tray registers and falls back to a visible window otherwise. Implement Windows single-instance election with a session-scoped named mutex and a local named pipe (`PIPE_REJECT_REMOTE_CLIENTS`): the first process serves length-prefixed argv on the GTK main thread and returns the handler status, later invocations forward and exit. Build the installer with Inno Setup from `packaging/windows/kibo.iss`: per-user install (`PrivilegesRequired=lowest`, `{autopf}` under LocalAppData, no UAC), x86_64 and arm64 variants, Start Menu and optional desktop shortcuts, an optional startup task (`HKCU\...\Run` with `--minimized`), application icon and manifest, and install/uninstall code that stops a running tray instance and waits for its process and tray window to exit before replacing or removing files.

**Consequences.** The Windows app runs without a separate GTK install or UAC prompt, keeps working in the tray, and forwards commands through a native pipe without bundling `gdbus.exe`; Wine and Windows CI exercise the installer and tray flow.

## 20. Fixed key geometry and separate suggestion strip

**Context.** Resizing the keyboard whenever suggestions appear shifts the target window and breaks typing rhythm.

**Decision.** Keep key rows in fixed positions (Shift first, Backspace/Enter last) and place suggestions in a separate non-focusable `ApplicationWindow` above the toolbar; add the new-line key directly before Enter and let the language-beside-Space option add only one language key.

**Consequences.** Showing or hiding suggestions does not change keyboard geometry. Accepting a plain-word suggestion adds a trailing space; mouse wheel and page keys turn emoji and clipboard pages without widening the keyboard.

## 21. Grouped emoji skin tones and similar Arabic letters

**Context.** The keyboard grid must stay readable while still exposing variants.

**Decision.** Group skin-tone variants under their base emoji with a pinned tone selector, and group similar Arabic letters (`ي ئ ى`, `و ؤ`, `ا أ إ آ ٱ`) in the shared long-press popup with a visible selection highlight.

**Consequences.** The grid shows one base emoji per variant family, the pinned tone survives restarts, and the popup opens directly above the held key with the key centered beneath it.

## 22. Official icon set and bundled color emoji font

**Context.** System emoji fonts are inconsistent or missing, and packagers need one consistent application identity across platforms.

**Decision.** Use one dark minimal keyboard icon master to produce the Linux SVG, multi-size Windows `.ico` (embedded in `kibo.exe`), macOS `.icns` and Android vector drawable. Bundle `data/fonts/ColorEmojiFont-Regular.ttf` (Noto Color Emoji 2.055, OFL 1.1) under the neutral family `Color Emoji Font`, register it before GTK font maps are created, and hide emoji glyphs the bundled font cannot render.

**Consequences.** Emoji keys, tabs, chips, popups and suggestions render in color without system emoji fonts. Unsupported glyphs are hidden instead of shown as symbols, and missing font data hides the emoji picker entry.

## 23. Neutral workspace names, split modules and current dependencies

**Context.** Product-prefixed crate names, oversized modules with inline tests and old dependencies made review and isolated testing harder.

**Decision.** Use neutral four-crate workspace names (`domain`, `engine`, `platform`, `desktop`), facade files with focused submodule directories, sibling `tests.rs` modules, files under 500 lines and neutral emoji asset names. Keep current stable Rust 1.93+ dependencies, including `ureq` 3 with `rustls`, `zbus` 6, `gtk4` 0.11 and `x11rb` 0.14, with `Cargo.lock` committed.

**Consequences.** Product-facing identifiers remain compatible while internal code is easier to navigate and test. Dependency policy is enforced by `cargo-deny`.

## 24. Host-free engine session

**Context.** Keyboard state, writing aids and privacy rules need deterministic tests without GTK, files or clocks.

**Decision.** Keep `engine` dependent only on `domain`: it owns contract events, typed IDs, revision handling, explicit length limits, session state, word buffer, next-word context, page and modifier state, suggestions, autocorrect undo, privacy policy and a deterministic `TestHost`. The desktop hosts GTK windows, injection, storage, timers and network and calls engine methods directly.

**Consequences.** Engine behavior is tested with explicit host time and synthetic input; platform and UI concerns stay out of the engine crate.

## 25. Owned transient state and typed setting dispatch

**Context.** Private-mode cleanup and settings logging need explicit ownership and typed classification instead of ad-hoc field access and raw key-string checks.

**Decision.** `KeyboardApp` owns a GTK-free `TransientState` with private fields and focused methods for session text, provider probes, translation requests, channels and voice state; `SessionText` keeps its own fields private and owns input editing and its 1000-character cap. The settings parser returns typed `SettingValue` groups; exhaustive dispatch updates config, and typed methods determine reposition/always-on-top effects and log visibility (layout paths and server URLs stay private). Unknown keys are rejected before parsing, and config errors replace the Kibo config directory with `<config-dir>`.

**Consequences.** One `clear()` call drops all transient session state, direct field mutation outside the owning modules is impossible, all 46 setting keys are covered by parse/apply/classification tests, and only public setting values reach runtime logs.
