//! 화면 문구만 번역한다. 곡·악기 이름, 단축키 식별자, 저장 파일에는 번역을 적용하지 않는다.
use eframe::egui;
use std::{cell::Cell, collections::HashMap, fs, sync::LazyLock};
#[path = "arabic.rs"]
mod arabic;

#[derive(serde::Deserialize)]
struct Packs {
    languages: Vec<(String, String)>,
    rtl: Vec<String>,
    // 자동 줄바꿈에 필요한 RTL 번역만 원래 읽기 순서로 한 벌 더 둔다.
    #[serde(skip)]
    paragraphs: Vec<HashMap<String, String>>,
    strings: HashMap<String, Vec<Option<String>>>,
}

// 세 플랫폼에서 한 자료를 사용한다. 각 행의 키가 한국어이고 첫 번역은 영어다. 누락된 열(null)은 영어로 표시한다.
static DATA: LazyLock<Packs> = LazyLock::new(|| {
    let raw = include_str!("../android/assets/languages.js").trim();
    let mut packs: Packs = serde_json::from_str(
        raw.strip_prefix("window.AmigoPacks = ")
            .unwrap()
            .strip_suffix(';')
            .unwrap(),
    )
    .expect("embedded language packs");
    // egui는 글자를 논리 순서대로 그리므로 고정 문구만 한 번 시각 순서로 변환한다.
    packs
        .paragraphs
        .resize_with(packs.languages.len(), HashMap::new);
    for (i, (code, name)) in packs.languages.iter_mut().enumerate().skip(1) {
        if packs.rtl.contains(code) {
            *name = arabic::visual(name);
            for (key, row) in &mut packs.strings {
                if let Some(Some(s)) = row.get_mut(i - 1) {
                    let logical = arabic::shape(s);
                    *s = arabic::for_egui(&logical);
                    packs.paragraphs[i].insert(key.clone(), logical);
                }
            }
        }
    }
    packs
});
thread_local! { static MANUAL:Cell<Option<usize>>=const { Cell::new(None) }; }
static SYSTEM: LazyLock<usize> = LazyLock::new(|| {
    sys_locale::get_locales()
        .find_map(|s| resolve(&s))
        .unwrap_or(1)
});

fn resolve(tag: &str) -> Option<usize> {
    let tag = tag
        .split(['.', '@'])
        .next()?
        .replace('_', "-")
        .to_ascii_lowercase();
    let mut parts = tag.split('-');
    let code = match parts.next()? {
        "zh" if tag.starts_with("zh-yue") => "yue",
        "zh" if tag.starts_with("zh-min-nan") || tag.starts_with("zh-nan") => "nan",
        "zh" if !tag.contains("-hans")
            && parts.any(|p| matches!(p, "hant" | "tw" | "hk" | "mo")) =>
        {
            "zh-Hant"
        }
        "zh" => "zh-Hans",
        "iw" => "he",
        "in" => "id",
        s => s,
    };
    DATA.languages.iter().position(|(c, _)| c == code)
}
pub fn init(app: &str) {
    let pref = crate::single_instance::directory(app)
        .ok()
        .and_then(|p| fs::read_to_string(p.join("language")).ok());
    MANUAL.set(pref.and_then(|s| resolve(s.trim())));
}
pub fn tr(key: &str) -> &str {
    let lang = MANUAL.get().unwrap_or_else(|| *SYSTEM);
    if lang == 0 {
        return key;
    }
    DATA.strings
        .get(key)
        .and_then(|row| {
            row.get(lang - 1)
                .and_then(Option::as_deref)
                .or_else(|| row.first()?.as_deref())
        })
        .unwrap_or(key)
}

/// 여러 줄 안내는 논리 순서로 폭을 잰 뒤 각 줄 안에서만 RTL로 재배열한다.
/// 영문 대체 문구와 사용자 입력은 이 과정에서 방향이 바뀌지 않는다.
pub fn paragraph<'a>(ui: &egui::Ui, key: &'a str) -> std::borrow::Cow<'a, str> {
    wrapped(ui, key, ui.available_width(), egui::TextStyle::Body)
}

pub(crate) fn wrapped<'a>(
    ui: &egui::Ui,
    key: &'a str,
    width: f32,
    style: egui::TextStyle,
) -> std::borrow::Cow<'a, str> {
    let lang = MANUAL.get().unwrap_or_else(|| *SYSTEM);
    let Some(logical) = DATA.paragraphs[lang].get(key) else {
        return tr(key).into();
    };
    let font = style.resolve(ui.style());
    // 조판 후의 glyph 배열에는 합자와 폭이 0인 보조 글자가 들어가므로
    // 그 배열에서 원문을 역산하지 않는다. 원문에서 단어 경계를 유지한다.
    let mut text = String::new();
    ui.fonts_mut(|fonts| {
        let mut measure = |s: &str| {
            fonts
                .layout_no_wrap(s.to_owned(), font.clone(), egui::Color32::WHITE)
                .size()
                .x
        };
        let space = measure(" ");
        for (i, line) in logical.split('\n').enumerate() {
            if i > 0 {
                text.push('\n');
            }
            let mut row = String::new();
            let mut used = 0.;
            for word in line.split_whitespace() {
                let w = measure(word);
                if !row.is_empty() && used + space + w > width - 2. {
                    text.push_str(&arabic::for_egui(&row));
                    text.push('\n');
                    row.clear();
                    used = 0.;
                }
                if !row.is_empty() {
                    row.push(' ');
                    used += space;
                }
                row.push_str(word);
                used += w;
            }
            text.push_str(&arabic::for_egui(&row));
        }
    });
    text.into()
}

pub fn menu(ui: &mut egui::Ui, app: &str) -> bool {
    let mut selected = MANUAL.get();
    let label = if tr("언어") == "Language" {
        "Language".to_owned()
    } else {
        format!("{} / Language", tr("언어"))
    };
    ui.menu_button(label, |ui| {
        let height = (ui.ctx().content_rect().height() - 52.).clamp(72., 350.);
        egui::ScrollArea::vertical()
            .max_height(height)
            .show(ui, |ui| {
                ui.selectable_value(
                    &mut selected,
                    None,
                    format!("{} · {}", tr("시스템 설정"), DATA.languages[*SYSTEM].1),
                );
                ui.separator();
                for (i, (_, name)) in DATA.languages.iter().enumerate() {
                    ui.selectable_value(&mut selected, Some(i), name.as_str());
                }
            });
        if selected != MANUAL.get() {
            ui.close();
        }
    });
    if selected == MANUAL.get() {
        return false;
    }
    MANUAL.set(selected);
    let code = selected.map_or("auto", |i| DATA.languages[i].0.as_str());
    if let Err(err) = crate::single_instance::directory(app).and_then(|dir| {
        fs::create_dir_all(&dir)?;
        fs::write(dir.join("language"), code)
    }) {
        eprintln!("Cannot save language: {err}");
    }
    ui.ctx().request_repaint();
    true
}

/// 실제 앱을 초기화하는 레이아웃 검사에서만 사용한다.
#[cfg(test)]
pub(crate) fn check_layouts(
    ctx: &egui::Context,
    sizes: &[(f32, f32)],
    mut render: impl FnMut(&mut egui::Ui),
) {
    let mut clipped = std::collections::BTreeSet::new();
    for (index, (lang, _)) in DATA.languages.iter().enumerate() {
        MANUAL.set(Some(index));
        for &(w, h) in sizes {
            let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(w, h));
            let mut output = ctx.run_ui(
                egui::RawInput {
                    screen_rect: Some(screen),
                    ..Default::default()
                },
                |ui| render(ui),
            );
            output.textures_delta.clear();
            for shape in &output.shapes {
                if let egui::Shape::Text(text) = &shape.shape {
                    assert!(
                        text.pos.is_finite() && text.galley.size().is_finite(),
                        "{lang}"
                    );
                    let key = text.galley.text();
                    let bounds = egui::Rect::from_min_size(text.pos, text.galley.size());
                    if bounds.intersects(shape.clip_rect)
                        && (bounds.right() > w + 2. || bounds.left() < -2.)
                        // 건반 및 믹서처럼 가로로 스크롤 가능한 행은 화면 밖까지 그려질 수 있다.
                        && ["동시 출력","재생 출력 설정","장치 기본값","파일","보기","설정","메인 볼륨","시작 박","공간 설정","악기","연주","기록","믹서","곡 정보","악보","파형 편집","재생 목록","엔벌로프 · 필터 · 변조"].iter().any(|k|tr(k)==key)
                    {
                        clipped.insert(format!(
                            "{w} {lang} {key} {bounds:?} clip {:?}",
                            shape.clip_rect
                        ));
                    }
                    if lang == "en"
                        && key != "새 곡"
                        && key.chars().any(|c| ('가'..='힣').contains(&c))
                    {
                        eprintln!("Korean string: {key}");
                    }
                }
            }
        }
    }
    MANUAL.set(None);
    assert!(clipped.is_empty(), "Clipped headers {clipped:?}");
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn system_language() {
        for (tag, code) in [
            ("zh_HK.UTF-8", "zh-Hant"),
            ("zh-Hans-TW", "zh-Hans"),
            ("zh-yue", "yue"),
            ("zh-min-nan", "nan"),
            ("iw_IL", "he"),
            ("in-ID", "id"),
            ("ko-KR", "ko"),
        ] {
            assert_eq!(DATA.languages[resolve(tag).unwrap()].0, code);
        }
        assert_eq!(resolve("auto"), None);
        assert_eq!(resolve("unknown"), None);
        assert_eq!(arabic::reorder("שלום"), "םולש");
        assert_eq!(arabic::reorder(&arabic::shape("بب")), "ﺐﺑ");
    }
    #[test]
    fn musical_terms_distinguish_controls() {
        // 같은 화면에서 같은 번역으로 다른 동작을 안내하지 않도록 검사한다.
        for (i, (code, _)) in DATA.languages.iter().enumerate() {
            MANUAL.set(Some(i));
            for terms in [
                &["박", "마디", "박자표"][..],
                &["시스템 설정", "기본값"],
                &["트랙", "채널"],
                &["즉시 끊기", "계속 울리기", "키 해제", "페이드아웃"],
                &["같은 음", "같은 샘플", "같은 악기"],
                &["연주", "재생", "기록", "녹음", "편집 기록"],
                &["음량", "메인 볼륨", "입력 세기"],
                &["한 번", "키 유지", "시작 · 반복 · 끝"],
                &["기준음", "첫 음"],
                &["스냅", "녹음 스냅"],
                &["악보", "음표 편집"],
                &["임계값", "압축비", "보상 게인", "어택", "릴리스"],
            ] {
                let mut seen = std::collections::HashSet::new();
                for &term in terms {
                    assert_eq!(DATA.strings[term].len(), DATA.languages.len() - 1, "{term}");
                    assert!(
                        seen.insert(tr(term).trim().to_lowercase()),
                        "{code} {term}: {terms:?}"
                    );
                }
            }
        }
        MANUAL.set(None);
    }

    #[test]
    fn rtl_wrap_preserves_line_order_and_product_names() {
        let ctx = egui::Context::default();
        ctx.set_fonts(crate::fonts::definitions());
        // 승인·삭제 문구는 잘리거나 재배열되면 동의의 범위가 바뀔 수 있다.
        let notices = [
            "원음, 악보, 비교용 AMM·FLAC, 저장한 조합과 선택 기록이 포함됩니다. 편집 실행 취소로 삭제된 파일을 복원할 수 없습니다.",
            "Lego 코드와 모델의 이용 조건에 동의합니다.",
            "공식 배포처에서 실행 환경과 모델을 내려받아 설치하는 데 동의합니다.",
            "Flash 이용약관과 제5조 제한 사항 및 부록 A 허용 사용 정책에 동의합니다",
            "모델 이용 조건을 확인했으며 런타임과 모델 다운로드에 동의합니다",
            "이 기기의 MCP 클라이언트에 곡 이름, 악보, 악기 목록, 편집 기록과 비교 음원을 공유합니다. 외부 AI에 전달될 수 있습니다.",
            "편집은 직접 승인해야 적용됩니다. 곡을 바꾸면 연결이 끊깁니다.",
            "CLAP은 실행 파일입니다. 신뢰하는 악기나 효과만 여세요.",
            "이 기기의 연결을 끊고 PC에 저장한 장치 번호, 별명, 지연 보정과 현재 곡의 연주 영역을 제거합니다.",
            "녹음한 음표와 저장한 프리셋, 기기의 악기는 유지됩니다.",
        ];
        let mut output = ctx.run_ui(Default::default(), |ui| {
            for sample in ["שלום עולם", "مرحبا بكم", "MCP 5 שלום"] {
                let layout = ui.painter().layout_no_wrap(
                    arabic::visual(sample),
                    egui::FontId::proportional(16.),
                    egui::Color32::WHITE,
                );
                let shown: String = layout.rows[0]
                    .glyphs
                    .iter()
                    .filter(|g| g.advance_width > 0.)
                    .map(|g| g.chr)
                    .collect();
                assert_eq!(shown, arabic::reorder(&arabic::shape(sample)));
            }
            for code in &DATA.rtl {
                let index = resolve(code).unwrap();
                MANUAL.set(Some(index));
                for key in notices {
                    let logical = &DATA.paragraphs[index][key];
                    let narrow = wrapped(ui, key, 140., egui::TextStyle::Body);
                    assert!(narrow.lines().count() > 1, "{code}");
                    let mut rest = logical.as_str();
                    for row in narrow.lines() {
                        // 각 줄이 원문 앞에서부터 같은 수의 글자를 소비하는지 확인한다.
                        rest = rest.trim_start();
                        let end = rest
                            .char_indices()
                            .nth(row.chars().count())
                            .map_or(rest.len(), |(i, _)| i);
                        assert_eq!(arabic::for_egui(&rest[..end]), row, "{code}");
                        rest = &rest[end..];
                    }
                    assert!(rest.trim().is_empty());
                    assert!(
                        ["MCP", "AI", "CLAP", "AMM", "FLAC", "Flash"]
                            .iter()
                            .all(|name| !logical.contains(name) || narrow.contains(name)),
                        "{code}"
                    );
                    assert_eq!(wrapped(ui, key, 2000., egui::TextStyle::Body), tr(key));
                }
            }
        });
        output.textures_delta.clear();
        MANUAL.set(None);
    }

    #[test]
    fn missing_translation_falls_back_without_shifting_columns() {
        for (i, _) in DATA.languages.iter().enumerate().skip(1) {
            MANUAL.set(Some(i));
            for (key, row) in &DATA.strings {
                if row.get(i - 1).is_none_or(Option::is_none) {
                    assert_eq!(tr(key), row[0].as_deref().unwrap(), "{key}");
                }
            }
        }
        MANUAL.set(None);
    }

    #[test]
    fn all_languages_render() {
        assert_eq!(DATA.languages.len(), 26);
        // 원문 키를 합성하다가 누락된 한국어가 번역 열에 섞이는 실수를 검출한다.
        for (key, row) in &DATA.strings {
            for value in row.iter().flatten() {
                assert!(
                    !value.chars().any(|c| ('가'..='힣').contains(&c)),
                    "{key}: {value}"
                );
            }
        }
        for (key, row) in &DATA.strings {
            assert!(
                row.len() == DATA.languages.len() - 1
                    && row
                        .iter()
                        .all(|s| s.as_ref().is_some_and(|v| !v.trim().is_empty())),
                "{key}"
            );
        }
        let ctx = egui::Context::default();
        ctx.set_fonts(crate::fonts::definitions());
        for (i, (code, name)) in DATA.languages.iter().enumerate() {
            assert_eq!(resolve(code), Some(i));
            MANUAL.set(Some(i));
            assert_eq!(tr("custom.mid"), "custom.mid");
            let mut output = ctx.run_ui(
                egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(
                        egui::Pos2::ZERO,
                        egui::vec2(320., 460.),
                    )),
                    ..Default::default()
                },
                |ui| {
                    let message = amm_runtime::archive::UPDATE_MESSAGE;
                    assert_eq!(DATA.strings[message].len(), 25);
                    let line = paragraph(ui, message);
                    let notice = ui.add(egui::Label::new(line).wrap());
                    assert!(
                        notice.rect.right() <= 320. && notice.rect.height() <= 160.,
                        "{code}"
                    );
                    for key in [
                        "언어",
                        "시스템 설정",
                        "파일",
                        "설정",
                        "곡 정보",
                        "재생 목록",
                        "악기 보관함",
                        "악기",
                        "연주",
                        "기록",
                        "악보",
                        "믹서",
                        "공간 설정",
                    ] {
                        assert_eq!(DATA.strings[key].len(), 25);
                        let label = tr(key);
                        ui.fonts_mut(|fonts| {
                            assert!(
                                fonts.has_glyphs(&egui::FontId::proportional(16.), label),
                                "{code} {label}"
                            )
                        });
                        assert!(ui.selectable_label(false, label).rect.right() <= 320.);
                    }
                    ui.fonts_mut(|fonts| {
                        let font = egui::FontId::proportional(16.);
                        assert!(fonts.has_glyphs(&font, name), "{name}");
                        // 텍스트 스타일을 지정하는 변형 선택자는 독립 글리프가 아니다.
                        let missing: std::collections::BTreeSet<_> = DATA
                            .strings
                            .values()
                            .filter_map(|row| row.get(i.wrapping_sub(1))?.as_ref())
                            .flat_map(|s| s.chars())
                            .filter(|&c| {
                                !c.is_whitespace() && c != '\u{fe0e}' && !fonts.has_glyph(&font, c)
                            })
                            .collect();
                        assert!(missing.is_empty(), "{code} {missing:?}");
                    });
                    ui.label(name);
                    menu(ui, "test");
                },
            );
            output.textures_delta.clear();
        }
        MANUAL.set(None);
    }
}
