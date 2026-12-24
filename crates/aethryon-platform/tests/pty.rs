#![cfg(windows)]

use std::time::{Duration, Instant};

use aethryon_platform::Pty;

#[test]
fn runs_a_command_and_reads_its_output() {
    let mut pty = Pty::spawn("cmd.exe /q /k", 80, 24).unwrap();
    pty.write(b"echo aethryon-%OS%\r").unwrap();
    let mut seen = String::new();
    let start = Instant::now();
    while !seen.contains("aethryon-Windows_NT") && start.elapsed() < Duration::from_secs(20) {
        if let Ok(chunk) = pty.output.recv_timeout(Duration::from_millis(200)) {
            seen.push_str(&String::from_utf8_lossy(&chunk));
        }
    }
    assert!(seen.contains("aethryon-Windows_NT"), "{seen:?}");
}
