use std::time::Instant;

use aethryon_core::journal::{Journal, State};
use aethryon_core::{Error, Result};
use aethryon_platform as os;
use aethryon_ui::{Action, Ui};
use aethryon_window::{App, Command, Options, Response};

use crate::app::{CpuHistory, Effect, Page, Row, System};
use crate::events;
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
                    cells: {
                        let load = p.working_set.map_or(0.0, |m| m as f32 / 1_073_741_824.0);
                        let busy = cpu.trim_end_matches('%').parse::<f32>().unwrap_or(0.0) / 100.0;
                        vec![
                            (p.pid.to_string(), None),
                            (cpu.clone(), Some(busy)),
                            (memory.clone(), Some(load)),
                        ]
                    },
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
                cells: vec![("enabled".into(), None)],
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
                    cells: vec![("disabled".into(), None)],
                    ..Row::default()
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

    /// Subkeys have row key 0, values 1.
    fn registry(&self) -> Result<Vec<Row>> {
        let plain = |key, name: String, kind: &str, data: String| Row {
            key,
            name,
            cells: vec![(kind.into(), None), (data, None)],
            ..Row::default()
        };
        if self.view.key.is_empty() {
            let roots = ["HKCU", "HKLM"];
            return Ok(roots
                .map(|r| plain(0, r.into(), "key", String::new()))
                .into());
        }
        let (keys, values) = os::registry_list(&self.view.key)?;
        let mut rows: Vec<Row> = keys
            .into_iter()
            .map(|k| plain(0, k, "key", String::new()))
            .collect();
        rows.extend(values.into_iter().map(|(name, kind, data)| {
            let name = if name.is_empty() {
                "(Default)".into()
            } else {
                name
            };
            plain(1, name, kind, data)
        }));
        Ok(rows)
    }

    fn reload(&mut self) {
        if self.view.page == Page::Performance {
            self.sample();
            return;
        }
        let rows = match self.view.page {
            Page::Performance => return,
            Page::Events => os::recent_events("System", 300).map(|list| {
                list.iter()
                    .enumerate()
                    .map(|(i, xml)| {
                        let e = events::parse(xml);
                        let cells = vec![(e.level.into(), None), (e.id, None), (e.time, None)];
                        Row {
                            key: i as u32,
                            name: e.source,
                            cells,
                            ..Row::default()
                        }
                    })
                    .collect()
            }),
            Page::Registry => self.registry(),
            Page::Devices => os::devices().map(|list| {
                list.into_iter()
                    .enumerate()
                    .map(|(i, d)| Row {
                        key: i as u32,
                        name: d.name,
                        cells: vec![(d.class, None)],
                        ..Row::default()
                    })
                    .collect()
            }),
            Page::Disks => Ok(os::volumes()
                .into_iter()
                .enumerate()
                .map(|(i, v)| {
                    let used = 1.0 - v.free as f32 / v.total.max(1) as f32;
                    let gb = |b: u64| format!("{:.1} GB", b as f64 / 1_073_741_824.0);
                    Row {
                        key: i as u32,
                        name: format!("{}  {}", v.root, v.label),
                        cells: vec![
                            (v.format, None),
                            (gb(v.free), None),
                            (gb(v.total), None),
                            (format!("{:.0}%", used * 100.0), Some(used)),
                        ],
                        ..Row::default()
                    }
                })
                .collect()),
            Page::Processes => self.processes(),
            Page::Services => os::services().map(|list| {
                list.into_iter()
                    .enumerate()
                    .map(|(i, s)| Row {
                        key: i as u32 * 2 + u32::from(s.running),
                        cells: vec![
                            (if s.running { "running" } else { "stopped" }.into(), None),
                            (s.name, None),
                        ],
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
                .map(|(k, (name, value))| Row {
                    key: k as u32,
                    name: name.into(),
                    cells: vec![(value, None)],
                    ..Row::default()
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
            Effect::SetService(name, run) => os::set_service_running(&name, run),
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
