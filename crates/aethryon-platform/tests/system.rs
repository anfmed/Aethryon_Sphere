#![cfg(windows)]

use aethryon_platform::{end_process, processes, recycle, services};

#[test]
fn lists_processes_and_services() {
    let me = std::process::id();
    let list = processes().unwrap();
    assert!(list.iter().any(|p| p.pid == me && p.working_set.is_some()));
    assert!(!services().unwrap().is_empty());
}

#[test]
fn ends_only_what_is_allowed() {
    assert!(end_process(4).is_err());
    assert!(end_process(std::process::id()).is_err());
    let mut child = std::process::Command::new("cmd")
        .args(["/c", "ping -n 30 127.0.0.1 >nul"])
        .spawn()
        .unwrap();
    end_process(child.id()).unwrap();
    assert!(!child.wait().unwrap().success());
}

#[test]
fn refuses_to_delete_a_root() {
    assert!(recycle(std::path::Path::new(r"C:\")).is_err());
    assert!(recycle(std::path::Path::new("relative")).is_err());
}
