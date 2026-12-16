//! Shared desktop chrome and instrument display colors.
use eframe::egui::{self, Color32, Context, FontId, Margin, Stroke, TextStyle, Theme, Ui};

pub const GAP: f32 = 6.;
pub const PAD: i8 = 10;
pub const RADIUS: u8 = 7;
pub const CAPTION: f32 = 12.;
pub const BODY: f32 = 14.;
pub const TITLE: f32 = 20.;

pub const WELL: Color32 = Color32::from_rgb(17, 26, 35);
pub const MINT: Color32 = Color32::from_rgb(93, 219, 185);
pub const GOLD: Color32 = Color32::from_rgb(249, 190, 110);

/// Domain colors for grids, note blocks and sample editors on the signal canvas.
pub mod signal {
    use super::Color32;
    pub const GRID: Color32 = Color32::from_rgb(53, 66, 78);
    pub const SUBDIVISION: Color32 = Color32::from_rgb(34, 46, 56);
    pub const BAR: Color32 = Color32::from_rgb(81, 98, 109);
    pub const CONDUCTOR: Color32 = Color32::from_rgb(32, 49, 61);
    pub const COMMAND: Color32 = Color32::from_rgb(146, 200, 233);
    pub const CURSOR: Color32 = Color32::from_rgb(113, 211, 254);
    pub const LOOP: Color32 = Color32::from_rgb(39, 64, 61);
    pub const SCROLL: Color32 = Color32::from_rgb(83, 144, 129);
    pub const KEY: Color32 = Color32::from_rgb(231, 229, 214);
    pub const NOTE_SIZE: f32 = 10.;
}

#[derive(Clone, Copy)]
pub struct Palette {
    pub background: Color32,
    pub surface: Color32,
    pub control: Color32,
    pub hover: Color32,
    pub line: Color32,
    pub selected: Color32,
    pub accent: Color32,
    pub text: Color32,
    pub muted: Color32,
    pub warning: Color32,
    pub error: Color32,
}

impl Palette {
    pub fn for_theme(theme: Theme) -> Self {
        let rgb = Color32::from_rgb;
        match theme {
            Theme::Dark => Self {
                background: rgb(19, 24, 32),
                surface: rgb(30, 37, 47),
                control: rgb(42, 51, 63),
                hover: rgb(53, 66, 81),
                line: rgb(58, 70, 84),
                selected: rgb(38, 76, 74),
                accent: MINT,
                text: rgb(231, 237, 244),
                muted: rgb(168, 182, 197),
                warning: GOLD,
                error: rgb(255, 161, 153),
            },
            Theme::Light => Self {
                background: rgb(232, 238, 242),
                surface: rgb(251, 253, 254),
                control: rgb(232, 238, 243),
                hover: rgb(214, 228, 235),
                line: rgb(198, 210, 219),
                selected: rgb(203, 235, 226),
                accent: rgb(12, 103, 84),
                text: rgb(28, 43, 57),
                muted: rgb(76, 95, 111),
                warning: rgb(138, 78, 13),
                error: rgb(169, 49, 53),
            },
        }
    }
    pub fn of(ui: &Ui) -> Self {
        Self::for_theme(ui.ctx().theme())
    }
}

pub struct WaveformColors {
    pub background: Color32,
    pub trace: Color32,
    pub grid: Color32,
    pub loop_fill: Color32,
    pub marker: Color32,
    pub playhead: Color32,
}

impl WaveformColors {
    pub fn of(ui: &Ui) -> Self {
        if ui.visuals().dark_mode {
            Self {
                background: WELL,
                trace: MINT,
                grid: signal::GRID,
                loop_fill: signal::LOOP,
                marker: GOLD,
                playhead: signal::CURSOR,
            }
        } else {
            Self {
                background: Color32::from_gray(238),
                trace: Color32::from_rgb(23, 73, 67),
                grid: Color32::from_gray(197),
                loop_fill: Color32::from_rgb(207, 227, 220),
                marker: Color32::from_rgb(129, 68, 10),
                playhead: Color32::from_rgb(18, 83, 178),
            }
        }
    }
}

pub fn install(ctx: &Context, initial: Theme) {
    for theme in [Theme::Dark, Theme::Light] {
        let p = Palette::for_theme(theme);
        ctx.style_mut_of(theme, |s| {
            s.spacing.item_spacing = egui::vec2(GAP, GAP);
            s.spacing.button_padding = egui::vec2(8., 4.);
            s.spacing.interact_size.y = 25.;
            s.spacing.window_margin = Margin::same(PAD);
            s.spacing.menu_margin = Margin::same(6);
            s.text_styles
                .insert(TextStyle::Small, FontId::proportional(CAPTION));
            s.text_styles
                .insert(TextStyle::Body, FontId::proportional(BODY));
            s.text_styles
                .insert(TextStyle::Button, FontId::proportional(BODY));
            s.text_styles
                .insert(TextStyle::Heading, FontId::proportional(TITLE));
            s.text_styles
                .insert(TextStyle::Monospace, FontId::monospace(BODY - 1.));
            let v = &mut s.visuals;
            v.panel_fill = p.background;
            v.window_fill = p.surface;
            v.extreme_bg_color = p.background;
            v.faint_bg_color = p.control;
            v.weak_text_color = Some(p.muted);
            v.hyperlink_color = p.accent;
            v.error_fg_color = p.error;
            v.warn_fg_color = p.warning;
            v.window_corner_radius = RADIUS.into();
            v.menu_corner_radius = RADIUS.into();
            v.window_stroke = Stroke::new(1., p.line);
            v.selection.bg_fill = p.selected;
            v.selection.stroke = Stroke::new(1., p.accent);
            for (w, fill) in [
                (&mut v.widgets.noninteractive, p.surface),
                (&mut v.widgets.inactive, p.control),
                (&mut v.widgets.hovered, p.hover),
                (&mut v.widgets.active, p.selected),
                (&mut v.widgets.open, p.selected),
            ] {
                w.corner_radius = 5.into();
                w.bg_fill = fill;
                w.weak_bg_fill = fill;
                w.bg_stroke = Stroke::new(1., p.line);
                w.fg_stroke.color = p.text;
            }
        });
    }
    ctx.set_theme(initial);
}

pub fn channel_color(index: usize, dark: bool) -> Color32 {
    let rgb = if dark {
        [
            [92, 223, 192],
            [250, 187, 112],
            [135, 178, 251],
            [227, 150, 214],
            [169, 195, 122],
            [152, 152, 240],
        ]
    } else {
        [
            [17, 126, 110],
            [156, 89, 19],
            [50, 105, 177],
            [149, 64, 131],
            [85, 114, 44],
            [95, 80, 167],
        ]
    };
    let [r, g, b] = rgb[index % rgb.len()];
    Color32::from_rgb(r, g, b)
}
