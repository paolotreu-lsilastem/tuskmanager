use std::io;
use std::sync::mpsc::{self, Receiver, TryRecvError};
use std::thread;

use super::egui;
use crate::task_launch;

type LaunchResult = Result<u32, String>;

#[derive(Default)]
pub(super) struct RunTask {
    dialog: Option<Dialog>,
    started: Option<u32>,
}

impl RunTask {
    pub(super) fn button(&mut self, ui: &mut egui::Ui) {
        let response = ui.button("Run new task");
        if response.clicked() && self.dialog.is_none() {
            self.started = None;
            self.dialog = Some(Dialog {
                privilege_notice: task_launch::privilege_notice(),
                return_focus: response.id,
                focus_executable: true,
                executable: String::new(),
                arguments: String::new(),
                error: None,
                pending: None,
            });
        }
    }

    pub(super) fn is_open(&self) -> bool {
        self.dialog.is_some()
    }

    pub(super) fn status(&mut self, ui: &mut egui::Ui) {
        if let Some(pid) = self.started {
            ui.horizontal(|ui| {
                ui.label(format!("Started task with PID {pid}."));
                if ui.small_button("Dismiss").clicked() {
                    self.started = None;
                }
            });
        }
    }

    pub(super) fn show(&mut self, ctx: &egui::Context) {
        let Some(dialog) = &mut self.dialog else {
            return;
        };
        let started = dialog.complete();
        if let Some(pid) = started {
            self.started = Some(pid);
        }
        if started.is_some() || dialog.show(ctx) {
            ctx.memory_mut(|memory| memory.request_focus(dialog.return_focus));
            self.dialog = None;
            ctx.request_repaint();
        }
    }
}

struct Dialog {
    privilege_notice: &'static str,
    return_focus: egui::Id,
    focus_executable: bool,
    executable: String,
    arguments: String,
    error: Option<String>,
    pending: Option<Receiver<LaunchResult>>,
}

impl Dialog {
    fn show(&mut self, ctx: &egui::Context) -> bool {
        let pending = self.pending.is_some();
        let modal = egui::Modal::new(egui::Id::unique("run-new-task")).show(ctx, |ui| {
            ui.set_width(420.0);
            ui.heading("Run new task");
            ui.label(self.privilege_notice);
            ui.add_enabled_ui(!pending, |ui| {
                let label = ui.label("Executable");
                let field = ui
                    .add(
                        egui::TextEdit::singleline(&mut self.executable)
                            .hint_text(r"C:\Path\App.exe or notepad")
                            .desired_width(f32::INFINITY),
                    )
                    .labelled_by(label.id);
                if std::mem::take(&mut self.focus_executable) {
                    field.request_focus();
                }
                let label = ui.label("Arguments (optional)");
                ui.add(
                    egui::TextEdit::singleline(&mut self.arguments).desired_width(f32::INFINITY),
                )
                .labelled_by(label.id);
            });

            if pending {
                ui.label("Starting task…");
            } else if let Some(error) = &self.error {
                ui.label(error);
            }

            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let run = ui.add_enabled(
                    !pending && !self.executable.trim().is_empty(),
                    egui::Button::new("Run"),
                );
                if run.clicked() {
                    self.begin(ctx);
                }
                if ui
                    .add_enabled(!pending, egui::Button::new("Cancel"))
                    .clicked()
                {
                    ui.close();
                }
            });
        });
        self.pending.is_none() && modal.should_close()
    }

    fn begin(&mut self, ctx: &egui::Context) {
        let executable = self.executable.clone();
        let arguments = self.arguments.clone();
        let ctx = ctx.clone();
        match spawn(executable, arguments, ctx) {
            Ok(pending) => {
                self.error = None;
                self.pending = Some(pending);
            }
            Err(error) => self.error = Some(format!("Could not start the task. {error}")),
        }
    }

    fn complete(&mut self) -> Option<u32> {
        let result = match self.pending.as_ref()?.try_recv() {
            Ok(result) => result,
            Err(TryRecvError::Empty) => return None,
            Err(TryRecvError::Disconnected) => {
                Err("The task launcher stopped unexpectedly.".into())
            }
        };
        self.pending = None;
        match result {
            Ok(pid) => Some(pid),
            Err(error) => {
                self.error = Some(error);
                None
            }
        }
    }
}

fn spawn(
    executable: String,
    arguments: String,
    ctx: egui::Context,
) -> io::Result<Receiver<LaunchResult>> {
    let (sender, receiver) = mpsc::channel();
    thread::Builder::new()
        .name("task-launch".into())
        .spawn(move || {
            let _ = sender.send(task_launch::start(&executable, &arguments));
            ctx.request_repaint();
        })?;
    Ok(receiver)
}
