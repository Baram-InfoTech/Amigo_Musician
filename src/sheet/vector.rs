//! notation이 생성하는 단색 선, 면, 글자 윤곽만 기록한다.
//! 미리보기와 같은 usvg 트리를 쓰므로 악보 기호와 한글 모두 확대해도 선명하다.
use super::{HEIGHT, tiny_skia::PathSegment, usvg};
use anyhow::{Result, bail};
use flate2::{Compression, write::ZlibEncoder};
use pdf_writer::Content;
use std::io::Write;

pub(super) fn encode(tree: &usvg::Tree) -> Result<Vec<u8>> {
    let mut page = Content::new();
    // SVG의 왼쪽 위를 PDF의 왼쪽 위에 맞춘다.
    page.transform([1., 0., 0., -1., 0., HEIGHT]);
    draw(&mut page, tree.root())?;
    let mut stream = ZlibEncoder::new(Vec::new(), Compression::default());
    stream.write_all(&page.finish())?;
    Ok(stream.finish()?)
}

fn draw(page: &mut Content, group: &usvg::Group) -> Result<()> {
    let t = group.transform();
    if !t.is_identity() {
        page.save_state()
            .transform([t.sx, t.ky, t.kx, t.sy, t.tx, t.ty]);
    }
    for node in group.children() {
        match node {
            usvg::Node::Group(g) => draw(page, g)?,
            usvg::Node::Text(t) => draw(page, t.flattened())?,
            usvg::Node::Path(p) if p.is_visible() => draw_path(page, p)?,
            usvg::Node::Path(_) => {}
            usvg::Node::Image(_) => bail!("악보 PDF에서 이미지 노드를 지원하지 않습니다"),
        }
    }
    if !t.is_identity() {
        page.restore_state();
    }
    Ok(())
}

fn rgb(paint: &usvg::Paint) -> Result<[f32; 3]> {
    let usvg::Paint::Color(c) = paint else {
        bail!("악보 PDF는 단색만 지원합니다")
    };
    Ok([c.red, c.green, c.blue].map(|x| f32::from(x) / 255.))
}

fn draw_path(page: &mut Content, path: &usvg::Path) -> Result<()> {
    let (fill, stroke) = (path.fill(), path.stroke());
    if fill.is_none() && stroke.is_none() {
        return Ok(());
    }
    if let Some(f) = fill {
        let [r, g, b] = rgb(f.paint())?;
        page.set_fill_rgb(r, g, b);
    }
    if let Some(s) = stroke {
        let [r, g, b] = rgb(s.paint())?;
        page.set_stroke_rgb(r, g, b).set_line_width(s.width().get());
    }
    let mut start = usvg::tiny_skia_path::Point::from_xy(0., 0.);
    let mut last = start;
    for seg in path.data().segments() {
        last = match seg {
            PathSegment::MoveTo(p) => {
                page.move_to(p.x, p.y);
                start = p;
                p
            }
            PathSegment::LineTo(p) => {
                page.line_to(p.x, p.y);
                p
            }
            PathSegment::QuadTo(c, p) => {
                // PDF의 3차 베지어로 같은 2차 곡선을 정확히 표현한다.
                let control = |edge: f32, center: f32| (edge + 2. * center) / 3.;
                page.cubic_to(
                    control(last.x, c.x),
                    control(last.y, c.y),
                    control(p.x, c.x),
                    control(p.y, c.y),
                    p.x,
                    p.y,
                );
                p
            }
            PathSegment::CubicTo(a, b, p) => {
                page.cubic_to(a.x, a.y, b.x, b.y, p.x, p.y);
                p
            }
            PathSegment::Close => {
                page.close_path();
                start
            }
        };
    }
    match (fill.map(|f| f.rule()), stroke.is_some()) {
        (None, _) => page.stroke(),
        (Some(usvg::FillRule::EvenOdd), true) => page.fill_even_odd_and_stroke(),
        (Some(usvg::FillRule::EvenOdd), false) => page.fill_even_odd(),
        (Some(usvg::FillRule::NonZero), true) => page.fill_nonzero_and_stroke(),
        (Some(usvg::FillRule::NonZero), false) => page.fill_nonzero(),
    };
    Ok(())
}
