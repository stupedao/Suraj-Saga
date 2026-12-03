use std::collections::HashMap;

use ab_glyph::{Font, FontVec, PxScale, ScaleFont};
use bytemuck::{Pod, Zeroable};
use glow::HasContext;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum FontFace {
    Serif,
    Sans,
}

#[derive(Clone, Copy, Debug)]
struct GlyphMetrics {
    uv_min: [f32; 2],
    uv_max: [f32; 2],
    size: [f32; 2],
    offset: [f32; 2],
    advance: f32,
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Pod, Zeroable)]
pub struct UiVertex {
    pub pos: [f32; 2],
    pub uv: [f32; 2],
    pub color: [f32; 4],
    pub mode: f32,
}

pub struct UiSystem {
    pub font_tex: glow::Texture,
    vao: glow::VertexArray,
    vbo: glow::Buffer,
    serif_base_px: f32,
    sans_base_px: f32,
    serif_line_h: f32,
    sans_line_h: f32,
    glyphs: HashMap<(FontFace, char), GlyphMetrics>,
    vertices: Vec<UiVertex>,
}

impl UiSystem {
    pub fn new(gl: &glow::Context) -> Result<Self, String> {
        let serif_bytes = load_font_bytes(&[
            "/usr/share/fonts/TTF/DejaVuSerif-Bold.ttf",
            "/usr/share/fonts/TTF/DejaVuSans-Bold.ttf",
            "/usr/share/fonts/Adwaita/AdwaitaSans-Regular.ttf",
        ])?;
        let sans_bytes = load_font_bytes(&[
            "/usr/share/fonts/TTF/DejaVuSans.ttf",
            "/usr/share/fonts/TTF/DejaVuSans-Bold.ttf",
            "/usr/share/fonts/Adwaita/AdwaitaSans-Regular.ttf",
        ])?;

        let serif_font = FontVec::try_from_vec(serif_bytes)
            .map_err(|e| format!("Failed to parse serif TTF: {e}"))?;
        let sans_font = FontVec::try_from_vec(sans_bytes)
            .map_err(|e| format!("Failed to parse sans TTF: {e}"))?;

        let atlas_w = 1024usize;
        let atlas_h = 1024usize;
        let mut atlas = vec![0u8; atlas_w * atlas_h];
        let mut glyphs = HashMap::new();

        let serif_base_px = 46.0;
        let sans_base_px = 30.0;

        let mut cursor_x = 2usize;
        let mut cursor_y = 2usize;
        let mut row_h = 0usize;

        let chars: Vec<char> = (32u8..=126u8)
            .map(|c| c as char)
            .chain(['—', '–', '’', '‘', '“', '”', '…', '•', '★', '⚔'])
            .collect();

        for (face, font, px) in [
            (FontFace::Serif, &serif_font, serif_base_px),
            (FontFace::Sans, &sans_font, sans_base_px),
        ] {
            let scaled = font.as_scaled(PxScale::from(px));
            let ascent = scaled.ascent();

            for &ch in &chars {
                let gid = scaled.glyph_id(ch);
                let advance = scaled.h_advance(gid);
                let glyph = gid.with_scale_and_position(px, ab_glyph::point(0.0, ascent));

                if let Some(outlined) = font.outline_glyph(glyph) {
                    let bounds = outlined.px_bounds();
                    let gw = (bounds.max.x - bounds.min.x).ceil().max(0.0) as usize;
                    let gh = (bounds.max.y - bounds.min.y).ceil().max(0.0) as usize;

                    if cursor_x + gw + 3 >= atlas_w {
                        cursor_x = 2;
                        cursor_y += row_h + 3;
                        row_h = 0;
                    }
                    if cursor_y + gh + 3 >= atlas_h {
                        continue;
                    }

                    outlined.draw(|gx, gy, cov| {
                        let px_x = cursor_x + gx as usize;
                        let px_y = cursor_y + gy as usize;
                        if px_x < atlas_w && px_y < atlas_h {
                            atlas[px_y * atlas_w + px_x] = (cov.clamp(0.0, 1.0) * 255.0) as u8;
                        }
                    });

                    let u0 = cursor_x as f32 / atlas_w as f32;
                    let v0 = cursor_y as f32 / atlas_h as f32;
                    let u1 = (cursor_x + gw) as f32 / atlas_w as f32;
                    let v1 = (cursor_y + gh) as f32 / atlas_h as f32;

                    glyphs.insert(
                        (face, ch),
                        GlyphMetrics {
                            uv_min: [u0, v0],
                            uv_max: [u1, v1],
                            size: [gw as f32, gh as f32],
                            offset: [bounds.min.x, bounds.min.y],
                            advance,
                        },
                    );

                    cursor_x += gw + 3;
                    row_h = row_h.max(gh);
                } else {
                    glyphs.insert(
                        (face, ch),
                        GlyphMetrics {
                            uv_min: [0.0, 0.0],
                            uv_max: [0.0, 0.0],
                            size: [0.0, 0.0],
                            offset: [0.0, 0.0],
                            advance,
                        },
                    );
                }
            }
        }

        let serif_line_h = serif_font.as_scaled(PxScale::from(serif_base_px)).height();
        let sans_line_h = sans_font.as_scaled(PxScale::from(sans_base_px)).height();

        unsafe {
            let font_tex = gl.create_texture().map_err(|e| format!("font_tex: {e}"))?;
            gl.bind_texture(glow::TEXTURE_2D, Some(font_tex));
            gl.pixel_store_i32(glow::UNPACK_ALIGNMENT, 1);
            gl.tex_image_2d(
                glow::TEXTURE_2D,
                0,
                glow::R8 as i32,
                atlas_w as i32,
                atlas_h as i32,
                0,
                glow::RED,
                glow::UNSIGNED_BYTE,
                glow::PixelUnpackData::Slice(Some(&atlas)),
            );
            gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_MIN_FILTER, glow::LINEAR as i32);
            gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_MAG_FILTER, glow::LINEAR as i32);
            gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_WRAP_S, glow::CLAMP_TO_EDGE as i32);
            gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_WRAP_T, glow::CLAMP_TO_EDGE as i32);

            let vao = gl.create_vertex_array().map_err(|e| format!("ui vao: {e}"))?;
            let vbo = gl.create_buffer().map_err(|e| format!("ui vbo: {e}"))?;
            gl.bind_vertex_array(Some(vao));
            gl.bind_buffer(glow::ARRAY_BUFFER, Some(vbo));
            let stride = std::mem::size_of::<UiVertex>() as i32;
            gl.enable_vertex_attrib_array(0);
            gl.vertex_attrib_pointer_f32(0, 2, glow::FLOAT, false, stride, 0);
            gl.enable_vertex_attrib_array(1);
            gl.vertex_attrib_pointer_f32(1, 2, glow::FLOAT, false, stride, 8);
            gl.enable_vertex_attrib_array(2);
            gl.vertex_attrib_pointer_f32(2, 4, glow::FLOAT, false, stride, 16);
            gl.enable_vertex_attrib_array(3);
            gl.vertex_attrib_pointer_f32(3, 1, glow::FLOAT, false, stride, 32);
            gl.bind_vertex_array(None);

            Ok(Self {
                font_tex,
                vao,
                vbo,
                serif_base_px,
                sans_base_px,
                serif_line_h,
                sans_line_h,
                glyphs,
                vertices: Vec::with_capacity(4096),
            })
        }
    }

    pub fn begin_frame(&mut self) {
        self.vertices.clear();
    }

    pub fn fill_rect(&mut self, x: f32, y: f32, w: f32, h: f32, color: [f32; 4]) {
        self.push_quad(x, y, w, h, [0.0, 0.0], [1.0, 1.0], color, 0.0);
    }

    pub fn stroke_rect(&mut self, x: f32, y: f32, w: f32, h: f32, t: f32, color: [f32; 4]) {
        self.fill_rect(x, y, w, t, color);
        self.fill_rect(x, y + h - t, w, t, color);
        self.fill_rect(x, y, t, h, color);
        self.fill_rect(x + w - t, y, t, h, color);
    }

    pub fn panel_vinland(
        &mut self,
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        bg: [f32; 4],
        border: [f32; 4],
    ) {
        // Subtle drop shadow
        self.fill_rect(x + 4.0, y + 5.0, w, h, [0.02, 0.02, 0.03, bg[3] * 0.55]);
        self.fill_rect(x, y, w, h, bg);
        self.stroke_rect(x, y, w, h, 2.0, border);
        self.stroke_rect(
            x + 5.0,
            y + 5.0,
            (w - 10.0).max(0.0),
            (h - 10.0).max(0.0),
            1.0,
            [border[0], border[1], border[2], border[3] * 0.45],
        );
    }

    pub fn progress_bar(
        &mut self,
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        ratio: f32,
        fill: [f32; 4],
        bg: [f32; 4],
        border: [f32; 4],
    ) {
        let r = ratio.clamp(0.0, 1.0);
        self.fill_rect(x, y, w, h, bg);
        if r > 0.001 {
            self.fill_rect(x + 2.0, y + 2.0, (w - 4.0) * r, (h - 4.0).max(1.0), fill);
        }
        self.stroke_rect(x, y, w, h, 1.5, border);
    }

    pub fn portrait_badge(&mut self, x: f32, y: f32, size: f32, color: [f32; 4]) {
        self.push_quad(x, y, size, size, [0.0, 0.0], [1.0, 1.0], color, 2.0);
    }

    pub fn measure_text(&self, face: FontFace, text: &str, size_px: f32) -> (f32, f32) {
        let scale = match face {
            FontFace::Serif => size_px / self.serif_base_px,
            FontFace::Sans => size_px / self.sans_base_px,
        };
        let line_h = match face {
            FontFace::Serif => self.serif_line_h * scale,
            FontFace::Sans => self.sans_line_h * scale,
        };
        let mut w = 0.0_f32;
        for ch in text.chars() {
            let gm = self
                .glyphs
                .get(&(face, ch))
                .or_else(|| self.glyphs.get(&(face, '?')))
                .or_else(|| self.glyphs.get(&(face, ' ')));
            if let Some(m) = gm {
                w += m.advance * scale;
            }
        }
        (w, line_h)
    }

    pub fn text(
        &mut self,
        face: FontFace,
        text: &str,
        x: f32,
        y: f32,
        size_px: f32,
        color: [f32; 4],
    ) {
        let shadow_alpha = color[3] * 0.78;
        self.draw_text_raw(face, text, x + 1.5, y + 1.5, size_px, [0.03, 0.03, 0.05, shadow_alpha]);
        self.draw_text_raw(face, text, x, y, size_px, color);
    }

    pub fn text_centered(
        &mut self,
        face: FontFace,
        text: &str,
        cx: f32,
        y: f32,
        size_px: f32,
        color: [f32; 4],
    ) {
        let (w, _) = self.measure_text(face, text, size_px);
        self.text(face, text, cx - w * 0.5, y, size_px, color);
    }

    pub fn text_wrapped(
        &mut self,
        face: FontFace,
        text: &str,
        x: f32,
        y: f32,
        max_w: f32,
        size_px: f32,
        line_spacing: f32,
        color: [f32; 4],
    ) -> f32 {
        let mut cy = y;
        for paragraph in text.split('\n') {
            let mut line = String::new();
            for word in paragraph.split_whitespace() {
                let candidate = if line.is_empty() {
                    word.to_string()
                } else {
                    format!("{line} {word}")
                };
                let (w, _) = self.measure_text(face, &candidate, size_px);
                if w > max_w && !line.is_empty() {
                    self.text(face, &line, x, cy, size_px, color);
                    cy += size_px * line_spacing;
                    line = word.to_string();
                } else {
                    line = candidate;
                }
            }
            if !line.is_empty() {
                self.text(face, &line, x, cy, size_px, color);
                cy += size_px * line_spacing;
            }
        }
        cy
    }

    fn draw_text_raw(
        &mut self,
        face: FontFace,
        text: &str,
        x: f32,
        y: f32,
        size_px: f32,
        color: [f32; 4],
    ) {
        let scale = match face {
            FontFace::Serif => size_px / self.serif_base_px,
            FontFace::Sans => size_px / self.sans_base_px,
        };
        let mut pen_x = x;
        for ch in text.chars() {
            let gm = self
                .glyphs
                .get(&(face, ch))
                .or_else(|| self.glyphs.get(&(face, '?')))
                .or_else(|| self.glyphs.get(&(face, ' ')));
            if let Some(m) = gm.copied() {
                if m.size[0] > 0.0 && m.size[1] > 0.0 {
                    let gx = pen_x + m.offset[0] * scale;
                    let gy = y + m.offset[1] * scale;
                    let gw = m.size[0] * scale;
                    let gh = m.size[1] * scale;
                    self.push_quad(gx, gy, gw, gh, m.uv_min, m.uv_max, color, 1.0);
                }
                pen_x += m.advance * scale;
            }
        }
    }

    fn push_quad(
        &mut self,
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        uv0: [f32; 2],
        uv1: [f32; 2],
        color: [f32; 4],
        mode: f32,
    ) {
        let v0 = UiVertex { pos: [x, y], uv: [uv0[0], uv0[1]], color, mode };
        let v1 = UiVertex { pos: [x + w, y], uv: [uv1[0], uv0[1]], color, mode };
        let v2 = UiVertex { pos: [x + w, y + h], uv: [uv1[0], uv1[1]], color, mode };
        let v3 = UiVertex { pos: [x, y + h], uv: [uv0[0], uv1[1]], color, mode };
        self.vertices.extend_from_slice(&[v0, v1, v2, v0, v2, v3]);
    }

    pub unsafe fn flush(&self, gl: &glow::Context, ui_prog: glow::Program, screen_w: f32, screen_h: f32) {
        if self.vertices.is_empty() {
            return;
        }
        gl.enable(glow::BLEND);
        gl.blend_func(glow::SRC_ALPHA, glow::ONE_MINUS_SRC_ALPHA);
        gl.disable(glow::DEPTH_TEST);
        gl.disable(glow::CULL_FACE);

        gl.use_program(Some(ui_prog));
        if let Some(loc) = gl.get_uniform_location(ui_prog, "u_screen_size") {
            gl.uniform_2_f32(Some(&loc), screen_w, screen_h);
        }
        gl.active_texture(glow::TEXTURE0);
        gl.bind_texture(glow::TEXTURE_2D, Some(self.font_tex));
        if let Some(loc) = gl.get_uniform_location(ui_prog, "u_font_tex") {
            gl.uniform_1_i32(Some(&loc), 0);
        }

        gl.bind_vertex_array(Some(self.vao));
        gl.bind_buffer(glow::ARRAY_BUFFER, Some(self.vbo));
        gl.buffer_data_u8_slice(
            glow::ARRAY_BUFFER,
            bytemuck::cast_slice(&self.vertices),
            glow::STREAM_DRAW,
        );
        gl.draw_arrays(glow::TRIANGLES, 0, self.vertices.len() as i32);
        gl.bind_vertex_array(None);
    }

    pub unsafe fn destroy(&self, gl: &glow::Context) {
        gl.delete_texture(self.font_tex);
        gl.delete_vertex_array(self.vao);
        gl.delete_buffer(self.vbo);
    }
}

fn load_font_bytes(paths: &[&str]) -> Result<Vec<u8>, String> {
    for p in paths {
        if let Ok(bytes) = std::fs::read(p) {
            return Ok(bytes);
        }
    }
    Err(format!("Could not load any TrueType font from {paths:?}"))
}
