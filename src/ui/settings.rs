use super::{Dashboard, Page, card, egui, theme};
use crate::preferences::{AppTheme, Preferences, StartupView};

impl Dashboard {
    pub(super) fn settings(&mut self, ui: &mut egui::Ui) {
        let previous_theme = self.preferences.theme;
        egui::ScrollArea::vertical().show(ui, |ui| {
            card(ui).show(ui, |ui| {
                ui.set_min_width(ui.available_width());
                ui.heading("Appearance");
                ui.horizontal_wrapped(|ui| {
                    for theme in AppTheme::ALL {
                        ui.radio_value(&mut self.preferences.theme, theme, theme.label());
                    }
                });
            });

            card(ui).show(ui, |ui| {
                ui.set_min_width(ui.available_width());
                ui.heading("Window");
                ui.checkbox(&mut self.preferences.always_on_top, "Always on top");
                ui.weak("Startup view");
                ui.horizontal_wrapped(|ui| {
                    for view in StartupView::ALL {
                        let label = format!("Start in {}", Page::from(view).title());
                        ui.selectable_value(&mut self.preferences.startup_view, view, label);
                    }
                });
            });

            card(ui).show(ui, |ui| {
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
                    ui.weak(notice);
                }
            });
        });
        if self.preferences.theme != previous_theme {
            theme::apply(ui.ctx(), self.preferences.theme);
        }
    }
}
