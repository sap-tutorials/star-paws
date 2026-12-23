//! Core 3D arcade space-shooter simulation, multi-angle squadron choreography,
//! pinpoint camera-ray cursor aiming, weapons, buffs, and Comms state machine.
//!
//! Pure safe Rust (`#![forbid(unsafe_code)]`).

use glam::{Mat4, Quat, Vec2, Vec3};
use serde::{Deserialize, Serialize};

use crate::copilots::{COPILOTS, CopilotModifiers, CopilotSpec, RetroSkin};
use crate::math_rail::{RailFrame, RailTable, SectorId};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MeshId {
    KasimirPilot = 0,
    SleighHull = 1,
    KrampusRaider = 2,
    KrampusGrappler = 3,
    KrampusBoss = 4,
    GiftBox = 5,
    CandyCane = 6,
    Asteroid = 7,
    CoalMine = 8,
    CometCore = 9,
    CockpitGlass = 10,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GamePhase {
    Hangar,
    Playing,
    SectorClear,
    Victory,
    GameOver,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SfxEvent {
    LaserSingle,
    LaserTwin,
    LaserTri,
    LockBeep,
    TorpedoFire,
    CandyPowerup,
    GiftSaved,
    GiftAlert,
    BarrelRoll,
    Deflect,
    PlayerHit,
    AegisBlock,
    EnemyExplode,
    BossPhase,
    BossDefeated,
    CommsOpen,
}

#[derive(Debug, Clone, Default)]
pub struct InputState {
    /// Normalized screen cursor in `[-1.0, 1.0]` (`+X` right, `+Y` up).
    pub aim: Vec2,
    /// Explicit directional dodge input (`WASD` / Arrows) in `[-1.0, 1.0]`.
    pub move_axes: Vec2,
    pub fire_primary: bool,
    pub charge_torpedo: bool,
    pub boost: bool,
    pub brake: bool,
    pub barrel_roll_pressed: bool,
}

#[derive(Debug, Clone)]
pub struct DrawMeshCmd {
    pub mesh: MeshId,
    pub transform: Mat4,
    pub tint: [f32; 4],
    pub hit_flash: f32,
}

#[derive(Debug, Clone, Copy)]
pub struct StreakInstance {
    pub pos: Vec3,
    pub dir: Vec3,
    pub width: f32,
    pub length: f32,
    pub color: [f32; 4],
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EnemyKind {
    Raider,
    Grappler,
    Asteroid,
    CoalMine,
    Comet,
    TrenchPillar,
}

/// Classic *Rogue Squadron* / *Star Fox 64* multi-angle swoop patterns!
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum SwoopPattern {
    None,
    /// Swoops in wide from left/right periphery across the nose, engages, then banks upward!
    FlankSlash {
        side: i8,
    },
    /// Roars past Kasimir from behind/above the camera, flares brakes ahead, and dogfights!
    RearOvertake {
        side: i8,
    },
    /// Dives down from high above (`dir = 1`) or rises from deep below (`dir = -1`)!
    VerticalArc {
        from_top: bool,
    },
    /// Spirals around the curving 3D rail in a banking corkscrew formation!
    Corkscrew,
}

#[derive(Debug, Clone)]
struct Enemy {
    id: u32,
    kind: EnemyKind,
    pattern: SwoopPattern,
    age: f32,
    phase_seed: f32,
    anchor_offset: Vec2,
    rail_s: f32,
    offset: Vec2,
    vel_offset: Vec2,
    speed_s: f32,
    prev_world_pos: Vec3,
    world_vel: Vec3,
    rot: Vec3,
    rot_vel: Vec3,
    scale: f32,
    hp: f32,
    fire_cd: f32,
    hit_flash: f32,
    target_gift_id: Option<u32>,
    towing_gift: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum PickupKind {
    CandyCane,
    HolidayGift,
}

#[derive(Debug, Clone)]
struct Pickup {
    id: u32,
    kind: PickupKind,
    rail_s: f32,
    offset: Vec2,
    spin: f32,
    being_towed_by: Option<u32>,
    rescued_bonus: bool,
    magnet_latched: bool,
    latch_timer: f32,
}

#[derive(Debug, Clone)]
struct Projectile {
    pos: Vec3,
    vel: Vec3,
    cam_ray: Option<(Vec3, Vec3)>,
    friendly: bool,
    homing_target: Option<u32>,
    homing_boss_node: Option<usize>,
    damage: f32,
    radius: f32,
    ttl: f32,
    color: [f32; 4],
    length: f32,
    width: f32,
}

#[derive(Debug, Clone)]
struct Particle {
    pos: Vec3,
    vel: Vec3,
    color: [f32; 4],
    size: f32,
    stretch: f32,
    ttl: f32,
    max_ttl: f32,
}

#[derive(Debug, Clone)]
struct StarDot {
    rel: Vec3,
    tint: [f32; 3],
    size: f32,
}

#[derive(Debug, Clone)]
pub struct BossState {
    pub active: bool,
    pub shield_nodes_hp: [f32; 3],
    pub max_node_hp: f32,
    pub core_hp: f32,
    pub max_core_hp: f32,
    pub sway_phase: f32,
    pub attack_cd: f32,
    pub reinforcement_cd: f32,
    pub hit_flash: f32,
    pub world_pos: Vec3,
    pub node_world_pos: [Vec3; 3],
    pub core_world_pos: Vec3,
}

impl Default for BossState {
    fn default() -> Self {
        Self {
            active: false,
            shield_nodes_hp: [110.0; 3],
            max_node_hp: 110.0,
            core_hp: 280.0,
            max_core_hp: 280.0,
            sway_phase: 0.0,
            attack_cd: 1.8,
            reinforcement_cd: 5.5,
            hit_flash: 0.0,
            world_pos: Vec3::ZERO,
            node_world_pos: [Vec3::ZERO; 3],
            core_world_pos: Vec3::ZERO,
        }
    }
}

#[derive(Debug, Clone)]
pub struct CommsMessage {
    pub speaker_name: &'static str,
    pub callsign: &'static str,
    pub accent_hex: &'static str,
    pub text: &'static str,
    pub remaining: f32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ScoreEntry {
    pub score: u32,
    pub gifts_saved: u32,
    pub copilot_id: String,
    pub copilot_name: String,
    pub rank: String,
    pub victory: bool,
}

pub struct GameWorld {
    pub phase: GamePhase,
    pub sector: SectorId,
    rail_table: RailTable,
    pub viewport_aspect: f32,

    pub selected_copilot: usize,
    pub retro_skin: RetroSkin,
    pub time: f32,
    pub sector_banner_timer: f32,
    pub phase_timer: f32,

    // Player flight & camera state
    pub rail_s: f32,
    pub manual_dodge_offset: Vec2,
    pub player_offset: Vec2,
    pub player_vel: Vec2,
    pub player_world_pos: Vec3,
    pub player_rot: Quat,
    pub camera_pos: Vec3,
    pub camera_target: Vec3,
    pub camera_up: Vec3,
    pub ship_bank: f32,
    pub ship_pitch: f32,
    pub pilot_yaw: f32,
    pub pilot_pitch: f32,
    pub roll_timer: f32,
    pub roll_dir: f32,
    pub roll_cooldown: f32,

    /// Screen NDC `[-1, 1]` of the enemy currently magnetized inside the player's crosshair!
    pub target_assist_ndc: Option<[f32; 2]>,

    pub shield: f32,
    pub max_shield: f32,
    pub shield_regen_delay: f32,
    pub aegis_available: bool,
    pub hit_invuln: f32,
    pub player_hit_flash: f32,
    pub boost_energy: f32,
    pub is_boosting: bool,

    pub weapon_tier: u8,
    pub candy_count: u32,
    pub fire_cooldown: f32,
    pub wing_pod_cooldown: f32,
    pub charge_progress: f32,
    pub locked_enemy_ids: Vec<u32>,
    pub locked_boss_nodes: Vec<usize>,

    pub score: u32,
    pub gifts_saved: u32,
    pub gifts_stolen: u32,
    pub enemies_downed: u32,
    pub combo_count: u32,
    pub combo_timer: f32,

    pub boss: BossState,
    pub active_comms: Option<CommsMessage>,
    comms_cooldown: f32,
    low_hull_warned: bool,

    next_entity_id: u32,
    spawn_cursor_s: f32,
    squad_ambush_cd: f32,
    wave_counter: u32,
    rng_state: u64,

    enemies: Vec<Enemy>,
    pickups: Vec<Pickup>,
    projectiles: Vec<Projectile>,
    particles: Vec<Particle>,
    stars: Vec<StarDot>,

    pub mesh_cmds: Vec<DrawMeshCmd>,
    pub streak_cmds: Vec<StreakInstance>,
    pub sfx_queue: Vec<SfxEvent>,
}

impl GameWorld {
    #[must_use]
    pub fn new() -> Self {
        let mut rng = 0xCA51_4D12_2026_u64;
        let mut stars = Vec::with_capacity(950);
        for _ in 0..950 {
            let rx = (next_f32(&mut rng) * 2.0 - 1.0) * 95.0;
            let ry = (next_f32(&mut rng) * 2.0 - 1.0) * 65.0;
            let rz = -next_f32(&mut rng) * 220.0;
            let pick = next_f32(&mut rng);
            let tint = if pick < 0.16 {
                [1.0, 0.86, 0.55]
            } else if pick < 0.32 {
                [0.62, 0.88, 1.0]
            } else if pick < 0.40 {
                [1.0, 0.62, 0.72]
            } else {
                [0.95, 0.98, 1.0]
            };
            stars.push(StarDot {
                rel: Vec3::new(rx, ry, rz),
                tint,
                size: 0.08 + next_f32(&mut rng) * 0.16,
            });
        }

        let mut world = Self {
            phase: GamePhase::Hangar,
            sector: SectorId::SugarplumBelt,
            rail_table: RailTable::build(SectorId::SugarplumBelt),
            viewport_aspect: 16.0 / 10.0,
            selected_copilot: 0,
            retro_skin: RetroSkin::Modern,
            time: 0.0,
            sector_banner_timer: 0.0,
            phase_timer: 0.0,
            rail_s: 0.0,
            manual_dodge_offset: Vec2::ZERO,
            player_offset: Vec2::ZERO,
            player_vel: Vec2::ZERO,
            player_world_pos: Vec3::ZERO,
            player_rot: Quat::IDENTITY,
            camera_pos: Vec3::new(0.0, 1.8, 7.5),
            camera_target: Vec3::ZERO,
            camera_up: Vec3::Y,
            ship_bank: 0.0,
            ship_pitch: 0.0,
            pilot_yaw: 0.0,
            pilot_pitch: 0.0,
            roll_timer: 0.0,
            roll_dir: 1.0,
            roll_cooldown: 0.0,
            target_assist_ndc: None,
            shield: 100.0,
            max_shield: 100.0,
            shield_regen_delay: 0.0,
            aegis_available: false,
            hit_invuln: 0.0,
            player_hit_flash: 0.0,
            boost_energy: 100.0,
            is_boosting: false,
            weapon_tier: 1,
            candy_count: 0,
            fire_cooldown: 0.0,
            wing_pod_cooldown: 0.0,
            charge_progress: 0.0,
            locked_enemy_ids: Vec::new(),
            locked_boss_nodes: Vec::new(),
            score: 0,
            gifts_saved: 0,
            gifts_stolen: 0,
            enemies_downed: 0,
            combo_count: 0,
            combo_timer: 0.0,
            boss: BossState::default(),
            active_comms: None,
            comms_cooldown: 0.0,
            low_hull_warned: false,
            next_entity_id: 1,
            spawn_cursor_s: 80.0,
            squad_ambush_cd: 1.2,
            wave_counter: 0,
            rng_state: rng,
            enemies: Vec::with_capacity(112),
            pickups: Vec::with_capacity(48),
            projectiles: Vec::with_capacity(256),
            particles: Vec::with_capacity(512),
            stars,
            mesh_cmds: Vec::with_capacity(160),
            streak_cmds: Vec::with_capacity(1800),
            sfx_queue: Vec::with_capacity(16),
        };
        world.update_hangar_scene();
        world
    }

    pub fn set_viewport_aspect(&mut self, width: i32, height: i32) {
        self.viewport_aspect = (width.max(1) as f32) / (height.max(1) as f32);
    }

    /// Exact shared camera `proj * view` matrix used by BOTH `GlRenderer` and cursor raycasting!
    /// Guarantees 1:1 pixel accuracy between the 2D HUD crosshair and 3D laser trajectories.
    #[must_use]
    pub fn camera_matrices(&self) -> (Mat4, Mat4, Mat4) {
        let fov = if self.is_boosting {
            66.0_f32.to_radians()
        } else {
            58.0_f32.to_radians()
        };
        let proj = Mat4::perspective_rh_gl(fov, self.viewport_aspect.max(0.4), 0.35, 340.0);
        let view = Mat4::look_at_rh(self.camera_pos, self.camera_target, self.camera_up);
        (proj, view, proj * view)
    }

    #[must_use]
    pub fn copilot(&self) -> &'static CopilotSpec {
        &COPILOTS[self.selected_copilot.min(COPILOTS.len() - 1)]
    }

    #[must_use]
    pub fn mods(&self) -> CopilotModifiers {
        self.copilot().mods
    }

    pub fn select_copilot(&mut self, idx: usize) {
        if idx < COPILOTS.len() {
            self.selected_copilot = idx;
            if !COPILOTS[idx].supports_retro_skins {
                self.retro_skin = RetroSkin::Modern;
            }
        }
    }

    pub fn cycle_retro_skin(&mut self) {
        if self.copilot().supports_retro_skins {
            self.retro_skin = self.retro_skin.next();
        } else {
            self.retro_skin = RetroSkin::Modern;
        }
    }

    pub fn start_new_run(&mut self) {
        let mods = self.mods();
        self.phase = GamePhase::Playing;
        self.score = 0;
        self.gifts_saved = 0;
        self.gifts_stolen = 0;
        self.enemies_downed = 0;
        self.combo_count = 0;
        self.combo_timer = 0.0;
        self.weapon_tier = mods.start_weapon_tier;
        self.candy_count = 0;
        self.shield = self.max_shield;
        self.boost_energy = 100.0;
        self.rng_state = 0x5A17_A9A9_1225_u64 ^ (self.selected_copilot as u64 * 7919);
        self.setup_sector(SectorId::SugarplumBelt, true);
    }

    pub fn return_to_hangar(&mut self) {
        self.phase = GamePhase::Hangar;
        self.enemies.clear();
        self.pickups.clear();
        self.projectiles.clear();
        self.particles.clear();
        self.active_comms = None;
        self.boss.active = false;
        self.target_assist_ndc = None;
    }

    fn setup_sector(&mut self, sector: SectorId, announce_launch: bool) {
        self.sector = sector;
        if self.rail_table.sector() != sector {
            self.rail_table = RailTable::build(sector);
        }
        self.rail_s = 0.0;
        self.manual_dodge_offset = Vec2::ZERO;
        self.player_offset = Vec2::ZERO;
        self.player_vel = Vec2::ZERO;
        self.roll_timer = 0.0;
        self.roll_cooldown = 0.0;
        self.charge_progress = 0.0;
        self.locked_enemy_ids.clear();
        self.locked_boss_nodes.clear();
        self.enemies.clear();
        self.pickups.clear();
        self.projectiles.clear();
        self.boss = BossState::default();
        self.aegis_available = self.mods().sector_aegis_charge;
        self.low_hull_warned = false;
        self.sector_banner_timer = 3.6;
        self.spawn_cursor_s = 70.0;
        self.squad_ambush_cd = 0.8;
        self.wave_counter = 0;

        while self.spawn_cursor_s < 260.0 {
            let s = self.spawn_cursor_s;
            self.spawn_environment_at(s);
            self.spawn_cursor_s += self.env_spacing();
        }
        // Launch two immediate multi-angle squadrons (flank slash + rear overhead overtake) so action arcs in right away!
        self.spawn_swooping_squadron();
        self.spawn_swooping_squadron();
        self.squad_ambush_cd = 2.6;

        if announce_launch {
            self.push_comms(self.copilot().lines.launch, 5.2, true);
        } else if sector == SectorId::AuroraCometNebula {
            self.push_comms(
                "Banking into the Swirling Nebula—watch for flanking raiders and Frost-Comets!",
                4.5,
                true,
            );
        } else if sector == SectorId::KrampusDreadnought {
            self.push_comms(
                "Dreadnought Trench ahead! Carve the turns and prepare to circle Mecha-Krampus!",
                4.8,
                true,
            );
        }
    }

    const fn sector_rail_length(&self) -> f32 {
        match self.sector {
            SectorId::SugarplumBelt => 980.0,
            SectorId::AuroraCometNebula => 1080.0,
            SectorId::KrampusDreadnought => 920.0,
        }
    }

    const fn env_spacing(&self) -> f32 {
        match self.sector {
            SectorId::SugarplumBelt => 42.0,
            SectorId::AuroraCometNebula => 38.0,
            SectorId::KrampusDreadnought => 34.0,
        }
    }

    fn alloc_id(&mut self) -> u32 {
        let id = self.next_entity_id;
        self.next_entity_id = self.next_entity_id.wrapping_add(1).max(1);
        id
    }

    fn push_comms(&mut self, text: &'static str, duration: f32, force: bool) {
        if !force && self.comms_cooldown > 0.0 {
            return;
        }
        let spec = self.copilot();
        self.active_comms = Some(CommsMessage {
            speaker_name: spec.name,
            callsign: spec.callsign,
            accent_hex: spec.accent_hex,
            text,
            remaining: duration,
        });
        self.comms_cooldown = if force { 2.4 } else { 6.5 };
        self.sfx_queue.push(SfxEvent::CommsOpen);
    }

    #[must_use]
    pub fn rank_letter(&self) -> &'static str {
        if self.phase == GamePhase::Victory && self.score >= 16_000 && self.gifts_saved >= 10 {
            "S+"
        } else if self.score >= 12_000 {
            "S"
        } else if self.score >= 7_500 {
            "A"
        } else if self.score >= 4_000 {
            "B"
        } else {
            "C"
        }
    }

    pub fn tick(&mut self, dt_raw: f32, input: &InputState) {
        let dt = dt_raw.clamp(0.001, 0.05);
        self.time += dt;
        self.comms_cooldown = (self.comms_cooldown - dt).max(0.0);
        self.sector_banner_timer = (self.sector_banner_timer - dt).max(0.0);

        if let Some(comms) = &mut self.active_comms {
            comms.remaining -= dt;
            if comms.remaining <= 0.0 {
                self.active_comms = None;
            }
        }

        match self.phase {
            GamePhase::Hangar => {
                self.update_hangar_scene();
                return;
            }
            GamePhase::SectorClear => {
                self.phase_timer -= dt;
                self.update_particles(dt);
                if self.phase_timer <= 0.0
                    && let Some(next_sec) = self.sector.next()
                {
                    self.phase = GamePhase::Playing;
                    self.setup_sector(next_sec, false);
                }
                self.build_render_lists();
                return;
            }
            GamePhase::Victory | GamePhase::GameOver => {
                self.update_particles(dt);
                self.build_render_lists();
                return;
            }
            GamePhase::Playing => {}
        }

        self.step_playing(dt, input);
        self.build_render_lists();
    }

    fn update_hangar_scene(&mut self) {
        self.mesh_cmds.clear();
        self.streak_cmds.clear();
        self.target_assist_ndc = None;

        let angle = (self.time * 0.55).sin() * 0.95;
        let cam_dist = 5.6;
        self.camera_pos = Vec3::new(
            angle.sin() * cam_dist,
            1.55 + (self.time * 0.9).sin() * 0.22,
            angle.cos() * cam_dist,
        );
        self.camera_target = Vec3::new(0.0, 0.28, -0.2);
        self.camera_up = Vec3::Y;

        let hover_y = 0.68 + (self.time * 2.1).sin() * 0.16;
        let gentle_roll = (self.time * 1.4).sin() * 0.12;
        let ship_pos = Vec3::new(0.0, hover_y, 0.0);
        let ship_rot = Quat::from_rotation_y(std::f32::consts::PI)
            * Quat::from_rotation_z(gentle_roll)
            * Quat::from_rotation_x(0.05);

        self.append_sleigh_and_kasimir(
            ship_pos,
            ship_rot,
            (self.time * 1.9).sin() * 0.35,
            (self.time * 1.3).cos() * 0.08,
            0.0,
            false,
        );

        for i in 0..4 {
            let a = self.time * 0.4 + i as f32 * 1.57;
            let r = 5.8 + (i % 2) as f32 * 1.6;
            let p = Vec3::new(
                a.cos() * r,
                -0.6 + (a * 2.0).sin() * 1.1,
                -3.5 - (i as f32) * 1.8,
            );
            let mesh = if i % 2 == 0 {
                MeshId::CandyCane
            } else {
                MeshId::GiftBox
            };
            let m = Mat4::from_scale_rotation_translation(
                Vec3::splat(0.75),
                Quat::from_rotation_y(self.time * 1.5 + i as f32),
                p,
            );
            self.mesh_cmds.push(DrawMeshCmd {
                mesh,
                transform: m,
                tint: [1.0, 1.0, 1.0, 1.0],
                hit_flash: 0.0,
            });
        }

        for star in self.stars.iter().take(420) {
            let z = ((star.rel.z + self.time * 18.0).rem_euclid(180.0)) - 160.0;
            self.streak_cmds.push(StreakInstance {
                pos: Vec3::new(star.rel.x * 0.6, star.rel.y * 0.6, z),
                dir: Vec3::Z,
                width: star.size * 0.85,
                length: 0.85,
                color: [star.tint[0], star.tint[1], star.tint[2], 0.78],
            });
        }
    }

    fn step_playing(&mut self, dt: f32, input: &InputState) {
        let mods = self.mods();

        // 1. Boost / Brake & Forward Advancement Along Curving 3D Rail
        if input.boost && self.boost_energy > 4.0 && !input.brake {
            self.is_boosting = true;
            self.boost_energy = (self.boost_energy - 34.0 * dt).max(0.0);
        } else {
            self.is_boosting = false;
            self.boost_energy = (self.boost_energy + 18.0 * mods.boost_regen_mult * dt).min(100.0);
        }

        let base_speed = match self.sector {
            SectorId::SugarplumBelt => 35.0,
            SectorId::AuroraCometNebula => 39.0,
            SectorId::KrampusDreadnought => 42.0,
        };
        let speed_mult = if self.is_boosting {
            1.58
        } else if input.brake {
            0.66
        } else {
            1.0
        };
        let forward_speed = base_speed * speed_mult;
        self.rail_s += forward_speed * dt;

        // 2. Combo & Shield Timers
        if self.combo_timer > 0.0 {
            self.combo_timer -= dt;
            if self.combo_timer <= 0.0 {
                self.combo_count = 0;
            }
        }
        self.hit_invuln = (self.hit_invuln - dt).max(0.0);
        self.player_hit_flash = (self.player_hit_flash - dt * 3.5).max(0.0);
        if self.shield_regen_delay > 0.0 {
            self.shield_regen_delay -= dt;
        } else if self.shield < self.max_shield {
            self.shield = (self.shield + 5.5 * mods.shield_regen_mult * dt).min(self.max_shield);
        }

        // 3. Barrel Roll
        self.roll_cooldown = (self.roll_cooldown - dt).max(0.0);
        if input.barrel_roll_pressed && self.roll_timer <= 0.0 && self.roll_cooldown <= 0.0 {
            self.roll_timer = 0.56;
            self.roll_cooldown = 0.85;
            self.roll_dir = if input.aim.x < -0.05 || input.move_axes.x < -0.05 {
                1.0
            } else {
                -1.0
            };
            self.sfx_queue.push(SfxEvent::BarrelRoll);

            if mods.roll_mine_shockwave {
                let p_s = self.rail_s;
                let mut cleared = 0_u32;
                for e in &mut self.enemies {
                    if e.kind == EnemyKind::CoalMine && (e.rail_s - p_s).abs() < 65.0 {
                        e.hp = 0.0;
                        cleared += 1;
                    }
                }
                if cleared > 0 {
                    self.score += cleared * 150;
                }
            }
        }
        if self.roll_timer > 0.0 {
            self.roll_timer = (self.roll_timer - dt).max(0.0);
        }

        // 4. Decoupled Flight & Camera Setup (Panzer Dragoon / Rogue Squadron PC style!)
        // WASD/Arrows steer Kasimir's hull dodge offset; Mouse/Reticle aims freely across 100% of screen
        // while gently banking the ship ~52% toward the cursor so the ship stays responsive without blocking edges!
        if input.move_axes.length_squared() > 0.01 {
            self.manual_dodge_offset += input.move_axes * (18.0 * mods.agility_mult * dt);
            self.manual_dodge_offset = self
                .manual_dodge_offset
                .clamp(Vec2::new(-10.5, -6.5), Vec2::new(10.5, 6.5));
        } else {
            // Gently relax manual WASD offset back toward neutral when keys are released
            self.manual_dodge_offset *= (1.0 - 1.8 * dt).max(0.0);
        }

        let target_offset = Vec2::new(
            (input.aim.x * 8.6 + self.manual_dodge_offset.x).clamp(-13.8, 13.8),
            (input.aim.y * 5.2 + self.manual_dodge_offset.y).clamp(-7.8, 7.8),
        );
        let follow_stiffness = 7.6 * mods.agility_mult;
        let delta_off = target_offset - self.player_offset;
        self.player_vel = self
            .player_vel
            .lerp(delta_off * follow_stiffness, (12.0 * dt).min(1.0));
        self.player_offset += self.player_vel * dt;

        let rail = self.rail_table.sample(self.rail_s);
        self.player_world_pos =
            rail.pos + rail.right * self.player_offset.x + rail.up * self.player_offset.y;

        // Position chase camera along the curving 3D rail FIRST so our cursor raycast uses the EXACT frame camera!
        let cam_back = if self.is_boosting { 10.6 } else { 8.8 };
        let cam_rail = self.rail_table.sample((self.rail_s - cam_back).max(0.0));
        self.camera_pos = cam_rail.pos
            + cam_rail.right * (self.player_offset.x * 0.45)
            + cam_rail.up * (self.player_offset.y * 0.42 + 2.35);

        let look_rail = self.rail_table.sample(self.rail_s + 28.0);
        self.camera_target = look_rail.pos
            + look_rail.right * (self.player_offset.x * 0.42)
            + look_rail.up * (self.player_offset.y * 0.38 + 0.45);
        self.camera_up = cam_rail.up;

        // 5. Compute Exact 3D Aim Convergence Point Under the Screen Reticle!
        // High-velocity bolts (235 m/s + ship rail carry) reach dogfight range (~52m) in 0.18s
        // so shots land dead-center inside your moving crosshair even during steep banked 3D turns!
        let bolt_speed = 235.0 * mods.bolt_speed_mult;
        let (aim_target_world, assist_ndc) = self.compute_aim_target(input.aim, bolt_speed);
        self.target_assist_ndc = assist_ndc;

        // Orient Kasimir's Sleigh-Fighter nose directly toward `aim_target_world` + banking roll!
        let desired_nose_fwd = (aim_target_world - self.player_world_pos).normalize_or_zero();
        let blended_fwd = if desired_nose_fwd.length_squared() > 0.5 {
            rail.forward.lerp(desired_nose_fwd, 0.72).normalize()
        } else {
            rail.forward
        };

        let target_bank = (-self.player_vel.x * 0.046 + rail.bank_hint * 0.85).clamp(-0.92, 0.92);
        self.ship_bank += (target_bank - self.ship_bank) * (10.0 * dt).min(1.0);

        let roll_spin = if self.roll_timer > 0.0 {
            let p = 1.0 - (self.roll_timer / 0.56);
            self.roll_dir * p * std::f32::consts::TAU
        } else {
            0.0
        };

        let ship_right = blended_fwd.cross(rail.up).normalize_or_zero();
        let ship_right = if ship_right.length_squared() > 0.5 {
            ship_right
        } else {
            rail.right
        };
        let ship_up = ship_right.cross(blended_fwd).normalize();
        let nose_basis = Mat4::from_cols(
            ship_right.extend(0.0),
            ship_up.extend(0.0),
            (-blended_fwd).extend(0.0),
            Vec3::ZERO.extend(1.0),
        );
        self.player_rot =
            Quat::from_mat4(&nose_basis) * Quat::from_rotation_z(self.ship_bank + roll_spin);

        // Kasimir's 3D head turns inside the cockpit to look right where you're aiming!
        let desired_head_yaw = (-input.aim.x * 0.62).clamp(-0.68, 0.68);
        let desired_head_pitch =
            (input.aim.y * 0.34 + if self.is_boosting { 0.14 } else { 0.0 }).clamp(-0.36, 0.42);
        self.pilot_yaw += (desired_head_yaw - self.pilot_yaw) * (11.0 * dt).min(1.0);
        self.pilot_pitch += (desired_head_pitch - self.pilot_pitch) * (11.0 * dt).min(1.0);

        self.spawn_thruster_trail(blended_fwd);

        // 6. Environment Spawning + Multi-Angle Swooping Squadron Choreography!
        let sector_end = self.sector_rail_length();
        if self.rail_s < sector_end - 85.0 {
            while self.spawn_cursor_s < self.rail_s + 245.0
                && self.spawn_cursor_s < sector_end - 40.0
            {
                let s = self.spawn_cursor_s;
                self.spawn_environment_at(s);
                self.spawn_cursor_s += self.env_spacing();
            }

            self.squad_ambush_cd -= dt;
            if self.squad_ambush_cd <= 0.0 {
                self.spawn_swooping_squadron();
                self.squad_ambush_cd = match self.sector {
                    SectorId::SugarplumBelt => 3.3,
                    SectorId::AuroraCometNebula => 2.8,
                    SectorId::KrampusDreadnought => 2.5,
                };
            }
        } else if self.sector == SectorId::KrampusDreadnought && !self.boss.active {
            self.boss.active = true;
            self.sfx_queue.push(SfxEvent::BossPhase);
            self.push_comms(self.copilot().lines.boss_intro, 5.8, true);
        } else if self.sector != SectorId::KrampusDreadnought && self.rail_s >= sector_end {
            self.phase = GamePhase::SectorClear;
            self.phase_timer = 2.6;
            self.add_score(1_500);
            self.sfx_queue.push(SfxEvent::CandyPowerup);
            return;
        }

        // 7. Weapons Converging Directly onto `aim_target_world`!
        let ship_rail_vel = rail.forward * forward_speed;
        let lock_world_space = assist_ndc.is_some();
        self.handle_weapons(
            dt,
            input,
            aim_target_world,
            bolt_speed,
            ship_rail_vel,
            lock_world_space,
            &rail,
            &mods,
        );

        // 8. Update Pickups, Swooping Enemies, Boss, Projectiles & Particles
        self.update_pickups(dt, forward_speed, &mods);
        self.update_enemies(dt, forward_speed, &mods);
        if self.boss.active {
            self.update_boss(dt, &mods);
        }
        self.update_projectiles(dt, &mods);
        self.update_particles(dt);
    }

    /// Unprojects `input_aim` `(x, y)` through `(proj * view)^-1` so blasters fire along the EXACT
    /// ray beneath the player's cursor/reticle, with smart velocity-led target convergence when hovering near an enemy!
    fn compute_aim_target(&self, input_aim: Vec2, bolt_speed: f32) -> (Vec3, Option<[f32; 2]>) {
        let (_, _, vp) = self.camera_matrices();
        let inv_vp = vp.inverse();

        let ndc_x = input_aim.x.clamp(-0.98, 0.98);
        let ndc_y = input_aim.y.clamp(-0.98, 0.98);
        let p_near = inv_vp.project_point3(Vec3::new(ndc_x, ndc_y, -1.0));
        let p_far = inv_vp.project_point3(Vec3::new(ndc_x, ndc_y, 1.0));
        let ray_dir = (p_far - p_near).normalize_or_zero();
        // Converge at 56m from camera (~47m ahead of Kasimir — exact Raider & Grappler dogfight pocket!)
        let default_target = self.camera_pos + ray_dir * 56.0;

        // Check if any targetable enemy or boss weak-point sits inside the crosshair assist circle!
        let assist_radius = 0.16_f32; // Generous arcade snap circle around reticle
        let mut best_dist = assist_radius;
        let mut best_target: Option<(Vec3, [f32; 2])> = None;

        for e in &self.enemies {
            if e.hp <= 0.0 || e.kind == EnemyKind::TrenchPillar {
                continue;
            }
            let epos = self.enemy_world_pos(e);
            let dist_to_ship = epos.distance(self.player_world_pos);
            if !(8.0..175.0).contains(&dist_to_ship) {
                continue;
            }
            let clip = vp * epos.extend(1.0);
            if clip.w <= 0.2 {
                continue;
            }
            let screen_ndc = Vec2::new(clip.x / clip.w, clip.y / clip.w);
            let delta = Vec2::new(
                (screen_ndc.x - ndc_x) * (self.viewport_aspect * 0.65),
                screen_ndc.y - ndc_y,
            );
            let d = delta.length();
            if d < best_dist {
                best_dist = d;
                let tof = dist_to_ship / bolt_speed.max(80.0);
                let led_pos = epos + e.world_vel * (tof * 0.78);
                best_target = Some((led_pos, [screen_ndc.x, screen_ndc.y]));
            }
        }

        if self.boss.active {
            let shields_up = self.boss.shield_nodes_hp.iter().any(|&h| h > 0.0);
            if shields_up {
                for (i, &hp) in self.boss.shield_nodes_hp.iter().enumerate() {
                    if hp > 0.0 {
                        let bpos = self.boss.node_world_pos[i];
                        let clip = vp * bpos.extend(1.0);
                        if clip.w > 0.2 {
                            let s_ndc = Vec2::new(clip.x / clip.w, clip.y / clip.w);
                            let d = Vec2::new(
                                (s_ndc.x - ndc_x) * (self.viewport_aspect * 0.65),
                                s_ndc.y - ndc_y,
                            )
                            .length();
                            if d < best_dist + 0.03 {
                                best_dist = d;
                                best_target = Some((bpos, [s_ndc.x, s_ndc.y]));
                            }
                        }
                    }
                }
            } else {
                let bpos = self.boss.core_world_pos;
                let clip = vp * bpos.extend(1.0);
                if clip.w > 0.2 {
                    let s_ndc = Vec2::new(clip.x / clip.w, clip.y / clip.w);
                    let d = Vec2::new(
                        (s_ndc.x - ndc_x) * (self.viewport_aspect * 0.65),
                        s_ndc.y - ndc_y,
                    )
                    .length();
                    if d < best_dist + 0.04 {
                        best_target = Some((bpos, [s_ndc.x, s_ndc.y]));
                    }
                }
            }
        }

        match best_target {
            Some((world_pt, ndc)) => (world_pt, Some(ndc)),
            None => (default_target, None),
        }
    }

    fn spawn_thruster_trail(&mut self, forward: Vec3) {
        let right = self.player_rot * Vec3::X;
        let up = self.player_rot * Vec3::Y;
        let back = -(self.player_rot * Vec3::NEG_Z);
        let boost_col = if self.is_boosting {
            [0.35, 0.95, 1.0, 0.95]
        } else {
            [1.0, 0.65, 0.22, 0.82]
        };
        for side in [-0.36_f32, 0.36_f32] {
            let nozzle = self.player_world_pos + right * side + up * 0.08 + back * 2.05;
            self.particles.push(Particle {
                pos: nozzle,
                vel: -forward * (if self.is_boosting { 16.0 } else { 8.0 }),
                color: boost_col,
                size: if self.is_boosting { 0.28 } else { 0.19 },
                stretch: if self.is_boosting { 2.4 } else { 1.3 },
                ttl: 0.14,
                max_ttl: 0.14,
            });
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn handle_weapons(
        &mut self,
        dt: f32,
        input: &InputState,
        aim_target_world: Vec3,
        bolt_speed: f32,
        ship_rail_vel: Vec3,
        lock_world_space: bool,
        rail: &RailFrame,
        mods: &CopilotModifiers,
    ) {
        self.fire_cooldown = (self.fire_cooldown - dt).max(0.0);
        self.wing_pod_cooldown = (self.wing_pod_cooldown - dt).max(0.0);

        let (_, cur_view, _) = self.camera_matrices();
        let target_cam = cur_view.transform_point3(aim_target_world);
        let make_cam_ray = |muzzle: Vec3, spd: f32| -> Option<(Vec3, Vec3)> {
            if lock_world_space {
                None
            } else {
                let m_cam = cur_view.transform_point3(muzzle);
                Some((m_cam, (target_cam - m_cam).normalize_or_zero() * spd))
            }
        };

        let base_dmg = 19.0 * mods.bolt_damage_mult;
        let ship_right = self.player_rot * Vec3::X;
        let ship_fwd = self.player_rot * Vec3::NEG_Z;

        if input.fire_primary && self.fire_cooldown <= 0.0 {
            let interval = match self.weapon_tier {
                1 => 0.13,
                2 => 0.115,
                _ => 0.105,
            } / mods.fire_rate_mult;
            self.fire_cooldown = interval;

            match self.weapon_tier {
                1 => {
                    let muzzle = self.player_world_pos + ship_fwd * 2.1;
                    let dir = (aim_target_world - muzzle).normalize_or_zero();
                    self.projectiles.push(Projectile {
                        pos: muzzle,
                        vel: ship_rail_vel + dir * bolt_speed,
                        cam_ray: make_cam_ray(muzzle, bolt_speed),
                        friendly: true,
                        homing_target: None,
                        homing_boss_node: None,
                        damage: base_dmg,
                        radius: 1.45,
                        ttl: 1.4,
                        color: [1.0, 0.25, 0.35, 1.0],
                        length: 4.2,
                        width: 0.26,
                    });
                    self.sfx_queue.push(SfxEvent::LaserSingle);
                }
                2 => {
                    for (side, col) in [
                        (-1.45_f32, [1.0, 0.22, 0.32, 1.0]),
                        (1.45_f32, [0.22, 1.0, 0.48, 1.0]),
                    ] {
                        let muzzle = self.player_world_pos + ship_right * side + ship_fwd * 1.7;
                        let dir = (aim_target_world - muzzle).normalize_or_zero();
                        self.projectiles.push(Projectile {
                            pos: muzzle,
                            vel: ship_rail_vel + dir * bolt_speed,
                            cam_ray: make_cam_ray(muzzle, bolt_speed),
                            friendly: true,
                            homing_target: None,
                            homing_boss_node: None,
                            damage: base_dmg * 0.84,
                            radius: 1.5,
                            ttl: 1.4,
                            color: col,
                            length: 4.4,
                            width: 0.26,
                        });
                    }
                    self.sfx_queue.push(SfxEvent::LaserTwin);
                }
                _ => {
                    let offsets = [-1.6_f32, 0.0, 1.6];
                    let spread = [-0.032_f32, 0.0, 0.032];
                    let cols = [
                        [1.0, 0.22, 0.32, 1.0],
                        [1.0, 0.90, 0.28, 1.0],
                        [0.22, 1.0, 0.48, 1.0],
                    ];
                    for i in 0..3 {
                        let muzzle =
                            self.player_world_pos + ship_right * offsets[i] + ship_fwd * 1.8;
                        let base_d = (aim_target_world - muzzle).normalize_or_zero();
                        let dir = (base_d + rail.right * spread[i]).normalize();
                        let cam_r = if lock_world_space {
                            None
                        } else {
                            let m_cam = cur_view.transform_point3(muzzle);
                            let t_cam = target_cam + Vec3::new(spread[i] * 38.0, 0.0, 0.0);
                            Some((m_cam, (t_cam - m_cam).normalize_or_zero() * bolt_speed))
                        };
                        self.projectiles.push(Projectile {
                            pos: muzzle,
                            vel: ship_rail_vel + dir * bolt_speed,
                            cam_ray: cam_r,
                            friendly: true,
                            homing_target: None,
                            homing_boss_node: None,
                            damage: base_dmg * 0.76,
                            radius: 1.55,
                            ttl: 1.45,
                            color: cols[i],
                            length: 4.5,
                            width: 0.28,
                        });
                    }
                    self.sfx_queue.push(SfxEvent::LaserTri);
                }
            }
        }

        if mods.boost_wing_blasters && self.is_boosting && self.wing_pod_cooldown <= 0.0 {
            self.wing_pod_cooldown = 0.14;
            for side in [-2.2_f32, 2.2_f32] {
                let muzzle = self.player_world_pos + ship_right * side;
                let dir = (aim_target_world - muzzle).normalize_or_zero();
                self.projectiles.push(Projectile {
                    pos: muzzle,
                    vel: ship_rail_vel + dir * (bolt_speed * 1.08),
                    cam_ray: make_cam_ray(muzzle, bolt_speed * 1.08),
                    friendly: true,
                    homing_target: None,
                    homing_boss_node: None,
                    damage: base_dmg * 0.56,
                    radius: 1.35,
                    ttl: 1.25,
                    color: [0.28, 0.92, 1.0, 1.0],
                    length: 3.6,
                    width: 0.22,
                });
            }
        }

        // Charge Lock-On Homing Star-Torpedo
        let aim_dir = (aim_target_world - self.player_world_pos).normalize_or_zero();
        let max_locks = 1 + mods.extra_lock_targets;
        if input.charge_torpedo {
            let prev = self.charge_progress;
            self.charge_progress =
                (self.charge_progress + dt * 1.4 * mods.lock_speed_mult).min(1.0);
            if prev < 1.0 && self.charge_progress >= 1.0 {
                self.sfx_queue.push(SfxEvent::LockBeep);
            }
            self.refresh_lock_targets(aim_dir, max_locks);
        } else if self.charge_progress >= 0.60 {
            self.fire_homing_torpedoes(aim_dir, mods);
            self.charge_progress = 0.0;
            self.locked_enemy_ids.clear();
            self.locked_boss_nodes.clear();
        } else {
            self.charge_progress = (self.charge_progress - dt * 2.5).max(0.0);
            if self.charge_progress <= 0.05 {
                self.locked_enemy_ids.clear();
                self.locked_boss_nodes.clear();
            }
        }
    }

    fn refresh_lock_targets(&mut self, aim_dir: Vec3, max_locks: usize) {
        self.locked_enemy_ids.clear();
        self.locked_boss_nodes.clear();

        if self.boss.active {
            for (idx, &hp) in self.boss.shield_nodes_hp.iter().enumerate() {
                if hp > 0.0 && self.locked_boss_nodes.len() < max_locks {
                    self.locked_boss_nodes.push(idx);
                }
            }
            if self.locked_boss_nodes.is_empty() {
                self.locked_boss_nodes.push(3);
            }
        }

        let mut candidates: Vec<(f32, u32)> = self
            .enemies
            .iter()
            .filter(|e| e.hp > 0.0 && e.kind != EnemyKind::TrenchPillar)
            .filter_map(|e| {
                let to_e = self.enemy_world_pos(e) - self.player_world_pos;
                let dist = to_e.length();
                if !(8.0..170.0).contains(&dist) {
                    return None;
                }
                let dot = (to_e / dist).dot(aim_dir);
                if dot > 0.84 { Some((dot, e.id)) } else { None }
            })
            .collect();
        candidates.sort_by(|a, b| b.0.total_cmp(&a.0));

        for (_, id) in candidates {
            if self.locked_enemy_ids.len() + self.locked_boss_nodes.len() >= max_locks {
                break;
            }
            self.locked_enemy_ids.push(id);
        }
    }

    fn fire_homing_torpedoes(&mut self, aim_dir: Vec3, mods: &CopilotModifiers) {
        let mut fired = 0;
        let enemy_targets = self.locked_enemy_ids.clone();
        let boss_targets = self.locked_boss_nodes.clone();

        for eid in enemy_targets {
            self.projectiles.push(Projectile {
                pos: self.player_world_pos + Vec3::new((fired as f32 - 0.5) * 0.8, -0.35, 0.0),
                vel: aim_dir * 102.0,
                cam_ray: None,
                friendly: true,
                homing_target: Some(eid),
                homing_boss_node: None,
                damage: 72.0 * mods.bolt_damage_mult,
                radius: 2.3,
                ttl: 2.8,
                color: [1.0, 0.84, 0.20, 1.0],
                length: 4.8,
                width: 0.44,
            });
            fired += 1;
        }
        for bnode in boss_targets {
            self.projectiles.push(Projectile {
                pos: self.player_world_pos + Vec3::new((fired as f32 - 0.5) * 0.8, -0.35, 0.0),
                vel: aim_dir * 102.0,
                cam_ray: None,
                friendly: true,
                homing_target: None,
                homing_boss_node: Some(bnode),
                damage: 68.0 * mods.bolt_damage_mult,
                radius: 2.4,
                ttl: 2.8,
                color: [1.0, 0.84, 0.20, 1.0],
                length: 4.8,
                width: 0.44,
            });
            fired += 1;
        }
        if fired == 0 {
            self.projectiles.push(Projectile {
                pos: self.player_world_pos,
                vel: aim_dir * 108.0,
                cam_ray: None,
                friendly: true,
                homing_target: None,
                homing_boss_node: None,
                damage: 68.0 * mods.bolt_damage_mult,
                radius: 2.2,
                ttl: 2.3,
                color: [1.0, 0.84, 0.20, 1.0],
                length: 4.8,
                width: 0.44,
            });
        }
        self.sfx_queue.push(SfxEvent::TorpedoFire);
    }

    /// Spawns choreographed Krampus Raider squadrons that swoop in from the sides,
    /// dive from high above, overtake from behind Kasimir's wings, or spiral in corkscrews!
    fn spawn_swooping_squadron(&mut self) {
        self.wave_counter = self.wave_counter.wrapping_add(1);
        let pattern_idx = self.wave_counter % 5;
        let side: i8 = if next_f32(&mut self.rng_state) < 0.5 {
            -1
        } else {
            1
        };
        let count = match self.sector {
            SectorId::SugarplumBelt => 3,
            SectorId::AuroraCometNebula => 3,
            SectorId::KrampusDreadnought => 4,
        };

        for i in 0..count {
            let id = self.alloc_id();
            let slot_x = (i as f32 - (count as f32 - 1.0) * 0.5) * 6.5;
            let slot_y = next_signed(&mut self.rng_state) * 3.8;
            let anchor = Vec2::new(slot_x, slot_y);

            let (pattern, start_s, start_off) = match pattern_idx {
                0 => (
                    SwoopPattern::FlankSlash { side },
                    self.rail_s + 32.0 + i as f32 * 7.0,
                    Vec2::new(f32::from(side) * 44.0, 12.0 + i as f32 * 2.5),
                ),
                1 => (
                    SwoopPattern::RearOvertake { side },
                    (self.rail_s - 14.0 - i as f32 * 6.0).max(2.0),
                    Vec2::new(
                        f32::from(side) * (10.0 + i as f32 * 3.0),
                        7.5 + i as f32 * 1.5,
                    ),
                ),
                2 => {
                    let from_top = side > 0;
                    (
                        SwoopPattern::VerticalArc { from_top },
                        self.rail_s + 38.0 + i as f32 * 6.5,
                        Vec2::new(slot_x * 1.3, if from_top { 34.0 } else { -30.0 }),
                    )
                }
                3 => (
                    SwoopPattern::Corkscrew,
                    self.rail_s + 85.0 + i as f32 * 10.0,
                    Vec2::new(14.0, 0.0),
                ),
                _ => (
                    SwoopPattern::FlankSlash { side: -side },
                    self.rail_s + 36.0 + i as f32 * 7.5,
                    Vec2::new(f32::from(-side) * 42.0, -10.0 + i as f32 * 3.0),
                ),
            };

            let rf = self.rail_table.sample(start_s);
            let wpos = rf.pos + rf.right * start_off.x + rf.up * start_off.y;
            let fcd = 1.1 + next_f32(&mut self.rng_state) * 1.2 + i as f32 * 0.25;

            self.enemies.push(Enemy {
                id,
                kind: EnemyKind::Raider,
                pattern,
                age: -(i as f32 * 0.22), // Staggered V-wingman timing!
                phase_seed: i as f32 * (std::f32::consts::TAU / count as f32),
                anchor_offset: anchor,
                rail_s: start_s,
                offset: start_off,
                vel_offset: Vec2::ZERO,
                speed_s: 0.0,
                prev_world_pos: wpos,
                world_vel: Vec3::ZERO,
                rot: Vec3::ZERO,
                rot_vel: Vec3::ZERO,
                scale: 1.18,
                hp: 26.0,
                fire_cd: fcd,
                hit_flash: 0.0,
                target_gift_id: None,
                towing_gift: false,
            });
        }
    }

    /// Spawns spatial landmarks, Candy Cane gates, Gift Convoys + Grapplers, Asteroids, Comets & Trench Pylons!
    fn spawn_environment_at(&mut self, s: f32) {
        let sector = self.sector;
        let roll = next_f32(&mut self.rng_state);

        // Holiday Gift Crate + Swooping Krampus Gift-Grappler Ambush!
        if roll < 0.36 {
            let gx = next_signed(&mut self.rng_state) * 9.0;
            let gy = next_signed(&mut self.rng_state) * 4.2 - 1.0;
            let gift_id = self.alloc_id();
            let spin = next_f32(&mut self.rng_state) * std::f32::consts::TAU;
            self.pickups.push(Pickup {
                id: gift_id,
                kind: PickupKind::HolidayGift,
                rail_s: s,
                offset: Vec2::new(gx, gy),
                spin,
                being_towed_by: None,
                rescued_bonus: false,
                magnet_latched: false,
                latch_timer: 0.0,
            });

            // Grappler dives in from high side rather than straight ahead!
            let grappler_id = self.alloc_id();
            let side = if next_f32(&mut self.rng_state) < 0.5 {
                -1.0
            } else {
                1.0
            };
            let start_off = Vec2::new(gx + side * 24.0, gy + 16.0);
            let rf = self.rail_table.sample(s + 8.0);
            let wpos = rf.pos + rf.right * start_off.x + rf.up * start_off.y;
            self.enemies.push(Enemy {
                id: grappler_id,
                kind: EnemyKind::Grappler,
                pattern: SwoopPattern::None,
                age: 0.0,
                phase_seed: 0.0,
                anchor_offset: Vec2::new(gx, gy + 3.6),
                rail_s: s + 8.0,
                offset: start_off,
                vel_offset: Vec2::ZERO,
                speed_s: 12.0,
                prev_world_pos: wpos,
                world_vel: Vec3::ZERO,
                rot: Vec3::ZERO,
                rot_vel: Vec3::ZERO,
                scale: 1.28,
                hp: 46.0,
                fire_cd: 1.6,
                hit_flash: 0.0,
                target_gift_id: Some(gift_id),
                towing_gift: false,
            });
        }

        // Candy Cane Powerup Gates along the curve
        if next_f32(&mut self.rng_state) < 0.34 {
            let id = self.alloc_id();
            let ox = next_signed(&mut self.rng_state) * 9.5;
            let oy = next_signed(&mut self.rng_state) * 5.0;
            self.pickups.push(Pickup {
                id,
                kind: PickupKind::CandyCane,
                rail_s: s + 15.0,
                offset: Vec2::new(ox, oy),
                spin: 0.0,
                being_towed_by: None,
                rescued_bonus: false,
                magnet_latched: false,
                latch_timer: 0.0,
            });
        }

        match sector {
            SectorId::SugarplumBelt => {
                // Wide scenic asteroid field framing the curved canyon (plus occasional cross-drifters)
                for i in 0..3 {
                    let id = self.alloc_id();
                    let sc = if i == 0 {
                        2.6 + next_f32(&mut self.rng_state) * 2.4
                    } else {
                        1.3 + next_f32(&mut self.rng_state) * 1.7
                    };
                    let rs = s + next_signed(&mut self.rng_state) * 15.0;
                    // Place mega-boulders more toward outer canyon rims so curves feel dramatic!
                    let side = if next_f32(&mut self.rng_state) < 0.5 {
                        -1.0
                    } else {
                        1.0
                    };
                    let ox = if i == 0 {
                        side * (12.0 + next_f32(&mut self.rng_state) * 10.0)
                    } else {
                        next_signed(&mut self.rng_state) * 14.5
                    };
                    let oy = next_signed(&mut self.rng_state) * 8.5;
                    let vx = next_signed(&mut self.rng_state) * 2.2;
                    let vy = next_signed(&mut self.rng_state) * 1.5;
                    let rx = next_f32(&mut self.rng_state) * 6.0;
                    let ry = next_f32(&mut self.rng_state) * 6.0;
                    let rf = self.rail_table.sample(rs.max(0.0));
                    let wpos = rf.pos + rf.right * ox + rf.up * oy;
                    self.enemies.push(Enemy {
                        id,
                        kind: EnemyKind::Asteroid,
                        pattern: SwoopPattern::None,
                        age: 0.0,
                        phase_seed: 0.0,
                        anchor_offset: Vec2::ZERO,
                        rail_s: rs,
                        offset: Vec2::new(ox, oy),
                        vel_offset: Vec2::new(vx, vy),
                        speed_s: -3.5,
                        prev_world_pos: wpos,
                        world_vel: Vec3::ZERO,
                        rot: Vec3::new(rx, ry, 0.0),
                        rot_vel: Vec3::new(1.1, -0.9, 0.7),
                        scale: sc,
                        hp: 20.0 * sc,
                        fire_cd: 99.0,
                        hit_flash: 0.0,
                        target_gift_id: None,
                        towing_gift: false,
                    });
                }
            }
            SectorId::AuroraCometNebula => {
                for _ in 0..2 {
                    let id = self.alloc_id();
                    let rs = s + next_signed(&mut self.rng_state) * 10.0;
                    let ox = next_signed(&mut self.rng_state) * 11.5;
                    let oy = next_signed(&mut self.rng_state) * 6.5;
                    let rf = self.rail_table.sample(rs.max(0.0));
                    let wpos = rf.pos + rf.right * ox + rf.up * oy;
                    self.enemies.push(Enemy {
                        id,
                        kind: EnemyKind::CoalMine,
                        pattern: SwoopPattern::None,
                        age: 0.0,
                        phase_seed: 0.0,
                        anchor_offset: Vec2::ZERO,
                        rail_s: rs,
                        offset: Vec2::new(ox, oy),
                        vel_offset: Vec2::ZERO,
                        speed_s: 0.0,
                        prev_world_pos: wpos,
                        world_vel: Vec3::ZERO,
                        rot: Vec3::ZERO,
                        rot_vel: Vec3::new(0.8, 1.4, 0.5),
                        scale: 1.35,
                        hp: 20.0,
                        fire_cd: 99.0,
                        hit_flash: 0.0,
                        target_gift_id: None,
                        towing_gift: false,
                    });
                }
                if next_f32(&mut self.rng_state) < 0.72 {
                    let id = self.alloc_id();
                    let side = if next_f32(&mut self.rng_state) < 0.5 {
                        -1.0
                    } else {
                        1.0
                    };
                    let oy = next_signed(&mut self.rng_state) * 10.0;
                    let vy = -oy * 0.45 + next_signed(&mut self.rng_state) * 3.0;
                    let rf = self.rail_table.sample(s + 18.0);
                    let wpos = rf.pos + rf.right * (side * 26.0) + rf.up * oy;
                    self.enemies.push(Enemy {
                        id,
                        kind: EnemyKind::Comet,
                        pattern: SwoopPattern::None,
                        age: 0.0,
                        phase_seed: 0.0,
                        anchor_offset: Vec2::ZERO,
                        rail_s: s + 18.0,
                        offset: Vec2::new(side * 26.0, oy),
                        vel_offset: Vec2::new(-side * 15.5, vy),
                        speed_s: -11.0,
                        prev_world_pos: wpos,
                        world_vel: Vec3::ZERO,
                        rot: Vec3::ZERO,
                        rot_vel: Vec3::new(2.2, 1.7, 1.1),
                        scale: 1.6,
                        hp: 34.0,
                        fire_cd: 99.0,
                        hit_flash: 0.0,
                        target_gift_id: None,
                        towing_gift: false,
                    });
                }
            }
            SectorId::KrampusDreadnought => {
                let id = self.alloc_id();
                let horiz = next_f32(&mut self.rng_state) < 0.5;
                let flip = next_f32(&mut self.rng_state) < 0.5;
                let lane = if horiz {
                    Vec2::new(0.0, if flip { 6.0 } else { -6.0 })
                } else {
                    Vec2::new(if flip { 10.0 } else { -10.0 }, 0.0)
                };
                let rf = self.rail_table.sample(s);
                let wpos = rf.pos + rf.right * lane.x + rf.up * lane.y;
                self.enemies.push(Enemy {
                    id,
                    kind: EnemyKind::TrenchPillar,
                    pattern: SwoopPattern::None,
                    age: 0.0,
                    phase_seed: 0.0,
                    anchor_offset: Vec2::ZERO,
                    rail_s: s,
                    offset: lane,
                    vel_offset: Vec2::ZERO,
                    speed_s: 0.0,
                    prev_world_pos: wpos,
                    world_vel: Vec3::ZERO,
                    rot: Vec3::new(
                        0.0,
                        0.0,
                        if horiz {
                            std::f32::consts::FRAC_PI_2
                        } else {
                            0.0
                        },
                    ),
                    rot_vel: Vec3::ZERO,
                    scale: 2.2,
                    hp: 9999.0,
                    fire_cd: 99.0,
                    hit_flash: 0.0,
                    target_gift_id: None,
                    towing_gift: false,
                });

                if next_f32(&mut self.rng_state) < 0.55 {
                    let mid = self.alloc_id();
                    let ox = next_signed(&mut self.rng_state) * 9.0;
                    let oy = next_signed(&mut self.rng_state) * 5.0;
                    let rf2 = self.rail_table.sample(s + 16.0);
                    let wpos2 = rf2.pos + rf2.right * ox + rf2.up * oy;
                    self.enemies.push(Enemy {
                        id: mid,
                        kind: EnemyKind::CoalMine,
                        pattern: SwoopPattern::None,
                        age: 0.0,
                        phase_seed: 0.0,
                        anchor_offset: Vec2::ZERO,
                        rail_s: s + 16.0,
                        offset: Vec2::new(ox, oy),
                        vel_offset: Vec2::ZERO,
                        speed_s: 0.0,
                        prev_world_pos: wpos2,
                        world_vel: Vec3::ZERO,
                        rot: Vec3::ZERO,
                        rot_vel: Vec3::new(1.2, 1.6, 0.4),
                        scale: 1.3,
                        hp: 20.0,
                        fire_cd: 99.0,
                        hit_flash: 0.0,
                        target_gift_id: None,
                        towing_gift: false,
                    });
                }
            }
        }
    }

    fn enemy_world_pos(&self, e: &Enemy) -> Vec3 {
        let rf = self.rail_table.sample(e.rail_s.max(0.0));
        rf.pos + rf.right * e.offset.x + rf.up * e.offset.y
    }

    fn pickup_world_pos(&self, p: &Pickup) -> Vec3 {
        let rf = self.rail_table.sample(p.rail_s.max(0.0));
        rf.pos + rf.right * p.offset.x + rf.up * p.offset.y
    }

    fn add_score(&mut self, pts: u32) {
        let mult = self.mods().score_mult * (1.0 + (self.combo_count.min(10) as f32) * 0.12);
        self.score = self
            .score
            .saturating_add((pts as f32 * mult).round() as u32);
    }

    fn update_pickups(&mut self, dt: f32, player_speed_s: f32, mods: &CopilotModifiers) {
        let collect_r = 4.2 * mods.pickup_radius_mult.min(1.6);
        let magnet_r = 11.5 * mods.pickup_radius_mult;
        let mut collected_candy = 0_u32;
        let mut saved_gifts = 0_u32;
        let mut collect_fx_positions: Vec<(Vec3, [f32; 4])> = Vec::new();

        for p in &mut self.pickups {
            p.spin += dt * 2.6;
            let rf = self.rail_table.sample(p.rail_s.max(0.0));
            let wpos = rf.pos + rf.right * p.offset.x + rf.up * p.offset.y;
            let dist = (self.player_world_pos - wpos).length();

            // Only latch pickups that are ahead of or alongside Kasimir (NEVER drag missed items behind the ship into the camera!)
            if p.being_towed_by.is_none()
                && !p.magnet_latched
                && dist < magnet_r
                && p.rail_s >= self.rail_s - 2.0
                && p.rail_s <= self.rail_s + 26.0
            {
                p.magnet_latched = true;
            }

            if p.being_towed_by.is_some() {
                p.magnet_latched = false;
                p.latch_timer = 0.0;
            } else if p.magnet_latched {
                p.latch_timer += dt;
                // Advance WITH the ship + fast closing speed so the pickup zips straight into Kasimir's hull in <0.25s!
                p.rail_s += player_speed_s * dt;
                let ds = self.rail_s - p.rail_s;
                p.rail_s += ds.clamp(-48.0 * dt, 48.0 * dt);
                let doff = self.player_offset - p.offset;
                let step = (42.0 * dt).min(doff.length());
                if step > 1e-4 {
                    p.offset += doff.normalize_or_zero() * step;
                }
            }

            let rf_after = self.rail_table.sample(p.rail_s.max(0.0));
            let wpos_after = rf_after.pos + rf_after.right * p.offset.x + rf_after.up * p.offset.y;
            let dist_after = (self.player_world_pos - wpos_after).length();

            if p.being_towed_by.is_none() && (dist_after < collect_r || p.latch_timer > 0.28) {
                p.rail_s = -9999.0;
                match p.kind {
                    PickupKind::CandyCane => {
                        collected_candy += 1;
                        collect_fx_positions.push((self.player_world_pos, [1.0, 0.35, 0.48, 1.0]));
                    }
                    PickupKind::HolidayGift => {
                        saved_gifts += if p.rescued_bonus { 2 } else { 1 };
                        collect_fx_positions.push((self.player_world_pos, [0.35, 1.0, 0.58, 1.0]));
                    }
                }
            }
        }

        for (fx_pos, col) in collect_fx_positions {
            for _ in 0..10 {
                let vx = next_signed(&mut self.rng_state) * 16.0;
                let vy = next_signed(&mut self.rng_state) * 16.0;
                let vz = next_signed(&mut self.rng_state) * 16.0;
                self.particles.push(Particle {
                    pos: fx_pos,
                    vel: Vec3::new(vx, vy, vz),
                    color: col,
                    size: 0.26,
                    stretch: 1.9,
                    ttl: 0.30,
                    max_ttl: 0.30,
                });
            }
        }

        if collected_candy > 0 {
            self.candy_count += collected_candy;
            let prev_tier = self.weapon_tier;
            self.weapon_tier = (self.weapon_tier + 1).min(3);
            if mods.candy_heal_every_5 {
                self.shield = (self.shield + 22.0).min(self.max_shield);
            } else {
                self.shield = (self.shield + 8.0).min(self.max_shield);
            }
            self.add_score(400 * collected_candy);
            self.sfx_queue.push(SfxEvent::CandyPowerup);
            if self.weapon_tier > prev_tier {
                self.push_comms(self.copilot().lines.powerup, 4.2, false);
            }
        }

        if saved_gifts > 0 {
            self.gifts_saved += saved_gifts;
            self.combo_count = self.combo_count.saturating_add(1);
            self.combo_timer = 6.5 * mods.combo_timer_mult;
            self.add_score(650 * saved_gifts);
            self.sfx_queue.push(SfxEvent::GiftSaved);
        }

        self.pickups.retain(|p| p.rail_s > self.rail_s - 24.0);
    }

    fn update_enemies(&mut self, dt: f32, player_speed_s: f32, mods: &CopilotModifiers) {
        let mut spawned_bolts: Vec<Projectile> = Vec::new();
        let mut trigger_thief_alert = false;
        let mut player_collision_dmg = 0.0_f32;
        let mut comet_sparks: Vec<(Vec3, [f32; 4])> = Vec::new();

        for e in &mut self.enemies {
            e.hit_flash = (e.hit_flash - dt * 4.5).max(0.0);
            e.rot += e.rot_vel * dt;
            e.age += dt;

            match e.kind {
                EnemyKind::Raider => {
                    let t = e.age.max(0.0);
                    match e.pattern {
                        SwoopPattern::FlankSlash { side } => {
                            // Swoop inward from ±44m flank, dogfight at 44–54m ahead, then peel high & opposite!
                            let s_front = self.rail_s + 46.0 + (t * 1.4 + e.phase_seed).sin() * 6.0;
                            e.rail_s += (s_front - e.rail_s) * (3.8 * dt).min(1.0)
                                + player_speed_s * 0.85 * dt * 0.15;
                            let target_xy = if t < 1.5 {
                                let k = smoothstep01(t / 1.5);
                                Vec2::new(f32::from(side) * 44.0, 12.0).lerp(e.anchor_offset, k)
                            } else if t < 5.2 {
                                let wt = t - 1.5;
                                e.anchor_offset
                                    + Vec2::new(
                                        (wt * 2.1 + e.phase_seed).sin() * 7.5,
                                        (wt * 3.1 + e.phase_seed).cos() * 4.2,
                                    )
                            } else {
                                // Peel out gracefully across the opposite upper corner!
                                let out_t = t - 5.2;
                                e.anchor_offset
                                    + Vec2::new(
                                        f32::from(-side) * out_t * 18.0,
                                        out_t * out_t * 5.5,
                                    )
                            };
                            e.offset = e.offset.lerp(target_xy, (5.5 * dt).min(1.0));
                            if t > 7.5 {
                                e.hp = -1.0;
                            }
                        }
                        SwoopPattern::RearOvertake { side } => {
                            // Streak past Kasimir from behind/above into forward combat zone, then weave!
                            if t < 1.35 {
                                e.rail_s += (player_speed_s + 44.0) * dt;
                                let target_xy =
                                    Vec2::new(f32::from(side) * 8.5, 4.5 - (t / 1.35) * 3.5);
                                e.offset = e.offset.lerp(target_xy, (4.5 * dt).min(1.0));
                            } else if t < 5.6 {
                                let desired_s = self.rail_s + 48.0 + e.phase_seed * 2.5;
                                e.rail_s += (desired_s - e.rail_s) * (3.2 * dt).min(1.0)
                                    + player_speed_s * dt * 0.88;
                                let wt = t - 1.35;
                                let target_xy = e.anchor_offset
                                    + Vec2::new(
                                        (wt * 2.4 + e.phase_seed).cos() * 8.8,
                                        (wt * 1.9 + e.phase_seed).sin() * 4.8,
                                    );
                                e.offset = e.offset.lerp(target_xy, (4.2 * dt).min(1.0));
                            } else {
                                e.rail_s -= 22.0 * dt;
                                e.offset.x += f32::from(side) * 20.0 * dt;
                            }
                        }
                        SwoopPattern::VerticalArc { from_top } => {
                            let desired_s = self.rail_s + 44.0 + (t + e.phase_seed).cos() * 5.0;
                            e.rail_s += (desired_s - e.rail_s) * (3.6 * dt).min(1.0)
                                + player_speed_s * dt * 0.12;
                            let start_y = if from_top { 34.0 } else { -30.0 };
                            let target_xy = if t < 1.4 {
                                let k = smoothstep01(t / 1.4);
                                Vec2::new(e.anchor_offset.x * 1.3, start_y).lerp(e.anchor_offset, k)
                            } else if t < 5.4 {
                                let wt = t - 1.4;
                                e.anchor_offset
                                    + Vec2::new(
                                        (wt * 2.6 + e.phase_seed).sin() * 8.2,
                                        (wt * 1.8 + e.phase_seed).sin() * 5.0,
                                    )
                            } else {
                                let out_t = t - 5.4;
                                e.anchor_offset
                                    + Vec2::new(
                                        out_t * 14.0,
                                        if from_top { -1.0 } else { 1.0 } * out_t * 15.0,
                                    )
                            };
                            e.offset = e.offset.lerp(target_xy, (5.2 * dt).min(1.0));
                            if t > 7.6 {
                                e.hp = -1.0;
                            }
                        }
                        SwoopPattern::Corkscrew | SwoopPattern::None => {
                            e.rail_s += (player_speed_s * 0.52) * dt;
                            let ang = t * 2.2 + e.phase_seed;
                            let r = 10.5 - (t * 0.5).min(3.5);
                            let target_xy = Vec2::new(ang.cos() * r, ang.sin() * (r * 0.68));
                            e.offset = e.offset.lerp(target_xy, (5.0 * dt).min(1.0));
                        }
                    }

                    e.fire_cd -= dt;
                    let ds = e.rail_s - self.rail_s;
                    if e.fire_cd <= 0.0 && e.age > 0.8 && (20.0..115.0).contains(&ds) {
                        e.fire_cd = 2.05;
                        let rf = self.rail_table.sample(e.rail_s.max(0.0));
                        let epos = rf.pos + rf.right * e.offset.x + rf.up * e.offset.y;
                        let dir = (self.player_world_pos - epos).normalize_or_zero();
                        spawned_bolts.push(Projectile {
                            pos: epos,
                            vel: dir * 66.0,
                            cam_ray: None,
                            friendly: false,
                            homing_target: None,
                            homing_boss_node: None,
                            damage: 12.5,
                            radius: 1.05,
                            ttl: 2.8,
                            color: [0.35, 1.0, 0.25, 1.0],
                            length: 3.2,
                            width: 0.24,
                        });
                    }
                }
                EnemyKind::Grappler => {
                    // Swoop down from high flank onto the Holiday Gift, then haul it upward!
                    let desired_s = self.rail_s + 42.0;
                    if (e.rail_s - desired_s).abs() < 55.0 {
                        e.rail_s += (desired_s - e.rail_s) * (2.2 * dt).min(1.0)
                            + player_speed_s * 0.45 * dt;
                    } else {
                        e.rail_s += e.speed_s * dt;
                    }

                    if !e.towing_gift {
                        e.offset = e.offset.lerp(e.anchor_offset, (3.2 * dt).min(1.0));
                    }

                    if let Some(gid) = e.target_gift_id
                        && let Some(gift) = self.pickups.iter_mut().find(|p| p.id == gid)
                    {
                        if !e.towing_gift
                            && (e.rail_s - self.rail_s) < 92.0
                            && e.offset.distance(e.anchor_offset) < 4.5
                        {
                            e.towing_gift = true;
                            gift.being_towed_by = Some(e.id);
                            trigger_thief_alert = true;
                        }
                        if e.towing_gift {
                            let climb = 3.0 * mods.thief_slow_mult * dt;
                            e.offset.y += climb;
                            e.offset.x += (self.time * 1.8 + e.id as f32).sin() * 2.2 * dt;
                            gift.rail_s = e.rail_s;
                            gift.offset = Vec2::new(e.offset.x, e.offset.y - 3.4);
                            if e.offset.y > 16.0 {
                                gift.rail_s = -9999.0;
                                e.hp = -1.0;
                                self.gifts_stolen += 1;
                            }
                        }
                    }
                }
                EnemyKind::Asteroid => {
                    e.rail_s += e.speed_s * dt;
                    e.offset += e.vel_offset * dt;
                }
                EnemyKind::CoalMine => {
                    e.offset.y += (self.time * 2.5 + e.id as f32).sin() * 0.6 * dt;
                }
                EnemyKind::Comet => {
                    e.rail_s += e.speed_s * dt;
                    e.offset += e.vel_offset * dt;
                    let rf = self.rail_table.sample(e.rail_s.max(0.0));
                    let cpos = rf.pos + rf.right * e.offset.x + rf.up * e.offset.y;
                    comet_sparks.push((cpos, [0.42, 0.94, 1.0, 0.92]));
                }
                EnemyKind::TrenchPillar => {}
            }

            // Track exact 3D world velocity for lead-aim prediction & banking ship orientation!
            let rf = self.rail_table.sample(e.rail_s.max(0.0));
            let cur_wpos = rf.pos + rf.right * e.offset.x + rf.up * e.offset.y;
            let inst_vel = (cur_wpos - e.prev_world_pos) / dt.max(0.001);
            e.world_vel = e.world_vel.lerp(inst_vel, (12.0 * dt).min(1.0));
            e.prev_world_pos = cur_wpos;

            // Emit glowing crimson/amber swoop contrails behind Krampus Raiders so players visibly see curved 3D attack arcs!
            if e.kind == EnemyKind::Raider && e.age >= 0.0 {
                comet_sparks.push((cur_wpos, [1.0, 0.36, 0.14, 0.72]));
            }

            if e.hp > 0.0 {
                let hit_r = match e.kind {
                    EnemyKind::TrenchPillar => 2.5,
                    _ => 1.35 * e.scale,
                };
                if cur_wpos.distance(self.player_world_pos) < hit_r + 1.15 {
                    player_collision_dmg = player_collision_dmg.max(match e.kind {
                        EnemyKind::CoalMine => 22.0,
                        EnemyKind::TrenchPillar => 18.0,
                        _ => 16.0,
                    });
                    if e.kind != EnemyKind::TrenchPillar {
                        e.hp = 0.0;
                    }
                }
            }
        }

        for (cpos, col) in comet_sparks {
            let vx = next_signed(&mut self.rng_state) * 3.0;
            let vy = next_signed(&mut self.rng_state) * 3.0;
            self.particles.push(Particle {
                pos: cpos,
                vel: Vec3::new(vx, vy, 8.0),
                color: col,
                size: 0.48,
                stretch: 2.6,
                ttl: 0.45,
                max_ttl: 0.45,
            });
        }

        self.projectiles.extend(spawned_bolts);
        if trigger_thief_alert {
            self.sfx_queue.push(SfxEvent::GiftAlert);
            self.push_comms(self.copilot().lines.thief_alert, 4.4, false);
        }
        if player_collision_dmg > 0.0 {
            self.damage_player(player_collision_dmg, mods);
        }

        self.cleanup_destroyed_enemies(mods);
    }

    fn cleanup_destroyed_enemies(&mut self, mods: &CopilotModifiers) {
        let mut dead_positions: Vec<(Vec3, EnemyKind, u32)> = Vec::new();
        for e in &self.enemies {
            if e.hp <= 0.0 && e.hp > -0.5 {
                dead_positions.push((self.enemy_world_pos(e), e.kind, e.id));
            }
        }

        for (pos, kind, eid) in dead_positions {
            self.enemies_downed += 1;
            self.sfx_queue.push(SfxEvent::EnemyExplode);
            self.spawn_explosion(pos, kind);

            if kind == EnemyKind::Grappler {
                for p in &mut self.pickups {
                    if p.being_towed_by == Some(eid) {
                        p.being_towed_by = None;
                        p.rescued_bonus = true;
                    }
                }
                self.add_score(450);
                self.push_comms(self.copilot().lines.nice_shot, 3.8, false);
            } else {
                let pts = match kind {
                    EnemyKind::Raider => 250,
                    EnemyKind::Comet => 350,
                    EnemyKind::CoalMine => 180,
                    EnemyKind::Asteroid => 120,
                    _ => 150,
                };
                self.add_score(pts);
            }

            if kind == EnemyKind::Asteroid
                && mods.asteroid_candy_bonus
                && next_f32(&mut self.rng_state) < 0.42
            {
                let id = self.alloc_id();
                self.pickups.push(Pickup {
                    id,
                    kind: PickupKind::CandyCane,
                    rail_s: self.rail_s + 26.0,
                    offset: self.player_offset * 0.7,
                    spin: 0.0,
                    being_towed_by: None,
                    rescued_bonus: false,
                    magnet_latched: false,
                    latch_timer: 0.0,
                });
            }
        }

        let min_s = self.rail_s - 24.0;
        self.enemies.retain(|e| e.hp > 0.0 && e.rail_s > min_s);
    }

    fn update_boss(&mut self, dt: f32, mods: &CopilotModifiers) {
        self.boss.hit_flash = (self.boss.hit_flash - dt * 4.0).max(0.0);
        self.boss.sway_phase += dt * 0.85;

        let boss_s = self.rail_s + 54.0;
        let rf = self.rail_table.sample(boss_s);
        let sway_x = self.boss.sway_phase.sin() * 9.5;
        let sway_y = (self.boss.sway_phase * 1.6).cos() * 3.6 + 1.2;

        let wpos = rf.pos + rf.right * sway_x + rf.up * sway_y;
        self.boss.world_pos = wpos;
        self.boss.node_world_pos = [
            wpos - rf.right * 6.2 + rf.up * 0.4,
            wpos + rf.right * 6.2 + rf.up * 0.4,
            wpos + rf.up * 4.4,
        ];
        self.boss.core_world_pos = wpos - rf.forward * 2.8 + rf.up * 0.3;

        self.boss.attack_cd -= dt;
        if self.boss.attack_cd <= 0.0 {
            let shields_up = self.boss.shield_nodes_hp.iter().any(|&h| h > 0.0);
            self.boss.attack_cd = if shields_up { 1.45 } else { 1.05 };
            for (idx, &nhp) in self.boss.shield_nodes_hp.iter().enumerate() {
                if nhp > 0.0 || !shields_up {
                    let origin = if shields_up {
                        self.boss.node_world_pos[idx]
                    } else {
                        self.boss.core_world_pos + rf.right * ((idx as f32 - 1.0) * 3.2)
                    };
                    let dir = (self.player_world_pos - origin).normalize_or_zero();
                    self.projectiles.push(Projectile {
                        pos: origin,
                        vel: dir * 72.0,
                        cam_ray: None,
                        friendly: false,
                        homing_target: None,
                        homing_boss_node: None,
                        damage: 14.0,
                        radius: 1.2,
                        ttl: 2.8,
                        color: [1.0, 0.25, 0.12, 1.0],
                        length: 3.8,
                        width: 0.32,
                    });
                }
            }
        }

        self.boss.reinforcement_cd -= dt;
        if self.boss.reinforcement_cd <= 0.0 {
            self.boss.reinforcement_cd = 5.8;
            let cid = self.alloc_id();
            let cox = next_signed(&mut self.rng_state) * 9.0;
            let coy = next_signed(&mut self.rng_state) * 4.5;
            self.pickups.push(Pickup {
                id: cid,
                kind: PickupKind::CandyCane,
                rail_s: self.rail_s + 65.0,
                offset: Vec2::new(cox, coy),
                spin: 0.0,
                being_towed_by: None,
                rescued_bonus: false,
                magnet_latched: false,
                latch_timer: 0.0,
            });
            self.spawn_swooping_squadron();
        }

        if self.boss.core_hp <= 0.0 {
            self.boss.active = false;
            self.phase = GamePhase::Victory;
            self.add_score(5_000 + (self.shield.round() as u32) * 15);
            self.sfx_queue.push(SfxEvent::BossDefeated);
            for i in 0..5 {
                let offset = Vec3::new((i as f32 - 2.0) * 2.5, (i % 2) as f32 * 2.0, 0.0);
                self.spawn_explosion(self.boss.world_pos + offset, EnemyKind::Grappler);
            }
            let _ = mods;
            self.push_comms(
                "MECHA-KRAMPUS DEFEATED! Kasimir saved every holiday gift for the community!",
                8.0,
                true,
            );
        }
    }

    fn update_projectiles(&mut self, dt: f32, mods: &CopilotModifiers) {
        let (_, cur_view, _) = self.camera_matrices();
        let inv_cur_view = cur_view.inverse();
        let mut reflected_bolts: Vec<Projectile> = Vec::new();
        let mut player_hit_dmg = 0.0_f32;
        let mut hit_sparks: Vec<(Vec3, [f32; 4])> = Vec::new();

        for proj in &mut self.projectiles {
            proj.ttl -= dt;
            if proj.ttl <= 0.0 {
                continue;
            }

            if let Some((cpos, cvel)) = &mut proj.cam_ray {
                *cpos += *cvel * dt;
                proj.pos = inv_cur_view.transform_point3(*cpos);
                proj.vel = inv_cur_view.transform_vector3(*cvel);
            } else {
                if proj.friendly {
                    let target_pos = if let Some(eid) = proj.homing_target {
                        self.enemies
                            .iter()
                            .find(|e| e.id == eid && e.hp > 0.0)
                            .map(|e| {
                                let rf = self.rail_table.sample(e.rail_s.max(0.0));
                                rf.pos + rf.right * e.offset.x + rf.up * e.offset.y
                            })
                    } else if let Some(bnode) = proj.homing_boss_node {
                        if self.boss.active {
                            Some(if bnode < 3 {
                                self.boss.node_world_pos[bnode]
                            } else {
                                self.boss.core_world_pos
                            })
                        } else {
                            None
                        }
                    } else {
                        None
                    };

                    if let Some(tp) = target_pos {
                        let speed = proj.vel.length().max(95.0);
                        let desired = (tp - proj.pos).normalize_or_zero();
                        let cur = proj.vel.normalize_or_zero();
                        proj.vel = cur.lerp(desired, (10.5 * dt).min(1.0)).normalize() * speed;
                    }
                }

                proj.pos += proj.vel * dt;
            }

            if proj.friendly {
                for e in &mut self.enemies {
                    if e.hp <= 0.0 {
                        continue;
                    }
                    let rf = self.rail_table.sample(e.rail_s.max(0.0));
                    let epos = rf.pos + rf.right * e.offset.x + rf.up * e.offset.y;
                    let hit_r = 1.85 * e.scale + proj.radius;
                    if proj.pos.distance(epos) < hit_r {
                        proj.ttl = 0.0;
                        if e.kind != EnemyKind::TrenchPillar {
                            let crit = if e.kind == EnemyKind::Grappler {
                                mods.crit_weakpoint_bonus
                            } else {
                                1.0
                            };
                            e.hp -= proj.damage * crit;
                            e.hit_flash = 1.0;
                        }
                        hit_sparks.push((proj.pos, proj.color));
                        break;
                    }
                }

                if proj.ttl > 0.0 && self.boss.active {
                    let shields_up = self.boss.shield_nodes_hp.iter().any(|&h| h > 0.0);
                    if shields_up {
                        for (idx, nhp) in self.boss.shield_nodes_hp.iter_mut().enumerate() {
                            if *nhp > 0.0
                                && proj.pos.distance(self.boss.node_world_pos[idx])
                                    < 3.0 + proj.radius
                            {
                                *nhp = (*nhp - proj.damage * mods.crit_weakpoint_bonus).max(0.0);
                                self.boss.hit_flash = 0.85;
                                proj.ttl = 0.0;
                                hit_sparks.push((proj.pos, [0.3, 0.95, 1.0, 1.0]));
                                if *nhp <= 0.0 {
                                    self.sfx_queue.push(SfxEvent::EnemyExplode);
                                }
                                break;
                            }
                        }
                    } else if proj.pos.distance(self.boss.core_world_pos) < 3.8 + proj.radius {
                        self.boss.core_hp =
                            (self.boss.core_hp - proj.damage * mods.crit_weakpoint_bonus).max(0.0);
                        self.boss.hit_flash = 1.0;
                        proj.ttl = 0.0;
                        hit_sparks.push((proj.pos, [1.0, 0.45, 0.2, 1.0]));
                    }
                }
            } else {
                let dist = proj.pos.distance(self.player_world_pos);
                if self.roll_timer > 0.0 && dist < 3.6 {
                    proj.ttl = 0.0;
                    self.sfx_queue.push(SfxEvent::Deflect);
                    let nearest_id = self
                        .enemies
                        .iter()
                        .filter(|e| e.hp > 0.0 && e.kind != EnemyKind::TrenchPillar)
                        .map(|e| e.id)
                        .next();
                    reflected_bolts.push(Projectile {
                        pos: proj.pos,
                        vel: -proj.vel * 1.5,
                        cam_ray: None,
                        friendly: true,
                        homing_target: if mods.reflect_homing {
                            nearest_id
                        } else {
                            None
                        },
                        homing_boss_node: None,
                        damage: 34.0,
                        radius: 1.6,
                        ttl: 1.8,
                        color: [0.35, 0.95, 1.0, 1.0],
                        length: 4.0,
                        width: 0.30,
                    });
                } else if dist < 1.65 {
                    proj.ttl = 0.0;
                    player_hit_dmg += proj.damage;
                    hit_sparks.push((proj.pos, [1.0, 0.3, 0.2, 1.0]));
                }
            }
        }

        for (p, col) in hit_sparks {
            for _ in 0..5 {
                let vx = next_signed(&mut self.rng_state) * 14.0;
                let vy = next_signed(&mut self.rng_state) * 14.0;
                let vz = next_signed(&mut self.rng_state) * 14.0;
                self.particles.push(Particle {
                    pos: p,
                    vel: Vec3::new(vx, vy, vz),
                    color: col,
                    size: 0.24,
                    stretch: 1.8,
                    ttl: 0.26,
                    max_ttl: 0.26,
                });
            }
        }

        self.projectiles.extend(reflected_bolts);
        self.projectiles.retain(|p| p.ttl > 0.0);

        if player_hit_dmg > 0.0 {
            self.damage_player(player_hit_dmg, mods);
        }
        self.cleanup_destroyed_enemies(mods);
    }

    fn damage_player(&mut self, raw_dmg: f32, mods: &CopilotModifiers) {
        if self.hit_invuln > 0.0 || self.roll_timer > 0.0 {
            return;
        }
        if self.aegis_available {
            self.aegis_available = false;
            self.hit_invuln = 1.1;
            self.sfx_queue.push(SfxEvent::AegisBlock);
            return;
        }

        let actual = raw_dmg * mods.damage_taken_mult;
        self.shield = (self.shield - actual).max(0.0);
        self.shield_regen_delay = 2.6;
        self.hit_invuln = 0.55;
        self.player_hit_flash = 1.0;
        self.combo_count = 0;
        self.sfx_queue.push(SfxEvent::PlayerHit);

        if self.shield <= 34.0 && !self.low_hull_warned {
            self.low_hull_warned = true;
            self.push_comms(self.copilot().lines.low_hull, 4.4, true);
        }

        if self.shield <= 0.0 {
            self.phase = GamePhase::GameOver;
            self.spawn_explosion(self.player_world_pos, EnemyKind::Grappler);
            self.sfx_queue.push(SfxEvent::EnemyExplode);
        }
    }

    fn spawn_explosion(&mut self, center: Vec3, kind: EnemyKind) {
        let palette: [[f32; 4]; 4] = [
            [1.0, 0.32, 0.18, 1.0],
            [1.0, 0.86, 0.22, 1.0],
            [0.25, 1.0, 0.52, 1.0],
            [0.35, 0.88, 1.0, 1.0],
        ];
        let count = match kind {
            EnemyKind::Grappler => 28,
            _ => 16,
        };
        for i in 0..count {
            let vx = next_signed(&mut self.rng_state) * 24.0;
            let vy = next_signed(&mut self.rng_state) * 24.0;
            let vz = next_signed(&mut self.rng_state) * 24.0;
            self.particles.push(Particle {
                pos: center,
                vel: Vec3::new(vx, vy, vz),
                color: palette[i % palette.len()],
                size: 0.34,
                stretch: 2.3,
                ttl: 0.55,
                max_ttl: 0.55,
            });
        }
    }

    fn update_particles(&mut self, dt: f32) {
        for p in &mut self.particles {
            p.ttl -= dt;
            p.pos += p.vel * dt;
            p.vel *= 1.0 - (1.8 * dt).min(0.5);
        }
        self.particles.retain(|p| p.ttl > 0.0);
    }

    fn append_sleigh_and_kasimir(
        &mut self,
        ship_pos: Vec3,
        ship_rot: Quat,
        head_yaw: f32,
        head_pitch: f32,
        hit_flash: f32,
        aegis_bubble: bool,
    ) {
        let ship_mat = Mat4::from_scale_rotation_translation(Vec3::splat(0.72), ship_rot, ship_pos);
        self.mesh_cmds.push(DrawMeshCmd {
            mesh: MeshId::SleighHull,
            transform: ship_mat,
            tint: [1.0, 1.0, 1.0, 1.0],
            hit_flash,
        });

        let pilot_local = Vec3::new(0.0, 0.44, -0.10);
        let pilot_pos = ship_pos + ship_rot * (pilot_local * 0.72);
        let pilot_rot =
            ship_rot * Quat::from_rotation_y(head_yaw) * Quat::from_rotation_x(head_pitch);
        let pilot_mat =
            Mat4::from_scale_rotation_translation(Vec3::splat(0.68), pilot_rot, pilot_pos);
        self.mesh_cmds.push(DrawMeshCmd {
            mesh: MeshId::KasimirPilot,
            transform: pilot_mat,
            tint: [1.0, 1.0, 1.0, 1.0],
            hit_flash,
        });

        // Keep Kasimir's open-air Sleigh cockpit 100% crystal clear (no milky glass dome haze!);
        // show a sleek energy deflector aura only during active Barrel Roll!
        if self.roll_timer > 0.0 {
            self.mesh_cmds.push(DrawMeshCmd {
                mesh: MeshId::CockpitGlass,
                transform: Mat4::from_scale_rotation_translation(
                    Vec3::new(2.15, 1.25, 2.45),
                    ship_rot,
                    ship_pos,
                ),
                tint: [0.30, 0.92, 1.0, 0.24],
                hit_flash: 0.0,
            });
        }
        let _ = aegis_bubble;
    }

    fn build_render_lists(&mut self) {
        self.mesh_cmds.clear();
        self.streak_cmds.clear();

        if self.phase != GamePhase::GameOver {
            self.append_sleigh_and_kasimir(
                self.player_world_pos,
                self.player_rot,
                self.pilot_yaw,
                self.pilot_pitch,
                self.player_hit_flash,
                self.aegis_available,
            );
        }

        for p in &self.pickups {
            // Never render any pickup behind the ship or near the camera lens!
            if p.rail_s < self.rail_s - 3.0 {
                continue;
            }
            let wpos = self.pickup_world_pos(p);
            if wpos.distance(self.camera_pos) < 4.5 {
                continue;
            }
            let bob = (self.time * 3.0 + p.id as f32).sin() * 0.28;
            let rf = self.rail_table.sample(p.rail_s.max(0.0));
            let shrink = if p.magnet_latched {
                (1.0 - p.latch_timer * 2.6).clamp(0.28, 1.0)
            } else {
                1.0
            };
            let (mesh, scale) = match p.kind {
                PickupKind::CandyCane => (MeshId::CandyCane, 1.18 * shrink),
                PickupKind::HolidayGift => (MeshId::GiftBox, 1.12 * shrink),
            };
            let m = Mat4::from_scale_rotation_translation(
                Vec3::splat(scale),
                Quat::from_rotation_y(p.spin),
                wpos + rf.up * bob,
            );
            self.mesh_cmds.push(DrawMeshCmd {
                mesh,
                transform: m,
                tint: [1.0, 1.0, 1.0, 1.0],
                hit_flash: 0.0,
            });
        }

        for e in &self.enemies {
            if e.age < 0.0 {
                continue;
            }
            let wpos = self.enemy_world_pos(e);
            let rf = self.rail_table.sample(e.rail_s.max(0.0));
            let to_player = (self.player_world_pos - wpos).normalize_or_zero();

            let (mesh, rot, scale_vec) = match e.kind {
                EnemyKind::Raider => {
                    // During entry swoops & peels, bank Raider along its true 3D flight velocity;
                    // while in the dogfight pocket, blend smoothly toward facing Kasimir!
                    let vel_dir = e.world_vel.normalize_or_zero();
                    let dogfight_blend = if (1.4..5.1).contains(&e.age) {
                        0.72
                    } else {
                        0.15
                    };
                    let nose_dir = if vel_dir.length_squared() > 0.5 {
                        vel_dir.lerp(to_player, dogfight_blend).normalize()
                    } else {
                        to_player
                    };
                    let bank_angle = (-e.world_vel.dot(rf.right) * 0.045).clamp(-0.95, 0.95);
                    let q = Quat::from_rotation_arc(Vec3::NEG_Z, nose_dir)
                        * Quat::from_rotation_z(bank_angle);
                    (MeshId::KrampusRaider, q, Vec3::splat(e.scale))
                }
                EnemyKind::Grappler => {
                    let q = Quat::from_rotation_arc(Vec3::NEG_Z, to_player);
                    (MeshId::KrampusGrappler, q, Vec3::splat(e.scale))
                }
                EnemyKind::Asteroid => (
                    MeshId::Asteroid,
                    Quat::from_euler(glam::EulerRot::XYZ, e.rot.x, e.rot.y, e.rot.z),
                    Vec3::splat(e.scale),
                ),
                EnemyKind::CoalMine => (
                    MeshId::CoalMine,
                    Quat::from_euler(glam::EulerRot::XYZ, e.rot.x, e.rot.y, e.rot.z),
                    Vec3::splat(e.scale),
                ),
                EnemyKind::Comet => (
                    MeshId::CometCore,
                    Quat::from_euler(glam::EulerRot::XYZ, e.rot.x, e.rot.y, e.rot.z),
                    Vec3::splat(e.scale),
                ),
                EnemyKind::TrenchPillar => {
                    let basis = Mat4::from_cols(
                        rf.right.extend(0.0),
                        rf.up.extend(0.0),
                        (-rf.forward).extend(0.0),
                        Vec3::ZERO.extend(1.0),
                    );
                    let rq = Quat::from_mat4(&basis) * Quat::from_rotation_z(e.rot.z);
                    (MeshId::KrampusGrappler, rq, Vec3::new(0.85, 6.2, 0.85))
                }
            };

            self.mesh_cmds.push(DrawMeshCmd {
                mesh,
                transform: Mat4::from_scale_rotation_translation(scale_vec, rot, wpos),
                tint: [1.0, 1.0, 1.0, 1.0],
                hit_flash: e.hit_flash,
            });

            if e.towing_gift
                && let Some(gid) = e.target_gift_id
                && let Some(gift) = self.pickups.iter().find(|p| p.id == gid)
            {
                let gpos = self.pickup_world_pos(gift);
                let span = gpos - wpos;
                let len = span.length().max(0.5);
                self.streak_cmds.push(StreakInstance {
                    pos: (wpos + gpos) * 0.5,
                    dir: span / len,
                    width: 0.65 + (self.time * 14.0).sin() * 0.18,
                    length: len,
                    color: [0.32, 1.0, 0.42, 0.72],
                });
            }
        }

        if self.boss.active {
            let face_q = Quat::from_rotation_arc(
                Vec3::NEG_Z,
                (self.player_world_pos - self.boss.world_pos).normalize_or_zero(),
            );
            self.mesh_cmds.push(DrawMeshCmd {
                mesh: MeshId::KrampusBoss,
                transform: Mat4::from_scale_rotation_translation(
                    Vec3::splat(2.15),
                    face_q,
                    self.boss.world_pos,
                ),
                tint: [1.0, 1.0, 1.0, 1.0],
                hit_flash: self.boss.hit_flash,
            });

            let shields_up = self.boss.shield_nodes_hp.iter().any(|&h| h > 0.0);
            for (idx, &nhp) in self.boss.shield_nodes_hp.iter().enumerate() {
                if nhp > 0.0 {
                    let npos = self.boss.node_world_pos[idx];
                    self.mesh_cmds.push(DrawMeshCmd {
                        mesh: MeshId::CometCore,
                        transform: Mat4::from_scale_rotation_translation(
                            Vec3::splat(1.25),
                            Quat::from_rotation_y(self.time * 2.8 + idx as f32),
                            npos,
                        ),
                        tint: [0.35, 0.95, 1.0, 1.0],
                        hit_flash: self.boss.hit_flash,
                    });
                    let span = self.boss.core_world_pos - npos;
                    let len = span.length().max(0.5);
                    self.streak_cmds.push(StreakInstance {
                        pos: (npos + self.boss.core_world_pos) * 0.5,
                        dir: span / len,
                        width: 0.42,
                        length: len,
                        color: [0.25, 0.88, 1.0, 0.78],
                    });
                }
            }
            if !shields_up {
                let pulse = 1.35 + (self.time * 9.0).sin() * 0.22;
                self.mesh_cmds.push(DrawMeshCmd {
                    mesh: MeshId::CoalMine,
                    transform: Mat4::from_scale_rotation_translation(
                        Vec3::splat(pulse),
                        Quat::from_rotation_y(-self.time * 3.2),
                        self.boss.core_world_pos,
                    ),
                    tint: [1.0, 0.32, 0.15, 1.0],
                    hit_flash: self.boss.hit_flash,
                });
            }
        }

        // GPU-Instanced Streaking Stars aligned with the curving 3D rail tangent!
        let rf = self.rail_table.sample(self.rail_s);
        let streak_len = if self.is_boosting { 6.8 } else { 1.65 };
        let star_speed = if self.is_boosting { 135.0 } else { 68.0 };
        for star in &self.stars {
            let local_z = ((star.rel.z + self.time * star_speed).rem_euclid(220.0)) - 205.0;
            let wpos = self.camera_pos
                + rf.right * star.rel.x
                + rf.up * star.rel.y
                + rf.forward * (-local_z);
            self.streak_cmds.push(StreakInstance {
                pos: wpos,
                dir: rf.forward,
                width: star.size,
                length: streak_len,
                color: [
                    star.tint[0],
                    star.tint[1],
                    star.tint[2],
                    if self.is_boosting { 0.95 } else { 0.78 },
                ],
            });
        }

        if self.phase == GamePhase::Playing {
            for &eid in &self.locked_enemy_ids {
                if let Some(e) = self.enemies.iter().find(|e| e.id == eid) {
                    let p = self.enemy_world_pos(e);
                    self.streak_cmds.push(StreakInstance {
                        pos: p,
                        dir: rf.up,
                        width: 2.6,
                        length: 2.6,
                        color: [1.0, 0.85, 0.20, 0.88],
                    });
                }
            }
            for &bnode in &self.locked_boss_nodes {
                let p = if bnode < 3 {
                    self.boss.node_world_pos[bnode]
                } else {
                    self.boss.core_world_pos
                };
                self.streak_cmds.push(StreakInstance {
                    pos: p,
                    dir: rf.up,
                    width: 3.4,
                    length: 3.4,
                    color: [1.0, 0.85, 0.20, 0.92],
                });
            }
        }

        for proj in &self.projectiles {
            let dir = proj.vel.normalize_or_zero();
            self.streak_cmds.push(StreakInstance {
                pos: proj.pos,
                dir,
                width: proj.width,
                length: proj.length,
                color: proj.color,
            });
        }

        for part in &self.particles {
            let life = (part.ttl / part.max_ttl).clamp(0.0, 1.0);
            let dir = part.vel.normalize_or_zero();
            let safe_dir = if dir.length_squared() < 0.2 {
                Vec3::Y
            } else {
                dir
            };
            self.streak_cmds.push(StreakInstance {
                pos: part.pos,
                dir: safe_dir,
                width: part.size * life,
                length: (part.size * part.stretch * life).max(0.12),
                color: [
                    part.color[0],
                    part.color[1],
                    part.color[2],
                    part.color[3] * life,
                ],
            });
        }
    }
}

impl Default for GameWorld {
    fn default() -> Self {
        Self::new()
    }
}

fn smoothstep01(x: f32) -> f32 {
    let t = x.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

fn next_u32(state: &mut u64) -> u32 {
    *state = state.wrapping_add(0x9E37_79B9_7F4A_7C15);
    let mut z = *state;
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    ((z ^ (z >> 31)) >> 32) as u32
}

fn next_f32(state: &mut u64) -> f32 {
    (next_u32(state) >> 8) as f32 * (1.0 / ((1_u32 << 24) as f32))
}

fn next_signed(state: &mut u64) -> f32 {
    next_f32(state) * 2.0 - 1.0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn laser_bolts_converge_precisely_onto_off_center_cursor_reticle() {
        let mut world = GameWorld::new();
        world.set_viewport_aspect(1280, 800);
        world.select_copilot(0); // Single Peppermint bolt for exact ray check
        world.start_new_run();
        // Clear enemies so we test pure cursor-to-screen convergence at an extreme corner!
        world.enemies.clear();

        let corner_aim = Vec2::new(0.72, 0.64);
        let input = InputState {
            aim: corner_aim,
            move_axes: Vec2::ZERO,
            fire_primary: true,
            charge_torpedo: false,
            boost: false,
            brake: false,
            barrel_roll_pressed: false,
        };
        world.tick(1.0 / 60.0, &input);

        // Advance the ACTUAL moving/curving GameWorld for 20 frames (1/60s each)
        // and verify the bolt passes directly under `corner_aim` `(0.72, 0.64)` in the live moving camera!
        let hold_aim = InputState {
            aim: corner_aim,
            ..InputState::default()
        };
        let mut min_err = 999.0_f32;
        for _ in 0..20 {
            world.tick(1.0 / 60.0, &hold_aim);
            world.enemies.clear();
            let (_, _, vp) = world.camera_matrices();
            if let Some(bolt) = world.projectiles.iter().find(|p| p.friendly) {
                let clip = vp * bolt.pos.extend(1.0);
                if clip.w > 0.1 {
                    let ndc = Vec2::new(clip.x / clip.w, clip.y / clip.w);
                    min_err = min_err.min(ndc.distance(corner_aim));
                }
            }
        }
        assert!(
            min_err < 0.03,
            "laser bolt must pass directly under off-center cursor in the moving camera (err = {min_err})"
        );
    }

    #[test]
    fn simulates_swooping_squadrons_flight_and_barrel_roll() {
        let mut world = GameWorld::new();
        let shrini_idx = COPILOTS.iter().position(|c| c.id == "shrini").unwrap();
        world.select_copilot(shrini_idx);
        world.start_new_run();
        assert_eq!(world.weapon_tier, 2);

        let input = InputState {
            aim: Vec2::new(-0.55, 0.35),
            move_axes: Vec2::new(1.0, 0.0),
            fire_primary: true,
            charge_torpedo: false,
            boost: true,
            brake: false,
            barrel_roll_pressed: true,
        };
        for _ in 0..60 {
            world.tick(1.0 / 60.0, &input);
        }

        assert!(world.rail_s > 30.0);
        assert!(!world.mesh_cmds.is_empty());
        assert!(world.streak_cmds.len() > 900);
    }

    #[test]
    fn magnet_latched_pickups_collect_cleanly_even_while_boosting() {
        let mut world = GameWorld::new();
        let mamikee_idx = COPILOTS.iter().position(|c| c.id == "mamikee").unwrap();
        world.select_copilot(mamikee_idx);
        world.start_new_run();
        world.pickups.clear();
        world.enemies.clear();

        // Place a Candy Cane inside magnet range just ahead of Kasimir while Boosting at max speed!
        world.pickups.push(Pickup {
            id: 999,
            kind: PickupKind::CandyCane,
            rail_s: world.rail_s + 14.0,
            offset: Vec2::new(7.5, 3.0),
            spin: 0.0,
            being_towed_by: None,
            rescued_bonus: false,
            magnet_latched: false,
            latch_timer: 0.0,
        });

        let boost_input = InputState {
            boost: true,
            ..InputState::default()
        };
        for _ in 0..35 {
            world.tick(1.0 / 60.0, &boost_input);
            for p in &world.pickups {
                let wpos = world.pickup_world_pos(p);
                assert!(
                    wpos.distance(world.camera_pos) > 4.0,
                    "pickup must never trail in front of camera lens!"
                );
            }
        }
        assert_eq!(
            world.candy_count, 1,
            "latched Candy Cane must be collected cleanly"
        );
        assert!(world.pickups.is_empty());
    }
}
