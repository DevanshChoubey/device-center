//! The policy file and the package are what the program needs, and give no more.

#![allow(
    clippy::unwrap_used,
    reason = "a test helper outside #[test] functions: a wrong one must stop the test"
)]

const POLICY: &str = "io.github.DevanshChoubey.device-center.mouse-helper.policy";

fn file(path: &str) -> String {
    let root = concat!(env!("CARGO_MANIFEST_DIR"), "/../../");
    std::fs::read_to_string(format!("{root}{path}"))
        .unwrap()
        .replace('\r', "")
}

/// What stands in each `<name …>` and up to its end, attributes included.
fn all<'a>(xml: &'a str, name: &str) -> Vec<&'a str> {
    let (start, end) = (format!("<{name}"), format!("</{name}>"));
    let parts = xml.split(&start).skip(1);
    parts.map(|p| p.split_once(&end).unwrap().0).collect()
}

#[test]
fn only_the_person_at_the_computer_may_start_it_and_only_this_program() {
    let policy = file(&format!("packaging/linux/{POLICY}"));
    let actions = all(&policy, "action");
    assert_eq!(actions.len(), 1);
    let action = actions[0];
    let id = " id=\"io.github.DevanshChoubey.device-center.mouse-helper\">";
    assert!(action.starts_with(id));
    assert_eq!(all(action, "allow_any"), [">no"]);
    assert_eq!(all(action, "allow_inactive"), [">no"]);
    assert_eq!(all(action, "allow_active"), [">yes"]);
    let program = dc_mouse_helper::PROGRAM;
    let path = format!(" key=\"org.freedesktop.policykit.exec.path\">{program}");
    assert_eq!(all(action, "annotate"), [path]);
}

#[test]
fn the_packages_bring_the_program_and_its_policy() {
    let program = dc_mouse_helper::PROGRAM;
    let actions = "usr/share/polkit-1/actions";
    let deb = file("packaging/linux/package.sh");
    assert!(deb.contains(program) && deb.contains(actions) && deb.contains(POLICY));
    assert!(file("packaging/linux/control.in").contains("pkexec | policykit-1"));
    let rpm = file("packaging/rpm/device-center.spec");
    assert!(rpm.contains("%{_libexecdir}/device-center/") && rpm.contains("polkit-1/actions/"));
    let aur = file("packaging/aur/device-center/PKGBUILD");
    assert!(aur.contains("usr/libexec/device-center") && aur.contains(actions));
    assert!(aur.contains("-p dc-mouse-helper"));
    for path in [".github/workflows/release.yml", "scripts/stage-release.sh"] {
        assert!(file(path).contains("mouse-helper"), "{path}");
    }
}
