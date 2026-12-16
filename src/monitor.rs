use std::collections::VecDeque;
use std::io;
use std::sync::{Arc, Mutex, mpsc};
use std::thread;
use std::time::{Duration, Instant};

use sysinfo::{MemoryRefreshKind, ProcessRefreshKind, ProcessesToUpdate, System};

use crate::devices::{DeviceCollector, DeviceReading};
use crate::services::{self, Service};

const SAMPLE_INTERVAL: Duration = Duration::from_secs(1);
const SERVICE_INTERVAL: Duration = Duration::from_secs(5);
pub const HISTORY_WINDOW: Duration = Duration::from_secs(60);

pub struct Process {
    pub pid: u32,
    pub name: String,
    pub search_name: String,
    pub cpu: Option<f32>,
    pub memory: u64,
    pub parent_pid: Option<u32>,
    pub age_secs: Option<u64>,
}

#[derive(Clone, Copy)]
pub struct Reading {
    pub time: Instant,
    pub cpu: Option<f32>,
    pub memory_used: u64,
    pub memory_total: u64,
}

impl Reading {
    pub fn memory_percent(&self) -> Option<f32> {
        (self.memory_total > 0)
            .then(|| (self.memory_used as f64 / self.memory_total as f64 * 100.0) as f32)
            .and_then(percent)
    }
}

pub struct Snapshot {
    pub processes: Vec<Process>,
    pub history: VecDeque<Reading>,
    pub logical_cpu_usage: Vec<Option<f32>>,
    pub devices: Vec<DeviceReading>,
    pub services: Arc<io::Result<Vec<Service>>>,
}

pub struct Monitor {
    latest: Arc<Mutex<Option<Arc<Snapshot>>>>,
    // Dropping the sender also wakes the worker when it is waiting between samples.
    _stop: mpsc::Sender<()>,
}

impl Monitor {
    pub fn start(notify: impl Fn() + Send + 'static) -> io::Result<Self> {
        let mut system = System::new().map_err(io::Error::other)?;
        let latest = Arc::new(Mutex::new(None));
        let publish_to = Arc::clone(&latest);
        let (stop, stop_rx) = mpsc::channel();

        thread::Builder::new()
            .name("tuskmanager-sampler".into())
            .spawn(move || {
                let mut history: VecDeque<Reading> = VecDeque::new();
                let mut devices = DeviceCollector::new();
                let mut service_sample = None;
                let interval = SAMPLE_INTERVAL.max(sysinfo::MINIMUM_CPU_UPDATE_INTERVAL);

                loop {
                    let cpu_ready = !history.is_empty();
                    system.refresh_cpu_usage();
                    system.refresh_memory_specifics(MemoryRefreshKind::nothing().with_ram());
                    system.refresh_processes_specifics(
                        ProcessesToUpdate::All,
                        true,
                        ProcessRefreshKind::nothing()
                            .with_cpu()
                            .with_memory()
                            .without_tasks(),
                    );
                    let now = Instant::now();
                    while history
                        .front()
                        .is_some_and(|reading| now.duration_since(reading.time) > HISTORY_WINDOW)
                    {
                        history.pop_front();
                    }
                    history.push_back(Reading {
                        time: now,
                        cpu: cpu_ready
                            .then(|| system.global_cpu_usage())
                            .and_then(percent),
                        memory_used: system.used_memory(),
                        memory_total: system.total_memory(),
                    });

                    let logical_cpus = system.cpus().len().max(1) as f32;
                    let logical_cpu_usage = system
                        .cpus()
                        .iter()
                        .map(|cpu| cpu_ready.then(|| cpu.usage()).and_then(percent))
                        .collect();
                    let processes = system
                        .processes()
                        .values()
                        .map(|process| {
                            let name = display_name(&process.name().to_string_lossy());
                            Process {
                                pid: process.pid().as_u32(),
                                search_name: name.to_lowercase(),
                                name,
                                cpu: cpu_ready
                                    .then(|| process.cpu_usage() / logical_cpus)
                                    .and_then(percent),
                                memory: process.memory(),
                                parent_pid: process.parent().map(|pid| pid.as_u32()),
                                age_secs: (process.start_time() > 0).then(|| process.run_time()),
                            }
                        })
                        .collect();

                    let device_readings = devices.sample(now);
                    let (service_time, service_inventory) = service_sample
                        .get_or_insert_with(|| (Instant::now(), Arc::new(services::inventory())));
                    if service_time.elapsed() >= SERVICE_INTERVAL {
                        *service_time = Instant::now();
                        *service_inventory = Arc::new(services::inventory());
                    }

                    let snapshot = Arc::new(Snapshot {
                        processes,
                        history: history.clone(),
                        logical_cpu_usage,
                        devices: device_readings,
                        services: Arc::clone(service_inventory),
                    });
                    *publish_to.lock().expect("snapshot lock poisoned") = Some(snapshot);
                    notify();

                    if stop_rx.recv_timeout(interval) != Err(mpsc::RecvTimeoutError::Timeout) {
                        break;
                    }
                }
            })?;

        Ok(Self {
            latest,
            _stop: stop,
        })
    }

    pub fn latest(&self) -> Option<Arc<Snapshot>> {
        self.latest.lock().expect("snapshot lock poisoned").clone()
    }
}

fn percent(value: f32) -> Option<f32> {
    value.is_finite().then(|| value.clamp(0.0, 100.0))
}

fn display_name(name: &str) -> String {
    let name = sanitize_label(name);
    if name.trim().is_empty() {
        return "Unknown process".into();
    }
    name
}

pub(crate) fn sanitize_label(name: &str) -> String {
    name.chars()
        .map(|character| match character {
            '\u{061c}'
            | '\u{200e}'
            | '\u{200f}'
            | '\u{202a}'..='\u{202e}'
            | '\u{2066}'..='\u{2069}' => '\u{fffd}',
            character if character.is_control() => '\u{fffd}',
            character => character,
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn publishes_process_data_then_calculates_cpu_deltas() {
        let (notify, updates) = mpsc::channel();
        let monitor = Monitor::start(move || {
            let _ = notify.send(());
        })
        .unwrap();

        updates.recv_timeout(Duration::from_secs(10)).unwrap();
        let first = monitor.latest().unwrap();
        assert!(first.history.back().unwrap().memory_total > 0);
        assert!(
            first
                .processes
                .iter()
                .any(|row| row.pid == std::process::id())
        );

        updates.recv_timeout(Duration::from_secs(10)).unwrap();
        let second = monitor.latest().unwrap();
        assert!(second.history.back().unwrap().cpu.is_some());
        assert!(second.history.len() >= 2);
    }

    #[test]
    fn sanitizes_process_labels_for_single_line_display() {
        assert_eq!(display_name("hello\nworld\u{202e}.exe"), "hello�world�.exe");
        assert_eq!(display_name("  "), "Unknown process");
        assert_eq!(display_name("東京.exe"), "東京.exe");
    }
}
