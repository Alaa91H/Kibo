# Design Decisions

Short records of the decisions that shape Kibo. Each entry states the context, the decision and its consequences.

## 1. GTK4 and native window hints

**Context.** Kibo needs a floating, focus-free window with full Arabic shaping and RTL support on wlroots Wayland, X11, Windows and macOS.

**Decision.** Use GTK4 with plain CSS. On wlroots Wayland use `gtk4-layer-shell` with `top`, `keyboard_mode=none`, `exclusive_zone=0` and bottom anchors. On X11 set non-focus hints before mapping, mark the window utility/above and restore focus after first map. On Windows use a no-activate tool window and on macOS a floating `NSWindow`.

**Consequences.** The keyboard stays out of the way while typing. GNOME and KDE Wayland lack a virtual-keyboard protocol Kibo supports and are reported as unsupported.

## 2. Runtime backend selection without privileged input

**Context.** Desktops differ in available protocols, and Kibo must run as a normal user.

**Decision.** Select injection from the session type and capability probes: persistent `zwp_virtual_keyboard_v1` on wlroots Wayland and XTest on X11. Never use root, `uinput`, `ydotool` or kernel modules.

**Consequences.** Capabilities are reported by `kibo doctor` as `supported`, `partial` or `unsupported` with a reason. A background worker sends actions and can be cancelled on hide or quit.

## 3. Logical text and layout keys

**Context.** Raw Arabic layout keysyms can produce presentation forms, and characters outside the active layout are not reachable with layout key codes alone.

**Decision.** Decompose Arabic lam-alef forms, separate text from key events, remap up to 100 distinct characters on Wayland or one spare keycode on X11, and send complex emoji through clipboard paste with clipboard restoration.

**Consequences.** Applications receive logical Unicode text; direct key events still handle shortcuts and control keys.

## 4. GPL-3.0-only

**Context.** Kibo shares behavior and data formats with GPL-3.0 projects.

**Decision.** License the workspace and crates under GPL-3.0-only and record third-party data and notices in `THIRD_PARTY_NOTICES.md` and the `SOURCES.md` files.

**Consequences.** Redistributions remain free software under the same license. `deny.toml` documents the dependency license and source policy.

## 5. Lenient, atomic configuration

**Context.** Users edit `config.json` by hand, and one mistyped field must not break unrelated settings.

**Decision.** Validate each field independently, fall back to defaults for rejected values, report rejected field names, preserve unknown top-level fields, save atomically and refuse to overwrite a corrupt file.

**Consequences.** Manual edits survive live changes. Settings windows and `kibo set` share one typed parser that also derives reposition/always-on-top effects and log visibility.

## 6. Privacy boundary and log hygiene

**Context.** A keyboard sees everything typed, so storage, logs and network use must stay minimal and explicit.

**Decision.** Do not log keystrokes or translations. Store only accepted-word usage counts, the personal dictionary and encrypted clipboard history under `$XDG_DATA_HOME/kibo/` with owner-only permissions. `engine::Session` implements a `Sensitive` policy gate that disables learning, suggestions, clipboard capture, network, sounds, haptics, key preview and grammar hints, clears transient text, probes, undo and worker state, and drops late voice work; the compact desktop toolbar does not expose a private-mode button. `kibo wipe [--yes]` removes validated data and config roots.

**Consequences.** Clipboard history can be paused, persisted, expired or cleared, and password-marked clipboard offers are skipped. Runtime logs redact key labels, typed text, bubble and alternate text, suggestion and autocorrect text, layout-editor values, sensitive settings and config paths.

## 7. Encrypted clipboard store

**Context.** Persistent clipboard history can contain sensitive text.

**Decision.** Encrypt clipboard history at rest with ChaCha20-Poly1305 using a random 256-bit key stored in an owner-only key file. Pinned entries persist; unpinned entries live in memory for one hour unless persistence is enabled.

**Consequences.** Stored text is unreadable without the user account's filesystem permissions; no system keyring is required.

## 8. Clipboard usability

**Context.** Clipboard history must stay discoverable and safe to paste from.

**Decision.** Classify text, links, OTP codes, emails and phones; type short entries key by key and paste long entries through the clipboard with restoration; provide 12-entry keyboard pages, a focusable manager window, paging, multi-select delete, pause and local-only reminder. The clipboard page has no bottom bar: drag, wheel and physical arrow/PageUp/PageDown keys scroll the full page, and an edit card above the keyboard edits an entry in place with a movable cursor. The physical-key hook captures scroll keys only while the clipboard page is open.

**Consequences.** OTPs and links are easy to reach while raw clipboard content stays under explicit user action. Keyboard scrolling works without focus theft.

## 9. Online-only translation with explicit consent

**Context.** Bundled translation models add size, licensing and privacy concerns.

**Decision.** Use keyless online providers only, with no local engine or model downloads. The translation bar shows no blocking consent prompt: selecting the source language grants consent, and `--allow-network` remains available for per-call CLI use.

**Consequences.** Translation depends on third-party endpoints that may change or rate-limit traffic. The two-pill bar keeps Arabic-script interfaces RTL while Latin text stays LTR, responses are sanitised, redirects refused, HTTPS required for remote hosts, results cached in memory only and never written to history.

## 10. Provider registry and per-provider adapters

**Context.** Public endpoints differ in language codes, transport and error formats.

**Decision.** Define provider metadata once in `domain`, keep one adapter per transport in `platform`, and key cache, backoff and probe state by provider plus configured URL.

**Consequences.** Pickers, CLI lists and `doctor` stay consistent; custom Lingva, Mozhi and LibreTranslate URLs remain configurable, and one rate-limited provider does not block another.

## 11. Digits style

**Context.** Users want Western digits by default while Arabic-script keyboard users may want Arabic-Indic digits.

**Decision.** Default to Latin digits. Enable Arabic-Indic digits only when `digit_style = "arabic"`, the active layout is Arabic-script and the key is a pure digit key. Normalize internal text to Latin digits.

**Consequences.** Key labels match typed text; mixed labels such as `F1` stay Latin, and translation, clipboard, dictionary, suggestions, emoji and voice text follow the same rule.

## 12. Local writing data and dictionaries

**Context.** Suggestions, spelling protection and corrections must work offline and respect Arabic spelling.

**Decision.** Combine built-in word lists, frequency and n-gram tables, learned usage, a personal dictionary, profanity filtering, Arabic spelling folding, bundled Hunspell English/Arabic dictionaries and local autocorrect, nearby-key, middle-slot, next-word and grammar helpers in `domain` and `engine`.

**Consequences.** Writing aids work offline and use only Kibo key presses. Learned data is optional and owner-only; autocorrect changes record a one-step Backspace undo.

## 13. Embedded 75-language interface

**Context.** The keyboard should be usable in many languages without external translation files.

**Decision.** Embed JSON catalogs (`data/i18n/<code>.json`) into `Strings` with English fallback and RTL layout for Arabic-script languages and Hebrew; keep user-visible strings in the catalogs.

**Consequences.** All locale catalogs are compiled into the binary; secondary windows inherit the same locale and direction.

## 14. Custom layouts and the layout editor

**Context.** Some users need key arrangements that XKB does not describe.

**Decision.** Allow a validated JSON layout in `keyboard.layout_file` (up to 8 rows × 16 keys) with a focusable drag-and-drop editor that can swap, edit, add and delete keys and rows, save under `<config>/layouts/` and apply immediately. Letter arrangements (`keyboard.letter_layout`: auto, QWERTY, QWERTZ, AZERTY, Dvorak, Colemak, Arabic keyboard, Arabic alphabetical) re-order every matching Latin/Arabic-script layout while keeping extra letters.

**Consequences.** Saved layouts reload when the file changes, and custom layouts control rows and digit styling while blocking system layout switching.

## 15. Voice, haptics, gamepad and GIF stay external

**Context.** Speech models and device integrations add large dependencies and hardware assumptions.

**Decision.** Keep voice transcription in external `whisper-cli` (the app can install the official Windows engine and download `tiny`, `base` or `small` models on demand), recording through WinMM on Windows or PipeWire/PulseAudio/ALSA tools on Linux, haptics through `fbcli`, gamepad through Linux evdev, and GIF search through the configured provider (KLIPY, GIPHY, Tenor or custom endpoint) or CLI.

**Consequences.** The default install stays small; each feature is opt-in and requires its external tool, model or API key. GIF search works inside the emoji page and copies the animated file plus link on Windows.

## 16. Tag-only versioning and unified packaging

**Context.** Hardcoded versions drift across manifests and packages.

**Decision.** Derive the version only from `vMAJOR.MINOR.PATCH` tags; keep `0.0.0` in the repository; update `Cargo.toml` and all workspace crate entries in `Cargo.lock` together from the tag. Use one CI workflow with check and package jobs for every supported OS and architecture, and a tag-gated release job that uploads artifacts, one `SHA256SUMS` file and release notes taken from the matching `CHANGELOG.md` section.

**Consequences.** Packages from one tag always report that tag's version, and only tag pushes publish releases while branch and pull-request runs validate health.

## 17. Windows and macOS ports without layer-shell

**Context.** Windows and macOS have no wlr-layer-shell or X11, and their package managers do not provide `libxkbcommon`.

**Decision.** Keep GTK4 and the shared UI, embed generated key rows for non-Linux builds, and add cfg-gated platform modules: Win32 `SendInput`, clipboard polling, foreground-window lookup, WinMM voice capture and work-area lookup on Windows; CoreGraphics `CGEvent` and `pbpaste`/`pbcopy` on macOS. Set a no-activate tool window on Windows and a floating `NSWindow` on macOS. On Windows keep the keyboard above the taskbar by default (`above_taskbar`), detect text fields periodically for `show_on_input`, and optionally hide on physical keyboard input (`hide_on_physical_key`, ignoring injected Kibo keys).

**Consequences.** The desktop app compiles and packages for Windows and macOS without Linux libraries; focus behaviour is best-effort and macOS needs Accessibility permission. Layout switching on Windows/macOS remains unavailable.

## 18. Standalone Android IME without Gradle or AndroidX

**Context.** Android packaging must stay reproducible with the existing release tooling and include all architectures in one artifact.

**Decision.** Implement the Android keyboard as a pure Java `InputMethodService` with a custom Canvas view, and build it with `aapt2`, `javac`, `d8`, `zipalign` and `apksigner` into one universal APK (minSdk 21, targetSdk 35). Split the implementation into `KiboKeyboardView`, `KiboLayouts`, `KiboRenderer`, `KiboIcons`, `KiboPopup`, `KiboImeService`, `ImeStatus`, `KiboClipboardStore`, `KiboEmojiData`, `KiboStrings` and `MainActivity`.

**Consequences.** No Gradle daemon, AndroidX dependency or per-ABI split is needed. The Android app provides the on-screen keyboard, local clipboard history, text-editing arrows, emoji/kaomoji picker and launcher setup screen without the desktop writing aids, tray or voice features.

## 19. Native Windows tray and per-user Inno Setup installer

**Context.** Windows users need a normal installed application that starts at sign-in, keeps running after the keyboard window closes and exposes a working notification-area icon without UAC or a separate GTK installation.

**Decision.** Implement the tray icon with Win32 `Shell_NotifyIconW` on a message-loop thread: left click toggles the keyboard, right click opens a localized show/hide/quit menu, the icon restores on `TaskbarCreated` and retries while Explorer loads at sign-in. Hide the main window on `close-request` while the tray is active on Windows only. Add `--minimized` startup, a session-scoped named mutex and local named pipe single-instance protocol, and an Inno Setup 7 per-user installer with optional startup task, shortcuts and an uninstaller that stops a running tray instance before replacing files.

**Consequences.** The Windows app runs without a separate GTK install or UAC prompt and forwards commands through a native pipe without bundling `gdbus.exe`.

## 20. Fixed key geometry and separate suggestion strip

**Context.** Resizing the keyboard whenever suggestions appear shifts the target window and breaks typing rhythm.

**Decision.** Keep key rows in fixed positions and place suggestions in a separate non-focusable `ApplicationWindow` above the toolbar; add the optional new-line key directly before Enter.

**Consequences.** Showing or hiding suggestions does not change keyboard geometry; mouse wheel and page keys turn emoji and clipboard pages without widening the keyboard.

## 21. Grouped emoji skin tones and similar Arabic letters

**Context.** The keyboard grid must stay readable while still exposing variants.

**Decision.** Group skin-tone variants under their base emoji with a pinned tone selector, and group similar Arabic letters in the shared long-press popup with a visible selection highlight.

**Consequences.** The grid shows one base emoji per variant family, the pinned tone survives restarts, and the popup opens directly above the held key.

## 22. Official icon set and bundled color emoji font

**Context.** System emoji fonts are inconsistent or missing, and packagers need one consistent application identity across platforms.

**Decision.** Use one dark minimal keyboard icon master for Linux SVG, Windows `.ico`, macOS `.icns` and Android vector drawable. Bundle `data/fonts/ColorEmojiFont-Regular.ttf` (Noto Color Emoji 2.055, OFL 1.1) under the family `Color Emoji Font`, register it before GTK font maps are created, resolve platform colour emoji fonts on Windows and macOS and hide emoji glyphs the available fonts cannot render.

**Consequences.** Emoji keys, tabs, chips, popups and suggestions render in colour without relying only on system emoji fonts, and missing font data hides the emoji picker entry.

## 23. Role-based workspace names and focused modules

**Context.** Product-prefixed crate names and oversized modules made review and isolated testing harder.

**Decision.** Use four role-based crates (`domain`, `engine`, `platform`, `desktop`), facade files with focused submodules, sibling `tests.rs` modules and neutral asset names. Keep current stable Rust dependencies with `Cargo.lock` committed.

**Consequences.** Product-facing identifiers remain compatible while internal code is easier to navigate and test. `deny.toml` enforces dependency policy.

## 24. Host-free engine session

**Context.** Keyboard state, writing aids and privacy rules need deterministic tests without GTK, files or clocks.

**Decision.** Keep `engine` dependent only on `domain`: it owns contract events, typed IDs, revision handling, limits, word buffer (base and raw text), next-word context, page and modifier state, suggestions, autocorrect undo, privacy policy and a deterministic `TestHost`.

**Consequences.** Engine behaviour is tested with explicit host time and synthetic input; platform and UI concerns stay out of `engine`.

## 25. Owned transient state and typed setting dispatch

**Context.** Private-mode cleanup and settings logging need explicit ownership and typed classification instead of ad-hoc field access.

**Decision.** `KeyboardApp` owns a GTK-free `TransientState` with private fields and focused methods for session text, provider probes, translation requests, channels and voice state; `SessionText` owns input editing and its 1000-character cap. The settings parser returns typed `SettingValue` groups; exhaustive dispatch updates config and derives UI effects and log visibility.

**Consequences.** One `clear()` call drops all transient session state, and only public setting values reach runtime logs.

## 26. Custom keyboard sizes, caret translation input and Android visual rows

**Context.** Users need control over keyboard and key dimensions, a real caret with cursor movement while typing translation text, reliable always-on-top behaviour, and correct Arabic key order on Android.

**Decision.** Apply keyboard window size to the root box, key box width as a percentage of content width with exact per-row distribution and fixed key height. The unified window defaults to 461×350 with a 350 px minimum. Draw translation input as a custom non-focusable Cairo widget with click placement and cursor editing, and route keys between the translation buffer and the focused application with a target toggle. Store Android Arabic rows in visual left-to-right order and apply system-bar insets inside a full-bleed key grid. Windows always-on-top uses `HWND_TOPMOST` with periodic re-assert, work-area placement keeps the keyboard above the taskbar by default, and expanded mode grows up to 40% of screen height before restoring the compact size.

**Consequences.** All sizing settings are validated, parsed by `kibo set` and exposed in settings. Android leaves no blank bottom strip, and the Windows keyboard stays in the topmost band.

## 27. X11 overlays as DOCK windows

**Context.** On X11, GTK rewrites WM_HINTS (input=True) when a window is mapped, so pre-map no-focus hints alone let the suggestion strip and translation bar take focus. Fixing WM_HINTS after mapping crashes Openbox 3.6.1, and mapping after hiding reuses stale placement caches.

**Decision.** Build the suggestion strip and translation bar as `_NET_WM_WINDOW_TYPE_DOCK` windows before their first map, keep them non-focusable on every map without rewriting WM_HINTS after mapping, invalidate placement caches when each overlay hides, and report translation bar button centres in keyboard-window coordinates using the stored bar position.

**Consequences.** Overlay controls stay clickable while the focused application keeps keyboard focus, accepted suggestions and translation results are injected into that application, reopening overlays places them above the keyboard, and X11 automation can locate bar controls through the geometry log.

## 28. Unified compact keyboard layout

**Context.** Desktop and Android had different key rows and toolbars, and the product needs one compact, consistent keyboard matching the Gboard dark reference.

**Decision.** Share one visual and row system across desktop and Android: black background, `#1e1e22` keys, `#3d5a63` special keys, white labels, a wide Space bar showing the active language name, pill-shaped outer bottom keys, a 1–0 number row on letter pages, QWERTY/QWERTZ rows with Shift and Backspace, Arabic 11/11/10 rows plus Shift and Backspace, two symbol pages (`?123` and `=\<`), an 8×2 long-press symbol card with a round `#9ad9f7` selection, and a toolbar mirrored in Arabic-script layouts. Android keeps six toolbar icons; desktop defaults to eight (keypad, expand, clipboard, edit, translate, voice, emoji, settings) and exposes `keyboard.toolbar_items` plus a settings editor for order and visibility (Fn and phone optional). Defaults: `theme = "system"`, `language = "system"`, `number_row = true`, `newline_key = false`, window 461×350, `key_height = 34`, `font_size = 22`, `hint_size = 13`, `above_taskbar = true`, `show_on_input = "always"`, `hide_on_physical_key = false`, `arabic_style = "off"`.

**Consequences.** Both keyboards look and behave the same, with fewer visual controls and consistent key placement. Android grid and emoji toolbar buttons switch internal pages, while clipboard, cursor, translate and settings invoke the IME service or open a browser/launcher.

## 29. Arabic writing styles

**Context.** Arabic keyboard users want tashkeel, Arabizi, elongated text, ornate word frames and dialect word choices without external apps.

**Decision.** Implement 13 `keyboard.arabic_style` values in `domain::arabic_styles`. Character styles transform each key press; word styles rewrite the completed word when space, punctuation or Enter is pressed. A dedicated style key cycles modes with an active badge. Under tashkeel styles, Backspace counts trailing combining marks from the engine's raw buffer and deletes the whole styled unit. Word-style replacement suppresses the double-space rule for that same key press.

**Consequences.** Styles work offline on Arabic-script layouts, are available from settings, `kibo set` and the style key, and leave typed text unchanged when `off` is selected.

## 30. GIF providers, local suggestions and clipboard copy

**Context.** GIF search should work from the emoji page with the provider each user prefers and produce usable clipboard output.

**Decision.** Keep provider metadata in `domain::gif` (KLIPY, GIPHY, Tenor, custom endpoint), localised search suggestions for every interface language, URL validation and parsing. `platform::gif` downloads the original GIF with a 10 MB cap, 15 s timeout and GIF signature check. On Windows, copy the animated file and its link to the clipboard with a retry; fall back to the link and surface localised success/failure messages. Clean up temporary GIFs after one day. Custom endpoint and key changes clear cached results.

**Consequences.** The GIF tab works inside the emoji page, preview thumbnails load asynchronously, and picks paste an animated GIF on Windows and links elsewhere.

## 31. Local voice capture and model management

**Context.** Voice input must be live, private and usable without a separate installer step.

**Decision.** Capture audio through WinMM waveIn on Windows and existing recorders on Linux; stream a waveform from the real input level and insert live transcripts. Keep transcription in external `whisper-cli` with `tiny`, `base` or `small` models. Offer model downloads and a one-click official whisper.cpp install on Windows (SHA-256 verified, atomic folder swap). Recording continues across keyboard pages with a visible status. WinMM buffers clear only `WHDR_DONE` while keeping `WHDR_PREPARED`, failed requeues fail the recording, and silent recordings are rejected.

**Consequences.** Voice input stays local after model download, does not depend on a separate PATH setup on Windows, and avoids hallucinated transcripts from silent buffers.

## 32. Local sticker gallery

**Context.** Users want to paste local images as stickers without a cloud service or account.

**Decision.** Keep sticker files in the user's `kibo/stickers` data folder and load PNG, GIF, WebP, JPEG and BMP images into a gallery inside the emoji bottom bar. Add images from a multi-select picker, pasted clipboard images or paths, dragged files (including Windows `CF_HDROP` payloads) and direct folder drops. Picking a sticker copies the image into the clipboard and sends one paste chord.

**Consequences.** Stickers are local and private, survive restarts, and paste into any application that accepts clipboard images.

## 33. Clipboard editing, auto-show and physical keyboard controls

**Context.** Users need to edit clipboard entries directly, scroll long clipboard pages without a footer bar, control when the keyboard appears, and optionally dismiss it when using a physical keyboard.

**Decision.** Add a rounded clipboard edit card above the keyboard with an underlined field, movable cursor and Save/Cancel, using the encrypted clipboard store. Remove the clipboard bottom bar and scroll the page by drag, wheel and arrow/PageUp/PageDown keys; a low-level hook captures those keys only while the clipboard page is open. On Windows, poll foreground text-field focus periodically for `show_on_input` (`always`, `text`, `touch`). Add `hide_on_physical_key` (off by default) that ignores injected Kibo input and hides only for physical key presses. Support `above_taskbar` placement and restore the configured keyboard position and size after hide/show and collapsed expanded mode.

**Consequences.** Clipboard editing and scrolling are fully keyboard-accessible, automatic show works for Windows text fields without a WinEvent hook, and physical-keyboard users can choose whether the on-screen keyboard closes.
