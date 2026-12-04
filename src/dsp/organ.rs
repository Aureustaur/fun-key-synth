use std::f32::consts::TAU;

use crate::model::{midi_to_hz, OrganParams};

use super::{
    one_pole_coeff, read_ring_hermite, soft_ceiling, soft_tanh, AdsrEnv, AmpCabSim, AnalogDrift,
    StereoPhaser, Svf12Filter, Xorshift32,
};

const MAX_ORGAN_VOICES: usize = 8;

/// Classic 9 Hammond B-3 drawbar harmonic multipliers:
/// 16' (0.5), 5-1/3' (1.5), 8' (1.0), 4' (2.0), 2-2/3' (3.0), 2' (4.0), 1-3/5' (5.0), 1-1/3' (6.0), 1' (8.0)
const DRAWBAR_MULTS: [f32; 9] = [0.5, 1.5, 1.0, 2.0, 3.0, 4.0, 5.0, 6.0, 8.0];

#[derive(Debug, Clone)]
struct OrganVoice {
    active: bool,
    held: bool,
    note: u8,
    velocity: f32,
    accent: f32,
    age: u64,
    note_samples: u32,
    phases: [f32; 9],
    perc_phase: f32,
    perc_env: f32,
    click_env: f32,
    rel_click_env: f32,
    amp_env: AdsrEnv,
    click_bp: Svf12Filter,
    thermal: AnalogDrift,
}

impl OrganVoice {
    fn new(sr: f32, idx: usize) -> Self {
        Self {
            active: false,
            held: false,
            note: 60,
            velocity: 0.85,
            accent: 0.0,
            age: 0,
            note_samples: 0,
            phases: std::array::from_fn(|d| ((idx * 7 + d * 13) % 100) as f32 * 0.01),
            perc_phase: 0.0,
            perc_env: 0.0,
            click_env: 0.0,
            rel_click_env: 0.0,
            amp_env: AdsrEnv::new(sr),
            click_bp: Svf12Filter::new(sr),
            thermal: AnalogDrift::new(0xB3_1220_01_u32.wrapping_add(idx as u32 * 97)),
        }
    }

    fn set_sample_rate(&mut self, sr: f32) {
        self.amp_env.set_sample_rate(sr);
        self.click_bp.set_sample_rate(sr);
    }
}

/// Hammond B-3 Tonewheel Organ with 9 drawbars (A#/B switchable), 91-wheel foldback & crosstalk leakage,
/// staggered 9-busbar key-click bounce, single-trigger harmonic percussion (with 1' drawbar steal),
/// modulated delay-line V1-C3 scanner vibrato/chorus, expression swell pedal, spring reverb, & 122 tube warmth.
#[derive(Debug, Clone)]
pub struct HammondOrganSynth {
    voices: [OrganVoice; MAX_ORGAN_VOICES],
    age_counter: u64,
    sample_rate: f32,
    scanner_phase: f32,
    scan_buf_l: Vec<f32>,
    scan_buf_r: Vec<f32>,
    scan_pos: usize,
    motor_hum_phase: f32,
    rev_buf_a: Vec<f32>,
    rev_buf_b: Vec<f32>,
    rev_pos_a: usize,
    rev_pos_b: usize,
    rev_damp_a: f32,
    rev_damp_b: f32,
    swell_lp_l: f32,
    swell_lp_r: f32,
    rng: Xorshift32,
    tone_lp_l: f32,
    tone_lp_r: f32,
    dc_l: f32,
    dc_r: f32,
    phaser: StereoPhaser,
    amp_cab: AmpCabSim,
}

impl HammondOrganSynth {
    pub fn new(sample_rate: f32) -> Self {
        let sr = sample_rate.max(8000.0);
        let scan_cap = ((0.008 * sr).ceil() as usize).max(64);
        Self {
            voices: std::array::from_fn(|i| OrganVoice::new(sr, i)),
            age_counter: 0,
            sample_rate: sr,
            scanner_phase: 0.19,
            scan_buf_l: vec![0.0; scan_cap],
            scan_buf_r: vec![0.0; scan_cap],
            scan_pos: 0,
            motor_hum_phase: 0.0,
            rev_buf_a: vec![0.0; ((0.029 * sr) as usize).max(32)],
            rev_buf_b: vec![0.0; ((0.041 * sr) as usize).max(32)],
            rev_pos_a: 0,
            rev_pos_b: 0,
            rev_damp_a: 0.0,
            rev_damp_b: 0.0,
            swell_lp_l: 0.0,
            swell_lp_r: 0.0,
            rng: Xorshift32::new(0xB3_4A33_09),
            tone_lp_l: 0.0,
            tone_lp_r: 0.0,
            dc_l: 0.0,
            dc_r: 0.0,
            phaser: StereoPhaser::new(sr),
            amp_cab: AmpCabSim::new(sr),
        }
    }

    pub fn set_sample_rate(&mut self, sr: f32) {
        let sr = sr.max(8000.0);
        self.sample_rate = sr;
        for v in &mut self.voices {
            v.set_sample_rate(sr);
        }
        let scan_cap = ((0.008 * sr).ceil() as usize).max(64);
        self.scan_buf_l.resize(scan_cap, 0.0);
        self.scan_buf_r.resize(scan_cap, 0.0);
        self.scan_buf_l.fill(0.0);
        self.scan_buf_r.fill(0.0);
        self.scan_pos = 0;
        self.rev_buf_a.resize(((0.029 * sr) as usize).max(32), 0.0);
        self.rev_buf_b.resize(((0.041 * sr) as usize).max(32), 0.0);
        self.rev_buf_a.fill(0.0);
        self.rev_buf_b.fill(0.0);
        self.rev_pos_a = 0;
        self.rev_pos_b = 0;
        self.phaser.set_sample_rate(sr);
        self.amp_cab.set_sample_rate(sr);
    }

    pub fn note_on(&mut self, note: u8, velocity: f32, accent: bool, poly_mode: bool) {
        self.age_counter = self.age_counter.wrapping_add(1);
        let vel = velocity.clamp(0.08, 1.0);
        let acc = if accent { 0.25 } else { 0.0 };

        let any_held = self.voices.iter().any(|v| v.active && v.held);
        let idx = if !poly_mode {
            for v in &mut self.voices[1..] {
                v.active = false;
                v.held = false;
                v.amp_env.reset();
            }
            0
        } else if let Some(same) = self.voices.iter().position(|v| v.active && v.note == note) {
            same
        } else if let Some(free) = self.voices.iter().position(|v| !v.active) {
            free
        } else {
            self.voices
                .iter()
                .enumerate()
                .min_by_key(|(_, v)| (v.held as u64, v.age))
                .map(|(i, _)| i)
                .unwrap_or(0)
        };

        let v = &mut self.voices[idx];
        v.active = true;
        v.held = true;
        v.note = note;
        v.velocity = vel;
        v.accent = acc;
        v.age = self.age_counter;
        v.note_samples = 0;
        // Authentic B-3 strict single-trigger percussion: fires ONLY when all keys were previously released (or mono)
        v.perc_env = if !any_held || !poly_mode { 1.0 } else { 0.0 };
        v.click_env = 1.0;
        v.rel_click_env = 0.0;
        v.amp_env.trigger();
    }

    pub fn note_off(&mut self, note: u8) {
        for v in &mut self.voices {
            if v.active && v.held && v.note == note {
                v.held = false;
                v.rel_click_env = 0.42;
                v.amp_env.release();
            }
        }
    }

    pub fn all_notes_off(&mut self) {
        for v in &mut self.voices {
            v.held = false;
            v.amp_env.release();
        }
    }

    pub fn active_voice_count(&self) -> usize {
        self.voices
            .iter()
            .filter(|v| v.active && v.amp_env.is_active())
            .count()
    }

    #[allow(clippy::too_many_arguments)]
    #[inline]
    pub fn process_stereo(
        &mut self,
        organ: &OrganParams,
        cutoff: f32,
        drive: f32,
        amp_attack: f32,
        amp_release: f32,
        phaser_mix: f32,
        amp_cab: f32,
    ) -> (f32, f32) {
        let sr = self.sample_rate;
        let active_bars = if organ.using_b_drawbars {
            &organ.b_drawbars
        } else {
            &organ.drawbars
        };

        // Authentic B-3 1' drawbar steal when percussion is ON
        let mut eff_bars = [0.0_f32; 9];
        for d in 0..9 {
            eff_bars[d] = if d == 8 && organ.perc_on && organ.perc_steal_1ft {
                0.0
            } else {
                active_bars[d].clamp(0.0, 1.0)
            };
        }

        // B-3 Scanner Vibrato / Chorus (6.89 Hz asymmetric scanner delay modulation)
        self.scanner_phase = (self.scanner_phase + 6.89 / sr).fract();
        let scan_lfo_l = (self.scanner_phase * TAU).sin() + 0.14 * (self.scanner_phase * 2.0 * TAU).sin();
        let scan_lfo_r = ((self.scanner_phase + 0.27) * TAU).sin()
            + 0.14 * ((self.scanner_phase + 0.27) * 2.0 * TAU).sin();

        let base_vib = organ.vibrato_chorus.clamp(0.0, 1.0);
        let (scan_excursion_s, chorus_blend) = if !organ.vib_on {
            (0.0_f32, 0.0_f32)
        } else {
            let depth_ms = match organ.vib_mode % 6 {
                0 | 1 => 0.00024, // V1 / C1
                2 | 3 => 0.00050, // V2 / C2
                _ => 0.00088,     // V3 / C3
            };
            let is_chorus = (organ.vib_mode % 2) == 1;
            (depth_ms * (0.35 + base_vib * 0.95), if is_chorus { 0.50 } else { 0.0 })
        };

        let perc_tau = if organ.perc_fast { 0.135 } else { 0.340 };
        let perc_dec = (-1.0 / (perc_tau * sr)).exp();
        let click_dec = (-1.0 / (0.0032 * sr)).exp();
        let eff_atk = amp_attack.clamp(0.0015, 0.06);
        let eff_rel = amp_release.clamp(0.025, 0.45);
        let perc_mult = if organ.perc_third { 3.0 } else { 2.0 };
        let perc_lvl = if organ.perc_on {
            organ.perc_level.clamp(0.0, 1.0) * if organ.perc_soft { 0.22 } else { 0.44 }
        } else {
            0.0
        };
        let click_lvl = organ.key_click.clamp(0.0, 1.0) * 0.20;
        let leak_amt = organ.leakage.clamp(0.0, 1.0);

        let bar_sum: f32 = eff_bars.iter().sum();
        let bar_norm = 1.0 / bar_sum.max(1.25).powf(0.42);

        let mut dry_bars_l = 0.0_f32;
        let mut dry_bars_r = 0.0_f32;
        let mut dry_perc_sum = 0.0_f32;
        let mut active_sum = 0.0_f32;

        // Subtle 120 Hz Hammond tone-generator motor floor when keys are active
        self.motor_hum_phase = (self.motor_hum_phase + 120.0 / sr).fract();
        let motor_hum = (self.motor_hum_phase * TAU).sin() * 0.004 * leak_amt;

        for v in &mut self.voices {
            if !v.active {
                continue;
            }
            let a_env = v.amp_env.next(eff_atk, 0.02, 1.0, eff_rel);
            if !v.amp_env.is_active() {
                v.active = false;
                continue;
            }
            active_sum += a_env;

            let drift = v.thermal.next(sr);
            let base_hz = midi_to_hz(v.note as f32 + drift * 0.025);
            let mut tone_sum = 0.0_f32;

            for d in 0..9 {
                let bar = eff_bars[d];
                if bar <= 0.005 {
                    continue;
                }
                // Authentic 91-tonewheel foldback above ~5.9 kHz and below ~32 Hz
                let mut f = base_hz * DRAWBAR_MULTS[d];
                while f > 5900.0 {
                    f *= 0.5;
                }
                while f < 32.0 {
                    f *= 2.0;
                }
                if f >= sr * 0.45 {
                    continue;
                }
                v.phases[d] = (v.phases[d] + f / sr).fract();
                let ph = v.phases[d] * TAU;
                // Gentle tonewheel magnetic pickup 2nd harmonic warmth
                let tone = ph.sin() + 0.035 * (ph * 2.0).sin();
                tone_sum += tone * bar;
            }
            tone_sum *= bar_norm;

            // 91-tonewheel busbar crosstalk leakage (adjacent harmonic gears bleeding faintly)
            let leakage_sig = if leak_amt > 0.01 {
                let l1 = (v.phases[1] * TAU).sin() * 0.45;
                let l2 = (v.phases[4] * TAU).sin() * 0.35;
                let l3 = (v.phases[6] * TAU).sin() * 0.25;
                (l1 + l2 + l3) * leak_amt * 0.028 + motor_hum
            } else {
                0.0
            };

            // Harmonic Percussion (2nd or 3rd harmonic ping) — bypassed around scanner like real B-3!
            let mut perc_f = base_hz * perc_mult;
            while perc_f > 5900.0 {
                perc_f *= 0.5;
            }
            v.perc_phase = (v.perc_phase + perc_f / sr).fract();
            let perc = (v.perc_phase * TAU).sin() * v.perc_env * perc_lvl;
            v.perc_env *= perc_dec;

            // Staggered 9-busbar contact bounce click (multiple discrete micro-spikes in first 3ms + release thump)
            let t_ms = (v.note_samples as f32 / sr) * 1000.0;
            v.note_samples = v.note_samples.saturating_add(1);
            let bounce_gate = if t_ms < 3.6 {
                let pulse = (t_ms * 1.45 * TAU).cos().max(0.0);
                0.45 + 0.55 * pulse
            } else {
                0.25
            };
            let click_n = self.rng.next_bipolar();
            let atk_click = v.click_bp.process_bp(click_n, 2450.0, 0.32)
                * v.click_env
                * bounce_gate
                * click_lvl;
            let rel_click = click_n * v.rel_click_env * click_lvl * 0.35;
            v.click_env *= click_dec;
            v.rel_click_env *= click_dec;

            let amp = a_env * (0.50 + v.velocity * 0.50 + v.accent) * 0.34;
            dry_bars_l += (tone_sum + leakage_sig + atk_click + rel_click) * amp;
            dry_bars_r += (tone_sum + leakage_sig + atk_click + rel_click) * amp;
            dry_perc_sum += perc * amp;
        }

        if active_sum > 1.0 {
            let norm = 1.0 / active_sum.powf(0.32);
            dry_bars_l *= norm;
            dry_bars_r *= norm;
            dry_perc_sum *= norm;
        }

        // Authentic Scanner Vibrato / Chorus modulated delay line (pre-percussion-merge)
        let len = self.scan_buf_l.len();
        self.scan_buf_l[self.scan_pos] = dry_bars_l;
        self.scan_buf_r[self.scan_pos] = dry_bars_r;
        let (scanned_l, scanned_r) = if scan_excursion_s > 0.00001 {
            let base_del = 0.0022 * sr;
            let del_l = (base_del + scan_lfo_l * scan_excursion_s * sr).clamp(2.0, (len - 3) as f32);
            let del_r = (base_del + scan_lfo_r * scan_excursion_s * sr).clamp(2.0, (len - 3) as f32);
            let wet_l = read_ring_hermite(&self.scan_buf_l, self.scan_pos, del_l);
            let wet_r = read_ring_hermite(&self.scan_buf_r, self.scan_pos, del_r);
            (
                wet_l * (1.0 - chorus_blend) + 0.5 * (dry_bars_l + wet_l) * chorus_blend,
                wet_r * (1.0 - chorus_blend) + 0.5 * (dry_bars_r + wet_r) * chorus_blend,
            )
        } else {
            (dry_bars_l, dry_bars_r)
        };
        self.scan_pos = (self.scan_pos + 1) % len;

        // Recombine scanned drawbars with dry percussion
        let mut mix_l = scanned_l + dry_perc_sum;
        let mut mix_r = scanned_r + dry_perc_sum;

        // Expression / Swell Pedal (Fletcher-Munson contour: retains warm bass at low swell, pushes 122 tube drive at high swell)
        let swell = organ.expression.clamp(0.05, 1.0);
        let swell_lp_hz = 180.0 + swell * 450.0;
        let swell_a = one_pole_coeff(swell_lp_hz, sr);
        self.swell_lp_l += swell_a * (mix_l - self.swell_lp_l);
        self.swell_lp_r += swell_a * (mix_r - self.swell_lp_r);
        let bass_comp = (1.0 - swell) * 0.35;
        mix_l = mix_l * swell + self.swell_lp_l * bass_comp;
        mix_r = mix_r * swell + self.swell_lp_r * bass_comp;

        // 122 Tube Overdrive (coupled with expression swell push)
        let tube_drive = 1.0 + drive.clamp(0.0, 1.0) * (1.8 + swell * 1.1);
        let sat_l = soft_tanh(mix_l * tube_drive + 0.07 * mix_l * mix_l);
        let sat_r = soft_tanh(mix_r * tube_drive + 0.07 * mix_r * mix_r);

        // Built-in Hammond Neck/Spring Reverb tank
        let rev_amt = organ.spring_reverb.clamp(0.0, 1.0);
        let (rev_l, rev_r) = if rev_amt > 0.005 {
            let damp_a = one_pole_coeff(3800.0, sr);
            let ra = self.rev_buf_a[self.rev_pos_a];
            let rb = self.rev_buf_b[self.rev_pos_b];
            self.rev_damp_a += damp_a * (ra - self.rev_damp_a);
            self.rev_damp_b += damp_a * (rb - self.rev_damp_b);
            self.rev_buf_a[self.rev_pos_a] = soft_tanh(sat_l * 0.50 + self.rev_damp_b * 0.42);
            self.rev_buf_b[self.rev_pos_b] = soft_tanh(sat_r * 0.50 + self.rev_damp_a * 0.42);
            self.rev_pos_a = (self.rev_pos_a + 1) % self.rev_buf_a.len();
            self.rev_pos_b = (self.rev_pos_b + 1) % self.rev_buf_b.len();
            (
                sat_l + (self.rev_damp_a * 0.65 + self.rev_damp_b * 0.35) * rev_amt * 0.68,
                sat_r + (self.rev_damp_b * 0.65 + self.rev_damp_a * 0.35) * rev_amt * 0.68,
            )
        } else {
            (sat_l, sat_r)
        };

        let lp_hz = cutoff.clamp(280.0, sr * 0.42);
        let lp_a = one_pole_coeff(lp_hz, sr);
        self.tone_lp_l += lp_a * (rev_l - self.tone_lp_l);
        self.tone_lp_r += lp_a * (rev_r - self.tone_lp_r);

        let dc_a = one_pole_coeff(22.0, sr);
        self.dc_l += dc_a * (self.tone_lp_l - self.dc_l);
        self.dc_r += dc_a * (self.tone_lp_r - self.dc_r);
        let mut out_l = self.tone_lp_l - self.dc_l;
        let mut out_r = self.tone_lp_r - self.dc_r;

        if amp_cab > 0.002 {
            (out_l, out_r) = self.amp_cab.process_stereo(out_l, out_r, amp_cab);
        }
        if phaser_mix > 0.002 {
            (out_l, out_r) = self.phaser.process_stereo(out_l, out_r, phaser_mix);
        }

        (
            soft_ceiling(out_l, 1.35, 0.35),
            soft_ceiling(out_r, 1.35, 0.35),
        )
    }
}
