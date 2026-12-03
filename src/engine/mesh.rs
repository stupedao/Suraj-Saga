use std::f32::consts::{PI, TAU};

use bytemuck::{Pod, Zeroable};
use glam::{Mat4, Quat, Vec2, Vec3, Vec4};
use glow::HasContext;

/// Material IDs interpreted by `CEL_FRAG` for procedural micro-detail & lighting ramps.
#[repr(u8)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MaterialId {
    Terrain = 0,
    Timber = 1,
    Stone = 2,
    Skin = 3,
    Cloth = 4,
    Steel = 5,
    Foliage = 6,
    Emissive = 7,
    TilledSoil = 8,
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Pod, Zeroable)]
pub struct Vertex {
    pub pos: [f32; 3],
    pub normal: [f32; 3],
    pub color: [f32; 4],
    /// x = u, y = v, z = wind_weight, w = material_id
    pub extra: [f32; 4],
}

pub struct GpuMesh {
    pub vao: glow::VertexArray,
    pub vbo: glow::Buffer,
    pub ebo: glow::Buffer,
    pub index_count: i32,
}

impl GpuMesh {
    pub fn upload(gl: &glow::Context, vertices: &[Vertex], indices: &[u32]) -> Result<Self, String> {
        unsafe {
            let vao = gl.create_vertex_array().map_err(|e| format!("create_vao: {e}"))?;
            let vbo = gl.create_buffer().map_err(|e| format!("create_vbo: {e}"))?;
            let ebo = gl.create_buffer().map_err(|e| format!("create_ebo: {e}"))?;

            gl.bind_vertex_array(Some(vao));

            gl.bind_buffer(glow::ARRAY_BUFFER, Some(vbo));
            gl.buffer_data_u8_slice(
                glow::ARRAY_BUFFER,
                bytemuck::cast_slice(vertices),
                glow::STATIC_DRAW,
            );

            gl.bind_buffer(glow::ELEMENT_ARRAY_BUFFER, Some(ebo));
            gl.buffer_data_u8_slice(
                glow::ELEMENT_ARRAY_BUFFER,
                bytemuck::cast_slice(indices),
                glow::STATIC_DRAW,
            );

            let stride = std::mem::size_of::<Vertex>() as i32;
            // a_pos
            gl.enable_vertex_attrib_array(0);
            gl.vertex_attrib_pointer_f32(0, 3, glow::FLOAT, false, stride, 0);
            // a_normal
            gl.enable_vertex_attrib_array(1);
            gl.vertex_attrib_pointer_f32(1, 3, glow::FLOAT, false, stride, 12);
            // a_color
            gl.enable_vertex_attrib_array(2);
            gl.vertex_attrib_pointer_f32(2, 4, glow::FLOAT, false, stride, 24);
            // a_extra
            gl.enable_vertex_attrib_array(3);
            gl.vertex_attrib_pointer_f32(3, 4, glow::FLOAT, false, stride, 40);

            gl.bind_vertex_array(None);

            Ok(Self {
                vao,
                vbo,
                ebo,
                index_count: indices.len() as i32,
            })
        }
    }

    pub unsafe fn draw(&self, gl: &glow::Context) {
        gl.bind_vertex_array(Some(self.vao));
        gl.draw_elements(glow::TRIANGLES, self.index_count, glow::UNSIGNED_INT, 0);
    }

    pub unsafe fn destroy(&self, gl: &glow::Context) {
        gl.delete_vertex_array(self.vao);
        gl.delete_buffer(self.vbo);
        gl.delete_buffer(self.ebo);
    }
}

/// CPU mesh accumulator with clean geometric primitives and smooth-normal utilities.
#[derive(Default)]
pub struct MeshBuilder {
    pub vertices: Vec<Vertex>,
    pub indices: Vec<u32>,
}

impl MeshBuilder {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn push_vert(&mut self, pos: Vec3, normal: Vec3, color: Vec4, uv: Vec2, wind: f32, mat: MaterialId) -> u32 {
        let idx = self.vertices.len() as u32;
        self.vertices.push(Vertex {
            pos: pos.to_array(),
            normal: normal.normalize_or(Vec3::Y).to_array(),
            color: color.to_array(),
            extra: [uv.x, uv.y, wind, mat as u8 as f32],
        });
        idx
    }

    pub fn push_tri(&mut self, a: u32, b: u32, c: u32) {
        self.indices.extend_from_slice(&[a, b, c]);
    }

    pub fn push_quad(&mut self, a: u32, b: u32, c: u32, d: u32) {
        self.indices.extend_from_slice(&[a, b, c, a, c, d]);
    }

    /// Recomputes area-weighted smooth normals across indexed vertices.
    pub fn recompute_normals(&mut self) {
        let mut acc = vec![Vec3::ZERO; self.vertices.len()];
        for tri in self.indices.chunks_exact(3) {
            let (i0, i1, i2) = (tri[0] as usize, tri[1] as usize, tri[2] as usize);
            let p0 = Vec3::from(self.vertices[i0].pos);
            let p1 = Vec3::from(self.vertices[i1].pos);
            let p2 = Vec3::from(self.vertices[i2].pos);
            let n = (p1 - p0).cross(p2 - p0);
            acc[i0] += n;
            acc[i1] += n;
            acc[i2] += n;
        }
        for (v, n) in self.vertices.iter_mut().zip(acc.iter()) {
            v.normal = n.normalize_or(Vec3::Y).to_array();
        }
    }

    /// Adds a transformed box with per-face normals (or smoothable via shared corners if desired).
    pub fn add_box(
        &mut self,
        center: Vec3,
        half: Vec3,
        rot: Quat,
        color: Vec4,
        mat: MaterialId,
        wind_base: f32,
        wind_top: f32,
    ) {
        let faces: [(Vec3, Vec3, Vec3); 6] = [
            (Vec3::X, Vec3::Y, Vec3::Z),
            (Vec3::NEG_X, Vec3::Y, Vec3::NEG_Z),
            (Vec3::Y, Vec3::NEG_Z, Vec3::X),
            (Vec3::NEG_Y, Vec3::Z, Vec3::X),
            (Vec3::Z, Vec3::Y, Vec3::NEG_X),
            (Vec3::NEG_Z, Vec3::Y, Vec3::X),
        ];

        for (n_loc, up_loc, right_loc) in faces {
            let n_w = rot * n_loc;
            let corners = [
                n_loc * half + (-right_loc - up_loc) * half,
                n_loc * half + (right_loc - up_loc) * half,
                n_loc * half + (right_loc + up_loc) * half,
                n_loc * half + (-right_loc + up_loc) * half,
            ];
            let uvs = [Vec2::ZERO, Vec2::X, Vec2::ONE, Vec2::Y];
            let mut ids = [0u32; 4];
            for i in 0..4 {
                let p = center + rot * corners[i];
                let t = ((corners[i].y + half.y) / (2.0 * half.y.max(0.001))).clamp(0.0, 1.0);
                let wind = wind_base + (wind_top - wind_base) * t;
                ids[i] = self.push_vert(p, n_w, color, uvs[i], wind, mat);
            }
            self.push_quad(ids[0], ids[1], ids[2], ids[3]);
        }
    }

    /// Adds a smooth tapered cylinder / frustum along local +Y from `y0` to `y1`.
    pub fn add_tapered_cyl(
        &mut self,
        origin: Vec3,
        rot: Quat,
        y0: f32,
        y1: f32,
        r0: f32,
        r1: f32,
        segs: usize,
        color: Vec4,
        mat: MaterialId,
        wind0: f32,
        wind1: f32,
    ) {
        let base_idx = self.vertices.len() as u32;
        let dy = (y1 - y0).max(0.001);
        let slope_y = (r0 - r1) / dy;

        for s in 0..=segs {
            let u = s as f32 / segs as f32;
            let ang = u * TAU;
            let (sa, ca) = ang.sin_cos();
            let dir = Vec3::new(ca, 0.0, sa);
            let n = rot * Vec3::new(ca, slope_y, sa).normalize();

            let p0 = origin + rot * (Vec3::Y * y0 + dir * r0);
            let p1 = origin + rot * (Vec3::Y * y1 + dir * r1);

            self.push_vert(p0, n, color, Vec2::new(u, 0.0), wind0, mat);
            self.push_vert(p1, n, color, Vec2::new(u, 1.0), wind1, mat);
        }

        for s in 0..segs {
            let i0 = base_idx + (s as u32) * 2;
            let i1 = i0 + 1;
            let i2 = i0 + 2;
            let i3 = i0 + 3;
            self.push_tri(i0, i2, i1);
            self.push_tri(i1, i2, i3);
        }

        // Caps
        if r0 > 0.002 {
            let c0 = self.push_vert(origin + rot * (Vec3::Y * y0), rot * Vec3::NEG_Y, color, Vec2::splat(0.5), wind0, mat);
            for s in 0..segs {
                let a0 = base_idx + (s as u32) * 2;
                let a1 = base_idx + ((s + 1) as u32) * 2;
                self.push_tri(c0, a0, a1);
            }
        }
        if r1 > 0.002 {
            let c1 = self.push_vert(origin + rot * (Vec3::Y * y1), rot * Vec3::Y, color, Vec2::splat(0.5), wind1, mat);
            for s in 0..segs {
                let a0 = base_idx + (s as u32) * 2 + 1;
                let a1 = base_idx + ((s + 1) as u32) * 2 + 1;
                self.push_tri(c1, a1, a0);
            }
        }
    }

    /// Adds a smooth ellipsoid/sphere with optional wind weight.
    pub fn add_ellipsoid(
        &mut self,
        center: Vec3,
        radii: Vec3,
        rot: Quat,
        rings: usize,
        segs: usize,
        color: Vec4,
        mat: MaterialId,
        wind: f32,
    ) {
        let base_idx = self.vertices.len() as u32;
        for r in 0..=rings {
            let v = r as f32 / rings as f32;
            let phi = v * PI;
            let sp = phi.sin();
            let cp = phi.cos();
            for s in 0..=segs {
                let u = s as f32 / segs as f32;
                let theta = u * TAU;
                let st = theta.sin();
                let ct = theta.cos();
                let unit = Vec3::new(sp * ct, cp, sp * st);
                let p = center + rot * (unit * radii);
                let n = rot * (unit / radii.max(Vec3::splat(0.001))).normalize();
                self.push_vert(p, n, color, Vec2::new(u, v), wind, mat);
            }
        }
        let stride = (segs + 1) as u32;
        for r in 0..rings {
            for s in 0..segs {
                let i0 = base_idx + r as u32 * stride + s as u32;
                let i1 = i0 + 1;
                let i2 = i0 + stride;
                let i3 = i2 + 1;
                self.push_tri(i0, i1, i2);
                self.push_tri(i1, i3, i2);
            }
        }
    }

    /// Adds a pitched gable roof prism centered at `center` along Z length `len`, X width `width`, height `h`.
    pub fn add_gable_roof(
        &mut self,
        center: Vec3,
        width: f32,
        height: f32,
        len: f32,
        rot: Quat,
        color: Vec4,
        mat: MaterialId,
    ) {
        let hw = width * 0.5;
        let hl = len * 0.5;
        let ridge = Vec3::new(0.0, height, 0.0);
        let bl = Vec3::new(-hw, 0.0, -hl);
        let br = Vec3::new(hw, 0.0, -hl);
        let fl = Vec3::new(-hw, 0.0, hl);
        let fr = Vec3::new(hw, 0.0, hl);
        let rb = ridge + Vec3::new(0.0, 0.0, -hl);
        let rf = ridge + Vec3::new(0.0, 0.0, hl);

        let mut add_face = |pts: [Vec3; 3]| {
            let n = rot * (pts[1] - pts[0]).cross(pts[2] - pts[0]).normalize();
            let a = self.push_vert(center + rot * pts[0], n, color, Vec2::ZERO, 0.0, mat);
            let b = self.push_vert(center + rot * pts[1], n, color, Vec2::X, 0.0, mat);
            let c = self.push_vert(center + rot * pts[2], n, color, Vec2::Y, 0.0, mat);
            self.push_tri(a, b, c);
        };

        // Left slope
        add_face([bl, fl, rf]);
        add_face([bl, rf, rb]);
        // Right slope
        add_face([br, rb, rf]);
        add_face([br, rf, fr]);
        // Front/back gables
        add_face([bl, rb, br]);
        add_face([fl, fr, rf]);
    }

    pub fn upload(&self, gl: &glow::Context) -> Result<GpuMesh, String> {
        GpuMesh::upload(gl, &self.vertices, &self.indices)
    }
}

/// Builds a subdivided heightmap terrain mesh using caller-supplied `(height, color)` evaluator.
pub fn build_terrain_mesh(
    gl: &glow::Context,
    half_extent: f32,
    grid_res: usize,
    eval: impl Fn(f32, f32) -> (f32, Vec4),
) -> Result<GpuMesh, String> {
    let mut mb = MeshBuilder::new();
    let step = (half_extent * 2.0) / grid_res as f32;
    for z in 0..=grid_res {
        let wz = -half_extent + z as f32 * step;
        for x in 0..=grid_res {
            let wx = -half_extent + x as f32 * step;
            let (h, col) = eval(wx, wz);
            mb.push_vert(
                Vec3::new(wx, h, wz),
                Vec3::Y,
                col,
                Vec2::new(x as f32 / grid_res as f32, z as f32 / grid_res as f32),
                0.0,
                MaterialId::Terrain,
            );
        }
    }
    let stride = (grid_res + 1) as u32;
    for z in 0..grid_res {
        for x in 0..grid_res {
            let i0 = z as u32 * stride + x as u32;
            let i1 = i0 + 1;
            let i2 = i0 + stride;
            let i3 = i2 + 1;
            mb.push_tri(i0, i2, i1);
            mb.push_tri(i1, i2, i3);
        }
    }
    mb.recompute_normals();
    mb.upload(gl)
}

/// Builds a dense ocean surface plane for Gerstner vertex wave displacement.
pub fn build_ocean_mesh(gl: &glow::Context, half_extent: f32, grid_res: usize) -> Result<GpuMesh, String> {
    let mut mb = MeshBuilder::new();
    let step = (half_extent * 2.0) / grid_res as f32;
    for z in 0..=grid_res {
        let wz = -half_extent + z as f32 * step;
        for x in 0..=grid_res {
            let wx = -half_extent + x as f32 * step;
            mb.push_vert(
                Vec3::new(wx, 0.0, wz),
                Vec3::Y,
                Vec4::new(0.1, 0.35, 0.55, 0.95),
                Vec2::new(x as f32 / grid_res as f32, z as f32 / grid_res as f32),
                0.0,
                MaterialId::Terrain,
            );
        }
    }
    let stride = (grid_res + 1) as u32;
    for z in 0..grid_res {
        for x in 0..grid_res {
            let i0 = z as u32 * stride + x as u32;
            let i1 = i0 + 1;
            let i2 = i0 + stride;
            let i3 = i2 + 1;
            mb.push_tri(i0, i2, i1);
            mb.push_tri(i1, i2, i3);
        }
    }
    mb.upload(gl)
}

/// Inward-facing unit sky dome sphere.
pub fn build_sky_sphere(gl: &glow::Context) -> Result<GpuMesh, String> {
    let mut mb = MeshBuilder::new();
    let rings = 20;
    let segs = 32;
    for r in 0..=rings {
        let v = r as f32 / rings as f32;
        let phi = v * PI;
        for s in 0..=segs {
            let u = s as f32 / segs as f32;
            let theta = u * TAU;
            let p = Vec3::new(phi.sin() * theta.cos(), phi.cos(), phi.sin() * theta.sin());
            mb.push_vert(p, -p, Vec4::ONE, Vec2::new(u, v), 0.0, MaterialId::Emissive);
        }
    }
    let stride = (segs + 1) as u32;
    for r in 0..rings {
        for s in 0..segs {
            let i0 = r as u32 * stride + s as u32;
            let i1 = i0 + 1;
            let i2 = i0 + stride;
            let i3 = i2 + 1;
            mb.push_tri(i0, i2, i1);
            mb.push_tri(i1, i2, i3);
        }
    }
    mb.upload(gl)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum HairStyle {
    SurajBoy,
    SurajWarrior,
    SurajPeace,
    Rohit,
    Vardhan,
    ShlokParmar,
    Raj,
    SangithaGracious,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum MeshKind {
    // Character articulated parts
    CharHead,
    CharTorso,
    CharLimb,
    CharCloak,
    CharHair(HairStyle),

    // Weapons & Tools
    Dagger,
    Longsword,
    PracticeSword,
    VikingShield,
    WoodAxe,
    FarmHoe,
    WateringCan,
    Scythe,

    // Architecture & Props
    Longhouse,
    BurningLonghouse,
    Barn,
    WindmillTower,
    WindmillBlades,
    Pier,
    Campfire,
    Brazier,
    Crate,
    Boulder,
    Iceberg,

    // Trees & Foliage
    PineTree,
    OakTree,
    BlossomTree,
    GrassTuft,
    CropStage0,
    CropStage1,
    CropStage2,
    CropStage3,

    // Longship construction stages + full Drakkar
    BoatStage1,
    BoatStage2,
    BoatStage3,
    BoatStage4,
    RaiderDrakkar,
}

pub struct MeshLibrary {
    meshes: Vec<(MeshKind, GpuMesh)>,
    pub sky_dome: GpuMesh,
}

impl MeshLibrary {
    pub fn build(gl: &glow::Context) -> Result<Self, String> {
        let sky_dome = build_sky_sphere(gl)?;
        let kinds = [
            MeshKind::CharHead,
            MeshKind::CharTorso,
            MeshKind::CharLimb,
            MeshKind::CharCloak,
            MeshKind::CharHair(HairStyle::SurajBoy),
            MeshKind::CharHair(HairStyle::SurajWarrior),
            MeshKind::CharHair(HairStyle::SurajPeace),
            MeshKind::CharHair(HairStyle::Rohit),
            MeshKind::CharHair(HairStyle::Vardhan),
            MeshKind::CharHair(HairStyle::ShlokParmar),
            MeshKind::CharHair(HairStyle::Raj),
            MeshKind::CharHair(HairStyle::SangithaGracious),
            MeshKind::Dagger,
            MeshKind::Longsword,
            MeshKind::PracticeSword,
            MeshKind::VikingShield,
            MeshKind::WoodAxe,
            MeshKind::FarmHoe,
            MeshKind::WateringCan,
            MeshKind::Scythe,
            MeshKind::Longhouse,
            MeshKind::BurningLonghouse,
            MeshKind::Barn,
            MeshKind::WindmillTower,
            MeshKind::WindmillBlades,
            MeshKind::Pier,
            MeshKind::Campfire,
            MeshKind::Brazier,
            MeshKind::Crate,
            MeshKind::Boulder,
            MeshKind::Iceberg,
            MeshKind::PineTree,
            MeshKind::OakTree,
            MeshKind::BlossomTree,
            MeshKind::GrassTuft,
            MeshKind::CropStage0,
            MeshKind::CropStage1,
            MeshKind::CropStage2,
            MeshKind::CropStage3,
            MeshKind::BoatStage1,
            MeshKind::BoatStage2,
            MeshKind::BoatStage3,
            MeshKind::BoatStage4,
            MeshKind::RaiderDrakkar,
        ];

        let mut meshes = Vec::with_capacity(kinds.len());
        for kind in kinds {
            let gpu = build_kind_mesh(gl, kind)?;
            meshes.push((kind, gpu));
        }

        Ok(Self { meshes, sky_dome })
    }

    pub fn get(&self, kind: MeshKind) -> &GpuMesh {
        self.meshes
            .iter()
            .find(|(k, _)| *k == kind)
            .map(|(_, m)| m)
            .expect("All MeshKind variants registered")
    }

    pub unsafe fn destroy(&self, gl: &glow::Context) {
        self.sky_dome.destroy(gl);
        for (_, m) in &self.meshes {
            m.destroy(gl);
        }
    }
}

fn build_kind_mesh(gl: &glow::Context, kind: MeshKind) -> Result<GpuMesh, String> {
    let mut mb = MeshBuilder::new();
    match kind {
        MeshKind::CharHead => {
            mb.add_ellipsoid(
                Vec3::ZERO,
                Vec3::new(0.21, 0.24, 0.22),
                Quat::IDENTITY,
                10,
                14,
                Vec4::ONE,
                MaterialId::Skin,
                0.0,
            );
            // Nose ridge for anime profile silhouette
            mb.add_ellipsoid(
                Vec3::new(0.0, -0.02, 0.21),
                Vec3::new(0.03, 0.04, 0.04),
                Quat::IDENTITY,
                4,
                6,
                Vec4::ONE,
                MaterialId::Skin,
                0.0,
            );
            // Expressive dark anime eyes
            let eye_col = Vec4::new(0.08, 0.07, 0.09, 1.0);
            mb.add_box(Vec3::new(-0.075, 0.02, 0.195), Vec3::new(0.032, 0.022, 0.015), Quat::IDENTITY, eye_col, MaterialId::Cloth, 0.0, 0.0);
            mb.add_box(Vec3::new(0.075, 0.02, 0.195), Vec3::new(0.032, 0.022, 0.015), Quat::IDENTITY, eye_col, MaterialId::Cloth, 0.0, 0.0);
        }
        MeshKind::CharTorso => {
            // Broad Nordic/anime tunic + leather belt
            mb.add_tapered_cyl(Vec3::ZERO, Quat::IDENTITY, 0.0, 0.68, 0.21, 0.27, 12, Vec4::ONE, MaterialId::Cloth, 0.0, 0.02);
            // Fur/leather shoulder collar
            mb.add_tapered_cyl(Vec3::ZERO, Quat::IDENTITY, 0.56, 0.72, 0.28, 0.22, 12, Vec4::new(0.75, 0.65, 0.52, 1.0), MaterialId::Cloth, 0.0, 0.05);
            // Waist belt
            mb.add_tapered_cyl(Vec3::ZERO, Quat::IDENTITY, 0.08, 0.17, 0.225, 0.225, 12, Vec4::new(0.28, 0.18, 0.11, 1.0), MaterialId::Timber, 0.0, 0.0);
        }
        MeshKind::CharLimb => {
            mb.add_tapered_cyl(Vec3::ZERO, Quat::IDENTITY, -0.45, 0.0, 0.065, 0.085, 8, Vec4::ONE, MaterialId::Cloth, 0.0, 0.0);
        }
        MeshKind::CharCloak => {
            // Sweeping Norse mantle hanging backward with wind sway
            mb.add_box(
                Vec3::new(0.0, -0.42, -0.14),
                Vec3::new(0.28, 0.45, 0.03),
                Quat::from_rotation_x(0.14),
                Vec4::ONE,
                MaterialId::Cloth,
                0.28,
                0.02,
            );
        }
        MeshKind::CharHair(style) => build_hair_mesh(&mut mb, style),

        MeshKind::Dagger => {
            // Hilt + crossguard + Norse dagger blade
            mb.add_tapered_cyl(Vec3::ZERO, Quat::IDENTITY, -0.14, 0.02, 0.024, 0.028, 8, Vec4::new(0.32, 0.19, 0.10, 1.0), MaterialId::Timber, 0.0, 0.0);
            mb.add_box(Vec3::new(0.0, 0.03, 0.0), Vec3::new(0.09, 0.018, 0.025), Quat::IDENTITY, Vec4::new(0.76, 0.62, 0.28, 1.0), MaterialId::Steel, 0.0, 0.0);
            mb.add_tapered_cyl(Vec3::ZERO, Quat::IDENTITY, 0.04, 0.54, 0.036, 0.004, 6, Vec4::new(0.82, 0.86, 0.92, 1.0), MaterialId::Steel, 0.0, 0.0);
        }
        MeshKind::Longsword => {
            mb.add_tapered_cyl(Vec3::ZERO, Quat::IDENTITY, -0.22, 0.02, 0.026, 0.03, 8, Vec4::new(0.28, 0.14, 0.12, 1.0), MaterialId::Timber, 0.0, 0.0);
            mb.add_box(Vec3::new(0.0, 0.03, 0.0), Vec3::new(0.15, 0.022, 0.03), Quat::IDENTITY, Vec4::new(0.75, 0.62, 0.30, 1.0), MaterialId::Steel, 0.0, 0.0);
            mb.add_tapered_cyl(Vec3::ZERO, Quat::IDENTITY, 0.05, 1.08, 0.048, 0.006, 6, Vec4::new(0.86, 0.89, 0.95, 1.0), MaterialId::Steel, 0.0, 0.0);
        }
        MeshKind::PracticeSword => {
            mb.add_tapered_cyl(Vec3::ZERO, Quat::IDENTITY, -0.15, 0.02, 0.024, 0.024, 8, Vec4::new(0.42, 0.27, 0.15, 1.0), MaterialId::Timber, 0.0, 0.0);
            mb.add_box(Vec3::new(0.0, 0.03, 0.0), Vec3::new(0.10, 0.018, 0.024), Quat::IDENTITY, Vec4::new(0.55, 0.36, 0.19, 1.0), MaterialId::Timber, 0.0, 0.0);
            mb.add_tapered_cyl(Vec3::ZERO, Quat::IDENTITY, 0.05, 0.72, 0.035, 0.018, 6, Vec4::new(0.68, 0.49, 0.29, 1.0), MaterialId::Timber, 0.0, 0.0);
        }
        MeshKind::VikingShield => {
            let rot = Quat::from_rotation_x(PI * 0.5);
            mb.add_tapered_cyl(Vec3::ZERO, rot, -0.03, 0.03, 0.44, 0.44, 16, Vec4::new(0.62, 0.16, 0.14, 1.0), MaterialId::Timber, 0.0, 0.0);
            mb.add_tapered_cyl(Vec3::ZERO, rot, -0.035, 0.035, 0.46, 0.46, 16, Vec4::new(0.45, 0.48, 0.52, 1.0), MaterialId::Steel, 0.0, 0.0);
            mb.add_ellipsoid(Vec3::new(0.0, 0.0, 0.04), Vec3::new(0.11, 0.11, 0.08), Quat::IDENTITY, 6, 10, Vec4::new(0.72, 0.75, 0.80, 1.0), MaterialId::Steel, 0.0);
        }
        MeshKind::WoodAxe => {
            mb.add_tapered_cyl(Vec3::ZERO, Quat::IDENTITY, -0.18, 0.72, 0.025, 0.022, 8, Vec4::new(0.46, 0.28, 0.15, 1.0), MaterialId::Timber, 0.0, 0.0);
            mb.add_box(Vec3::new(0.08, 0.65, 0.0), Vec3::new(0.12, 0.09, 0.022), Quat::IDENTITY, Vec4::new(0.75, 0.79, 0.84, 1.0), MaterialId::Steel, 0.0, 0.0);
        }
        MeshKind::FarmHoe => {
            mb.add_tapered_cyl(Vec3::ZERO, Quat::IDENTITY, -0.20, 0.95, 0.022, 0.022, 8, Vec4::new(0.54, 0.35, 0.18, 1.0), MaterialId::Timber, 0.0, 0.0);
            mb.add_box(Vec3::new(0.0, 0.90, 0.12), Vec3::new(0.09, 0.02, 0.12), Quat::from_rotation_x(0.35), Vec4::new(0.62, 0.65, 0.70, 1.0), MaterialId::Steel, 0.0, 0.0);
        }
        MeshKind::WateringCan => {
            mb.add_tapered_cyl(Vec3::ZERO, Quat::IDENTITY, 0.0, 0.28, 0.13, 0.11, 10, Vec4::new(0.36, 0.52, 0.62, 1.0), MaterialId::Steel, 0.0, 0.0);
            mb.add_tapered_cyl(Vec3::new(0.0, 0.14, 0.11), Quat::from_rotation_x(0.85), 0.0, 0.26, 0.025, 0.04, 8, Vec4::new(0.36, 0.52, 0.62, 1.0), MaterialId::Steel, 0.0, 0.0);
        }
        MeshKind::Scythe => {
            mb.add_tapered_cyl(Vec3::ZERO, Quat::IDENTITY, -0.20, 1.05, 0.024, 0.022, 8, Vec4::new(0.48, 0.30, 0.16, 1.0), MaterialId::Timber, 0.0, 0.0);
            mb.add_box(Vec3::new(0.18, 0.98, 0.06), Vec3::new(0.24, 0.025, 0.045), Quat::from_rotation_z(-0.22), Vec4::new(0.82, 0.85, 0.90, 1.0), MaterialId::Steel, 0.0, 0.0);
        }

        MeshKind::Longhouse => build_longhouse(&mut mb, false),
        MeshKind::BurningLonghouse => build_longhouse(&mut mb, true),
        MeshKind::Barn => build_barn(&mut mb),
        MeshKind::WindmillTower => build_windmill_tower(&mut mb),
        MeshKind::WindmillBlades => build_windmill_blades(&mut mb),
        MeshKind::Pier => build_pier(&mut mb),
        MeshKind::Campfire => build_campfire(&mut mb, 1.0),
        MeshKind::Brazier => build_campfire(&mut mb, 1.45),
        MeshKind::Crate => {
            mb.add_box(Vec3::new(0.0, 0.42, 0.0), Vec3::splat(0.42), Quat::IDENTITY, Vec4::new(0.55, 0.36, 0.20, 1.0), MaterialId::Timber, 0.0, 0.0);
            mb.add_box(Vec3::new(0.0, 0.42, 0.0), Vec3::new(0.44, 0.07, 0.44), Quat::IDENTITY, Vec4::new(0.35, 0.37, 0.42, 1.0), MaterialId::Steel, 0.0, 0.0);
        }
        MeshKind::Boulder => {
            mb.add_ellipsoid(Vec3::new(0.0, 0.55, 0.0), Vec3::new(1.1, 0.82, 0.95), Quat::from_rotation_y(0.5), 5, 7, Vec4::new(0.40, 0.42, 0.45, 1.0), MaterialId::Stone, 0.0);
            mb.add_ellipsoid(Vec3::new(0.65, 0.32, 0.35), Vec3::new(0.55, 0.45, 0.52), Quat::from_rotation_z(0.2), 4, 6, Vec4::new(0.35, 0.37, 0.40, 1.0), MaterialId::Stone, 0.0);
        }
        MeshKind::Iceberg => {
            mb.add_tapered_cyl(Vec3::ZERO, Quat::from_rotation_y(0.4), -1.0, 4.2, 3.2, 0.5, 6, Vec4::new(0.78, 0.90, 0.98, 1.0), MaterialId::Stone, 0.0, 0.0);
            mb.add_tapered_cyl(Vec3::new(1.4, 0.0, 0.9), Quat::from_rotation_z(0.18), -1.0, 2.8, 2.0, 0.3, 5, Vec4::new(0.70, 0.85, 0.95, 1.0), MaterialId::Stone, 0.0, 0.0);
        }

        MeshKind::PineTree => {
            mb.add_tapered_cyl(Vec3::ZERO, Quat::IDENTITY, 0.0, 3.8, 0.34, 0.14, 8, Vec4::new(0.34, 0.22, 0.14, 1.0), MaterialId::Timber, 0.0, 0.06);
            mb.add_tapered_cyl(Vec3::ZERO, Quat::IDENTITY, 1.7, 4.1, 1.75, 0.22, 9, Vec4::new(0.13, 0.31, 0.18, 1.0), MaterialId::Foliage, 0.08, 0.25);
            mb.add_tapered_cyl(Vec3::ZERO, Quat::IDENTITY, 3.1, 5.4, 1.35, 0.16, 9, Vec4::new(0.16, 0.37, 0.21, 1.0), MaterialId::Foliage, 0.18, 0.40);
            mb.add_tapered_cyl(Vec3::ZERO, Quat::IDENTITY, 4.4, 6.5, 0.92, 0.03, 9, Vec4::new(0.20, 0.42, 0.24, 1.0), MaterialId::Foliage, 0.32, 0.55);
        }
        MeshKind::OakTree => {
            mb.add_tapered_cyl(Vec3::ZERO, Quat::IDENTITY, 0.0, 2.8, 0.42, 0.24, 8, Vec4::new(0.38, 0.25, 0.16, 1.0), MaterialId::Timber, 0.0, 0.05);
            mb.add_ellipsoid(Vec3::new(0.0, 3.6, 0.0), Vec3::new(1.9, 1.5, 1.8), Quat::IDENTITY, 7, 10, Vec4::new(0.22, 0.48, 0.20, 1.0), MaterialId::Foliage, 0.25);
            mb.add_ellipsoid(Vec3::new(1.0, 3.1, 0.5), Vec3::new(1.2, 1.05, 1.2), Quat::IDENTITY, 6, 8, Vec4::new(0.27, 0.54, 0.23, 1.0), MaterialId::Foliage, 0.35);
            mb.add_ellipsoid(Vec3::new(-0.9, 3.2, -0.4), Vec3::new(1.25, 1.0, 1.15), Quat::IDENTITY, 6, 8, Vec4::new(0.19, 0.44, 0.18, 1.0), MaterialId::Foliage, 0.32);
        }
        MeshKind::BlossomTree => {
            mb.add_tapered_cyl(Vec3::ZERO, Quat::IDENTITY, 0.0, 2.7, 0.36, 0.20, 8, Vec4::new(0.32, 0.20, 0.16, 1.0), MaterialId::Timber, 0.0, 0.05);
            mb.add_ellipsoid(Vec3::new(0.0, 3.5, 0.0), Vec3::new(2.0, 1.35, 1.9), Quat::IDENTITY, 7, 10, Vec4::new(0.95, 0.65, 0.74, 1.0), MaterialId::Foliage, 0.30);
            mb.add_ellipsoid(Vec3::new(1.05, 3.0, -0.4), Vec3::new(1.2, 0.95, 1.2), Quat::IDENTITY, 6, 8, Vec4::new(0.98, 0.76, 0.82, 1.0), MaterialId::Foliage, 0.38);
            mb.add_ellipsoid(Vec3::new(-0.95, 3.1, 0.5), Vec3::new(1.15, 0.95, 1.15), Quat::IDENTITY, 6, 8, Vec4::new(0.90, 0.56, 0.68, 1.0), MaterialId::Foliage, 0.35);
        }
        MeshKind::GrassTuft => {
            for i in 0..5 {
                let ang = i as f32 * (TAU / 5.0);
                let off = Vec3::new(ang.cos() * 0.18, 0.0, ang.sin() * 0.18);
                let rot = Quat::from_rotation_y(ang) * Quat::from_rotation_z(0.18);
                mb.add_tapered_cyl(off, rot, 0.0, 0.62, 0.055, 0.005, 4, Vec4::new(0.32, 0.56, 0.24, 1.0), MaterialId::Foliage, 0.0, 0.85);
            }
        }
        MeshKind::CropStage0 => {
            mb.add_box(Vec3::new(0.0, 0.05, 0.0), Vec3::new(0.92, 0.06, 0.92), Quat::IDENTITY, Vec4::new(0.24, 0.15, 0.09, 1.0), MaterialId::TilledSoil, 0.0, 0.0);
        }
        MeshKind::CropStage1 => {
            mb.add_box(Vec3::new(0.0, 0.05, 0.0), Vec3::new(0.92, 0.06, 0.92), Quat::IDENTITY, Vec4::new(0.22, 0.14, 0.09, 1.0), MaterialId::TilledSoil, 0.0, 0.0);
            for gx in [-0.45, 0.0, 0.45] {
                for gz in [-0.45, 0.0, 0.45] {
                    mb.add_tapered_cyl(Vec3::new(gx, 0.08, gz), Quat::IDENTITY, 0.0, 0.28, 0.04, 0.01, 4, Vec4::new(0.36, 0.72, 0.25, 1.0), MaterialId::Foliage, 0.0, 0.35);
                }
            }
        }
        MeshKind::CropStage2 => {
            mb.add_box(Vec3::new(0.0, 0.05, 0.0), Vec3::new(0.92, 0.06, 0.92), Quat::IDENTITY, Vec4::new(0.22, 0.14, 0.09, 1.0), MaterialId::TilledSoil, 0.0, 0.0);
            for gx in [-0.52, -0.17, 0.17, 0.52] {
                for gz in [-0.45, 0.0, 0.45] {
                    mb.add_tapered_cyl(Vec3::new(gx, 0.08, gz), Quat::IDENTITY, 0.0, 0.65, 0.045, 0.012, 4, Vec4::new(0.42, 0.76, 0.26, 1.0), MaterialId::Foliage, 0.0, 0.65);
                }
            }
        }
        MeshKind::CropStage3 => {
            mb.add_box(Vec3::new(0.0, 0.05, 0.0), Vec3::new(0.92, 0.06, 0.92), Quat::IDENTITY, Vec4::new(0.24, 0.16, 0.10, 1.0), MaterialId::TilledSoil, 0.0, 0.0);
            for gx in [-0.54, -0.18, 0.18, 0.54] {
                for gz in [-0.5, 0.0, 0.5] {
                    mb.add_tapered_cyl(Vec3::new(gx, 0.08, gz), Quat::IDENTITY, 0.0, 0.95, 0.04, 0.015, 4, Vec4::new(0.88, 0.74, 0.22, 1.0), MaterialId::Foliage, 0.0, 0.9);
                    mb.add_ellipsoid(Vec3::new(gx, 0.96, gz), Vec3::new(0.065, 0.16, 0.065), Quat::IDENTITY, 4, 6, Vec4::new(0.98, 0.82, 0.28, 1.0), MaterialId::Foliage, 0.9);
                }
            }
        }

        MeshKind::BoatStage1 => build_longship(&mut mb, 1, false),
        MeshKind::BoatStage2 => build_longship(&mut mb, 2, false),
        MeshKind::BoatStage3 => build_longship(&mut mb, 3, false),
        MeshKind::BoatStage4 => build_longship(&mut mb, 4, false),
        MeshKind::RaiderDrakkar => build_longship(&mut mb, 4, true),
    }
    mb.upload(gl)
}

fn build_hair_mesh(mb: &mut MeshBuilder, style: HairStyle) {
    match style {
        HairStyle::SurajBoy => {
            let col = Vec4::new(0.62, 0.44, 0.20, 1.0); // Thorfinn-like dirty blonde/warm brown
            mb.add_ellipsoid(Vec3::new(0.0, 0.05, -0.02), Vec3::new(0.225, 0.22, 0.23), Quat::IDENTITY, 7, 10, col, MaterialId::Cloth, 0.05);
            for (ang, tilt) in [(-0.5, 0.4), (0.0, 0.35), (0.5, 0.4), (-1.1, 0.5), (1.1, 0.5)] {
                let q = Quat::from_rotation_y(ang) * Quat::from_rotation_x(tilt);
                mb.add_tapered_cyl(Vec3::new(0.0, 0.12, 0.0), q, 0.0, 0.28, 0.075, 0.008, 6, col, MaterialId::Cloth, 0.02, 0.18);
            }
        }
        HairStyle::SurajWarrior => {
            let col = Vec4::new(0.56, 0.40, 0.18, 1.0);
            mb.add_ellipsoid(Vec3::new(0.0, 0.04, -0.03), Vec3::new(0.23, 0.23, 0.24), Quat::IDENTITY, 7, 10, col, MaterialId::Cloth, 0.05);
            for (ang, tilt) in [(-0.7, 0.55), (-0.2, 0.65), (0.25, 0.62), (0.75, 0.55), (-1.4, 0.6), (1.4, 0.6), (3.1, 0.5)] {
                let q = Quat::from_rotation_y(ang) * Quat::from_rotation_x(tilt);
                mb.add_tapered_cyl(Vec3::new(0.0, 0.10, 0.0), q, 0.0, 0.35, 0.08, 0.006, 6, col, MaterialId::Cloth, 0.05, 0.28);
            }
        }
        HairStyle::SurajPeace => {
            let col = Vec4::new(0.50, 0.35, 0.16, 1.0);
            mb.add_ellipsoid(Vec3::new(0.0, 0.05, -0.02), Vec3::new(0.225, 0.22, 0.23), Quat::IDENTITY, 7, 10, col, MaterialId::Cloth, 0.02);
            // Swept peaceful locks + cloth headband
            mb.add_tapered_cyl(Vec3::ZERO, Quat::IDENTITY, 0.08, 0.14, 0.225, 0.225, 12, Vec4::new(0.75, 0.62, 0.42, 1.0), MaterialId::Cloth, 0.0, 0.0);
            mb.add_tapered_cyl(Vec3::new(0.0, 0.05, -0.22), Quat::from_rotation_x(-0.9), 0.0, 0.24, 0.06, 0.01, 6, col, MaterialId::Cloth, 0.05, 0.2);
        }
        HairStyle::Rohit => {
            let col = Vec4::new(0.20, 0.16, 0.14, 1.0);
            mb.add_ellipsoid(Vec3::new(0.0, 0.05, -0.03), Vec3::new(0.23, 0.23, 0.25), Quat::IDENTITY, 7, 10, col, MaterialId::Cloth, 0.04);
            // Noble swept mane + rugged beard
            mb.add_tapered_cyl(Vec3::new(0.0, 0.02, -0.20), Quat::from_rotation_x(-0.65), 0.0, 0.32, 0.12, 0.04, 8, col, MaterialId::Cloth, 0.04, 0.2);
            mb.add_tapered_cyl(Vec3::new(0.0, -0.22, 0.12), Quat::from_rotation_x(0.22), 0.0, 0.18, 0.06, 0.13, 8, col, MaterialId::Cloth, 0.0, 0.0);
        }
        HairStyle::Vardhan => {
            let col = Vec4::new(0.78, 0.72, 0.56, 1.0); // Askeladd-style silver-blonde
            mb.add_ellipsoid(Vec3::new(0.0, 0.05, -0.02), Vec3::new(0.225, 0.21, 0.23), Quat::IDENTITY, 7, 10, col, MaterialId::Cloth, 0.03);
            mb.add_tapered_cyl(Vec3::new(0.0, -0.18, 0.14), Quat::from_rotation_x(0.15), 0.0, 0.13, 0.04, 0.09, 8, col, MaterialId::Cloth, 0.0, 0.0);
        }
        HairStyle::ShlokParmar => {
            let col = Vec4::new(0.16, 0.12, 0.14, 1.0); // Long lustrous dark raven hair
            mb.add_ellipsoid(Vec3::new(0.0, 0.04, -0.03), Vec3::new(0.235, 0.23, 0.24), Quat::IDENTITY, 8, 12, col, MaterialId::Cloth, 0.04);
            // Flowing braid down the back + warm gold hairpin
            mb.add_tapered_cyl(Vec3::new(0.0, -0.45, -0.22), Quat::from_rotation_x(0.12), 0.0, 0.58, 0.06, 0.11, 8, col, MaterialId::Cloth, 0.22, 0.04);
            mb.add_box(Vec3::new(0.14, 0.12, 0.08), Vec3::new(0.04, 0.025, 0.06), Quat::IDENTITY, Vec4::new(0.95, 0.76, 0.25, 1.0), MaterialId::Steel, 0.0, 0.0);
        }
        HairStyle::Raj => {
            let col = Vec4::new(0.26, 0.18, 0.13, 1.0);
            mb.add_ellipsoid(Vec3::new(0.0, 0.05, -0.02), Vec3::new(0.225, 0.22, 0.23), Quat::IDENTITY, 6, 10, col, MaterialId::Cloth, 0.05);
            for (ang, tilt) in [(-0.5, 0.45), (0.0, 0.4), (0.5, 0.45)] {
                let q = Quat::from_rotation_y(ang) * Quat::from_rotation_x(tilt);
                mb.add_tapered_cyl(Vec3::new(0.0, 0.12, 0.0), q, 0.0, 0.24, 0.07, 0.01, 5, col, MaterialId::Cloth, 0.05, 0.2);
            }
        }
        HairStyle::SangithaGracious => {
            let col = Vec4::new(0.18, 0.13, 0.14, 1.0);
            mb.add_ellipsoid(Vec3::new(0.0, 0.05, -0.02), Vec3::new(0.23, 0.22, 0.23), Quat::IDENTITY, 6, 10, col, MaterialId::Cloth, 0.04);
            // Twin side pigtails + spring flower crown
            mb.add_tapered_cyl(Vec3::new(-0.24, -0.15, -0.06), Quat::from_rotation_z(-0.25), 0.0, 0.34, 0.04, 0.07, 6, col, MaterialId::Cloth, 0.2, 0.05);
            mb.add_tapered_cyl(Vec3::new(0.24, -0.15, -0.06), Quat::from_rotation_z(0.25), 0.0, 0.34, 0.04, 0.07, 6, col, MaterialId::Cloth, 0.2, 0.05);
            for i in 0..6 {
                let a = i as f32 * (TAU / 6.0);
                let flower = if i % 2 == 0 {
                    Vec4::new(0.98, 0.56, 0.72, 1.0)
                } else {
                    Vec4::new(0.98, 0.85, 0.32, 1.0)
                };
                mb.add_ellipsoid(Vec3::new(a.cos() * 0.22, 0.17, a.sin() * 0.22), Vec3::splat(0.055), Quat::IDENTITY, 4, 6, flower, MaterialId::Foliage, 0.05);
            }
        }
    }
}

fn build_longhouse(mb: &mut MeshBuilder, burning: bool) {
    let wall_col = if burning {
        Vec4::new(0.16, 0.11, 0.09, 1.0)
    } else {
        Vec4::new(0.46, 0.32, 0.20, 1.0)
    };
    let roof_col = if burning {
        Vec4::new(0.20, 0.13, 0.10, 1.0)
    } else {
        Vec4::new(0.62, 0.52, 0.32, 1.0)
    };
    let stone_col = Vec4::new(0.36, 0.37, 0.40, 1.0);

    // Stone plinth
    mb.add_box(Vec3::new(0.0, 0.25, 0.0), Vec3::new(3.1, 0.25, 4.6), Quat::IDENTITY, stone_col, MaterialId::Stone, 0.0, 0.0);
    // Timber walls
    mb.add_box(Vec3::new(0.0, 1.65, 0.0), Vec3::new(2.9, 1.20, 4.4), Quat::IDENTITY, wall_col, MaterialId::Timber, 0.0, 0.0);
    // Pitched thatch/timber roof
    mb.add_gable_roof(Vec3::new(0.0, 2.75, 0.0), 6.5, 2.3, 9.6, Quat::IDENTITY, roof_col, MaterialId::Timber);
    // Wooden doorway & warm glowing interior hearth window
    mb.add_box(Vec3::new(0.0, 1.15, 4.42), Vec3::new(0.68, 0.95, 0.08), Quat::IDENTITY, Vec4::new(0.24, 0.15, 0.09, 1.0), MaterialId::Timber, 0.0, 0.0);
    let glow_col = if burning {
        Vec4::new(1.2, 0.45, 0.12, 1.0)
    } else {
        Vec4::new(1.0, 0.72, 0.30, 1.0)
    };
    mb.add_box(Vec3::new(1.3, 1.5, 4.43), Vec3::new(0.36, 0.34, 0.06), Quat::IDENTITY, glow_col, MaterialId::Emissive, 0.0, 0.0);
    mb.add_box(Vec3::new(-1.3, 1.5, 4.43), Vec3::new(0.36, 0.34, 0.06), Quat::IDENTITY, glow_col, MaterialId::Emissive, 0.0, 0.0);

    if burning {
        // HDR glowing ember scars along roof ridge
        mb.add_box(Vec3::new(0.0, 4.9, 0.0), Vec3::new(0.45, 0.28, 3.6), Quat::IDENTITY, Vec4::new(1.4, 0.35, 0.08, 1.0), MaterialId::Emissive, 0.0, 0.0);
        mb.add_box(Vec3::new(1.2, 3.6, 1.5), Vec3::new(0.55, 0.22, 1.4), Quat::from_rotation_z(-0.55), Vec4::new(1.3, 0.32, 0.06, 1.0), MaterialId::Emissive, 0.0, 0.0);
    } else {
        // Stone chimney
        mb.add_box(Vec3::new(1.1, 4.2, -1.8), Vec3::new(0.45, 1.1, 0.45), Quat::IDENTITY, stone_col, MaterialId::Stone, 0.0, 0.0);
    }
}

fn build_barn(mb: &mut MeshBuilder) {
    let wall = Vec4::new(0.54, 0.24, 0.18, 1.0);
    let trim = Vec4::new(0.75, 0.66, 0.48, 1.0);
    let roof = Vec4::new(0.36, 0.26, 0.18, 1.0);
    mb.add_box(Vec3::new(0.0, 1.5, 0.0), Vec3::new(2.4, 1.5, 3.2), Quat::IDENTITY, wall, MaterialId::Timber, 0.0, 0.0);
    mb.add_gable_roof(Vec3::new(0.0, 3.0, 0.0), 5.3, 1.8, 6.8, Quat::IDENTITY, roof, MaterialId::Timber);
    mb.add_box(Vec3::new(0.0, 1.25, 3.22), Vec3::new(0.85, 1.15, 0.06), Quat::IDENTITY, trim, MaterialId::Timber, 0.0, 0.0);
}

fn build_windmill_tower(mb: &mut MeshBuilder) {
    mb.add_tapered_cyl(Vec3::ZERO, Quat::IDENTITY, 0.0, 6.4, 1.85, 1.15, 10, Vec4::new(0.50, 0.48, 0.44, 1.0), MaterialId::Stone, 0.0, 0.0);
    mb.add_tapered_cyl(Vec3::ZERO, Quat::IDENTITY, 6.3, 8.2, 1.35, 0.08, 10, Vec4::new(0.46, 0.29, 0.18, 1.0), MaterialId::Timber, 0.0, 0.0);
}

fn build_windmill_blades(mb: &mut MeshBuilder) {
    let wood = Vec4::new(0.42, 0.26, 0.15, 1.0);
    let sail = Vec4::new(0.92, 0.87, 0.74, 1.0);
    mb.add_ellipsoid(Vec3::ZERO, Vec3::splat(0.28), Quat::IDENTITY, 6, 8, wood, MaterialId::Timber, 0.0);
    for i in 0..4 {
        let q = Quat::from_rotation_z(i as f32 * PI * 0.5);
        mb.add_box(q * Vec3::new(0.0, 1.65, 0.0), Vec3::new(0.09, 1.65, 0.06), q, wood, MaterialId::Timber, 0.0, 0.0);
        mb.add_box(q * Vec3::new(0.32, 1.95, 0.04), Vec3::new(0.26, 1.15, 0.02), q, sail, MaterialId::Cloth, 0.05, 0.18);
    }
}

fn build_pier(mb: &mut MeshBuilder) {
    let wood = Vec4::new(0.44, 0.30, 0.18, 1.0);
    let dark_post = Vec4::new(0.28, 0.19, 0.11, 1.0);
    mb.add_box(Vec3::new(0.0, 0.45, 0.0), Vec3::new(1.8, 0.14, 5.2), Quat::IDENTITY, wood, MaterialId::Timber, 0.0, 0.0);
    for x in [-1.55, 1.55] {
        for z in [-4.5, -1.5, 1.5, 4.5] {
            mb.add_tapered_cyl(Vec3::new(x, 0.0, z), Quat::IDENTITY, -1.8, 1.15, 0.15, 0.13, 8, dark_post, MaterialId::Timber, 0.0, 0.0);
        }
    }
}

fn build_campfire(mb: &mut MeshBuilder, scale: f32) {
    let stone = Vec4::new(0.35, 0.36, 0.38, 1.0);
    let wood = Vec4::new(0.26, 0.16, 0.10, 1.0);
    let ember = Vec4::new(1.35, 0.55, 0.12, 1.0);
    for i in 0..8 {
        let a = i as f32 * (TAU / 8.0);
        mb.add_ellipsoid(
            Vec3::new(a.cos() * 0.65 * scale, 0.16 * scale, a.sin() * 0.65 * scale),
            Vec3::splat(0.22 * scale),
            Quat::IDENTITY,
            4,
            6,
            stone,
            MaterialId::Stone,
            0.0,
        );
    }
    for i in 0..4 {
        let q = Quat::from_rotation_y(i as f32 * (PI * 0.25)) * Quat::from_rotation_z(0.55);
        mb.add_tapered_cyl(Vec3::new(0.0, 0.08 * scale, 0.0), q, 0.0, 0.8 * scale, 0.10 * scale, 0.08 * scale, 6, wood, MaterialId::Timber, 0.0, 0.0);
    }
    mb.add_ellipsoid(Vec3::new(0.0, 0.25 * scale, 0.0), Vec3::splat(0.32 * scale), Quat::IDENTITY, 5, 7, ember, MaterialId::Emissive, 0.0);
}

fn build_longship(mb: &mut MeshBuilder, stage: u8, raider: bool) {
    let hull_col = if raider {
        Vec4::new(0.22, 0.15, 0.12, 1.0)
    } else {
        Vec4::new(0.52, 0.34, 0.19, 1.0)
    };
    let dark_wood = Vec4::new(0.30, 0.19, 0.11, 1.0);

    // Stage 1+: Keel & curved stem/stern + structural ribs
    mb.add_box(Vec3::new(0.0, 0.30, 0.0), Vec3::new(0.22, 0.24, 5.2), Quat::IDENTITY, dark_wood, MaterialId::Timber, 0.0, 0.0);
    mb.add_tapered_cyl(Vec3::new(0.0, 0.30, 4.9), Quat::from_rotation_x(0.42), 0.0, 2.5, 0.25, 0.12, 8, dark_wood, MaterialId::Timber, 0.0, 0.0);
    mb.add_tapered_cyl(Vec3::new(0.0, 0.30, -4.9), Quat::from_rotation_x(-0.42), 0.0, 2.2, 0.24, 0.10, 8, dark_wood, MaterialId::Timber, 0.0, 0.0);

    for rz in [-3.4, -2.1, -0.8, 0.5, 1.8, 3.1] {
        let w = 1.65 * (1.0 - (rz / 5.2f32).powi(2) * 0.65);
        mb.add_box(Vec3::new(0.0, 0.55, rz), Vec3::new(w, 0.10, 0.12), Quat::IDENTITY, dark_wood, MaterialId::Timber, 0.0, 0.0);
    }

    if stage < 2 {
        return;
    }

    // Stage 2+: Full clinker hull planking & deck floorboards
    mb.add_box(Vec3::new(0.0, 0.85, 0.0), Vec3::new(1.38, 0.12, 4.1), Quat::IDENTITY, Vec4::new(0.58, 0.42, 0.26, 1.0), MaterialId::Timber, 0.0, 0.0);
    for side in [-1.0_f32, 1.0_f32] {
        for seg in -4..=4 {
            let z = seg as f32 * 0.92;
            let frac = (z / 4.8).abs();
            let x = side * (1.42 * (1.0 - frac * frac * 0.72));
            let yaw = -side * (z * 0.09);
            let q = Quat::from_rotation_y(yaw) * Quat::from_rotation_z(-side * 0.24);
            mb.add_box(Vec3::new(x, 0.96, z), Vec3::new(0.11, 0.58, 0.65), q, hull_col, MaterialId::Timber, 0.0, 0.0);
        }
    }
    // Benches & Rudder oar
    for bz in [-2.0, -0.6, 0.8, 2.2] {
        mb.add_box(Vec3::new(0.0, 1.08, bz), Vec3::new(1.15, 0.07, 0.22), Quat::IDENTITY, dark_wood, MaterialId::Timber, 0.0, 0.0);
    }

    if stage < 3 {
        return;
    }

    // Stage 3+: Tall pine mast & yardarm
    mb.add_tapered_cyl(Vec3::new(0.0, 0.85, 0.3), Quat::IDENTITY, 0.0, 6.2, 0.15, 0.09, 8, dark_wood, MaterialId::Timber, 0.0, 0.02);
    mb.add_box(Vec3::new(0.0, 5.6, 0.38), Vec3::new(2.3, 0.09, 0.09), Quat::IDENTITY, dark_wood, MaterialId::Timber, 0.0, 0.05);

    if stage < 4 {
        return;
    }

    // Stage 4: Full Iconic Vinland Saga Drakkar — Dragon prow, striped billowing square sail, shields!
    let dragon_col = if raider {
        Vec4::new(0.28, 0.14, 0.12, 1.0)
    } else {
        Vec4::new(0.84, 0.66, 0.26, 1.0)
    };
    mb.add_ellipsoid(Vec3::new(0.0, 2.55, 5.95), Vec3::new(0.26, 0.32, 0.42), Quat::from_rotation_x(-0.2), 6, 8, dragon_col, MaterialId::Timber, 0.0);
    mb.add_tapered_cyl(Vec3::new(0.0, 2.75, 5.80), Quat::from_rotation_x(-0.5), 0.0, 0.48, 0.08, 0.01, 5, dragon_col, MaterialId::Timber, 0.0, 0.0);

    // Billowing striped Norse sail with wind animation!
    let stripe_a = if raider {
        Vec4::new(0.68, 0.14, 0.12, 1.0)
    } else {
        Vec4::new(0.88, 0.78, 0.56, 1.0)
    };
    let stripe_b = if raider {
        Vec4::new(0.16, 0.15, 0.16, 1.0)
    } else {
        Vec4::new(0.20, 0.46, 0.62, 1.0)
    };
    for i in 0..5 {
        let sx = -1.7 + i as f32 * 0.85;
        let col = if i % 2 == 0 { stripe_a } else { stripe_b };
        mb.add_box(Vec3::new(sx, 3.85, 0.62), Vec3::new(0.43, 1.75, 0.05), Quat::from_rotation_x(0.08), col, MaterialId::Cloth, 0.38, 0.04);
    }

    // Shields mounted along gunwales
    for side in [-1.0_f32, 1.0_f32] {
        for sz in [-2.2, -0.7, 0.8, 2.3] {
            let scol = if raider {
                Vec4::new(0.45, 0.14, 0.12, 1.0)
            } else {
                Vec4::new(0.28, 0.50, 0.64, 1.0)
            };
            let q = Quat::from_rotation_z(PI * 0.5);
            mb.add_tapered_cyl(Vec3::new(side * 1.44, 1.48, sz), q, -0.04, 0.04, 0.36, 0.36, 10, scol, MaterialId::Timber, 0.0, 0.0);
        }
    }
}
