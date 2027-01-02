# Design Decisions

Short records of the decisions that shape Kibo. Each entry states the context, the decision and its consequences.

## 1. GTK4 with native window hints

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

## 4. GPL-3.0-only and consolidated notices

**Context.** Kibo shares behavior and data formats with GPL-3.0 projects and bundles third-party data.

**Decision.** License the workspace and crates under GPL-3.0-only. Record all third-party ports, data, fonts, dictionaries, sounds and licenses in `THIRD_PARTY_NOTICES.md`, and enforce the dependency license and source policy in `deny.toml`.

**Consequences.** Redistributions remain free software under the same license, and third-party data notices live in one maintained file instead of scattered source notes.

## 5. Lenient, atomic configuration and live reload

**Context.** Users edit `config.json` by hand and offline CLI commands write it while the app runs.

**Decision.** Validate each field independently, fall back to defaults for rejected values, report rejected field names, preserve unknown top-level fields, save atomically and refuse to overwrite a corrupt file. Keep the reload logic in `watch/config_reload.rs` with `file_stamp::of`; on each watcher tick compare the file stamp, validate a changed file with `Config::from_json_report`, refuse files with invalid fields (`VKBD config reloaded=false`), and for a valid config replace the running state, refresh runtime/styles/rows/caches and reapply the active app rule.

**Consequences.** Manual and CLI edits survive live changes without a restart; invalid external files cannot silently reset running settings.

## 6. Privacy boundary and log hygiene

**Context.** A keyboard sees everything typed, so storage, logs and network use must stay minimal and explicit.

**Decision.** Do not log keystrokes or translations. Store only accepted-word usage counts, the personal dictionary, emoji preferences and encrypted clipboard history under `$XDG_DATA_HOME/kibo/` with owner-only permissions. `engine::Session` implements a `Sensitive` policy gate that disables learning, suggestions, clipboard capture, network, sounds, haptics, key preview and grammar hints, clears transient text, probes, undo and worker state, and drops late voice work. The desktop toolbar exposes configured items only; the opt-in `private` toolbar item toggles one-touch private mode with an active highlight. `kibo wipe [--yes]` removes validated data and config roots.

**Consequences.** Clipboard history can be paused, persisted, expired or cleared, and password-marked clipboard offers are skipped. Runtime logs redact key labels, typed text, bubble and alternate text, suggestion and autocorrect text, layout-editor values, sensitive settings and config paths. `KeyboardApp` owns a GTK-free `TransientState` with one `clear()` path for private-mode cleanup.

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

**Decision.** Combine built-in word lists, frequency and n-gram tables, learned usage, a personal dictionary, profanity filtering, Arabic spelling folding, bundled Hunspell English/Arabic dictionaries and local autocorrect, nearby-key, middle-slot, next-word and grammar helpers in `domain` and `engine`. `engine::Session` consumes only Kibo key presses and cares about words, buffers, next-word context, page/modifier state, suggestions, undo and policy through typed contract events, revision handling and a deterministic `TestHost`.

**Consequences.** Writing aids work offline and never read the target application. Learned data is optional and owner-only; autocorrect changes record a one-step Backspace undo.

## 13. Embedded 75-language interface

**Context.** The keyboard should be usable in many languages without external translation files.

**Decision.** Embed JSON catalogs (`data/i18n/<code>.json`) into `Strings` with English fallback and RTL layout for Arabic-script languages and Hebrew; keep user-visible strings in the catalogs. Writing-style names and toolbar item labels come from the catalog.

**Consequences.** All locale catalogs are compiled into the binary; secondary windows inherit the same locale and direction. Editable fields follow their own first strong letter through `text_dir`, while identifier fields stay left-to-right. Secondary windows mirror through one `app::interface_direction` helper feeding GTK's default direction.

## 14. Custom layouts and the layout editor

**Context.** Some users need key arrangements that XKB does not describe.

**Decision.** Allow a validated JSON layout in `keyboard.layout_file` (up to 8 rows × 16 keys) with a focusable drag-and-drop editor that can swap, edit, add and delete keys and rows, save under `<config>/layouts/` and apply immediately. Letter arrangements (`keyboard.letter_layout`: auto, QWERTY, QWERTZ, AZERTY, Dvorak, Colemak, Arabic keyboard, Arabic alphabetical) re-order every matching Latin/Arabic-script layout while keeping extra letters.

**Consequences.** Saved layouts reload when the file changes, and custom layouts control rows and digit styling while blocking system layout switching.

## 15. Voice, haptics, gamepad, GIF and stickers stay external

**Context.** Speech models and device integrations add large dependencies and hardware assumptions.

**Decision.** Keep voice transcription in external `whisper-cli` (the app can install the official Windows engine and download `tiny`, `base` or `small` models on demand), recording through WinMM on Windows or PipeWire/PulseAudio/ALSA tools on Linux, haptics through `fbcli`, gamepad through Linux evdev, and GIF and sticker search through free public keyless HTTP endpoints (gifs.so for GIFs, GifSnap for GIFs and stickers, StickersAPI for stickers) with optional keyed providers (KLIPY, GIPHY, custom endpoint) and the CLI.

**Consequences.** The default install stays small and the GIF and sticker tabs fill themselves without registration or API keys (Tenor is not used). Keyed providers stay opt-in with their own keys, and WebP media is skipped because the Windows image loader cannot decode it. GIF search works inside the emoji page and copies the animated file plus link on Windows; online stickers download and paste as image files. Local stickers come from the user's `kibo/stickers` folder, picker, clipboard, dropped files and drag-and-drop.

## 16. Tag-only versioning and unified packaging

**Context.** Hardcoded versions drift across manifests and packages.

**Decision.** Derive the version only from `vMAJOR.MINOR.PATCH` tags; keep `0.0.0` in the repository; update `Cargo.toml` and all workspace crate entries in `Cargo.lock` together from the tag. Use one CI workflow with a single version job that passes the tag-derived version to every package job, and a tag-gated release job that uploads artifacts, one `SHA256SUMS` file and release notes taken from the matching `CHANGELOG.md` section (updating an existing release if one exists).

**Consequences.** Packages from one tag always report that tag's version, and only tag pushes publish releases while branch and pull-request runs validate health. `packaging/flatpak/cargo-sources.json` mirrors `Cargo.lock` for offline Flatpak builds.

## 17. Windows and macOS ports without layer-shell

**Context.** Windows and macOS have no wlr-layer-shell or X11, and their package managers do not provide `libxkbcommon`.

**Decision.** Keep GTK4 and the shared UI, embed generated key rows for non-Linux builds, and add cfg-gated platform modules: Win32 `SendInput`, clipboard polling, foreground-window lookup, WinMM voice capture and work-area lookup on Windows; CoreGraphics `CGEvent` and `pbpaste`/`pbcopy` on macOS. Set a no-activate tool window on Windows and a floating `NSWindow` on macOS. On Windows keep the keyboard above the taskbar by default (`above_taskbar`), detect text fields for `show_on_input` (mouse-button polling backs up the mouse hook and clicks on Kibo windows are ignored), and optionally hide on physical keyboard input (`hide_on_physical_key`, ignoring injected Kibo keys). Native Windows tray (`Shell_NotifyIconW`), close-to-background, `--minimized` startup, named mutex/named pipe single-instance commands and a per-machine Inno Setup 7 installer into `C:\Program Files\Kibo` with optional startup task, shortcuts and an uninstaller that stops a running tray instance complete the Windows integration.

**Consequences.** The desktop app compiles and packages for Windows and macOS without Linux libraries; focus behaviour is best-effort and macOS needs Accessibility permission. Layout switching on Windows/macOS remains unavailable.

## 18. Standalone Android IME without Gradle or AndroidX

**Context.** Android packaging must stay reproducible with the existing release tooling and include all architectures in one artifact.

**Decision.** Implement the Android keyboard as a pure Java `InputMethodService` with a custom Canvas view, and build it with `aapt2`, `javac`, `d8`, `zipalign` and `apksigner` into one universal APK (minSdk 21, targetSdk 35). Split the implementation into neutral classes `KeyboardView`, `Layouts`, `Renderer`, `Icons`, `Popup`, `ImeService`, `ImeStatus`, `ClipboardStore`, `EmojiData`, `Strings`, `InputModes` and `MainActivity` under the stable package `io.github.alaa91h.kibo`; `scripts/build-android.sh` runs pure-JVM `*Test` classes such as `InputModesTest` before packaging. `ImeService` switches the letter-page comma key to `@` for email fields and `/` for URL fields, skips clipboard history capture for password and `IME_FLAG_NO_PERSONALIZED_LEARNING` fields, and resets input mode on finish; layout caches are keyed by mode and language.

**Consequences.** No Gradle daemon, AndroidX dependency or per-ABI split is needed. The Android app provides the on-screen keyboard, local clipboard history, text-editing arrows, emoji/kaomoji picker and launcher setup screen without the desktop writing aids, tray or voice features.

## 19. Fixed key geometry and separate suggestion strip

**Context.** Resizing the keyboard whenever suggestions appear shifts the target window and breaks typing rhythm.

**Decision.** Keep key rows in fixed positions and place suggestions in a separate non-focusable `ApplicationWindow` above the toolbar; add the optional new-line key directly before Enter. The equal-sized keyboard window defaults to 461×350 with a 350 px minimum; expanded mode grows up to 40% of screen height anchored at the bottom centre and restores the configured size and previous position when collapsed.

**Consequences.** Showing or hiding suggestions does not change keyboard geometry; mouse wheel and page keys turn emoji and clipboard pages without widening the keyboard. On X11 both suggestion strip and translation bar are `_NET_WM_WINDOW_TYPE_DOCK` windows with hints applied before first map and placement caches invalidated on hide.

## 20. Grouped emoji skin tones, similar Arabic letters and official assets

**Context.** The keyboard grid must stay readable while still exposing variants, and packagers need one consistent application identity across platforms.

**Decision.** Group skin-tone variants under their base emoji with a pinned tone selector, and group similar Arabic letters in the shared long-press popup with a visible selection highlight. Use one dark minimal keyboard icon master for Linux SVG, Windows `.ico`, macOS `.icns` and the Android vector drawable `ic_launcher.xml`. Bundle `data/fonts/ColorEmojiFont-Regular.ttf` (Noto Color Emoji 2.055, OFL 1.1) under the family `Color Emoji Font`, register it before GTK font maps are created, resolve platform colour emoji fonts on Windows and macOS and hide emoji glyphs the available fonts cannot render.

**Consequences.** The grid shows one base emoji per variant family, the pinned tone survives restarts, and the popup opens directly above the held key. Emoji keys, tabs, chips, popups and suggestions render in colour without relying only on system emoji fonts.

## 21. Unified compact keyboard layout

**Context.** Desktop and Android had different key rows and toolbars, and the product needs one compact, consistent keyboard matching the Gboard dark reference.

**Decision.** Share one visual and row system across desktop and Android: black background, `#1e1e22` keys, `#3d5a63` special keys, white labels, a wide Space bar showing the active language name, pill-shaped outer bottom keys, a 1–0 number row on letter pages, QWERTY/QWERTZ rows with Shift and Backspace, Arabic 11/11/10 rows with Backspace and no Shift (Shift appears only on layouts with cased letters), two symbol pages (`?123` and `=\<`), an 8×2 long-press symbol card with a round `#9ad9f7` selection, and a toolbar mirrored in Arabic-script layouts. Android keeps six toolbar icons; desktop defaults to eight configurable icons (keypad, expand, clipboard, edit, translate, voice, emoji, settings) followed by an optional writing-style button (`keyboard.arabic_style_button`, default `true`, shown on every layout when enabled) and a fixed close (X) button that hides the keyboard, and exposes `keyboard.toolbar_items` plus a settings editor for order and visibility (Fn, phone and the opt-in `private` toggle available). Defaults: `theme = "system"`, `language = "system"`, `number_row = true`, `newline_key = false`, window 461×350, `key_height = 34`, `font_size = 22`, `hint_size = 13`, `above_taskbar = true`, `show_on_input = "always"`, `hide_on_physical_key = false`, `arabic_style = "off"`, `arabic_style_button = true`, `space_swipe_language = false`.

**Consequences.** Both keyboards look and behave the same, with fewer visual controls and consistent key placement. Android grid and emoji toolbar buttons switch internal pages, while clipboard, cursor, translate and settings invoke the IME service or open a browser/launcher. Layout changes clear all latched and locked modifiers.

## 22. Arabic writing styles

**Context.** Arabic keyboard users want tashkeel, Arabizi, elongated text, ornate word frames and dialect word choices without external apps.

**Decision.** Implement 14 `keyboard.arabic_style` values in `domain::arabic_styles`, including `arabized_english`, which transliterates Latin words into Arabic letters (dictionary, suffixes and English grapheme rules) and works on every layout. Character styles transform each key press using the tracked word length as the mark offset so tashkeel alternates across the word; word styles rewrite the completed word when space, punctuation or Enter is pressed. A dedicated style key (every Arabic-script layout) and an optional toolbar button (every layout) open a floating `GtkPopover` list (`rows/style_menu.rs`) of all styles with a check on the active row and each style name written in its own style through `preview_name`. Word-style replacement on Enter or the new-line key ends the tracked word so the next word starts fresh. Under tashkeel styles, Backspace counts trailing combining marks from the engine's raw buffer and deletes the whole styled unit. Word-style replacement suppresses the double-space rule for that same key press.

**Consequences.** Styles work offline, are available from settings, `kibo set`, the floating style list and the toolbar style button, and leave typed text unchanged when `off` is selected.

## 23. GIF providers, local suggestions and clipboard copy

**Context.** GIF search should work from the emoji page with the provider each user prefers and produce usable clipboard output.

**Decision.** `domain::gif::PROVIDERS` is the single provider table (id, label, endpoint, API-key requirement, custom-endpoint, GIF/sticker, trending and localization capabilities) for gifs.so, GifSnap, KLIPY, GIPHY, Custom and StickersAPI. Settings labels, endpoint lookup, key checks, `search_plan`, keyless fallback lists and URL builders read the same rows. `domain::gif::run_fallback` is the only fallback loop, shared by the GIF tab, sticker tab and `kibo gif search`; `platform::gif` runs it with real HTTP or an injected transport. Previews download through four worker threads with one shared HTTP agent and cancellation of superseded searches. Picking a GIF downloads the original (20 MB cap, 20 s timeout, GIF signature check); on Windows the animated file and its link are copied with a retry and link-only fallback; temporary files are removed after one day.

**Consequences.** The GIF and sticker tabs fill themselves without an API key, keyed providers remain opt-in, and a new provider touches one table row plus its URL builder. Superseded previews stop immediately while in-flight requests end at the preview timeout.

## 24. Snippets, per-app privacy rules and selective backup

**Context.** The keyboard needs user-defined text expansion, privacy controls per application and a portable backup of local data.

**Decision.** Store custom snippets in `typing.snippets` as trigger/text pairs with validation (`crates/domain/src/snippets.rs`); expansion runs after word styles and separators, before autocorrect and built-in shortcuts, and replaces `%date%`, `%time%` and `%datetime%` with local clock values, with `%%` for a literal percent sign. Manage them with `kibo snippet add|list|remove` or the Typing settings page editor (`settings_ui/snippets.rs`, `settings/snippets.rs`). Extend `AppRule` with `learning` and `clipboard` options, managed with `kibo app-rule list|set|remove` or the Typing settings rules editor (`settings_ui/app_rules.rs`, `settings/rules.rs`): `learning: false` blocks learning and usage access while the app is focused, and `clipboard: false` skips clipboard history capture. Add `kibo backup export|import` using a versioned JSON bundle where every file is hex encoded with a SHA-256 checksum; config keeps its original bytes (unknown fields survive), import validates all files and clipboard key/store pairing, stages every write before replacing targets with rollback on a failed replacement, and includes encrypted clipboard files only under `--clipboard`.

**Consequences.** Trigger overrides are explicit and predictable, privacy rules cover learning and clipboard per app without changing global settings, and backups reject modified files with mismatched checksums, missing clipboard pairs and unknown file names. An unkeyed checksum detects changes but is not a signature.

## 25. Opt-in, capability-aware Space-swipe language switch

**Context.** Top open-source keyboards offer a Space-bar swipe to change language. Kibo already used long Space drags to move the cursor and already had a language cycle over `keyboard.input_languages`.

**Decision.** `keyboard.space_swipe_language` (default off) turns a long horizontal Space drag (at least 48 px and longer than its vertical drift) into a language step. Direction is physical: right cycles forward to the next language and left goes backward to the previous one, also in right-to-left interfaces, matching the swipe motion rather than the interface direction. The gesture only takes over when `KeyboardApp::can_switch_language` is true: two or more configured input languages, or no configured list with a system layout adapter, and never while a custom layout is active. Cycling logic lives in `domain::gesture::cycle_input_language` so it is unit-tested; external desktop layout adapters only expose "next", so they always step forward. An active drag suppresses the repeat timer and release tap so swiping Space or Backspace never types extra keys.

**Consequences.** Users with one language, a custom layout or no layout adapter lose nothing by enabling the setting. The toolbar still exposes the one-touch private mode as the opt-in `private` item (`TOOLBAR_IDS`), hidden until listed.

## 26. Neutral workspace names, focused modules and current dependencies

**Context.** Product-prefixed internal names and oversized modules made review, testing and maintenance harder, and outdated dependency pins accumulated.

**Decision.** Use four role-named crates (`domain`, `engine`, `platform`, `desktop`) with facade files and focused submodules (`domain::arabic_styles/*`, `domain::gif/*`, `desktop::rows::build/*`, `desktop::settings_ui::pages/*`, `desktop::toolbar_icons/glyphs`, `desktop::voice_ui/fx`, `platform::voice/engine`, `emoji_ui/feed`, `rows/clipboard_actions`, `rows/toolbar_state`) and sibling `tests.rs` modules. Rename spike crates to neutral names (`probe`, `inject`, `overlay`, `sni`, `clip`, `inputsrc`, `atspi`) and Android classes/resources to neutral names, while keeping stable product identifiers (`kibo` binary, app ID `io.github.alaa91h.Kibo`, packages, `KIBO_*` environment variables) unchanged. Keep `Cargo.lock` committed, refresh dependencies within the declared MSRV, sync `packaging/flatpak/cargo-sources.json` with the lockfile, and enforce license, source and ban policy in `deny.toml`. Local development notes stay out of version control through Git's local exclude file.

**Consequences.** Internal code is easier to navigate, test and extend without breaking user-facing packaging or settings compatibility; the dependency refresh removes duplicate blockers (`zruntime 0.2.5`) and keeps Flatpak offline builds in step with the lockfile.
