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

**Decision.** Keep voice transcription in external `whisper-cli` (the app can install the official Windows engine and download `tiny`, `base` or `small` models on demand), recording through WinMM on Windows or PipeWire/PulseAudio/ALSA tools on Linux, haptics through `fbcli`, gamepad through Linux evdev, and GIF and sticker search through free public keyless HTTP endpoints (gifs.so for GIFs, GifSnap for GIFs and stickers, StickersAPI for stickers) with optional keyed providers (KLIPY, GIPHY, custom endpoint) and the CLI.

**Consequences.** The default install stays small and the GIF and sticker tabs fill themselves without registration or API keys (Tenor and the retired GIPHY public beta key are not used). Keyed providers stay opt-in with their own keys, and WebP media is skipped because the Windows image loader cannot decode it. GIF search works inside the emoji page and copies the animated file plus link on Windows; online stickers download and paste as image files.

## 16. Tag-only versioning and unified packaging

**Context.** Hardcoded versions drift across manifests and packages.

**Decision.** Derive the version only from `vMAJOR.MINOR.PATCH` tags; keep `0.0.0` in the repository; update `Cargo.toml` and all workspace crate entries in `Cargo.lock` together from the tag. Use one CI workflow with check and package jobs for every supported OS and architecture, and a tag-gated release job that uploads artifacts, one `SHA256SUMS` file and release notes taken from the matching `CHANGELOG.md` section.

**Consequences.** Packages from one tag always report that tag's version, and only tag pushes publish releases while branch and pull-request runs validate health.

## 17. Windows and macOS ports without layer-shell

**Context.** Windows and macOS have no wlr-layer-shell or X11, and their package managers do not provide `libxkbcommon`.

**Decision.** Keep GTK4 and the shared UI, embed generated key rows for non-Linux builds, and add cfg-gated platform modules: Win32 `SendInput`, clipboard polling, foreground-window lookup, WinMM voice capture and work-area lookup on Windows; CoreGraphics `CGEvent` and `pbpaste`/`pbcopy` on macOS. Set a no-activate tool window on Windows and a floating `NSWindow` on macOS. On Windows keep the keyboard above the taskbar by default (`above_taskbar`), detect text fields periodically for `show_on_input` (mouse-button polling backs up the mouse hook and clicks on Kibo windows are ignored), and optionally hide on physical keyboard input (`hide_on_physical_key`, ignoring injected Kibo keys).

**Consequences.** The desktop app compiles and packages for Windows and macOS without Linux libraries; focus behaviour is best-effort and macOS needs Accessibility permission. Layout switching on Windows/macOS remains unavailable.

## 18. Standalone Android IME without Gradle or AndroidX

**Context.** Android packaging must stay reproducible with the existing release tooling and include all architectures in one artifact.

**Decision.** Implement the Android keyboard as a pure Java `InputMethodService` with a custom Canvas view, and build it with `aapt2`, `javac`, `d8`, `zipalign` and `apksigner` into one universal APK (minSdk 21, targetSdk 35). Split the implementation into `KiboKeyboardView`, `KiboLayouts`, `KiboRenderer`, `KiboIcons`, `KiboPopup`, `KiboImeService`, `ImeStatus`, `KiboClipboardStore`, `KiboEmojiData`, `KiboStrings` and `MainActivity`.

**Consequences.** No Gradle daemon, AndroidX dependency or per-ABI split is needed. The Android app provides the on-screen keyboard, local clipboard history, text-editing arrows, emoji/kaomoji picker and launcher setup screen without the desktop writing aids, tray or voice features.

## 19. Native Windows tray and per-machine Inno Setup installer

**Context.** Windows users need a normal installed application in `C:\Program Files\Kibo` that starts at sign-in, keeps running after the keyboard window closes and exposes a working notification-area icon without a separate GTK installation.

**Decision.** Implement the tray icon with Win32 `Shell_NotifyIconW` on a message-loop thread: left click toggles the keyboard, right click opens a localized show/hide/quit menu, the icon restores on `TaskbarCreated` and retries while Explorer loads at sign-in. Hide the main window on `close-request` while the tray is active on Windows only. Add `--minimized` startup, a session-scoped named mutex and local named pipe single-instance protocol, and a per-machine Inno Setup 7 installer that targets `C:\Program Files\Kibo` and requests administrator approval, with optional startup task, shortcuts, removal of an older per-user install and an uninstaller that stops a running tray instance before replacing files.

**Consequences.** The Windows app installs under Program Files with standard administrator approval, runs without a separate GTK install and forwards commands through a native pipe without bundling `gdbus.exe`.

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

**Decision.** Apply keyboard window size to the root box, key box width as a percentage of content width with exact per-row distribution and fixed key height. The unified window defaults to 461×350 with a 350 px minimum. Draw translation input as a custom non-focusable Cairo widget with click placement and cursor editing, and route keys between the translation buffer and the focused application with a target toggle. Store Android Arabic rows in visual left-to-right order and apply system-bar insets inside a full-bleed key grid. Windows always-on-top uses `HWND_TOPMOST` with periodic re-assert, work-area placement keeps the keyboard above the taskbar by default, and expanded mode grows up to 40% of screen height before restoring the compact size and the previous compact position.

**Consequences.** All sizing settings are validated, parsed by `kibo set` and exposed in settings. Android leaves no blank bottom strip, and the Windows keyboard stays in the topmost band.

## 27. X11 overlays as DOCK windows

**Context.** On X11, GTK rewrites WM_HINTS (input=True) when a window is mapped, so pre-map no-focus hints alone let the suggestion strip and translation bar take focus. Fixing WM_HINTS after mapping crashes Openbox 3.6.1, and mapping after hiding reuses stale placement caches.

**Decision.** Build the suggestion strip and translation bar as `_NET_WM_WINDOW_TYPE_DOCK` windows before their first map, keep them non-focusable on every map without rewriting WM_HINTS after mapping, invalidate placement caches when each overlay hides, and report translation bar button centres in keyboard-window coordinates using the stored bar position.

**Consequences.** Overlay controls stay clickable while the focused application keeps keyboard focus, accepted suggestions and translation results are injected into that application, reopening overlays places them above the keyboard, and X11 automation can locate bar controls through the geometry log.

## 28. Unified compact keyboard layout

**Context.** Desktop and Android had different key rows and toolbars, and the product needs one compact, consistent keyboard matching the Gboard dark reference.

**Decision.** Share one visual and row system across desktop and Android: black background, `#1e1e22` keys, `#3d5a63` special keys, white labels, a wide Space bar showing the active language name, pill-shaped outer bottom keys, a 1–0 number row on letter pages, QWERTY/QWERTZ rows with Shift and Backspace, Arabic 11/11/10 rows with Backspace and no Shift (Shift appears only on layouts with cased letters), two symbol pages (`?123` and `=\<`), an 8×2 long-press symbol card with a round `#9ad9f7` selection, and a toolbar mirrored in Arabic-script layouts. Android keeps six toolbar icons; desktop defaults to eight configurable icons (keypad, expand, clipboard, edit, translate, voice, emoji, settings) followed by an optional writing-style button (`keyboard.arabic_style_button`, default `true`, shown on every layout when enabled) and a fixed close (X) button that hides the keyboard, and exposes `keyboard.toolbar_items` plus a settings editor for order and visibility (Fn and phone optional). Defaults: `theme = "system"`, `language = "system"`, `number_row = true`, `newline_key = false`, window 461×350, `key_height = 34`, `font_size = 22`, `hint_size = 13`, `above_taskbar = true`, `show_on_input = "always"`, `hide_on_physical_key = false`, `arabic_style = "off"`, `arabic_style_button = true`.

**Consequences.** Both keyboards look and behave the same, with fewer visual controls and consistent key placement. Android grid and emoji toolbar buttons switch internal pages, while clipboard, cursor, translate and settings invoke the IME service or open a browser/launcher.

## 29. Arabic writing styles

**Context.** Arabic keyboard users want tashkeel, Arabizi, elongated text, ornate word frames and dialect word choices without external apps.

**Decision.** Implement 14 `keyboard.arabic_style` values in `domain::arabic_styles`, including `arabized_english`, which transliterates Latin words into Arabic letters (dictionary, suffixes and English grapheme rules) and works on every layout. Character styles transform each key press using the tracked word length as the mark offset so tashkeel alternates across the word; word styles rewrite the completed word when space, punctuation or Enter is pressed. A dedicated style key (every Arabic-script layout) and an optional toolbar button (every layout) open a floating `GtkPopover` list (`rows/style_menu.rs`) of all styles with a check on the active row and each style name written in its own style through `preview_name` (names without Arabic letters use short Arabic samples, ornate frames wrap the localized name, dialect rows add a dialect-rewritten sample phrase, Arabized English shows «أرابايزد إنجلش»). Word-style replacement on Enter or the new-line key ends the tracked word so the next word starts fresh. Under tashkeel styles, Backspace counts trailing combining marks from the engine's raw buffer and deletes the whole styled unit. Word-style replacement suppresses the double-space rule for that same key press.

**Consequences.** Styles work offline, are available from settings, `kibo set`, the floating style list and the toolbar style button, and leave typed text unchanged when `off` is selected. Arabized English lets users type Latin words and get Arabic-script output on Latin or Arabic layouts.

## 30. GIF providers, local suggestions and clipboard copy

**Context.** GIF search should work from the emoji page with the provider each user prefers and produce usable clipboard output.

**Decision.** Keep provider metadata in `domain::gif` (KLIPY, GIPHY, Tenor, custom endpoint), localised search suggestions for every interface language, URL validation and parsing. `platform::gif` downloads the original GIF with a 10 MB cap, 15 s timeout and GIF signature check. On Windows, copy the animated file and its link to the clipboard with a retry; fall back to the link and surface localised success/failure messages. Clean up temporary GIFs after one day. Custom endpoint and key changes clear cached results.

**Consequences.** The GIF tab works inside the emoji page, preview thumbnails load asynchronously, and picks paste an animated GIF on Windows and links elsewhere.

## 31. Local voice capture and model management

**Context.** Voice input must be live, private and usable without a separate installer step.

**Decision.** Capture audio through WinMM waveIn on Windows and existing recorders on Linux; draw a full-area visualizer from the real input level and insert live transcripts. While recording, hide the key rows and status line below the top toolbar and show the visualizer across that full space (gradient panel, orb with pulse rings, drifting particles and a full-width equalizer); keep the top toolbar visible so its highlighted microphone button stops the recording, restore the keys and status line when recording ends, and cover both compact and expanded sizes and dark/light themes. Keep transcription in external `whisper-cli` with `tiny`, `base` or `small` models. Offer model downloads and a one-click official whisper.cpp install on Windows (SHA-256 verified, atomic folder swap). Recording continues across keyboard pages with a visible status, and the toolbar microphone stays highlighted while recording or transcribing. WinMM buffers clear only `WHDR_DONE` while keeping `WHDR_PREPARED`, failed requeues fail the recording, and silent recordings are rejected.

**Consequences.** Voice input stays local after model download, does not depend on a separate PATH setup on Windows, and avoids hallucinated transcripts from silent buffers.

## 32. Local sticker gallery

**Context.** Users want to paste local images as stickers without a cloud service or account.

**Decision.** Keep sticker files in the user's `kibo/stickers` data folder and load PNG, GIF, WebP, JPEG and BMP images into a gallery inside the emoji bottom bar. Add images from a multi-select picker, pasted clipboard images or paths, dragged files (including Windows `CF_HDROP` payloads) and direct folder drops. Picking a sticker copies the image into the clipboard and sends one paste chord.

**Consequences.** Stickers are local and private, survive restarts, and paste into any application that accepts clipboard images.

## 33. Clipboard editing, auto-show and physical keyboard controls

**Context.** Users need to edit clipboard entries directly, scroll long clipboard pages without a footer bar, control when the keyboard appears, and optionally dismiss it when using a physical keyboard.

**Decision.** Add a rounded clipboard edit card above the keyboard with an underlined field, movable cursor and Save/Cancel, using the encrypted clipboard store. Remove the clipboard bottom bar and scroll the page by drag, wheel and arrow/PageUp/PageDown keys; a low-level hook captures those keys only while the clipboard page is open. On Windows, poll foreground text-field focus for `show_on_input` (`always`, `text`, `touch`): `text` opens on a physical click on a text field or a focus move from a non-text control, ignores clicks on Kibo's own windows so closing with X (or using a toolbar button) does not reopen while the same field keeps focus, reopens when a hidden keyboard sees a click on the already-focused field, rejects password and read-only edit controls, and falls back to UI Automation for custom toolkits (WPF, Qt, WinUI controls) while keeping faster window-class checks for native edits, browsers, Electron, UWP, Office and terminals. A click triggers when its point lies inside the focused text control (native control rectangle, or inside the foreground window when UI Automation bounds are unavailable); polling `GetAsyncKeyState`/`GetCursorPos` backs up the mouse hook, Chrome widgets always use the UI Automation fallback, and UI Automation probes run on foreground changes, clicks and about five times a second to limit cross-process calls. The Keyboard settings page shows a hint under the automatic-open dropdown, and the `show_on_input` row includes the hint and option labels in its search text so searching for the option finds the dropdown itself. Layout changes clear all latched and locked modifiers so a locked Shift from a cased layout cannot leave an uncased layout without a Shift key. Add `hide_on_physical_key` (off by default) that ignores injected Kibo input and hides only for physical key presses. Support `above_taskbar` placement and restore the configured keyboard position and size after hide/show and collapsed expanded mode. Key rows live in a hidden-scrollbar scrolled area so oversized labels from a large font are clipped instead of enlarging the configured frame. Font, key-size and window-size changes re-apply the configured window frame after layout and remap the window once when GTK keeps a stale larger minimum size, so shrinking returns to the saved dimensions.

**Consequences.** Clipboard editing and scrolling are fully keyboard-accessible, automatic show works for Windows text fields without a WinEvent hook, and physical-keyboard users can choose whether the on-screen keyboard closes.

## 34. Snippets, per-app privacy, selective backup and auto-show module split

**Context.** The keyboard needs user-defined text expansion, privacy controls per application, a portable backup of local data, and a smaller Windows auto-show module without behavior changes.

**Decision.** Store custom snippets in `typing.snippets` as trigger/text pairs with validation (`crates/domain/src/snippets.rs`); expansion runs before autocorrect and built-in shortcuts and replaces `%date%`, `%time%` and `%datetime%` with local clock values, with `%%` for a literal percent sign. Manage them with `kibo snippet add|list|remove`. Extend `AppRule` with `learning` and `clipboard` options: `learning: false` blocks learning and usage access while the app is focused, and `clipboard: false` skips clipboard history capture. Add `kibo backup export|import` using a versioned JSON bundle where every file is hex encoded with a SHA-256 checksum; config keeps its original bytes (unknown fields survive), import validates all files and clipboard key/store pairing, stages every write before replacing targets with rollback on a failed replacement, and includes encrypted clipboard files only under `--clipboard`. Move auto-show tracking, hooks and UI Automation from `window/resize.rs` into `window/auto_show.rs` and `window/auto_show/win_text_focus.rs`. On Android, skip clipboard history capture while a password field or a no-personalized-learning field is active.

**Consequences.** Trigger overrides are explicit and predictable, privacy rules cover learning and clipboard per app without changing the global settings, backups reject modified files with mismatched checksums, missing clipboard pairs and unknown file names, while an unkeyed checksum detects changes but is not a signature, and the window resize module keeps its focus on geometry. Android now needs a rebuild to get the clipboard privacy guard; clipboard imports stay encrypted with the original key when `--clipboard` is used.

## 35. Android input-type punctuation and snippet helpers

**Context.** Email and URL fields need quick access to `@` and `/` without opening the symbol page, and snippet add/remove rules should live in one tested domain place.

**Decision.** `KiboImeService` derives an input mode from `EditorInfo.inputType` (`TYPE_TEXT_VARIATION_EMAIL_ADDRESS`, `TYPE_TEXT_VARIATION_WEB_EMAIL_ADDRESS` and `TYPE_TEXT_VARIATION_URI`). `KiboImeService` owns the current mode and reapplies it when the input view is recreated; `KiboKeyboardView` passes it to `KiboLayouts`, whose letter page shows `@` or `/` in place of the comma key on the bottom row. The layout cache is keyed by mode and the mode resets to text when input finishes. Clipboard capture starts off until `onStartInput` selects the current field. `domain::snippets::upsert_snippet` and `remove_snippet` validate and apply snippet edits, and the Typing settings snippet hint is searchable.

**Consequences.** Email and URL entry takes one fewer page switch on Android, shared snippet state and layout rows stay consistent across fields, and desktop snippet commands share one validation path with the domain tests.

## 36. App-rule CLI and pure Android input-mode tests

**Context.** Per-app privacy rules were editable only by hand in `config.json`, and the new Android input-type checks ran only at compile time.

**Decision.** Add `kibo app-rule list|set|remove`; `set` merges with the existing rule for the same normalized app id, `on|off|default` set or clear switches, and domain `upsert_rule`/`remove_rule` validate a cloned next list before replacing the current one. Move the Android `EditorInfo` bit tests into package-private `KiboInputModes` and run a plain-JVM `KiboInputModesTest` from `scripts/build-android.sh` before packaging the APK.

**Consequences.** Per-app privacy and layout rules can be scripted without editing JSON, rule edits cannot leave an invalid partial list, and email/URL mode plus password-handling logic has a fast runtime test on every Android build. Clipboard and settings window checks still need a device or emulator.

## 37. Live reload of external config edits

**Context.** Offline CLI commands (`kibo snippet`, `kibo app-rule`, `kibo config import|reset`) write `config.json` directly, while a running Kibo kept the copy it loaded at startup, so edits needed a restart.

**Decision.** Keep the reload logic in `watch/config_reload.rs` and share `file_stamp::of` with the assist data caches. On each watcher tick, compare the file stamp (size, modified time and inode on Unix; created and modified time on Windows, where atomic rename creates a new file) with the last seen stamp. Read and validate a changed file with `Config::from_json_report`; refuse files with any invalid-field warnings and emit `VKBD config reloaded=false`. For a valid changed config, replace the in-memory config, clear undo and GIF caches as needed, reset translation provider checks and refresh translation labels, run `refresh_runtime`, apply `layout_override` when no input-language, custom-layout or app-rule layout is active, apply live window styles only when keyboard fields changed, reapply the active app rule before rebuilding rows, rebuild rows when keyboard or long-press fields changed, refresh suggestions once, and rebuild a visible settings window (plus a visible clipboard window on language change). Equal configs (the app's own saves) only update the stamp.

**Consequences.** CLI edits to snippets, per-app rules and settings take effect without a restart, while invalid external edits cannot silently reset running settings. The watcher reads one metadata stamp per tick and only reads file contents when it changes. Settings apply and reload still have separate UI update paths; a future settings key that needs side effects outside `refresh_runtime`, `apply_live_window` and rows rebuild must be added to both.

## 38. Snippet editor in the Settings window

**Context.** Snippets and per-app rules were CLI/JSON only. Snippets are a Typing aid, so their add/remove controls belong next to the other Typing switches.

**Decision.** Add a snippet panel (`settings_ui/snippets.rs`) to the Typing settings page: existing snippets show as `trigger → text` rows with a remove button, and two entries (trigger, text) with an Add button (Enter also submits). Persistence lives in `settings/snippets.rs` with a path-based `edit_snippet_at` helper shared by the UI and unit tests: read `config.json` strictly (invalid JSON or invalid fields are refused without narrowing the file; errors are redacted), apply `domain::snippets::upsert_snippet`/`remove_snippet`, save atomically, then apply only `typing.snippets` to `st.config`, push the previous config onto the settings Undo stack, refresh suggestions, the settings marker and the modified key list (snippets count as modified), and reopen the Typing page while keeping the search text. Invalid edits show an inline error and leave the file and running config unchanged. Apply only the edited section in the running state so an external edit to another section stays for the config watcher to apply instead of being swallowed. Add six localized strings in all 75 catalogs (Arabic translated, English fallback elsewhere, listed in `PENDING_TRANSLATION` for the non-Latin check) and expose hidden `--test-io` `settings snippet add|remove` commands for live checks.

**Consequences.** Users can add, replace and remove snippets without the terminal, with the same validation and storage format as `kibo snippet`; settings Undo reverts snippet edits instead of failing or silently dropping them. Per-app rules still used the CLI or `config.json` until ADR 39 added an editor on the same page. Other locales fall back to English for the six new labels until translated.

## 39. Per-app rules editor in the Settings window

**Context.** Per-app rules could set layout, suggestions, autocorrect, learning and clipboard privacy, but needed `kibo app-rule` or a hand-edited `config.json`. They are Typing and privacy aids, so their editor belongs next to the Typing switches.

**Decision.** Add a rules panel (`settings_ui/app_rules.rs`) to the Typing settings page below snippets: each saved rule shows a localized summary with Edit and Remove icon buttons; the form sets app id, optional layout and four tri-state dropdowns (Default, On, Off) for suggestions, autocorrect, learning and clipboard, and Enter in either entry saves. Edit fills the form and marks the rule being changed; saving a new rule for an app id that already has a rule is refused (`already exists; press Edit to change it`) unless that rule was opened with Edit, so a blank form cannot overwrite an existing rule, and the hint says an empty layout uses the app's default layout. Persistence lives in `settings/rules.rs` with `edit_rule_at` shared by UI and tests. The strict config reader and path redaction move to `settings/config_file.rs`, shared with `settings/snippets.rs`, so invalid JSON or invalid fields are refused without narrowing the file and errors never expose the config path. Saves validate through `domain::app_rules` (`merge_rule`/`upsert_rule`/`remove_rule`), write atomically, apply only `apps` to `st.config`, push the previous config onto the settings Undo stack, reapply the focused app's rule through the shared `watch::refresh_app_rule_live` helper (layout, suggestion/learning/clipboard flags and quick-paste chip; also called after Reset and Undo), refresh the modified marker and reopen the Typing page keeping the active search text. The panel's search text is built from every localized label it renders plus saved rule summaries, so translated labels match settings search. Invalid input shows an inline error through the shared editor error helper and leaves the file and running config unchanged. Add twelve localized strings in all 75 catalogs (Arabic translated, English fallback elsewhere, listed in `PENDING_TRANSLATION`) and hidden `--test-io` `settings app-rule save|edit|remove` commands for live checks.

**Consequences.** Users can manage layout overrides, typing aids and privacy rules for applications without the terminal, with the same validation and storage format as `kibo app-rule`. Settings Undo reverts rule edits, and a rule change affects the already-focused application without waiting for a focus change. Other locales fall back to English for the new labels until translated.

## 40. Right-to-left mirroring for secondary windows

**Context.** A real Arabic Settings window stayed in left-to-right order even though `window.set_direction(Rtl)` ran and the strings were Arabic: GTK packed newly created containers with the default direction, so the heading stayed on the left, the search icon and tabs stayed LTR, and form rows kept labels on the left. Per-app rule summaries also mixed a Latin app id with Arabic details on one wrapping line, which split a label from its value.

**Decision.** Add `app::runtime::interface_direction(lang, rtl_ui)` as the single interface direction predicate; `refresh_runtime` uses it for `gtk::Widget::set_default_direction(direction)` and for each window's direction, and the toolbar and window builders call the same helper. Do not set an extra direction on each window root: the GTK default is the single owner, so widgets and containers created later follow the interface language and live language or `rtl_ui` changes update everything. Remove manual RTL alignment that would flip twice under global RTL: the provider picker uses Start and xalign 0.0 (justify follows the direction), layout editor entries rely on their inherited direction, and the clipboard edit title picks Start/0.0 in RTL or End/1.0 in LTR. Set the translation send button label to `←` in RTL and `→` in LTR during `refresh_runtime`. Rule rows use a vertical text box with the app id in bold on its own line and the localized details below, and Arabic option labels use «مفعّل/معطّل» with «لا توجد قواعد للتطبيقات بعد.» for the empty state.

**Consequences.** Settings, the clipboard manager, the layout editor, the translation bar, the provider popover and the clipboard edit card mirror in Arabic, Persian, Urdu, Hebrew, Pashto, Sorani Kurdish and Sindhi, while explicit LTR directions on keyboard key rows and the toolbar keep the keyboard layout unchanged. Rule summaries wrap cleanly in mixed-direction interfaces. Verified by real clicks on Edit, Save, Remove and Undo in an isolated Arabic Settings window and visual checks of the translation bar, provider popover, clipboard manager and layout editor.

## 41. One provider registry and one fallback runner

**Context.** Provider ids, labels, endpoints, key requirements and fallback order were spread across `config::types`, `domain::gif`, `platform::gif`, `gif_cli` and the emoji actions. Each caller repeated the same fallback loop, and the settings dropdown kept its own label array next to the config list.

**Decision.** `domain::gif::PROVIDERS` is the single provider table (id, label, endpoint, API-key requirement, custom-endpoint, GIF, sticker, trending and localization capabilities). `domain::config` re-exports `GIF_PROVIDERS` from it, settings labels come from `provider_label`, the keyless fallback lists come from `keyless_providers`, `search_plan` accepts only GIF-capable ids, and key checks, endpoint lookup, trending checks and URL building read the same rows. `domain::gif::run_fallback` is the only fallback loop; `platform::gif::search_gifs` and `search_sticker_feed` apply it with the real HTTP transport or an injected test transport, and the GIF tab, sticker tab and CLI call these functions. Preview thumbnails use four worker threads, one shared HTTP agent and a per-tab cancellation flag set by a newer search or config change.

**Consequences.** A new or renamed provider touches one table row plus its URL builder, and fallback behavior is identical across the UI and CLI, with transport-level tests for error, empty-result, featured-feed, keyed and sticker fallback paths. A superseded search drops queued thumbnails at once; a request already in flight ends at the preview timeout. Previews reuse connections instead of creating an agent per image.

## 42. Opt-in, capability-aware Space-swipe language switch

**Context.** Top open-source keyboards offer a Space-bar swipe to change language. Kibo already used long Space drags to move the cursor and already had a language cycle over `keyboard.input_languages`.

**Decision.** `keyboard.space_swipe_language` (default off) turns a long horizontal Space drag (at least 48 px and longer than its vertical drift) into a language step. Direction is physical: right cycles forward to the next language and left goes backward to the previous one, also in right-to-left interfaces, matching the swipe motion rather than the interface direction. The gesture only takes over when `KeyboardApp::can_switch_language` is true: two or more configured input languages, or no configured list with a system layout adapter, and never while a custom layout is active. Otherwise the same drag keeps moving the cursor and shows no error. Cycling logic lives in `domain::gesture::cycle_input_language` so it is unit-tested; external desktop layout adapters only expose "next", so they always step forward.

**Consequences.** Users with one language, a custom layout or no layout adapter lose nothing by enabling the setting. The toolbar still exposes the existing one-touch private mode as the opt-in `private` item (`TOOLBAR_IDS`), hidden until listed. A drag suppresses the repeat timer and release tap in `rows/gestures.rs`, so swiping Space or Backspace never types extra keys.
