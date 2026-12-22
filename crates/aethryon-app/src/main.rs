//! Milestone 1 diagnostic tool. Read-only apart from its own log and config folder.
#![forbid(unsafe_code)]

#[cfg(windows)]
fn run() -> aethryon_core::Result<()> {
    use aethryon_core::config::Config;
    use aethryon_core::journal::Journal;
    use aethryon_core::log::{Level, Logger};
    use aethryon_platform::{InstanceLock, SystemInfo, data_dir, enable_dpi_awareness};

    enable_dpi_awareness();
    let _lock = InstanceLock::acquire("Aethryon")?;
    let dir = data_dir()?;
    let logger = Logger::new(dir.join("aethryon.log"), 256 * 1024);
    let info = SystemInfo::query()?;
    let (_, config) = Config::load(&dir.join("aethryon.conf"))?;
    let journal = Journal::open(dir.join("changes.journal"))?;
    logger.log(Level::Info, "diagnostics run")?;

    println!("Aethryon {} diagnostics", env!("CARGO_PKG_VERSION"));
    println!("Windows   : {} build {}", info.major, info.build);
    println!("Supported : {}", info.is_supported());
    println!("Memory    : {} MB", info.memory_mb);
    println!("Monitors  : {}", info.monitors);
    println!("Elevated  : {}", info.elevated);
    println!("Config    : {config:?}");
    println!("Journal   : {} entries", journal.entries().len());
    println!("Data      : {}", dir.display());
    Ok(())
}

#[cfg(not(windows))]
fn run() -> aethryon_core::Result<()> {
    Err(aethryon_core::Error::System(
        "Aethryon runs on Windows only".into(),
    ))
}

fn main() -> std::process::ExitCode {
    match run() {
        Ok(()) => std::process::ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("aethryon: {e}");
            std::process::ExitCode::FAILURE
        }
    }
}
