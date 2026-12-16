use std::collections::VecDeque;

use egui_extras::{Column, TableBuilder};

use super::{bytes_label, card, chart::Plot, egui, percent_label, theme::metric_colors};
use crate::devices::{DeviceKey, DeviceKind};
use crate::monitor::{DeviceFrame, Reading, Snapshot};

#[derive(Clone, Copy, Default, PartialEq, Eq)]
enum Section {
    #[default]
    Overview,
    Storage,
    Network,
}

impl Section {
    const fn title(self) -> &'static str {
        match self {
            Self::Overview => "Overview",
            Self::Storage => "Storage",
            Self::Network => "Network",
        }
    }
}

#[derive(Default)]
pub(super) struct PerformanceView {
    section: Section,
    storage: Option<DeviceKey>,
    network: Option<DeviceKey>,
}

impl PerformanceView {
    pub(super) fn show(&mut self, ui: &mut egui::Ui, snapshot: Option<&Snapshot>) {
        ui.horizontal(|ui| {
            for section in [Section::Overview, Section::Storage, Section::Network] {
                ui.selectable_value(&mut self.section, section, section.title());
            }
        });
        ui.weak("Last 60 seconds");
        let Some(snapshot) = snapshot else {
            ui.label("Waiting for a performance sample.");
            return;
        };
        egui::ScrollArea::vertical()
            .id_salt(self.section.title())
            .show(ui, |ui| match self.section {
                Section::Overview => Self::overview(ui, snapshot),
                Section::Storage => devices(
                    ui,
                    &snapshot.device_history,
                    DeviceKind::Disk,
                    &mut self.storage,
                ),
                Section::Network => devices(
                    ui,
                    &snapshot.device_history,
                    DeviceKind::Network,
                    &mut self.network,
                ),
            });
    }

    fn overview(ui: &mut egui::Ui, snapshot: &Snapshot) {
        let Some(latest) = snapshot.history.back() else {
            return;
        };
        let memory = (latest.memory_total > 0).then(|| {
            format!(
                "{} of {}",
                bytes_label(latest.memory_used),
                bytes_label(latest.memory_total)
            )
        });
        let (cpu, memory_color) = metric_colors(ui.visuals());
        let mut chart =
            |title: &str, accent, reading: fn(&Reading) -> Option<f32>, detail: Option<&str>| {
                card(ui).show(ui, |ui| {
                    ui.strong(title);
                    ui.label(
                        egui::RichText::new(percent_label(reading(latest)))
                            .size(29.0)
                            .strong()
                            .color(accent),
                    );
                    if let Some(detail) = detail {
                        ui.weak(detail);
                    }
                    Plot::new(ui, ["100%", "50%", "0%"], latest.time, 100.0).series(
                        snapshot
                            .history
                            .iter()
                            .map(|sample| (sample.time, reading(sample).map(f64::from))),
                        accent,
                        false,
                    );
                });
            };
        chart("CPU usage", cpu, |sample| sample.cpu, None);
        chart(
            "Memory usage",
            memory_color,
            Reading::memory_percent,
            memory.as_deref(),
        );
        logical_cpus(ui, &snapshot.logical_cpu_usage);
    }
}

fn logical_cpus(ui: &mut egui::Ui, readings: &[Option<f32>]) {
    card(ui).show(ui, |ui| {
        ui.heading("Logical processors");
        if readings.is_empty() {
            ui.label("Processor data is unavailable.");
            return;
        }

        let columns = (ui.available_width() / 155.0).floor().clamp(1.0, 8.0) as usize;
        let gap = ui.spacing().item_spacing.x;
        let width = (ui.available_width() - gap * (columns - 1) as f32) / columns as f32;
        egui::Grid::new("logical-cpu-usage")
            .num_columns(columns)
            .show(ui, |ui| {
                for (index, usage) in readings.iter().copied().enumerate() {
                    let label = format!("CPU {index} · {}", percent_label(usage));
                    ui.add(
                        egui::ProgressBar::new(usage.unwrap_or_default() / 100.0)
                            .text(label)
                            .desired_width(width),
                    );
                    if (index + 1) % columns == 0 {
                        ui.end_row();
                    }
                }
            });
    });
}

fn devices(
    ui: &mut egui::Ui,
    history: &VecDeque<DeviceFrame>,
    kind: DeviceKind,
    selection: &mut Option<DeviceKey>,
) {
    let (title, first, second) = match kind {
        DeviceKind::Disk => ("Storage throughput", "Read", "Write"),
        DeviceKind::Network => ("Network throughput", "Receive", "Send"),
    };
    let Some(latest) = history.back() else { return };
    let rows: Vec<_> = latest
        .devices
        .iter()
        .filter(|row| row.kind == kind)
        .collect();
    let selected = rows
        .iter()
        .copied()
        .find(|row| selection.as_ref() == Some(&row.key));
    let Some(device) = selected.or_else(|| rows.first().copied()) else {
        card(ui).show(ui, |ui| {
            ui.heading(title);
            ui.label("Device data is unavailable.");
        });
        return;
    };
    if selected.is_none() {
        *selection = Some(device.key.clone());
    }

    card(ui).show(ui, |ui| {
        let (incoming, outgoing) = metric_colors(ui.visuals());
        ui.heading(title);
        ui.add(egui::Label::new(egui::RichText::new(&device.name).strong()).truncate())
            .on_hover_text(&device.name);
        ui.horizontal(|ui| {
            ui.colored_label(incoming, format!("{first} {}", rate_label(device.incoming)));
            ui.colored_label(
                outgoing,
                format!("{second} {} (dashed)", rate_label(device.outgoing)),
            );
        });
        let samples: Vec<_> = history
            .iter()
            .map(|frame| (frame.time, frame.reading(&device.key)))
            .collect();
        let peak = samples
            .iter()
            .filter_map(|&(_, value)| value)
            .flat_map(|row| [row.incoming, row.outgoing])
            .flatten()
            .max();
        if peak.is_none() {
            ui.weak("Waiting for throughput samples.");
        }
        let ceiling = peak
            .unwrap_or_default()
            .max(1024)
            .checked_next_power_of_two()
            .unwrap_or(u64::MAX);
        let top = rate_label(Some(ceiling));
        let middle = rate_label(Some(ceiling / 2));
        let plot = Plot::new(ui, [&top, &middle, "0 B/s"], latest.time, ceiling as f64);
        plot.series(
            samples.iter().map(|&(time, row)| {
                (
                    time,
                    row.and_then(|row| row.incoming).map(|rate| rate as f64),
                )
            }),
            incoming,
            false,
        );
        plot.series(
            samples.iter().map(|&(time, row)| {
                (
                    time,
                    row.and_then(|row| row.outgoing).map(|rate| rate as f64),
                )
            }),
            outgoing,
            true,
        );

        TableBuilder::new(ui)
            .id_salt(title)
            .vscroll(false)
            .striped(true)
            .cell_layout(egui::Layout::left_to_right(egui::Align::Center))
            .column(Column::remainder().clip(true))
            .columns(Column::exact(120.0), 2)
            .header(28.0, |mut header| {
                for title in ["Device", first, second] {
                    header.col(|ui| {
                        ui.strong(title);
                    });
                }
            })
            .body(|body| {
                body.rows(28.0, rows.len(), |mut row| {
                    let candidate = rows[row.index()];
                    row.col(|ui| {
                        if ui
                            .add(
                                egui::Button::selectable(
                                    candidate.key == device.key,
                                    &candidate.name,
                                )
                                .truncate(),
                            )
                            .on_hover_text(&candidate.name)
                            .clicked()
                        {
                            *selection = Some(candidate.key.clone());
                            ui.ctx().request_repaint();
                        }
                    });
                    for rate in [candidate.incoming, candidate.outgoing] {
                        row.col(|ui| {
                            ui.monospace(rate_label(rate));
                        });
                    }
                });
            });
    });
}

fn rate_label(rate: Option<u64>) -> String {
    rate.map_or_else(|| "—".into(), |bytes| format!("{}/s", bytes_label(bytes)))
}
