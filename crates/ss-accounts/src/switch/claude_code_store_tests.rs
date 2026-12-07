//! Claude Code's per-login storage: the Keychain item's name, the document
//! inside it, and which door the sign-in is read through.

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::process::{ExitStatus, Output};

use super::*;

/// A Keychain holding items by (service, account), remembering every call.
#[derive(Default)]
struct FakeKeychain {
    items: RefCell<BTreeMap<(String, String), String>>,
    calls: RefCell<Vec<String>>,
    /// Services whose item cannot be had (a locked Keychain).
    locked: Vec<String>,
}

impl CommandRunner for FakeKeychain {
    fn run(&self, program: &str, args: &[&str]) -> std::io::Result<Output> {
        assert_eq!(program, "/usr/bin/security", "the Keychain is only read through security");
        self.calls.borrow_mut().push(args.join(" "));
        let (verb, flags) = args.split_first().expect("security takes a verb");
        let verb = *verb;
        let (mut service, mut account) = (String::new(), String::new());
        for pair in flags.chunks(2) {
            match pair {
                ["-s", value] => service = (*value).to_string(),
                ["-a", value] => account = (*value).to_string(),
                _ => {}
            }
        }
        if self.locked.iter().any(|locked| *locked == service) {
            return Ok(answer(36, "", "security: keychain is locked"));
        }
        let key = (service, account);
        let existing = self.items.borrow().get(&key).cloned();
        match (verb, existing) {
            ("find-generic-password", Some(value)) => Ok(answer(0, &format!("{value}\n"), "")),
            ("find-generic-password", None) => Ok(answer(
                NOT_FOUND,
                "",
                "security: SecKeychainSearchCopyNext: The specified item could not be found",
            )),
            ("delete-generic-password", Some(_)) => {
                self.items.borrow_mut().remove(&key);
                Ok(answer(0, "", ""))
            }
            ("delete-generic-password", None) => Ok(answer(NOT_FOUND, "", "not found")),
            _ => panic!("unexpected security call: {verb} {flags:?}"),
        }
    }
}

impl FakeKeychain {
    fn put(&self, service: &str, account: &str, value: &str) {
        self.items
            .borrow_mut()
            .insert((service.to_string(), account.to_string()), value.to_string());
    }

    fn calls(&self) -> Vec<String> {
        self.calls.borrow().clone()
    }
}

/// The process `security` came back as, with a portable exit code.
fn answer(code: i32, stdout: &str, stderr: &str) -> Output {
    #[cfg(unix)]
    let status = {
        use std::os::unix::process::ExitStatusExt;
        ExitStatus::from_raw(code << 8)
    };
    #[cfg(windows)]
    let status = {
        use std::os::windows::process::ExitStatusExt;
        ExitStatus::from_raw(code as u32)
    };
    Output {
        status,
        stdout: stdout.as_bytes().to_vec(),
        stderr: stderr.as_bytes().to_vec(),
    }
}

const TOLD: &str = "/tmp/skillstar-claude-login-0Al1ce";

/// The sign-in as the CLI documents it: one line of JSON, written as hex.
fn sealed(sign_in: &str) -> String {
    sign_in
        .as_bytes()
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

fn accounts() -> Vec<String> {
    keychain_accounts(Some("dev"))
}

#[test]
fn the_item_is_named_after_the_directory_exactly_as_the_cli_was_told_it() {
    // The vectors are SHA-256 of the spelled directory, taken from an
    // independent implementation; the CLI names its item by the first 8 hex.
    assert_eq!(keychain_service(""), "Claude Code-credentials-e3b0c442");
    assert_eq!(
        keychain_service(TOLD),
        "Claude Code-credentials-a2ecd242"
    );
    assert_eq!(
        keychain_service("/Users/dev/Library/Application Support/skillstar/claude-login"),
        "Claude Code-credentials-b89e7ef1",
        "the directory is hashed as spelled: spaces and all, nothing normalized away"
    );
    // The user's own item is never a name this module produces.
    assert_ne!(keychain_service("/Users/dev/.claude"), SERVICE_STEM);
}

#[test]
fn the_sign_in_is_sought_under_the_login_name_then_the_cli_fallback() {
    assert_eq!(keychain_accounts(Some("dev")), ["dev", "claude-code-user"]);
    assert_eq!(keychain_accounts(None), ["claude-code-user"]);
    assert_eq!(
        keychain_accounts(Some("bad name")),
        ["claude-code-user"],
        "a name the CLI will not use is not asked for"
    );
    assert_eq!(keychain_accounts(Some("claude-code-user")), ["claude-code-user"]);
}

#[test]
fn an_item_is_read_as_the_text_it_encodes_or_as_hex() {
    let plain = r#"{"claudeAiOauth":{"accessToken":"at-1"}}"#;
    assert_eq!(decode_item(&format!("{plain}\n")).expect("plain"), plain);
    assert_eq!(decode_item(&sealed(plain)).expect("hex"), plain);
    for unreadable in ["", "7", "zz", "not hex at all"] {
        assert!(
            matches!(decode_item(unreadable), Err(AccountError::Client(_))),
            "{unreadable:?} must not read as a document"
        );
    }
    // Valid hex that is not text is refused as well.
    assert!(decode_item("fffe").is_err());
    // Hex that decodes is text; whether it is a sign-in is the reader's to say.
    assert_eq!(decode_item("7b").expect("one byte"), "{");
    let keychain = FakeKeychain::default();
    keychain.put(&keychain_service(TOLD), "dev", "7b");
    let error = read_login(&keychain, TOLD, &accounts()).expect_err("not a document");
    assert!(error.to_string().contains("不是合法 JSON"), "{error}");
}

#[test]
fn the_keychain_item_is_read_before_the_file_and_stops_the_search() {
    let keychain = FakeKeychain::default();
    let service = keychain_service(TOLD);
    keychain.put(
        &service,
        "dev",
        &sealed(r#"{"claudeAiOauth":{"accessToken":"at-item","refreshToken":"rt-item","expiresAt":1800000000000,"subscriptionType":"pro"}}"#),
    );

    let login = read_login(&keychain, TOLD, &accounts())
        .expect("read")
        .expect("the item holds a sign-in");
    assert_eq!(login.tokens.access_token, "at-item");
    assert_eq!(login.tokens.refresh_token.as_deref(), Some("rt-item"));
    assert_eq!(login.tokens.expires_at, Some(1_800_000_000));
    assert_eq!(login.identity.plan.as_deref(), Some("pro"));
    assert_eq!(login.provider_state, Some(serde_json::json!({ "plan": "pro" })));
    assert!(login.source.contains("dev"), "{}", login.source);
    assert_eq!(
        keychain.calls(),
        vec![format!("find-generic-password -a dev -s {service} -w")],
        "the second account is not asked once the first answers"
    );
}

#[test]
fn an_emptied_item_counts_as_found_so_no_file_is_read_beside_it() {
    let keychain = FakeKeychain::default();
    keychain.put(&keychain_service(TOLD), "dev", "{}");
    assert!(
        read_login(&keychain, TOLD, &accounts())
            .expect("read")
            .is_none(),
        "the CLI reads no file beside its item, so an emptied item is no sign-in"
    );
}

#[test]
fn without_an_item_the_sign_in_comes_from_the_file() {
    let dir = tempfile::tempdir().expect("temp dir");
    let told = dir.path().join("cfg").to_string_lossy().into_owned();
    std::fs::create_dir_all(&told).expect("config dir");
    std::fs::write(
        Path::new(&told).join(CREDENTIALS_FILE),
        r#"{"claudeAiOauth":{"accessToken":"at-file","refreshToken":"rt-file"}}"#,
    )
    .expect("credentials file");

    // Off a Mac there is no Keychain at all: the file is the only door.
    let keychain = FakeKeychain::default();
    let login = read_login(&keychain, &told, &[])
        .expect("read")
        .expect("the file holds a sign-in");
    assert_eq!(login.tokens.access_token, "at-file");
    assert!(keychain.calls().is_empty(), "no account, no security call");

    // With an item missing on a Mac, the file is still read.
    let login = read_login(&keychain, &told, &accounts())
        .expect("read")
        .expect("falls through to the file");
    assert_eq!(login.tokens.access_token, "at-file");
    assert_eq!(keychain.calls().len(), 2, "both accounts were asked");

    std::fs::remove_file(Path::new(&told).join(CREDENTIALS_FILE)).expect("remove");
    assert!(read_login(&keychain, &told, &accounts()).expect("read").is_none());
}

#[test]
fn a_sign_in_spilled_over_several_items_is_refused_by_name() {
    let keychain = FakeKeychain::default();
    keychain.put(
        &keychain_service(TOLD),
        "dev",
        r#"{"claudeAiOauth":{"accessToken":"at-1"},"keychainOverflow":{"slot":"a"}}"#,
    );
    let error = read_login(&keychain, TOLD, &accounts()).expect_err("spilled over");
    assert!(error.to_string().contains("多个钥匙串条目"), "{error}");
}

#[test]
fn a_locked_keychain_is_an_error_not_an_absent_sign_in() {
    let service = keychain_service(TOLD);
    let mut keychain = FakeKeychain::default();
    keychain.locked.push(service.clone());
    let error = read_login(&keychain, TOLD, &accounts()).expect_err("locked");
    assert!(error.to_string().contains("钥匙串条目失败"), "{error}");
}

#[test]
fn forgetting_removes_every_item_of_the_login_and_tolerates_the_missing() {
    let keychain = FakeKeychain::default();
    let service = keychain_service(TOLD);
    keychain.put(&service, "dev", "{}");
    keychain.put(&format!("{service}-overflow-b"), "claude-code-user", "{}");

    forget_login(&keychain, TOLD, &accounts()).expect("forget");
    assert!(keychain.items.borrow().is_empty(), "nothing of the login stays behind");
    let calls = keychain.calls();
    assert_eq!(calls.len(), 6, "three items, two accounts each: {calls:?}");
    assert!(calls.iter().all(|call| call.starts_with("delete-generic-password")));

    // Already gone is as good as removed.
    forget_login(&keychain, TOLD, &accounts()).expect("forget again");
}

#[test]
fn a_refused_removal_is_reported_after_the_rest_was_tried() {
    let keychain = FakeKeychain::default();
    let service = keychain_service(TOLD);
    keychain.put(&service, "dev", "{}");
    keychain.put(&format!("{service}-overflow-a"), "dev", "{}");
    // The main item cannot be removed; the overflow one can.
    let refusing = FakeKeychain {
        items: RefCell::new(keychain.items.borrow().clone()),
        locked: vec![service.clone()],
        ..Default::default()
    };

    let error = forget_login(&refusing, TOLD, &accounts()).expect_err("one refusal");
    assert!(error.to_string().contains("删除"), "{error}");
    // Only the refused item stays; its refusal did not spare the other.
    let left: Vec<(String, String)> = refusing
        .items
        .borrow()
        .keys()
        .cloned()
        .collect();
    assert_eq!(left, vec![(service.clone(), "dev".to_string())]);
}

#[test]
fn without_a_keychain_nothing_is_deleted() {
    let keychain = FakeKeychain::default();
    forget_login(&keychain, TOLD, &[]).expect("nothing to forget");
    assert!(keychain.calls().is_empty());
}
