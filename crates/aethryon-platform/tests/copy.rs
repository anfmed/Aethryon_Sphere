#![cfg(windows)]

use std::cell::Cell;

use aethryon_platform::copy_file;

#[test]
fn copies_once_reports_bytes_and_cancels_cleanly() {
    let d = std::env::temp_dir().join(format!("aethryon-copy-{}", std::process::id()));
    std::fs::create_dir_all(&d).unwrap();
    let (from, to, other) = (d.join("from"), d.join("to"), d.join("other"));
    std::fs::write(&from, vec![7u8; 3 << 20]).unwrap();
    let bytes = Cell::new(0);
    copy_file(&from, &to, &|n| {
        bytes.set(bytes.get() + n);
        true
    })
    .unwrap();
    assert_eq!(bytes.get(), 3 << 20);
    assert!(copy_file(&from, &to, &|_| true).is_err());
    assert!(copy_file(&from, &other, &|_| false).is_err());
    assert!(!other.exists());
    let _ = std::fs::remove_dir_all(d);
}
