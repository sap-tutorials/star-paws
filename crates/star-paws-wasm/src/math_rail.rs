//! Dynamic 3D arc-length space rails with real sweeping turns, climbs, dives, and banked rolls!
//!
//! Pre-integrates smooth `(yaw, pitch, roll)` curvature profiles into a lookup table per sector
//! so Kasimir's flight path genuinely carves through 3D space (rotating the surrounding nebula,
//! planets, and asteroid fields across the windshield) at exact unit arc-length speed.

use glam::{Quat, Vec3};

#[derive(Debug, Clone, Copy)]
pub struct RailFrame {
    pub pos: Vec3,
    pub forward: Vec3,
    pub right: Vec3,
    pub up: Vec3,
    pub bank_hint: f32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SectorId {
    SugarplumBelt = 0,
    AuroraCometNebula = 1,
    KrampusDreadnought = 2,
}

impl SectorId {
    #[must_use]
    pub const fn index(self) -> usize {
        self as usize
    }

    #[must_use]
    pub const fn title(self) -> &'static str {
        match self {
            Self::SugarplumBelt => "SECTOR 1 • SUGARPLUM ASTEROID BELT",
            Self::AuroraCometNebula => "SECTOR 2 • AURORA COMET NEBULA",
            Self::KrampusDreadnought => "SECTOR 3 • KRAMPUS DREADNOUGHT ASSAULT",
        }
    }

    #[must_use]
    pub const fn subtitle(self) -> &'static str {
        match self {
            Self::SugarplumBelt => "Bank through the Asteroid Canyon & Rescue Holiday Gifts!",
            Self::AuroraCometNebula => {
                "Dive into the Swirling Nebula & Intercept Krampus Squadrons!"
            }
            Self::KrampusDreadnought => {
                "Circle the Dreadnought & Shatter Mecha-Krampus's Shield Cores!"
            }
        }
    }

    #[must_use]
    pub const fn next(self) -> Option<Self> {
        match self {
            Self::SugarplumBelt => Some(Self::AuroraCometNebula),
            Self::AuroraCometNebula => Some(Self::KrampusDreadnought),
            Self::KrampusDreadnought => None,
        }
    }
}

const STEP_DS: f32 = 4.0;
const TABLE_NODES: usize = 520; // Covers up to 2,080m of continuous curving 3D flight per sector

pub struct RailTable {
    sector: SectorId,
    frames: Vec<RailFrame>,
}

impl RailTable {
    #[must_use]
    pub fn build(sector: SectorId) -> Self {
        let mut frames = Vec::with_capacity(TABLE_NODES);
        let mut pos = Vec3::ZERO;

        for i in 0..TABLE_NODES {
            let s = i as f32 * STEP_DS;
            let (yaw, pitch, bank) = orientation_angles(sector, s);
            let (_, _, next_yaw) = {
                let (ny, _, _) = orientation_angles(sector, s + STEP_DS);
                (0.0, 0.0, ny)
            };

            // Build smooth 3D aircraft orientation: yaw around world Y, pitch around local X, bank around forward!
            let q = Quat::from_rotation_y(yaw)
                * Quat::from_rotation_x(pitch)
                * Quat::from_rotation_z(bank);

            let forward = (q * Vec3::NEG_Z).normalize();
            let right = (q * Vec3::X).normalize();
            let up = (q * Vec3::Y).normalize();
            let yaw_rate = (next_yaw - yaw) / STEP_DS;
            let bank_hint = (-yaw_rate * 18.0 + bank * 0.65).clamp(-0.65, 0.65);

            frames.push(RailFrame {
                pos,
                forward,
                right,
                up,
                bank_hint,
            });

            pos += forward * STEP_DS;
        }

        Self { sector, frames }
    }

    #[must_use]
    pub fn sector(&self) -> SectorId {
        self.sector
    }

    #[must_use]
    pub fn sample(&self, s: f32) -> RailFrame {
        let clamped = s.max(0.0);
        let f_idx = clamped / STEP_DS;
        let i0 = (f_idx.floor() as usize).min(self.frames.len() - 2);
        let i1 = i0 + 1;
        let t = (f_idx - i0 as f32).clamp(0.0, 1.0);

        let a = self.frames[i0];
        let b = self.frames[i1];

        // If `s` exceeds table length (e.g. extended boss duel), extrapolate smoothly along final tangent
        let extra_s = clamped - ((self.frames.len() - 1) as f32 * STEP_DS);
        if extra_s > 0.0 {
            let last = self.frames[self.frames.len() - 1];
            return RailFrame {
                pos: last.pos + last.forward * extra_s,
                ..last
            };
        }

        let pos = a.pos.lerp(b.pos, t);
        let forward = a.forward.lerp(b.forward, t).normalize_or_zero();
        let right_raw = a.right.lerp(b.right, t);
        let right = (right_raw - forward * right_raw.dot(forward)).normalize_or_zero();
        let up = right.cross(forward).normalize_or_zero();

        RailFrame {
            pos,
            forward: if forward.length_squared() > 0.5 {
                forward
            } else {
                a.forward
            },
            right: if right.length_squared() > 0.5 {
                right
            } else {
                a.right
            },
            up: if up.length_squared() > 0.5 { up } else { a.up },
            bank_hint: a.bank_hint + (b.bank_hint - a.bank_hint) * t,
        }
    }
}

/// Curated cinematic 3D `(yaw, pitch, roll)` profiles per sector!
/// Sweeps 65°–130° horizontally, climbs/dives ±28° vertically, and banks into turns.
fn orientation_angles(sector: SectorId, s: f32) -> (f32, f32, f32) {
    match sector {
        SectorId::SugarplumBelt => {
            // Bold Star-Wars asteroid-canyon S-bends, steep dive under an asteroid arch, and banked climb!
            let yaw = (s * 0.0062).sin() * 1.12 + (s * 0.0027).sin() * 0.55;
            let pitch = (s * 0.0082).sin() * 0.38 + (s * 0.017).sin() * 0.16;
            let yaw_deriv = (s * 0.0062).cos() * 1.12 * 0.0062 + (s * 0.0027).cos() * 0.55 * 0.0027;
            let bank = (-yaw_deriv * 56.0).clamp(-0.52, 0.52);
            (yaw, pitch, bank)
        }
        SectorId::AuroraCometNebula => {
            // Dramatic spiraling corkscrew climbs and deep dives through glowing nebula curtains!
            let yaw = (s * 0.0064).sin() * 1.25 + (s * 0.0028).sin() * 0.65;
            let pitch = (s * 0.0088).sin() * 0.44 - (s * 0.019).sin() * 0.16;
            let yaw_deriv = (s * 0.0064).cos() * 1.25 * 0.0064 + (s * 0.0028).cos() * 0.65 * 0.0028;
            let bank = (-yaw_deriv * 58.0 + (s * 0.013).sin() * 0.18).clamp(-0.56, 0.56);
            (yaw, pitch, bank)
        }
        SectorId::KrampusDreadnought => {
            // High-speed trench canyon weave transitioning into a wide orbiting attack run around Mecha-Krampus!
            if s < 880.0 {
                let yaw = (s * 0.0072).sin() * 0.78 + (s * 0.017).sin() * 0.22;
                let pitch = (s * 0.0095).sin() * 0.30;
                let yaw_deriv = (s * 0.0072).cos() * 0.78 * 0.0072;
                let bank = (-yaw_deriv * 52.0).clamp(-0.46, 0.46);
                (yaw, pitch, bank)
            } else {
                // Orbiting all-range-style sweep around the Dreadnought!
                let ds = s - 880.0;
                let base_y = (880.0_f32 * 0.0072).sin() * 0.78 + (880.0_f32 * 0.017).sin() * 0.22;
                let yaw = base_y + ds * 0.0055 + (ds * 0.014).sin() * 0.25;
                let pitch = (ds * 0.011).sin() * 0.24;
                let bank = -0.28 + (ds * 0.014).cos() * -0.15;
                (yaw, pitch, bank)
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rail_tables_are_orthonormal_and_genuinely_curve_in_3d() {
        for sector in [
            SectorId::SugarplumBelt,
            SectorId::AuroraCometNebula,
            SectorId::KrampusDreadnought,
        ] {
            let table = RailTable::build(sector);
            let f0 = table.sample(0.0);
            let f_mid = table.sample(320.0);
            // Verify real 3D directional change (not just a linear Z tunnel!)
            assert!(
                f0.forward.dot(f_mid.forward) < 0.92,
                "{sector:?} should execute significant 3D turns"
            );

            for step in 0..60 {
                let f = table.sample(step as f32 * 25.0);
                assert!((f.forward.length() - 1.0).abs() < 1e-3);
                assert!((f.right.length() - 1.0).abs() < 1e-3);
                assert!((f.up.length() - 1.0).abs() < 1e-3);
                assert!(f.forward.dot(f.right).abs() < 1e-3);
            }
        }
    }
}
