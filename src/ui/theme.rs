use super::egui::{self, Color32, Theme, Visuals};
use crate::preferences::AppTheme;

pub(super) fn configure(ctx: &egui::Context) {
    let mut light = Visuals::light();
    light.panel_fill = Color32::from_rgb(240, 244, 249);
    light.window_fill = Color32::WHITE;
    light.extreme_bg_color = Color32::WHITE;
    light.override_text_color = Some(Color32::from_rgb(21, 37, 55));
    light.weak_text_color = Some(Color32::from_rgb(80, 99, 121));
    light.widgets.noninteractive.bg_stroke.color = Color32::from_rgb(217, 226, 236);
    light.widgets.inactive.bg_fill = Color32::from_rgb(228, 235, 244);
    light.widgets.hovered.bg_fill = Color32::from_rgb(214, 226, 241);
    light.widgets.inactive.weak_bg_fill = light.widgets.inactive.bg_fill;
    light.widgets.hovered.weak_bg_fill = light.widgets.hovered.bg_fill;
    light.selection.bg_fill = Color32::from_rgb(192, 220, 247);
    light.selection.stroke.color = light.text_color();
    ctx.set_visuals_of(Theme::Light, light);

    let mut dark = Visuals::dark();
    dark.panel_fill = Color32::from_rgb(19, 27, 40);
    dark.window_fill = Color32::from_rgb(28, 38, 54);
    dark.extreme_bg_color = Color32::from_rgb(15, 23, 36);
    dark.override_text_color = Some(Color32::from_rgb(231, 239, 249));
    dark.weak_text_color = Some(Color32::from_rgb(173, 191, 213));
    dark.widgets.noninteractive.bg_stroke.color = Color32::from_rgb(58, 76, 100);
    dark.widgets.inactive.bg_fill = Color32::from_rgb(39, 54, 75);
    dark.widgets.hovered.bg_fill = Color32::from_rgb(51, 72, 101);
    dark.widgets.active.bg_fill = dark.widgets.hovered.bg_fill;
    dark.widgets.inactive.weak_bg_fill = dark.widgets.inactive.bg_fill;
    dark.widgets.hovered.weak_bg_fill = dark.widgets.hovered.bg_fill;
    dark.widgets.active.weak_bg_fill = dark.widgets.active.bg_fill;
    dark.selection.bg_fill = Color32::from_rgb(48, 73, 110);
    dark.selection.stroke.color = dark.text_color();
    ctx.set_visuals_of(Theme::Dark, dark);

    ctx.all_styles_mut(|style| {
        style.spacing.item_spacing = egui::vec2(8.0, 8.0);
        style.spacing.interact_size.y = 28.0;
        style.spacing.button_padding = egui::vec2(10.0, 4.0);
    });
    ctx.options_mut(|options| options.fallback_theme = Theme::Light);
}

pub(super) fn apply(ctx: &egui::Context, theme: AppTheme) {
    ctx.set_theme(match theme {
        AppTheme::System => egui::ThemePreference::System,
        AppTheme::Light => egui::ThemePreference::Light,
        AppTheme::Dark => egui::ThemePreference::Dark,
    });
    ctx.request_repaint();
}

pub(super) fn metric_colors(visuals: &Visuals) -> (Color32, Color32) {
    if visuals.dark_mode {
        (
            Color32::from_rgb(103, 226, 200),
            Color32::from_rgb(157, 189, 255),
        )
    } else {
        (
            Color32::from_rgb(0, 112, 99),
            Color32::from_rgb(45, 80, 178),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn metric_and_secondary_text_keep_contrast_on_both_palettes() {
        fn luminance(color: Color32) -> f64 {
            let [red, green, blue, _] = color.to_array().map(|value| {
                let channel = f64::from(value) / 255.0;
                if channel <= 0.04045 {
                    channel / 12.92
                } else {
                    ((channel + 0.055) / 1.055).powf(2.4)
                }
            });
            red * 0.2126 + green * 0.7152 + blue * 0.0722
        }

        let ctx = egui::Context::default();
        configure(&ctx);
        for theme in [Theme::Light, Theme::Dark] {
            let style = ctx.style_of(theme);
            let visuals = &style.visuals;
            let (primary, secondary) = metric_colors(visuals);
            for text in [
                visuals.text_color(),
                visuals.weak_text_color(),
                primary,
                secondary,
            ] {
                for background in [
                    visuals.panel_fill,
                    visuals.window_fill,
                    visuals.extreme_bg_color,
                ] {
                    let a = luminance(text);
                    let b = luminance(background);
                    let ratio = (a.max(b) + 0.05) / (a.min(b) + 0.05);
                    assert!(
                        ratio >= 4.5,
                        "{theme:?}: {text:?} on {background:?} = {ratio:.2}"
                    );
                }
            }
        }
    }
}
