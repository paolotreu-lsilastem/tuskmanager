use egui_extras::{Column, TableBuilder};

use super::{bytes_label, card, egui, percent_label};
use crate::devices::{DeviceKind, DeviceReading};

pub(super) fn logical_cpus(ui: &mut egui::Ui, readings: &[Option<f32>]) {
    card().show(ui, |ui| {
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

pub(super) fn devices(ui: &mut egui::Ui, readings: &[DeviceReading]) {
    for (kind, title, first, second) in [
        (DeviceKind::Disk, "Storage throughput", "Read", "Write"),
        (DeviceKind::Network, "Network throughput", "Receive", "Send"),
    ] {
        card().show(ui, |ui| {
            ui.heading(title);
            let rows: Vec<_> = readings.iter().filter(|row| row.kind == kind).collect();
            if rows.is_empty() {
                ui.label("Device data is unavailable.");
                return;
            }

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
                    body.rows(23.0, rows.len(), |mut row| {
                        let device = rows[row.index()];
                        row.col(|ui| {
                            ui.add(egui::Label::new(&device.name).truncate())
                                .on_hover_text(&device.name);
                        });
                        for rate in [device.incoming, device.outgoing] {
                            row.col(|ui| {
                                ui.monospace(rate.map_or_else(
                                    || "—".into(),
                                    |bytes| format!("{}/s", bytes_label(bytes)),
                                ));
                            });
                        }
                    });
                });
        });
    }
}
