use super::*;

/// Serializes env mutation and keeps `SKILLSTAR_DATA_DIR` pointed at a temp
/// dir for the test's duration, restoring the previous value after.
struct Sandbox {
    _temp: tempfile::TempDir,
    _guard: std::sync::MutexGuard<'static, ()>,
    previous: Option<std::ffi::OsString>,
}

impl Sandbox {
    fn new() -> Self {
        let guard = crate::config::test_env_lock()
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        let temp = tempfile::TempDir::new().unwrap();
        let previous = std::env::var_os("SKILLSTAR_DATA_DIR");
        // SAFETY: test code; the test env lock is held, so environment writes are serialised.
        unsafe {
            std::env::set_var("SKILLSTAR_DATA_DIR", temp.path());
        }
        Self {
            _temp: temp,
            _guard: guard,
            previous,
        }
    }
}

impl Drop for Sandbox {
    fn drop(&mut self) {
        match self.previous.take() {
            // SAFETY: test code; the test env lock is held, so environment writes are serialised.
            Some(value) => unsafe { std::env::set_var("SKILLSTAR_DATA_DIR", value) },
            // SAFETY: test code; the test env lock is held, so environment writes are serialised.
            None => unsafe { std::env::remove_var("SKILLSTAR_DATA_DIR") },
        }
    }
}

#[test]
fn newer_version_requires_a_strictly_higher_triple() {
    assert!(is_newer_version("0.0.1", "v0.0.2"));
    assert!(is_newer_version("v1.2.3", "V1.2.4"));
    assert!(is_newer_version("0.0.1", "0.1.0"));
    assert!(is_newer_version("0.0.1", "1.0.0"));
    assert!(!is_newer_version("0.0.2", "0.0.1"));
    assert!(!is_newer_version("0.0.2", "0.0.2"));
}

#[test]
fn unparsable_tags_are_never_newer() {
    // Prerelease suffixes and malformed tags must not produce an upgrade
    // nudge; comparing a dev build against them stays quiet instead.
    assert!(!is_newer_version("0.0.1", "v0.0.2-rc.1"));
    assert!(!is_newer_version("0.0.1-rc.1", "v0.0.2"));
    assert!(!is_newer_version("0.0.1", "v0.0"));
    assert!(!is_newer_version("0.0.1", "latest"));
    assert!(!is_newer_version("0.0.1", ""));
}

fn available(tag: &str, url: &str) -> ReleaseCheckOutcome {
    ReleaseCheckOutcome::Available {
        tag: tag.into(),
        url: url.into(),
        name: String::new(),
        notes: String::new(),
        published_at: String::new(),
        asset_name: String::new(),
        asset_url: String::new(),
    }
}

#[test]
fn evaluate_body_reports_available_up_to_date_and_failures() {
    let body = r#"{"tag_name":"v0.0.2","html_url":"https://github.com/xxww0098/SkillStar/releases/tag/v0.0.2"}"#;
    assert_eq!(
        evaluate_body("0.0.1", body, "linux", "x86_64"),
        available(
            "v0.0.2",
            "https://github.com/xxww0098/SkillStar/releases/tag/v0.0.2",
        )
    );
    assert_eq!(
        evaluate_body("0.0.2", body, "linux", "x86_64"),
        ReleaseCheckOutcome::UpToDate
    );

    let no_url = r#"{"tag_name":"v0.0.2"}"#;
    assert_eq!(
        evaluate_body("0.0.1", no_url, "linux", "x86_64"),
        available("v0.0.2", RELEASES_PAGE_URL)
    );

    assert_eq!(
        evaluate_body("0.0.1", r#"{"html_url":"https://example.com"}"#, "linux", "x86_64"),
        failed("release payload had no tag_name")
    );
    assert_eq!(
        evaluate_body("0.0.1", "not json", "linux", "x86_64"),
        failed("release payload was not valid JSON")
    );
}

#[test]
fn evaluate_body_keeps_notes_and_the_installer_for_this_os() {
    // The release of v0.0.4, with an older version's installer still listed
    // ahead of the right one: the version in the name is what matches.
    let body = r#"{
        "tag_name": "v0.0.4",
        "name": "SkillStar v0.0.4",
        "html_url": "https://github.com/xxww0098/SkillStar/releases/tag/v0.0.4",
        "published_at": "2026-12-08T01:02:03Z",
        "draft": false,
        "prerelease": false,
        "body": "Installers for Windows, macOS, and Linux.\nSecond line.\n",
        "assets": [
            {"name": "SkillStar-0.0.3-windows-x64-setup.exe", "browser_download_url": "https://example.com/old-windows"},
            {"name": "SkillStar-0.0.4-macos-arm64.dmg", "browser_download_url": "https://example.com/mac-arm"},
            {"name": "SkillStar-0.0.4-macos-x86_64.dmg", "browser_download_url": "https://example.com/mac-intel"},
            {"name": "skillstar-0.0.4-1.x86_64.rpm", "browser_download_url": "https://example.com/linux-rpm"},
            {"name": "skillstar_0.0.4_amd64.deb", "browser_download_url": "https://example.com/linux-deb"},
            {"name": "SkillStar-0.0.4-windows-x64-setup.exe", "browser_download_url": "https://example.com/windows"},
            {"name": "checksums.txt", "browser_download_url": "https://example.com/checksums"}
        ]
    }"#;
    let offer = |asset_name: &str, asset_url: &str| ReleaseCheckOutcome::Available {
        tag: "v0.0.4".into(),
        url: "https://github.com/xxww0098/SkillStar/releases/tag/v0.0.4".into(),
        name: "SkillStar v0.0.4".into(),
        notes: "Installers for Windows, macOS, and Linux.\nSecond line.".into(),
        published_at: "2026-12-08T01:02:03Z".into(),
        asset_name: asset_name.into(),
        asset_url: asset_url.into(),
    };
    assert_eq!(
        evaluate_body("0.0.3", body, "windows", "x86_64"),
        offer(
            "SkillStar-0.0.4-windows-x64-setup.exe",
            "https://example.com/windows"
        )
    );
    assert_eq!(
        evaluate_body("0.0.3", body, "macos", "aarch64"),
        offer("SkillStar-0.0.4-macos-arm64.dmg", "https://example.com/mac-arm")
    );
    assert_eq!(
        evaluate_body("0.0.3", body, "macos", "x86_64"),
        offer(
            "SkillStar-0.0.4-macos-x86_64.dmg",
            "https://example.com/mac-intel"
        )
    );
    // Linux gets the Debian package; the RPM sits beside it on the page.
    assert_eq!(
        evaluate_body("0.0.3", body, "linux", "x86_64"),
        offer("skillstar_0.0.4_amd64.deb", "https://example.com/linux-deb")
    );
    match evaluate_body("0.0.3", body, "linux", "aarch64") {
        ReleaseCheckOutcome::Available {
            asset_name,
            asset_url,
            ..
        } => {
            assert_eq!(asset_name, "");
            assert_eq!(asset_url, "");
        }
        other => panic!("expected an offer without an asset, got {other:?}"),
    }

    // A release that lists no installer of its own version (only an older
    // one, or none) is an offer without a download.
    let stale = r#"{"tag_name":"v0.0.4","assets":[
        {"name": "SkillStar-0.0.3-windows-x64-setup.exe", "browser_download_url": "https://example.com/old"}
    ]}"#;
    assert_eq!(
        evaluate_body("0.0.3", stale, "windows", "x86_64"),
        available("v0.0.4", RELEASES_PAGE_URL)
    );
}

#[test]
fn the_installer_for_this_machine_is_named_by_version() {
    for (os, arch, name) in [
        (
            "macos",
            "aarch64",
            "SkillStar-0.0.4-macos-arm64.dmg",
        ),
        (
            "macos",
            "x86_64",
            "SkillStar-0.0.4-macos-x86_64.dmg",
        ),
        ("linux", "x86_64", "skillstar_0.0.4_amd64.deb"),
        (
            "windows",
            "x86_64",
            "SkillStar-0.0.4-windows-x64-setup.exe",
        ),
    ] {
        assert_eq!(
            release_asset_name(os, arch, "0.0.4").as_deref(),
            Some(name),
            "{os} {arch}"
        );
    }
    assert_eq!(release_asset_name("windows", "aarch64", "0.0.4"), None);
    assert_eq!(release_asset_name("linux", "aarch64", "0.0.4"), None);
    assert_eq!(release_asset_name("freebsd", "x86_64", "0.0.4"), None);
}

/// Every `"…{version}…"` a packaging script writes is a file name template.
fn templates_in(script: &str) -> Vec<String> {
    let mut templates: Vec<String> = script
        .lines()
        .flat_map(|line| line.split('"').skip(1).step_by(2))
        .filter(|part| part.contains("{version}"))
        .map(str::to_owned)
        .collect();
    templates.sort();
    templates
}

/// A release carries what `scripts/release/` writes, under the names the
/// About card looks for. A script and [`RELEASE_ASSETS`] that disagree mean a
/// release whose installer the card cannot find (it would open the release
/// page instead): change the name in both places.
#[test]
fn asset_templates_match_the_packaging_scripts() {
    for (os, script) in [
        (
            "macos",
            include_str!("../../../../scripts/release/macos-dmg.sh"),
        ),
        (
            "linux",
            include_str!("../../../../scripts/release/linux-packages.sh"),
        ),
        (
            "windows",
            include_str!("../../../../scripts/release/windows-installer.ps1"),
        ),
    ] {
        let mut named: Vec<String> = RELEASE_ASSETS
            .iter()
            .filter(|(asset_os, _, _)| *asset_os == os)
            .map(|(_, _, template)| (*template).to_owned())
            .collect();
        named.sort();
        assert_eq!(
            templates_in(script),
            named,
            "the {os} installers' names: scripts/release and RELEASE_ASSETS disagree"
        );
    }
}

#[test]
fn drafts_and_prereleases_are_not_upgrades() {
    let draft = r#"{"tag_name":"v9.0.0","draft":true,"html_url":"https://example.com/draft"}"#;
    assert_eq!(
        evaluate_body("0.0.1", draft, "linux", "x86_64"),
        ReleaseCheckOutcome::NoPublishedRelease
    );
    let preview = r#"{"tag_name":"v9.0.0","prerelease":true}"#;
    assert_eq!(
        evaluate_body("0.0.1", preview, "macos", "x86_64"),
        ReleaseCheckOutcome::NoPublishedRelease
    );
}

#[test]
fn notes_excerpt_stops_at_four_lines_or_the_character_cap() {
    let long_line = "a".repeat(NOTES_MAX_CHARS + 20);
    let cut = notes_excerpt(&long_line);
    assert_eq!(cut.chars().count(), NOTES_MAX_CHARS + 1);
    assert!(cut.ends_with('…'));

    let many = "one\ntwo\nthree\nfour\nfive\n";
    assert_eq!(notes_excerpt(many), "one\ntwo\nthree\nfour…");
    assert_eq!(notes_excerpt("  just one  "), "just one");
}

#[test]
fn an_older_record_without_offer_fields_still_loads() {
    let raw = r#"{"last_checked_unix":1,"current_version":"0.0.1","outcome":{"kind":"available","tag":"v0.0.2","url":"https://example.com"}}"#;
    let record: ReleaseCheckRecord = serde_json::from_str(raw).unwrap();
    assert_eq!(record.outcome, available("v0.0.2", "https://example.com"));
}

#[test]
fn records_roundtrip_and_gate_the_auto_check() {
    let _sandbox = Sandbox::new();

    assert_eq!(last_record(), None);
    assert!(should_auto_check(1_000));

    persist_record("0.0.1", available("v0.0.2", RELEASES_PAGE_URL));
    let record = last_record().expect("record persisted");
    assert_eq!(record.current_version, "0.0.1");
    assert_eq!(record.outcome, available("v0.0.2", RELEASES_PAGE_URL));
    assert!(!should_auto_check(record.last_checked_unix + 60));
    assert!(should_auto_check(record.last_checked_unix + 24 * 60 * 60));
}
