# Hardware check list (real desktop and touch screen)

The Sway and X11 suites run headless in WSL2 and count as simulated
verification only. Use this list on a physical Linux machine and write down
the desktop (KDE Plasma, Sway, GNOME or X11), the display scale and the touch
hardware for each run. Mark each line pass or fail and attach a screenshot for
each failure.

## 1. Install and start

- [ ] Build from a clean checkout with `bash scripts/check-product.sh`.
- [ ] Install with `bash scripts/install.sh` (or run `cargo run -p kibo-app --release`).
- [ ] `kibo doctor` reports the session type, backend, layer shell or X11
      hints, clipboard watcher and tray state; no line says `ok` when the
      capability is missing.
- [ ] Start `kibo` on the real session. The keyboard appears at the bottom
      without taking focus from the active window.
- [ ] `kibo show`, `kibo hide`, `kibo toggle`, `kibo quit` work.
- [ ] Tray icon (if the desktop shows StatusNotifierItem) opens the same
      commands.
- [ ] Type into a browser address bar, a terminal, a text editor and a
      password field. Focus must stay in the application in all four cases.

## 2. Physical keyboard and desktop checks

- [ ] Every key of the active layout types the shown character (Latin and
      Arabic layouts, Shift level, Caps Lock, AltGr characters on a European
      layout).
- [ ] Ctrl, Alt, Super and Shift work one-shot and locked; a double tap locks
      the modifier; a second Shift tap within 400 ms locks Caps Lock; a
      second Shift tap after more than 400 ms cancels Shift instead of locking
      Caps Lock.
- [ ] Hiding or closing Kibo clears every modifier (no stuck Ctrl, Alt,
      Super or Shift in any application).
- [ ] Space, Backspace, Delete and the arrow keys repeat while held.
- [ ] Long-press on a key with alternates opens the bubble and the chosen
      symbol is typed; disabling `long_press.enabled` removes the delay.
- [ ] The Fn page sends F1–F12; Esc, Tab, arrows, Delete, Home, End, PageUp
      and PageDown work in a terminal and an editor.
- [ ] Words typed with `keyboard.suggestions` on show three slots; accepting
      a suggestion inserts only the missing letters; Arabic suggestions
      replace wrong hamza/yeh/teh-marbuta spellings correctly.
- [ ] Leave a word untouched for more than 5 seconds and keep typing: no
      suggestion appears from the tail of the word until a space or
      punctuation is typed (`somethe` check). Type a space and then a word
      again: suggestions return.
- [ ] Turn `keyboard.autocorrect` on: `teh` + `.` becomes `the.`; one
      Backspace restores `teh`; a second Backspace deletes a letter.
- [ ] `kibo set key_height 56` makes the keys taller and the window taller;
      `kibo set key_height 44` restores it. The Ctrl, Alt and Super keys sit
      in the space row; Esc sits in the navigation row.
- [ ] Edit `~/.config/kibo/config.json` by hand while Kibo runs (for example
      change `font_size`), then change another setting from the settings
      window: the hand edit survives.
- [ ] Open the settings window and change theme, font size, key height,
      opacity, margins, number row and long-press delay; each applies at
      once and the window is usable with the on-screen keyboard.

## 3. Clipboard

- [ ] Copy text in another application; open the clipboard page: the entry
      appears without Kibo taking focus. Clicking it types the text.
- [ ] Copy text, wait, then confirm `~/.local/share/kibo/clipboard.json` does
      not contain the copied text and `~/.local/share/kibo/clipboard.key` has
      mode 600 (`stat -c '%a'`).
- [ ] `kibo clipboard list` does not show the unpinned copy by default (it is
      in memory only and expires after one hour).
- [ ] Hold an entry, choose Pin: the entry stays marked with a pin and
      survives a Kibo restart; unpin it and restart: it is no longer on disk.
- [ ] `kibo clipboard persist on`, copy a new text, `kibo clipboard list`
      shows it; restart Kibo: it is still there. `kibo clipboard persist off`
      removes unpinned items from disk again.
- [ ] Copy a password from a password manager on KDE: it is skipped. Other
      password managers are not detected yet; report your manager.
- [ ] `kibo clipboard-window` opens the focused manager; search, edit, add
      pinned, pin/unpin, delete and clear unpinned work with the on-screen
      keyboard; close it and check that focus returns.
- [ ] Copy and paste a large text (more than 100 kB) in a browser and an
      editor without freezing Kibo.

## 4. Touch screen

- [ ] Tap keys: each tap types exactly one character; no key stays active.
- [ ] Long-press a key with alternates (hold about 400 ms): the bubble opens;
      slide to an alternate or tap it; the base key is not typed. No focus
      change.
- [ ] Hold space, Backspace, Delete and an arrow key: they repeat; the key
      stops repeating on release.
- [ ] Drag the grip at the bottom of the window: the keyboard moves (or its
      margin changes) and typing still lands in the focused application.
- [ ] Open the clipboard page by touch, hold an entry, choose Pin and Delete.
- [ ] Check a keyboard height that is comfortable for your screen
      (`key_height` 32 to 64) and report the value you use.
- [ ] Rotate or resize the display while Kibo is open and report if the
      keyboard stays anchored to the bottom edge.

## 5. Desktops

- [ ] KDE Plasma Wayland: keyboard appears without stealing focus; typing,
      layout switching, tray and clipboard work. Note any KWin-specific
      problem (input method, layer shell, virtual keyboard).
- [ ] Sway: the whole Sway suite plus the checks above.
- [ ] X11 (any window manager): the whole X11 suite plus the checks above;
      note whether the window manager honors `_NET_WM_STATE_ABOVE` and the
      no-focus hint.
- [ ] GNOME Wayland: report what works and what does not (portal/libei is
      not implemented yet; expected status is `unsupported`/`partial`).

## 6. Report template

```text
Desktop:            (KDE Plasma / Sway / GNOME / X11 + WM)
Kibo commit/tag:
Display:            (resolution, scale)
Touch hardware:     (model, or "none")
Session:            (Wayland / X11)

Item                          Result   Notes / screenshot
----------------------------  -------  ---------------------------------
...                           pass/fail
```

Known limits at this commit: no KBoard features yet (input-method spike,
typing engine, swipe typing, emoji categories, new settings pages), no
portal/libei injection, no GNOME layer shell, no `.deb` or AppImage, and the
profanity/autocorrect word lists are small (see `docs/PROJECT_STATUS.md`).
