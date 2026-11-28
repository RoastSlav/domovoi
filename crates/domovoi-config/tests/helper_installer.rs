//! The `helper.toml` the installer writes on a fresh host, read the way the helper reads it.

use domovoi_config::parse_helper;
use domovoi_core::helper::HelperGroup;

/// The text of `helper_toml()` in the repository's `install.sh`.
fn installed_helper_toml() -> Option<String> {
    let script =
        std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../../install.sh")).ok()?;
    let rest = script.split("helper_toml() {\n    cat <<'EOF'\n").nth(1)?;
    Some(rest.split("\nEOF\n").next()?.to_owned())
}

#[test]
fn a_fresh_install_serves_the_write_groups_a_person_approves_and_allows_them_to_run() {
    let text = installed_helper_toml().expect("install.sh has a helper_toml function");
    let (config, issues) = parse_helper(&text).expect("the installed file is valid");
    assert!(issues.is_empty(), "{issues:?}");
    let groups = config.configured_groups();
    assert!(groups.contains(&HelperGroup::SystemdWrite), "{groups:?}");
    assert!(groups.contains(&HelperGroup::Nft), "{groups:?}");
    // No platform is in the supported list yet, so a write group is served only with the opt-in.
    assert!(config.write_opt_in());
    // Zero means "accept no write", so a group named with a zero limit would be an empty promise.
    assert!(config.limits.mutations_per_hour > 0);
    assert!(config.safety.containment.max_active > 0);
}
