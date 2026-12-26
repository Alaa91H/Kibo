# Kibo

Kibo is a virtual keyboard and translator for Linux desktops, written in Rust with GTK4.
It types into the focused application without taking keyboard focus away, follows the active system layout (including Arabic), and runs on Wayland (wlroots) and X11.

[![CI](https://github.com/Alaa91H/Kibo/actions/workflows/ci.yml/badge.svg)](https://github.com/Alaa91H/Kibo/actions/workflows/ci.yml)
[![License: GPL-3.0-or-later](https://img.shields.io/badge/license-GPL--3.0--or--later-blue.svg)](LICENSE)

## Status

Current release: **0.1.0**. See [docs/PROJECT_STATUS.md](docs/PROJECT_STATUS.md) for the full status snapshot and known limitations.

| Milestone | Scope | Status |
|---|---|---|
| Phase 0 | Feasibility spikes for injection, overlay windows, tray, clipboard, input source | Complete |
| M1 | Product core: GTK4 keyboard, Wayland/X11 backends, layout switch, CLI, `doctor`, tray | Complete |
| M2a | Numbers/symbols page, emoji picker, clipboard history | Complete |
| M2b | Control keys: Tab, Left, Right, Delete | Complete |
| M2c | Translation engine and `kibo translate` CLI | Complete |
| M2d | In-window translation panel (free online services only) | Complete |
| M3a | Writing aid: local word-completion suggestions (English + Arabic) | Complete |
| M2/M3 remaining work, voice input | Settings, autocorrect/grammar, Up/Down keys, voice input, more desktops | Planned |

## Features

- **Virtual keyboard window** — GTK4 window built from the active XKB layout, with a Shift latch, Backspace/Enter, a drag handle, and `show` / `hide` / `toggle` / `quit` commands over D-Bus (single instance).
- **No focus stealing** — Wayland layer-shell (`keyboard_mode=none`) on wlroots; on X11, `WM_HINTS.input=False`, no `WM_TAKE_FOCUS`, utility/above hints, and the previously focused window is restored after the first map.
- **Text injection** — `zwp_virtual_keyboard_v1` on Wayland, XTest on X11. Arabic presentation forms (lam-alef) are decomposed to logical characters, and harakat are sent with Shift.
- **Layout switching** — Sway IPC and X11 XKB groups; the language button switches the system layout, and rows rebuild for the new layout.
- **Pages** — `123` numbers and symbols, an emoji picker (32 emoji), and clipboard history (last 8 text entries, in memory only).
- **Control keys** — Tab, Left, Right and Delete on a fourth row of the letters page.
- **Translation (online only)** — MyMemory (default) or a LibreTranslate server URL you configure. Network use requires explicit consent. No local translation engine and no model downloads.
- **Translation panel** — toolbar button opens an in-window panel with editable text, target-language picker, direction swap, Translate and Close buttons. The result is typed into the focused application.
- **Word suggestions** — a fixed three-slot bar above the keys shows up to three completions for the word typed on Kibo, from built-in English (305 words) and Arabic (279 words) lists. Accepting a suggestion types only the missing letters.
- **CLI** — `kibo doctor [--json]` reports platform capabilities as `supported`, `partial` or `unsupported` with a reason for each feature.
- **Bilingual UI** — Arabic and English interface strings.

## Architecture

| Path | Contents |
|---|---|
| `crates/kibo-core` | Pure logic: keysyms, XKB layout, config, pages, clipboard history, translation helpers, word suggestions |
| `crates/kibo-platform` | Linux integration: injection (Wayland vkbd, X11 XTest), capability probe and doctor, input source adapters, clipboard watchers, network translation providers, tray |
| `crates/kibo-app` | The `kibo` binary: GTK4 window, pages, Shift, language button, translation panel, suggestion bar, drag, i18n |
| `spikes/` | Phase 0 feasibility prototypes and test harnesses (not part of the product workspace) |
| `docs/` | Project status, architecture, roadmap, decisions, session log |
| `scripts/` | Environment setup, checks and integration test suites |

See [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md) for details.

## Build and run

Requirements: Linux with Rust stable, GTK 4.14+, `libxkbcommon`, Wayland and X11 development libraries, and `gtk4-layer-shell` 1.3.0. Ubuntu 24.04 does not package `libgtk4-layer-shell-dev`, so the helper script builds it from source. On Windows, use WSL2 with Ubuntu 24.04.

```bash
# One-time environment setup (root required, WSL2 Ubuntu 24.04)
sudo bash scripts/wsl-provision.sh
sudo bash scripts/wsl-install-layer-shell.sh

# Full check: formatting, Clippy with warnings denied, unit tests, debug build
bash scripts/check-product.sh

# Build and run
cargo build -p kibo-app
./target/debug/kibo
```

### Commands

| Command | Purpose |
|---|---|
| `kibo` / `kibo show` | Show the keyboard (starts the single instance if needed) |
| `kibo hide` / `kibo toggle` / `kibo quit` | Hide, toggle or quit the running instance over D-Bus |
| `kibo doctor [--json]` | Report platform capabilities and feature status with reasons |
| `kibo translate ...` | Translate text through the configured online provider |
| `kibo --version` | Print the version (release builds take it from the git tag) |

### Pages

The toolbar has buttons for `123` (numbers and symbols), `😀` (32 emoji) and `📋` (clipboard history); pressing an open page button returns to the letters page.

- **Clipboard** — watched without focus through `wlr-data-control` on Wayland or XFixes on X11. The last 8 text entries are kept in memory, newest first, without duplicates. Text longer than 2000 characters is refused with a message; X11 large transfers (`INCR`) are refused with an explicit error. Clicking an entry types its text; multi-line text sends Enter between lines and turns tabs into spaces.
- **Emoji** — a fixed curated list, without search or categories yet.
- **123** — Western digits and ASCII symbols with `⌫` on the third row, plus space and `⏎`.

### Control keys

A fourth row on the letters page only: `⇥` (Tab), `←` (Left), `→` (Right), `⌦` (Delete). They are sent as real key events through the same path as `⌫` and `⏎` (Wayland keymap `us`, X11 XTest), so they work while focus stays in the application. Up/Down and key repeat are not implemented yet.

### Word suggestions

A three-slot bar above the keys is always present inside the window (empty slots are insensitive) so the window height never changes. Suggestions come from a small built-in local word list (305 English, 279 Arabic words), with no network access, no keystroke log and no reading of the target application.

- Prefix length is at least 2 characters; up to 3 suggestions are shown, longest first, then alphabetically.
- Latin text is matched case-insensitively; Arabic is matched exactly after ignoring harakat and tatweel.
- Example: `hel` → `helpful`, `hello`, `help`; `مرح` → `مرحبا`.
- Accepting a suggestion types only the missing letters through the normal injection path (no clipboard and no Enter). The suffix follows the typed case: `Hel` + `hello` → `Hello`, `HEL` + `hello` → `HELLO`, mixed case `hEL` gives `hELlo`.
- The tracked word comes from Kibo key presses only; it ends on space, punctuation, emoji, control keys, page changes, layout changes and opening or closing the translation panel. Backspace over an Arabic diacritic removes only the mark.
- Set `keyboard.suggestions` to `false` in the configuration to disable the bar.

Autocorrect, grammar checking, spell checking and a personal dictionary are not implemented yet.

### Translation

Translation uses free online services only: **MyMemory** (default, no API key) or a **LibreTranslate** server URL that you configure. There is no local translation engine and no model download. Network providers never send anything without explicit consent: set `translation.network_consent` to `true` in the configuration (persistent consent), or pass `--allow-network` for one CLI call. Setting `"provider": null` disables translation with a clear message.

**In-window panel** — the `🌐` toolbar button opens a panel with the target language, an editable text buffer, and Translate and Close buttons. While the panel is open, key clicks edit the panel buffer instead of the focused application. `⏎` or Translate sends the text to the configured service on a background thread and types the cleaned result into the focused application without pressing Enter and without touching the clipboard. The panel requires `translation.network_consent=true` and shows a clear message on any error. Editing the text, changing the target or swapping direction cancels an in-flight request; closing the panel discards any late reply. The target button (`→ XX`) opens a 16-language picker page and saves the choice in `config.json`; the swap button (`⇄`) switches the translation direction, clears the buffer and fails with a clear message when the source cannot be determined. A manual source picker, language search, preview and undo are not implemented yet.

**Command line**

```bash
# Free default provider MyMemory (no API key; requests split at 450 bytes; consent required)
kibo translate --allow-network --to ar "Hello world"

# Custom LibreTranslate server (HTTPS for remote hosts; HTTP only for localhost)
kibo translate --provider libretranslate --url https://translate.example --allow-network --to en "مرحبا بالعالم"

# Text from stdin, JSON output with provider and languages
printf 'نص من لوحة' | kibo translate --provider mymemory --allow-network --to en --json
```

- The `auto` source detects Arabic versus Latin script locally only; any other script needs `--from`.
- Any network provider needs explicit consent: `--allow-network` for the current call or `translation.network_consent=true` in the configuration. Without it, the command refuses before sending any request.
- Replies are treated as untrusted data: newlines become spaces, control characters are removed, whitespace is collapsed, the output is capped at 5000 characters, the timeout is 8 seconds, and HTTP redirects are refused. No translation history is stored.
- `doctor` reports `translation` as `partial` (online services only, no local engine).

## Configuration

`$XDG_CONFIG_HOME/kibo/config.json` (default `~/.config/kibo/config.json`). All fields are optional:

```json
{
  "keyboard": {
    "side_margin": 24,
    "bottom_margin": 24,
    "always_on_top": true,
    "layout_override": null,
    "suggestions": true
  },
  "translation": {
    "provider": "mymemory",
    "libretranslate_url": null,
    "source": "auto",
    "target": "en",
    "network_consent": false
  }
}
```

- `side_margin`, `bottom_margin` — initial position (layer-shell margins on Wayland, starting position on X11).
- `always_on_top` — applies on X11 (`_NET_WM_STATE_ABOVE`); on Wayland the window always sits in the `top` layer.
- `layout_override` — XKB layout name used instead of the system layout (for example `"ara"`).
- `suggestions` — show the word-suggestion bar (default `true`).
- `translation` — settings for the CLI and the panel: `provider` (`mymemory`, `libretranslate`, or `null` to disable), `libretranslate_url`, `source` (`auto` or a language code), `target`, and `network_consent` (default `false`).

Saving is atomic (temporary file then rename), validates values, keeps unknown top-level fields, and refuses to overwrite a corrupt configuration file.

## Testing

```bash
bash scripts/check-product.sh     # fmt, clippy -D warnings, unit tests, debug build
bash scripts/check-spikes.sh      # Phase 0 spikes: fmt, clippy, tests
bash scripts/test-m1-sway.sh      # headless Sway end-to-end suite
bash scripts/test-m1-x11.sh       # Xvfb + Openbox end-to-end suite
bash scripts/test-translate.sh    # translation CLI against a local mock server
```

Integration suites need a prepared WSL2 Ubuntu 24.04 environment with Sway, grim, wl-clipboard, xdotool, Xvfb, Openbox and xclip. They write logs to `target/test-logs/` (ignored by git). Results of the latest run are summarised in [docs/PROJECT_STATUS.md](docs/PROJECT_STATUS.md).

## Platform support

| Environment | Injection | No-focus window | Layout switch | Tray | Clipboard | Status |
|---|---|---|---|---|---|---|
| Sway / wlroots Wayland | `zwp_virtual_keyboard_v1` | layer-shell (`top`, `keyboard_mode=none`) | Sway IPC | StatusNotifierItem (mock watcher tested) | `wlr-data-control` | Verified (simulated) |
| X11 | XTest | `WM_HINTS.input=False`, ABOVE, UTILITY; first-map focus restore; hide via ICCCM iconify | XKB groups | StatusNotifierItem (mock watcher tested) | XFixes CLIPBOARD (`INCR` refused) | Verified (simulated) |
| GNOME Wayland | Not implemented (RemoteDesktop portal / libei needed) | — | — | — | partial | Unverified |
| KDE Wayland / Hyprland | Not implemented | — | — | — | — | Unverified |

"Verified (simulated)" means tested in WSL2 with a headless compositor (Sway 1.9) or Xvfb + Openbox. Real desktop sessions, physical keyboards, real tray hosts and touch screens are not verified yet.

## Releases

The version number comes only from git tags of the form `vMAJOR.MINOR.PATCH`. On a tag push, the CI workflow derives the version from the tag, sets the workspace package version, builds the release binary, verifies `kibo --version`, packages a tarball with a SHA-256 checksum and publishes a GitHub release. See [CHANGELOG.md](CHANGELOG.md).

## Documentation

- [docs/PROJECT_STATUS.md](docs/PROJECT_STATUS.md) — status, verification results and known limitations
- [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md) — components, data flow and platform details
- [docs/ROADMAP.md](docs/ROADMAP.md) — completed and planned work
- [docs/DECISIONS.md](docs/DECISIONS.md) — accepted design decisions
- [docs/SESSION_LOG.md](docs/SESSION_LOG.md) — development log
- [CHANGELOG.md](CHANGELOG.md) — release history
- [AGENTS.md](AGENTS.md) — repository guidelines

## License

GPL-3.0-or-later. See [LICENSE](LICENSE).
