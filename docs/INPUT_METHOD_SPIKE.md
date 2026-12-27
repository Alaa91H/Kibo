# K1 — Input-method spike report (2026-12-27)

Goal: find out whether Kibo can show automatically when a text field is
focused and read surrounding text / content purpose (password fields), as
KBoard does on KDE Plasma.

Reference: KBoard commit `5988781c8ad207cbcb4b1868e92897cb771ff18c`
(`../KBoard-ref`, read-only), files `src/platform/inputmethod.cpp`,
`inputmethod_p.h`, `inputcontext.cpp`, `inputpanelintegration.cpp`,
`qwaylandinputpanelshellintegration.cpp` and `src/config/kwin/activeapp.js`.
The license gate was approved by the user on 2026-12-27 (the combined work is
GPL-3.0-only from this point).

## What the reference does

- KBoard is a Qt 6 / KWayland client. It binds the KWin-specific
  `zwp_input_method_v1` protocol: KWin calls `activate(context)` when a text
  field gains focus and `deactivate` when focus leaves. The context sends
  `content_type(hint, purpose)`, `preferred_language`, `surrounding_text` and
  `reset`, and accepts `commit_state` / `invoke_action`.
- The keyboard window is an input-panel surface (`zwp_input_panel_surface_v1`,
  role `input_panel`) made with QtWayland private classes
  (`qwaylandinputpanelsurface.cpp`, `qwaylandinputpanelshellintegration.cpp`).
- Key presses go through the context on Wayland, or through KWin's
  `org_kde_kwin_fake_input` (`FakeInput::sendKey`) for shortcuts. X11 uses
  XTest.
- Sway and Hyprland use the upstream `zwp_input_method_v2` protocol instead
  of KWin's `v1`; KWin itself does not implement `v2` for third-party
  keyboards today.

## Findings

| Question | Answer |
|---|---|
| Can GTK4 show an input-panel surface on KWin? | No. GTK4 4.14 has no input-panel role and no `zwp_input_method_v1` or `v2` client API. `gtk4-layer-shell` provides `zwp_layer_shell_v1` surfaces only, which KWin shows as normal layers but does not treat as the on-screen keyboard (no auto-show, no surrounding text). |
| Can the current Rust app use `zwp_input_method_v2` on Sway/Hyprland without changing the UI library? | Not with GTK4 alone. The protocol needs a raw `wayland-client` connection separate from GDK's connection (GDK4 does not expose its `wl_display`), plus an input-method keyboard grab. It is technically possible as a side channel, but text would be committed through the protocol, not through Kibo's existing virtual-keyboard/XTest injector, so the injection worker, tests and keyboard focus checks would need a second path. |
| Does the KWin `fake_input` path work from GTK4? | Only by opening a second Wayland connection and binding `zwp_input_method_v1` / fake-input there; this is KWin-specific and does not help Sway or X11. |
| Does Sway (headless, WSL2) support either protocol? | Sway 1.9 advertises `zwp_input_method_v2` without `zwp_input_method_v1`; no `zwp_input_panel_surface_v1` exists in Sway. GTK4 cannot bind it, so Kibo keeps its layer-shell + `zwp_virtual_keyboard_v1` path there. |
| What about X11? | Unchanged: XTest injection, window-manager hints, no input-method protocol. |

## Alternatives and costs

| Option | What it gives | Cost / risk | Recommendation |
|---|---|---|---|
| A. Keep layer-shell + virtual keyboard (current) | Works on Sway, Hyprland (wlroots) and X11; no focus stealing; no root; all existing tests stay valid | No auto-show on field focus, no surrounding text, no content-purpose detection | Keep as the default and fallback |
| B. Switch the UI to Qt 6 + KWayland (`zwp_input_method_v1` / input panel) | Same behavior as KBoard on KWin: auto-show, surrounding text, password-field learning off | Rewrite of the whole GTK4 UI (rows, settings, clipboard manager), new Qt/KDE Frameworks build dependency, loses the small Rust-only build; Sway/Hyprland still need v2 | Not worth it for one compositor family |
| C. Add a Rust `wayland-client` input-method-v2 side channel for wlroots | Auto-show and surrounding text on Sway/Hyprland | Needs a second Wayland connection, input-method grab, text commit path, compositor takeover; conflicts with virtual-keyboard while active; new tests need a compositor that supports v2 text input | Possible later, independent of the UI toolkit |
| D. RemoteDesktop portal + libei for KDE and GNOME | Injection on GNOME/KDE Wayland without uinput | User consent dialog per session, portal support varies, no surrounding text; needs a portal dependency | Best next step for KDE/GNOME support (K9) |
| E. AT-SPI for content purpose | Detect password fields and focused text without protocol changes | Accessibility bus opt-in, not present in every app (Chromium/Qt need flags), cannot make the keyboard auto-show | Use as a privacy guard only, not for auto-show |

## Decision

K1 closes as a spike with **no UI library change**. Option A stays the
default. Option D (portal/libei) and Option C (input-method-v2 side channel)
are recorded as separate work items for K9; neither is implemented in this
change. Kibo keeps its limits: no focus stealing, no root, no `uinput`, no
learning in password fields (Kibo never learns raw keystrokes anyway).

## What was not verified

- Real KWin/Plasma 6, Hyprland and GNOME sessions (only headless Sway 1.9 in
  WSL2 is available here).
- A real KWin `zwp_input_method_v1` bind from a GTK4 window (rejected from
  the API documentation and the reference source; not run on KWin).
- Latency of an input-method-v2 side channel.
