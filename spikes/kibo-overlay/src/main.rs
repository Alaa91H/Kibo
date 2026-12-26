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

mod ui;
mod x11;

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::mpsc::{self, Receiver};
use std::time::Duration;

use anyhow::{Result, bail};
use clap::{Parser, ValueEnum};
use gtk4 as gtk;
use gtk4::glib::{self, ControlFlow};
use gtk4::prelude::*;
use gtk4::{Application, ApplicationWindow, Button, CssProvider};
use gtk4_layer_shell::{Edge, KeyboardMode, Layer, LayerShell};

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
        if let Err(err) = ui::move_by(state, dx, dy) {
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

            let (content, a_button, grip) = ui::build_ui(&injector);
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
            ui::attach_drag(&grip, &state);

            if backend == Backend::X11 {
                let state_for_realize = Rc::clone(&state);
                window.connect_realize(move |win| match x11::x11_window_id(win) {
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
                        if let Err(err) = x11::apply_x11_hints(xid) {
                            println!("OVERLAY hints_failed error=\"{err:#}\"");
                        }
                        x11::place_x11(xid, pos.0, pos.1);
                        println!(
                            "OVERLAY ready backend=x11 xid={xid} x={} y={} size={}x{} key_a_rel=({KEY_A_X},{KEY_A_Y})",
                            pos.0, pos.1, args_for_map.width, args_for_map.height
                        );
                        // The window manager may still be processing the map;
                        // re-apply once shortly after so hints and position stick.
                        glib::timeout_add_local_once(Duration::from_millis(300), move || {
                            if let Err(err) = x11::apply_x11_hints(xid) {
                                println!("OVERLAY hints_failed error=\"{err:#}\"");
                            }
                            x11::place_x11(xid, pos.0, pos.1);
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

fn main() -> Result<()> {
    let args = Args::parse();
    run(args)
}
