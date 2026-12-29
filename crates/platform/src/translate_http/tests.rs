use super::*;

#[test]
fn error_excerpt_picks_html_title_and_collapses_plain_text() {
    assert_eq!(error_excerpt(""), "request failed");
    assert_eq!(
        error_excerpt("<!DOCTYPE html><html><head><title>Just a moment...</title></head></html>"),
        "HTML error page: Just a moment..."
    );
    assert_eq!(
        error_excerpt("<html><body>bad gateway</body></html>"),
        "HTML error page"
    );
    assert_eq!(
        error_excerpt("  too\n many\t requests  "),
        "too many requests"
    );
    let long = "x".repeat(300);
    assert_eq!(error_excerpt(&long).chars().count(), 160);
}
