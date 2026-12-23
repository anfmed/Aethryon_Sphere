//! Real registry round trip in a private per-process test key.
#![cfg(windows)]

use aethryon_core::journal::{Journal, Setting};
use aethryon_platform::UserRegistryString;

#[test]
fn journaled_value_is_restored() {
    let pid = std::process::id();
    let path = std::env::temp_dir().join(format!("aethryon-reg-{pid}.journal"));
    let _ = std::fs::remove_file(&path);
    let key = format!("Software\\AethryonTest\\{pid}");
    let mut value = UserRegistryString::new(&key, "Sample").unwrap();
    assert_eq!(value.read().unwrap(), None);

    let mut journal = Journal::open(path.clone()).unwrap();
    let index = journal.apply(&mut value, Some("বাংলা ✓")).unwrap();
    assert_eq!(value.read().unwrap().as_deref(), Some("বাংলা ✓"));
    journal.revert(index, &mut value).unwrap();
    assert_eq!(value.read().unwrap(), None);
    let _ = std::fs::remove_file(path);
}

#[test]
fn expandable_values_are_refused() {
    let key = format!("Software\\AethryonTest\\{}-expand", std::process::id());
    let full = format!("HKCU\\{key}");
    let reg = |args: &[&str]| {
        std::process::Command::new("reg")
            .args(args)
            .status()
            .unwrap()
    };
    let add = [
        "add",
        &full,
        "/v",
        "E",
        "/t",
        "REG_EXPAND_SZ",
        "/d",
        "%TEMP%\\x",
        "/f",
    ];
    assert!(reg(&add).success());
    let value = UserRegistryString::new(&key, "E").unwrap();
    assert!(value.read().is_err());
    assert!(reg(&["delete", &full, "/f"]).success());
}
