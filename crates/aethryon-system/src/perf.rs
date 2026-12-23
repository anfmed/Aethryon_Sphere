//! Turns raw counter samples into the values shown as graphs.
use std::collections::HashMap;

pub const HISTORY: usize = 60;

pub const PATHS: [&str; 6] = [
    r"\Processor(_Total)\% Processor Time",
    r"\PhysicalDisk(_Total)\Disk Read Bytes/sec",
    r"\PhysicalDisk(_Total)\Disk Write Bytes/sec",
    r"\Network Interface(*)\Bytes Received/sec",
    r"\Network Interface(*)\Bytes Sent/sec",
    r"\GPU Engine(*)\Utilization Percentage",
];

pub type Sample = Vec<Option<Vec<(String, f64)>>>;

/// Like Task Manager: add up each engine over all processes, then take the busiest.
pub fn busiest_engine(items: &[(String, f64)]) -> f64 {
    let mut engines: HashMap<&str, f64> = HashMap::new();
    for (name, value) in items {
        let engine = name.find("luid_").map_or(name.as_str(), |i| &name[i..]);
        *engines.entry(engine).or_default() += value;
    }
    engines.into_values().fold(0.0, f64::max).min(100.0)
}

#[derive(Debug, Default, Clone)]
pub struct Series {
    pub name: &'static str,
    pub text: String,
    values: Vec<f64>,
    /// Fixed full scale, or 0 to scale to the largest value seen.
    scale: f64,
}

impl Series {
    fn push(&mut self, value: Option<f64>, text: impl FnOnce(f64) -> String) {
        let Some(v) = value else {
            self.text = "not available".into();
            return;
        };
        self.text = text(v);
        self.values.push(v);
        if self.values.len() > HISTORY {
            self.values.remove(0);
        }
    }

    /// Samples scaled to 0..1.
    pub fn graph(&self) -> Vec<f32> {
        let top = if self.scale > 0.0 {
            self.scale
        } else {
            self.values.iter().copied().fold(1024.0, f64::max)
        };
        self.values
            .iter()
            .map(|v| (v / top).clamp(0.0, 1.0) as f32)
            .collect()
    }
}

fn rate(v: f64) -> String {
    let units = ["B/s", "KB/s", "MB/s", "GB/s"];
    let (mut v, mut u) = (v, 0);
    while v >= 1024.0 && u < units.len() - 1 {
        v /= 1024.0;
        u += 1;
    }
    format!("{v:.1} {}", units[u])
}

pub struct History {
    pub series: [Series; 7],
}

impl Default for History {
    fn default() -> Self {
        let named = |name, scale| Series {
            name,
            scale,
            ..Series::default()
        };
        Self {
            series: [
                named("CPU", 100.0),
                named("Memory", 100.0),
                named("Disk read", 0.0),
                named("Disk write", 0.0),
                named("Network in", 0.0),
                named("Network out", 0.0),
                named("GPU", 100.0),
            ],
        }
    }
}

impl History {
    pub fn push(&mut self, sample: &Sample, memory: Option<(u64, u64)>) {
        let sum = |i: usize| {
            sample
                .get(i)
                .and_then(|s| s.as_ref())
                .map(|v| v.iter().map(|x| x.1).sum::<f64>())
        };
        let percent = |v: f64| format!("{v:.0}%");
        let [cpu, ram, read, write, rx, tx, gpu] = &mut self.series;
        cpu.push(sum(0).map(|v| v.min(100.0)), percent);
        let used = memory.map(|(used, total)| used as f64 * 100.0 / total.max(1) as f64);
        ram.push(used, |v| {
            let total = memory.map_or(0, |m| m.1) as f64 / 1_073_741_824.0;
            format!("{v:.0}% of {total:.1} GB")
        });
        read.push(sum(1), rate);
        write.push(sum(2), rate);
        rx.push(sum(3), rate);
        tx.push(sum(4), rate);
        let busy = sample
            .get(5)
            .and_then(|s| s.as_ref())
            .map(|v| busiest_engine(v));
        gpu.push(busy, percent);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gpu_takes_the_busiest_engine() {
        let items = [
            ("pid_1_luid_0_engtype_3D".to_string(), 30.0),
            ("pid_2_luid_0_engtype_3D".to_string(), 25.0),
            ("pid_1_luid_0_engtype_Copy".to_string(), 40.0),
        ];
        assert_eq!(busiest_engine(&items), 55.0);
    }

    #[test]
    fn history_is_bounded_and_missing_counters_say_so() {
        let mut h = History::default();
        let sample: Sample = vec![Some(vec![("_Total".into(), 50.0)]), None];
        for _ in 0..HISTORY + 5 {
            h.push(&sample, Some((1, 2)));
        }
        assert_eq!(h.series[0].graph().len(), HISTORY);
        assert_eq!(h.series[0].graph()[0], 0.5);
        assert_eq!(h.series[2].text, "not available");
    }
}
