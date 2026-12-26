# Roadmap

This roadmap lists completed work and the remaining planned items. Completed items are recorded in [CHANGELOG.md](../CHANGELOG.md); decisions are recorded in [DECISIONS.md](DECISIONS.md).

## Completed

| Milestone | Scope | Result |
|---|---|---|
| Phase 0 | Feasibility spikes: virtual-keyboard and XTest injection, overlay window, capability probe, tray icon, clipboard watcher, input source adapters, AT-SPI check | Go for all wlroots and X11 paths; GNOME/KDE portal path left as `partial` |
| M1 | Product core: GTK4 keyboard, Wayland/X11 backends, no-focus window, layout switching, CLI, `doctor`, tray, config | Working on Sway (headless) and Xvfb + Openbox |
| M2a | Numbers/symbols page, emoji picker, clipboard history | Working |
| M2b | Control keys Tab, Left, Right, Delete; navigation keys Up/Down, Home/End, PageUp/PageDown (0.2.0) | Working |
| M2c | Translation engine and `kibo translate` CLI with MyMemory and LibreTranslate providers | Working against a local mock server |
| M2d | In-window translation panel: buffer, target picker, manual source picker with Auto (0.2.0), swap, cancellation, consent | Working; online services only by design |
| M3a | Writing aid: local word-completion suggestions (English + Arabic), case-aware acceptance, config toggle | Working |
| M3b | Writing aid: personal dictionary file and `kibo dictionary` CLI merged into suggestions (0.2.0) | Working |
| 0.2.0 | Desktop integration: `.desktop` entry, SVG icon, `scripts/install.sh`, tarball share files | Working |
| Post-0.2.0 fixes (unreleased) | Background injection worker, direct X11 layout typing, lenient per-field config, shortest-first suggestions with Arabic hamza matching and replacement, clipboard password-hint skip, Shift in the translation panel | Working |

## Planned

### Writing aid (M3b–M3d)

- Autocorrect and suggestions beyond the built-in lists (optional Hunspell/Enchant integration).
- Arabic tashkeel help and common-typo rules.
- Grammar and spelling hints that never block typing.
- Optional profanity filter and an in-app personal dictionary editor.
- End-to-end tests for suggestion injection failure and for extending an accepted word.

### Keyboard and window

- Key repeat when holding a key.
- Settings window: margins, always-on-top, suggestions toggle, translation settings.
- Themes, font size and opacity.
- External layout-change watcher that refreshes rows and the tray icon.

### Translation

- Language search and favorites.
- Preview before insertion, undo of the inserted text.
- Check that the focused window is unchanged between request and insertion.
- First-use consent screen inside the panel.
- Rate-limit (HTTP 429) backoff, response cache and true cancellation of the worker request.
- Protection for sensitive fields (password fields).
- Additional free online providers.

### Voice input

- Offline voice dictation with explicit model download and no network use by default.
- Push-to-talk flow, partial results and insertion into the focused application.

### Platform and packaging

- Wayland injection for GNOME/KDE through the RemoteDesktop portal and libei.
- Hyprland input-source adapter and verification on Hyprland.
- Desktop integration packages: `.deb`, AppImage, optional Flatpak (`.desktop` file and SVG icon are done).
- AT-SPI accessibility verification with Orca.
- Verification on physical Linux desktops: Sway/KDE/GNOME, real tray hosts, Qt and Chromium on Wayland, touch screens.

### Quality

- Optional CI job for headless integration suites.
- `cargo-deny` configuration and license/dependency review.
- Broader property tests for text cleaning, chunking and word tracking.
