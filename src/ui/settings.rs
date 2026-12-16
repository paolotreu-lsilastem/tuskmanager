use super::{Dashboard, MUTED, Page, card, egui};
use crate::preferences::{Preferences, StartupView};

impl Dashboard {
    pub(super) fn settings(&mut self, ui: &mut egui::Ui) {
        egui::ScrollArea::vertical().show(ui, |ui| {
            card().show(ui, |ui| {
                ui.set_min_width(ui.available_width());
                ui.heading("Window");
                ui.checkbox(&mut self.preferences.always_on_top, "Always on top");
                ui.colored_label(MUTED, "Startup view");
                ui.horizontal_wrapped(|ui| {
                    for view in StartupView::ALL {
                        let label = format!("Start in {}", Page::from(view).title());
                        ui.selectable_value(&mut self.preferences.startup_view, view, label);
                    }
                });
            });

            card().show(ui, |ui| {
                ui.set_min_width(ui.available_width());
                ui.heading("Details columns");
                let columns = &mut self.preferences.detail_columns;
                ui.checkbox(&mut columns.cpu, "Show CPU column");
                ui.checkbox(&mut columns.memory, "Show Memory column");
                ui.checkbox(&mut columns.parent_pid, "Show Parent PID column");
                ui.checkbox(&mut columns.started, "Show Started column");
            });

            ui.horizontal_wrapped(|ui| {
                if ui.button("Restore defaults").clicked() {
                    self.preferences = Preferences::default();
                    self.save_preferences = true;
                }
                if let Some(notice) = &self.settings_notice {
                    ui.colored_label(MUTED, notice);
                }
            });
        });
    }
}
