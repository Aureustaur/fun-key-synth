use std::f32::consts::TAU;

use crate::model::{midi_to_hz, Cr78PanelState};

use super::{
    one_pole_coeff, osc_pulse, soft_ceiling, soft_tanh, AmpCabSim, StereoPhaser, Svf12Filter,
    Xorshift32,
};

const CR78_METAL_FREQS: [f32; 6] = [205.3, 304.4, 369.6, 522.7, 540.0, 800.0];

// 12 classic 16-step CompuRhythm / Hammond Auto-Vari patterns.
// Voice codes: 0=Kick, 1=Snare, 2=Guiro/Woodblock, 3=Clave, 4=Maraca/Shaker, 5=MetalBeat, 6=Bongo, 7=Cymbal
const AUTO_PATTERNS: [[u16; 8]; 12] = [
    // 0: Rock 1
    [0x1111, 0x1010, 0x0000, 0x0000, 0xFFFF, 0x0404, 0x0000, 0x0001],
    // 1: Disco
    [0x1111, 0x1010, 0x0000, 0x0808, 0x5555, 0x4444, 0x0000, 0x0001],
    // 2: Bossa Nova (iconic CR-78!)
    [0x2229, 0x0000, 0x0000, 0x2492, 0xFFFF, 0x0000, 0x4944, 0x0000],
    // 3: Samba
    [0x5555, 0x0000, 0x2080, 0x9249, 0xFFFF, 0x0000, 0x24A4, 0x0000],
    // 4: Tango
    [0x1149, 0x0800, 0x4000, 0x1040, 0x5555, 0x0000, 0x0408, 0x0000],
    // 5: Rhumba
    [0x0909, 0x0000, 0x8008, 0x2491, 0xFFFF, 0x0000, 0x1248, 0x0000],
    // 6: Waltz (12-step feel inside 16)
    [0x0101, 0x0410, 0x0000, 0x0040, 0x5555, 0x0000, 0x1004, 0x0000],
    // 7: Swing
    [0x1111, 0x0404, 0x0000, 0x0000, 0x9999, 0x0000, 0x0000, 0x5555],
    // 8: Metal Beat
    [0x1111, 0x1010, 0x0208, 0x0404, 0xAAAA, 0x5555, 0x0802, 0x0001],
    // 9: Cha-Cha
    [0x0909, 0x1010, 0x8040, 0x0444, 0xFFFF, 0x0000, 0x4400, 0x0000],
    // 10: Foxtrot
    [0x1111, 0x0404, 0x0000, 0x0000, 0x5555, 0x0000, 0x0000, 0x1111],
    // 11: Gospel Organ Shuffle
    [0x1211, 0x1010, 0x0404, 0x0000, 0xB6B6, 0x0000, 0x0804, 0x0001],
];

#[derive(Debug, Clone)]
struct ComboOrganVoice {
    active: bool,
    held: bool,
    note: u8,
    vel: f32,
    p1: f32,
    p2: f32,
    p3: f32,
    env: f32,
}

impl Default for ComboOrganVoice {
    fn default() -> Self {
        Self {
            active: false,
            held: false,
            note: 60,
            vel: 0.8,
            p1: 0.0,
            p2: 0.0,
            p3: 0.0,
            env: 0.0,
        }
    }
}

/// Playable Roland CompuRhythm CR-78 & Hammond Auto-Vari analog percussion synth engine.
#[derive(Debug, Clone)]
pub struct CompuRhythmSynth {
    sample_rate: f32,
    rng: Xorshift32,
    held_count: usize,
    last_note: u8,
    last_vel: f32,
    step_samples_left: f32,
    auto_step: usize,

    // Analog Kick
    kick_env: f32,
    kick_pitch_env: f32,
    kick_phase: f32,
    kick_hz: f32,

    // Analog Snare
    snare_env: f32,
    snare_body_env: f32,
    snare_phase: f32,
    snare_hz: f32,
    snare_bp: Svf12Filter,

    // Guiro / Woodblock
    guiro_env: f32,
    guiro_t: f32,
    guiro_is_wood: bool,
    guiro_phase: f32,
    guiro_bp: Svf12Filter,

    // Clave
    clave_env: f32,
    clave_p1: f32,
    clave_p2: f32,
    clave_hz: f32,

    // Maraca / Shaker
    maraca_env: f32,
    maraca_hp: Svf12Filter,

    // Metal Beat
    metal_env: f32,
    metal_shimmer: f32,
    metal_phases: [f32; 6],
    metal_bp: Svf12Filter,

    // Bongo / Conga (chromatic in Bank 1!)
    bongo_env: f32,
    bongo_pitch_env: f32,
    bongo_phase: f32,
    bongo_hz: f32,

    // Cymbal
    cym_env: f32,
    cym_hp: Svf12Filter,

    // Lightweight combo organ chord layer (Bank 5: CR-78 + B-3 Combo)
    combo_voices: [ComboOrganVoice; 4],

    // Tone & FX
    tone_lp_l: f32,
    tone_lp_r: f32,
    phaser: StereoPhaser,
    amp_cab: AmpCabSim,
}

impl CompuRhythmSynth {
    pub fn new(sample_rate: f32) -> Self {
        let sr = sample_rate.max(8000.0);
        Self {
            sample_rate: sr,
            rng: Xorshift32::new(0xC039_7801),
            held_count: 0,
            last_note: 60,
            last_vel: 0.85,
            step_samples_left: 0.0,
            auto_step: 0,
            kick_env: 0.0,
            kick_pitch_env: 0.0,
            kick_phase: 0.0,
            kick_hz: 58.0,
            snare_env: 0.0,
            snare_body_env: 0.0,
            snare_phase: 0.0,
            snare_hz: 245.0,
            snare_bp: Svf12Filter::new(sr),
            guiro_env: 0.0,
            guiro_t: 0.0,
            guiro_is_wood: false,
            guiro_phase: 0.0,
            guiro_bp: Svf12Filter::new(sr),
            clave_env: 0.0,
            clave_p1: 0.0,
            clave_p2: 0.0,
            clave_hz: 2380.0,
            maraca_env: 0.0,
            maraca_hp: Svf12Filter::new(sr),
            metal_env: 0.0,
            metal_shimmer: 0.0,
            metal_phases: [0.0; 6],
            metal_bp: Svf12Filter::new(sr),
            bongo_env: 0.0,
            bongo_pitch_env: 0.0,
            bongo_phase: 0.0,
            bongo_hz: 215.0,
            cym_env: 0.0,
            cym_hp: Svf12Filter::new(sr),
            combo_voices: std::array::from_fn(|_| ComboOrganVoice::default()),
            tone_lp_l: 0.0,
            tone_lp_r: 0.0,
            phaser: StereoPhaser::new(sr),
            amp_cab: AmpCabSim::new(sr),
        }
    }

    pub fn set_sample_rate(&mut self, sr: f32) {
        let sr = sr.max(8000.0);
        self.sample_rate = sr;
        self.snare_bp.set_sample_rate(sr);
        self.guiro_bp.set_sample_rate(sr);
        self.maraca_hp.set_sample_rate(sr);
        self.metal_bp.set_sample_rate(sr);
        self.cym_hp.set_sample_rate(sr);
        self.phaser.set_sample_rate(sr);
        self.amp_cab.set_sample_rate(sr);
    }

    fn trigger_voice(&mut self, voice_id: usize, vel: f32, pitch_mult: f32, hammond_style: bool) {
        let v = vel.clamp(0.1, 1.2);
        match voice_id % 8 {
            0 => {
                // Analog bridged-T Kick
                self.kick_env = v;
                self.kick_pitch_env = 1.0;
                self.kick_phase = 0.05;
                self.kick_hz = (if hammond_style { 66.0 } else { 56.0 }) * pitch_mult;
            }
            1 => {
                // Dry 198 Hz resonant shell Snare / Brush
                self.snare_env = v;
                self.snare_body_env = v * if hammond_style { 0.55 } else { 0.85 };
                self.snare_phase = 0.0;
                self.snare_hz = (if hammond_style { 215.0 } else { 198.0 }) * pitch_mult;
            }
            2 => {
                // Guiro (CR-78) or Woodblock (Hammond)
                self.guiro_env = v;
                self.guiro_t = 0.0;
                self.guiro_is_wood = hammond_style;
                self.guiro_phase = 0.0;
            }
            3 => {
                // Clave
                self.clave_env = v;
                self.clave_p1 = 0.0;
                self.clave_p2 = 0.0;
                self.clave_hz = (if hammond_style { 2100.0 } else { 2420.0 }) * pitch_mult;
            }
            4 => {
                // Maraca / Shaker
                self.maraca_env = v;
            }
            5 => {
                // Metal Beat
                self.metal_env = v;
            }
            6 => {
                // Bongo / Conga
                self.bongo_env = v;
                self.bongo_pitch_env = 1.0;
                self.bongo_phase = 0.0;
                self.bongo_hz = (if hammond_style { 188.0 } else { 215.0 }) * pitch_mult;
            }
            _ => {
                // Cymbal
                self.cym_env = v;
            }
        }
    }

    pub fn note_on(&mut self, note: u8, velocity: f32, accent: bool, bank: u8) {
        let vel = (velocity + if accent { 0.2 } else { 0.0 }).clamp(0.1, 1.2);
        self.held_count = self.held_count.saturating_add(1);
        self.last_note = note;
        self.last_vel = vel;

        match bank % 6 {
            0 | 3 => {
                // 0: CR-78 Full Kit (Keys), 3: Hammond Auto-Vari Kit
                let hammond = (bank % 6) == 3;
                let oct_shift = (note as i32 - 60) / 12;
                let pmult = 2.0_f32.powf((oct_shift as f32 * 2.5).clamp(-6.0, 8.0) / 12.0);
                let vid = match note % 12 {
                    0 => 0,  // C: Kick
                    1 => 6,  // C#: Low Bongo
                    2 => 1,  // D: Snare
                    3 => 2,  // D#: Guiro / Woodblock
                    4 => 3,  // E: Clave
                    5 => 4,  // F: Maraca
                    6 => 5,  // F#: Metal Beat
                    7 => 6,  // G: High Bongo
                    8 => 4,  // G#: Shaker
                    9 => 7,  // A: Cymbal
                    10 => 5, // A#: Metal Beat Hi
                    _ => 1,  // B: Brush/Snare Roll
                };
                let extra_mult = if note % 12 == 7 { 1.42 } else if note % 12 == 10 { 1.25 } else { 1.0 };
                self.trigger_voice(vid, vel, pmult * extra_mult, hammond);
            }
            1 => {
                // 1: CR-78 Tuned Metal & Bongo (playable melodic scale!)
                let hz = midi_to_hz(note as f32).clamp(65.0, 2200.0);
                self.bongo_env = vel;
                self.bongo_pitch_env = 0.85;
                self.bongo_phase = 0.0;
                self.bongo_hz = hz;
                self.metal_env = vel * 0.45;
                self.maraca_env = vel * 0.25;
            }
            2 | 4 => {
                // 2: CR-78 Auto-Pattern Synth, 4: Hammond Auto-Rhythm
                if self.held_count == 1 {
                    self.auto_step = 0;
                    self.step_samples_left = 0.0;
                }
            }
            _ => {
                // 5: CR-78 + B-3 Combo (organ chord voices + gentle CR-78 pulse)
                let idx = self
                    .combo_voices
                    .iter()
                    .position(|v| v.active && v.note == note)
                    .or_else(|| self.combo_voices.iter().position(|v| !v.active))
                    .unwrap_or(0);
                let slot = &mut self.combo_voices[idx];
                slot.active = true;
                slot.held = true;
                slot.note = note;
                slot.vel = vel;
                slot.env = 1.0;
                if self.held_count == 1 {
                    self.auto_step = 0;
                    self.step_samples_left = 0.0;
                }
            }
        }
    }

    pub fn note_off(&mut self, note: u8) {
        self.held_count = self.held_count.saturating_sub(1);
        for v in &mut self.combo_voices {
            if v.active && v.held && v.note == note {
                v.held = false;
            }
        }
    }

    pub fn all_notes_off(&mut self) {
        self.held_count = 0;
        for v in &mut self.combo_voices {
            v.held = false;
        }
    }

    pub fn active_voice_count(&self) -> usize {
        let drums_active = self.kick_env > 0.002
            || self.snare_env > 0.002
            || self.guiro_env > 0.002
            || self.clave_env > 0.002
            || self.maraca_env > 0.002
            || self.metal_env > 0.002
            || self.bongo_env > 0.002
            || self.cym_env > 0.002;
        let combo_n = self.combo_voices.iter().filter(|v| v.active).count();
        combo_n + usize::from(drums_active || self.held_count > 0)
    }

    #[allow(clippy::too_many_arguments)]
    #[inline]
    pub fn process_stereo(
        &mut self,
        bank: u8,
        morph: f32,
        cutoff: f32,
        resonance: f32,
        drive: f32,
        phaser_mix: f32,
        amp_cab: f32,
    ) -> (f32, f32) {
        self.process_stereo_cr78(
            bank,
            morph,
            cutoff,
            resonance,
            drive,
            0.45,
            phaser_mix,
            amp_cab,
            &Cr78PanelState::default(),
            116.0,
            false,
        )
    }

    #[allow(clippy::too_many_arguments)]
    #[inline]
    pub fn process_stereo_cr78(
        &mut self,
        bank: u8,
        morph: f32,
        cutoff: f32,
        resonance: f32,
        drive: f32,
        decay: f32,
        phaser_mix: f32,
        amp_cab: f32,
        cr78: &Cr78PanelState,
        bpm: f32,
        transport_playing: bool,
    ) -> (f32, f32) {
        let sr = self.sample_rate;
        let m = morph.clamp(0.0, 1.0);
        let b = bank % 6;
        let dec_scale = (0.35 + decay.clamp(0.05, 2.0) * 1.35).clamp(0.35, 2.4);
        let bal = cr78.balance.clamp(-1.0, 1.0);
        let low_bal = (1.0 - bal.max(0.0) * 0.78) * (1.0 + (-bal).max(0.0) * 0.22);
        let hi_bal = (1.0 - (-bal).max(0.0) * 0.78) * (1.0 + bal.max(0.0) * 0.22);

        // Auto-Pattern / Auto-Rhythm / Combo backing clock when keys are held OR Studio transport is playing
        if (self.held_count > 0 || transport_playing) && matches!(b, 2 | 4 | 5) && cr78.pattern_playing {
            if self.step_samples_left <= 0.0 {
                let eff_bpm = if (bpm - 116.0).abs() > 0.5 {
                    bpm.clamp(50.0, 220.0)
                } else {
                    76.0 + m * 84.0
                };
                let step_samps = (60.0 / eff_bpm / 4.0) * sr;
                self.step_samples_left += step_samps;
                let bit = 1u16 << (self.auto_step % 16);
                let hammond = b == 4;
                let base_vel = if self.held_count > 0 { self.last_vel } else { 0.86 };
                let vel = base_vel * if b == 5 { 0.62 } else { 0.92 };

                let mask = if cr78.latched_mask != 0 {
                    cr78.latched_mask
                } else if b == 4 {
                    1 << (11 - ((self.last_note as usize) % 3))
                } else if b == 5 {
                    1 << 2
                } else {
                    1 << ((self.last_note as usize) % AUTO_PATTERNS.len())
                };

                for vid in 0..8 {
                    if cr78.voice_mutes[vid] {
                        continue;
                    }
                    let mut hit = false;
                    for (p_idx, pat) in AUTO_PATTERNS.iter().enumerate() {
                        if (mask & (1u16 << p_idx)) != 0 && (pat[vid] & bit) != 0 {
                            hit = true;
                            break;
                        }
                    }
                    if !hit && cr78.bank_b {
                        let s = self.auto_step % 16;
                        if (vid == 3 && matches!(s, 2 | 6 | 11 | 14))
                            || (vid == 6 && matches!(s, 5 | 13))
                        {
                            hit = true;
                        }
                    }
                    if !hit && vid == 5 && cr78.metallic_beat > 0.05 {
                        let s = self.auto_step % 16;
                        hit = match cr78.metal_beats_mode % 3 {
                            1 => true,
                            2 => matches!(s, 1 | 3 | 6 | 9 | 11 | 14),
                            _ => s % 2 == 1,
                        };
                    }
                    if hit {
                        let v_bal = if vid == 0 || vid == 6 { low_bal } else { hi_bal };
                        self.trigger_voice(vid, vel * v_bal, 1.0, hammond);
                    }
                }
                self.auto_step = (self.auto_step + 1) % 16;
            }
            self.step_samples_left -= 1.0;
        } else if self.held_count == 0 && !transport_playing {
            self.step_samples_left = 0.0;
            self.auto_step = 0;
        }

        let noise = self.rng.next_bipolar();

        // Shared 6-osc metallic square bank
        let mut metal_sum = 0.0_f32;
        for i in 0..6 {
            let dt = CR78_METAL_FREQS[i] / sr;
            self.metal_phases[i] = (self.metal_phases[i] + dt).fract();
            metal_sum += osc_pulse(self.metal_phases[i], dt, 0.5);
        }
        metal_sum *= 0.1667;

        let mut out_l = 0.0_f32;
        let mut out_r = 0.0_f32;

        // 1. Bridged-T Kick + woody beater transient
        if self.kick_env > 0.001 && !cr78.voice_mutes[0] {
            let kf = self.kick_hz * (1.0 + 1.35 * self.kick_pitch_env);
            self.kick_phase = (self.kick_phase + kf / sr).fract();
            let beater = noise * self.kick_pitch_env * self.kick_pitch_env * 0.22;
            let k = (soft_tanh((self.kick_phase * TAU).sin() * 1.45) + beater)
                * self.kick_env
                * 0.78
                * low_bal;
            out_l += k;
            out_r += k;
            self.kick_env *= (-1.0 / (0.145 * dec_scale * sr)).exp();
            self.kick_pitch_env *= (-1.0 / (0.014 * sr)).exp();
        }

        // 2. Dry 198 Hz shell Snare + 3.8 kHz snare fizz
        if (self.snare_env > 0.001 || self.snare_body_env > 0.001) && !cr78.voice_mutes[1] {
            self.snare_phase = (self.snare_phase + self.snare_hz / sr).fract();
            let body = (self.snare_phase * TAU).sin() * self.snare_body_env * 0.44;
            let snap =
                self.snare_bp.process_bp(noise, 3450.0 + m * 1200.0, 0.28) * self.snare_env * 0.68;
            let s_l = (body + snap * 1.05) * hi_bal;
            let s_r = (body + snap * 0.95) * hi_bal;
            out_l += s_l;
            out_r += s_r;
            self.snare_env *= (-1.0 / (0.092 * dec_scale * sr)).exp();
            self.snare_body_env *= (-1.0 / (0.052 * dec_scale * sr)).exp();
        }

        // 3. Guiro / Woodblock
        if self.guiro_env > 0.001 && !cr78.voice_mutes[2] {
            if self.guiro_is_wood {
                self.guiro_phase = (self.guiro_phase + 840.0 / sr).fract();
                let w = ((self.guiro_phase * TAU).sin() * 0.72
                    + (self.guiro_phase * 2.0 * TAU).sin() * 0.35)
                    * self.guiro_env
                    * 0.62
                    * hi_bal;
                out_l += w * 0.85;
                out_r += w * 1.15;
                self.guiro_env *= (-1.0 / (0.028 * dec_scale * sr)).exp();
            } else {
                self.guiro_t += 1.0 / sr;
                let teeth = (self.guiro_t * 62.0 * TAU).sin().max(0.0);
                let scrape = self.guiro_bp.process_bp(noise, 2850.0, 0.14)
                    * teeth
                    * self.guiro_env
                    * 0.95
                    * hi_bal;
                out_l += scrape * 0.85;
                out_r += scrape * 1.15;
                self.guiro_env *= (-1.0 / (0.085 * dec_scale * sr)).exp();
            }
        }

        // 4. Clave
        if self.clave_env > 0.001 && !cr78.voice_mutes[3] {
            self.clave_p1 = (self.clave_p1 + self.clave_hz / sr).fract();
            self.clave_p2 = (self.clave_p2 + (self.clave_hz * 0.502) / sr).fract();
            let c = ((self.clave_p1 * TAU).sin() * 0.75 + (self.clave_p2 * TAU).sin() * 0.35)
                * self.clave_env
                * 0.55
                * hi_bal;
            out_l += c * 0.80;
            out_r += c * 1.20;
            self.clave_env *= (-1.0 / (0.022 * dec_scale * sr)).exp();
        }

        // 5. Maraca
        if self.maraca_env > 0.001 && !cr78.voice_mutes[4] {
            let mar =
                self.maraca_hp.process_hp(noise, 6800.0, 0.04) * self.maraca_env * 0.55 * hi_bal;
            out_l += mar * 1.12;
            out_r += mar * 0.88;
            self.maraca_env *= (-1.0 / (0.024 * dec_scale * sr)).exp();
        }

        // 6. Metal Beat (18.5 Hz shimmer AM + 6-osc metallic cluster)
        if self.metal_env > 0.001 && !cr78.voice_mutes[5] {
            self.metal_shimmer = (self.metal_shimmer + 18.5 / sr).fract();
            let shim = 0.64 + 0.36 * (self.metal_shimmer * TAU).sin();
            let mb = self.metal_bp.process_bp(metal_sum + noise * 0.18, 4900.0 + m * 1600.0, 0.24)
                * shim
                * self.metal_env
                * (0.72 + cr78.metallic_beat * 0.38)
                * hi_bal;
            out_l += mb * 1.16;
            out_r += mb * 0.84;
            self.metal_env *= (-1.0 / ((0.14 + m * 0.18) * dec_scale * sr)).exp();
        }

        // 7. Bongo / Tuned Resonator
        if self.bongo_env > 0.001 && !cr78.voice_mutes[6] {
            let bf = self.bongo_hz * (1.0 + 0.38 * self.bongo_pitch_env);
            self.bongo_phase = (self.bongo_phase + bf / sr).fract();
            let bo =
                soft_tanh((self.bongo_phase * TAU).sin() * 1.25) * self.bongo_env * 0.68 * low_bal;
            out_l += bo * 0.88;
            out_r += bo * 1.12;
            self.bongo_env *= (-1.0 / (0.14 * dec_scale * sr)).exp();
            self.bongo_pitch_env *= (-1.0 / (0.018 * sr)).exp();
        }

        // 8. Cymbal
        if self.cym_env > 0.001 && !cr78.voice_mutes[7] {
            let cy = self.cym_hp.process_hp(metal_sum * 0.72 + noise * 0.38, 5200.0, 0.04)
                * self.cym_env
                * 0.62
                * hi_bal;
            out_l += cy * 1.15;
            out_r += cy * 0.85;
            self.cym_env *= (-1.0 / (0.34 * dec_scale * sr)).exp();
        }

        // Combo Organ chord layer (Bank 5)
        for v in &mut self.combo_voices {
            if !v.active {
                continue;
            }
            if v.held {
                v.env = (v.env + one_pole_coeff(120.0, sr) * (1.0 - v.env)).min(1.0);
            } else {
                v.env *= (-1.0 / (0.12 * sr)).exp();
                if v.env < 0.001 {
                    v.active = false;
                    continue;
                }
            }
            let f = midi_to_hz(v.note as f32);
            v.p1 = (v.p1 + f / sr).fract();
            v.p2 = (v.p2 + (f * 2.0) / sr).fract();
            v.p3 = (v.p3 + (f * 3.0) / sr).fract();
            let org = ((v.p1 * TAU).sin() * 0.6 + (v.p2 * TAU).sin() * 0.32 + (v.p3 * TAU).sin() * 0.16)
                * v.env
                * v.vel
                * 0.28;
            out_l += org;
            out_r += org;
        }

        let drv = 1.0 + drive.clamp(0.0, 1.0) * 1.8;
        let sat_l = soft_tanh(out_l * drv);
        let sat_r = soft_tanh(out_r * drv);
        let lp_hz = cutoff.clamp(300.0, sr * 0.43);
        let lp_a = one_pole_coeff(lp_hz, sr);
        let res_boost = 1.0 + resonance.clamp(0.0, 0.9) * 0.25;
        self.tone_lp_l += lp_a * (sat_l * res_boost - self.tone_lp_l);
        self.tone_lp_r += lp_a * (sat_r * res_boost - self.tone_lp_r);

        let mut fl = self.tone_lp_l;
        let mut fr = self.tone_lp_r;
        if amp_cab > 0.002 {
            (fl, fr) = self.amp_cab.process_stereo(fl, fr, amp_cab);
        }
        if phaser_mix > 0.002 {
            (fl, fr) = self.phaser.process_stereo(fl, fr, phaser_mix);
        }

        (soft_ceiling(fl, 1.35, 0.35), soft_ceiling(fr, 1.35, 0.35))
    }
}
