use bytemuck::{Pod, Zeroable};
use glam::{Mat3, Mat4, Vec3, Vec4};
use glow::HasContext;

use super::mesh::{GpuMesh, MeshKind, MeshLibrary};
use super::shaders;

const MAX_POINT_LIGHTS: usize = 8;
const SHADOW_MAP_SIZE: i32 = 2048;
const SHADOW_EXTENT: f32 = 90.0;
const SHADOW_DISTANCE: f32 = 140.0;
const SHADOW_FAR: f32 = 320.0;

#[derive(Clone, Copy, Debug)]
pub struct Camera {
    pub position: Vec3,
    pub target: Vec3,
    pub fov_y: f32,
    pub near: f32,
    pub far: f32,
}

#[derive(Clone, Copy, Debug)]
pub struct Environment {
    pub sun_dir: Vec3,
    pub sun_color: Vec3,
    pub sky_ambient: Vec3,
    pub ground_ambient: Vec3,
    pub rim_color: Vec3,
    pub fog_color: Vec3,
    pub fog_density: f32,
    pub sky_top: Vec3,
    pub sky_mid: Vec3,
    pub sky_horizon: Vec3,
    pub cloud_cover: f32,
    pub storminess: f32,
    pub stars: f32,
    pub aurora: f32,
    pub snow_amount: f32,
    pub water_deep: Vec3,
    pub water_shallow: Vec3,
    pub wind_strength: f32,
    pub exposure: f32,
    pub bloom_strength: f32,
    pub warmth: f32,
}

impl Default for Environment {
    fn default() -> Self {
        Self {
            sun_dir: Vec3::new(0.45, 0.82, 0.35).normalize(),
            sun_color: Vec3::new(1.0, 0.86, 0.66),
            sky_ambient: Vec3::new(0.36, 0.46, 0.62),
            ground_ambient: Vec3::new(0.20, 0.16, 0.13),
            rim_color: Vec3::new(0.55, 0.72, 1.0),
            fog_color: Vec3::new(0.55, 0.67, 0.78),
            fog_density: 0.006,
            sky_top: Vec3::new(0.12, 0.31, 0.58),
            sky_mid: Vec3::new(0.36, 0.57, 0.78),
            sky_horizon: Vec3::new(0.78, 0.75, 0.66),
            cloud_cover: 0.35,
            storminess: 0.0,
            stars: 0.0,
            aurora: 0.0,
            snow_amount: 0.0,
            water_deep: Vec3::new(0.025, 0.12, 0.20),
            water_shallow: Vec3::new(0.08, 0.42, 0.52),
            wind_strength: 0.65,
            exposure: 1.0,
            bloom_strength: 0.35,
            warmth: 0.25,
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct SceneItem {
    pub kind: MeshKind,
    pub transform: Mat4,
    pub tint: Vec4,
    pub flash: f32,
    pub outline: f32,
}

impl SceneItem {
    pub fn new(kind: MeshKind, transform: Mat4) -> Self {
        Self {
            kind,
            transform,
            tint: Vec4::ZERO,
            flash: 0.0,
            outline: 0.018,
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Light {
    pub position: Vec3,
    pub radius: f32,
    pub color: Vec3,
    pub intensity: f32,
}

#[derive(Clone, Copy, Debug)]
pub struct Particle {
    pub position: Vec3,
    pub size: f32,
    pub color: Vec4,
}

pub struct RenderScene<'a> {
    pub terrain: Option<&'a GpuMesh>,
    pub ocean: Option<&'a GpuMesh>,
    pub items: &'a [SceneItem],
    pub lights: &'a [Light],
    pub particles: &'a [Particle],
    pub camera: Camera,
    pub environment: Environment,
    pub boat_position: Vec3,
    pub time: f32,
}

struct Programs {
    shadow: glow::Program,
    cel: glow::Program,
    outline: glow::Program,
    water: glow::Program,
    sky: glow::Program,
    particle: glow::Program,
    bloom_extract: glow::Program,
    blur: glow::Program,
    composite: glow::Program,
    ui: glow::Program,
}

impl Programs {
    unsafe fn compile(gl: &glow::Context) -> Result<Self, String> {
        let sources = [
            ("shadow", shaders::SHADOW_VERT, shaders::SHADOW_FRAG),
            ("cel", shaders::CEL_VERT, shaders::CEL_FRAG),
            ("outline", shaders::OUTLINE_VERT, shaders::OUTLINE_FRAG),
            ("water", shaders::WATER_VERT, shaders::WATER_FRAG),
            ("sky", shaders::SKY_VERT, shaders::SKY_FRAG),
            ("particle", shaders::PARTICLE_VERT, shaders::PARTICLE_FRAG),
            (
                "bloom_extract",
                shaders::QUAD_VERT,
                shaders::BLOOM_EXTRACT_FRAG,
            ),
            ("blur", shaders::QUAD_VERT, shaders::BLUR_FRAG),
            ("composite", shaders::QUAD_VERT, shaders::COMPOSITE_FRAG),
            ("ui", shaders::UI_VERT, shaders::UI_FRAG),
        ];

        let mut compiled = Vec::with_capacity(sources.len());
        for (name, vertex, fragment) in sources {
            match shaders::compile_program(gl, name, vertex, fragment) {
                Ok(program) => compiled.push(program),
                Err(error) => {
                    for program in compiled {
                        gl.delete_program(program);
                    }
                    return Err(error);
                }
            }
        }

        let programs: [glow::Program; 10] = compiled
            .try_into()
            .map_err(|_| "Internal shader program count mismatch".to_string())?;
        let [shadow, cel, outline, water, sky, particle, bloom_extract, blur, composite, ui] =
            programs;
        Ok(Self {
            shadow,
            cel,
            outline,
            water,
            sky,
            particle,
            bloom_extract,
            blur,
            composite,
            ui,
        })
    }

    unsafe fn destroy(&self, gl: &glow::Context) {
        for program in [
            self.shadow,
            self.cel,
            self.outline,
            self.water,
            self.sky,
            self.particle,
            self.bloom_extract,
            self.blur,
            self.composite,
            self.ui,
        ] {
            gl.delete_program(program);
        }
    }
}

struct FullscreenTriangle {
    vao: glow::VertexArray,
    vbo: glow::Buffer,
}

impl FullscreenTriangle {
    unsafe fn new(gl: &glow::Context) -> Result<Self, String> {
        let vao = gl
            .create_vertex_array()
            .map_err(|error| format!("fullscreen VAO: {error}"))?;
        let vbo = match gl.create_buffer() {
            Ok(buffer) => buffer,
            Err(error) => {
                gl.delete_vertex_array(vao);
                return Err(format!("fullscreen VBO: {error}"));
            }
        };

        // A single oversized triangle avoids the diagonal seam of a quad.
        let vertices = [
            [-1.0_f32, -1.0, 0.0, 0.0],
            [3.0, -1.0, 2.0, 0.0],
            [-1.0, 3.0, 0.0, 2.0],
        ];
        gl.bind_vertex_array(Some(vao));
        gl.bind_buffer(glow::ARRAY_BUFFER, Some(vbo));
        gl.buffer_data_u8_slice(
            glow::ARRAY_BUFFER,
            bytemuck::cast_slice(&vertices),
            glow::STATIC_DRAW,
        );
        gl.enable_vertex_attrib_array(0);
        gl.vertex_attrib_pointer_f32(0, 2, glow::FLOAT, false, 16, 0);
        gl.enable_vertex_attrib_array(1);
        gl.vertex_attrib_pointer_f32(1, 2, glow::FLOAT, false, 16, 8);
        gl.bind_vertex_array(None);
        gl.bind_buffer(glow::ARRAY_BUFFER, None);

        Ok(Self { vao, vbo })
    }

    unsafe fn draw(&self, gl: &glow::Context) {
        gl.bind_vertex_array(Some(self.vao));
        gl.draw_arrays(glow::TRIANGLES, 0, 3);
    }

    unsafe fn destroy(&self, gl: &glow::Context) {
        gl.delete_vertex_array(self.vao);
        gl.delete_buffer(self.vbo);
    }
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Pod, Zeroable)]
struct ParticleVertex {
    quad: [f32; 2],
    world_pos: [f32; 3],
    size: f32,
    color: [f32; 4],
}

struct ParticleBatch {
    vao: glow::VertexArray,
    vbo: glow::Buffer,
    vertices: Vec<ParticleVertex>,
}

impl ParticleBatch {
    unsafe fn new(gl: &glow::Context) -> Result<Self, String> {
        let vao = gl
            .create_vertex_array()
            .map_err(|error| format!("particle VAO: {error}"))?;
        let vbo = match gl.create_buffer() {
            Ok(buffer) => buffer,
            Err(error) => {
                gl.delete_vertex_array(vao);
                return Err(format!("particle VBO: {error}"));
            }
        };

        gl.bind_vertex_array(Some(vao));
        gl.bind_buffer(glow::ARRAY_BUFFER, Some(vbo));
        let stride = std::mem::size_of::<ParticleVertex>() as i32;
        gl.enable_vertex_attrib_array(0);
        gl.vertex_attrib_pointer_f32(0, 2, glow::FLOAT, false, stride, 0);
        gl.enable_vertex_attrib_array(1);
        gl.vertex_attrib_pointer_f32(1, 3, glow::FLOAT, false, stride, 8);
        gl.enable_vertex_attrib_array(2);
        gl.vertex_attrib_pointer_f32(2, 1, glow::FLOAT, false, stride, 20);
        gl.enable_vertex_attrib_array(3);
        gl.vertex_attrib_pointer_f32(3, 4, glow::FLOAT, false, stride, 24);
        gl.bind_vertex_array(None);
        gl.bind_buffer(glow::ARRAY_BUFFER, None);

        Ok(Self {
            vao,
            vbo,
            vertices: Vec::new(),
        })
    }

    fn rebuild(&mut self, particles: &[Particle]) {
        const CORNERS: [[f32; 2]; 6] = [
            [-1.0, -1.0],
            [1.0, -1.0],
            [1.0, 1.0],
            [-1.0, -1.0],
            [1.0, 1.0],
            [-1.0, 1.0],
        ];

        self.vertices.clear();
        self.vertices.reserve(particles.len().saturating_mul(6));
        for particle in particles {
            if !(particle.size > 0.0 && particle.color.w > 0.0) {
                continue;
            }
            for quad in CORNERS {
                self.vertices.push(ParticleVertex {
                    quad,
                    world_pos: particle.position.to_array(),
                    size: particle.size,
                    color: particle.color.to_array(),
                });
            }
        }
    }

    unsafe fn destroy(&self, gl: &glow::Context) {
        gl.delete_vertex_array(self.vao);
        gl.delete_buffer(self.vbo);
    }
}

struct ShadowTarget {
    fbo: glow::Framebuffer,
    texture: glow::Texture,
}

impl ShadowTarget {
    unsafe fn new(gl: &glow::Context) -> Result<Self, String> {
        let fbo = gl
            .create_framebuffer()
            .map_err(|error| format!("shadow FBO: {error}"))?;
        let texture = match gl.create_texture() {
            Ok(texture) => texture,
            Err(error) => {
                gl.delete_framebuffer(fbo);
                return Err(format!("shadow texture: {error}"));
            }
        };

        gl.active_texture(glow::TEXTURE0);
        gl.bind_texture(glow::TEXTURE_2D, Some(texture));
        gl.tex_image_2d(
            glow::TEXTURE_2D,
            0,
            glow::DEPTH_COMPONENT24 as i32,
            SHADOW_MAP_SIZE,
            SHADOW_MAP_SIZE,
            0,
            glow::DEPTH_COMPONENT,
            glow::UNSIGNED_INT,
            glow::PixelUnpackData::Slice(None),
        );
        gl.tex_parameter_i32(
            glow::TEXTURE_2D,
            glow::TEXTURE_MIN_FILTER,
            glow::NEAREST as i32,
        );
        gl.tex_parameter_i32(
            glow::TEXTURE_2D,
            glow::TEXTURE_MAG_FILTER,
            glow::NEAREST as i32,
        );
        gl.tex_parameter_i32(
            glow::TEXTURE_2D,
            glow::TEXTURE_WRAP_S,
            glow::CLAMP_TO_EDGE as i32,
        );
        gl.tex_parameter_i32(
            glow::TEXTURE_2D,
            glow::TEXTURE_WRAP_T,
            glow::CLAMP_TO_EDGE as i32,
        );

        gl.bind_framebuffer(glow::FRAMEBUFFER, Some(fbo));
        gl.framebuffer_texture_2d(
            glow::FRAMEBUFFER,
            glow::DEPTH_ATTACHMENT,
            glow::TEXTURE_2D,
            Some(texture),
            0,
        );
        gl.draw_buffer(glow::NONE);
        gl.read_buffer(glow::NONE);

        let status = gl.check_framebuffer_status(glow::FRAMEBUFFER);
        if status != glow::FRAMEBUFFER_COMPLETE {
            gl.bind_framebuffer(glow::FRAMEBUFFER, None);
            gl.delete_texture(texture);
            gl.delete_framebuffer(fbo);
            return Err(format!("shadow framebuffer incomplete: 0x{status:04x}"));
        }

        gl.viewport(0, 0, SHADOW_MAP_SIZE, SHADOW_MAP_SIZE);
        gl.depth_mask(true);
        gl.clear_depth_f64(1.0);
        gl.clear(glow::DEPTH_BUFFER_BIT);
        gl.bind_framebuffer(glow::FRAMEBUFFER, None);
        gl.bind_texture(glow::TEXTURE_2D, None);

        Ok(Self { fbo, texture })
    }

    unsafe fn destroy(&self, gl: &glow::Context) {
        gl.delete_texture(self.texture);
        gl.delete_framebuffer(self.fbo);
    }
}

struct SceneTarget {
    fbo: glow::Framebuffer,
    color: glow::Texture,
    depth: glow::Renderbuffer,
    width: i32,
    height: i32,
}

impl SceneTarget {
    unsafe fn new(gl: &glow::Context, width: i32, height: i32) -> Result<Self, String> {
        let fbo = gl
            .create_framebuffer()
            .map_err(|error| format!("HDR FBO: {error}"))?;
        let color = match gl.create_texture() {
            Ok(texture) => texture,
            Err(error) => {
                gl.delete_framebuffer(fbo);
                return Err(format!("HDR color texture: {error}"));
            }
        };
        let depth = match gl.create_renderbuffer() {
            Ok(renderbuffer) => renderbuffer,
            Err(error) => {
                gl.delete_texture(color);
                gl.delete_framebuffer(fbo);
                return Err(format!("HDR depth renderbuffer: {error}"));
            }
        };

        gl.active_texture(glow::TEXTURE0);
        gl.bind_texture(glow::TEXTURE_2D, Some(color));
        gl.tex_image_2d(
            glow::TEXTURE_2D,
            0,
            glow::RGBA16F as i32,
            width,
            height,
            0,
            glow::RGBA,
            glow::FLOAT,
            glow::PixelUnpackData::Slice(None),
        );
        set_color_texture_parameters(gl);

        gl.bind_renderbuffer(glow::RENDERBUFFER, Some(depth));
        gl.renderbuffer_storage(glow::RENDERBUFFER, glow::DEPTH_COMPONENT24, width, height);

        gl.bind_framebuffer(glow::FRAMEBUFFER, Some(fbo));
        gl.framebuffer_texture_2d(
            glow::FRAMEBUFFER,
            glow::COLOR_ATTACHMENT0,
            glow::TEXTURE_2D,
            Some(color),
            0,
        );
        gl.framebuffer_renderbuffer(
            glow::FRAMEBUFFER,
            glow::DEPTH_ATTACHMENT,
            glow::RENDERBUFFER,
            Some(depth),
        );
        gl.draw_buffer(glow::COLOR_ATTACHMENT0);

        let status = gl.check_framebuffer_status(glow::FRAMEBUFFER);
        if status != glow::FRAMEBUFFER_COMPLETE {
            gl.bind_framebuffer(glow::FRAMEBUFFER, None);
            gl.delete_renderbuffer(depth);
            gl.delete_texture(color);
            gl.delete_framebuffer(fbo);
            return Err(format!("HDR framebuffer incomplete: 0x{status:04x}"));
        }

        gl.viewport(0, 0, width, height);
        gl.depth_mask(true);
        gl.clear_color(0.0, 0.0, 0.0, 1.0);
        gl.clear_depth_f64(1.0);
        gl.clear(glow::COLOR_BUFFER_BIT | glow::DEPTH_BUFFER_BIT);
        gl.bind_framebuffer(glow::FRAMEBUFFER, None);
        gl.bind_texture(glow::TEXTURE_2D, None);
        gl.bind_renderbuffer(glow::RENDERBUFFER, None);

        Ok(Self {
            fbo,
            color,
            depth,
            width,
            height,
        })
    }

    unsafe fn destroy(&self, gl: &glow::Context) {
        gl.delete_renderbuffer(self.depth);
        gl.delete_texture(self.color);
        gl.delete_framebuffer(self.fbo);
    }
}

struct ColorTarget {
    fbo: glow::Framebuffer,
    texture: glow::Texture,
    width: i32,
    height: i32,
}

impl ColorTarget {
    unsafe fn new(gl: &glow::Context, name: &str, width: i32, height: i32) -> Result<Self, String> {
        let fbo = gl
            .create_framebuffer()
            .map_err(|error| format!("{name} FBO: {error}"))?;
        let texture = match gl.create_texture() {
            Ok(texture) => texture,
            Err(error) => {
                gl.delete_framebuffer(fbo);
                return Err(format!("{name} texture: {error}"));
            }
        };

        gl.active_texture(glow::TEXTURE0);
        gl.bind_texture(glow::TEXTURE_2D, Some(texture));
        gl.tex_image_2d(
            glow::TEXTURE_2D,
            0,
            glow::RGBA16F as i32,
            width,
            height,
            0,
            glow::RGBA,
            glow::FLOAT,
            glow::PixelUnpackData::Slice(None),
        );
        set_color_texture_parameters(gl);

        gl.bind_framebuffer(glow::FRAMEBUFFER, Some(fbo));
        gl.framebuffer_texture_2d(
            glow::FRAMEBUFFER,
            glow::COLOR_ATTACHMENT0,
            glow::TEXTURE_2D,
            Some(texture),
            0,
        );
        gl.draw_buffer(glow::COLOR_ATTACHMENT0);

        let status = gl.check_framebuffer_status(glow::FRAMEBUFFER);
        if status != glow::FRAMEBUFFER_COMPLETE {
            gl.bind_framebuffer(glow::FRAMEBUFFER, None);
            gl.delete_texture(texture);
            gl.delete_framebuffer(fbo);
            return Err(format!("{name} framebuffer incomplete: 0x{status:04x}"));
        }

        gl.viewport(0, 0, width, height);
        gl.clear_color(0.0, 0.0, 0.0, 1.0);
        gl.clear(glow::COLOR_BUFFER_BIT);
        gl.bind_framebuffer(glow::FRAMEBUFFER, None);
        gl.bind_texture(glow::TEXTURE_2D, None);

        Ok(Self {
            fbo,
            texture,
            width,
            height,
        })
    }

    unsafe fn destroy(&self, gl: &glow::Context) {
        gl.delete_texture(self.texture);
        gl.delete_framebuffer(self.fbo);
    }
}

struct PostTargets {
    scene: SceneTarget,
    bloom: [ColorTarget; 2],
}

impl PostTargets {
    unsafe fn new(gl: &glow::Context, width: i32, height: i32) -> Result<Self, String> {
        let scene = SceneTarget::new(gl, width, height)?;
        let bloom_width = (width / 2).max(1);
        let bloom_height = (height / 2).max(1);
        let bloom_a = match ColorTarget::new(gl, "bloom A", bloom_width, bloom_height) {
            Ok(target) => target,
            Err(error) => {
                scene.destroy(gl);
                return Err(error);
            }
        };
        let bloom_b = match ColorTarget::new(gl, "bloom B", bloom_width, bloom_height) {
            Ok(target) => target,
            Err(error) => {
                bloom_a.destroy(gl);
                scene.destroy(gl);
                return Err(error);
            }
        };
        Ok(Self {
            scene,
            bloom: [bloom_a, bloom_b],
        })
    }

    unsafe fn destroy(&self, gl: &glow::Context) {
        self.scene.destroy(gl);
        for target in &self.bloom {
            target.destroy(gl);
        }
    }
}

pub struct Renderer {
    width: u32,
    height: u32,
    programs: Programs,
    fullscreen: FullscreenTriangle,
    particles: ParticleBatch,
    shadow: ShadowTarget,
    post: PostTargets,
}

impl Renderer {
    pub fn new(gl: &glow::Context, width: u32, height: u32) -> Result<Self, String> {
        let width = width.max(1);
        let height = height.max(1);

        unsafe {
            let programs = Programs::compile(gl)?;
            let fullscreen = match FullscreenTriangle::new(gl) {
                Ok(resources) => resources,
                Err(error) => {
                    programs.destroy(gl);
                    return Err(error);
                }
            };
            let particles = match ParticleBatch::new(gl) {
                Ok(resources) => resources,
                Err(error) => {
                    fullscreen.destroy(gl);
                    programs.destroy(gl);
                    return Err(error);
                }
            };
            let shadow = match ShadowTarget::new(gl) {
                Ok(resources) => resources,
                Err(error) => {
                    particles.destroy(gl);
                    fullscreen.destroy(gl);
                    programs.destroy(gl);
                    return Err(error);
                }
            };
            let post = match PostTargets::new(gl, gl_dimension(width), gl_dimension(height)) {
                Ok(resources) => resources,
                Err(error) => {
                    shadow.destroy(gl);
                    particles.destroy(gl);
                    fullscreen.destroy(gl);
                    programs.destroy(gl);
                    return Err(error);
                }
            };

            gl.bind_framebuffer(glow::FRAMEBUFFER, None);
            gl.viewport(0, 0, gl_dimension(width), gl_dimension(height));
            Ok(Self {
                width,
                height,
                programs,
                fullscreen,
                particles,
                shadow,
                post,
            })
        }
    }

    pub fn resize(&mut self, gl: &glow::Context, width: u32, height: u32) {
        let width = width.max(1);
        let height = height.max(1);
        if self.width == width && self.height == height {
            return;
        }
        self.width = width;
        self.height = height;

        unsafe {
            match PostTargets::new(gl, gl_dimension(width), gl_dimension(height)) {
                Ok(replacement) => {
                    gl.bind_framebuffer(glow::FRAMEBUFFER, None);
                    let previous = std::mem::replace(&mut self.post, replacement);
                    previous.destroy(gl);
                }
                Err(error) => {
                    gl.bind_framebuffer(glow::FRAMEBUFFER, None);
                    eprintln!("Renderer resize failed; retaining previous targets: {error}");
                }
            }
        }
    }

    pub fn render(&mut self, gl: &glow::Context, library: &MeshLibrary, scene: &RenderScene<'_>) {
        let camera = scene.camera;
        let environment = scene.environment;
        let aspect = self.post.scene.width as f32 / self.post.scene.height.max(1) as f32;
        let projection = Mat4::perspective_rh_gl(camera.fov_y, aspect, camera.near, camera.far);
        let view = Mat4::look_at_rh(camera.position, camera.target, Vec3::Y);
        let view_projection = projection * view;
        let light_view_projection = light_view_projection(scene);

        unsafe {
            gl.disable(glow::SCISSOR_TEST);
            self.render_shadows(gl, library, scene, light_view_projection);
            self.render_hdr(
                gl,
                library,
                scene,
                view,
                projection,
                view_projection,
                light_view_projection,
            );
            self.render_particles(gl, scene, view, view_projection);
            self.render_post(gl, environment, scene.time);
            gl.bind_framebuffer(glow::FRAMEBUFFER, None);
        }
    }

    pub fn render_ui(&self, gl: &glow::Context, ui: &super::text_ui::UiSystem) {
        unsafe {
            gl.bind_framebuffer(glow::FRAMEBUFFER, None);
            gl.viewport(0, 0, gl_dimension(self.width), gl_dimension(self.height));
            gl.disable(glow::DEPTH_TEST);
            gl.depth_mask(false);
            gl.disable(glow::CULL_FACE);
            gl.enable(glow::BLEND);
            gl.blend_func(glow::SRC_ALPHA, glow::ONE_MINUS_SRC_ALPHA);
            ui.flush(gl, self.programs.ui, self.width as f32, self.height as f32);
            gl.bind_framebuffer(glow::FRAMEBUFFER, None);
        }
    }

    pub unsafe fn destroy(&self, gl: &glow::Context) {
        self.post.destroy(gl);
        self.shadow.destroy(gl);
        self.particles.destroy(gl);
        self.fullscreen.destroy(gl);
        self.programs.destroy(gl);
    }

    unsafe fn render_shadows(
        &self,
        gl: &glow::Context,
        library: &MeshLibrary,
        scene: &RenderScene<'_>,
        light_view_projection: Mat4,
    ) {
        gl.bind_framebuffer(glow::FRAMEBUFFER, Some(self.shadow.fbo));
        gl.viewport(0, 0, SHADOW_MAP_SIZE, SHADOW_MAP_SIZE);
        gl.enable(glow::DEPTH_TEST);
        gl.depth_func(glow::LEQUAL);
        gl.depth_mask(true);
        gl.disable(glow::BLEND);
        gl.enable(glow::CULL_FACE);
        gl.clear_depth_f64(1.0);
        gl.clear(glow::DEPTH_BUFFER_BIT);

        gl.use_program(Some(self.programs.shadow));
        set_mat4(
            gl,
            self.programs.shadow,
            "u_light_vp",
            light_view_projection,
        );
        set_f32(gl, self.programs.shadow, "u_time", scene.time);
        set_f32(
            gl,
            self.programs.shadow,
            "u_wind_strength",
            scene.environment.wind_strength,
        );

        // Terrain is an open surface, so retain its front faces and rely on the
        // shader's slope-scaled bias rather than front-face culling.
        if let Some(terrain) = scene.terrain {
            gl.cull_face(glow::BACK);
            set_mat4(gl, self.programs.shadow, "u_model", Mat4::IDENTITY);
            terrain.draw(gl);
        }

        // Closed item meshes use the inverted depth shell to reduce acne and
        // peter-panning while preserving contact shadows.
        gl.cull_face(glow::FRONT);
        for item in scene.items {
            set_mat4(gl, self.programs.shadow, "u_model", item.transform);
            library.get(item.kind).draw(gl);
        }
        gl.cull_face(glow::BACK);
    }

    unsafe fn render_hdr(
        &self,
        gl: &glow::Context,
        library: &MeshLibrary,
        scene: &RenderScene<'_>,
        view: Mat4,
        projection: Mat4,
        view_projection: Mat4,
        light_view_projection: Mat4,
    ) {
        let environment = scene.environment;
        gl.bind_framebuffer(glow::FRAMEBUFFER, Some(self.post.scene.fbo));
        gl.viewport(0, 0, self.post.scene.width, self.post.scene.height);
        gl.depth_mask(true);
        gl.clear_color(
            environment.fog_color.x,
            environment.fog_color.y,
            environment.fog_color.z,
            1.0,
        );
        gl.clear_depth_f64(1.0);
        gl.clear(glow::COLOR_BUFFER_BIT | glow::DEPTH_BUFFER_BIT);
        gl.disable(glow::BLEND);

        self.render_sky(gl, library, scene, view, projection);
        self.render_cel(gl, library, scene, view_projection, light_view_projection);
        self.render_outlines(gl, library, scene, view_projection);
        self.render_ocean(gl, scene, view_projection);
    }

    unsafe fn render_sky(
        &self,
        gl: &glow::Context,
        library: &MeshLibrary,
        scene: &RenderScene<'_>,
        view: Mat4,
        projection: Mat4,
    ) {
        let environment = scene.environment;
        let mut rotation_only_view = view;
        rotation_only_view.w_axis = Vec4::W;
        let rotation_only_vp = projection * rotation_only_view;

        gl.disable(glow::DEPTH_TEST);
        gl.depth_mask(false);
        gl.disable(glow::CULL_FACE);
        gl.use_program(Some(self.programs.sky));
        set_mat4(gl, self.programs.sky, "u_vp_rot_only", rotation_only_vp);
        set_vec3(
            gl,
            self.programs.sky,
            "u_sun_dir",
            normalized_sun_direction(environment),
        );
        set_vec3(gl, self.programs.sky, "u_sun_color", environment.sun_color);
        set_vec3(gl, self.programs.sky, "u_sky_top", environment.sky_top);
        set_vec3(gl, self.programs.sky, "u_sky_mid", environment.sky_mid);
        set_vec3(
            gl,
            self.programs.sky,
            "u_sky_horizon",
            environment.sky_horizon,
        );
        set_f32(gl, self.programs.sky, "u_time", scene.time);
        set_f32(
            gl,
            self.programs.sky,
            "u_cloud_cover",
            environment.cloud_cover,
        );
        set_f32(
            gl,
            self.programs.sky,
            "u_storminess",
            environment.storminess,
        );
        set_f32(gl, self.programs.sky, "u_stars", environment.stars);
        set_f32(gl, self.programs.sky, "u_aurora", environment.aurora);
        library.sky_dome.draw(gl);
    }

    unsafe fn render_cel(
        &self,
        gl: &glow::Context,
        library: &MeshLibrary,
        scene: &RenderScene<'_>,
        view_projection: Mat4,
        light_view_projection: Mat4,
    ) {
        let environment = scene.environment;
        gl.enable(glow::DEPTH_TEST);
        gl.depth_func(glow::LEQUAL);
        gl.depth_mask(true);
        gl.enable(glow::CULL_FACE);
        gl.cull_face(glow::BACK);
        gl.disable(glow::BLEND);

        gl.use_program(Some(self.programs.cel));
        set_mat4(gl, self.programs.cel, "u_vp", view_projection);
        set_mat4(gl, self.programs.cel, "u_light_vp", light_view_projection);
        set_vec3(gl, self.programs.cel, "u_cam_pos", scene.camera.position);
        set_vec3(
            gl,
            self.programs.cel,
            "u_sun_dir",
            normalized_sun_direction(environment),
        );
        set_vec3(gl, self.programs.cel, "u_sun_color", environment.sun_color);
        set_vec3(
            gl,
            self.programs.cel,
            "u_sky_ambient",
            environment.sky_ambient,
        );
        set_vec3(
            gl,
            self.programs.cel,
            "u_ground_ambient",
            environment.ground_ambient,
        );
        set_vec3(gl, self.programs.cel, "u_rim_color", environment.rim_color);
        set_vec3(gl, self.programs.cel, "u_fog_color", environment.fog_color);
        set_f32(
            gl,
            self.programs.cel,
            "u_fog_density",
            environment.fog_density,
        );
        set_f32(gl, self.programs.cel, "u_time", scene.time);
        set_f32(
            gl,
            self.programs.cel,
            "u_wind_strength",
            environment.wind_strength,
        );
        set_f32(
            gl,
            self.programs.cel,
            "u_snow_amount",
            environment.snow_amount,
        );

        gl.active_texture(glow::TEXTURE1);
        gl.bind_texture(glow::TEXTURE_2D, Some(self.shadow.texture));
        set_i32(gl, self.programs.cel, "u_shadow_map", 1);
        set_point_lights(gl, self.programs.cel, scene.lights);

        if let Some(terrain) = scene.terrain {
            self.draw_cel_mesh(gl, terrain, Mat4::IDENTITY, Vec4::ZERO, 0.0);
        }
        for item in scene.items {
            self.draw_cel_mesh(
                gl,
                library.get(item.kind),
                item.transform,
                item.tint,
                item.flash,
            );
        }
    }

    unsafe fn draw_cel_mesh(
        &self,
        gl: &glow::Context,
        mesh: &GpuMesh,
        model: Mat4,
        tint: Vec4,
        flash: f32,
    ) {
        set_mat4(gl, self.programs.cel, "u_model", model);
        set_mat3(gl, self.programs.cel, "u_normal_mat", normal_matrix(model));
        set_vec4(gl, self.programs.cel, "u_tint_override", tint);
        set_f32(gl, self.programs.cel, "u_flash_hit", flash);
        mesh.draw(gl);
    }

    unsafe fn render_outlines(
        &self,
        gl: &glow::Context,
        library: &MeshLibrary,
        scene: &RenderScene<'_>,
        view_projection: Mat4,
    ) {
        if !scene.items.iter().any(|item| item.outline > 0.0) {
            return;
        }
        let environment = scene.environment;
        gl.enable(glow::DEPTH_TEST);
        gl.depth_func(glow::LEQUAL);
        gl.depth_mask(false);
        gl.enable(glow::CULL_FACE);
        gl.cull_face(glow::FRONT);
        gl.disable(glow::BLEND);
        gl.use_program(Some(self.programs.outline));
        set_mat4(gl, self.programs.outline, "u_vp", view_projection);
        set_vec3(
            gl,
            self.programs.outline,
            "u_cam_pos",
            scene.camera.position,
        );
        set_vec3(
            gl,
            self.programs.outline,
            "u_outline_color",
            Vec3::new(0.025, 0.022, 0.035),
        );
        set_vec3(
            gl,
            self.programs.outline,
            "u_fog_color",
            environment.fog_color,
        );
        set_f32(
            gl,
            self.programs.outline,
            "u_fog_density",
            environment.fog_density,
        );
        set_f32(gl, self.programs.outline, "u_time", scene.time);
        set_f32(
            gl,
            self.programs.outline,
            "u_wind_strength",
            environment.wind_strength,
        );

        for item in scene.items {
            if item.outline <= 0.0 {
                continue;
            }
            set_mat4(gl, self.programs.outline, "u_model", item.transform);
            set_mat3(
                gl,
                self.programs.outline,
                "u_normal_mat",
                normal_matrix(item.transform),
            );
            set_f32(gl, self.programs.outline, "u_outline_width", item.outline);
            library.get(item.kind).draw(gl);
        }

        gl.cull_face(glow::BACK);
        gl.depth_mask(true);
    }

    unsafe fn render_ocean(
        &self,
        gl: &glow::Context,
        scene: &RenderScene<'_>,
        view_projection: Mat4,
    ) {
        let Some(ocean) = scene.ocean else {
            return;
        };
        let environment = scene.environment;
        gl.enable(glow::DEPTH_TEST);
        gl.depth_func(glow::LEQUAL);
        gl.depth_mask(false);
        gl.enable(glow::CULL_FACE);
        gl.cull_face(glow::BACK);
        gl.enable(glow::BLEND);
        gl.blend_func(glow::SRC_ALPHA, glow::ONE_MINUS_SRC_ALPHA);

        gl.use_program(Some(self.programs.water));
        set_mat4(gl, self.programs.water, "u_vp", view_projection);
        set_mat4(gl, self.programs.water, "u_model", Mat4::IDENTITY);
        set_f32(gl, self.programs.water, "u_time", scene.time);
        set_f32(
            gl,
            self.programs.water,
            "u_storminess",
            environment.storminess,
        );
        set_vec3(gl, self.programs.water, "u_boat_pos", scene.boat_position);
        set_vec3(gl, self.programs.water, "u_cam_pos", scene.camera.position);
        set_vec3(
            gl,
            self.programs.water,
            "u_sun_dir",
            normalized_sun_direction(environment),
        );
        set_vec3(
            gl,
            self.programs.water,
            "u_sun_color",
            environment.sun_color,
        );
        set_vec3(gl, self.programs.water, "u_sky_top", environment.sky_top);
        set_vec3(
            gl,
            self.programs.water,
            "u_sky_horizon",
            environment.sky_horizon,
        );
        set_vec3(
            gl,
            self.programs.water,
            "u_water_deep",
            environment.water_deep,
        );
        set_vec3(
            gl,
            self.programs.water,
            "u_water_shallow",
            environment.water_shallow,
        );
        set_vec3(
            gl,
            self.programs.water,
            "u_fog_color",
            environment.fog_color,
        );
        set_f32(
            gl,
            self.programs.water,
            "u_fog_density",
            environment.fog_density,
        );
        ocean.draw(gl);

        gl.depth_mask(true);
        gl.disable(glow::BLEND);
    }

    unsafe fn render_particles(
        &mut self,
        gl: &glow::Context,
        scene: &RenderScene<'_>,
        view: Mat4,
        view_projection: Mat4,
    ) {
        if scene.particles.is_empty() {
            return;
        }
        self.particles.rebuild(scene.particles);
        if self.particles.vertices.is_empty() {
            return;
        }

        let camera_right =
            Vec3::new(view.x_axis.x, view.y_axis.x, view.z_axis.x).normalize_or(Vec3::X);
        let camera_up =
            Vec3::new(view.x_axis.y, view.y_axis.y, view.z_axis.y).normalize_or(Vec3::Y);

        gl.enable(glow::DEPTH_TEST);
        gl.depth_func(glow::LEQUAL);
        gl.depth_mask(false);
        gl.disable(glow::CULL_FACE);
        gl.enable(glow::BLEND);
        gl.blend_func(glow::SRC_ALPHA, glow::ONE_MINUS_SRC_ALPHA);
        gl.use_program(Some(self.programs.particle));
        set_mat4(gl, self.programs.particle, "u_vp", view_projection);
        set_vec3(gl, self.programs.particle, "u_cam_right", camera_right);
        set_vec3(gl, self.programs.particle, "u_cam_up", camera_up);

        gl.bind_vertex_array(Some(self.particles.vao));
        gl.bind_buffer(glow::ARRAY_BUFFER, Some(self.particles.vbo));
        gl.buffer_data_u8_slice(
            glow::ARRAY_BUFFER,
            bytemuck::cast_slice(&self.particles.vertices),
            glow::STREAM_DRAW,
        );
        gl.draw_arrays(glow::TRIANGLES, 0, self.particles.vertices.len() as i32);
        gl.bind_vertex_array(None);
        gl.bind_buffer(glow::ARRAY_BUFFER, None);

        gl.depth_mask(true);
        gl.disable(glow::BLEND);
        gl.enable(glow::CULL_FACE);
        gl.cull_face(glow::BACK);
    }

    unsafe fn render_post(&self, gl: &glow::Context, environment: Environment, time: f32) {
        gl.disable(glow::DEPTH_TEST);
        gl.depth_mask(false);
        gl.disable(glow::BLEND);
        gl.disable(glow::CULL_FACE);

        // Extract HDR highlights at half resolution into bloom A.
        gl.bind_framebuffer(glow::FRAMEBUFFER, Some(self.post.bloom[0].fbo));
        gl.viewport(0, 0, self.post.bloom[0].width, self.post.bloom[0].height);
        gl.use_program(Some(self.programs.bloom_extract));
        gl.active_texture(glow::TEXTURE0);
        gl.bind_texture(glow::TEXTURE_2D, Some(self.post.scene.color));
        set_i32(gl, self.programs.bloom_extract, "u_hdr_tex", 0);
        set_f32(gl, self.programs.bloom_extract, "u_threshold", 1.0);
        self.fullscreen.draw(gl);

        // Horizontal: bloom A -> bloom B.
        gl.bind_framebuffer(glow::FRAMEBUFFER, Some(self.post.bloom[1].fbo));
        gl.viewport(0, 0, self.post.bloom[1].width, self.post.bloom[1].height);
        gl.use_program(Some(self.programs.blur));
        gl.bind_texture(glow::TEXTURE_2D, Some(self.post.bloom[0].texture));
        set_i32(gl, self.programs.blur, "u_tex", 0);
        set_vec2(gl, self.programs.blur, "u_dir", 1.0, 0.0);
        self.fullscreen.draw(gl);

        // Vertical: bloom B -> bloom A, which is sampled by the composite.
        gl.bind_framebuffer(glow::FRAMEBUFFER, Some(self.post.bloom[0].fbo));
        gl.viewport(0, 0, self.post.bloom[0].width, self.post.bloom[0].height);
        gl.bind_texture(glow::TEXTURE_2D, Some(self.post.bloom[1].texture));
        set_vec2(gl, self.programs.blur, "u_dir", 0.0, 1.0);
        self.fullscreen.draw(gl);

        // Tone-map and composite into the default framebuffer.
        gl.bind_framebuffer(glow::FRAMEBUFFER, None);
        gl.viewport(0, 0, gl_dimension(self.width), gl_dimension(self.height));
        gl.use_program(Some(self.programs.composite));
        gl.active_texture(glow::TEXTURE0);
        gl.bind_texture(glow::TEXTURE_2D, Some(self.post.scene.color));
        set_i32(gl, self.programs.composite, "u_hdr_tex", 0);
        gl.active_texture(glow::TEXTURE1);
        gl.bind_texture(glow::TEXTURE_2D, Some(self.post.bloom[0].texture));
        set_i32(gl, self.programs.composite, "u_bloom_tex", 1);
        set_f32(
            gl,
            self.programs.composite,
            "u_bloom_strength",
            environment.bloom_strength,
        );
        set_f32(
            gl,
            self.programs.composite,
            "u_exposure",
            environment.exposure,
        );
        set_f32(gl, self.programs.composite, "u_vignette", 0.32);
        set_f32(gl, self.programs.composite, "u_warmth", environment.warmth);
        set_f32(gl, self.programs.composite, "u_time", time);
        self.fullscreen.draw(gl);
        gl.bind_vertex_array(None);
    }
}

fn gl_dimension(value: u32) -> i32 {
    value.clamp(1, i32::MAX as u32) as i32
}

fn normal_matrix(model: Mat4) -> Mat3 {
    Mat3::from_mat4(model.inverse().transpose())
}

fn normalized_sun_direction(environment: Environment) -> Vec3 {
    environment
        .sun_dir
        .normalize_or(Vec3::new(0.45, 0.82, 0.35).normalize())
}

fn light_view_projection(scene: &RenderScene<'_>) -> Mat4 {
    let sun_direction = normalized_sun_direction(scene.environment);
    let center = scene.camera.target;
    let light_position = center + sun_direction * SHADOW_DISTANCE;
    let up = if sun_direction.dot(Vec3::Y).abs() > 0.98 {
        Vec3::Z
    } else {
        Vec3::Y
    };
    let view = Mat4::look_at_rh(light_position, center, up);
    let projection = Mat4::orthographic_rh_gl(
        -SHADOW_EXTENT,
        SHADOW_EXTENT,
        -SHADOW_EXTENT,
        SHADOW_EXTENT,
        1.0,
        SHADOW_FAR,
    );
    projection * view
}

unsafe fn set_color_texture_parameters(gl: &glow::Context) {
    gl.tex_parameter_i32(
        glow::TEXTURE_2D,
        glow::TEXTURE_MIN_FILTER,
        glow::LINEAR as i32,
    );
    gl.tex_parameter_i32(
        glow::TEXTURE_2D,
        glow::TEXTURE_MAG_FILTER,
        glow::LINEAR as i32,
    );
    gl.tex_parameter_i32(
        glow::TEXTURE_2D,
        glow::TEXTURE_WRAP_S,
        glow::CLAMP_TO_EDGE as i32,
    );
    gl.tex_parameter_i32(
        glow::TEXTURE_2D,
        glow::TEXTURE_WRAP_T,
        glow::CLAMP_TO_EDGE as i32,
    );
}

unsafe fn set_point_lights(gl: &glow::Context, program: glow::Program, lights: &[Light]) {
    let count = lights.len().min(MAX_POINT_LIGHTS);
    let mut positions = [0.0_f32; MAX_POINT_LIGHTS * 4];
    let mut colors = [0.0_f32; MAX_POINT_LIGHTS * 4];
    for (index, light) in lights.iter().take(count).enumerate() {
        let offset = index * 4;
        positions[offset..offset + 3].copy_from_slice(&light.position.to_array());
        positions[offset + 3] = light.radius;
        colors[offset..offset + 3].copy_from_slice(&light.color.to_array());
        colors[offset + 3] = light.intensity;
    }

    set_i32(gl, program, "u_point_count", count as i32);
    if let Some(location) = gl.get_uniform_location(program, "u_point_pos_radius[0]") {
        gl.uniform_4_f32_slice(Some(&location), &positions);
    }
    if let Some(location) = gl.get_uniform_location(program, "u_point_color_intensity[0]") {
        gl.uniform_4_f32_slice(Some(&location), &colors);
    }
}

unsafe fn set_mat4(gl: &glow::Context, program: glow::Program, name: &str, value: Mat4) {
    if let Some(location) = gl.get_uniform_location(program, name) {
        gl.uniform_matrix_4_f32_slice(Some(&location), false, &value.to_cols_array());
    }
}

unsafe fn set_mat3(gl: &glow::Context, program: glow::Program, name: &str, value: Mat3) {
    if let Some(location) = gl.get_uniform_location(program, name) {
        gl.uniform_matrix_3_f32_slice(Some(&location), false, &value.to_cols_array());
    }
}

unsafe fn set_vec4(gl: &glow::Context, program: glow::Program, name: &str, value: Vec4) {
    if let Some(location) = gl.get_uniform_location(program, name) {
        gl.uniform_4_f32(Some(&location), value.x, value.y, value.z, value.w);
    }
}

unsafe fn set_vec3(gl: &glow::Context, program: glow::Program, name: &str, value: Vec3) {
    if let Some(location) = gl.get_uniform_location(program, name) {
        gl.uniform_3_f32(Some(&location), value.x, value.y, value.z);
    }
}

unsafe fn set_vec2(gl: &glow::Context, program: glow::Program, name: &str, x: f32, y: f32) {
    if let Some(location) = gl.get_uniform_location(program, name) {
        gl.uniform_2_f32(Some(&location), x, y);
    }
}

unsafe fn set_f32(gl: &glow::Context, program: glow::Program, name: &str, value: f32) {
    if let Some(location) = gl.get_uniform_location(program, name) {
        gl.uniform_1_f32(Some(&location), value);
    }
}

unsafe fn set_i32(gl: &glow::Context, program: glow::Program, name: &str, value: i32) {
    if let Some(location) = gl.get_uniform_location(program, name) {
        gl.uniform_1_i32(Some(&location), value);
    }
}
