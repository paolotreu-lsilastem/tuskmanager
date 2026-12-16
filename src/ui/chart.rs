use std::time::{Duration, Instant};

use super::egui;
use crate::monitor::HISTORY_WINDOW;
use egui::{Color32, Painter, Pos2, Rect, RichText, Shape, Stroke};

pub(super) struct Plot {
    painter: Painter,
    bounds: Rect,
    latest: Instant,
    ceiling: f64,
}

impl Plot {
    pub(super) fn new(ui: &mut egui::Ui, axis: [&str; 3], latest: Instant, ceiling: f64) -> Self {
        let visuals = ui.visuals();
        let muted = visuals.weak_text_color();
        let plot_fill = visuals.panel_fill;
        let grid = visuals.widgets.noninteractive.bg_stroke;
        let font = egui::FontId::proportional(11.0);
        let label_width = ui.fonts_mut(|fonts| {
            axis.iter()
                .map(|&label| {
                    fonts
                        .layout_no_wrap(label.to_owned(), font.clone(), muted)
                        .size()
                        .x
                })
                .fold(0.0, f32::max)
        });
        let gutter = label_width + 10.0;
        let (response, painter) = ui.allocate_painter(
            egui::vec2(ui.available_width(), 130.0),
            egui::Sense::hover(),
        );
        let mut bounds = response.rect.shrink(2.0);
        bounds.min.x += gutter;
        bounds.min.y += 7.0;
        bounds.max.y -= 7.0;
        painter.rect_filled(bounds, 4, plot_fill);
        for step in 0..=4 {
            let fraction = step as f32 * 0.25;
            let y = egui::lerp(bounds.y_range(), fraction);
            let x = egui::lerp(bounds.x_range(), fraction);
            painter.hline(bounds.x_range(), y, grid);
            painter.vline(x, bounds.y_range(), grid);
        }
        for (index, label) in axis.into_iter().enumerate() {
            let y = egui::lerp(bounds.y_range(), index as f32 * 0.5);
            painter.text(
                egui::pos2(bounds.left() - 6.0, y),
                egui::Align2::RIGHT_CENTER,
                label,
                font.clone(),
                muted,
            );
        }
        ui.horizontal(|ui| {
            ui.add_space(gutter);
            ui.label(RichText::new("60 s ago").small().weak());
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.label(RichText::new("Latest sample").small().weak());
            });
        });
        Self {
            painter,
            bounds,
            latest,
            ceiling,
        }
    }

    pub(super) fn series(
        &self,
        samples: impl Iterator<Item = (Instant, Option<f64>)>,
        color: Color32,
        dashed: bool,
    ) {
        let mut chunk = Vec::new();
        let mut previous = None;
        for (time, value) in samples {
            let point = value
                .filter(|value| value.is_finite())
                .zip(self.latest.checked_duration_since(time))
                .filter(|&(_, age)| age <= HISTORY_WINDOW)
                .map(|(value, age)| {
                    let x = 1.0 - age.as_secs_f32() / HISTORY_WINDOW.as_secs_f32();
                    let y = 1.0 - (value / self.ceiling).clamp(0.0, 1.0) as f32;
                    egui::pos2(
                        egui::lerp(self.bounds.x_range(), x),
                        egui::lerp(self.bounds.y_range(), y),
                    )
                });
            if point.is_none()
                || previous.is_some_and(|at| time.duration_since(at) > Duration::from_secs(3))
            {
                self.paint_chunk(&chunk, color, dashed);
                chunk.clear();
            }
            if let Some(point) = point {
                chunk.push(point);
            }
            previous = Some(time);
        }
        self.paint_chunk(&chunk, color, dashed);
    }

    fn paint_chunk(&self, points: &[Pos2], color: Color32, dashed: bool) {
        let Some(&last) = points.last() else { return };
        if points.len() > 1 {
            let stroke = Stroke::new(2.0, color);
            if dashed {
                self.painter
                    .extend(Shape::dashed_line(points, stroke, 6.0, 4.0));
            } else {
                self.painter.add(Shape::line(points.to_vec(), stroke));
            }
        }
        self.painter.circle_filled(last, 2.5, color);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unavailable_sample_breaks_the_line() {
        let start = Instant::now();
        let at = |second| start + Duration::from_secs(second);
        let harness = egui_kittest::Harness::new_ui(|ui| {
            let plot = Plot::new(ui, ["100", "50", "0"], at(4), 100.0);
            plot.series(
                [
                    (at(0), Some(10.0)),
                    (at(1), Some(20.0)),
                    (at(2), None),
                    (at(3), Some(30.0)),
                    (at(4), Some(40.0)),
                ]
                .into_iter(),
                Color32::BLUE,
                false,
            );
        });
        let lines: Vec<_> = harness
            .output()
            .shapes
            .iter()
            .filter_map(|shape| match &shape.shape {
                Shape::Path(path) => Some(path.points.len()),
                _ => None,
            })
            .collect();
        assert_eq!(lines, [2, 2]);
    }
}
