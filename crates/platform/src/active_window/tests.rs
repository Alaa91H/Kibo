use super::*;

fn rect() -> &'static str {
    r#"{"x":0,"y":0,"width":100,"height":100}"#
}

fn node_json(id: i64, name: &str, kind: &str, focused: bool, children: &str) -> String {
    let r = rect();
    format!(
        r#"{{"id":{id},"name":"{name}","type":"{kind}","border":"normal","current_border_width":0,"layout":"splith","orientation":"vertical","percent":null,"rect":{r},"window_rect":{r},"deco_rect":{r},"geometry":{r},"urgent":false,"focused":{focused},"focus":[],"floating_nodes":[],"sticky":false,"nodes":[{children}]}}"#
    )
}

#[test]
fn wm_class_prefers_the_class_name_and_skips_empty_parts() {
    assert_eq!(
        parse_wm_class(b"firefox\0Firefox\0").as_deref(),
        Some("Firefox")
    );
    assert_eq!(parse_wm_class(b"kitty\0").as_deref(), Some("kitty"));
    assert_eq!(parse_wm_class(b"\0\0").as_deref(), None);
}

#[test]
fn focused_sway_node_wins_over_parent() {
    let child = node_json(2, "editor", "con", true, "").replace(
        r#""type":"con""#,
        r#""type":"con","app_id":"org.example.Editor""#,
    );
    let root = node_json(1, "root", "root", false, &child);
    let node: Node = serde_json::from_str(&root).expect("node json");
    let (app, title) = sway_focused(&node).expect("focused child");
    assert_eq!(app, "org.example.Editor");
    assert_eq!(title.as_deref(), Some("editor"));
}

#[test]
fn xwayland_class_is_used_when_app_id_is_missing() {
    let window = node_json(3, "Firefox", "con", true, "").replace(
        r#""type":"con""#,
        r#""type":"con","window_properties":{"class":"firefox","instance":"Navigator","title":"Firefox","window_role":null,"window_type":null,"transient_for":null}"#,
    );
    let root = node_json(1, "root", "root", false, &window);
    let node: Node = serde_json::from_str(&root).expect("node json");
    let (app, _) = sway_focused(&node).expect("xwayland window");
    assert_eq!(domain::app_rules::normalize_app_id(&app), "firefox");
}
