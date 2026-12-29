//! Static key rows for every input layout, used on non-Linux targets.
//! Generated from the XKB data on Linux with the project's layout loader.

pub struct StaticRows {
    pub code: &'static str,
    #[cfg_attr(not(target_os = "linux"), allow(dead_code))]
    pub xkb_layout: &'static str,
    #[cfg_attr(not(target_os = "linux"), allow(dead_code))]
    pub xkb_variant: &'static str,
    pub base: [&'static [&'static str]; 3],
    pub shift: [&'static [&'static str]; 3],
}

mod group_a;
mod group_b;
mod group_c;
mod group_d;

/// Find the static key rows for an input layout code.
pub(crate) fn find(code: &str) -> Option<&'static StaticRows> {
    [group_a::ROWS, group_b::ROWS, group_c::ROWS, group_d::ROWS]
        .into_iter()
        .flat_map(|group| group.iter())
        .find(|rows| rows.code == code)
}
