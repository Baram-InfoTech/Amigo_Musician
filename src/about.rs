use crate::credits;
use eframe::egui::{self, RichText, ScrollArea, TextureHandle, Ui};
use serde::Deserialize;
use std::{collections::HashMap, sync::LazyLock};

#[derive(Deserialize)]
struct Product {
    name: String,
    description: String,
}
#[derive(Deserialize)]
struct Link {
    label: String,
    url: Option<String>,
}

fn published_links(links: &[Link]) -> impl Iterator<Item = (&str, &str)> {
    links.iter().filter_map(|link| {
        let url = link.url.as_deref()?.trim();
        (!url.is_empty()).then_some((link.label.as_str(), url))
    })
}

#[derive(Deserialize)]
struct Developer {
    ko: String,
    en: String,
    contact_email: Option<String>,
}
#[derive(Deserialize)]
struct Catalog {
    developer: Developer,
    apps: HashMap<String, Product>,
    links: Vec<Link>,
}
#[derive(Deserialize)]
struct Notice {
    name: String,
    license: String,
    url: String,
    texts: Vec<String>,
}
static CATALOG: LazyLock<Catalog> =
    LazyLock::new(|| serde_json::from_str(credits::CATALOG).expect("app catalog"));
static NOTICES: LazyLock<Vec<Notice>> = LazyLock::new(|| {
    serde_json::from_str(&credits::notice("index.json").expect("notice index"))
        .expect("notice catalog")
});

// 열기 전에 복사 명령을 먼저 전달하면 다른 앱이 포커스를 가져가도 주소가 남는다.
fn external_link(ui: &mut Ui, label: &str, url: &str) {
    let response = ui.link(label).on_hover_text(url);
    let new_tab = response.clicked_with_open_in_background();
    if new_tab || response.clicked() {
        ui.ctx()
            .copy_text(url.strip_prefix("mailto:").unwrap_or(url).to_owned());
        ui.open_url(egui::OpenUrl {
            url: url.to_owned(),
            new_tab,
        });
    }
}

#[derive(Default)]
pub struct Dialog {
    visible: bool,
    icon: Option<TextureHandle>,
    licenses: bool,
    search: String,
    selected: Option<usize>,
    text: String,
}
impl Dialog {
    pub fn open(&mut self) {
        self.visible = true;
        self.licenses = false;
    }
    fn notices(&mut self, ui: &mut Ui, height: f32) {
        if ui.button(crate::i18n::tr("‹ 앱 정보")).clicked() {
            self.licenses = false;
        }
        ui.heading(crate::i18n::tr("오픈소스 라이선스"));
        ui.add(
            egui::TextEdit::singleline(&mut self.search)
                .hint_text(crate::i18n::tr("구성 요소 또는 라이선스 검색"))
                .desired_width(f32::INFINITY),
        );
        let filter = self.search.trim().to_lowercase();
        ScrollArea::vertical()
            .id_salt("components")
            .max_height(height * 0.28)
            .show(ui, |ui| {
                for (i, item) in NOTICES.iter().enumerate().filter(|(_, x)| {
                    x.name.to_lowercase().contains(&filter)
                        || x.license.to_lowercase().contains(&filter)
                }) {
                    if ui
                        .selectable_label(
                            self.selected == Some(i),
                            format!("{}  ·  {}", item.name, item.license),
                        )
                        .clicked()
                    {
                        self.selected = Some(i);
                        self.text = item
                            .texts
                            .iter()
                            .map(|name| credits::notice(name).expect("embedded notice"))
                            .collect::<Vec<_>>()
                            .join("\n\n");
                    }
                }
            });
        if let Some(i) = self.selected {
            let item = &NOTICES[i];
            ui.separator();
            ui.strong(&item.name);
            if !item.url.is_empty() {
                external_link(ui, "출처", &item.url);
            }
            ScrollArea::vertical()
                .id_salt(("notice", i))
                .max_height(height * 0.32)
                .show(ui, |ui| {
                    ui.label(&self.text);
                });
        }
    }
    pub fn show(&mut self, ctx: &egui::Context, app: &str) {
        if !self.visible {
            return;
        }
        let product = &CATALOG.apps[app];
        let icon = self
            .icon
            .get_or_insert_with(|| {
                let png = if app == "player" {
                    &include_bytes!("../assets/amigo-player.png")[..]
                } else {
                    &include_bytes!("../assets/amigo-musician.png")[..]
                };
                let i = eframe::icon_data::from_png_bytes(png).expect("app icon");
                ctx.load_texture(
                    "about-icon",
                    egui::ColorImage::from_rgba_unmultiplied(
                        [i.width as usize, i.height as usize],
                        &i.rgba,
                    ),
                    Default::default(),
                )
            })
            .clone();
        let size = ctx.content_rect().size();
        if crate::dialogs::modal(ctx, "앱 정보", |ui| {
            ui.set_width((size.x - 42.).clamp(180., 460.));
            ScrollArea::vertical()
                .id_salt("about-body")
                .max_height((size.y - 82.).max(72.))
                .show(ui, |ui| {
                    if self.licenses {
                        self.notices(ui, size.y);
                    } else {
                        ui.horizontal(|ui| {
                            ui.image((icon.id(), egui::Vec2::splat(52.)));
                            ui.vertical(|ui| {
                                ui.heading(crate::i18n::tr(&product.name));
                                ui.weak(format!(
                                    "{} {}  ·  MIT",
                                    crate::i18n::tr("버전"),
                                    env!("CARGO_PKG_VERSION")
                                ));
                            });
                        });
                        ui.add_space(8.);
                        ui.label(crate::i18n::tr(&product.description));
                        #[cfg(feature = "ace-lego")]
                        if app == "musician" {
                            ui.horizontal_wrapped(|ui| {
                                ui.label(crate::i18n::paragraph(ui, "선택형 로컬 음악 생성"));
                                #[cfg(feature = "ace-flash")]
                                external_link(ui, "ACE Music", "https://acemusic.ai");
                            });
                        }
                        ui.label(format!(
                            "{}  {} / {}",
                            crate::i18n::tr("개발·관리"),
                            CATALOG.developer.ko,
                            CATALOG.developer.en
                        ));
                        ui.separator();
                        if let Some(email) = &CATALOG.developer.contact_email {
                            ui.horizontal_wrapped(|ui| {
                                ui.label(crate::i18n::tr("문의"));
                                external_link(ui, email, &format!("mailto:{email}"));
                                if ui.small_button(crate::i18n::tr("메일 주소 복사")).clicked()
                                {
                                    ui.ctx().copy_text(email.clone());
                                }
                            });
                        }
                        let mut links = published_links(&CATALOG.links).peekable();
                        if links.peek().is_some() {
                            ui.strong(crate::i18n::tr("관련 링크"));
                            ui.horizontal_wrapped(|ui| {
                                for (label, url) in links {
                                    external_link(ui, crate::i18n::tr(label), url);
                                }
                            });
                        }
                    }
                });
            ui.separator();
            ui.horizontal_wrapped(|ui| {
                if !self.licenses && ui.button(crate::i18n::tr("오픈소스 라이선스")).clicked()
                {
                    self.licenses = true;
                }
                if ui
                    .button(RichText::new(crate::i18n::tr("닫기")).strong())
                    .clicked()
                {
                    ui.close();
                }
            });
        }) {
            self.visible = false;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::{Event, OutputCommand, PointerButton, RawInput};

    #[test]
    fn skips_unpublished_links() {
        let links = [None, Some(""), Some("  "), Some(" https://example.org ")].map(|url| Link {
            label: "문서".into(),
            url: url.map(str::to_owned),
        });
        assert!(published_links(&links[..3]).next().is_none());
        assert!(published_links(&links).eq([("문서", "https://example.org")]));
    }

    #[test]
    fn link_copies_then_opens_once() {
        for (url, address) in [
            ("https://example.org/guide", "https://example.org/guide"),
            ("mailto:help@example.org", "help@example.org"),
        ] {
            let ctx = egui::Context::default();
            let mut pos = egui::Pos2::ZERO;
            let mut first = ctx.run_ui(RawInput::default(), |ui| {
                pos = ui.cursor().min + egui::vec2(4., 4.);
                external_link(ui, "Link", url);
            });
            first.textures_delta.clear();
            assert!(first.platform_output.commands.is_empty());
            let input = RawInput {
                events: [true, false]
                    .map(|pressed| Event::PointerButton {
                        pos,
                        button: PointerButton::Primary,
                        pressed,
                        modifiers: Default::default(),
                    })
                    .into(),
                ..Default::default()
            };
            let mut frame = ctx.run_ui(input, |ui| external_link(ui, "Link", url));
            frame.textures_delta.clear();
            assert!(matches!(
                frame.platform_output.commands.as_slice(),
                [OutputCommand::CopyText(text), OutputCommand::OpenUrl(open)]
                    if text == address && open.url == url
            ));
        }
    }
}
