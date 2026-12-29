use super::*;

#[test]
fn action_arg_maps_unknown_to_show() {
    assert_eq!(action_arg("quit"), "quit");
    assert_eq!(action_arg("hide"), "hide");
    assert_eq!(action_arg("toggle"), "toggle");
    assert_eq!(action_arg("settings"), "settings");
    assert_eq!(action_arg("set"), "set");
    assert_eq!(action_arg("other"), "show");
}

#[test]
fn close_and_undo_flags_parse_from_cli() {
    let close =
        Cli::try_parse_from(["kibo", "clipboard-window", "--close"]).expect("close flag parses");
    assert!(matches!(
        close.command,
        Some(Command::ClipboardWindow { close: true })
    ));
    let undo = Cli::try_parse_from(["kibo", "settings", "--undo"]).expect("undo flag parses");
    assert!(matches!(
        undo.command,
        Some(Command::Settings { undo: true, .. })
    ));
}

#[test]
fn command_flags_accept_plain_and_dashed_forms() {
    assert!(has_command_flag(&["kibo".into(), "close".into()], "close"));
    assert!(has_command_flag(
        &["kibo".into(), "--close".into()],
        "close"
    ));
    assert!(!has_command_flag(&["kibo".into()], "close"));
}

#[test]
fn minimized_flag_is_global_and_defaults_off() {
    let plain = Cli::try_parse_from(["kibo"]).expect("plain invocation parses");
    assert!(!plain.minimized);
    let startup = Cli::try_parse_from(["kibo", "--minimized"]).expect("startup invocation parses");
    assert!(startup.minimized);
    let subcommand =
        Cli::try_parse_from(["kibo", "show", "--minimized"]).expect("global flag parses");
    assert!(subcommand.minimized);
}
