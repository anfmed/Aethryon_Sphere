use std::time::Instant;

use aethryon_core::journal::{Journal, State};
use aethryon_core::{Error, Result};
use aethryon_platform as os;
use aethryon_ui::{Action, Ui};
use aethryon_window::{App, Command, Options, Response};

use crate::app::{CpuHistory, Effect, Page, Row, System};
use crate::perf::PATHS;

const RUN: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";

struct Window {
    view: System,
    journal: Journal,
    cpu: CpuHistory,
    sampled: Instant,
    counters: Option<os::Counters>,
}

impl Window {
    fn processes(&mut self) -> Result<Vec<Row>> {
        let wall = (self.sampled.elapsed().as_nanos() / 100) as u64;
        self.sampled = Instant::now();
        let count = std::thread::available_parallelism().map_or(1, |n| n.get());
        let list = os::processes()?;
        self.view.status = format!("{} processes", list.len());
        Ok(list
            .into_iter()
            .map(|p| {
                let cpu = p.cpu_time.map(|t| self.cpu.update(p.pid, t, wall, count));
                let memory = p
                    .working_set
                    .map_or("-".into(), |m| format!("{} MB", m / 1_048_576));
                let cpu = cpu.map_or("-".into(), |c| format!("{c}%"));
                Row {
                    key: p.pid,
                    detail: format!("PID {}   CPU {cpu}   {memory}", p.pid),
                    name: p.name,
                    weight: p.working_set.unwrap_or(0),
                }
            })
            .collect())
    }

    /// Enabled values come from the registry, disabled ones from the journal.
    /// The lowest bit of a row key is 1 for enabled entries.
    fn startup(&self) -> Result<Vec<Row>> {
        let mut rows: Vec<Row> = os::user_startup_entries(RUN)?
            .into_iter()
            .map(|name| Row {
                name,
                detail: "enabled".into(),
                ..Row::default()
            })
            .collect();
        for (i, row) in rows.iter_mut().enumerate() {
            row.key = i as u32 * 2 + 1;
        }
        let prefix = format!("HKCU\\{RUN}\\");
        for (i, e) in self.journal.entries().iter().enumerate() {
            if let Some(name) = e.target.strip_prefix(&prefix)
                && e.state == State::Applied
                && e.new.is_none()
                && !rows.iter().any(|r| r.name == name)
            {
                let key = 0x1000_0000 + i as u32 * 2;
                rows.push(Row {
                    key,
                    name: name.into(),
                    detail: "disabled".into(),
                    weight: 0,
                });
            }
        }
        Ok(rows)
    }

    fn set_startup(&mut self, name: &str, enable: bool) -> Result<()> {
        let mut value = os::UserRegistryString::new(RUN, name)?;
        if !enable {
            return self.journal.apply(&mut value, None).map(drop);
        }
        let target = format!("HKCU\\{RUN}\\{name}");
        let index = self
            .journal
            .entries()
            .iter()
            .rposition(|e| e.target == target && e.state == State::Applied && e.new.is_none())
            .ok_or_else(|| Error::Conflict("no saved value to restore".into()))?;
        self.journal.revert(index, &mut value)
    }

    fn sample(&mut self) {
        if let Some(counters) = &mut self.counters {
            let sample = counters.sample();
            self.view.history.push(&sample, os::memory_use());
        } else {
            self.view.status = "Performance counters are not available".into();
        }
    }

    fn reload(&mut self) {
        if self.view.page == Page::Performance {
            self.sample();
            return;
        }
        let rows = match self.view.page {
            Page::Performance => return,
            Page::Processes => self.processes(),
            Page::Services => os::services().map(|list| {
                list.into_iter()
                    .enumerate()
                    .map(|(i, s)| Row {
                        key: i as u32,
                        detail: format!(
                            "{}   {}",
                            if s.running { "running" } else { "stopped" },
                            s.name
                        ),
                        name: s.display,
                        weight: 0,
                    })
                    .collect()
            }),
            Page::Startup => self.startup(),
            Page::Summary => os::SystemInfo::query().map(|i| {
                [
                    ("Windows", format!("{} build {}", i.major, i.build)),
                    ("Memory", format!("{} MB", i.memory_mb)),
                    ("Monitors", i.monitors.to_string()),
                    ("Administrator", i.elevated.to_string()),
                ]
                .into_iter()
                .enumerate()
                .map(|(k, (name, detail))| Row {
                    key: k as u32,
                    name: name.into(),
                    detail,
                    weight: 0,
                })
                .collect()
            }),
        };
        match rows {
            Ok(rows) => self.view.set_rows(rows),
            Err(e) => self.view.status = e.to_string(),
        }
    }
}

impl App for Window {
    fn build(&self, ui: &mut Ui, width: f32, height: f32) {
        self.view.build(ui, width, height);
    }
    fn handle(&mut self, action: Action) -> Response {
        let result = match self.view.handle(action) {
            Effect::None => return Response::Redraw,
            Effect::Reload => Ok(()),
            Effect::EndProcess(pid) => os::end_process(pid),
            Effect::SetStartup(name, enable) => self.set_startup(&name, enable),
        };
        self.reload();
        if let Err(e) = result {
            self.view.status = e.to_string();
        }
        Response::Redraw
    }
    fn command(&mut self, command: Command) -> Response {
        match command {
            Command::Delete => self.view.request_action(),
            Command::Refresh => self.reload(),
            _ => {}
        }
        Response::Redraw
    }
    fn scroll(&mut self, steps: i32) {
        self.view.scroll(steps);
    }
    fn tick(&mut self) -> bool {
        let live = matches!(self.view.page, Page::Processes | Page::Performance);
        if live {
            self.reload();
        }
        live
    }
}

/// Restores startup values whose change was interrupted.
fn recover(journal: &mut Journal) {
    let prefix = format!("HKCU\\{RUN}\\");
    let pending: Vec<(usize, String)> = journal
        .entries()
        .iter()
        .enumerate()
        .filter(|(_, e)| e.state == State::Pending)
        .filter_map(|(i, e)| Some((i, e.target.strip_prefix(&prefix)?.to_string())))
        .collect();
    for (index, name) in pending {
        if let Ok(mut value) = os::UserRegistryString::new(RUN, &name) {
            // A conflict stays pending and keeps that entry from being changed.
            let _ = journal.revert(index, &mut value);
        }
    }
}

pub fn run() -> std::result::Result<(), Box<dyn std::error::Error>> {
    let _lock = os::InstanceLock::acquire("Aethryon.System")?;
    let mut journal = Journal::open(os::data_dir()?.join("startup.journal"))?;
    recover(&mut journal);
    let mut window = Window {
        view: System::default(),
        journal,
        cpu: CpuHistory::default(),
        sampled: Instant::now(),
        counters: os::Counters::new(&PATHS).ok(),
    };
    window.reload();
    let options = Options {
        title: "Aethryon System".into(),
        tick_ms: 2000,
        ..Options::default()
    };
    aethryon_window::run(Box::new(window), options)?;
    Ok(())
}
