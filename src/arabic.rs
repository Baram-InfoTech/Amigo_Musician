//! egui 고정 문구의 아랍 문자 연결형과 표시 순서. 입력란과 사용자 데이터는 원문을 유지한다.
pub(super) fn visual(text: &str) -> String {
    for_egui(&shape(text))
}

// egui 0.36은 글꼴이 달라질 때마다 HarfRust가 방향을 다시 추론한다.
// 공백·라틴 문자는 앞쪽 글꼴, RTL 글자는 Unifont로 그린다. 단어 배치는
// bidi가 정하되 글꼴 안의 RTL 글자 순서는 조판기가 한 번만 뒤집게 한다.
pub(super) fn for_egui(shaped: &str) -> String {
    use unicode_bidi::{BidiClass, bidi_class};
    let visual = reorder(shaped);
    let mut result = String::with_capacity(visual.len());
    let mut run = Vec::new();
    for c in visual.chars() {
        if matches!(bidi_class(c), BidiClass::R | BidiClass::AL | BidiClass::NSM) {
            run.push(c);
        } else {
            result.extend(run.drain(..).rev());
            result.push(c);
        }
    }
    result.extend(run.into_iter().rev());
    result
}

// 연결형의 실제 글자 폭으로 줄을 나눌 수 있도록 논리 순서와 모양 결정을 분리한다.
pub(super) fn shape(text: &str) -> String {
    let mut chars: Vec<_> = text.chars().collect();
    let mut previous = None;
    for i in 0..chars.len() {
        let c = chars[i];
        if matches!(c, '\u{64b}'..='\u{65f}' | '\u{670}') {
            continue;
        }
        if let Some(forms) = forms(c) {
            let joins =
                previous.is_some_and(|(_, p): (usize, [char; 4])| p[2] != '-' && forms[1] != '-');
            if let Some((j, p)) = previous
                && joins
            {
                chars[j] = if chars[j] == p[1] && p[3] != '-' {
                    p[3]
                } else {
                    p[2]
                };
            }
            chars[i] = forms[usize::from(joins)];
            previous = Some((i, forms));
        } else {
            previous = None;
        }
    }
    chars.into_iter().collect()
}

pub(super) fn reorder(logical: &str) -> String {
    // 번역자가 지정한 줄바꿈까지 뒤집으면 다음 줄이 앞에 붙어 안내 순서가 바뀐다.
    // 줄바꿈은 제자리에 두고 각 줄 안에서만 숫자와 제품명을 포함해 재배열한다.
    let mut result = String::with_capacity(logical.len());
    for (index, line) in logical.split('\n').enumerate() {
        if index > 0 {
            result.push('\n');
        }
        let info = unicode_bidi::BidiInfo::new(line, Some(unicode_bidi::Level::rtl()));
        for p in &info.paragraphs {
            // unicode-bidi가 글자 순서를 정하지만 괄호의 좌우 반전은 그리는 쪽의 몫이다.
            // egui에서 라틴 글꼴로 그리는 괄호만 여기서 처리한다. 제품명 안쪽의
            // LTR 괄호까지 뒤집지 않도록 실제 방향이 RTL인 구간에만 적용한다.
            let (levels, runs) = info.visual_runs(p, p.range.clone());
            for run in runs {
                if levels[run.start].is_rtl() {
                    result.extend(line[run].chars().rev().map(|c| match c {
                        '(' => ')',
                        ')' => '(',
                        '[' => ']',
                        ']' => '[',
                        '{' => '}',
                        '}' => '{',
                        '«' => '»',
                        '»' => '«',
                        _ => c,
                    }));
                } else {
                    result.push_str(&line[run]);
                }
            }
        }
    }
    result
}

// Unicode Arabic Presentation Forms의 단일 문자 대응표. 단독, 끝, 처음, 가운데 순서.
fn forms(c: char) -> Option<[char; 4]> {
    Some(match c {
        'ء' => ['ﺀ', '-', '-', '-'],
        'آ' => ['ﺁ', 'ﺂ', '-', '-'],
        'أ' => ['ﺃ', 'ﺄ', '-', '-'],
        'ؤ' => ['ﺅ', 'ﺆ', '-', '-'],
        'إ' => ['ﺇ', 'ﺈ', '-', '-'],
        'ئ' => ['ﺉ', 'ﺊ', 'ﺋ', 'ﺌ'],
        'ا' => ['ﺍ', 'ﺎ', '-', '-'],
        'ب' => ['ﺏ', 'ﺐ', 'ﺑ', 'ﺒ'],
        'ة' => ['ﺓ', 'ﺔ', '-', '-'],
        'ت' => ['ﺕ', 'ﺖ', 'ﺗ', 'ﺘ'],
        'ث' => ['ﺙ', 'ﺚ', 'ﺛ', 'ﺜ'],
        'ج' => ['ﺝ', 'ﺞ', 'ﺟ', 'ﺠ'],
        'ح' => ['ﺡ', 'ﺢ', 'ﺣ', 'ﺤ'],
        'خ' => ['ﺥ', 'ﺦ', 'ﺧ', 'ﺨ'],
        'د' => ['ﺩ', 'ﺪ', '-', '-'],
        'ذ' => ['ﺫ', 'ﺬ', '-', '-'],
        'ر' => ['ﺭ', 'ﺮ', '-', '-'],
        'ز' => ['ﺯ', 'ﺰ', '-', '-'],
        'س' => ['ﺱ', 'ﺲ', 'ﺳ', 'ﺴ'],
        'ش' => ['ﺵ', 'ﺶ', 'ﺷ', 'ﺸ'],
        'ص' => ['ﺹ', 'ﺺ', 'ﺻ', 'ﺼ'],
        'ض' => ['ﺽ', 'ﺾ', 'ﺿ', 'ﻀ'],
        'ط' => ['ﻁ', 'ﻂ', 'ﻃ', 'ﻄ'],
        'ظ' => ['ﻅ', 'ﻆ', 'ﻇ', 'ﻈ'],
        'ع' => ['ﻉ', 'ﻊ', 'ﻋ', 'ﻌ'],
        'غ' => ['ﻍ', 'ﻎ', 'ﻏ', 'ﻐ'],
        'ف' => ['ﻑ', 'ﻒ', 'ﻓ', 'ﻔ'],
        'ق' => ['ﻕ', 'ﻖ', 'ﻗ', 'ﻘ'],
        'ك' => ['ﻙ', 'ﻚ', 'ﻛ', 'ﻜ'],
        'ل' => ['ﻝ', 'ﻞ', 'ﻟ', 'ﻠ'],
        'م' => ['ﻡ', 'ﻢ', 'ﻣ', 'ﻤ'],
        'ن' => ['ﻥ', 'ﻦ', 'ﻧ', 'ﻨ'],
        'ه' => ['ﻩ', 'ﻪ', 'ﻫ', 'ﻬ'],
        'و' => ['ﻭ', 'ﻮ', '-', '-'],
        'ى' => ['ﻯ', 'ﻰ', 'ﯨ', 'ﯩ'],
        'ي' => ['ﻱ', 'ﻲ', 'ﻳ', 'ﻴ'],
        'ٱ' => ['ﭐ', 'ﭑ', '-', '-'],
        'ٷ' => ['ﯝ', '-', '-', '-'],
        'ٹ' => ['ﭦ', 'ﭧ', 'ﭨ', 'ﭩ'],
        'ٺ' => ['ﭞ', 'ﭟ', 'ﭠ', 'ﭡ'],
        'ٻ' => ['ﭒ', 'ﭓ', 'ﭔ', 'ﭕ'],
        'پ' => ['ﭖ', 'ﭗ', 'ﭘ', 'ﭙ'],
        'ٿ' => ['ﭢ', 'ﭣ', 'ﭤ', 'ﭥ'],
        'ڀ' => ['ﭚ', 'ﭛ', 'ﭜ', 'ﭝ'],
        'ڃ' => ['ﭶ', 'ﭷ', 'ﭸ', 'ﭹ'],
        'ڄ' => ['ﭲ', 'ﭳ', 'ﭴ', 'ﭵ'],
        'چ' => ['ﭺ', 'ﭻ', 'ﭼ', 'ﭽ'],
        'ڇ' => ['ﭾ', 'ﭿ', 'ﮀ', 'ﮁ'],
        'ڈ' => ['ﮈ', 'ﮉ', '-', '-'],
        'ڌ' => ['ﮄ', 'ﮅ', '-', '-'],
        'ڍ' => ['ﮂ', 'ﮃ', '-', '-'],
        'ڎ' => ['ﮆ', 'ﮇ', '-', '-'],
        'ڑ' => ['ﮌ', 'ﮍ', '-', '-'],
        'ژ' => ['ﮊ', 'ﮋ', '-', '-'],
        'ڤ' => ['ﭪ', 'ﭫ', 'ﭬ', 'ﭭ'],
        'ڦ' => ['ﭮ', 'ﭯ', 'ﭰ', 'ﭱ'],
        'ک' => ['ﮎ', 'ﮏ', 'ﮐ', 'ﮑ'],
        'ڭ' => ['ﯓ', 'ﯔ', 'ﯕ', 'ﯖ'],
        'گ' => ['ﮒ', 'ﮓ', 'ﮔ', 'ﮕ'],
        'ڱ' => ['ﮚ', 'ﮛ', 'ﮜ', 'ﮝ'],
        'ڳ' => ['ﮖ', 'ﮗ', 'ﮘ', 'ﮙ'],
        'ں' => ['ﮞ', 'ﮟ', '-', '-'],
        'ڻ' => ['ﮠ', 'ﮡ', 'ﮢ', 'ﮣ'],
        'ھ' => ['ﮪ', 'ﮫ', 'ﮬ', 'ﮭ'],
        'ۀ' => ['ﮤ', 'ﮥ', '-', '-'],
        'ہ' => ['ﮦ', 'ﮧ', 'ﮨ', 'ﮩ'],
        'ۅ' => ['ﯠ', 'ﯡ', '-', '-'],
        'ۆ' => ['ﯙ', 'ﯚ', '-', '-'],
        'ۇ' => ['ﯗ', 'ﯘ', '-', '-'],
        'ۈ' => ['ﯛ', 'ﯜ', '-', '-'],
        'ۉ' => ['ﯢ', 'ﯣ', '-', '-'],
        'ۋ' => ['ﯞ', 'ﯟ', '-', '-'],
        'ی' => ['ﯼ', 'ﯽ', 'ﯾ', 'ﯿ'],
        'ې' => ['ﯤ', 'ﯥ', 'ﯦ', 'ﯧ'],
        'ے' => ['ﮮ', 'ﮯ', '-', '-'],
        'ۓ' => ['ﮰ', 'ﮱ', '-', '-'],
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::{reorder, shape};

    #[test]
    fn rtl_instructions_keep_line_order_and_product_names() {
        let text = "שלום MCP 5\n\nبب AMI\n";
        assert_eq!(reorder(&shape(text)), "MCP 5 םולש\n\nAMI ﺐﺑ\n");
    }

    #[test]
    fn mirrors_only_rtl_delimiters_around_device_names() {
        assert_eq!(
            reorder("אב (NVIDIA CUDA או AMD ROCm)"),
            "(AMD ROCm וא NVIDIA CUDA) בא"
        );
        assert_eq!(reorder("אב «גד» [6.3GB]"), "[6.3GB] «דג» בא");
        assert_eq!(reorder("אב GPU (CUDA) driver"), "GPU (CUDA) driver בא");
    }
}
