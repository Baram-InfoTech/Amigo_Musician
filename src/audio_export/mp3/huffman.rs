//! 두 계수씩 묶는 영역과 끝의 0/±1 네 계수 영역을 분리한다.
//! 동일한 코드북에서 비용과 실제 비트열을 계산해 프레임 경계를 넘지 않게 한다.
use super::{Bits, Block, LONG, tables::*};

#[derive(Clone, Copy)]
struct Book {
    id: usize,
    side: usize,
    extra: usize,
    codes: &'static [u32],
}

impl Book {
    fn get(id: usize) -> Self {
        let (side, extra, codes) = book(id);
        Self {
            id,
            side,
            extra,
            codes,
        }
    }
    #[inline]
    fn pair(self, x: u16, y: u16) -> u32 {
        self.codes[x.min(15) as usize * self.side + y.min(15) as usize]
    }
}

fn cheapest(values: &[u16]) -> (usize, usize) {
    let max = values.iter().copied().max().unwrap_or(0) as usize;
    let books: &[usize] = match max {
        0 => return (0, 0),
        1 => &[1, 2, 3],
        2 => &[2, 3, 5, 6],
        3 => &[5, 6, 7, 8, 9],
        4..=5 => &[7, 8, 9, 10, 11, 12],
        6..=7 => &[10, 11, 12, 13, 15],
        8..=15 => &[13, 15, 16, 24],
        _ => &[16, 24],
    };
    let signs = values.iter().filter(|&&v| v != 0).count();
    let escaped = values.iter().filter(|&&v| v >= 15).count();
    books
        .iter()
        .map(|&id| {
            let mut book = Book::get(id);
            while max >= 15 + (1 << book.extra) {
                book = Book::get(book.id + 1);
            }
            let mut bits = signs + book.extra * escaped;
            for pair in values.as_chunks::<2>().0 {
                bits += (book.pair(pair[0], pair[1]) >> 16) as usize;
            }
            (bits, book.id)
        })
        .min()
        .unwrap()
}

fn quad(q: &[u16]) -> usize {
    (8 * q[0] + 4 * q[1] + 2 * q[2] + q[3]) as usize
}

pub(super) struct Plan {
    pub bits: usize,
    books: [usize; 3],
    ends: [usize; 3],
    counts: [usize; 2],
    tail: usize,
    count_b: bool,
}

impl Plan {
    pub fn measure(q: &[u16; 576], block: Block) -> Self {
        let tail = q.iter().rposition(|&v| v != 0).map_or(0, |i| (i + 2) & !1);
        let mut big = tail;
        let (mut a, mut b) = (0, 0);
        while big >= 4 && q[big - 4..big].iter().all(|&v| v < 2) {
            big -= 4;
            let index = quad(&q[big..big + 4]);
            a += (QUADS[index] >> 16) as usize + index.count_ones() as usize;
            b += 4 + index.count_ones() as usize;
        }
        let bands = LONG.partition_point(|&v| v < big);
        // 저역에 큰 값이 몰리는 선율과 넓게 퍼진 타격음은 서로 다른 분할이 유리하다.
        let split = |first: usize, second: usize| {
            let ends = if block == Block::Long {
                [LONG[first].min(big), LONG[first + second].min(big), big]
            } else {
                [36.min(big), big, big]
            };
            let mut bits = a.min(b);
            let mut start = 0;
            let books = ends.map(|end| {
                let (n, id) = cheapest(&q[start..end]);
                bits += n;
                start = end;
                id
            });
            Self {
                bits,
                books,
                ends,
                counts: [first - 1, second - 1],
                tail,
                count_b: b < a,
            }
        };
        let first = (bands / 3).clamp(1, 8);
        let second = (bands.saturating_sub(first) / 2).clamp(1, 8);
        let mut best = split(first, second);
        if block == Block::Long && big > 24 {
            for (x, y) in [
                (first.div_ceil(2), second),
                (first + 2, second + 1),
                (first + 4, second + 1),
            ] {
                let trial = split(x, y.min(8));
                if trial.bits < best.bits {
                    best = trial;
                }
            }
        }
        best
    }

    pub fn side(&self, bits: &mut Bits, block: Block, gain: usize, len: usize, compress: usize) {
        bits.put(len, 12);
        bits.put(self.ends[2] / 2, 9);
        bits.put(gain, 8);
        bits.put(compress, 4);
        bits.put(usize::from(block != Block::Long), 1);
        if block == Block::Long {
            for book in self.books {
                bits.put(book, 5);
            }
            bits.put(self.counts[0], 4);
            bits.put(self.counts[1], 3);
        } else {
            bits.put(block as usize, 2);
            bits.put(0, 1);
            bits.put(self.books[0], 5);
            bits.put(self.books[1], 5);
            bits.put(0, 9);
        }
        bits.put(0, 2);
        bits.put(self.count_b as usize, 1);
    }

    pub fn write(&self, bits: &mut Bits, q: &[u16; 576], spec: &[f32; 576]) {
        let mut start = 0;
        for (id, end) in self.books.into_iter().zip(self.ends) {
            let book = Book::get(id);
            for i in (start..end).step_by(2) {
                bits.code(book.pair(q[i], q[i + 1]));
                for j in i..i + 2 {
                    if q[j] >= 15 && book.extra > 0 {
                        bits.put(q[j] as usize - 15, book.extra);
                    }
                    if q[j] != 0 {
                        bits.put(usize::from(spec[j] < 0.), 1);
                    }
                }
            }
            start = end;
        }
        for i in (start..self.tail).step_by(4) {
            let index = quad(&q[i..i + 4]);
            if self.count_b {
                bits.put(15 - index, 4);
            } else {
                bits.code(QUADS[index]);
            }
            for j in i..i + 4 {
                if q[j] != 0 {
                    bits.put(usize::from(spec[j] < 0.), 1);
                }
            }
        }
    }
}
