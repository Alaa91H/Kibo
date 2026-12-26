//! Kibo Phase 0 overlay spike (S1, S4).
//!
//! Shows a small on-screen keyboard that must stay above other windows and
//! never take keyboard focus:
//! * Wayland wlroots: `gtk4-layer-shell` on the `top` layer with keyboard
//!   interactivity set to `none`.
//! * X11: GTK4 window with `WM_HINTS.input = False`, `_NET_WM_STATE_ABOVE`
//!   and `_NET_WM_WINDOW_TYPE_UTILITY` set through x11rb on the GDK XID.
//!
//! Clicking a key button injects that key into the focused application.
//! stdin commands: `text <string>`, `key <char>`, `press-a` (activate the "A"
//! button programmatically), `move <dx> <dy>`, `quit`.
//!
//! The keyboard uses a fixed 780x300 layout so automated tests can click the
//! "A" key at the window-relative point (502, 230).

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::mpsc::{self, Receiver};
use std::time::Duration;

use anyhow::{Context, Result, anyhow, bail};
use clap::{Parser, ValueEnum};
use gtk4 as gtk;
use gtk4::glib::{self, ControlFlow};
use gtk4::prelude::*;
use gtk4::{
    Application, ApplicationWindow, Box as GtkBox, Button, CssProvider, Fixed, Orientation,
};
use gtk4_layer_shell::{Edge, KeyboardMode, Layer, LayerShell};
use x11rb::connection::Connection;
use x11rb::protocol::xproto::{
    AtomEnum, ClientMessageEvent, ConfigureWindowAux, ConnectionExt as _, EventMask, PropMode,
};
use x11rb::wrapper::ConnectionExt as _;

const APP_ID: &str = "io.github.alaa91h.Kibo.Phase0Overlay";
/// Window-relative center of the "A" test key (fixed layout below).
const KEY_A_X: i32 = 502;
const KEY_A_Y: i32 = 230;

#[derive(Clone, Copy, Debug, PartialEq, Eq, ValueEnum)]
enum Backend {
    Auto,
    Wayland,
    X11,
}

#[derive(Parser, Debug)]
#[command(name = "kibo-overlay", about = "Kibo Phase 0 overlay spike")]
struct Args {
    #[arg(long, value_enum, default_value_t = Backend::Auto)]
    backend: Backend,
    #[arg(long, default_value_t = 780)]
    width: i32,
    #[arg(long, default_value_t = 300)]
    height: i32,
    #[arg(long, default_value_t = 24)]
    margin_bottom: i32,
    #[arg(long, default_value_t = 24)]
    margin_side: i32,
}

enum Injector {
    Wayland(kibo_inject::vkbd::Vkbd),
    X11(Box<kibo_inject::xtest::Xtest>),
}

impl Injector {
    fn connect(backend: Backend) -> Result<Self> {
        match backend {
            Backend::Wayland => Ok(Self::Wayland(kibo_inject::vkbd::Vkbd::connect()?)),
            Backend::X11 => Ok(Self::X11(Box::new(kibo_inject::xtest::Xtest::connect()?))),
            Backend::Auto => bail!("backend not resolved"),
        }
    }

    fn type_text(&mut self, text: &str) -> Result<()> {
        match self {
            Self::Wayland(vkbd) => vkbd.type_text(text, Duration::from_millis(8)),
            Self::X11(xtest) => xtest.type_text(text, Duration::from_millis(60)),
        }
    }
}

struct OverlayState {
    backend: Backend,
    window: ApplicationWindow,
    a_button: Button,
    injector: Rc<RefCell<Injector>>,
    xid: Option<u32>,
    x11_pos: (i32, i32),
    wayland_side: i32,
    wayland_bottom: i32,
}

fn detect_backend(requested: Backend) -> Backend {
    match requested {
        Backend::Auto => match std::env::var("GDK_BACKEND").as_deref() {
            Ok("x11") => Backend::X11,
            Ok("wayland") => Backend::Wayland,
            _ if std::env::var_os("WAYLAND_DISPLAY").is_some() => Backend::Wayland,
            _ => Backend::X11,
        },
        other => other,
    }
}

fn inject_and_log(injector: &Rc<RefCell<Injector>>, text: &str, label: &str) {
    match injector.borrow_mut().type_text(text) {
        Ok(()) => println!(
            "OVERLAY key label=\"{label}\" codepoints={} injected=true",
            text.chars()
                .map(|ch| format!("U+{:04X}", ch as u32))
                .collect::<Vec<_>>()
                .join(",")
        ),
        Err(err) => println!("OVERLAY key label=\"{label}\" injected=false error=\"{err:#}\""),
    }
}

/// Apply X11 hints so the window stays above and never accepts keyboard focus.
fn apply_x11_hints(xid: u32) -> Result<()> {
    let (conn, screen) = x11rb::connect(None).context("x11rb connect")?;
    let root = conn.setup().roots[screen].root;
    let intern = |name: &str| -> Result<u32> {
        Ok(conn
            .intern_atom(false, name.as_bytes())?
            .reply()
            .with_context(|| format!("cannot intern atom {name}"))?
            .atom)
    };

    // WM_HINTS: InputHint (1<<0) | StateHint (1<<1), input = 0, initial_state = NormalState (1)
    let hints: [u32; 9] = [0b11, 0, 1, 0, 0, 0, 0, 0, 0];
    conn.change_property32(
        PropMode::REPLACE,
        xid,
        AtomEnum::WM_HINTS,
        AtomEnum::WM_HINTS,
        &hints,
    )?
    .check()
    .context("set WM_HINTS")?;

    let net_wm_state = intern("_NET_WM_STATE")?;
    let above = intern("_NET_WM_STATE_ABOVE")?;
    let skip_taskbar = intern("_NET_WM_STATE_SKIP_TASKBAR")?;
    let skip_pager = intern("_NET_WM_STATE_SKIP_PAGER")?;
    conn.change_property32(
        PropMode::REPLACE,
        xid,
        net_wm_state,
        AtomEnum::ATOM,
        &[above, skip_taskbar, skip_pager],
    )?
    .check()
    .context("set _NET_WM_STATE")?;

    let net_wm_window_type = intern("_NET_WM_WINDOW_TYPE")?;
    let utility = intern("_NET_WM_WINDOW_TYPE_UTILITY")?;
    conn.change_property32(
        PropMode::REPLACE,
        xid,
        net_wm_window_type,
        AtomEnum::ATOM,
        &[utility],
    )?
    .check()
    .context("set _NET_WM_WINDOW_TYPE")?;

    // _MOTIF_WM_HINTS: flags = decorations(2), decorations = 0 (no title bar/border).
    let motif_hints = intern("_MOTIF_WM_HINTS")?;
    conn.change_property32(
        PropMode::REPLACE,
        xid,
        motif_hints,
        motif_hints,
        &[2, 0, 0, 0, 0],
    )?
    .check()
    .context("set _MOTIF_WM_HINTS")?;

    // GTK advertises WM_TAKE_FOCUS, which makes the window "globally active":
    // a click then sends WM_TAKE_FOCUS and GTK focuses the overlay itself.
    // Remove it so the window is a plain "No Input" window (input=False, no
    // WM_TAKE_FOCUS) and window managers never focus it on click.
    let wm_protocols = intern("WM_PROTOCOLS")?;
    let wm_take_focus = intern("WM_TAKE_FOCUS")?;
    let reply = conn
        .get_property(false, xid, wm_protocols, AtomEnum::ATOM, 0, 64)?
        .reply()
        .context("read WM_PROTOCOLS")?;
    if let Some(values) = reply.value32() {
        let kept: Vec<u32> = values.filter(|atom| *atom != wm_take_focus).collect();
        conn.change_property32(PropMode::REPLACE, xid, wm_protocols, AtomEnum::ATOM, &kept)?
            .check()
            .context("rewrite WM_PROTOCOLS without WM_TAKE_FOCUS")?;
    }

    // EWMH: after the window is managed, state changes go through a
    // ClientMessage to the root window (_NET_WM_STATE_ADD = 1, source = pager).
    let add_event = ClientMessageEvent::new(
        32,
        xid,
        net_wm_state,
        [1, above, skip_taskbar, skip_pager, 1],
    );
    conn.send_event(
        false,
        root,
        EventMask::SUBSTRUCTURE_REDIRECT | EventMask::SUBSTRUCTURE_NOTIFY,
        add_event,
    )?
    .check()
    .context("send _NET_WM_STATE client message")?;

    conn.flush().context("flush X11 property changes")?;
    println!("OVERLAY hints xid={xid} input=false above=true type=utility decorations=0");
    Ok(())
}

fn place_x11(xid: u32, x: i32, y: i32) {
    if let Ok((conn, _)) = x11rb::connect(None) {
        let aux = ConfigureWindowAux::new().x(x).y(y);
        let _ = conn.configure_window(xid, &aux);
        let _ = conn.flush();
    }
}

fn move_by(state: &Rc<RefCell<OverlayState>>, dx: i32, dy: i32) -> Result<()> {
    let mut st = state.borrow_mut();
    match st.backend {
        Backend::Wayland => {
            st.wayland_side = (st.wayland_side + dx).max(0);
            st.wayland_bottom = (st.wayland_bottom + dy).max(0);
            st.window.set_margin(Edge::Left, st.wayland_side);
            st.window.set_margin(Edge::Bottom, st.wayland_bottom);
            println!(
                "OVERLAY moved mode=layer-shell side_margin={} bottom_margin={}",
                st.wayland_side, st.wayland_bottom
            );
        }
        Backend::X11 => {
            let xid = st
                .xid
                .ok_or_else(|| anyhow!("X11 window id is not ready"))?;
            st.x11_pos = (st.x11_pos.0 + dx, st.x11_pos.1 + dy);
            let (conn, _screen) = x11rb::connect(None).context("x11rb connect")?;
            conn.configure_window(
                xid,
                &ConfigureWindowAux::new().x(st.x11_pos.0).y(st.x11_pos.1),
            )?
            .check()
            .context("configure_window")?;
            conn.flush()?;
            println!(
                "OVERLAY moved mode=x11 x={} y={}",
                st.x11_pos.0, st.x11_pos.1
            );
        }
        Backend::Auto => bail!("backend not resolved"),
    }
    Ok(())
}

/// Let the user drag the overlay with the pointer: moving margins on
/// layer-shell, moving the X11 window position on X11.
fn attach_drag(grip: &GtkBox, state: &Rc<RefCell<OverlayState>>) {
    let drag = gtk::GestureDrag::new();
    let start_slot: Rc<RefCell<Option<(i32, i32)>>> = Rc::new(RefCell::new(None));

    let start_for_begin = Rc::clone(&start_slot);
    let state_for_begin = Rc::clone(state);
    drag.connect_drag_begin(move |_gesture, _x, _y| {
        let st = state_for_begin.borrow();
        let start = match st.backend {
            Backend::X11 => (st.x11_pos.0, st.x11_pos.1),
            _ => (st.wayland_side, st.wayland_bottom),
        };
        *start_for_begin.borrow_mut() = Some(start);
        println!("OVERLAY drag_begin start=({},{})", start.0, start.1);
    });

    let start_for_update = Rc::clone(&start_slot);
    let state_for_update = Rc::clone(state);
    // Layer-shell surfaces get pointer positions relative to themselves. Moving
    // the surface while the pointer moves would feed back into those positions,
    // so the move is committed when the drag ends, using the total offset.
    drag.connect_drag_end(move |_gesture, offset_x, offset_y| {
        let Some((start_a, start_b)) = *start_for_update.borrow() else {
            return;
        };
        *start_for_update.borrow_mut() = None;
        let ox = offset_x.round() as i32;
        let oy = offset_y.round() as i32;
        println!("OVERLAY drag_end offset=({ox},{oy}) start=({start_a},{start_b})");
        if ox == 0 && oy == 0 {
            return;
        }
        let (dx, dy) = {
            let st = state_for_update.borrow();
            match st.backend {
                Backend::X11 => ((start_a + ox) - st.x11_pos.0, (start_b + oy) - st.x11_pos.1),
                _ => (
                    (start_a + ox) - st.wayland_side,
                    (start_b - oy) - st.wayland_bottom,
                ),
            }
        };
        if (dx != 0 || dy != 0)
            && let Err(err) = move_by(&state_for_update, dx, dy)
        {
            println!("OVERLAY drag failed error=\"{err:#}\"");
        }
    });

    grip.add_controller(drag);
}

/// Build the fixed 780x300 keyboard layout and return (root fixed, "a" button, drag grip).
fn build_ui(injector: &Rc<RefCell<Injector>>) -> (Fixed, Button, GtkBox) {
    let fixed = Fixed::new();
    fixed.set_size_request(780, 300);

    // Mock top toolbar (visual only in this spike).
    let toolbar = GtkBox::new(Orientation::Horizontal, 6);
    for label in ["ترجمة", "Emoji", "حافظة", "AR", "إعدادات"] {
        let btn = Button::with_label(label);
        btn.set_focus_on_click(false);
        btn.set_can_focus(false);
        toolbar.append(&btn);
    }
    fixed.put(&toolbar, 10.0, 10.0);

    let rows: [&[&str]; 4] = [
        &["ض", "ص", "ث", "ق", "ف", "غ", "ع", "ه", "خ", "ح", "ج", "د"],
        &["ش", "س", "ي", "ب", "ل", "ا", "ت", "ن", "م", "ك", "ط"],
        &[
            "⇧", "ذ", "ئ", "ء", "ؤ", "ر", "لا", "ى", "ة", "و", "ز", "ظ", "⌫",
        ],
        &["123", "،", "مسافة", ".", "a", "⏎"],
    ];
    let mut a_button: Option<Button> = None;

    for (row_index, row) in rows.iter().enumerate() {
        let y = 58 + row_index as i32 * 50;
        let mut x = 10;
        for label in row.iter() {
            let (w, h) = if row_index < 2 {
                (58, 44)
            } else if row_index == 2 {
                (54, 44)
            } else {
                match *label {
                    "123" | "a" => (80, 44),
                    "،" | "." => (58, 44),
                    "مسافة" => (240, 44),
                    _ => (110, 44),
                }
            };
            let btn = Button::with_label(label);
            btn.set_focus_on_click(false);
            btn.set_can_focus(false);
            btn.set_size_request(w, h);
            let text: Option<String> = match *label {
                "⇧" | "⌫" | "123" => None,
                "مسافة" => Some(" ".to_string()),
                other => Some(other.to_string()),
            };
            match text {
                Some(text) => {
                    let injector = Rc::clone(injector);
                    let label_owned = label.to_string();
                    btn.connect_clicked(move |_| inject_and_log(&injector, &text, &label_owned));
                }
                None => {
                    btn.set_sensitive(false);
                }
            }
            if *label == "a" {
                a_button = Some(btn.clone());
            }
            fixed.put(&btn, x as f64, y as f64);
            x += w + 4;
        }
    }

    let a_button = match a_button {
        Some(button) => button,
        None => Button::with_label("a"),
    };

    // Dedicated drag grip at the bottom: only drags that start here move the
    // overlay, so key clicks never interfere with the gesture.
    let grip = GtkBox::new(Orientation::Horizontal, 0);
    grip.set_size_request(780, 44);
    let grip_label = gtk4::Label::new(Some("⠿⠿  drag  ⠿⠿"));
    grip_label.set_hexpand(true);
    grip_label.set_halign(gtk4::Align::Center);
    grip.append(&grip_label);
    fixed.put(&grip, 0.0, 252.0);

    (fixed, a_button, grip)
}

fn handle_command(line: &str, state: &Rc<RefCell<OverlayState>>, app: &Application) {
    let line = line.trim_end_matches(['\r', '\n']);
    if line.is_empty() {
        return;
    }
    if line == "quit" {
        app.quit();
    } else if line == "press-a" {
        let button = state.borrow().a_button.clone();
        button.emit_clicked();
    } else if let Some(rest) = line.strip_prefix("text ") {
        let injector = Rc::clone(&state.borrow().injector);
        inject_and_log(&injector, rest, "text");
    } else if let Some(rest) = line.strip_prefix("key ") {
        let injector = Rc::clone(&state.borrow().injector);
        let text = if rest == "space" { " " } else { rest };
        inject_and_log(&injector, text, "key");
    } else if let Some(rest) = line.strip_prefix("move ") {
        let mut parts = rest.split_whitespace();
        let dx = parts
            .next()
            .and_then(|v| v.parse::<i32>().ok())
            .unwrap_or(0);
        let dy = parts
            .next()
            .and_then(|v| v.parse::<i32>().ok())
            .unwrap_or(0);
        if let Err(err) = move_by(state, dx, dy) {
            println!("OVERLAY move failed error=\"{err:#}\"");
        }
    } else {
        println!("OVERLAY unknown_command=\"{line}\"");
    }
}

fn run(args: Args) -> Result<()> {
    let backend = detect_backend(args.backend);

    let injector = Rc::new(RefCell::new(Injector::connect(backend)?));

    let app = Application::builder().application_id(APP_ID).build();
    let (tx, rx): (mpsc::Sender<String>, Receiver<String>) = mpsc::channel();
    std::thread::spawn(move || {
        let mut line = String::new();
        loop {
            line.clear();
            match std::io::stdin().read_line(&mut line) {
                Ok(0) | Err(_) => break,
                Ok(_) => {
                    if tx.send(line.clone()).is_err() {
                        break;
                    }
                }
            }
        }
    });

    let args = Rc::new(args);
    let rx = Rc::new(RefCell::new(rx));
    let state_slot: Rc<RefCell<Option<Rc<RefCell<OverlayState>>>>> = Rc::new(RefCell::new(None));

    app.connect_activate(glib::clone!(
        #[strong]
        args,
        #[strong]
        injector,
        #[strong]
        rx,
        #[weak]
        state_slot,
        move |app| {
            if backend == Backend::Wayland && !gtk4_layer_shell::is_supported() {
                println!("OVERLAY unsupported reason=wlr-layer-shell-not-offered");
                std::process::exit(2);
            }
            let window = ApplicationWindow::builder()
                .application(app)
                .title("Kibo Phase 0 Overlay")
                .default_width(args.width)
                .default_height(args.height)
                .build();
            window.set_decorated(false);
            window.set_resizable(false);

            // Distinctive background so screenshots can locate the overlay.
            let provider = CssProvider::new();
            provider.load_from_string("window { background-color: #1d4e5f; }");
            if let Some(display) = gtk::gdk::Display::default() {
                gtk::style_context_add_provider_for_display(
                    &display,
                    &provider,
                    gtk::STYLE_PROVIDER_PRIORITY_APPLICATION,
                );
            }

            let mut initial_x11 = (0i32, 0i32);
            if backend == Backend::Wayland {
                window.init_layer_shell();
                window.set_namespace(Some("kibo-spike"));
                window.set_layer(Layer::Top);
                window.set_keyboard_mode(KeyboardMode::None);
                window.set_anchor(Edge::Left, true);
                window.set_anchor(Edge::Right, false);
                window.set_anchor(Edge::Bottom, true);
                window.set_anchor(Edge::Top, false);
                window.set_exclusive_zone(0);
                window.set_margin(Edge::Left, args.margin_side);
                window.set_margin(Edge::Bottom, args.margin_bottom);
                println!(
                    "OVERLAY ready backend=layer-shell layer=top keyboard_mode=none anchors=left,bottom side_margin={} bottom_margin={} size={}x{}",
                    args.margin_side, args.margin_bottom, args.width, args.height
                );
            } else if let Some(display) = gtk::gdk::Display::default()
                && let Some(monitor) = display
                    .monitors()
                    .item(0)
                    .and_then(|m| m.downcast::<gtk::gdk::Monitor>().ok())
            {
                let area = monitor.geometry();
                initial_x11 = (
                    area.x() + (area.width() - args.width) / 2,
                    area.y() + area.height() - args.height - args.margin_bottom,
                );
            }

            let (content, a_button, grip) = build_ui(&injector);
            window.set_child(Some(&content));
            let state = Rc::new(RefCell::new(OverlayState {
                backend,
                window: window.clone(),
                a_button,
                injector: Rc::clone(&injector),
                xid: None,
                x11_pos: initial_x11,
                wayland_side: args.margin_side,
                wayland_bottom: args.margin_bottom,
            }));
            *state_slot.borrow_mut() = Some(Rc::clone(&state));
            attach_drag(&grip, &state);

            if backend == Backend::X11 {
                let state_for_realize = Rc::clone(&state);
                window.connect_realize(move |win| match x11_window_id(win) {
                    Ok(xid) => state_for_realize.borrow_mut().xid = Some(xid),
                    Err(err) => println!("OVERLAY xid_failed error=\"{err:#}\""),
                });
            }

            if backend == Backend::X11 {
                let state_for_map = Rc::clone(&state);
                let args_for_map = Rc::clone(&args);
                window.connect_map(move |_win| {
                    let st = state_for_map.borrow();
                    if let Some(xid) = st.xid {
                        let pos = st.x11_pos;
                        // GTK writes its own WM_HINTS while mapping, so the hints
                        // must be applied after the window is mapped.
                        if let Err(err) = apply_x11_hints(xid) {
                            println!("OVERLAY hints_failed error=\"{err:#}\"");
                        }
                        place_x11(xid, pos.0, pos.1);
                        println!(
                            "OVERLAY ready backend=x11 xid={xid} x={} y={} size={}x{} key_a_rel=({KEY_A_X},{KEY_A_Y})",
                            pos.0, pos.1, args_for_map.width, args_for_map.height
                        );
                        // The window manager may still be processing the map;
                        // re-apply once shortly after so hints and position stick.
                        glib::timeout_add_local_once(Duration::from_millis(300), move || {
                            if let Err(err) = apply_x11_hints(xid) {
                                println!("OVERLAY hints_failed error=\"{err:#}\"");
                            }
                            place_x11(xid, pos.0, pos.1);
                        });
                    }
                });
            }

            // Present only after the map handler is connected: on X11 the map
            // signal can fire synchronously inside present().
            window.present();

            let app_for_stdin = app.clone();
            let state_for_stdin = Rc::clone(&state);
            let rx = Rc::clone(&rx);
            glib::timeout_add_local(Duration::from_millis(30), move || {
                loop {
                    let next = rx.borrow().try_recv();
                    match next {
                        Ok(line) => handle_command(&line, &state_for_stdin, &app_for_stdin),
                        Err(_) => break,
                    }
                }
                ControlFlow::Continue
            });
        }
    ));

    // Do not hand our own CLI arguments to GTK (it would reject --backend).
    let no_args: [&str; 0] = [];
    app.run_with_args(&no_args);
    Ok(())
}

fn x11_window_id(window: &ApplicationWindow) -> Result<u32> {
    let surface = window
        .surface()
        .ok_or_else(|| anyhow!("window has no GDK surface yet"))?;
    let x11 = surface
        .downcast::<gdk4_x11::X11Surface>()
        .map_err(|_| anyhow!("GDK surface is not an X11 surface"))?;
    u32::try_from(x11.xid()).map_err(|_| anyhow!("X11 window id does not fit in 32 bits"))
}

fn main() -> Result<()> {
    let args = Args::parse();
    run(args)
}
