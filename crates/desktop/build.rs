//! Embed the official Kibo icon into the Windows executable as its first icon
//! resource, so Explorer, shortcuts and file properties show the same icon as
//! the installer and tray. Uses the toolchain's `windres` (GNU binutils in
//! UCRT64, LLVM windres in CLANGARM64) with no extra crates.

use std::env;
use std::path::PathBuf;
use std::process::Command;

fn main() {
    println!("cargo:rerun-if-changed=../../packaging/windows/kibo.ico");
    println!("cargo:rerun-if-env-changed=KIBO_WINDRES");
    if env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }

    let manifest_dir = PathBuf::from(env::var_os("CARGO_MANIFEST_DIR").expect("manifest dir"));
    let out_dir = PathBuf::from(env::var_os("OUT_DIR").expect("out dir"));
    let icon = manifest_dir.join("../../packaging/windows/kibo.ico");
    let rc_path = out_dir.join("vk-resource.rc");
    let icon_path = icon.to_string_lossy().replace('\\', "/");
    // Resource id 1 is the first icon group Windows Explorer inspects.
    std::fs::write(&rc_path, format!("1 ICON \"{icon_path}\"\n"))
        .expect("write generated Windows resource script");

    let object = out_dir.join("vk-resource.o");
    if let Some(override_tool) = env::var_os("KIBO_WINDRES").filter(|value| !value.is_empty()) {
        if let Err(err) = compile_resource(&PathBuf::from(override_tool), &rc_path, &object) {
            panic!("KIBO_WINDRES failed to compile kibo.ico: {err}");
        }
    } else {
        let arch = env::var("CARGO_CFG_TARGET_ARCH").unwrap_or_default();
        let mut candidates: Vec<PathBuf> = Vec::new();
        match arch.as_str() {
            "aarch64" => {
                candidates.push("aarch64-w64-mingw32-windres".into());
                candidates.push("llvm-windres".into());
            }
            "x86_64" => candidates.push("x86_64-w64-mingw32-windres".into()),
            _ => {}
        }
        candidates.push("windres".into());
        let mut errors = Vec::new();
        let mut compiled = false;
        for tool in candidates {
            match compile_resource(&tool, &rc_path, &object) {
                Ok(()) => {
                    compiled = true;
                    break;
                }
                Err(err) => errors.push(format!("{}: {err}", tool.display())),
            }
        }
        if !compiled {
            panic!(
                "unable to embed packaging/windows/kibo.ico into kibo.exe: no working Windows \
                 resource compiler (set KIBO_WINDRES or install windres): {}",
                errors.join("; ")
            );
        }
    }
    println!("cargo:rustc-link-arg-bin=kibo={}", object.display());
}

fn compile_resource(
    tool: &std::path::Path,
    rc_path: &std::path::Path,
    object: &std::path::Path,
) -> Result<(), String> {
    let output = Command::new(tool)
        .arg("-O")
        .arg("coff")
        .arg("-o")
        .arg(object)
        .arg(rc_path)
        .output()
        .map_err(|err| err.to_string())?;
    if output.status.success() {
        return Ok(());
    }
    Err(format!(
        "{}\n{}",
        String::from_utf8_lossy(&output.stdout).trim(),
        String::from_utf8_lossy(&output.stderr).trim()
    ))
}
