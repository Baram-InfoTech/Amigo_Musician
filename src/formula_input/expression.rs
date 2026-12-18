//! 외부 실행기 없이 산술식만 해석한다. 위치는 원문의 UTF-8 바이트 기준이다.
//! 미리 구분자나 주석을 지우면 밑줄을 원래 글자에 맞출 수 없으므로 읽으면서 건너뛴다.
use std::ops::Range;

#[derive(Clone, Debug, PartialEq)]
pub struct Error {
    pub span: Range<usize>,
    pub message: &'static str,
}

type Result<T> = std::result::Result<T, Error>;

/// 양 끝의 등호는 계산 결과만 남기라는 입력 지시다. 주석 내부의 등호는 해석하지 않는다.
pub fn value_only(text: &str) -> bool {
    let text = text.trim();
    text.starts_with('=') || text.ends_with('=')
}

pub fn evaluate(text: &str) -> Result<f64> {
    let mut parser = Parser { text, at: 0 };
    parser.at = text.len() - text.trim_start().len();
    if parser.peek() == Some('=') {
        parser.at += 1;
    }
    let value = parser.sum(0)?;
    if parser.rest().trim_end() == "=" {
        return Ok(value);
    }
    if parser.peek().is_some() {
        return Err(parser.error("연산자가 필요합니다"));
    }
    Ok(value)
}

struct Parser<'a> {
    text: &'a str,
    at: usize,
}

fn digit(c: char) -> Option<u32> {
    match c {
        '０'..='９' => Some(c as u32 - '０' as u32),
        '٠'..='٩' => Some(c as u32 - '٠' as u32),
        '۰'..='۹' => Some(c as u32 - '۰' as u32),
        '०'..='९' => Some(c as u32 - '०' as u32),
        _ => c.to_digit(10),
    }
}

impl Parser<'_> {
    fn rest(&self) -> &str {
        &self.text[self.at..]
    }
    fn peek(&self) -> Option<char> {
        self.rest().chars().next()
    }
    fn advance(&mut self, c: char) {
        self.at += c.len_utf8();
    }
    fn error(&self, message: &'static str) -> Error {
        let end = self.at + self.peek().map_or(0, char::len_utf8);
        Error {
            span: self.at..end,
            message,
        }
    }
    fn skip(&mut self) -> Result<()> {
        loop {
            self.at = self.text.len() - self.rest().trim_start().len();
            if let Some(tail) = self.rest().strip_prefix("/*") {
                let end = tail.find("*/").ok_or(Error {
                    span: self.at..self.at + 2,
                    message: "주석을 */로 닫으세요",
                })?;
                self.at += end + 4;
            } else if self.rest().starts_with("//") {
                self.at += self.rest().find(['\r', '\n']).unwrap_or(self.rest().len());
            } else {
                return Ok(());
            }
        }
    }

    fn sum(&mut self, depth: u8) -> Result<f64> {
        if depth >= 64 {
            return Err(self.error("괄호가 너무 깊습니다"));
        }
        let mut value = self.product(depth)?;
        while let Some(op @ ('+' | '-' | '−')) = self.peek() {
            let err = self.error("계산 범위를 넘었습니다");
            self.advance(op);
            let rhs = self.product(depth)?;
            value = if op == '+' { value + rhs } else { value - rhs };
            if !value.is_finite() {
                return Err(err);
            }
        }
        Ok(value)
    }

    fn product(&mut self, depth: u8) -> Result<f64> {
        let mut value = self.factor(depth)?;
        while let Some(op @ ('*' | '/' | '×' | '÷')) = self.peek() {
            let mut err = self.error("계산 범위를 넘었습니다");
            self.advance(op);
            let rhs = self.factor(depth)?;
            if matches!(op, '/' | '÷') {
                if rhs == 0. {
                    err.message = "0으로 나눌 수 없습니다";
                    return Err(err);
                }
                value /= rhs;
            } else {
                value *= rhs;
            }
            if !value.is_finite() {
                return Err(err);
            }
        }
        Ok(value)
    }

    fn factor(&mut self, depth: u8) -> Result<f64> {
        self.skip()?;
        let mut negative = false;
        while let Some(sign @ ('+' | '-' | '−')) = self.peek() {
            negative ^= sign != '+';
            self.advance(sign);
            self.skip()?;
        }
        let v = if self.peek() == Some('(') {
            self.at += 1;
            let v = self.sum(depth + 1)?;
            if self.peek() != Some(')') {
                return Err(self.error("닫는 괄호가 필요합니다"));
            }
            self.at += 1;
            v
        } else {
            self.number()?
        };
        self.skip()?;
        Ok(if negative { -v } else { v })
    }

    fn digits(&mut self, out: &mut String, radix: u32, group: bool) -> usize {
        let start = out.len();
        while let Some(c) = self.peek() {
            if let Some(n) = digit(c)
                .or_else(|| c.to_digit(radix))
                .filter(|&d| d < radix)
            {
                out.push(char::from_digit(n, radix).unwrap());
                self.advance(c);
            } else if group
                && out.len() != start
                && matches!(
                    c,
                    ',' | '，' | '٬' | '_' | '\'' | '’' | ' ' | ' ' | ' ' | ' ' | ' '
                )
            {
                // 구분자는 양쪽이 숫자일 때만 허용한다. 마지막 쉼표나 연속 구분자는 오류다.
                let next = self.rest()[c.len_utf8()..].chars().next();
                if !next.is_some_and(|n| digit(n).is_some() || n.is_digit(radix)) {
                    break;
                }
                self.advance(c);
            } else {
                break;
            }
        }
        out.len() - start
    }

    fn number(&mut self) -> Result<f64> {
        let start = self.at;
        let radix = match self.rest().as_bytes() {
            [b'0', b'b' | b'B', ..] => 2,
            [b'0', b'o' | b'O', ..] => 8,
            [b'0', b'x' | b'X', ..] => 16,
            _ => 10,
        };
        let mut buf = String::new();
        let v = if radix != 10 {
            self.at += 2;
            if self.digits(&mut buf, radix, true) == 0
                || self.peek().is_some_and(|c| c.is_alphanumeric() || c == '.')
            {
                return Err(self.error("진법에 맞는 정수가 필요합니다"));
            }
            buf.chars().fold(0., |n, c| {
                n * radix as f64 + c.to_digit(radix).unwrap() as f64
            })
        } else {
            let mut count = self.digits(&mut buf, 10, true);
            if self.peek() == Some('.') {
                self.at += 1;
                buf.push('.');
                count += self.digits(&mut buf, 10, false);
            }
            if count == 0 {
                return Err(self.error("숫자나 여는 괄호가 필요합니다"));
            }
            if let Some('e' | 'E') = self.peek() {
                self.at += 1;
                buf.push('e');
                if let Some(sign @ ('+' | '-' | '−')) = self.peek() {
                    self.advance(sign);
                    buf.push(if sign == '+' { '+' } else { '-' });
                }
                if self.digits(&mut buf, 10, false) == 0 {
                    return Err(self.error("지수가 필요합니다"));
                }
            }
            buf.parse()
                .map_err(|_| self.error("올바른 수가 아닙니다"))?
        };
        if !v.is_finite() {
            return Err(Error {
                span: start..self.at,
                message: "숫자가 너무 큽니다",
            });
        }
        Ok(v)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn equals_only_at_the_edges() {
        for s in [" = 2 * 3", "2 * 3=  ", "=(0x10 - 4) / 2="] {
            assert!(value_only(s));
            assert_eq!(evaluate(s), Ok(6.));
        }
        assert!(!value_only("3 /* = */ + 3"));
        for s in ["=", "==2", "1=2", "1+=", "7=="] {
            assert!(evaluate(s).is_err());
        }
    }

    #[test]
    fn precedence_comments_and_radices() {
        for (s, n) in [
            ("-2*(.5 + 3) / 2", -3.5),
            ("8 / 2 / 2 + 3 * -4", -10.),
            ("0b101 + 0o17 + 0xFf", 275.),
            ("0X10 /* 길이 */ / 0B10 // 두 박\n + 0O7", 15.),
            ("2.5e-2 × 40 ÷ (+1)", 1.),
            ("−0x2 * -3", 6.),
        ] {
            assert_eq!(evaluate(s), Ok(n), "{s}");
        }
    }

    #[test]
    fn international_grouping_keeps_the_decimal_point() {
        for s in [
            "1,234.5",
            "1_234.5",
            "1 234.5",
            "1’234.5",
            "１，２３４.５",
            "١٬٢٣٤.٥",
            "1 234.5",
            "1 234.5",
        ] {
            assert_eq!(evaluate(s), Ok(1234.5), "{s}");
        }
        assert_eq!(evaluate("12,34,567"), Ok(1234567.));
    }

    #[test]
    fn reports_original_byte_positions_and_rejects_nonfinite_results() {
        for (s, bad) in [
            ("１ /* 예 */ + * 2", "*"),
            ("0b102", "2"),
            ("4 / (5-5)", "/"),
            ("1.2.3", "."),
            ("1/*", "/*"),
            ("2 + ", ""),
            ("3 + 틀림", "틀"),
        ] {
            let err = evaluate(s).unwrap_err();
            assert_eq!(&s[err.span], bad, "{s}");
        }
        for s in [
            "",
            "0x",
            "NaN",
            "1,,2",
            "2,",
            "()",
            "1e-",
            "1e999",
            "1e308*10",
            "2 (3)",
            "2 /*hi*/ 3",
            &"(".repeat(10000),
        ] {
            assert!(evaluate(s).is_err(), "{s}");
        }
    }
}
