//! 뮤지션과 플레이어가 공유하는 데스크톱 스타일. 시스템의 밝은 모드에도 베이지 팔레트를 쓴다.
use eframe::egui::{self, Color32, Context, FontId, Margin, Stroke, TextStyle, Theme, Ui};

pub const GAP: f32 = 6.;
pub const PAD: i8 = 10;
pub const RADIUS: u8 = 7;
pub const CAPTION: f32 = 12.;
pub const BODY: f32 = 14.;
pub const TITLE: f32 = 20.;

pub const WELL: Color32 = Color32::from_rgb(17, 26, 35);
/// Domain colors for grids, note blocks and sample editors on the signal canvas.
pub mod signal {
    use super::Color32;
    pub const COMMAND: Color32 = Color32::from_rgb(146, 200, 233);
    pub const CURSOR: Color32 = Color32::from_rgb(113, 211, 254);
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

pub const AMBER: Color32 = Color32::from_rgb(255, 180, 81);
pub const PLUM: Color32 = Color32::from_rgb(44, 29, 49);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Appearance {
    #[default]
    System,
    Light,
    Dark,
}

impl Appearance {
    pub const ALL: [(Self, &'static str, &'static str); 3] = [
        (Self::System, "system", "시스템"),
        (Self::Light, "light", "라이트 테마"),
        (Self::Dark, "dark", "다크 테마"),
    ];

    pub fn read(value: &str) -> Self {
        if value.trim() == "gray" {
            return Self::Light;
        }
        Self::ALL
            .into_iter()
            .find(|(_, k, _)| *k == value.trim())
            .map_or(Self::System, |a| a.0)
    }

    pub fn apply(self, ctx: &Context) {
        install_styles(ctx);
        // 시스템 모드는 egui에 맡겨 OS 변경 이벤트도 창을 다시 열지 않고 반영한다.
        ctx.set_theme(match self {
            Self::System => egui::ThemePreference::System,
            Self::Light => egui::ThemePreference::Light,
            Self::Dark => egui::ThemePreference::Dark,
        });
        ctx.request_repaint();
    }

    pub fn current(ctx: &Context) -> Self {
        match ctx.options(|o| o.theme_preference) {
            egui::ThemePreference::System => Self::System,
            egui::ThemePreference::Dark => Self::Dark,
            egui::ThemePreference::Light => Self::Light,
        }
    }
}

impl Palette {
    pub fn for_theme(theme: Theme) -> Self {
        let rgb = Color32::from_rgb;
        if theme == Theme::Dark {
            Palette {
                background: rgb(33, 24, 44),
                surface: rgb(41, 30, 52),
                control: rgb(59, 45, 72),
                hover: rgb(77, 57, 88),
                line: rgb(76, 58, 89),
                selected: rgb(85, 54, 53),
                accent: AMBER,
                text: rgb(246, 237, 249),
                muted: rgb(195, 181, 207),
                warning: rgb(255, 197, 123),
                error: rgb(255, 137, 150),
            }
        } else {
            Palette {
                background: rgb(216, 206, 191),
                surface: rgb(229, 221, 207),
                control: rgb(206, 193, 174),
                hover: rgb(194, 178, 157),
                line: rgb(188, 177, 163),
                selected: rgb(247, 206, 153),
                accent: rgb(133, 66, 5),
                text: rgb(48, 37, 52),
                muted: rgb(96, 83, 92),
                warning: rgb(135, 64, 0),
                error: rgb(163, 33, 55),
            }
        }
    }

    pub fn canvas(self, dark: bool) -> Color32 {
        if dark {
            Color32::from_rgb(25, 18, 32)
        } else {
            self.surface.lerp_to_gamma(Color32::WHITE, 0.12)
        }
    }

    pub fn for_context(ctx: &Context) -> Self {
        Self::for_theme(ctx.theme())
    }
    pub fn of(ui: &Ui) -> Self {
        Self::for_context(ui.ctx())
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
                background: Palette::of(ui).canvas(true),
                trace: Color32::from_rgb(221, 192, 248),
                grid: Palette::of(ui).line,
                loop_fill: Color32::from_rgb(61, 42, 79),
                marker: AMBER,
                playhead: signal::CURSOR,
            }
        } else {
            Self {
                background: Color32::from_gray(238),
                trace: PLUM,
                grid: Color32::from_gray(197),
                loop_fill: Color32::from_rgb(227, 218, 235),
                marker: Color32::from_rgb(129, 68, 10),
                playhead: Color32::from_rgb(18, 83, 178),
            }
        }
    }
}

fn install_styles(ctx: &Context) {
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

// 레인·트래커·채널 머리글이 같은 순서의 색을 공유한다.
pub fn lane_color(index: usize, dark: bool) -> Color32 {
    let colors = if dark {
        [
            0xff6975, 0xff9353, 0xffca61, 0xe3b954, 0x61c5ee, 0xb297ff, 0xffaf50, 0xd097ef,
        ]
    } else {
        [
            0xd34755, 0xd96725, 0xb47a10, 0xa28326, 0x227ca5, 0x8061c6, 0xd58622, 0xa349b1,
        ]
    };
    let [_, r, g, b] = i32::to_be_bytes(colors[index % colors.len()]);
    Color32::from_rgb(r, g, b)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn appearance_roundtrip_and_system_light() {
        for (a, name, _) in Appearance::ALL {
            assert_eq!(Appearance::read(name), a);
        }
        assert_eq!(Appearance::read(""), Appearance::System);
        let ctx = Context::default();
        Appearance::System.apply(&ctx);
        for theme in [Theme::Light, Theme::Dark] {
            ctx.run_ui(
                egui::RawInput {
                    system_theme: Some(theme),
                    ..Default::default()
                },
                |_| {},
            )
            .textures_delta
            .clear();
            assert_eq!(
                Palette::for_context(&ctx).surface,
                Palette::for_theme(theme).surface
            );
        }
        assert_eq!(Appearance::read("gray"), Appearance::Light);
        Appearance::Light.apply(&ctx);
        assert_eq!(ctx.theme(), Theme::Light);
        assert_eq!(
            Palette::for_context(&ctx).surface,
            Color32::from_rgb(229, 221, 207)
        );
        Appearance::Dark.apply(&ctx);
        assert_eq!(Appearance::current(&ctx), Appearance::Dark);
        assert_eq!(
            Palette::for_context(&ctx).surface,
            Color32::from_rgb(41, 30, 52)
        );
    }
}
