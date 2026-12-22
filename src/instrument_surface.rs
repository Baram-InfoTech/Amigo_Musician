//! 인스트루먼트와 뮤지션이 공유하는 현재 연주면 정보. 사진이나 음원은 보내지 않는다.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Surface {
    Keys,
    Drums(Vec<u8>),
    Strings,
    Wind,
    Keypad,
    Gallery,
}

impl Surface {
    pub fn parse(frame: &str) -> Option<Self> {
        let mut fields = frame.split_ascii_whitespace();
        if fields.next()? != "SURFACE" {
            return None;
        }
        let surface = match fields.next()? {
            "none" => Self::Gallery,
            "keypad" => Self::Keypad,
            "keys" => Self::Keys,
            "strings" => Self::Strings,
            "wind" => Self::Wind,
            "drums" => {
                // 음 번호 순서가 패드의 기본 배정 순서다. 128음 모두 보내도 512바이트 미만이다.
                let mut keys = vec![];
                for field in fields.by_ref() {
                    let key = field.parse::<u8>().ok()?;
                    if key >= 128 || keys.last().is_some_and(|&prev| prev >= key) {
                        return None;
                    }
                    keys.push(key);
                }
                Self::Drums(keys)
            }
            _ => return None,
        };
        fields.next().is_none().then_some(surface)
    }
}

/// 폰은 식별 번호와 값만 보낸다. 실행할 기능이나 매크로는 PC에서만 지정한다.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PadInput {
    pub number: u8,
    pub kind: PadKind,
    pub value: f32,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub enum PadKind {
    Press,
    Toggle,
    Fader,
}
impl PadInput {
    pub fn parse(line: &str) -> Option<Self> {
        let mut fields = line.split_ascii_whitespace();
        if fields.next()? != "KEYPAD" {
            return None;
        }
        let number = fields.next()?.parse().ok()?;
        let kind = match fields.next()? {
            "press" => PadKind::Press,
            "toggle" => PadKind::Toggle,
            "fader" => PadKind::Fader,
            _ => return None,
        };
        let value = fields.next()?.parse::<f32>().ok()?;
        if fields.next().is_some()
            || !(1..=128).contains(&number)
            || !(0.0..=1.0).contains(&value)
            || (kind != PadKind::Fader && value != 0. && value != 1.)
        {
            return None;
        }
        Some(Self {
            number,
            kind,
            value,
        })
    }
}

/// 폰은 화면을 그릴 때 받은 배치 번호와 행·열만 돌려준다.
/// '-'는 장면 전체 또는 채널 전체를 의미하고, 두 축이 모두 '-'면 전체 정지다.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LivePress {
    pub revision: u32,
    pub scene: Option<usize>,
    pub track: Option<usize>,
    pub volume: Option<u8>,
}

impl LivePress {
    pub fn parse(frame: &str) -> Option<Self> {
        fn index(s: &str) -> Option<Option<usize>> {
            if s == "-" {
                Some(None)
            } else {
                Some(Some(s.parse::<u16>().ok()?.into()))
            }
        }
        let mut it = frame.split_ascii_whitespace();
        if it.next()? != "LIVE" {
            return None;
        }
        let revision = it.next()?.parse().ok()?;
        let action = it.next()?;
        let track = index(it.next()?)?;
        let (scene, volume) = if action == "GAIN" {
            track?;
            let value = it.next()?.parse::<u8>().ok()?;
            if value > 100 {
                return None;
            }
            (None, Some(value))
        } else {
            (index(action)?, None)
        };
        let press = Self {
            revision,
            scene,
            track,
            volume,
        };
        it.next().is_none().then_some(press)
    }
}
