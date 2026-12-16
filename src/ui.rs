use std::borrow::Cow;
use std::cmp::Ordering;
use std::io;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use eframe::egui::{self, Color32, RichText};
use egui_extras::{Column, TableBuilder};

use crate::monitor::{Monitor, Process, Reading, Snapshot, UpdateSpeed};
use crate::preferences::{self, DetailColumns, Preferences, StartupView};

mod chart;
mod resources;
#[cfg(windows)]
mod run_task;
mod service_view;
mod settings;
mod theme;

const NAV: Color32 = Color32::from_rgb(18, 30, 48);

pub struct App {
    monitor: Monitor,
    dashboard: Dashboard,
    settings_path: io::Result<PathBuf>,
}

impl App {
    pub fn new(ctx: &egui::Context) -> std::io::Result<Self> {
        theme::configure(ctx);
        let settings_path = preferences::settings_path();
        let mut dashboard = Dashboard::default();
        match settings_path.as_deref() {
            Ok(path) => match preferences::load(path) {
                Ok(saved) => {
                    dashboard.preferences = saved;
                    dashboard.page = saved.startup_view.into();
                }
                Err(error) => {
                    dashboard.settings_notice = Some(format!(
                        "Could not load preferences. Defaults are active. {error}"
                    ))
                }
            },
            Err(error) => dashboard.settings_notice = Some(error.to_string()),
        }
        theme::apply(ctx, dashboard.preferences.theme);
        if dashboard.preferences.always_on_top {
            set_window_level(ctx, true);
        }
        let ctx = ctx.clone();
        Ok(Self {
            monitor: Monitor::start(dashboard.preferences.update_speed, move || {
                ctx.request_repaint()
            })?,
            dashboard,
            settings_path,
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
        let previous = self.dashboard.preferences;
        self.dashboard.show(ui);
        let current = self.dashboard.preferences;
        if current.update_speed != previous.update_speed {
            self.monitor.set_update_speed(current.update_speed);
        }
        if current.always_on_top != previous.always_on_top {
            set_window_level(ui.ctx(), current.always_on_top);
        }
        let save_requested = std::mem::take(&mut self.dashboard.save_preferences);
        if current != previous || save_requested {
            self.dashboard.settings_notice = match &self.settings_path {
                Ok(path) => preferences::save(path, &current)
                    .err()
                    .map(|error| format!("Could not save preferences. {error}")),
                Err(error) => Some(error.to_string()),
            };
            ui.ctx().request_repaint();
        }
    }
}

fn set_window_level(ctx: &egui::Context, always_on_top: bool) {
    let level = if always_on_top {
        egui::WindowLevel::AlwaysOnTop
    } else {
        egui::WindowLevel::Normal
    };
    ctx.send_viewport_cmd(egui::ViewportCommand::WindowLevel(level));
}

#[derive(Clone, Copy, Default, PartialEq, Eq)]
enum Page {
    #[default]
    Processes,
    Performance,
    Details,
    Services,
    Settings,
}

impl Page {
    fn title(self) -> &'static str {
        match self {
            Self::Processes => "Processes",
            Self::Performance => "Performance",
            Self::Details => "Details",
            Self::Services => "Services",
            Self::Settings => "Settings",
        }
    }
}

impl From<StartupView> for Page {
    fn from(view: StartupView) -> Self {
        match view {
            StartupView::Processes => Self::Processes,
            StartupView::Performance => Self::Performance,
            StartupView::Details => Self::Details,
            StartupView::Services => Self::Services,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum SortColumn {
    Name,
    Pid,
    Cpu,
    Memory,
    ParentPid,
    Started,
}

impl SortColumn {
    const ALL: [Self; 6] = [
        Self::Name,
        Self::Pid,
        Self::Cpu,
        Self::Memory,
        Self::ParentPid,
        Self::Started,
    ];

    fn is_visible(self, details: bool, columns: DetailColumns) -> bool {
        match self {
            Self::Name | Self::Pid => true,
            Self::Cpu => !details || columns.cpu,
            Self::Memory => !details || columns.memory,
            Self::ParentPid => details && columns.parent_pid,
            Self::Started => details && columns.started,
        }
    }

    fn title(self) -> &'static str {
        match self {
            Self::Name => "Name",
            Self::Pid => "PID",
            Self::Cpu => "CPU",
            Self::Memory => "Memory",
            Self::ParentPid => "Parent PID",
            Self::Started => "Started",
        }
    }

    fn value(self, process: &Process) -> Cow<'_, str> {
        match self {
            Self::Name => Cow::Borrowed(&process.name),
            Self::Pid => process.pid.to_string().into(),
            Self::Cpu => percent_label(process.cpu).into(),
            Self::Memory => bytes_label(process.memory).into(),
            Self::ParentPid => pid_label(process.parent_pid).into(),
            Self::Started => age_label(process.age_secs).into(),
        }
    }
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
            SortColumn::ParentPid => left.parent_pid.cmp(&right.parent_pid),
            // Older ages appeared earlier.
            SortColumn::Started => right.age_secs.cmp(&left.age_secs),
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
    service_view: service_view::ServiceView,
    performance_view: resources::PerformanceView,
    #[cfg(windows)]
    run_task: run_task::RunTask,
    preferences: Preferences,
    settings_notice: Option<String>,
    save_preferences: bool,
    focus_process_search: bool,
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
        #[cfg(windows)]
        let search = search && !self.run_task.is_open();
        if search && matches!(self.page, Page::Performance | Page::Settings) {
            self.page = Page::Processes;
        }

        egui::Panel::left("navigation")
            .exact_size(165.0)
            .resizable(false)
            .show_separator_line(false)
            .frame(egui::Frame::new().fill(NAV).inner_margin(16))
            .show(ui, |ui| self.navigation(ui));

        egui::CentralPanel::default()
            .frame(
                egui::Frame::new()
                    .fill(ui.visuals().panel_fill)
                    .inner_margin(20),
            )
            .show(ui, |ui| {
                self.heading(ui);
                #[cfg(windows)]
                self.run_task.status(ui);
                ui.add_space(10.0);
                match self.page {
                    Page::Processes | Page::Details => {
                        let focus_search = std::mem::take(&mut self.focus_process_search) || search;
                        self.processes(ui, focus_search);
                    }
                    Page::Performance => self.performance_view.show(ui, self.snapshot.as_deref()),
                    Page::Services => {
                        if let Some(pid) =
                            self.service_view.show(ui, self.snapshot.as_deref(), search)
                        {
                            self.filter = format!("pid:{pid}");
                            self.page = Page::Details;
                            self.rows_dirty = true;
                            self.focus_process_search = true;
                            ui.ctx().request_repaint();
                        }
                    }
                    Page::Settings => self.settings(ui),
                }
            });

        #[cfg(windows)]
        self.run_task.show(ui.ctx());
    }

    fn navigation(&mut self, ui: &mut egui::Ui) {
        let visuals = ui.visuals_mut();
        *visuals = egui::Visuals::dark();
        visuals.override_text_color = Some(Color32::from_rgb(229, 239, 251));
        visuals.widgets.inactive.weak_bg_fill = Color32::from_rgb(31, 47, 69);
        visuals.widgets.hovered.weak_bg_fill = Color32::from_rgb(41, 63, 91);
        visuals.widgets.active.weak_bg_fill = visuals.widgets.hovered.weak_bg_fill;
        visuals.selection.bg_fill = Color32::from_rgb(49, 75, 107);
        visuals.selection.stroke.color = Color32::WHITE;
        ui.add_space(8.0);
        ui.label(
            RichText::new("TuskManager")
                .size(21.0)
                .strong()
                .color(Color32::WHITE),
        );
        ui.add_space(28.0);

        for page in [
            Page::Processes,
            Page::Performance,
            Page::Details,
            Page::Services,
            Page::Settings,
        ] {
            let button = egui::Button::selectable(self.page == page, page.title())
                .frame(true)
                .min_size(egui::vec2(ui.available_width(), 37.0));
            if ui.add(button).clicked() {
                self.page = page;
            }
        }

        ui.add_space(16.0);
        ui.label("Update speed");
        for speed in UpdateSpeed::ALL {
            let button =
                egui::Button::selectable(self.preferences.update_speed == speed, speed.label())
                    .frame(true)
                    .min_size(egui::vec2(ui.available_width(), 26.0));
            if ui.add(button).clicked() {
                self.preferences.update_speed = speed;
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
            ui.heading(RichText::new(self.page.title()).size(28.0).strong());
            if self.page == Page::Settings {
                return;
            }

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
                #[cfg(windows)]
                self.run_task.button(ui);
                let muted = ui.visuals().weak_text_color();
                let (status, color) = if self.paused {
                    ("Paused", muted)
                } else if let Some(reading) = self.reading() {
                    if reading.time.elapsed() < Duration::from_secs(5) {
                        ui.ctx().request_repaint_after(Duration::from_secs(5));
                        ("Live", theme::metric_colors(ui.visuals()).0)
                    } else {
                        ("Delayed", muted)
                    }
                } else {
                    ("Sampling…", muted)
                };
                ui.label(RichText::new(status).color(color).strong());
            });
        });
    }

    fn reading(&self) -> Option<&Reading> {
        self.snapshot.as_ref()?.history.back()
    }

    fn processes(&mut self, ui: &mut egui::Ui, focus_search: bool) {
        if self.page == Page::Processes {
            self.process_metrics(ui);
            ui.add_space(10.0);
        }

        card(ui).show(ui, |ui| {
            if search_field(
                ui,
                "Search processes",
                "Name or PID",
                &mut self.filter,
                focus_search,
            ) {
                self.rows_dirty = true;
            }
            self.process_table(ui);
        });
    }

    fn process_metrics(&self, ui: &mut egui::Ui) {
        let reading = self.reading();
        let (cpu, memory) = theme::metric_colors(ui.visuals());
        let text = ui.visuals().text_color();
        let process_count = self
            .snapshot
            .as_ref()
            .map(|snapshot| snapshot.processes.len());
        ui.columns(3, |columns| {
            metric(
                &mut columns[0],
                "CPU usage",
                percent_label(reading.and_then(|sample| sample.cpu)),
                cpu,
            );
            metric(
                &mut columns[1],
                "Memory usage",
                percent_label(reading.and_then(Reading::memory_percent)),
                memory,
            );
            metric(
                &mut columns[2],
                "Running processes",
                process_count.map_or_else(|| "—".into(), |count| count.to_string()),
                text,
            );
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

        let details = self.page == Page::Details;
        let visible =
            |column: SortColumn| column.is_visible(details, self.preferences.detail_columns);
        let columns: Vec<_> = SortColumn::ALL
            .into_iter()
            .filter(|&column| visible(column))
            .collect();
        if !columns.contains(&self.sort.column) {
            self.sort = if columns.contains(&SortColumn::Cpu) {
                Sort::default()
            } else {
                Sort {
                    column: SortColumn::Pid,
                    descending: false,
                }
            };
            self.rows_dirty = true;
        }

        if self.rows_dirty {
            self.visible_rows.clear();
            let filter = self.filter.trim().to_lowercase();
            let pid_filter = filter.parse::<u32>().ok();
            let exact_pid = filter
                .strip_prefix("pid:")
                .and_then(|pid| pid.parse::<u32>().ok());
            self.visible_rows
                .extend(
                    snapshot
                        .processes
                        .iter()
                        .enumerate()
                        .filter_map(|(index, process)| {
                            exact_pid
                                .map_or_else(
                                    || {
                                        process.search_name.contains(&filter)
                                            || pid_filter == Some(process.pid)
                                    },
                                    |pid| process.pid == pid,
                                )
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
        let mut table = TableBuilder::new(ui)
            .id_salt("process-table")
            .striped(true)
            .cell_layout(egui::Layout::left_to_right(egui::Align::Center));
        for column in &columns {
            table = table.column(match column {
                SortColumn::Name => Column::remainder().clip(true),
                SortColumn::Pid => Column::exact(if details { 64.0 } else { 74.0 }),
                SortColumn::Cpu => Column::exact(if details { 72.0 } else { 90.0 }),
                SortColumn::Memory => Column::exact(if details { 100.0 } else { 110.0 }),
                SortColumn::ParentPid => Column::exact(94.0),
                SortColumn::Started => Column::exact(89.0),
            });
        }
        table
            .header(31.0, |mut header| {
                for &column in &columns {
                    header.col(|ui| {
                        let title = column.title();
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
                    for &column in &columns {
                        row.col(|ui| {
                            let value = column.value(process);
                            if column == SortColumn::Name {
                                ui.add(egui::Label::new(value.as_ref()).truncate())
                                    .on_hover_text(value.as_ref());
                            } else {
                                ui.monospace(value);
                            }
                        });
                    }
                });
            });

        if let Some(column) = clicked_sort {
            self.sort.select(column);
            self.rows_dirty = true;
            ui.ctx().request_repaint();
        }
    }
}

fn search_field(
    ui: &mut egui::Ui,
    name: &str,
    hint: &str,
    value: &mut String,
    focus: bool,
) -> bool {
    ui.horizontal(|ui| {
        let label = ui.label(name);
        let response = ui
            .add(
                egui::TextEdit::singleline(value)
                    .hint_text(hint)
                    .background_color(ui.visuals().extreme_bg_color)
                    .desired_width(250.0)
                    .min_size(egui::vec2(0.0, 24.0)),
            )
            .labelled_by(label.id);
        if focus {
            response.request_focus();
        }
        response.changed()
    })
    .inner
}

fn pid_label(pid: Option<u32>) -> String {
    pid.map_or_else(|| "—".into(), |pid| pid.to_string())
}

fn age_label(age: Option<u64>) -> String {
    match age {
        Some(seconds) if seconds >= 86_400 => format!("{} d ago", seconds / 86_400),
        Some(seconds) if seconds >= 3600 => format!("{} h ago", seconds / 3600),
        Some(seconds) if seconds >= 60 => format!("{} min ago", seconds / 60),
        Some(seconds) => format!("{seconds} s ago"),
        None => "—".into(),
    }
}

fn card(ui: &egui::Ui) -> egui::Frame {
    let visuals = ui.visuals();
    egui::Frame::new()
        .fill(visuals.window_fill)
        .stroke(visuals.widgets.noninteractive.bg_stroke)
        .corner_radius(10)
        .inner_margin(12)
}

fn metric(ui: &mut egui::Ui, label: &str, value: String, accent: Color32) {
    card(ui).show(ui, |ui| {
        ui.set_min_width(ui.available_width());
        ui.label(
            RichText::new(label)
                .strong()
                .color(ui.visuals().weak_text_color()),
        );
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
                    parent_pid: Some(23),
                    age_secs: Some(u64::from(pid)),
                })
                .collect(),
            history: [Reading {
                time: std::time::Instant::now(),
                cpu: Some(cpu),
                memory_used: 5 * 1024 * 1024 * 1024,
                memory_total: 16 * 1024 * 1024 * 1024,
            }]
            .into(),
            logical_cpu_usage: vec![Some(cpu)],
            device_history: Default::default(),
            services: Arc::new(Ok(Vec::new())),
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

    #[test]
    fn update_speed_can_be_chosen_by_its_accessible_control() {
        let mut harness = Harness::builder().with_size([960.0, 680.0]).build_ui_state(
            |ui, dashboard: &mut Dashboard| dashboard.show(ui),
            Dashboard::default(),
        );

        harness
            .get_by_role_and_label(Role::Button, "Low (2 s)")
            .click();
        harness.run();
        assert_eq!(harness.state().preferences.update_speed.millis(), 2000);
    }

    #[test]
    fn appearance_controls_repaint_and_follow_system_changes() {
        use crate::preferences::AppTheme;
        use egui::{Shape, Theme};

        let mut harness = Harness::builder()
            .with_size([960.0, 680.0])
            .with_context_setup(theme::configure)
            .build_ui_state(|ui, dashboard| dashboard.show(ui), Dashboard::default());
        theme::apply(&harness.ctx, AppTheme::System);
        harness.run();
        let assert_theme =
            |harness: &Harness<'_, Dashboard>, expected| {
                assert_eq!(harness.ctx.theme(), expected);
                let canvas = harness.ctx.style_of(expected).visuals.panel_fill;
                assert!(harness.output().shapes.iter().any(
                    |clipped| matches!(&clipped.shape, Shape::Rect(rect) if rect.fill == canvas)
                ));
            };

        assert_theme(&harness, Theme::Light);
        harness.input_mut().system_theme = Some(Theme::Dark);
        harness.run();
        assert_theme(&harness, Theme::Dark);

        harness.get_by_label("Settings").click();
        harness.run();
        harness
            .get_by_role_and_label(Role::RadioButton, "Light")
            .click();
        harness.run();
        assert_eq!(harness.state().preferences.theme, AppTheme::Light);
        assert_theme(&harness, Theme::Light);

        harness
            .get_by_role_and_label(Role::RadioButton, "Dark")
            .click();
        harness.input_mut().system_theme = Some(Theme::Light);
        harness.run();
        assert_eq!(harness.state().preferences.theme, AppTheme::Dark);
        assert_theme(&harness, Theme::Dark);

        harness.get_by_label("Restore defaults").click();
        harness.run();
        assert_eq!(harness.state().preferences.theme, AppTheme::System);
        assert_theme(&harness, Theme::Light);
    }

    #[test]
    fn network_graph_keeps_the_selected_device_across_snapshots() {
        use crate::devices::{DeviceKey, DeviceKind, DeviceReading};
        use crate::monitor::DeviceFrame;
        use std::time::Instant;
        use sysinfo::MacAddr;

        let device = |name: &str, incoming| DeviceReading {
            key: DeviceKey::Network(name.into(), MacAddr::UNSPECIFIED),
            kind: DeviceKind::Network,
            name: name.into(),
            incoming: Some(incoming),
            outgoing: None,
        };
        let sample = |devices: Vec<DeviceReading>| {
            let mut sample = snapshot(42.0, &[]);
            Arc::get_mut(&mut sample)
                .unwrap()
                .device_history
                .push_back(DeviceFrame {
                    time: Instant::now(),
                    devices: devices.into(),
                });
            sample
        };
        let mut dashboard = Dashboard::default();
        dashboard.receive(sample(vec![
            device("Ethernet", 1024),
            device("Wi-Fi", 2048),
        ]));
        let mut harness = Harness::builder()
            .with_size([960.0, 680.0])
            .build_ui_state(|ui, dashboard| dashboard.show(ui), dashboard);

        harness.get_by_label("Performance").click();
        harness.run();
        harness.get_by_label("Network").click();
        harness.run();
        harness.get_by_label("Receive 1.0 KiB/s");
        harness.get_by_role_and_label(Role::Button, "Wi-Fi").click();
        harness.run();
        harness.get_by_label("Receive 2.0 KiB/s");
        harness.state_mut().receive(sample(vec![
            device("Wi-Fi", 4096),
            device("Ethernet", 1024),
        ]));
        harness.run();
        harness.get_by_label("Receive 4.0 KiB/s");

        harness.get_by_label("Pause updates").click();
        harness.run();
        harness
            .state_mut()
            .receive(sample(vec![device("Wi-Fi", 8192)]));
        harness.run();
        harness.get_by_label("Receive 4.0 KiB/s");
        harness.get_by_label("Resume updates").click();
        harness.run();

        harness
            .state_mut()
            .receive(sample(vec![device("Ethernet", 1024)]));
        harness.run();
        harness.get_by_label("Receive 1.0 KiB/s");
    }

    #[test]
    fn service_pid_opens_the_matching_process_in_details() {
        use crate::services::{Service, ServiceState};

        let mut dashboard = Dashboard::default();
        let mut sample = snapshot(42.0, &[("Alpha.exe", 51, 10.0), ("other51.exe", 80, 31.0)]);
        Arc::get_mut(&mut sample).unwrap().services = Arc::new(Ok(vec![Service {
            name: "DemoService".into(),
            display_name: "Demo background service".into(),
            state: ServiceState::Running,
            pid: Some(51),
        }]));
        dashboard.receive(sample);
        let mut harness = Harness::builder()
            .with_size([760.0, 590.0])
            .build_ui_state(|ui, dashboard| dashboard.show(ui), dashboard);

        harness
            .get_by_role_and_label(Role::Button, "Services")
            .click();
        harness.run();
        harness.get_by_label("Running");
        harness.get_by_role_and_label(Role::Button, "51").click();
        harness.run();
        harness.get_by_label("Parent PID");
        harness.get_by_label("Started");
        harness.get_by_label("Alpha.exe");
        assert!(harness.query_by_label("other51.exe").is_none());
        assert_eq!(harness.state().filter, "pid:51");
    }

    #[test]
    fn hiding_a_details_column_replaces_its_sort_and_keeps_process_columns() {
        let mut dashboard = Dashboard {
            page: Page::Details,
            ..Default::default()
        };
        dashboard.receive(snapshot(42.0, &[("Alpha.exe", 51, 10.0)]));
        let mut harness = Harness::builder()
            .with_size([960.0, 680.0])
            .build_ui_state(|ui, dashboard| dashboard.show(ui), dashboard);

        harness.get_by_label("Memory").click();
        harness.run();
        harness.get_by_label("Memory desc");
        harness.get_by_label("Settings").click();
        harness.run();
        harness.get_by_label("Show Memory column").click();
        harness.run();
        harness.get_by_label("Details").click();
        harness.run();
        assert!(harness.query_by_label("Memory").is_none());
        harness.get_by_label("CPU desc");

        harness.get_by_label("Processes").click();
        harness.run();
        harness.get_by_label("Memory");
    }
}
