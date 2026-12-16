use std::collections::HashMap;
use std::ffi::OsString;
#[cfg(not(windows))]
use std::path::PathBuf;
use std::time::{Duration, Instant};

#[cfg(not(windows))]
use sysinfo::{DiskRefreshKind, Disks};
use sysinfo::{MacAddr, Networks};

#[cfg(windows)]
mod windows_disks;
#[cfg(windows)]
use windows_disks::WindowsDisks;

#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub enum DeviceKind {
    Disk,
    Network,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct DeviceReading {
    pub(crate) key: DeviceKey,
    pub kind: DeviceKind,
    pub name: String,
    pub incoming: Option<u64>,
    pub outgoing: Option<u64>,
}

#[derive(Clone, Debug, Eq, Hash, PartialEq)]
pub(crate) enum DeviceKey {
    #[cfg(not(windows))]
    Disk(PathBuf, Option<u64>),
    #[cfg(windows)]
    Volume(Vec<u16>),
    Network(OsString, MacAddr),
}

#[derive(Clone, Copy)]
struct Counters {
    incoming: u64,
    outgoing: u64,
}

pub(crate) struct DeviceCollector {
    #[cfg(not(windows))]
    disks: Option<Disks>,
    #[cfg(windows)]
    disks: Option<WindowsDisks>,
    networks: Option<Networks>,
    previous: HashMap<DeviceKey, Counters>,
    sampled_at: Option<Instant>,
}

impl DeviceCollector {
    pub(crate) fn new() -> Self {
        Self {
            #[cfg(not(windows))]
            disks: Disks::new().ok(),
            #[cfg(windows)]
            disks: WindowsDisks::new(),
            networks: Networks::new().ok(),
            previous: HashMap::new(),
            sampled_at: None,
        }
    }

    pub(crate) fn sample(&mut self, now: Instant) -> Vec<DeviceReading> {
        let elapsed = self
            .sampled_at
            .replace(now)
            .and_then(|previous| now.checked_duration_since(previous));
        let previous = std::mem::take(&mut self.previous);
        #[cfg(not(windows))]
        let mut readings = Vec::with_capacity(previous.len());
        #[cfg(windows)]
        let mut readings = self
            .disks
            .as_mut()
            .map_or_else(Vec::new, WindowsDisks::sample);

        let mut observe =
            |key, kind, name, totals: Option<Counters>| {
                let rates = totals.zip(previous.get(&key)).zip(elapsed).map(
                    |((totals, previous), elapsed)| {
                        (
                            bytes_per_second(previous.incoming, totals.incoming, elapsed),
                            bytes_per_second(previous.outgoing, totals.outgoing, elapsed),
                        )
                    },
                );
                if let Some(totals) = totals {
                    self.previous.insert(key.clone(), totals);
                }
                let (incoming, outgoing) = rates.unwrap_or_default();
                readings.push(DeviceReading {
                    key,
                    kind,
                    name,
                    incoming,
                    outgoing,
                });
            };

        #[cfg(not(windows))]
        if let Some(disks) = &mut self.disks {
            disks.refresh_specifics(true, DiskRefreshKind::nothing().with_io_usage());
            for disk in disks.iter() {
                let mount = clean_label(&disk.mount_point().to_string_lossy());
                let label = clean_label(&disk.name().to_string_lossy());
                let name = match (mount.is_empty(), label.is_empty() || label == mount) {
                    (true, true) => "Unnamed volume".to_owned(),
                    (true, false) => label,
                    (false, true) => mount,
                    (false, false) => format!("{mount} ({label})"),
                };
                let usage = disk.usage();
                // sysinfo leaves both totals at zero when volume I/O counters are unavailable.
                let totals = (usage.total_read_bytes != 0 || usage.total_written_bytes != 0)
                    .then_some(Counters {
                        incoming: usage.total_read_bytes,
                        outgoing: usage.total_written_bytes,
                    });
                observe(
                    DeviceKey::Disk(disk.mount_point().to_owned(), disk.id()),
                    DeviceKind::Disk,
                    name,
                    totals,
                );
            }
        }

        if let Some(networks) = &mut self.networks {
            networks.refresh(true);
            for (interface, data) in networks.iter() {
                let name = clean_label(&interface.to_string_lossy());
                let name = if name.is_empty() {
                    "Unnamed interface".to_owned()
                } else {
                    name
                };
                observe(
                    DeviceKey::Network(interface.clone(), data.mac_address()),
                    DeviceKind::Network,
                    name,
                    Some(Counters {
                        incoming: data.total_received(),
                        outgoing: data.total_transmitted(),
                    }),
                );
            }
        }

        readings.sort_unstable_by(|a, b| {
            (a.kind, &a.name, a.incoming, a.outgoing)
                .cmp(&(b.kind, &b.name, b.incoming, b.outgoing))
        });
        readings
    }
}

fn bytes_per_second(old: u64, new: u64, elapsed: Duration) -> Option<u64> {
    let bytes = u128::from(new.checked_sub(old)?);
    let rate = (bytes * Duration::from_secs(1).as_nanos()).checked_div(elapsed.as_nanos())?;
    Some(u64::try_from(rate).unwrap_or(u64::MAX))
}

fn clean_label(text: &str) -> String {
    text.trim()
        .chars()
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
    fn scales_cumulative_bytes_to_the_actual_interval() {
        assert_eq!(
            bytes_per_second(100, 200, Duration::from_millis(250)),
            Some(400)
        );
        assert_eq!(bytes_per_second(100, 200, Duration::from_secs(2)), Some(50));
        assert_eq!(
            bytes_per_second(200, 200, Duration::from_millis(250)),
            Some(0)
        );
    }

    #[test]
    fn ignores_counter_resets_and_zero_length_intervals() {
        assert_eq!(bytes_per_second(200, 100, Duration::from_secs(1)), None);
        assert_eq!(bytes_per_second(100, 200, Duration::ZERO), None);
        assert_eq!(
            bytes_per_second(0, u64::MAX, Duration::from_nanos(1)),
            Some(u64::MAX)
        );
    }

    #[test]
    fn strips_control_and_bidirectional_formatting_from_device_labels() {
        assert_eq!(clean_label("USB\nDrive\u{202e}"), "USB�Drive�");
    }
}
