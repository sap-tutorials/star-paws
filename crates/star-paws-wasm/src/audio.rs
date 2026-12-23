//! Zero-dependency procedural WebAudio arcade SFX & Holiday Synthwave sequencer (`#![forbid(unsafe_code)]`).
//!
//! Unlocks cleanly on the player's first mouse click, keypress, or mobile tap.

use web_sys::{AudioContext, BiquadFilterType, OscillatorType};

use crate::game::SfxEvent;

/// Driving minor-key *Carol of the Bells* / *God Rest Ye Merry Gentlemen* space-arcade ostinato!
const MELODY_MIDI: [u8; 32] = [
    // Carol of the Bells motif (G4 F#4 G4 E4 x4)
    67, 66, 67, 64, 67, 66, 67, 64, 67, 66, 67, 64, 67, 66, 67, 64,
    // Shifted higher (B4 A#4 B4 G4 x2) + resolving heroic cadence
    71, 70, 71, 67, 71, 70, 71, 67, 74, 72, 71, 69, 67, 66, 64, 67,
];

const BASS_MIDI: [u8; 8] = [40, 40, 48, 47, 45, 45, 47, 47];

pub struct ArcadeAudio {
    ctx: Option<AudioContext>,
    pub muted: bool,
    music_step: usize,
    step_accum: f32,
}

impl ArcadeAudio {
    #[must_use]
    pub const fn new() -> Self {
        Self {
            ctx: None,
            muted: false,
            music_step: 0,
            step_accum: 0.0,
        }
    }

    pub fn ensure_unlocked(&mut self) {
        if self.ctx.is_none()
            && let Ok(ctx) = AudioContext::new()
        {
            let _ = ctx.resume();
            self.ctx = Some(ctx);
        } else if let Some(ctx) = &self.ctx {
            let _ = ctx.resume();
        }
    }

    pub fn toggle_mute(&mut self) -> bool {
        self.muted = !self.muted;
        if !self.muted {
            self.ensure_unlocked();
        }
        self.muted
    }

    pub fn tick_music(&mut self, dt: f32, active_flight: bool, boss_active: bool) {
        if self.muted {
            return;
        }
        let Some(ctx) = &self.ctx else {
            return;
        };

        let step_dur = if boss_active {
            0.145
        } else if active_flight {
            0.165
        } else {
            0.22
        };
        self.step_accum += dt;
        if self.step_accum < step_dur {
            return;
        }
        self.step_accum -= step_dur;

        let idx = self.music_step % MELODY_MIDI.len();
        let lead_note = MELODY_MIDI[idx];
        let lead_gain = if active_flight { 0.038 } else { 0.022 };
        play_tone(
            ctx,
            OscillatorType::Triangle,
            midi_to_hz(lead_note),
            midi_to_hz(lead_note),
            0.12,
            lead_gain,
        );

        if idx.is_multiple_of(4) {
            let bass_note = BASS_MIDI[(idx / 4) % BASS_MIDI.len()];
            play_tone(
                ctx,
                OscillatorType::Sawtooth,
                midi_to_hz(bass_note),
                midi_to_hz(bass_note),
                0.26,
                if active_flight { 0.036 } else { 0.018 },
            );
        }
        self.music_step = self.music_step.wrapping_add(1);
    }

    pub fn play_events(&self, events: &[SfxEvent]) {
        if self.muted {
            return;
        }
        let Some(ctx) = &self.ctx else {
            return;
        };

        for ev in events {
            match ev {
                SfxEvent::LaserSingle => {
                    play_tone(ctx, OscillatorType::Sawtooth, 880.0, 220.0, 0.085, 0.055);
                }
                SfxEvent::LaserTwin => {
                    play_tone(ctx, OscillatorType::Square, 1040.0, 260.0, 0.09, 0.055);
                }
                SfxEvent::LaserTri => {
                    play_tone(ctx, OscillatorType::Sawtooth, 1280.0, 310.0, 0.10, 0.06);
                }
                SfxEvent::LockBeep => {
                    play_tone(ctx, OscillatorType::Square, 1320.0, 1760.0, 0.09, 0.065);
                }
                SfxEvent::TorpedoFire => {
                    play_tone(ctx, OscillatorType::Sawtooth, 420.0, 110.0, 0.28, 0.09);
                    play_tone(ctx, OscillatorType::Triangle, 960.0, 1480.0, 0.18, 0.06);
                }
                SfxEvent::CandyPowerup => {
                    for (delay, midi) in [(0.0, 72_u8), (0.06, 76), (0.12, 79), (0.18, 84)] {
                        play_tone_delayed(
                            ctx,
                            OscillatorType::Triangle,
                            midi_to_hz(midi),
                            midi_to_hz(midi),
                            delay,
                            0.14,
                            0.08,
                        );
                    }
                }
                SfxEvent::GiftSaved => {
                    for (delay, midi) in [(0.0, 74_u8), (0.07, 79), (0.14, 86)] {
                        play_tone_delayed(
                            ctx,
                            OscillatorType::Sine,
                            midi_to_hz(midi),
                            midi_to_hz(midi),
                            delay,
                            0.16,
                            0.09,
                        );
                    }
                }
                SfxEvent::GiftAlert => {
                    play_tone(ctx, OscillatorType::Square, 520.0, 740.0, 0.16, 0.07);
                }
                SfxEvent::BarrelRoll => {
                    play_tone(ctx, OscillatorType::Sine, 280.0, 760.0, 0.24, 0.075);
                }
                SfxEvent::Deflect => {
                    play_tone(ctx, OscillatorType::Triangle, 1400.0, 2400.0, 0.11, 0.08);
                }
                SfxEvent::PlayerHit => {
                    play_tone(ctx, OscillatorType::Sawtooth, 165.0, 55.0, 0.24, 0.12);
                }
                SfxEvent::AegisBlock => {
                    play_tone(ctx, OscillatorType::Sine, 660.0, 1320.0, 0.22, 0.09);
                }
                SfxEvent::EnemyExplode => {
                    play_noise_burst(ctx, 0.22, 0.10);
                    play_tone(ctx, OscillatorType::Sawtooth, 140.0, 42.0, 0.22, 0.08);
                }
                SfxEvent::BossPhase => {
                    play_tone(ctx, OscillatorType::Sawtooth, 110.0, 73.4, 0.65, 0.12);
                }
                SfxEvent::BossDefeated => {
                    play_noise_burst(ctx, 0.55, 0.14);
                    for (delay, midi) in [(0.08, 67_u8), (0.20, 71), (0.32, 74), (0.46, 79)] {
                        play_tone_delayed(
                            ctx,
                            OscillatorType::Triangle,
                            midi_to_hz(midi),
                            midi_to_hz(midi),
                            delay,
                            0.32,
                            0.10,
                        );
                    }
                }
                SfxEvent::CommsOpen => {
                    play_tone_delayed(
                        ctx,
                        OscillatorType::Square,
                        1180.0,
                        1420.0,
                        0.0,
                        0.045,
                        0.035,
                    );
                    play_tone_delayed(
                        ctx,
                        OscillatorType::Square,
                        1560.0,
                        1320.0,
                        0.055,
                        0.045,
                        0.035,
                    );
                }
            }
        }
    }
}

fn midi_to_hz(midi: u8) -> f32 {
    440.0 * 2.0_f32.powf((f32::from(midi) - 69.0) / 12.0)
}

fn play_tone(
    ctx: &AudioContext,
    wave: OscillatorType,
    f_start: f32,
    f_end: f32,
    dur: f64,
    peak_gain: f32,
) {
    play_tone_delayed(ctx, wave, f_start, f_end, 0.0, dur, peak_gain);
}

fn play_tone_delayed(
    ctx: &AudioContext,
    wave: OscillatorType,
    f_start: f32,
    f_end: f32,
    delay: f64,
    dur: f64,
    peak_gain: f32,
) {
    let Ok(osc) = ctx.create_oscillator() else {
        return;
    };
    let Ok(gain) = ctx.create_gain() else {
        return;
    };
    let t0 = ctx.current_time() + delay;
    let t1 = t0 + dur;

    osc.set_type(wave);
    let _ = osc.frequency().set_value_at_time(f_start, t0);
    let _ = osc
        .frequency()
        .exponential_ramp_to_value_at_time(f_end.max(20.0), t1);

    let _ = gain.gain().set_value_at_time(0.0001, t0);
    let _ = gain
        .gain()
        .linear_ramp_to_value_at_time(peak_gain, t0 + 0.01);
    let _ = gain.gain().exponential_ramp_to_value_at_time(0.0001, t1);

    let _ = osc.connect_with_audio_node(&gain);
    let _ = gain.connect_with_audio_node(&ctx.destination());
    let _ = osc.start_with_when(t0);
    let _ = osc.stop_with_when(t1 + 0.01);
}

fn play_noise_burst(ctx: &AudioContext, dur: f64, peak_gain: f32) {
    let sr = ctx.sample_rate();
    let frames = ((sr as f64 * dur) as u32).max(256);
    let Ok(buf) = ctx.create_buffer(1, frames, sr) else {
        return;
    };
    let mut samples = vec![0.0_f32; frames as usize];
    let mut seed = 0x1234_5678_u32;
    for s in &mut samples {
        seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        *s = ((seed >> 16) as f32 / 32768.0) - 1.0;
    }
    let _ = buf.copy_to_channel(&samples, 0);

    let Ok(src) = ctx.create_buffer_source() else {
        return;
    };
    src.set_buffer(Some(&buf));

    let Ok(filter) = ctx.create_biquad_filter() else {
        return;
    };
    filter.set_type(BiquadFilterType::Lowpass);
    let t0 = ctx.current_time();
    let _ = filter.frequency().set_value_at_time(950.0, t0);
    let _ = filter
        .frequency()
        .exponential_ramp_to_value_at_time(140.0, t0 + dur);

    let Ok(gain) = ctx.create_gain() else {
        return;
    };
    let _ = gain.gain().set_value_at_time(peak_gain, t0);
    let _ = gain
        .gain()
        .exponential_ramp_to_value_at_time(0.0001, t0 + dur);

    let _ = src.connect_with_audio_node(&filter);
    let _ = filter.connect_with_audio_node(&gain);
    let _ = gain.connect_with_audio_node(&ctx.destination());
    let _ = src.start_with_when(t0);
}
