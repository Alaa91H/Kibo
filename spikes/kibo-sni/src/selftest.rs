//! S8 end-to-end self-test.
//!
//! Run under `dbus-run-session` (see `spikes/scripts/sni-selftest.sh`):
//!  1. without a watcher, `--check` and a normal run report `unsupported`;
//!  2. a child `--mock-watcher` process serves a mock StatusNotifierWatcher and
//!     registers the ksni tray item against it;
//!  3. the test reads the item back over D-Bus and simulates a host click.
//!
//! The watcher is a mock, not a real panel. Labels say so in the log.

use std::collections::HashMap;
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

use anyhow::{Context as _, Result, anyhow};
use zbus::{OwnedObjectPath, OwnedVariant as OwnedValue};

use crate::watcher::{WATCHER_BUS_NAME, WATCHER_INTERFACE, WATCHER_PATH};

const SNI_INTERFACE: &str = "org.kde.StatusNotifierItem";
const SNI_PATH: &str = "/StatusNotifierItem";

struct Report {
    passed: u32,
    failed: u32,
}

impl Report {
    fn check(&mut self, ok: bool, label: &str, detail: &str) {
        if ok {
            self.passed += 1;
            println!("PASS {label}: {detail}");
        } else {
            self.failed += 1;
            println!("FAIL {label}: {detail}");
        }
    }
}

/// Kills the child process when the test leaves scope, including error paths.
struct ChildGuard(Child);

impl Drop for ChildGuard {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

fn get_all(
    conn: &zbus::Connection,
    dest: &str,
    path: &str,
    iface: &str,
) -> Result<HashMap<String, OwnedValue>> {
    let reply = futures_executor::block_on(conn.call_method(
        Some(dest),
        path,
        Some("org.freedesktop.DBus.Properties"),
        "GetAll",
        &(iface,),
    ))
    .with_context(|| format!("Properties.GetAll({iface}) on {dest}{path}"))?;
    reply
        .body()
        .deserialize()
        .context("decode Properties.GetAll reply")
}

fn get_prop(
    conn: &zbus::Connection,
    dest: &str,
    path: &str,
    iface: &str,
    name: &str,
) -> Result<OwnedValue> {
    let reply = futures_executor::block_on(conn.call_method(
        Some(dest),
        path,
        Some("org.freedesktop.DBus.Properties"),
        "Get",
        &(iface, name),
    ))
    .with_context(|| format!("Properties.Get({iface}.{name}) on {dest}{path}"))?;
    reply
        .body()
        .deserialize()
        .context("decode Properties.Get reply")
}

fn watcher_items(conn: &zbus::Connection) -> Vec<String> {
    match get_prop(
        conn,
        WATCHER_BUS_NAME,
        WATCHER_PATH,
        WATCHER_INTERFACE,
        "RegisteredStatusNotifierItems",
    ) {
        Ok(value) => Vec::<String>::try_from(value).unwrap_or_default(),
        Err(_) => Vec::new(),
    }
}

fn wait_until<T>(timeout: Duration, mut probe: impl FnMut() -> Option<T>) -> Option<T> {
    let start = Instant::now();
    loop {
        if let Some(value) = probe() {
            return Some(value);
        }
        if start.elapsed() >= timeout {
            return None;
        }
        std::thread::sleep(Duration::from_millis(100));
    }
}

fn run_and_capture(exe: &PathBuf, args: &[&str]) -> Result<(bool, String)> {
    let output = Command::new(exe)
        .args(args)
        .output()
        .with_context(|| format!("run {exe:?} {args:?}"))?;
    let mut text = String::from_utf8_lossy(&output.stdout).into_owned();
    text.push_str(&String::from_utf8_lossy(&output.stderr));
    Ok((output.status.success(), text))
}

/// Run the whole S8 self-test. Returns the number of failed checks.
pub fn run() -> Result<u32> {
    let exe = std::env::current_exe().context("locate kibo-sni binary")?;
    let mut report = Report {
        passed: 0,
        failed: 0,
    };
    println!(
        "S8 self-test: ksni StatusNotifierItem against a MOCK StatusNotifierWatcher (not a real panel)"
    );

    // (d) no watcher on this private session bus yet.
    let (ok, out) = run_and_capture(&exe, &["--check"])?;
    report.check(
        ok && out.contains("tray: unsupported (no StatusNotifierWatcher)"),
        "(d1) --check without watcher",
        out.trim(),
    );
    let (ok, out) = run_and_capture(&exe, &[])?;
    report.check(
        ok && out.contains("tray: unsupported (no StatusNotifierWatcher)"),
        "(d2) normal run without watcher reports unsupported and exits cleanly",
        out.trim(),
    );

    // Start the mock watcher + tray child.
    let temp_dir = std::env::temp_dir().join(format!("kibo-sni-selftest-{}", std::process::id()));
    std::fs::create_dir_all(&temp_dir).context("create temp dir for event log")?;
    let event_log = temp_dir.join("events.log");
    let child = Command::new(&exe)
        .args(["--mock-watcher", "--run-for", "30", "--event-log"])
        .arg(&event_log)
        .stdout(Stdio::inherit())
        .stderr(Stdio::inherit())
        .spawn()
        .context("spawn --mock-watcher child")?;
    let mut child = ChildGuard(child);

    let conn = futures_executor::block_on(zbus::Connection::session())
        .context("connect self-test to the session bus")?;

    let items = wait_until(Duration::from_secs(10), || {
        if let Ok(Some(status)) = child.0.try_wait() {
            eprintln!("mock-watcher child exited early: {status}");
            return None;
        }
        let items = watcher_items(&conn);
        if items.is_empty() { None } else { Some(items) }
    });

    let Some(items) = items else {
        report.check(
            false,
            "(a) registration",
            "no item registered within 10s (watcher: RegisteredStatusNotifierItems empty)",
        );
        return finish(&mut report, &temp_dir);
    };

    let entry = items[0].clone();
    let (dest, item_path) = if entry.starts_with(':') && entry.contains('/') {
        let split = entry.find('/').unwrap_or(entry.len());
        (entry[..split].to_string(), entry[split..].to_string())
    } else {
        (entry.clone(), SNI_PATH.to_string())
    };
    report.check(
        entry.starts_with("org.kde.StatusNotifierItem-") || entry.starts_with(':'),
        "(a) registration visible in watcher",
        &format!(
            "RegisteredStatusNotifierItems[0] = {entry} (item path {item_path}; watcher is a mock)"
        ),
    );

    // (b) SNI properties readable from another connection.
    let props = get_all(&conn, &dest, &item_path, SNI_INTERFACE)?;
    let title_before = props
        .get("Title")
        .and_then(|v| String::try_from(v.clone()).ok())
        .unwrap_or_default();
    report.check(
        title_before.contains("Kibo") && title_before.contains("ara"),
        "(b1) Title property",
        &format!("Title = {title_before:?}"),
    );

    let icon_name = props
        .get("IconName")
        .and_then(|v| String::try_from(v.clone()).ok())
        .unwrap_or_default();
    let pixmap_ok = props
        .get("IconPixmap")
        .and_then(|v| Vec::<(i32, i32, Vec<u8>)>::try_from(v.clone()).ok())
        .map(|icons| {
            icons
                .first()
                .is_some_and(|(w, h, data)| *w == 22 && *h == 22 && data.len() == 22 * 22 * 4)
        })
        .unwrap_or(false);
    report.check(
        pixmap_ok,
        "(b2) IconName/IconPixmap properties",
        &format!("IconName = {icon_name:?}, IconPixmap = 22x22 ARGB32 from a 5x7 bitmap font"),
    );

    let tooltip = props.get("ToolTip").and_then(|v| {
        <(String, Vec<(i32, i32, Vec<u8>)>, String, String)>::try_from(v.clone()).ok()
    });
    let tooltip_text = tooltip
        .as_ref()
        .map(|(_, _, title, desc)| format!("{title} | {desc}"))
        .unwrap_or_default();
    report.check(
        tooltip.as_ref().is_some_and(|(_, _, title, desc)| {
            title.contains("Kibo") && desc.contains("ara") && desc.contains("التخطيط")
        }),
        "(b3) ToolTip property",
        &format!("ToolTip = {tooltip_text:?}"),
    );

    let menu_path = props
        .get("Menu")
        .and_then(|v| OwnedObjectPath::try_from(v.clone()).ok())
        .map(|p| p.to_string());
    let menu_introspect = match &menu_path {
        Some(path) => futures_executor::block_on(conn.call_method(
            Some(dest.as_str()),
            path.as_str(),
            Some("org.freedesktop.DBus.Introspectable"),
            "Introspect",
            &(),
        ))
        .ok()
        .and_then(|reply| reply.body().deserialize::<String>().ok())
        .unwrap_or_default(),
        None => String::new(),
    };
    report.check(
        menu_path.as_deref() == Some("/MenuBar")
            && menu_introspect.contains("com.canonical.dbusmenu")
            && menu_introspect.contains("GetLayout"),
        "(b4) Menu property + dbusmenu object",
        &format!("Menu = {menu_path:?}, /MenuBar implements com.canonical.dbusmenu with GetLayout"),
    );

    // (c) simulate a host click: call Activate and observe the action.
    futures_executor::block_on(conn.call_method(
        Some(dest.as_str()),
        item_path.as_str(),
        Some(SNI_INTERFACE),
        "Activate",
        &(0i32, 0i32),
    ))
    .context("call StatusNotifierItem.Activate (simulated host click)")?;

    let logged = wait_until(Duration::from_secs(3), || {
        let text = std::fs::read_to_string(&event_log).unwrap_or_default();
        if text.contains("event kind=activate") && text.contains("visible=false") {
            Some(text)
        } else {
            None
        }
    });
    let title_after = wait_until(Duration::from_secs(3), || {
        let current = get_all(&conn, &dest, &item_path, SNI_INTERFACE).ok()?;
        let title = current
            .get("Title")
            .and_then(|v| String::try_from(v.clone()).ok())?;
        if title != title_before {
            Some(title)
        } else {
            None
        }
    });
    report.check(
        logged.is_some() && title_after.is_some(),
        "(c) simulated host click (Activate)",
        &format!(
            "action logged = {}, Title before = {title_before:?}, after = {:?}",
            logged.is_some(),
            title_after
        ),
    );

    // Shut the child down and confirm the watcher is gone again.
    drop(child);
    let gone = wait_until(Duration::from_secs(5), || {
        let (ok, out) = run_and_capture(&exe, &["--check"]).ok()?;
        (ok && out.contains("tray: unsupported (no StatusNotifierWatcher)")).then_some(out)
    });
    report.check(
        gone.is_some(),
        "(d3) watcher gone after child exit",
        gone.as_deref()
            .unwrap_or("watcher still present after child exit")
            .trim(),
    );

    // (e) TR-04 path: stay alive without a watcher, register when it appears,
    // and re-register after the watcher restarts.
    let log_a = temp_dir.join("events-a.log");
    let waiter = Command::new(&exe)
        .args(["--wait", "--event-log"])
        .arg(&log_a)
        .stdout(Stdio::inherit())
        .stderr(Stdio::inherit())
        .spawn()
        .context("spawn --wait tray child")?;
    let mut waiter = ChildGuard(waiter);
    let pid_a = waiter.0.id().to_string();
    let unavailable = wait_until(Duration::from_secs(5), || {
        let text = std::fs::read_to_string(&log_a).unwrap_or_default();
        (text.contains("event kind=unavailable") && text.contains("StatusNotifierWatcher"))
            .then_some(text)
    });
    let waiter_alive = matches!(waiter.0.try_wait(), Ok(None));
    report.check(
        waiter_alive && unavailable.is_some(),
        "(e1) --wait tray stays alive without a watcher",
        &format!(
            "alive = {waiter_alive}, unavailable event logged = {}",
            unavailable.is_some()
        ),
    );

    let watcher_b = ChildGuard(spawn_mock_child(&exe, &temp_dir.join("events-b.log"), 30)?);
    let late = wait_until(Duration::from_secs(12), || watcher_lists_pid(&conn, &pid_a));
    report.check(
        late.is_some(),
        "(e2) late watcher: waiting tray registers when a watcher appears",
        &format!(
            "item for pid {pid_a} present in RegisteredStatusNotifierItems = {}",
            late.is_some()
        ),
    );

    drop(watcher_b);
    let _unavailable_again = wait_until(Duration::from_secs(8), || {
        let text = std::fs::read_to_string(&log_a).unwrap_or_default();
        (text.matches("event kind=unavailable").count() >= 2).then_some(text)
    });
    let watcher_c = ChildGuard(spawn_mock_child(&exe, &temp_dir.join("events-c.log"), 30)?);
    let back = wait_until(Duration::from_secs(15), || watcher_lists_pid(&conn, &pid_a));
    report.check(
        back.is_some(),
        "(e3) watcher restart: tray re-registers automatically (ksni backoff)",
        &format!("item for pid {pid_a} re-registered = {}", back.is_some()),
    );
    drop(waiter);
    drop(watcher_c);

    finish(&mut report, &temp_dir)
}

fn spawn_mock_child(exe: &PathBuf, event_log: &std::path::Path, run_for: u64) -> Result<Child> {
    Command::new(exe)
        .args([
            "--mock-watcher",
            "--run-for",
            &run_for.to_string(),
            "--event-log",
        ])
        .arg(event_log)
        .stdout(Stdio::inherit())
        .stderr(Stdio::inherit())
        .spawn()
        .context("spawn --mock-watcher child")
}

fn watcher_lists_pid(conn: &zbus::Connection, pid: &str) -> Option<Vec<String>> {
    let prefix = format!("org.kde.StatusNotifierItem-{pid}-");
    let items = watcher_items(conn);
    items
        .iter()
        .any(|item| item.starts_with(&prefix))
        .then_some(items)
}

fn finish(report: &mut Report, temp_dir: &std::path::Path) -> Result<u32> {
    let _ = std::fs::remove_dir_all(temp_dir);
    println!(
        "S8 self-test: {} (mock watcher; not a real panel) - {} passed, {} failed",
        if report.failed == 0 { "PASS" } else { "FAIL" },
        report.passed,
        report.failed
    );
    if report.failed == 0 {
        Ok(0)
    } else {
        Err(anyhow!("{} checks failed", report.failed))
    }
}
