#![cfg(windows)]

use aethryon_platform::{devices, recent_events, registry_list, set_service_running, volumes};

#[test]
fn reads_system_information() {
    assert!(!recent_events("System", 3).unwrap().is_empty());
    let (keys, _) = registry_list(r"HKLM\SOFTWARE\Microsoft").unwrap();
    assert!(keys.iter().any(|k| k == "Windows"));
    assert!(registry_list("HKXX").is_err());
    assert!(!devices().unwrap().is_empty());
    assert!(volumes().iter().any(|v| v.total > 0));
    assert!(set_service_running("aethryon-no-such-service", true).is_err());
}
