#![cfg(windows)]

use aethryon_platform::{Counters, memory_use, replace_file};

#[test]
fn samples_cpu_and_memory() {
    let mut c = Counters::new(&[r"\Processor(_Total)\% Processor Time", r"\No\Such"]).unwrap();
    c.sample();
    std::thread::sleep(std::time::Duration::from_millis(1100));
    let values = c.sample();
    assert_eq!(values[0].as_ref().unwrap().len(), 1);
    assert!(values[1].is_none());
    let (used, total) = memory_use().unwrap();
    assert!(used > 0 && used <= total);
}

#[test]
fn replaces_a_file_and_leaves_no_temporary() {
    let d = std::env::temp_dir().join(format!("aethryon-replace-{}", std::process::id()));
    std::fs::create_dir_all(&d).unwrap();
    let file = d.join("a.txt");
    replace_file(&file, b"one").unwrap();
    replace_file(&file, b"two").unwrap();
    assert_eq!(std::fs::read(&file).unwrap(), b"two");
    assert_eq!(std::fs::read_dir(&d).unwrap().count(), 1);
    let _ = std::fs::remove_dir_all(d);
}
