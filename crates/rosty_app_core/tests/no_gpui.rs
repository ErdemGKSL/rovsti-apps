//! The GPUI apps and crates are gone: nothing in the lock file or the root manifest may bring them back.

const REMOVED_PACKAGES: &[&str] = &["liquid_glass_kit", "rosty_ui", "rosty_wa_ui", "naga"];

fn locked_package_names() -> Vec<String> {
    include_str!("../../../Cargo.lock")
        .lines()
        .filter_map(|line| {
            line.strip_prefix("name = \"")
                .and_then(|rest| rest.strip_suffix('"'))
                .map(str::to_owned)
        })
        .collect()
}

#[test]
fn cargo_lock_has_no_gpui_package() {
    let names = locked_package_names();
    assert!(!names.is_empty(), "Cargo.lock lists no packages");
    for name in &names {
        assert!(!name.starts_with("gpui"), "Cargo.lock still has `{name}`");
        assert!(
            !REMOVED_PACKAGES.contains(&name.as_str()),
            "Cargo.lock still has `{name}`"
        );
    }
}

#[test]
fn root_manifest_has_no_gpui_fusion_and_no_apps_member() {
    let manifest = include_str!("../../../Cargo.toml");
    assert!(
        !manifest.contains("gpui-fusion"),
        "Cargo.toml still mentions gpui-fusion"
    );
    assert!(
        !manifest.contains("apps/"),
        "Cargo.toml still lists apps/* as a workspace member"
    );
}
