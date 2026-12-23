//! Safe WebGL2 (`#version 300 es`) 3D Space Renderer (`#![forbid(unsafe_code)]`).
//!
//! Pipeline:
//! 1. Offscreen 4x Hardware-MSAA `RGBA8` + `DEPTH_COMPONENT24` Scene FBO (with single-sample fallback)
//!    - Pass 1a: Ray-cast Cosmic Nebula, Ringed Holiday Planet & Starfield Skybox
//!    - Pass 1b: Opaque `SPMS v2` UV-Textured + Stylized Cartoon Cel/PBR + Nebula-IBL 3D Models
//!    - Pass 1c: Translucent Crystal Canopy / Shield Aura & Additive GPU-Instanced 3D Streaks
//!    - Hardware `blitFramebuffer` MSAA resolve into `scene_tex`
//! 2. Quarter-res Bright-Pass + Separable Gaussian Bloom FBOs
//! 3. Final Composite + Crisp FXAA (Modern HD) + Optional Thomas Grassl NES / Atari 2600 CRT Filter!

use glam::{Mat4, Vec3};
use web_sys::{
    HtmlImageElement, WebGl2RenderingContext as GL, WebGlBuffer, WebGlFramebuffer, WebGlProgram,
    WebGlRenderbuffer, WebGlShader, WebGlTexture, WebGlUniformLocation, WebGlVertexArrayObject,
};

use crate::copilots::RetroSkin;
use crate::game::{DrawMeshCmd, GameWorld, MeshId, StreakInstance};
use crate::parse_spmesh_header;

const MAX_STREAK_INSTANCES: usize = 3072;
const FLOATS_PER_STREAK: usize = 12;

// EXT_texture_filter_anisotropic WebGL constants
const TEXTURE_MAX_ANISOTROPY_EXT: u32 = 0x84FE;
const MAX_TEXTURE_MAX_ANISOTROPY_EXT: u32 = 0x84FF;

struct GpuMesh {
    vao: WebGlVertexArrayObject,
    _vbo: WebGlBuffer,
    _ibo: WebGlBuffer,
    index_count: i32,
}

struct SkyUniforms {
    inv_view_proj: Option<WebGlUniformLocation>,
    time: Option<WebGlUniformLocation>,
    sector: Option<WebGlUniformLocation>,
}

struct MeshUniforms {
    view_proj: Option<WebGlUniformLocation>,
    model: Option<WebGlUniformLocation>,
    cam_pos: Option<WebGlUniformLocation>,
    tint: Option<WebGlUniformLocation>,
    hit_flash: Option<WebGlUniformLocation>,
    albedo_tex: Option<WebGlUniformLocation>,
    sector: Option<WebGlUniformLocation>,
}

struct StreakUniforms {
    view_proj: Option<WebGlUniformLocation>,
    cam_pos: Option<WebGlUniformLocation>,
}

struct BlurUniforms {
    tex: Option<WebGlUniformLocation>,
    dir: Option<WebGlUniformLocation>,
    extract: Option<WebGlUniformLocation>,
}

struct CompositeUniforms {
    scene_tex: Option<WebGlUniformLocation>,
    bloom_tex: Option<WebGlUniformLocation>,
    resolution: Option<WebGlUniformLocation>,
    retro_mode: Option<WebGlUniformLocation>,
    time: Option<WebGlUniformLocation>,
}

struct RenderTargets {
    width: i32,
    height: i32,
    bloom_w: i32,
    bloom_h: i32,
    scene_msaa_fbo: Option<WebGlFramebuffer>,
    scene_msaa_color: Option<WebGlRenderbuffer>,
    scene_msaa_depth: Option<WebGlRenderbuffer>,
    scene_fbo: WebGlFramebuffer,
    scene_tex: WebGlTexture,
    scene_depth: Option<WebGlRenderbuffer>,
    bloom_fbo_a: WebGlFramebuffer,
    bloom_tex_a: WebGlTexture,
    bloom_fbo_b: WebGlFramebuffer,
    bloom_tex_b: WebGlTexture,
}

pub struct GlRenderer {
    gl: GL,
    empty_vao: WebGlVertexArrayObject,

    sky_prog: WebGlProgram,
    sky_u: SkyUniforms,

    mesh_prog: WebGlProgram,
    mesh_u: MeshUniforms,

    streak_prog: WebGlProgram,
    streak_u: StreakUniforms,
    streak_vao: WebGlVertexArrayObject,
    streak_vbo: WebGlBuffer,
    streak_scratch_bytes: Vec<u8>,

    blur_prog: WebGlProgram,
    blur_u: BlurUniforms,

    comp_prog: WebGlProgram,
    comp_u: CompositeUniforms,

    atlas_textures: [Option<WebGlTexture>; 2],
    white_tex: WebGlTexture,
    max_aniso: f32,

    meshes: Vec<Option<GpuMesh>>,
    targets: RenderTargets,
}

impl GlRenderer {
    pub fn new(gl: GL, width: i32, height: i32) -> Result<Self, String> {
        let empty_vao = gl
            .create_vertex_array()
            .ok_or_else(|| "failed to create empty VAO".to_string())?;

        // Enable anisotropic texture filtering when available for razor-sharp angled ship wings!
        let has_aniso = gl
            .get_extension("EXT_texture_filter_anisotropic")
            .ok()
            .flatten()
            .is_some()
            || gl
                .get_extension("WEBKIT_EXT_texture_filter_anisotropic")
                .ok()
                .flatten()
                .is_some();
        let max_aniso = if has_aniso {
            gl.get_parameter(MAX_TEXTURE_MAX_ANISOTROPY_EXT)
                .ok()
                .and_then(|v| v.as_f64())
                .map_or(1.0, |v| (v as f32).clamp(1.0, 16.0))
        } else {
            1.0
        };

        let white_tex = create_solid_white_tex(&gl)?;

        // 1. Skybox Shader
        let sky_prog = link_program(&gl, FULLSCREEN_VS, SKY_FS)?;
        let sky_u = SkyUniforms {
            inv_view_proj: gl.get_uniform_location(&sky_prog, "u_inv_view_proj"),
            time: gl.get_uniform_location(&sky_prog, "u_time"),
            sector: gl.get_uniform_location(&sky_prog, "u_sector"),
        };

        // 2. 3D Mesh Textured GGX PBR + Nebula IBL Shader
        let mesh_prog = link_program(&gl, MESH_VS, MESH_FS)?;
        let mesh_u = MeshUniforms {
            view_proj: gl.get_uniform_location(&mesh_prog, "u_view_proj"),
            model: gl.get_uniform_location(&mesh_prog, "u_model"),
            cam_pos: gl.get_uniform_location(&mesh_prog, "u_cam_pos"),
            tint: gl.get_uniform_location(&mesh_prog, "u_tint"),
            hit_flash: gl.get_uniform_location(&mesh_prog, "u_hit_flash"),
            albedo_tex: gl.get_uniform_location(&mesh_prog, "u_albedo"),
            sector: gl.get_uniform_location(&mesh_prog, "u_sector"),
        };

        // 3. Instanced 3D Streak / Bolt / Particle Shader
        let streak_prog = link_program(&gl, STREAK_VS, STREAK_FS)?;
        let streak_u = StreakUniforms {
            view_proj: gl.get_uniform_location(&streak_prog, "u_view_proj"),
            cam_pos: gl.get_uniform_location(&streak_prog, "u_cam_pos"),
        };
        let streak_vao = gl
            .create_vertex_array()
            .ok_or_else(|| "failed to create streak VAO".to_string())?;
        let streak_vbo = gl
            .create_buffer()
            .ok_or_else(|| "failed to create streak VBO".to_string())?;
        gl.bind_vertex_array(Some(&streak_vao));
        gl.bind_buffer(GL::ARRAY_BUFFER, Some(&streak_vbo));
        gl.buffer_data_with_i32(
            GL::ARRAY_BUFFER,
            (MAX_STREAK_INSTANCES * FLOATS_PER_STREAK * 4) as i32,
            GL::DYNAMIC_DRAW,
        );
        let stride = (FLOATS_PER_STREAK * 4) as i32;
        for (loc, offset) in [(0_u32, 0_i32), (1_u32, 16_i32), (2_u32, 32_i32)] {
            gl.enable_vertex_attrib_array(loc);
            gl.vertex_attrib_pointer_with_i32(loc, 4, GL::FLOAT, false, stride, offset);
            gl.vertex_attrib_divisor(loc, 1);
        }
        gl.bind_vertex_array(None);

        // 4. Bloom Extract / Blur & Final Composite Shaders
        let blur_prog = link_program(&gl, FULLSCREEN_VS, BLUR_FS)?;
        let blur_u = BlurUniforms {
            tex: gl.get_uniform_location(&blur_prog, "u_tex"),
            dir: gl.get_uniform_location(&blur_prog, "u_dir"),
            extract: gl.get_uniform_location(&blur_prog, "u_extract"),
        };

        let comp_prog = link_program(&gl, FULLSCREEN_VS, COMPOSITE_FS)?;
        let comp_u = CompositeUniforms {
            scene_tex: gl.get_uniform_location(&comp_prog, "u_scene"),
            bloom_tex: gl.get_uniform_location(&comp_prog, "u_bloom"),
            resolution: gl.get_uniform_location(&comp_prog, "u_resolution"),
            retro_mode: gl.get_uniform_location(&comp_prog, "u_retro_mode"),
            time: gl.get_uniform_location(&comp_prog, "u_time"),
        };

        let mut meshes: Vec<Option<GpuMesh>> = (0..11).map(|_| None).collect();
        meshes[MeshId::CockpitGlass as usize] = Some(build_procedural_sphere_mesh(&gl)?);

        let targets = create_render_targets(&gl, width.max(64), height.max(64))?;

        Ok(Self {
            gl,
            empty_vao,
            sky_prog,
            sky_u,
            mesh_prog,
            mesh_u,
            streak_prog,
            streak_u,
            streak_vao,
            streak_vbo,
            streak_scratch_bytes: Vec::with_capacity(MAX_STREAK_INSTANCES * FLOATS_PER_STREAK * 4),
            blur_prog,
            blur_u,
            comp_prog,
            comp_u,
            atlas_textures: [None, None],
            white_tex,
            max_aniso,
            meshes,
            targets,
        })
    }

    pub fn resize(&mut self, width: i32, height: i32) -> Result<(), String> {
        let w = width.max(64);
        let h = height.max(64);
        if w == self.targets.width && h == self.targets.height {
            return Ok(());
        }
        destroy_render_targets(&self.gl, &self.targets);
        self.targets = create_render_targets(&self.gl, w, h)?;
        Ok(())
    }

    pub fn upload_atlas_texture(
        &mut self,
        atlas_id: usize,
        img: &HtmlImageElement,
    ) -> Result<(), String> {
        if atlas_id >= self.atlas_textures.len() {
            return Err(format!("invalid atlas_id: {atlas_id}"));
        }
        let tex = self
            .gl
            .create_texture()
            .ok_or_else(|| "failed to create atlas texture".to_string())?;
        self.gl.bind_texture(GL::TEXTURE_2D, Some(&tex));
        self.gl
            .tex_image_2d_with_u32_and_u32_and_html_image_element(
                GL::TEXTURE_2D,
                0,
                GL::RGBA as i32,
                GL::RGBA,
                GL::UNSIGNED_BYTE,
                img,
            )
            .map_err(|e| format!("atlas texImage2D failed: {e:?}"))?;
        self.gl.generate_mipmap(GL::TEXTURE_2D);
        self.gl.tex_parameteri(
            GL::TEXTURE_2D,
            GL::TEXTURE_MIN_FILTER,
            GL::LINEAR_MIPMAP_LINEAR as i32,
        );
        self.gl
            .tex_parameteri(GL::TEXTURE_2D, GL::TEXTURE_MAG_FILTER, GL::LINEAR as i32);
        self.gl
            .tex_parameteri(GL::TEXTURE_2D, GL::TEXTURE_WRAP_S, GL::CLAMP_TO_EDGE as i32);
        self.gl
            .tex_parameteri(GL::TEXTURE_2D, GL::TEXTURE_WRAP_T, GL::CLAMP_TO_EDGE as i32);
        if self.max_aniso > 1.0 {
            self.gl
                .tex_parameterf(GL::TEXTURE_2D, TEXTURE_MAX_ANISOTROPY_EXT, self.max_aniso);
        }

        if let Some(old) = self.atlas_textures[atlas_id].take() {
            self.gl.delete_texture(Some(&old));
        }
        self.atlas_textures[atlas_id] = Some(tex);
        Ok(())
    }

    pub fn upload_spmesh(&mut self, id: MeshId, bytes: &[u8]) -> Result<(), String> {
        let (vcount, icount) = parse_spmesh_header(bytes).map_err(str::to_string)?;
        let v_end = 16 + (vcount as usize) * 36;
        let vert_slice = &bytes[16..v_end];
        let idx_slice = &bytes[v_end..];

        let vao = self
            .gl
            .create_vertex_array()
            .ok_or_else(|| "create mesh VAO failed".to_string())?;
        let vbo = self
            .gl
            .create_buffer()
            .ok_or_else(|| "create mesh VBO failed".to_string())?;
        let ibo = self
            .gl
            .create_buffer()
            .ok_or_else(|| "create mesh IBO failed".to_string())?;

        self.gl.bind_vertex_array(Some(&vao));
        self.gl.bind_buffer(GL::ARRAY_BUFFER, Some(&vbo));
        self.gl
            .buffer_data_with_u8_array(GL::ARRAY_BUFFER, vert_slice, GL::STATIC_DRAW);

        self.gl.bind_buffer(GL::ELEMENT_ARRAY_BUFFER, Some(&ibo));
        self.gl
            .buffer_data_with_u8_array(GL::ELEMENT_ARRAY_BUFFER, idx_slice, GL::STATIC_DRAW);

        // Interleaved 36-byte SPMS v2 vertex:
        // pos(3xf32, 0) + norm(3xf32, 12) + uv(2xf32, 24) + pbr(4xu8 normalized, 32)
        self.gl.enable_vertex_attrib_array(0);
        self.gl
            .vertex_attrib_pointer_with_i32(0, 3, GL::FLOAT, false, 36, 0);
        self.gl.enable_vertex_attrib_array(1);
        self.gl
            .vertex_attrib_pointer_with_i32(1, 3, GL::FLOAT, false, 36, 12);
        self.gl.enable_vertex_attrib_array(2);
        self.gl
            .vertex_attrib_pointer_with_i32(2, 2, GL::FLOAT, false, 36, 24);
        self.gl.enable_vertex_attrib_array(3);
        self.gl
            .vertex_attrib_pointer_with_i32(3, 4, GL::UNSIGNED_BYTE, true, 36, 32);

        self.gl.bind_vertex_array(None);

        self.meshes[id as usize] = Some(GpuMesh {
            vao,
            _vbo: vbo,
            _ibo: ibo,
            index_count: icount as i32,
        });
        Ok(())
    }

    pub fn render(&mut self, world: &GameWorld) {
        let gl = self.gl.clone();
        let w = self.targets.width;
        let h = self.targets.height;

        let (proj, view, view_proj) = world.camera_matrices();
        let rot_only_view = Mat4::from_mat3(glam::Mat3::from_mat4(view));
        let inv_sky_vp = (proj * rot_only_view).inverse();

        // -----------------------------------------------------------------
        // PASS 1: Render 3D Scene into Hardware-MSAA Offscreen Scene FBO
        // -----------------------------------------------------------------
        let draw_fbo = self
            .targets
            .scene_msaa_fbo
            .as_ref()
            .unwrap_or(&self.targets.scene_fbo);
        gl.bind_framebuffer(GL::FRAMEBUFFER, Some(draw_fbo));
        gl.viewport(0, 0, w, h);
        gl.depth_mask(true);
        gl.clear_color(0.02, 0.03, 0.07, 1.0);
        gl.clear(GL::COLOR_BUFFER_BIT | GL::DEPTH_BUFFER_BIT);

        // 1a. Cosmic Nebula & Planet Skybox
        gl.disable(GL::DEPTH_TEST);
        gl.disable(GL::BLEND);
        gl.use_program(Some(&self.sky_prog));
        gl.uniform_matrix4fv_with_f32_array(
            self.sky_u.inv_view_proj.as_ref(),
            false,
            &inv_sky_vp.to_cols_array(),
        );
        gl.uniform1f(self.sky_u.time.as_ref(), world.time);
        gl.uniform1i(self.sky_u.sector.as_ref(), world.sector.index() as i32);
        gl.bind_vertex_array(Some(&self.empty_vao));
        gl.draw_arrays(GL::TRIANGLES, 0, 3);

        // 1b. Opaque High-Poly Textured 3D Meshes
        gl.enable(GL::DEPTH_TEST);
        gl.depth_func(GL::LEQUAL);
        gl.enable(GL::CULL_FACE);
        gl.cull_face(GL::BACK);
        gl.use_program(Some(&self.mesh_prog));
        gl.uniform_matrix4fv_with_f32_array(
            self.mesh_u.view_proj.as_ref(),
            false,
            &view_proj.to_cols_array(),
        );
        gl.uniform3f(
            self.mesh_u.cam_pos.as_ref(),
            world.camera_pos.x,
            world.camera_pos.y,
            world.camera_pos.z,
        );
        gl.uniform1i(self.mesh_u.albedo_tex.as_ref(), 0);
        gl.uniform1i(self.mesh_u.sector.as_ref(), world.sector.index() as i32);
        gl.active_texture(GL::TEXTURE0);

        for cmd in &world.mesh_cmds {
            if cmd.tint[3] < 0.99 {
                continue;
            }
            self.draw_single_mesh(cmd);
        }

        // 1c. Translucent Roll Aura Meshes (RGB blended, keeping scene alpha = bloom mask intact!)
        gl.enable(GL::BLEND);
        gl.depth_mask(false);
        gl.blend_func_separate(GL::SRC_ALPHA, GL::ONE_MINUS_SRC_ALPHA, GL::ZERO, GL::ONE);
        gl.disable(GL::CULL_FACE);
        for cmd in &world.mesh_cmds {
            if cmd.tint[3] < 0.99 {
                self.draw_single_mesh(cmd);
            }
        }

        // Additive RGB + emissive alpha mask for laser bolts, thrusters & explosions
        gl.blend_func_separate(GL::SRC_ALPHA, GL::ONE, GL::SRC_ALPHA, GL::ONE);
        self.draw_streaks(&view_proj, world.camera_pos, &world.streak_cmds);
        gl.depth_mask(true);
        gl.disable(GL::BLEND);

        // Hardware-resolve 4x MSAA scene FBO into scene_tex for bloom & composite
        if let Some(msaa_fbo) = self.targets.scene_msaa_fbo.as_ref() {
            gl.bind_framebuffer(GL::READ_FRAMEBUFFER, Some(msaa_fbo));
            gl.bind_framebuffer(GL::DRAW_FRAMEBUFFER, Some(&self.targets.scene_fbo));
            gl.blit_framebuffer(0, 0, w, h, 0, 0, w, h, GL::COLOR_BUFFER_BIT, GL::NEAREST);
        }

        // -----------------------------------------------------------------
        // PASS 2: Quarter-Res Bright-Pass Extract + Gaussian Bloom Blur
        // -----------------------------------------------------------------
        let bw = self.targets.bloom_w;
        let bh = self.targets.bloom_h;
        gl.disable(GL::DEPTH_TEST);
        gl.use_program(Some(&self.blur_prog));
        gl.bind_vertex_array(Some(&self.empty_vao));
        gl.uniform1i(self.blur_u.tex.as_ref(), 0);

        gl.bind_framebuffer(GL::FRAMEBUFFER, Some(&self.targets.bloom_fbo_a));
        gl.viewport(0, 0, bw, bh);
        gl.active_texture(GL::TEXTURE0);
        gl.bind_texture(GL::TEXTURE_2D, Some(&self.targets.scene_tex));
        gl.uniform2f(self.blur_u.dir.as_ref(), 1.25 / (bw as f32), 0.0);
        gl.uniform1i(self.blur_u.extract.as_ref(), 1);
        gl.draw_arrays(GL::TRIANGLES, 0, 3);

        gl.bind_framebuffer(GL::FRAMEBUFFER, Some(&self.targets.bloom_fbo_b));
        gl.bind_texture(GL::TEXTURE_2D, Some(&self.targets.bloom_tex_a));
        gl.uniform2f(self.blur_u.dir.as_ref(), 0.0, 1.25 / (bh as f32));
        gl.uniform1i(self.blur_u.extract.as_ref(), 0);
        gl.draw_arrays(GL::TRIANGLES, 0, 3);

        // -----------------------------------------------------------------
        // PASS 3: Final Composite + Optional NES / Atari CRT Filter
        // -----------------------------------------------------------------
        gl.bind_framebuffer(GL::FRAMEBUFFER, None);
        gl.viewport(0, 0, w, h);
        gl.use_program(Some(&self.comp_prog));
        gl.active_texture(GL::TEXTURE0);
        gl.bind_texture(GL::TEXTURE_2D, Some(&self.targets.scene_tex));
        gl.uniform1i(self.comp_u.scene_tex.as_ref(), 0);

        gl.active_texture(GL::TEXTURE1);
        gl.bind_texture(GL::TEXTURE_2D, Some(&self.targets.bloom_tex_b));
        gl.uniform1i(self.comp_u.bloom_tex.as_ref(), 1);

        gl.uniform2f(self.comp_u.resolution.as_ref(), w as f32, h as f32);
        let retro_int = match world.retro_skin {
            RetroSkin::Modern => 0,
            RetroSkin::Nes8Bit => 1,
            RetroSkin::Atari2600 => 2,
        };
        gl.uniform1i(self.comp_u.retro_mode.as_ref(), retro_int);
        gl.uniform1f(self.comp_u.time.as_ref(), world.time);
        gl.draw_arrays(GL::TRIANGLES, 0, 3);
        gl.bind_vertex_array(None);
    }

    fn bind_atlas_for_mesh(&self, mesh: MeshId) {
        let tex = match mesh {
            MeshId::KasimirPilot | MeshId::SleighHull | MeshId::GiftBox | MeshId::CandyCane => {
                self.atlas_textures[0].as_ref().unwrap_or(&self.white_tex)
            }
            MeshId::CockpitGlass => &self.white_tex,
            _ => self.atlas_textures[1].as_ref().unwrap_or(&self.white_tex),
        };
        self.gl.bind_texture(GL::TEXTURE_2D, Some(tex));
    }

    fn draw_single_mesh(&self, cmd: &DrawMeshCmd) {
        let Some(Some(gpu_mesh)) = self.meshes.get(cmd.mesh as usize) else {
            return;
        };
        self.bind_atlas_for_mesh(cmd.mesh);
        self.gl.bind_vertex_array(Some(&gpu_mesh.vao));
        self.gl.uniform_matrix4fv_with_f32_array(
            self.mesh_u.model.as_ref(),
            false,
            &cmd.transform.to_cols_array(),
        );
        self.gl.uniform4f(
            self.mesh_u.tint.as_ref(),
            cmd.tint[0],
            cmd.tint[1],
            cmd.tint[2],
            cmd.tint[3],
        );
        self.gl
            .uniform1f(self.mesh_u.hit_flash.as_ref(), cmd.hit_flash);
        self.gl
            .draw_elements_with_i32(GL::TRIANGLES, gpu_mesh.index_count, GL::UNSIGNED_INT, 0);
    }

    fn draw_streaks(&mut self, view_proj: &Mat4, cam_pos: Vec3, streaks: &[StreakInstance]) {
        if streaks.is_empty() {
            return;
        }
        let count = streaks.len().min(MAX_STREAK_INSTANCES);
        self.streak_scratch_bytes.clear();
        self.streak_scratch_bytes
            .reserve(count * FLOATS_PER_STREAK * 4);

        for s in streaks.iter().take(count) {
            for f in [
                s.pos.x, s.pos.y, s.pos.z, s.width, s.dir.x, s.dir.y, s.dir.z, s.length,
                s.color[0], s.color[1], s.color[2], s.color[3],
            ] {
                self.streak_scratch_bytes
                    .extend_from_slice(&f.to_le_bytes());
            }
        }

        let gl = &self.gl;
        gl.use_program(Some(&self.streak_prog));
        gl.uniform_matrix4fv_with_f32_array(
            self.streak_u.view_proj.as_ref(),
            false,
            &view_proj.to_cols_array(),
        );
        gl.uniform3f(
            self.streak_u.cam_pos.as_ref(),
            cam_pos.x,
            cam_pos.y,
            cam_pos.z,
        );

        gl.bind_vertex_array(Some(&self.streak_vao));
        gl.bind_buffer(GL::ARRAY_BUFFER, Some(&self.streak_vbo));
        gl.buffer_sub_data_with_i32_and_u8_array(GL::ARRAY_BUFFER, 0, &self.streak_scratch_bytes);
        gl.draw_arrays_instanced(GL::TRIANGLE_STRIP, 0, 4, count as i32);
    }
}

fn create_solid_white_tex(gl: &GL) -> Result<WebGlTexture, String> {
    let tex = gl
        .create_texture()
        .ok_or_else(|| "white tex alloc failed".to_string())?;
    gl.bind_texture(GL::TEXTURE_2D, Some(&tex));
    let pixel = [255_u8, 255, 255, 255];
    gl.tex_image_2d_with_i32_and_i32_and_i32_and_format_and_type_and_opt_u8_array(
        GL::TEXTURE_2D,
        0,
        GL::RGBA8 as i32,
        1,
        1,
        0,
        GL::RGBA,
        GL::UNSIGNED_BYTE,
        Some(&pixel),
    )
    .map_err(|e| format!("white tex upload failed: {e:?}"))?;
    gl.tex_parameteri(GL::TEXTURE_2D, GL::TEXTURE_MIN_FILTER, GL::NEAREST as i32);
    gl.tex_parameteri(GL::TEXTURE_2D, GL::TEXTURE_MAG_FILTER, GL::NEAREST as i32);
    Ok(tex)
}

fn build_procedural_sphere_mesh(gl: &GL) -> Result<GpuMesh, String> {
    let rings = 18_usize;
    let sectors = 28_usize;
    let mut vert_bytes = Vec::with_capacity((rings + 1) * (sectors + 1) * 36);
    let mut idx_bytes = Vec::with_capacity(rings * sectors * 6 * 4);

    for r in 0..=rings {
        let v = r as f32 / rings as f32;
        let phi = v * std::f32::consts::PI;
        for s in 0..=sectors {
            let u = s as f32 / sectors as f32;
            let theta = u * std::f32::consts::TAU;
            let nx = phi.sin() * theta.cos();
            let ny = phi.cos();
            let nz = phi.sin() * theta.sin();
            for f in [nx, ny, nz, nx, ny, nz, u, v] {
                vert_bytes.extend_from_slice(&f.to_le_bytes());
            }
            // Glassy specular canopy/shield PBR: (metal=80, rough=18, emit=85, ao=255)
            vert_bytes.extend_from_slice(&[80_u8, 18_u8, 85_u8, 255_u8]);
        }
    }

    let stride_s = (sectors + 1) as u32;
    let mut icount = 0_i32;
    for r in 0..(rings as u32) {
        for s in 0..(sectors as u32) {
            let i0 = r * stride_s + s;
            let i1 = i0 + 1;
            let i2 = (r + 1) * stride_s + s;
            let i3 = i2 + 1;
            for idx in [i0, i2, i1, i1, i2, i3] {
                idx_bytes.extend_from_slice(&idx.to_le_bytes());
            }
            icount += 6;
        }
    }

    let vao = gl
        .create_vertex_array()
        .ok_or_else(|| "sphere VAO".to_string())?;
    let vbo = gl.create_buffer().ok_or_else(|| "sphere VBO".to_string())?;
    let ibo = gl.create_buffer().ok_or_else(|| "sphere IBO".to_string())?;

    gl.bind_vertex_array(Some(&vao));
    gl.bind_buffer(GL::ARRAY_BUFFER, Some(&vbo));
    gl.buffer_data_with_u8_array(GL::ARRAY_BUFFER, &vert_bytes, GL::STATIC_DRAW);
    gl.bind_buffer(GL::ELEMENT_ARRAY_BUFFER, Some(&ibo));
    gl.buffer_data_with_u8_array(GL::ELEMENT_ARRAY_BUFFER, &idx_bytes, GL::STATIC_DRAW);
    gl.enable_vertex_attrib_array(0);
    gl.vertex_attrib_pointer_with_i32(0, 3, GL::FLOAT, false, 36, 0);
    gl.enable_vertex_attrib_array(1);
    gl.vertex_attrib_pointer_with_i32(1, 3, GL::FLOAT, false, 36, 12);
    gl.enable_vertex_attrib_array(2);
    gl.vertex_attrib_pointer_with_i32(2, 2, GL::FLOAT, false, 36, 24);
    gl.enable_vertex_attrib_array(3);
    gl.vertex_attrib_pointer_with_i32(3, 4, GL::UNSIGNED_BYTE, true, 36, 32);
    gl.bind_vertex_array(None);

    Ok(GpuMesh {
        vao,
        _vbo: vbo,
        _ibo: ibo,
        index_count: icount,
    })
}

fn create_color_tex(gl: &GL, w: i32, h: i32) -> Result<WebGlTexture, String> {
    let tex = gl
        .create_texture()
        .ok_or_else(|| "failed to create WebGL texture".to_string())?;
    gl.bind_texture(GL::TEXTURE_2D, Some(&tex));
    gl.tex_image_2d_with_i32_and_i32_and_i32_and_format_and_type_and_opt_u8_array(
        GL::TEXTURE_2D,
        0,
        GL::RGBA8 as i32,
        w,
        h,
        0,
        GL::RGBA,
        GL::UNSIGNED_BYTE,
        None,
    )
    .map_err(|e| format!("texImage2D failed: {e:?}"))?;
    gl.tex_parameteri(GL::TEXTURE_2D, GL::TEXTURE_MIN_FILTER, GL::LINEAR as i32);
    gl.tex_parameteri(GL::TEXTURE_2D, GL::TEXTURE_MAG_FILTER, GL::LINEAR as i32);
    gl.tex_parameteri(GL::TEXTURE_2D, GL::TEXTURE_WRAP_S, GL::CLAMP_TO_EDGE as i32);
    gl.tex_parameteri(GL::TEXTURE_2D, GL::TEXTURE_WRAP_T, GL::CLAMP_TO_EDGE as i32);
    Ok(tex)
}

fn create_render_targets(gl: &GL, width: i32, height: i32) -> Result<RenderTargets, String> {
    let scene_tex = create_color_tex(gl, width, height)?;
    let scene_fbo = gl
        .create_framebuffer()
        .ok_or_else(|| "create scene FBO failed".to_string())?;
    gl.bind_framebuffer(GL::FRAMEBUFFER, Some(&scene_fbo));
    gl.framebuffer_texture_2d(
        GL::FRAMEBUFFER,
        GL::COLOR_ATTACHMENT0,
        GL::TEXTURE_2D,
        Some(&scene_tex),
        0,
    );

    // Query WebGL2 hardware MSAA sample support (target 4x MSAA; safe fallback if <= 1 or incomplete)
    let max_samples = gl
        .get_parameter(GL::MAX_SAMPLES)
        .ok()
        .and_then(|v| v.as_f64())
        .map_or(0, |v| v as i32);
    let msaa_samples = max_samples.clamp(0, 4);

    let mut scene_msaa_fbo = None;
    let mut scene_msaa_color = None;
    let mut scene_msaa_depth = None;
    let mut scene_depth = None;

    if msaa_samples >= 2
        && let (Some(mfbo), Some(mcol), Some(mdep)) = (
            gl.create_framebuffer(),
            gl.create_renderbuffer(),
            gl.create_renderbuffer(),
        )
    {
        gl.bind_renderbuffer(GL::RENDERBUFFER, Some(&mcol));
        gl.renderbuffer_storage_multisample(
            GL::RENDERBUFFER,
            msaa_samples,
            GL::RGBA8,
            width,
            height,
        );
        gl.bind_renderbuffer(GL::RENDERBUFFER, Some(&mdep));
        gl.renderbuffer_storage_multisample(
            GL::RENDERBUFFER,
            msaa_samples,
            GL::DEPTH_COMPONENT24,
            width,
            height,
        );
        gl.bind_framebuffer(GL::FRAMEBUFFER, Some(&mfbo));
        gl.framebuffer_renderbuffer(
            GL::FRAMEBUFFER,
            GL::COLOR_ATTACHMENT0,
            GL::RENDERBUFFER,
            Some(&mcol),
        );
        gl.framebuffer_renderbuffer(
            GL::FRAMEBUFFER,
            GL::DEPTH_ATTACHMENT,
            GL::RENDERBUFFER,
            Some(&mdep),
        );
        if gl.check_framebuffer_status(GL::FRAMEBUFFER) == GL::FRAMEBUFFER_COMPLETE {
            scene_msaa_fbo = Some(mfbo);
            scene_msaa_color = Some(mcol);
            scene_msaa_depth = Some(mdep);
        } else {
            gl.delete_framebuffer(Some(&mfbo));
            gl.delete_renderbuffer(Some(&mcol));
            gl.delete_renderbuffer(Some(&mdep));
        }
    }

    if scene_msaa_fbo.is_none() {
        let depth_rbo = gl
            .create_renderbuffer()
            .ok_or_else(|| "create depth RBO failed".to_string())?;
        gl.bind_renderbuffer(GL::RENDERBUFFER, Some(&depth_rbo));
        gl.renderbuffer_storage(GL::RENDERBUFFER, GL::DEPTH_COMPONENT24, width, height);
        gl.bind_framebuffer(GL::FRAMEBUFFER, Some(&scene_fbo));
        gl.framebuffer_renderbuffer(
            GL::FRAMEBUFFER,
            GL::DEPTH_ATTACHMENT,
            GL::RENDERBUFFER,
            Some(&depth_rbo),
        );
        scene_depth = Some(depth_rbo);
    }

    let bloom_w = (width / 3).max(32);
    let bloom_h = (height / 3).max(32);
    let bloom_tex_a = create_color_tex(gl, bloom_w, bloom_h)?;
    let bloom_fbo_a = gl
        .create_framebuffer()
        .ok_or_else(|| "create bloom FBO A failed".to_string())?;
    gl.bind_framebuffer(GL::FRAMEBUFFER, Some(&bloom_fbo_a));
    gl.framebuffer_texture_2d(
        GL::FRAMEBUFFER,
        GL::COLOR_ATTACHMENT0,
        GL::TEXTURE_2D,
        Some(&bloom_tex_a),
        0,
    );

    let bloom_tex_b = create_color_tex(gl, bloom_w, bloom_h)?;
    let bloom_fbo_b = gl
        .create_framebuffer()
        .ok_or_else(|| "create bloom FBO B failed".to_string())?;
    gl.bind_framebuffer(GL::FRAMEBUFFER, Some(&bloom_fbo_b));
    gl.framebuffer_texture_2d(
        GL::FRAMEBUFFER,
        GL::COLOR_ATTACHMENT0,
        GL::TEXTURE_2D,
        Some(&bloom_tex_b),
        0,
    );

    gl.bind_framebuffer(GL::FRAMEBUFFER, None);
    Ok(RenderTargets {
        width,
        height,
        bloom_w,
        bloom_h,
        scene_msaa_fbo,
        scene_msaa_color,
        scene_msaa_depth,
        scene_fbo,
        scene_tex,
        scene_depth,
        bloom_fbo_a,
        bloom_tex_a,
        bloom_fbo_b,
        bloom_tex_b,
    })
}

fn destroy_render_targets(gl: &GL, rt: &RenderTargets) {
    if let Some(fbo) = rt.scene_msaa_fbo.as_ref() {
        gl.delete_framebuffer(Some(fbo));
    }
    if let Some(rbo) = rt.scene_msaa_color.as_ref() {
        gl.delete_renderbuffer(Some(rbo));
    }
    if let Some(rbo) = rt.scene_msaa_depth.as_ref() {
        gl.delete_renderbuffer(Some(rbo));
    }
    gl.delete_framebuffer(Some(&rt.scene_fbo));
    gl.delete_texture(Some(&rt.scene_tex));
    if let Some(rbo) = rt.scene_depth.as_ref() {
        gl.delete_renderbuffer(Some(rbo));
    }
    gl.delete_framebuffer(Some(&rt.bloom_fbo_a));
    gl.delete_texture(Some(&rt.bloom_tex_a));
    gl.delete_framebuffer(Some(&rt.bloom_fbo_b));
    gl.delete_texture(Some(&rt.bloom_tex_b));
}

fn compile_shader(gl: &GL, kind: u32, src: &str) -> Result<WebGlShader, String> {
    let sh = gl
        .create_shader(kind)
        .ok_or_else(|| "gl.createShader returned None".to_string())?;
    gl.shader_source(&sh, src);
    gl.compile_shader(&sh);
    if gl
        .get_shader_parameter(&sh, GL::COMPILE_STATUS)
        .as_bool()
        .unwrap_or(false)
    {
        Ok(sh)
    } else {
        let log = gl.get_shader_info_log(&sh).unwrap_or_default();
        gl.delete_shader(Some(&sh));
        Err(format!("shader compile error: {log}"))
    }
}

fn link_program(gl: &GL, vs_src: &str, fs_src: &str) -> Result<WebGlProgram, String> {
    let vs = compile_shader(gl, GL::VERTEX_SHADER, vs_src)?;
    let fs = compile_shader(gl, GL::FRAGMENT_SHADER, fs_src)?;
    let prog = gl
        .create_program()
        .ok_or_else(|| "gl.createProgram returned None".to_string())?;
    gl.attach_shader(&prog, &vs);
    gl.attach_shader(&prog, &fs);
    gl.link_program(&prog);
    gl.delete_shader(Some(&vs));
    gl.delete_shader(Some(&fs));
    if gl
        .get_program_parameter(&prog, GL::LINK_STATUS)
        .as_bool()
        .unwrap_or(false)
    {
        Ok(prog)
    } else {
        let log = gl.get_program_info_log(&prog).unwrap_or_default();
        gl.delete_program(Some(&prog));
        Err(format!("program link error: {log}"))
    }
}

// ============================================================================
// GLSL #version 300 es Shaders
// ============================================================================

const FULLSCREEN_VS: &str = r#"#version 300 es
out vec2 v_uv;
void main() {
    vec2 pos = vec2((gl_VertexID == 1) ? 3.0 : -1.0, (gl_VertexID == 2) ? 3.0 : -1.0);
    v_uv = pos * 0.5 + 0.5;
    gl_Position = vec4(pos, 0.0, 1.0);
}
"#;

const SKY_FS: &str = r#"#version 300 es
precision highp float;

in vec2 v_uv;
out vec4 frag_color;

uniform mat4 u_inv_view_proj;
uniform float u_time;
uniform int u_sector;

float hash31(vec3 p) {
    p = fract(p * 0.1031);
    p += dot(p, p.yzx + 33.33);
    return fract((p.x + p.y) * p.z);
}

float noise3(vec3 x) {
    vec3 i = floor(x);
    vec3 f = fract(x);
    f = f * f * (3.0 - 2.0 * f);
    return mix(
        mix(mix(hash31(i + vec3(0,0,0)), hash31(i + vec3(1,0,0)), f.x),
            mix(hash31(i + vec3(0,1,0)), hash31(i + vec3(1,1,0)), f.x), f.y),
        mix(mix(hash31(i + vec3(0,0,1)), hash31(i + vec3(1,0,1)), f.x),
            mix(hash31(i + vec3(0,1,1)), hash31(i + vec3(1,1,1)), f.x), f.y),
        f.z
    );
}

float fbm(vec3 p) {
    float v = 0.0;
    float a = 0.5;
    for (int i = 0; i < 4; i++) {
        v += a * noise3(p);
        p = p * 2.03 + vec3(1.7, -1.2, 0.9);
        a *= 0.5;
    }
    return v;
}

void main() {
    vec4 clip = vec4(v_uv * 2.0 - 1.0, 1.0, 1.0);
    vec4 world = u_inv_view_proj * clip;
    vec3 rd = normalize(world.xyz / world.w);

    vec3 bg_dark = vec3(0.015, 0.025, 0.065);
    vec3 neb_a = vec3(0.06, 0.45, 0.34);
    vec3 neb_b = vec3(0.85, 0.22, 0.36);
    vec3 aurora_col = vec3(0.25, 0.85, 0.98);

    if (u_sector == 1) {
        bg_dark = vec3(0.012, 0.028, 0.075);
        neb_a = vec3(0.08, 0.62, 0.88);
        neb_b = vec3(0.68, 0.16, 0.78);
        aurora_col = vec3(0.32, 1.0, 0.72);
    } else if (u_sector == 2) {
        bg_dark = vec3(0.035, 0.012, 0.038);
        neb_a = vec3(0.75, 0.10, 0.18);
        neb_b = vec3(0.42, 0.12, 0.65);
        aurora_col = vec3(1.0, 0.52, 0.18);
    }

    vec3 q = rd * 2.6 + vec3(0.0, 0.0, u_time * 0.015);
    float n1 = fbm(q);
    float n2 = fbm(q * 1.8 + vec3(n1 * 2.1, -n1 * 1.4, 0.5));
    float cloud = smoothstep(0.36, 0.86, n2);
    float core = smoothstep(0.62, 0.94, n1 * n2 * 1.55);

    vec3 col = bg_dark;
    col += neb_a * cloud * 0.58;
    col += neb_b * smoothstep(0.45, 0.92, fbm(q * 2.2 + 3.1)) * 0.52;
    col += aurora_col * core * 0.65;

    float band = exp(-abs(rd.y - 0.14 * sin(rd.x * 4.0 + u_time * 0.25)) * 9.0);
    col += aurora_col * band * 0.20 * smoothstep(0.3, 0.8, n2);

    vec3 planet_dir = normalize(vec3(-0.42, 0.28, -0.86));
    float cos_ang = dot(rd, planet_dir);
    if (cos_ang > 0.975) {
        float rim = smoothstep(0.975, 0.977, cos_ang);
        vec3 p_norm = normalize(rd - planet_dir * 0.976);
        float lit = clamp(dot(p_norm, normalize(vec3(0.7, 0.5, 0.3))) * 0.7 + 0.35, 0.08, 1.0);
        vec3 p_col = mix(vec3(0.12, 0.38, 0.72), vec3(0.88, 0.95, 1.0), smoothstep(0.3, 0.8, n1));
        col = mix(col, p_col * lit + aurora_col * 0.22, rim);
    }

    vec3 star_cell = floor(rd * 190.0);
    float sh = hash31(star_cell);
    if (sh > 0.991) {
        vec3 center = (star_cell + 0.5) / 190.0;
        float d = length(normalize(center) - rd) * 190.0;
        float tw = 0.65 + 0.35 * sin(u_time * 3.8 + sh * 90.0);
        float spark = smoothstep(0.45, 0.05, d) * tw;
        col += mix(vec3(1.0, 0.92, 0.75), vec3(0.75, 0.92, 1.0), fract(sh * 17.0)) * spark * 1.15;
    }

    frag_color = vec4(clamp(col, 0.0, 1.0), 0.0);
}
"#;

const MESH_VS: &str = r#"#version 300 es
layout(location = 0) in vec3 a_pos;
layout(location = 1) in vec3 a_norm;
layout(location = 2) in vec2 a_uv;
layout(location = 3) in vec4 a_pbr;

uniform mat4 u_view_proj;
uniform mat4 u_model;

out vec3 v_world_pos;
out vec3 v_world_norm;
out vec2 v_uv;
out vec4 v_pbr;

void main() {
    vec4 wp = u_model * vec4(a_pos, 1.0);
    v_world_pos = wp.xyz;
    v_world_norm = normalize(mat3(u_model) * a_norm);
    v_uv = a_uv;
    v_pbr = a_pbr;
    gl_Position = u_view_proj * wp;
}
"#;

const MESH_FS: &str = r#"#version 300 es
precision highp float;

in vec3 v_world_pos;
in vec3 v_world_norm;
in vec2 v_uv;
in vec4 v_pbr;

uniform sampler2D u_albedo;
uniform vec3 u_cam_pos;
uniform vec4 u_tint;
uniform float u_hit_flash;
uniform int u_sector;

out vec4 frag_color;

const float PI = 3.14159265;

vec3 sample_nebula_env(vec3 R, int sec) {
    vec3 sky_top = (sec == 2) ? vec3(0.72, 0.16, 0.28) : vec3(0.18, 0.68, 0.98);
    vec3 sky_hor = (sec == 1) ? vec3(0.42, 0.95, 0.85) : vec3(1.0, 0.84, 0.56);
    vec3 sky_bot = vec3(0.05, 0.09, 0.18);
    float up = clamp(R.y * 0.5 + 0.5, 0.0, 1.0);
    vec3 env = mix(sky_bot, sky_top, smoothstep(0.15, 0.92, up));
    env += sky_hor * exp(-abs(R.y) * 4.2) * 0.45;
    // Crisp specular sun highlight in reflection map
    float sun = pow(max(dot(R, normalize(vec3(0.48, 0.72, 0.50))), 0.0), 28.0);
    env += vec3(1.0, 0.95, 0.82) * sun * 0.95;
    return env;
}

void main() {
    vec3 tex_srgb = texture(u_albedo, v_uv).rgb * u_tint.rgb;
    vec3 albedo = pow(max(tex_srgb, vec3(0.001)), vec3(2.2));

    float metallic = v_pbr.x * 0.65;
    float roughness = clamp(max(v_pbr.y, 0.28), 0.28, 0.98);
    float emissive = v_pbr.z;
    float ao = clamp(v_pbr.w, 0.30, 1.0);

    // Smooth interpolated vertex normal (no 2x2 quad dFdx/dFdy derivative bump shimmer!)
    vec3 N = normalize(v_world_norm);

    vec3 V = normalize(u_cam_pos - v_world_pos);
    float NdotV = max(dot(N, V), 0.001);

    // Crisp studio key + subtle cool fill (no washed-out glare!)
    vec3 L1 = normalize(vec3(0.46, 0.76, 0.45));
    vec3 L1_col = vec3(1.12, 1.08, 1.02);
    vec3 L2 = normalize(vec3(-0.62, -0.25, 0.74));
    vec3 L2_col = vec3(0.22, 0.38, 0.62);

    vec3 F0 = mix(vec3(0.035), albedo, metallic);

    // Stylized Cartoon-Arcade Cel + PBR Lighting (crisp colors, clean silhouette edge, zero wash-out!)
    vec3 H1 = normalize(V + L1);
    float NdotL1 = dot(N, L1) * 0.5 + 0.5;
    float cel_band = mix(
        0.34 + 0.66 * NdotL1,
        0.38 + smoothstep(0.32, 0.40, NdotL1) * 0.34 + smoothstep(0.68, 0.76, NdotL1) * 0.32,
        0.62
    );

    float NdotH1 = max(dot(N, H1), 0.0);
    float spec_hard = smoothstep(0.88 - (1.0 - roughness) * 0.14, 0.94, NdotH1) * (0.22 + metallic * 0.42);

    float wrap_diff2 = clamp((dot(N, L2) + 0.25) / 1.25, 0.0, 1.0);
    vec3 direct = albedo * (cel_band * L1_col + wrap_diff2 * L2_col * 0.24)
                + mix(vec3(1.0, 0.97, 0.90), albedo * 1.4, metallic * 0.6) * spec_hard;

    vec3 R = reflect(-V, N);
    vec3 env_spec_col = sample_nebula_env(R, u_sector);
    vec3 ibl_spec = env_spec_col * F0 * metallic * (1.0 - roughness * 0.75) * 0.22;

    // Smooth dark comic-book ink silhouette outline on grazing edges (matching Superhero portraits!)
    float ink_edge = mix(0.36, 1.0, smoothstep(0.10, 0.28, NdotV));
    ink_edge = mix(ink_edge, 1.0, emissive);

    vec3 linear_col = ((direct + ibl_spec) * ao * ink_edge)
                    + albedo * emissive * 1.35;

    vec3 gamma_col = pow(max(linear_col, vec3(0.0)), vec3(1.0 / 2.2));
    gamma_col = mix(gamma_col, vec3(1.0, 0.95, 0.86), clamp(u_hit_flash, 0.0, 1.0) * 0.80);

    // For opaque pass, alpha stores ONLY true emissive bloom mask (> 0.55) so ship paint & white fur NEVER blur!
    float out_alpha = (u_tint.a < 0.99) ? u_tint.a : smoothstep(0.55, 0.95, emissive) * 0.65;
    frag_color = vec4(clamp(gamma_col, 0.0, 1.0), out_alpha);
}
"#;

const STREAK_VS: &str = r#"#version 300 es
layout(location = 0) in vec4 i_pos_width;
layout(location = 1) in vec4 i_dir_len;
layout(location = 2) in vec4 i_color;

uniform mat4 u_view_proj;
uniform vec3 u_cam_pos;

out vec2 v_quad_uv;
out vec4 v_color;

void main() {
    float sx = (gl_VertexID % 2 == 0) ? -1.0 : 1.0;
    float sy = (gl_VertexID < 2) ? -1.0 : 1.0;
    v_quad_uv = vec2(sx, sy);
    v_color = i_color;

    vec3 center = i_pos_width.xyz;
    float half_w = max(i_pos_width.w * 0.5, 0.03);
    vec3 dir = normalize(i_dir_len.xyz + vec3(0.0, 0.0, 1e-5));
    float half_len = max(i_dir_len.w * 0.5, half_w);

    vec3 to_cam = normalize(u_cam_pos - center);
    vec3 side = cross(to_cam, dir);
    float side_l = length(side);
    if (side_l < 1e-3) {
        side = vec3(1.0, 0.0, 0.0);
    } else {
        side /= side_l;
    }

    vec3 world_p = center + side * (sx * half_w) + dir * (sy * half_len);
    gl_Position = u_view_proj * vec4(world_p, 1.0);
}
"#;

const STREAK_FS: &str = r#"#version 300 es
precision highp float;

in vec2 v_quad_uv;
in vec4 v_color;

out vec4 frag_color;

void main() {
    float d = length(v_quad_uv);
    float core = exp(-d * d * 3.4);
    float edge = smoothstep(1.0, 0.15, d);
    vec3 col = mix(v_color.rgb, vec3(1.0), core * 0.65);
    frag_color = vec4(col, v_color.a * edge);
}
"#;

const BLUR_FS: &str = r#"#version 300 es
precision highp float;

in vec2 v_uv;
out vec4 frag_color;

uniform sampler2D u_tex;
uniform vec2 u_dir;
uniform int u_extract;

vec3 sample_tap(vec2 uv) {
    vec4 s = texture(u_tex, uv);
    if (u_extract == 1) {
        // Bloom ONLY pixels explicitly flagged as emissive in scene alpha (lasers, thrusters, bulbs)!
        // Zero blurry halo on white fur, ivory wings, SAP tag, or gold runners!
        return s.rgb * clamp(s.a, 0.0, 1.0);
    }
    return s.rgb;
}

void main() {
    vec3 sum = sample_tap(v_uv) * 0.227027;
    sum += sample_tap(v_uv + u_dir * 1.384615) * 0.316216;
    sum += sample_tap(v_uv - u_dir * 1.384615) * 0.316216;
    sum += sample_tap(v_uv + u_dir * 3.230769) * 0.070270;
    sum += sample_tap(v_uv - u_dir * 3.230769) * 0.070270;
    frag_color = vec4(sum, 1.0);
}
"#;

const COMPOSITE_FS: &str = r#"#version 300 es
precision highp float;

in vec2 v_uv;
out vec4 frag_color;

uniform sampler2D u_scene;
uniform sampler2D u_bloom;
uniform vec2 u_resolution;
uniform int u_retro_mode;
uniform float u_time;

float luma(vec3 c) {
    return dot(c, vec3(0.299, 0.587, 0.114));
}

// Lightweight crisp FXAA pass on top of 4x MSAA to polish shader/specular/ink edges without blurring textures
vec3 sample_scene_fxaa(vec2 uv, vec2 inv_res) {
    vec3 rgb_m  = texture(u_scene, uv).rgb;
    vec3 rgb_nw = texture(u_scene, uv + vec2(-1.0, -1.0) * inv_res).rgb;
    vec3 rgb_ne = texture(u_scene, uv + vec2( 1.0, -1.0) * inv_res).rgb;
    vec3 rgb_sw = texture(u_scene, uv + vec2(-1.0,  1.0) * inv_res).rgb;
    vec3 rgb_se = texture(u_scene, uv + vec2( 1.0,  1.0) * inv_res).rgb;

    float l_m  = luma(rgb_m);
    float l_nw = luma(rgb_nw);
    float l_ne = luma(rgb_ne);
    float l_sw = luma(rgb_sw);
    float l_se = luma(rgb_se);

    float l_min = min(l_m, min(min(l_nw, l_ne), min(l_sw, l_se)));
    float l_max = max(l_m, max(max(l_nw, l_ne), max(l_sw, l_se)));
    float l_range = l_max - l_min;
    if (l_range < max(0.055, l_max * 0.14)) {
        return rgb_m;
    }

    vec2 dir;
    dir.x = -((l_nw + l_ne) - (l_sw + l_se));
    dir.y =  ((l_nw + l_sw) - (l_ne + l_se));

    float dir_reduce = max((l_nw + l_ne + l_sw + l_se) * 0.03125, 0.0078125);
    float rcp_dir_min = 1.0 / (min(abs(dir.x), abs(dir.y)) + dir_reduce);
    dir = clamp(dir * rcp_dir_min, vec2(-6.0), vec2(6.0)) * inv_res;

    vec3 rgb_a = 0.5 * (
        texture(u_scene, uv + dir * (1.0 / 3.0 - 0.5)).rgb +
        texture(u_scene, uv + dir * (2.0 / 3.0 - 0.5)).rgb
    );
    vec3 rgb_b = rgb_a * 0.5 + 0.25 * (
        texture(u_scene, uv + dir * -0.5).rgb +
        texture(u_scene, uv + dir *  0.5).rgb
    );

    float l_b = luma(rgb_b);
    return (l_b < l_min || l_b > l_max) ? rgb_a : rgb_b;
}

void main() {
    vec2 uv = v_uv;

    if (u_retro_mode > 0) {
        vec2 cc = uv * 2.0 - 1.0;
        cc *= 1.0 + dot(cc, cc) * 0.055;
        uv = cc * 0.5 + 0.5;
        if (uv.x < 0.0 || uv.x > 1.0 || uv.y < 0.0 || uv.y > 1.0) {
            frag_color = vec4(0.01, 0.01, 0.02, 1.0);
            return;
        }
        float pix_h = (u_retro_mode == 2) ? 160.0 : 240.0;
        vec2 grid = vec2(pix_h * (u_resolution.x / max(u_resolution.y, 1.0)), pix_h);
        uv = (floor(uv * grid) + 0.5) / grid;
    }

    vec3 scene = (u_retro_mode == 0)
        ? sample_scene_fxaa(uv, 1.0 / max(u_resolution, vec2(1.0)))
        : texture(u_scene, uv).rgb;
    vec3 bloom = texture(u_bloom, uv).rgb;
    vec3 col = scene + bloom * 0.38;

    if (u_retro_mode > 0) {
        float levels = (u_retro_mode == 2) ? 4.0 : 7.0;
        col = floor(col * levels + 0.5) / levels;
        float scan = 0.86 + 0.14 * sin(v_uv.y * u_resolution.y * 1.4 + u_time * 8.0);
        col *= scan;
    }

    frag_color = vec4(clamp(col, 0.0, 1.0), 1.0);
}
"#;
