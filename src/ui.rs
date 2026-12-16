use std::cmp::Ordering;
use std::sync::Arc;
use std::time::{Duration, Instant};

use eframe::egui::{self, Color32, RichText, Stroke};
use egui_extras::{Column, TableBuilder};

use crate::monitor::{HISTORY_WINDOW, Monitor, Process, Reading, Snapshot};

const CANVAS: Color32 = Color32::from_rgb(240, 244, 249);
const INK: Color32 = Color32::from_rgb(21, 37, 55);
const MUTED: Color32 = Color32::from_rgb(80, 99, 121);
const OUTLINE: Color32 = Color32::from_rgb(217, 226, 236);
const NAV: Color32 = Color32::from_rgb(18, 30, 48);
const CPU: Color32 = Color32::from_rgb(0, 112, 99);
const MEMORY: Color32 = Color32::from_rgb(45, 80, 178);

pub struct App {
    monitor: Monitor,
    dashboard: Dashboard,
}

impl App {
    pub fn new(ctx: &egui::Context) -> std::io::Result<Self> {
        configure_style(ctx);
        let ctx = ctx.clone();
        Ok(Self {
            monitor: Monitor::start(move || ctx.request_repaint())?,
            dashboard: Dashboard::default(),
        })
    }
}

impl eframe::App for App {
    fn logic(&mut self, _ctx: &egui::Context, _frame: &mut eframe::Frame) {
        if !self.dashboard.paused
            && let Some(snapshot) = self.monitor.latest()
        {
            self.dashboard.receive(snapshot);
        }
    }

    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        self.dashboard.show(ui);
    }
}

fn configure_style(ctx: &egui::Context) {
    ctx.set_theme(egui::Theme::Light);
    let mut visuals = egui::Visuals::light();
    visuals.panel_fill = CANVAS;
    visuals.override_text_color = Some(INK);
    visuals.extreme_bg_color = Color32::WHITE;
    visuals.selection.bg_fill = Color32::from_rgb(192, 220, 247);
    visuals.selection.stroke.color = INK;
    visuals.widgets.noninteractive.bg_stroke.color = OUTLINE;
    visuals.widgets.inactive.bg_fill = Color32::from_rgb(228, 235, 244);
    visuals.widgets.hovered.bg_fill = Color32::from_rgb(214, 226, 241);
    ctx.set_visuals(visuals);
    ctx.global_style_mut(|style| {
        style.spacing.item_spacing = egui::vec2(8.0, 8.0);
        style.spacing.interact_size.y = 28.0;
        style.spacing.button_padding = egui::vec2(10.0, 4.0);
    });
}

#[derive(Clone, Copy, Default, PartialEq, Eq)]
enum Page {
    #[default]
    Processes,
    Performance,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum SortColumn {
    Name,
    Pid,
    Cpu,
    Memory,
}

struct Sort {
    column: SortColumn,
    descending: bool,
}

impl Default for Sort {
    fn default() -> Self {
        Self {
            column: SortColumn::Cpu,
            descending: true,
        }
    }
}

impl Sort {
    fn select(&mut self, column: SortColumn) {
        self.descending = if self.column == column {
            !self.descending
        } else {
            matches!(column, SortColumn::Cpu | SortColumn::Memory)
        };
        self.column = column;
    }

    fn compare(&self, left: &Process, right: &Process) -> Ordering {
        let order = match self.column {
            SortColumn::Name => left.search_name.cmp(&right.search_name),
            SortColumn::Pid => left.pid.cmp(&right.pid),
            SortColumn::Memory => left.memory.cmp(&right.memory),
            SortColumn::Cpu => match (left.cpu, right.cpu) {
                (Some(left), Some(right)) => left.total_cmp(&right),
                (None, Some(_)) => return Ordering::Greater,
                (Some(_), None) => return Ordering::Less,
                (None, None) => Ordering::Equal,
            },
        };
        let order = if self.descending {
            order.reverse()
        } else {
            order
        };
        order.then_with(|| left.pid.cmp(&right.pid))
    }
}

#[derive(Default)]
struct Dashboard {
    page: Page,
    paused: bool,
    snapshot: Option<Arc<Snapshot>>,
    filter: String,
    sort: Sort,
    visible_rows: Vec<usize>,
    rows_dirty: bool,
}

impl Dashboard {
    fn receive(&mut self, snapshot: Arc<Snapshot>) {
        if !self.paused
            && self
                .snapshot
                .as_ref()
                .is_none_or(|current| !Arc::ptr_eq(current, &snapshot))
        {
            self.snapshot = Some(snapshot);
            self.rows_dirty = true;
        }
    }

    fn show(&mut self, ui: &mut egui::Ui) {
        let search =
            ui.input_mut(|input| input.consume_key(egui::Modifiers::COMMAND, egui::Key::F));
        if search {
            self.page = Page::Processes;
        }

        egui::Panel::left("navigation")
            .exact_size(165.0)
            .resizable(false)
            .show_separator_line(false)
            .frame(egui::Frame::new().fill(NAV).inner_margin(16))
            .show(ui, |ui| self.navigation(ui));

        egui::CentralPanel::default()
            .frame(egui::Frame::new().fill(CANVAS).inner_margin(20))
            .show(ui, |ui| {
                self.heading(ui);
                ui.add_space(10.0);
                match self.page {
                    Page::Processes => self.processes(ui, search),
                    Page::Performance => self.performance(ui),
                }
            });
    }

    fn navigation(&mut self, ui: &mut egui::Ui) {
        ui.visuals_mut().override_text_color = Some(Color32::from_rgb(229, 239, 251));
        ui.visuals_mut().widgets.inactive.bg_fill = Color32::from_rgb(31, 47, 69);
        ui.visuals_mut().widgets.hovered.bg_fill = Color32::from_rgb(41, 63, 91);
        ui.visuals_mut().widgets.active.bg_fill = Color32::from_rgb(41, 63, 91);
        ui.visuals_mut().selection.bg_fill = Color32::from_rgb(49, 75, 107);
        ui.visuals_mut().selection.stroke.color = Color32::WHITE;
        ui.add_space(8.0);
        ui.label(
            RichText::new("TuskManager")
                .size(21.0)
                .strong()
                .color(Color32::WHITE),
        );
        ui.add_space(28.0);

        for (page, label) in [
            (Page::Processes, "Processes"),
            (Page::Performance, "Performance"),
        ] {
            let button = egui::Button::selectable(self.page == page, label)
                .frame(true)
                .min_size(egui::vec2(ui.available_width(), 37.0));
            if ui.add(button).clicked() {
                self.page = page;
            }
        }

        ui.with_layout(egui::Layout::bottom_up(egui::Align::Min), |ui| {
            ui.label(
                RichText::new(concat!("v", env!("CARGO_PKG_VERSION")))
                    .color(Color32::from_rgb(166, 189, 217))
                    .size(12.0),
            );
        });
    }

    fn heading(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            let title = match self.page {
                Page::Processes => "Processes",
                Page::Performance => "Performance",
            };
            ui.heading(RichText::new(title).size(28.0).strong());

            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let button = if self.paused {
                    "Resume updates"
                } else {
                    "Pause updates"
                };
                if ui.button(button).clicked() {
                    self.paused = !self.paused;
                    ui.ctx().request_repaint();
                }
                let (status, color) = if self.paused {
                    ("Paused", MUTED)
                } else if let Some(reading) = self.reading() {
                    if reading.time.elapsed() < Duration::from_secs(5) {
                        ui.ctx().request_repaint_after(Duration::from_secs(5));
                        ("Live", CPU)
                    } else {
                        ("Delayed", MUTED)
                    }
                } else {
                    ("Sampling…", MUTED)
                };
                ui.label(RichText::new(status).color(color).strong());
            });
        });
    }

    fn reading(&self) -> Option<&Reading> {
        self.snapshot.as_ref()?.history.back()
    }

    fn processes(&mut self, ui: &mut egui::Ui, focus_search: bool) {
        let reading = self.reading();
        let process_count = self
            .snapshot
            .as_ref()
            .map(|snapshot| snapshot.processes.len());
        ui.columns(3, |columns| {
            metric(
                &mut columns[0],
                "CPU usage",
                percent_label(reading.and_then(|sample| sample.cpu)),
                CPU,
            );
            metric(
                &mut columns[1],
                "Memory usage",
                percent_label(reading.and_then(Reading::memory_percent)),
                MEMORY,
            );
            metric(
                &mut columns[2],
                "Running processes",
                process_count.map_or_else(|| "—".into(), |count| count.to_string()),
                INK,
            );
        });
        ui.add_space(10.0);

        card().show(ui, |ui| {
            ui.horizontal(|ui| {
                let label = ui.label("Search processes");
                let search = ui
                    .add(
                        egui::TextEdit::singleline(&mut self.filter)
                            .hint_text("Name or PID")
                            .background_color(CANVAS)
                            .desired_width(250.0)
                            .min_size(egui::vec2(0.0, 24.0)),
                    )
                    .labelled_by(label.id);
                if focus_search {
                    search.request_focus();
                }
                if search.changed() {
                    self.rows_dirty = true;
                }
            });
            self.process_table(ui);
        });
    }

    fn process_table(&mut self, ui: &mut egui::Ui) {
        let Some(snapshot) = &self.snapshot else {
            ui.label("Waiting for the first system sample…");
            return;
        };
        if snapshot.processes.is_empty() {
            ui.label("Process data is unavailable.");
            return;
        }

        if self.rows_dirty {
            self.visible_rows.clear();
            let filter = self.filter.trim().to_lowercase();
            let pid_filter = filter.parse::<u32>().ok();
            self.visible_rows
                .extend(
                    snapshot
                        .processes
                        .iter()
                        .enumerate()
                        .filter_map(|(index, process)| {
                            (process.search_name.contains(&filter)
                                || pid_filter == Some(process.pid))
                            .then_some(index)
                        }),
                );
            self.visible_rows.sort_unstable_by(|&left, &right| {
                self.sort
                    .compare(&snapshot.processes[left], &snapshot.processes[right])
            });
            self.rows_dirty = false;
        }

        if self.visible_rows.is_empty() {
            ui.label("No matching processes.");
            return;
        }

        let mut clicked_sort = None;
        TableBuilder::new(ui)
            .id_salt("process-table")
            .striped(true)
            .cell_layout(egui::Layout::left_to_right(egui::Align::Center))
            .column(Column::remainder().clip(true))
            .column(Column::exact(74.0))
            .column(Column::exact(90.0))
            .column(Column::exact(116.0))
            .header(31.0, |mut header| {
                for (column, title) in [
                    (SortColumn::Name, "Name"),
                    (SortColumn::Pid, "PID"),
                    (SortColumn::Cpu, "CPU"),
                    (SortColumn::Memory, "Memory"),
                ] {
                    header.col(|ui| {
                        let label = if self.sort.column == column {
                            let direction = if self.sort.descending { "desc" } else { "asc" };
                            format!("{title} {direction}")
                        } else {
                            title.into()
                        };
                        if ui.button(label).clicked() {
                            clicked_sort = Some(column);
                        }
                    });
                }
            })
            .body(|body| {
                body.rows(23.0, self.visible_rows.len(), |mut row| {
                    let process = &snapshot.processes[self.visible_rows[row.index()]];
                    row.col(|ui| {
                        ui.add(egui::Label::new(&process.name).truncate())
                            .on_hover_text(&process.name);
                    });
                    row.col(|ui| {
                        ui.monospace(process.pid.to_string());
                    });
                    row.col(|ui| {
                        ui.monospace(percent_label(process.cpu));
                    });
                    row.col(|ui| {
                        ui.monospace(bytes_label(process.memory));
                    });
                });
            });

        if let Some(column) = clicked_sort {
            self.sort.select(column);
            self.rows_dirty = true;
            ui.ctx().request_repaint();
        }
    }

    fn performance(&self, ui: &mut egui::Ui) {
        ui.label(RichText::new("Last 60 seconds").color(MUTED));
        egui::ScrollArea::vertical().show(ui, |ui| {
            let reading = self.reading();
            let memory = reading
                .filter(|reading| reading.memory_total > 0)
                .map(|reading| {
                    format!(
                        "{} of {}",
                        bytes_label(reading.memory_used),
                        bytes_label(reading.memory_total)
                    )
                });

            let chart_panel = |ui: &mut egui::Ui,
                               label: &str,
                               accent: Color32,
                               value_at: fn(&Reading) -> Option<f32>,
                               detail: Option<&str>| {
                card().show(ui, |ui| {
                    ui.label(RichText::new(label).strong().color(MUTED));
                    ui.label(
                        RichText::new(percent_label(reading.and_then(value_at)))
                            .size(29.0)
                            .strong()
                            .color(accent),
                    );
                    if let Some(detail) = detail {
                        ui.label(RichText::new(detail).color(MUTED));
                    }
                    ui.add_space(4.0);
                    self.chart(ui, accent, value_at);
                });
            };

            chart_panel(ui, "CPU usage", CPU, |sample| sample.cpu, None);
            chart_panel(
                ui,
                "Memory usage",
                MEMORY,
                Reading::memory_percent,
                memory.as_deref(),
            );
        });
    }

    fn chart(&self, ui: &mut egui::Ui, accent: Color32, value_at: fn(&Reading) -> Option<f32>) {
        let (rect, painter) = ui.allocate_painter(
            egui::vec2(ui.available_width(), 130.0),
            egui::Sense::hover(),
        );
        let mut rect = rect.rect.shrink(2.0);
        rect.min.x += 38.0;
        rect.min.y += 7.0;
        rect.max.y -= 7.0;
        painter.rect_filled(rect, 4, CANVAS);

        for fraction in [0.0, 0.25, 0.5, 0.75, 1.0] {
            let y = egui::lerp(rect.y_range(), fraction);
            painter.hline(rect.x_range(), y, Stroke::new(1.0, OUTLINE));
        }
        for fraction in [0.0, 0.25, 0.5, 0.75, 1.0] {
            let x = egui::lerp(rect.x_range(), fraction);
            painter.vline(x, rect.y_range(), Stroke::new(1.0, OUTLINE));
        }
        for (fraction, label) in [(0.0, "100%"), (0.5, "50%"), (1.0, "0%")] {
            let y = egui::lerp(rect.y_range(), fraction);
            painter.text(
                egui::pos2(rect.left() - 6.0, y),
                egui::Align2::RIGHT_CENTER,
                label,
                egui::FontId::proportional(11.0),
                MUTED,
            );
        }

        if let Some(snapshot) = &self.snapshot
            && let Some(latest) = snapshot.history.back()
        {
            let mut last: Option<(Instant, egui::Pos2)> = None;
            for sample in &snapshot.history {
                let Some(value) = value_at(sample) else {
                    last = None;
                    continue;
                };
                let age = latest.time.duration_since(sample.time).as_secs_f32();
                let x = egui::lerp(rect.x_range(), 1.0 - age / HISTORY_WINDOW.as_secs_f32());
                let y = egui::lerp(rect.y_range(), 1.0 - value / 100.0);
                let point = egui::pos2(x, y);
                if let Some((previous_time, previous_point)) = last
                    && sample.time.duration_since(previous_time) <= Duration::from_secs(3)
                {
                    painter.line_segment([previous_point, point], Stroke::new(2.0, accent));
                }
                last = Some((sample.time, point));
            }
            if let Some((_, point)) = last {
                painter.circle_filled(point, 3.0, accent);
            }
        }

        ui.horizontal(|ui| {
            ui.add_space(38.0);
            ui.label(RichText::new("60 s ago").small().color(MUTED));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.label(RichText::new("Latest sample").small().color(MUTED));
            });
        });
    }
}

fn card() -> egui::Frame {
    egui::Frame::new()
        .fill(Color32::WHITE)
        .stroke(Stroke::new(1.0, OUTLINE))
        .corner_radius(10)
        .inner_margin(12)
}

fn metric(ui: &mut egui::Ui, label: &str, value: String, accent: Color32) {
    card().show(ui, |ui| {
        ui.set_min_width(ui.available_width());
        ui.label(RichText::new(label).color(MUTED).strong());
        ui.label(RichText::new(value).color(accent).size(27.0).strong());
    });
}

fn percent_label(percent: Option<f32>) -> String {
    percent.map_or_else(|| "—".into(), |value| format!("{value:.1}%"))
}

fn bytes_label(bytes: u64) -> String {
    const KIB: u64 = 1024;
    const MIB: u64 = KIB * 1024;
    const GIB: u64 = MIB * 1024;

    match bytes {
        GIB.. => format!("{:.1} GiB", bytes as f64 / GIB as f64),
        MIB.. => format!("{:.1} MiB", bytes as f64 / MIB as f64),
        KIB.. => format!("{:.1} KiB", bytes as f64 / KIB as f64),
        _ => format!("{bytes} B"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::Role;
    use egui_kittest::Harness;
    use egui_kittest::kittest::Queryable;

    fn snapshot(cpu: f32, processes: &[(&str, u32, f32)]) -> Arc<Snapshot> {
        Arc::new(Snapshot {
            processes: processes
                .iter()
                .map(|&(name, pid, cpu)| Process {
                    name: name.into(),
                    search_name: name.to_lowercase(),
                    pid,
                    cpu: Some(cpu),
                    memory: u64::from(pid) * 1024 * 1024,
                })
                .collect(),
            history: [Reading {
                time: Instant::now(),
                cpu: Some(cpu),
                memory_used: 5 * 1024 * 1024 * 1024,
                memory_total: 16 * 1024 * 1024 * 1024,
            }]
            .into(),
        })
    }

    #[test]
    fn filters_and_sorts_processes_using_visible_controls() {
        let mut dashboard = Dashboard::default();
        dashboard.receive(snapshot(
            42.0,
            &[("Alpha.exe", 51, 10.0), ("Beta.exe", 80, 31.0)],
        ));
        let mut harness = Harness::builder()
            .with_size([960.0, 680.0])
            .build_ui_state(|ui, dashboard| dashboard.show(ui), dashboard);

        assert_eq!(harness.state().visible_rows, [1, 0]);
        harness.get_by_label("PID").click();
        harness.run();
        assert_eq!(harness.state().visible_rows, [0, 1]);
        harness.get_by_label("PID asc").click();
        harness.run();
        assert_eq!(harness.state().visible_rows, [1, 0]);

        harness
            .get_by_role_and_label(Role::Button, "Performance")
            .click();
        harness.run();
        harness.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::F);
        harness.run();
        let search = harness.get_by_role_and_label(Role::TextInput, "Search processes");
        assert!(search.is_focused());
        search.type_text(" BETA ");
        harness.run();
        assert_eq!(harness.state().visible_rows, [1]);
        assert!(harness.query_by_label("Alpha.exe").is_none());

        harness.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::A);
        harness
            .get_by_role_and_label(Role::TextInput, "Search processes")
            .type_text("51");
        harness.run();
        assert_eq!(harness.state().visible_rows, [0]);
    }

    #[test]
    fn keeps_the_visible_sample_frozen_until_resume() {
        let mut dashboard = Dashboard::default();
        dashboard.receive(snapshot(42.0, &[("First.exe", 100, 40.0)]));
        let mut harness = Harness::builder()
            .with_size([760.0, 590.0])
            .build_ui_state(|ui, dashboard| dashboard.show(ui), dashboard);

        harness.get_by_label("Pause updates").click();
        harness.run();
        let next = snapshot(17.0, &[("Next.exe", 33, 12.0)]);
        harness.state_mut().receive(Arc::clone(&next));
        harness.run();
        harness.get_by_label("First.exe");
        assert!(harness.query_by_label("Next.exe").is_none());

        harness.get_by_label("Resume updates").click();
        harness.run();
        harness.state_mut().receive(next);
        harness.run();
        harness.get_by_label("Next.exe");
        harness
            .get_by_role_and_label(Role::Button, "Performance")
            .click();
        harness.run();
        harness.get_by_label("Last 60 seconds");
        harness.get_by_label("17.0%");
    }
}
