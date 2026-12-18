//! 원본 PCM은 약한 참조만 유지한다. 각 단계에서 실제 극값을 저장해 짧은 피크도 보존한다.
use amm_runtime::{pcm::Pcm, project::Sample};
use eframe::egui;
use std::sync::{Arc, OnceLock, Weak};

type Peak = [f32; 2];
fn merge(a: Peak, b: Peak) -> Peak {
    [a[0].min(b[0]), a[1].max(b[1])]
}
fn peak(x: &[f32]) -> Peak {
    x.iter().fold([0.; 2], |p, &v| merge(p, [v, v]))
}
const BASE: usize = 32;
#[derive(Default)]
struct Pyramid(Vec<Vec<Peak>>);
impl Pyramid {
    fn new(x: &[f32], ch: usize) -> Self {
        let mut levels: Vec<Vec<Peak>> = vec![x.chunks(ch * BASE).map(peak).collect()];
        while levels.last().unwrap().len() > 1 {
            let next = levels
                .last()
                .unwrap()
                .chunks(2)
                .map(|p| merge(p[0], *p.last().unwrap()))
                .collect();
            levels.push(next);
        }
        Self(levels)
    }
    fn range(&self, x: &[f32], ch: usize, a: usize, b: usize) -> Peak {
        let (mut l, mut r) = (a.div_ceil(BASE), b / BASE);
        if l >= r {
            return peak(&x[a * ch..b * ch]);
        }
        let mut out = merge(
            peak(&x[a * ch..l * BASE * ch]),
            peak(&x[r * BASE * ch..b * ch]),
        );
        for level in &self.0 {
            if l >= r {
                break;
            }
            if l % 2 == 1 {
                out = merge(out, level[l]);
                l += 1;
            }
            if r % 2 == 1 {
                r -= 1;
                out = merge(out, level[r]);
            }
            l /= 2;
            r /= 2;
        }
        out
    }
}

#[derive(Clone, Default)]
pub struct Wave {
    source: Weak<Pcm>,
    channels: usize,
    pyramid: Arc<OnceLock<Pyramid>>,
    last: Option<([usize; 3], Arc<[Peak]>)>,
}
impl Wave {
    pub fn matches(&self, s: &Sample) -> bool {
        self.channels == s.channels as usize && self.source.as_ptr() == Arc::as_ptr(&s.pcm)
    }
    pub fn columns(
        &mut self,
        ctx: &egui::Context,
        s: &Sample,
        first: usize,
        len: usize,
        width: usize,
    ) -> Arc<[Peak]> {
        let ch = s.channels as usize;
        let key = [first, len, width];
        if !self.matches(s) {
            self.source = Arc::downgrade(&s.pcm);
            self.channels = ch;
            self.last = None;
            self.pyramid = Default::default();
            let x = s.pcm.clone();
            if x.len() > 262144 {
                let dest = self.pyramid.clone();
                let ctx = ctx.clone();
                let _ = std::thread::Builder::new()
                    .name("wave-peaks".into())
                    .spawn(move || {
                        let _ = dest.set(Pyramid::new(&x, ch));
                        ctx.request_repaint();
                    });
            } else {
                self.pyramid.get_or_init(|| Pyramid::new(&x, ch));
            }
        }
        if let Some((old, data)) = &self.last
            && *old == key
        {
            return data.clone();
        }
        let levels = self.pyramid.get();
        let data: Arc<[Peak]> = (0..width)
            .map(|i| {
                let a = first + i * len / width;
                let b = (first + (i + 1) * len / width).max(a + 1).min(s.frames());
                if let Some(tree) = levels {
                    tree.range(&s.pcm, ch, a, b)
                } else {
                    // 큰 음원의 색인 작성 중에만 기존의 저해상도 미리보기를 쓴다.
                    s.pcm[a * ch..b * ch]
                        .chunks_exact(ch)
                        .step_by(((b - a) / 32).max(1))
                        .fold([0.; 2], |p, x| merge(p, peak(x)))
                }
            })
            .collect();
        if levels.is_some() {
            self.last = Some((key, data.clone()));
        }
        data
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn arbitrary_ranges_match_stereo_extrema() {
        let x: Vec<_> = (0..2514)
            .map(|i| ((i * 547) % 1000) as f32 - 500.)
            .collect();
        let p = Pyramid::new(&x, 2);
        for a in (0..1257).step_by(7) {
            for b in (a + 1..=1257).step_by(13) {
                assert_eq!(p.range(&x, 2, a, b), peak(&x[a * 2..b * 2]));
            }
        }
    }
}
