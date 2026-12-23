//! Star Paws: Kasimir's Holiday Run — WebAssembly + WebGL2 3D Space Shooter.
//!
//! Exports [`StarPawsEngine`] on `wasm32` while keeping `copilots`, `math_rail`, `game`,
//! and `.spmesh` validation 100% host-testable via `cargo test --workspace`.

pub mod copilots;
pub mod game;
pub mod math_rail;

#[cfg(target_arch = "wasm32")]
mod audio;
#[cfg(target_arch = "wasm32")]
mod renderer;

/// Shared binary `.spmesh` (`SPMS` v2: 36-byte PBR+UV vertices + `u32` indices) validation helper.
pub fn parse_spmesh_header(bytes: &[u8]) -> Result<(u32, u32), &'static str> {
    if bytes.len() < 16 {
        return Err("spmesh payload shorter than 16-byte header");
    }
    if &bytes[0..4] != b"SPMS" {
        return Err("invalid spmesh magic");
    }
    let version = u32::from_le_bytes([bytes[4], bytes[5], bytes[6], bytes[7]]);
    if version != 2 {
        return Err("unsupported spmesh version (expected v2)");
    }
    let vcount = u32::from_le_bytes([bytes[8], bytes[9], bytes[10], bytes[11]]);
    let icount = u32::from_le_bytes([bytes[12], bytes[13], bytes[14], bytes[15]]);
    let expected = 16usize
        .saturating_add((vcount as usize).saturating_mul(36))
        .saturating_add((icount as usize).saturating_mul(4));
    if bytes.len() != expected {
        return Err("spmesh byte length mismatch");
    }
    Ok((vcount, icount))
}

#[cfg(target_arch = "wasm32")]
mod wasm_api {
    use glam::Vec2;
    use serde::Serialize;
    use wasm_bindgen::JsCast as _;
    use wasm_bindgen::prelude::*;
    use web_sys::{HtmlCanvasElement, HtmlImageElement, Storage, WebGl2RenderingContext};

    use crate::audio::ArcadeAudio;
    use crate::copilots::{COPILOTS, portrait_url};
    use crate::game::{GamePhase, GameWorld, InputState, MeshId, ScoreEntry};
    use crate::renderer::GlRenderer;

    const SCORES_STORAGE_KEY: &str = "star_paws_leaderboard_v1";
    const CLEARED_STORAGE_KEY: &str = "star_paws_cleared_copilots_v1";

    #[derive(Serialize)]
    struct CopilotCardDto<'a> {
        index: usize,
        id: &'a str,
        name: &'a str,
        callsign: &'a str,
        buff_title: &'a str,
        buff_desc: &'a str,
        accent_hex: &'a str,
        portrait_url: String,
        supports_retro_skins: bool,
        retro_label: &'a str,
        cleared: bool,
    }

    #[derive(Serialize)]
    struct CommsDto<'a> {
        speaker_name: &'a str,
        callsign: &'a str,
        accent_hex: &'a str,
        portrait_url: String,
        text: &'a str,
    }

    #[derive(Serialize)]
    struct HudSnapshot<'a> {
        phase: &'static str,
        sector_index: usize,
        sector_title: &'static str,
        sector_subtitle: &'static str,
        show_sector_banner: bool,
        score: u32,
        shield_pct: u8,
        boost_pct: u8,
        charge_pct: u8,
        lock_count: usize,
        weapon_tier: u8,
        gifts_saved: u32,
        gifts_stolen: u32,
        combo_count: u32,
        aegis_ready: bool,
        boss_active: bool,
        boss_hp_pct: u8,
        boss_shields_remaining: usize,
        rank: &'static str,
        copilot_id: &'static str,
        copilot_name: &'static str,
        copilot_callsign: &'static str,
        copilot_portrait: String,
        retro_label: &'static str,
        target_assist_ndc: Option<[f32; 2]>,
        comms: Option<CommsDto<'a>>,
    }

    #[wasm_bindgen]
    pub struct StarPawsEngine {
        renderer: GlRenderer,
        world: GameWorld,
        audio: ArcadeAudio,
        run_persisted: bool,
    }

    #[wasm_bindgen]
    impl StarPawsEngine {
        #[wasm_bindgen(constructor)]
        pub fn new(canvas_id: &str) -> Result<Self, JsValue> {
            let win = web_sys::window().ok_or_else(|| JsValue::from_str("no browser window"))?;
            let doc = win
                .document()
                .ok_or_else(|| JsValue::from_str("no document"))?;
            let elem = doc
                .get_element_by_id(canvas_id)
                .ok_or_else(|| JsValue::from_str("missing canvas element"))?;
            let canvas: HtmlCanvasElement = elem
                .dyn_into()
                .map_err(|_| JsValue::from_str("element is not an HtmlCanvasElement"))?;

            let ctx_opts = js_sys::Object::new();
            let _ = js_sys::Reflect::set(&ctx_opts, &"alpha".into(), &false.into());
            let _ = js_sys::Reflect::set(&ctx_opts, &"antialias".into(), &true.into());
            let _ = js_sys::Reflect::set(
                &ctx_opts,
                &"powerPreference".into(),
                &"high-performance".into(),
            );

            let raw_ctx = canvas
                .get_context_with_context_options("webgl2", &ctx_opts)
                .map_err(|e| JsValue::from_str(&format!("WebGL2 request failed: {e:?}")))?
                .ok_or_else(|| JsValue::from_str("WebGL2 is not supported on this browser"))?;
            let gl: WebGl2RenderingContext = raw_ctx
                .dyn_into()
                .map_err(|_| JsValue::from_str("failed to cast WebGl2RenderingContext"))?;

            let w = canvas.width() as i32;
            let h = canvas.height() as i32;
            let renderer = GlRenderer::new(gl, w, h).map_err(|e| JsValue::from_str(&e))?;
            let mut world = GameWorld::new();
            world.set_viewport_aspect(w, h);

            Ok(Self {
                renderer,
                world,
                audio: ArcadeAudio::new(),
                run_persisted: false,
            })
        }

        pub fn upload_atlas_image(
            &mut self,
            atlas_id: usize,
            img: &HtmlImageElement,
        ) -> Result<(), JsValue> {
            self.renderer
                .upload_atlas_texture(atlas_id, img)
                .map_err(|e| JsValue::from_str(&e))
        }

        pub fn upload_model(&mut self, slug: &str, bytes: &[u8]) -> Result<(), JsValue> {
            let id = match slug {
                "kasimir_pilot" => MeshId::KasimirPilot,
                "sleigh_hull" => MeshId::SleighHull,
                "krampus_raider" => MeshId::KrampusRaider,
                "krampus_grappler" => MeshId::KrampusGrappler,
                "krampus_boss" => MeshId::KrampusBoss,
                "gift_box" => MeshId::GiftBox,
                "candy_cane" => MeshId::CandyCane,
                "asteroid" => MeshId::Asteroid,
                "coal_mine" => MeshId::CoalMine,
                "comet_core" => MeshId::CometCore,
                other => return Err(JsValue::from_str(&format!("unknown model slug: {other}"))),
            };
            self.renderer
                .upload_spmesh(id, bytes)
                .map_err(|e| JsValue::from_str(&e))
        }

        pub fn resize(&mut self, width: i32, height: i32) -> Result<(), JsValue> {
            self.world.set_viewport_aspect(width, height);
            self.renderer
                .resize(width, height)
                .map_err(|e| JsValue::from_str(&e))
        }

        pub fn unlock_audio(&mut self) {
            self.audio.ensure_unlocked();
        }

        pub fn toggle_mute(&mut self) -> bool {
            self.audio.toggle_mute()
        }

        pub fn select_copilot(&mut self, idx: usize) -> String {
            self.world.select_copilot(idx);
            self.copilots_catalog_json()
        }

        pub fn cycle_retro_skin(&mut self) -> String {
            self.world.cycle_retro_skin();
            self.copilots_catalog_json()
        }

        pub fn start_run(&mut self) {
            self.audio.ensure_unlocked();
            self.run_persisted = false;
            self.world.start_new_run();
        }

        pub fn return_to_hangar(&mut self) {
            self.world.return_to_hangar();
        }

        pub fn copilots_catalog_json(&self) -> String {
            let cleared = load_cleared_copilots();
            let cards: Vec<CopilotCardDto<'_>> = COPILOTS
                .iter()
                .enumerate()
                .map(|(i, c)| CopilotCardDto {
                    index: i,
                    id: c.id,
                    name: c.name,
                    callsign: c.callsign,
                    buff_title: c.buff_title,
                    buff_desc: c.buff_desc,
                    accent_hex: c.accent_hex,
                    portrait_url: portrait_url(i, self.world.retro_skin),
                    supports_retro_skins: c.supports_retro_skins,
                    retro_label: self.world.retro_skin.label(),
                    cleared: cleared.iter().any(|id| id == c.id),
                })
                .collect();
            serde_json::to_string(&cards).unwrap_or_else(|_| "[]".to_string())
        }

        pub fn leaderboard_json(&self) -> String {
            let entries = load_leaderboard();
            serde_json::to_string(&entries).unwrap_or_else(|_| "[]".to_string())
        }

        #[allow(clippy::too_many_arguments)]
        pub fn frame(
            &mut self,
            dt_secs: f32,
            aim_x: f32,
            aim_y: f32,
            move_x: f32,
            move_y: f32,
            fire: bool,
            charge: bool,
            boost: bool,
            brake: bool,
            barrel_roll: bool,
        ) -> String {
            let input = InputState {
                aim: Vec2::new(aim_x.clamp(-1.0, 1.0), aim_y.clamp(-1.0, 1.0)),
                move_axes: Vec2::new(move_x.clamp(-1.0, 1.0), move_y.clamp(-1.0, 1.0)),
                fire_primary: fire,
                charge_torpedo: charge,
                boost,
                brake,
                barrel_roll_pressed: barrel_roll,
            };

            self.world.tick(dt_secs, &input);

            // Persist finished runs once to serverless localStorage!
            if matches!(self.world.phase, GamePhase::Victory | GamePhase::GameOver)
                && !self.run_persisted
            {
                self.run_persisted = true;
                persist_run_score(&self.world);
            }

            if !self.world.sfx_queue.is_empty() {
                self.audio.play_events(&self.world.sfx_queue);
                self.world.sfx_queue.clear();
            }
            self.audio.tick_music(
                dt_secs.clamp(0.001, 0.05),
                self.world.phase == GamePhase::Playing,
                self.world.boss.active,
            );

            self.renderer.render(&self.world);

            let phase_str = match self.world.phase {
                GamePhase::Hangar => "hangar",
                GamePhase::Playing => "playing",
                GamePhase::SectorClear => "sector_clear",
                GamePhase::Victory => "victory",
                GamePhase::GameOver => "game_over",
            };

            let boss_total_max = self.world.boss.max_node_hp * 3.0 + self.world.boss.max_core_hp;
            let boss_cur =
                self.world.boss.shield_nodes_hp.iter().sum::<f32>() + self.world.boss.core_hp;
            let boss_pct = ((boss_cur / boss_total_max).clamp(0.0, 1.0) * 100.0).round() as u8;
            let shields_rem = self
                .world
                .boss
                .shield_nodes_hp
                .iter()
                .filter(|&&h| h > 0.0)
                .count();

            let p_url = portrait_url(self.world.selected_copilot, self.world.retro_skin);
            let comms_dto = self.world.active_comms.as_ref().map(|m| CommsDto {
                speaker_name: m.speaker_name,
                callsign: m.callsign,
                accent_hex: m.accent_hex,
                portrait_url: p_url.clone(),
                text: m.text,
            });

            let cspec = self.world.copilot();
            let snap = HudSnapshot {
                phase: phase_str,
                sector_index: self.world.sector.index(),
                sector_title: self.world.sector.title(),
                sector_subtitle: self.world.sector.subtitle(),
                show_sector_banner: self.world.sector_banner_timer > 0.0,
                score: self.world.score,
                shield_pct: ((self.world.shield / self.world.max_shield).clamp(0.0, 1.0) * 100.0)
                    .round() as u8,
                boost_pct: self.world.boost_energy.clamp(0.0, 100.0).round() as u8,
                charge_pct: (self.world.charge_progress * 100.0).round() as u8,
                lock_count: self.world.locked_enemy_ids.len() + self.world.locked_boss_nodes.len(),
                weapon_tier: self.world.weapon_tier,
                gifts_saved: self.world.gifts_saved,
                gifts_stolen: self.world.gifts_stolen,
                combo_count: self.world.combo_count,
                aegis_ready: self.world.aegis_available,
                boss_active: self.world.boss.active,
                boss_hp_pct: boss_pct,
                boss_shields_remaining: shields_rem,
                rank: self.world.rank_letter(),
                copilot_id: cspec.id,
                copilot_name: cspec.name,
                copilot_callsign: cspec.callsign,
                copilot_portrait: p_url,
                retro_label: self.world.retro_skin.label(),
                target_assist_ndc: self.world.target_assist_ndc,
                comms: comms_dto,
            };

            serde_json::to_string(&snap).unwrap_or_else(|_| "{}".to_string())
        }
    }

    fn local_storage() -> Option<Storage> {
        web_sys::window()?.local_storage().ok().flatten()
    }

    fn load_leaderboard() -> Vec<ScoreEntry> {
        let Some(store) = local_storage() else {
            return Vec::new();
        };
        let Ok(Some(raw)) = store.get_item(SCORES_STORAGE_KEY) else {
            return Vec::new();
        };
        serde_json::from_str(&raw).unwrap_or_default()
    }

    fn load_cleared_copilots() -> Vec<String> {
        let Some(store) = local_storage() else {
            return Vec::new();
        };
        let Ok(Some(raw)) = store.get_item(CLEARED_STORAGE_KEY) else {
            return Vec::new();
        };
        serde_json::from_str(&raw).unwrap_or_default()
    }

    fn persist_run_score(world: &GameWorld) {
        let Some(store) = local_storage() else {
            return;
        };
        let mut list = load_leaderboard();
        let c = world.copilot();
        list.push(ScoreEntry {
            score: world.score,
            gifts_saved: world.gifts_saved,
            copilot_id: c.id.to_string(),
            copilot_name: c.name.to_string(),
            rank: world.rank_letter().to_string(),
            victory: world.phase == GamePhase::Victory,
        });
        list.sort_by_key(|a| std::cmp::Reverse(a.score));
        list.truncate(10);
        if let Ok(json) = serde_json::to_string(&list) {
            let _ = store.set_item(SCORES_STORAGE_KEY, &json);
        }

        if world.phase == GamePhase::Victory {
            let mut cleared = load_cleared_copilots();
            if !cleared.iter().any(|x| x == c.id) {
                cleared.push(c.id.to_string());
                if let Ok(json) = serde_json::to_string(&cleared) {
                    let _ = store.set_item(CLEARED_STORAGE_KEY, &json);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validates_exported_blender_spmeshes() {
        let models_dir = std::path::Path::new("../../site/static/assets/models");
        for slug in [
            "kasimir_pilot",
            "sleigh_hull",
            "krampus_raider",
            "krampus_grappler",
            "krampus_boss",
            "gift_box",
            "candy_cane",
            "asteroid",
            "coal_mine",
            "comet_core",
        ] {
            let p = models_dir.join(format!("{slug}.spmesh"));
            let data = std::fs::read(&p).unwrap_or_else(|e| panic!("missing {}: {e}", p.display()));
            let (vc, ic) = parse_spmesh_header(&data).expect("valid spmesh");
            assert!(vc > 20, "{slug} should have vertices");
            assert!(
                ic >= 36 && ic % 3 == 0,
                "{slug} should have triangle indices"
            );

            // Verify outward CCW winding (positive signed volume) so meshes never render inside-out!
            let mut pos = Vec::with_capacity(vc as usize);
            for i in 0..(vc as usize) {
                let off = 16 + i * 36;
                let x = f32::from_le_bytes(data[off..off + 4].try_into().unwrap());
                let y = f32::from_le_bytes(data[off + 4..off + 8].try_into().unwrap());
                let z = f32::from_le_bytes(data[off + 8..off + 12].try_into().unwrap());
                pos.push([x as f64, y as f64, z as f64]);
            }
            let idx_base = 16 + (vc as usize) * 36;
            let mut signed_vol = 0.0_f64;
            for t in 0..(ic as usize / 3) {
                let ioff = idx_base + t * 12;
                let i0 = u32::from_le_bytes(data[ioff..ioff + 4].try_into().unwrap()) as usize;
                let i1 = u32::from_le_bytes(data[ioff + 4..ioff + 8].try_into().unwrap()) as usize;
                let i2 = u32::from_le_bytes(data[ioff + 8..ioff + 12].try_into().unwrap()) as usize;
                let (p0, p1, p2) = (pos[i0], pos[i1], pos[i2]);
                signed_vol += (p0[0] * (p1[1] * p2[2] - p1[2] * p2[1])
                    - p0[1] * (p1[0] * p2[2] - p1[2] * p2[0])
                    + p0[2] * (p1[0] * p2[1] - p1[1] * p2[0]))
                    / 6.0;
            }
            assert!(
                signed_vol > 0.0,
                "{slug} has inverted winding (signed_vol={signed_vol:.4})"
            );
        }
    }
}
