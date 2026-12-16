//! AMIGO_PROFILE=1일 때만 GPU 완료를 기다린다. 일반 재생 경로에는 동기화 지점을 두지 않는다.
use eframe::{egui, egui_glow, glow::HasContext};
use std::{
    sync::{Arc, Mutex, OnceLock},
    time::Instant,
};

#[derive(Default)]
struct Samples {
    ui: Vec<f64>,
    end: Vec<f64>,
}

fn median(v: &mut Vec<f64>) -> f64 {
    v.sort_unstable_by(f64::total_cmp);
    let m = v[v.len() / 2];
    v.clear();
    m
}

pub struct FrameTimer(egui::Context, Instant, &'static str);
impl FrameTimer {
    pub fn start(ui: &egui::Ui, label: &'static str) -> Option<Self> {
        static PROFILE: OnceLock<bool> = OnceLock::new();
        PROFILE
            .get_or_init(|| std::env::var("AMIGO_PROFILE").as_deref() == Ok("1"))
            .then(|| Self(ui.ctx().clone(), Instant::now(), label))
    }
}
impl Drop for FrameTimer {
    fn drop(&mut self) {
        let Self(ctx, start, label) = self;
        let (start, label) = (*start, *label);
        let elapsed = start.elapsed().as_secs_f64() * 1000.;
        ctx.request_repaint();
        ctx.debug_painter().add(egui::PaintCallback{
            rect:ctx.content_rect(),
            callback:Arc::new(egui_glow::CallbackFn::new(move |_,painter|{
                let gl=painter.gl();
                static SAMPLES:OnceLock<Mutex<Samples>>=OnceLock::new();
                // SAFETY: eframe이 현재 스레드에 연결한 컨텍스트의 paint 콜백이다.
                unsafe{gl.finish()};
                let total=start.elapsed().as_secs_f64()*1000.;
                let mut data=SAMPLES.get_or_init(||{
                    eprintln!("AMIGO_PROFILE renderer={}",unsafe{gl.get_parameter_string(eframe::glow::RENDERER)});
                    Mutex::default()
                }).lock().unwrap();
                data.ui.push(elapsed);data.end.push(total);
                if data.ui.len()==60 {
                    data.end.sort_unstable_by(f64::total_cmp);
                    let p95=data.end[56];
                    eprintln!("AMIGO_PROFILE view={label} n=60 ui_ms={:.3} through_gpu_ms={:.3} p95_ms={p95:.3}",median(&mut data.ui),median(&mut data.end));
                }
            }))
        });
    }
}

// 좌표·색만 전송하고 사각형의 모서리, 그라데이션과 파형 잔광을 GPU에서 계산한다.
// GL 자원은 eframe의 생성·페인트·종료 콜백에서만 사용한다.
use eframe::{
    egui::{Color32, Painter, Rect},
    glow as gl,
};
use std::cell::RefCell;

thread_local! {
    static PIPE: RefCell<Option<Pipeline>>=const{RefCell::new(None)};
}
struct Pipeline {
    program: gl::Program,
    vao: gl::VertexArray,
    vbo: gl::Buffer,
}

pub fn init(cc: &eframe::CreationContext<'_>) {
    if std::env::var("AMIGO_GRAPHICS").as_deref() == Ok("classic") {
        return;
    }
    let Some(gl) = &cc.gl else {
        return;
    };
    let version = gl.version();
    if version.is_embedded || (version.major, version.minor) < (3, 3) {
        return;
    }
    match Pipeline::new(gl) {
        Ok(pipeline) => PIPE.with(|p| p.replace(Some(pipeline))),
        Err(e) => {
            eprintln!("Amigo GL fallback: {e}");
            None
        }
    };
}
pub fn shutdown(gl: Option<&gl::Context>) {
    if let Some(gl) = gl
        && let Some(p) = PIPE.with(|p| p.take())
    {
        unsafe {
            gl.delete_buffer(p.vbo);
            gl.delete_vertex_array(p.vao);
            gl.delete_program(p.program);
        }
    }
}

impl Pipeline {
    fn new(gl: &gl::Context) -> Result<Self, String> {
        unsafe {
            let program = gl.create_program()?;
            for (stage, src) in [
                (gl::VERTEX_SHADER, include_str!("shaders/batch.vert")),
                (gl::FRAGMENT_SHADER, include_str!("shaders/batch.frag")),
            ] {
                let shader = gl.create_shader(stage)?;
                gl.shader_source(shader, src);
                gl.compile_shader(shader);
                if !gl.get_shader_compile_status(shader) {
                    let log = gl.get_shader_info_log(shader);
                    gl.delete_shader(shader);
                    gl.delete_program(program);
                    return Err(log);
                }
                gl.attach_shader(program, shader);
                gl.delete_shader(shader);
            }
            gl.link_program(program);
            if !gl.get_program_link_status(program) {
                let log = gl.get_program_info_log(program);
                gl.delete_program(program);
                return Err(log);
            }
            let vao = gl.create_vertex_array()?;
            let vbo = gl.create_buffer()?;
            gl.bind_vertex_array(Some(vao));
            gl.bind_buffer(gl::ARRAY_BUFFER, Some(vbo));
            for i in 0..4 {
                gl.enable_vertex_attrib_array(i);
                gl.vertex_attrib_pointer_f32(i, 4, gl::FLOAT, false, 64, i as i32 * 16);
                gl.vertex_attrib_divisor(i, 1);
            }
            gl.bind_vertex_array(None);
            gl.bind_buffer(gl::ARRAY_BUFFER, None);
            Ok(Self { program, vao, vbo })
        }
    }
    fn paint(&self, gl: &gl::Context, viewport: Rect, items: &[[f32; 16]]) {
        unsafe {
            gl.use_program(Some(self.program));
            gl.bind_vertex_array(Some(self.vao));
            gl.bind_buffer(gl::ARRAY_BUFFER, Some(self.vbo));
            gl.buffer_data_u8_slice(
                gl::ARRAY_BUFFER,
                bytemuck::cast_slice(items),
                gl::STREAM_DRAW,
            );
            gl.uniform_4_f32(
                gl.get_uniform_location(self.program, "view").as_ref(),
                viewport.left(),
                viewport.top(),
                viewport.width(),
                viewport.height(),
            );
            gl.draw_arrays_instanced(gl::TRIANGLE_STRIP, 0, 4, items.len() as i32);
            gl.bind_vertex_array(None);
            gl.bind_buffer(gl::ARRAY_BUFFER, None);
            gl.use_program(None);
        }
    }
}
pub struct Batch {
    viewport: Rect,
    items: Vec<[f32; 16]>,
}
impl Batch {
    pub fn new(p: &Painter, viewport: Rect) -> Option<Self> {
        // 스크롤 영역 전체를 넘기면 GL이 화면 밖의 뷰포트를 잘라 음표와 글자가 어긋난다.
        let viewport = viewport
            .intersect(p.clip_rect())
            .intersect(p.ctx().content_rect());
        (viewport.is_positive() && p.opacity() == 1. && PIPE.with(|v| v.borrow().is_some())).then(
            || Self {
                viewport,
                items: Vec::new(),
            },
        )
    }
    pub fn rect(&mut self, r: Rect, radius: f32, ink: Color32) {
        self.add(r, ink, ink, [radius, 0., 0., 0.]);
    }
    pub fn add(&mut self, r: Rect, a: Color32, b: Color32, shape: [f32; 4]) {
        if !r.is_positive() || !r.intersects(self.viewport) {
            return;
        }
        let mut item = [0.; 16];
        item[..4].copy_from_slice(&[r.left(), r.top(), r.width(), r.height()]);
        item[4..8].copy_from_slice(&a.to_array().map(|n| n as f32 / 255.));
        item[8..12].copy_from_slice(&b.to_array().map(|n| n as f32 / 255.));
        item[12..].copy_from_slice(&shape);
        self.items.push(item);
    }
    pub fn shape(self) -> egui::Shape {
        if self.items.is_empty() {
            return egui::Shape::Noop;
        }
        let rect = self.viewport;
        egui::Shape::Callback(egui::PaintCallback {
            rect,
            callback: Arc::new(egui_glow::CallbackFn::new(move |_, painter| {
                PIPE.with_borrow(|pipe| {
                    if let Some(pipe) = pipe {
                        pipe.paint(painter.gl(), rect, &self.items);
                    }
                });
            })),
        })
    }
}
