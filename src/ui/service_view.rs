use egui_extras::{Column, TableBuilder};

use super::{MUTED, card, egui, search_field};
use crate::monitor::{Snapshot, sanitize_label};

#[derive(Default)]
pub(super) struct ServiceView {
    filter: String,
}

impl ServiceView {
    pub(super) fn show(
        &mut self,
        ui: &mut egui::Ui,
        snapshot: Option<&Snapshot>,
        focus: bool,
    ) -> Option<u32> {
        card()
            .show(ui, |ui| {
                let Some(snapshot) = snapshot else {
                    ui.label("Waiting for service data…");
                    return None;
                };
                let rows = match snapshot.services.as_ref() {
                    Ok(rows) => rows,
                    Err(error) => {
                        ui.label("Service data is unavailable.")
                            .on_hover_text(error.to_string());
                        return None;
                    }
                };

                search_field(
                    ui,
                    "Search services",
                    "Name, state or PID",
                    &mut self.filter,
                    focus,
                );
                let filter = self.filter.trim().to_lowercase();
                let pid = filter.parse::<u32>().ok();
                let matches: Vec<_> = rows
                    .iter()
                    .filter(|row| {
                        filter.is_empty()
                            || row.pid.is_some_and(|row_pid| Some(row_pid) == pid)
                            || row.name.to_lowercase().contains(&filter)
                            || row.display_name.to_lowercase().contains(&filter)
                            || row.state.label().to_lowercase().contains(&filter)
                    })
                    .collect();
                ui.colored_label(
                    MUTED,
                    format!("{} of {} visible services", matches.len(), rows.len()),
                );
                if matches.is_empty() {
                    ui.label("No matching services.");
                    return None;
                }

                let mut selected_pid = None;
                TableBuilder::new(ui)
                    .id_salt("service-table")
                    .striped(true)
                    .cell_layout(egui::Layout::left_to_right(egui::Align::Center))
                    .columns(Column::remainder().clip(true), 2)
                    .column(Column::exact(115.0))
                    .column(Column::exact(76.0))
                    .header(31.0, |mut header| {
                        for title in ["Service name", "Display name", "State", "PID"] {
                            header.col(|ui| {
                                ui.strong(title);
                            });
                        }
                    })
                    .body(|body| {
                        body.rows(29.0, matches.len(), |mut row| {
                            let service = matches[row.index()];
                            for label in [&service.name, &service.display_name] {
                                row.col(|ui| {
                                    let label = sanitize_label(label);
                                    ui.add(egui::Label::new(&label).truncate())
                                        .on_hover_text(label);
                                });
                            }
                            row.col(|ui| {
                                ui.label(service.state.label());
                            });
                            row.col(|ui| {
                                if let Some(pid) = service.pid {
                                    if ui
                                        .button(pid.to_string())
                                        .on_hover_text("Show this PID in Details")
                                        .clicked()
                                    {
                                        selected_pid = Some(pid);
                                    }
                                } else {
                                    ui.label("—");
                                }
                            });
                        });
                    });
                selected_pid
            })
            .inner
    }
}
