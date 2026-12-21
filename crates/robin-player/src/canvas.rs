//! CPU-side atlas construction and a painter-ordered 2D triangle list.
use std::{collections::HashMap, env, fs, path::PathBuf};

use ab_glyph::{Font, FontArc, ScaleFont};
use anyhow::{Context, Result, ensure};
use bytemuck::{Pod, Zeroable};
use image::{GenericImage, Rgba, RgbaImage};
use robin_core::{Exit, Story};

pub const WIDTH: f32 = 1280.0;
pub const HEIGHT: f32 = 720.0;
const SIDE: u32 = 2048;
const EM: f32 = 48.0;
pub type Color = [u8; 4];
pub const WHITE: Color = [255; 4];
/// Rectangle in logical pixels, [left, top, width, height].
pub type Rect = [f32; 4];

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub struct Vertex {
    position: [f32; 2],
    uv: [f32; 2],
    color: Color,
}

#[derive(Clone, Copy)]
struct Glyph {
    src: Rect,
    offset: [f32; 2],
    advance: f32,
}

pub struct Canvas {
    pub vertices: Vec<Vertex>,
    glyphs: HashMap<char, Glyph>,
    scene: Rect,
    solid: Rect,
}

fn system_font() -> Result<FontArc> {
    let path = match env::var_os("ROBIN_FONT") {
        Some(path) => PathBuf::from(path),
        None => [
            r"C:\Windows\Fonts\msyh.ttc",
            r"C:\Windows\Fonts\simhei.ttf",
            "/System/Library/Fonts/PingFang.ttc",
            "/usr/share/fonts/opentype/noto/NotoSansCJK-Regular.ttc",
            "/usr/share/fonts/noto-cjk/NotoSansCJK-Regular.ttc",
            "/usr/share/fonts/truetype/wqy/wqy-zenhei.ttc",
        ]
        .map(PathBuf::from)
        .into_iter()
        .find(|p| p.is_file())
        .context("未找到中文字体，请将 ROBIN_FONT 设为中文字体文件路径")?,
    };
    let bytes = fs::read(&path).with_context(|| format!("无法读取字体 {}", path.display()))?;
    FontArc::try_from_vec(bytes).context("无法解析字体，请检查 ROBIN_FONT")
}

impl Canvas {
    pub fn load(story: &Story, ui: &str) -> Result<(Self, RgbaImage)> {
        let bg =
            image::load_from_memory(include_bytes!("../../../assets/platform.png"))?.into_rgba8();
        let mut atlas = RgbaImage::from_pixel(SIDE, SIDE, Rgba([255, 255, 255, 0]));
        atlas.copy_from(&bg, 0, 0)?;
        let scene = [0., 0., bg.width() as f32, bg.height() as f32];
        // Sampling the center of one opaque white texel lets UI shapes batch with text.
        let solid = [0.5, bg.height() as f32 + 2.5, 0., 0.];
        ensure!(bg.height() + 3 < SIDE, "场景图过高");
        atlas.put_pixel(0, bg.height() + 2, Rgba(WHITE));

        let font = system_font()?;
        let scale = EM * font.height_unscaled() / font.units_per_em().context("缺少字体单位")?;
        let font = font.as_scaled(scale);
        let mut glyphs = HashMap::new();
        let (mut x, mut y, mut row) = (2, bg.height() + 2, 0);
        let mut pack = |text: &str| -> Result<()> {
            for ch in text.chars() {
                if ch == '\n' || glyphs.contains_key(&ch) {
                    continue;
                }
                let g = font.scaled_glyph(ch);
                ensure!(g.id.0 != 0, "字体缺少字符 {ch:?}，请更换 ROBIN_FONT");
                let mut glyph = Glyph {
                    src: [0.; 4],
                    offset: [0.; 2],
                    advance: font.h_advance(g.id),
                };
                if let Some(outline) = font.outline_glyph(g) {
                    let bounds = outline.px_bounds();
                    let (w, h) = (bounds.width() as u32, bounds.height() as u32);
                    if x + w + 1 > SIDE {
                        x = 1;
                        y += row + 2;
                        row = 0;
                    }
                    ensure!(
                        x + w < SIDE && y + h < SIDE,
                        "字形图集已满，请缩短剧本或分章"
                    );
                    outline.draw(|dx, dy, coverage| {
                        atlas.get_pixel_mut(x + dx, y + dy)[3] = (coverage * 255.) as u8;
                    });
                    glyph.src = [x as f32, y as f32, w as f32, h as f32];
                    glyph.offset = [bounds.min.x, bounds.min.y];
                    row = row.max(h);
                    x += w + 2;
                }
                glyphs.insert(ch, glyph);
            }
            Ok(())
        };
        pack(ui)?;
        pack(story.title())?;
        for node in story.nodes() {
            pack(node.speaker.as_deref().unwrap_or_default())?;
            pack(&node.text)?;
            if let Exit::Choices(choices) = &node.then {
                for choice in choices {
                    pack(&choice.label)?;
                }
            }
        }
        Ok((
            Self {
                vertices: Vec::with_capacity(1024),
                glyphs,
                scene,
                solid,
            },
            atlas,
        ))
    }

    pub fn begin(&mut self) {
        self.vertices.clear();
        self.quad([0., 0., WIDTH, HEIGHT], self.scene, WHITE, WHITE);
    }

    fn quad(&mut self, dst: Rect, src: Rect, top: Color, bottom: Color) {
        let [x, y, w, h] = dst;
        let [u, v, du, dv] = src;
        let vertex = |x, y, u, v, color| Vertex {
            position: [2. * x / WIDTH - 1., 1. - 2. * y / HEIGHT],
            uv: [u / SIDE as f32, v / SIDE as f32],
            color,
        };
        let a = vertex(x, y, u, v, top);
        let b = vertex(x + w, y, u + du, v, top);
        let c = vertex(x + w, y + h, u + du, v + dv, bottom);
        let d = vertex(x, y + h, u, v + dv, bottom);
        self.vertices.extend([a, b, c, a, c, d]);
    }

    pub fn gradient(&mut self, rect: Rect, top: Color, bottom: Color) {
        self.quad(rect, self.solid, top, bottom);
    }

    pub fn fill(&mut self, rect: Rect, color: Color) {
        self.gradient(rect, color, color);
    }

    pub fn measure(&self, text: &str, size: f32) -> f32 {
        text.chars().map(|c| self.glyphs[&c].advance).sum::<f32>() * size / EM
    }

    /// Draw from the left end of the baseline.
    pub fn text(&mut self, mut x: f32, y: f32, size: f32, text: &str, color: Color) {
        let scale = size / EM;
        for ch in text.chars() {
            let glyph = self.glyphs[&ch];
            let [_, _, w, h] = glyph.src;
            if w > 0. {
                let [dx, dy] = glyph.offset;
                let dst = [x + dx * scale, y + dy * scale, w * scale, h * scale];
                self.quad(dst, glyph.src, color, color);
            }
            x += glyph.advance * scale;
        }
    }
}
