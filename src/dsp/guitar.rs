use std::f32::consts::{PI, TAU};

use crate::model::midi_to_hz;

use super::{one_pole_coeff, soft_tanh, HalfBandDecim2x, HalfBandUp2x, Xorshift32};

const MAX_GUITAR_VOICES: usize = 8;
const MAX_HARM: usize = 14;

#[derive(Debug, Clone)]
struct Biquad {
    b0: f32,
    b1: f32,
    b2: f32,
    a1: f32,
    a2: f32,
    z1: f32,
    z2: f32,
}

impl Default for Biquad {
    fn default() -> Self {
        Self {
            b0: 1.0,
            b1: 0.0,
            b2: 0.0,
            a1: 0.0,
            a2: 0.0,
            z1: 0.0,
            z2: 0.0,
        }
    }
}

impl Biquad {
    fn reset(&mut self) {
        self.z1 = 0.0;
        self.z2 = 0.0;
    }

    fn set_lp(&mut self, sr: f32, freq: f32, q: f32) {
        let w0 = TAU * (freq.clamp(40.0, sr * 0.45) / sr);
        let (s, c) = w0.sin_cos();
        let alpha = s / (2.0 * q.max(0.25));
        let a0 = 1.0 + alpha;
        self.b0 = ((1.0 - c) * 0.5) / a0;
        self.b1 = (1.0 - c) / a0;
        self.b2 = self.b0;
        self.a1 = (-2.0 * c) / a0;
        self.a2 = (1.0 - alpha) / a0;
    }

    fn set_hp(&mut self, sr: f32, freq: f32, q: f32) {
        let w0 = TAU * (freq.clamp(20.0, sr * 0.45) / sr);
        let (s, c) = w0.sin_cos();
        let alpha = s / (2.0 * q.max(0.25));
        let a0 = 1.0 + alpha;
        self.b0 = ((1.0 + c) * 0.5) / a0;
        self.b1 = -(1.0 + c) / a0;
        self.b2 = self.b0;
        self.a1 = (-2.0 * c) / a0;
        self.a2 = (1.0 - alpha) / a0;
    }

    fn set_bp(&mut self, sr: f32, freq: f32, q: f32) {
        let w0 = TAU * (freq.clamp(35.0, sr * 0.45) / sr);
        let (s, c) = w0.sin_cos();
        let alpha = s / (2.0 * q.max(0.25));
        let a0 = 1.0 + alpha;
        self.b0 = alpha / a0;
        self.b1 = 0.0;
        self.b2 = -alpha / a0;
        self.a1 = (-2.0 * c) / a0;
        self.a2 = (1.0 - alpha) / a0;
    }

    fn set_peaking(&mut self, sr: f32, freq: f32, q: f32, gain_db: f32) {
        let a = 10.0_f32.powf(gain_db / 40.0);
        let w0 = TAU * (freq.clamp(35.0, sr * 0.45) / sr);
        let (s, c) = w0.sin_cos();
        let alpha = s / (2.0 * q.max(0.25));
        let a0 = 1.0 + alpha / a;
        self.b0 = (1.0 + alpha * a) / a0;
        self.b1 = (-2.0 * c) / a0;
        self.b2 = (1.0 - alpha * a) / a0;
        self.a1 = (-2.0 * c) / a0;
        self.a2 = (1.0 - alpha / a) / a0;
    }

    #[inline]
    fn process(&mut self, x: f32) -> f32 {
        let y = self.b0 * x + self.z1;
        self.z1 = self.b1 * x - self.a1 * y + self.z2;
        self.z2 = self.b2 * x - self.a2 * y;
        if !self.z1.is_finite() || !self.z2.is_finite() {
            self.z1 = 0.0;
            self.z2 = 0.0;
            return 0.0;
        }
        y
    }
}

#[derive(Debug, Clone)]
struct GuitarRigSpec {
    pickup_pos: f32,     // 0.14 (bridge) .. 0.31 (neck)
    coil_width: f32,     // magnetic aperture rolloff (humbucker wider than single-coil)
    double_track: f32,   // stereo R micro-doubling amount (0..1)
    sust_floor: f32,     // minimum sustained string energy while held
    pick_bite: f32,      // plectrum attack transient level
    pre_hp_hz: f32,
    pre_mid_db: f32,
    drive_mul: f32,
    cab_box_cut_db: f32, // 380 Hz boxiness scoop
    cab_mid_hz: f32,
    cab_mid_db: f32,
    cab_pres_db: f32,    // 2.45 kHz SM57 bite
    cab_lp_hz: f32,
    spring_wet: f32,
    vibrato_depth: f32,  // semitones
}

impl GuitarRigSpec {
    fn from_bank(bank: u8) -> Self {
        match bank % 6 {
            // 0: Marshall Crunch (Humbucker)
            0 => Self {
                pickup_pos: 0.21,
                coil_width: 0.044,
                double_track: 0.85,
                sust_floor: 0.44,
                pick_bite: 0.72,
                pre_hp_hz: 90.0,
                pre_mid_db: 4.8,
                drive_mul: 2.35,
                cab_box_cut_db: -5.4,
                cab_mid_hz: 1180.0,
                cab_mid_db: 3.4,
                cab_pres_db: 4.0,
                cab_lp_hz: 4450.0,
                spring_wet: 0.08,
                vibrato_depth: 0.032,
            },
            // 1: Singing Tube Lead (Les Paul)
            1 => Self {
                pickup_pos: 0.26,
                coil_width: 0.050,
                double_track: 0.65,
                sust_floor: 0.58,
                pick_bite: 0.58,
                pre_hp_hz: 86.0,
                pre_mid_db: 5.8,
                drive_mul: 2.95,
                cab_box_cut_db: -4.8,
                cab_mid_hz: 960.0,
                cab_mid_db: 4.4,
                cab_pres_db: 3.6,
                cab_lp_hz: 4100.0,
                spring_wet: 0.14,
                vibrato_depth: 0.068,
            },
            // 2: Clean Telecaster Twang
            2 => Self {
                pickup_pos: 0.145,
                coil_width: 0.015,
                double_track: 0.22,
                sust_floor: 0.30,
                pick_bite: 0.85,
                pre_hp_hz: 78.0,
                pre_mid_db: 1.6,
                drive_mul: 0.72,
                cab_box_cut_db: -4.2,
                cab_mid_hz: 1350.0,
                cab_mid_db: 1.8,
                cab_pres_db: 4.4,
                cab_lp_hz: 5300.0,
                spring_wet: 0.20,
                vibrato_depth: 0.022,
            },
            // 3: Jazz Hollowbody (Neck)
            3 => Self {
                pickup_pos: 0.31,
                coil_width: 0.058,
                double_track: 0.15,
                sust_floor: 0.26,
                pick_bite: 0.38,
                pre_hp_hz: 72.0,
                pre_mid_db: 2.2,
                drive_mul: 0.60,
                cab_box_cut_db: -2.6,
                cab_mid_hz: 620.0,
                cab_mid_db: 2.4,
                cab_pres_db: 1.4,
                cab_lp_hz: 3200.0,
                spring_wet: 0.14,
                vibrato_depth: 0.018,
            },
            // 4: Surf Spring Strat
            4 => Self {
                pickup_pos: 0.18,
                coil_width: 0.018,
                double_track: 0.28,
                sust_floor: 0.32,
                pick_bite: 0.80,
                pre_hp_hz: 82.0,
                pre_mid_db: 1.2,
                drive_mul: 0.94,
                cab_box_cut_db: -4.4,
                cab_mid_hz: 1220.0,
                cab_mid_db: 1.4,
                cab_pres_db: 3.8,
                cab_lp_hz: 5000.0,
                spring_wet: 0.42,
                vibrato_depth: 0.028,
            },
            // 5: Palm-Mute Metal Stack
            _ => Self {
                pickup_pos: 0.165,
                coil_width: 0.038,
                double_track: 0.92,
                sust_floor: 0.48,
                pick_bite: 0.94,
                pre_hp_hz: 112.0,
                pre_mid_db: 5.2,
                drive_mul: 3.45,
                cab_box_cut_db: -6.4,
                cab_mid_hz: 1100.0,
                cab_mid_db: 2.8,
                cab_pres_db: 4.8,
                cab_lp_hz: 4650.0,
                spring_wet: 0.05,
                vibrato_depth: 0.028,
            },
        }
    }
}

#[derive(Debug, Clone)]
struct StringVoice {
    active: bool,
    gate: bool,
    note: u8,
    freq: f32,
    vel: f32,
    age: u64,
    age_s: f32,
    rel_s: f32,
    phase_l: f32,
    phase_r: f32,
    harm_weights_l: [f32; MAX_HARM],
    harm_weights_r: [f32; MAX_HARM],
    harm_phase_cos: [f32; MAX_HARM],
    harm_phase_sin: [f32; MAX_HARM],
    pick_bp: Biquad,
    body_bp: Biquad,
    sust_env: f32,
    pan: f32,
}

impl StringVoice {
    fn new(idx: usize) -> Self {
        let mut h_cos = [1.0_f32; MAX_HARM];
        let mut h_sin = [0.0_f32; MAX_HARM];
        // Spread harmonic initial phases slightly for natural acoustic warmth (keeps fundamental at 0 deg)
        for k in 1..MAX_HARM {
            let phi = ((idx as f32 * 0.71) + (k as f32 * 1.19)) * 0.85;
            let (s, c) = phi.sin_cos();
            h_cos[k] = c;
            h_sin[k] = s;
        }
        Self {
            active: false,
            gate: false,
            note: 60,
            freq: 261.6256,
            vel: 0.0,
            age: 0,
            age_s: 0.0,
            rel_s: 0.0,
            phase_l: 0.0,
            phase_r: 0.0,
            harm_weights_l: [0.0; MAX_HARM],
            harm_weights_r: [0.0; MAX_HARM],
            harm_phase_cos: h_cos,
            harm_phase_sin: h_sin,
            pick_bp: Biquad::default(),
            body_bp: Biquad::default(),
            sust_env: 0.0,
            pan: if idx % 2 == 0 { -0.14 } else { 0.14 },
        }
    }

    fn reset(&mut self) {
        self.active = false;
        self.gate = false;
        self.age_s = 0.0;
        self.rel_s = 0.0;
        self.sust_env = 0.0;
        self.pick_bp.reset();
        self.body_bp.reset();
    }

    fn trigger(
        &mut self,
        note: u8,
        vel: f32,
        sr: f32,
        rig: &GuitarRigSpec,
        rng: &mut Xorshift32,
        age: u64,
    ) {
        self.active = true;
        self.gate = true;
        self.note = note;
        self.freq = midi_to_hz(note as f32).clamp(55.0, 2200.0);
        self.vel = vel.clamp(0.08, 1.0);
        self.age = age;
        self.age_s = 0.0;
        self.rel_s = 0.0;
        self.phase_l = rng.next_f32() * 0.15;
        self.phase_r = (self.phase_l + 0.19).fract();
        self.sust_env = 1.0;

        self.pick_bp.set_bp(sr, 2600.0 + self.vel * 900.0, 1.35);
        self.body_bp.set_bp(sr, 185.0, 1.15);

        let x_l = rig.pickup_pos;
        let x_r = (rig.pickup_pos + 0.026).clamp(0.10, 0.38);
        for k_idx in 0..MAX_HARM {
            let k = (k_idx + 1) as f32;
            let raw_slope = 1.0 / k.powf(0.82);

            let comb_l = (PI * k * x_l).sin().abs().max(0.09);
            let comb_r = (PI * k * x_r).sin().abs().max(0.09);
            let arg_c = PI * k * rig.coil_width;
            let coil_roll = if arg_c > 0.02 { (arg_c.sin() / arg_c).abs().max(0.15) } else { 1.0 };

            self.harm_weights_l[k_idx] = raw_slope * comb_l * coil_roll;
            self.harm_weights_r[k_idx] = raw_slope * comb_r * coil_roll;
        }
    }

    #[inline]
    fn process_stereo(
        &mut self,
        sr: f32,
        rig: &GuitarRigSpec,
        morph: f32,
        decay: f32,
        release: f32,
        rng: &mut Xorshift32,
    ) -> (f32, f32) {
        if !self.active {
            return (0.0, 0.0);
        }
        let dt = 1.0 / sr;
        self.age_s += dt;

        // Authentic pick pull (+14¢ decaying cleanly in ~18ms) + delayed finger vibrato (>240ms)
        let pull_semi = 0.14 * (-self.age_s / 0.014).exp();
        let vib_onset = ((self.age_s - 0.24) / 0.28).clamp(0.0, 1.0);
        let vib_semi = rig.vibrato_depth
            * (0.35 + morph * 0.90)
            * vib_onset
            * (self.age_s * 5.25 * TAU).sin();

        let base_freq = self.freq * 2.0_f32.powf((pull_semi + vib_semi) / 12.0);

        // Symmetrical -1.4¢ L / +1.4¢ R double-tracking when rock doubling is active (net 0.00¢ center pitch!)
        let dt_spread_cents = 1.4 * rig.double_track;
        let f_l = base_freq * 2.0_f32.powf(-dt_spread_cents / 1200.0);
        let f_r = base_freq * 2.0_f32.powf(dt_spread_cents / 1200.0);

        self.phase_l = (self.phase_l + f_l * dt).fract();
        self.phase_r = (self.phase_r + f_r * dt).fract();

        // String sustain evolution: NEVER dies to zero while held (`sust_env` approaches `sust_floor`)!
        if self.gate {
            let dec_s = (0.35 + decay.clamp(0.05, 1.8) * 1.4).clamp(0.35, 3.2);
            let coef = one_pole_coeff(1.0 / dec_s, sr);
            self.sust_env += coef * (rig.sust_floor - self.sust_env);
        } else {
            self.rel_s += dt;
            let rel_s = release.clamp(0.04, 1.6);
            self.sust_env *= (-dt / (rel_s * 0.55 + 0.04)).exp();
            if self.sust_env < 0.0005 && self.rel_s > 0.04 {
                self.active = false;
                return (0.0, 0.0);
            }
        }

        // Upper harmonics decay faster after initial pick snap, settling at warm sustained timbre
        let bright_trans = (-self.age_s / 0.24).exp();
        let nyq_limit = sr * 0.43;

        let (s1_l, c1_l) = (self.phase_l * TAU).sin_cos();
        let (s1_r, c1_r) = (self.phase_r * TAU).sin_cos();

        let mut sc_l = s1_l;
        let mut cc_l = c1_l;
        let mut sc_r = s1_r;
        let mut cc_r = c1_r;

        let mut sum_l = 0.0_f32;
        let mut sum_r = 0.0_f32;

        for k_idx in 0..MAX_HARM {
            let kf = (k_idx + 1) as f32;
            if base_freq * kf >= nyq_limit {
                break;
            }
            // Anti-aliasing fade near Nyquist
            let nyq_fade = ((nyq_limit - base_freq * kf) / (base_freq * 2.0).max(200.0)).clamp(0.0, 1.0);
            let h_sust = 0.22 + 0.78 * (bright_trans.powf(0.45 + kf * 0.22));
            let w_scale = self.sust_env * h_sust * nyq_fade;

            let wl = self.harm_weights_l[k_idx] * w_scale;
            let wr = self.harm_weights_r[k_idx] * w_scale;

            let wave_l = sc_l * self.harm_phase_cos[k_idx] + cc_l * self.harm_phase_sin[k_idx];
            let wave_r = sc_r * self.harm_phase_cos[k_idx] + cc_r * self.harm_phase_sin[k_idx];

            sum_l += wave_l * wl;
            sum_r += wave_r * wr;

            let next_sl = sc_l * c1_l + cc_l * s1_l;
            let next_cl = cc_l * c1_l - sc_l * s1_l;
            sc_l = next_sl;
            cc_l = next_cl;

            let next_sr = sc_r * c1_r + cc_r * s1_r;
            let next_cr = cc_r * c1_r - sc_r * s1_r;
            sc_r = next_sr;
            cc_r = next_cr;
        }

        // Plectrum scratch & woody palm-chunk attack transient (0..18 ms)
        let n = rng.next_bipolar();
        let pick_env = (-self.age_s / 0.009).exp() * rig.pick_bite * self.vel;
        let body_env = (-self.age_s / 0.016).exp() * rig.pick_bite * self.vel;
        let pick_sig = (self.pick_bp.process(n) * pick_env * 0.85
            + self.body_bp.process(n) * body_env * 1.15)
            * 0.55;

        let att = (self.age_s / 0.0018).min(1.0);
        let gain = 0.42 * self.vel * att;
        let out_l = (sum_l + pick_sig) * gain;
        let dbl_mix = rig.double_track;
        let raw_r = sum_l * (1.0 - dbl_mix) + sum_r * dbl_mix;
        let out_r = (raw_r - pick_sig * 0.65) * gain;

        (
            out_l * (1.0 - self.pan * 0.35),
            out_r * (1.0 + self.pan * 0.35),
        )
    }
}

#[derive(Debug, Clone)]
struct AmpChannel {
    in_hp: Biquad,
    pre_mid: Biquad,
    up2x: HalfBandUp2x,
    decim2x: HalfBandDecim2x,
    os_hp1: Biquad,
    os_hp2: Biquad,
    cab_hp: Biquad,
    cab_thump: Biquad,
    cab_box_cut: Biquad,
    cab_mid: Biquad,
    cab_pres: Biquad,
    cab_fizz_cut: Biquad,
    cab_lp1: Biquad,
    cab_lp2: Biquad,
    cab_lp3: Biquad,
    sag_env: f32,
}

impl Default for AmpChannel {
    fn default() -> Self {
        Self {
            in_hp: Biquad::default(),
            pre_mid: Biquad::default(),
            up2x: HalfBandUp2x::new(),
            decim2x: HalfBandDecim2x::new(),
            os_hp1: Biquad::default(),
            os_hp2: Biquad::default(),
            cab_hp: Biquad::default(),
            cab_thump: Biquad::default(),
            cab_box_cut: Biquad::default(),
            cab_mid: Biquad::default(),
            cab_pres: Biquad::default(),
            cab_fizz_cut: Biquad::default(),
            cab_lp1: Biquad::default(),
            cab_lp2: Biquad::default(),
            cab_lp3: Biquad::default(),
            sag_env: 0.0,
        }
    }
}

impl AmpChannel {
    fn reset(&mut self) {
        self.in_hp.reset();
        self.pre_mid.reset();
        self.up2x.reset();
        self.decim2x.reset();
        self.os_hp1.reset();
        self.os_hp2.reset();
        self.cab_hp.reset();
        self.cab_thump.reset();
        self.cab_box_cut.reset();
        self.cab_mid.reset();
        self.cab_pres.reset();
        self.cab_fizz_cut.reset();
        self.cab_lp1.reset();
        self.cab_lp2.reset();
        self.cab_lp3.reset();
        self.sag_env = 0.0;
    }

    fn configure(&mut self, sr: f32, bank: u8, cutoff: f32, resonance: f32) {
        let rig = GuitarRigSpec::from_bank(bank);
        let os_sr = sr * 2.0;

        self.in_hp.set_hp(sr, rig.pre_hp_hz, 0.707);
        self.pre_mid.set_peaking(sr, 860.0, 1.05, rig.pre_mid_db);

        self.os_hp1.set_hp(os_sr, 105.0, 0.707);
        self.os_hp2.set_hp(os_sr, 132.0, 0.707);

        self.cab_hp.set_hp(sr, 82.0, 0.75);
        self.cab_thump.set_peaking(sr, 112.0, 1.15, 4.0);
        self.cab_box_cut.set_peaking(sr, 385.0, 1.10, rig.cab_box_cut_db);
        self.cab_mid.set_peaking(sr, rig.cab_mid_hz, 0.95, rig.cab_mid_db);
        self.cab_pres
            .set_peaking(sr, 2450.0, 1.25, rig.cab_pres_db + resonance * 2.0);
        self.cab_fizz_cut.set_peaking(sr, 3950.0, 1.50, -4.2);

        let cut_scale = (cutoff / 4500.0).clamp(0.32, 1.45);
        let lp_hz = (rig.cab_lp_hz * cut_scale).clamp(680.0, 7400.0);
        // 36 dB/oct brickwall speaker cone rolloff kills harsh upper synth fizz
        self.cab_lp1.set_lp(sr, lp_hz, 0.707);
        self.cab_lp2.set_lp(sr, (lp_hz * 1.06).min(7600.0), 0.80);
        self.cab_lp3.set_lp(sr, (lp_hz * 1.14).min(7900.0), 0.90);
    }

    #[inline]
    fn process(&mut self, sr: f32, x_in: f32, bank: u8, drive: f32, amp_cab: f32) -> f32 {
        let rig = GuitarRigSpec::from_bank(bank);
        let pre = self.pre_mid.process(self.in_hp.process(x_in));

        // Rectifier sag envelope
        self.sag_env += one_pole_coeff(16.0, sr) * (pre.abs() - self.sag_env);
        let sag = 1.0 / (1.0 + self.sag_env * 1.35);
        let g = (0.38 + drive.clamp(0.0, 1.0) * 1.45) * rig.drive_mul * sag;
        let b = bank % 6;

        // 2x Oversampled 3-Stage Cascaded 12AX7 Triode Distortion
        let [u0, u1] = self.up2x.process(pre);
        let mut os_y = [0.0_f32; 2];
        for (i, u) in [u0, u1].into_iter().enumerate() {
            let s1 = ((u * g * 1.7 + 0.14).tanh() - 0.1391) * 0.76;
            let s1h = self.os_hp1.process(s1);
            let s2 = ((s1h * (1.2 + g * 0.92) - 0.18).tanh() + 0.1781) * 0.78;
            let s2h = self.os_hp2.process(s2);
            os_y[i] = if matches!(b, 0 | 1 | 5) {
                soft_tanh(s2h * (1.15 + drive.clamp(0.0, 1.0) * 1.15)) * 0.88
            } else {
                soft_tanh(s2h * 1.02)
            };
        }
        let sat = self.decim2x.process(os_y[0], os_y[1]);

        // 7-band 100% Wet Mic'd 4x12 / Twin Speaker Cabinet
        let mut y = self.cab_hp.process(sat);
        y = self.cab_thump.process(y);
        y = self.cab_box_cut.process(y);
        y = self.cab_mid.process(y);
        y = self.cab_pres.process(y);
        y = self.cab_fizz_cut.process(y);
        y = self.cab_lp1.process(y);
        y = self.cab_lp2.process(y);
        y = self.cab_lp3.process(y);

        y * (0.58 + amp_cab.clamp(0.0, 1.0) * 0.14)
    }
}

#[derive(Debug, Clone)]
pub struct ElectricGuitarSynth {
    sample_rate: f32,
    voices: Vec<StringVoice>,
    rng: Xorshift32,
    age_counter: u64,
    amp_l: AmpChannel,
    amp_r: AmpChannel,
    last_bank: u8,
    last_cutoff_q: u32,
    last_res_q: u32,
    haas_buf: Vec<f32>,
    haas_idx: usize,
    sp_d1: Vec<f32>,
    sp_d2: Vec<f32>,
    sp_d3: Vec<f32>,
    sp_i1: usize,
    sp_i2: usize,
    sp_i3: usize,
    sp_lp: f32,
}

impl ElectricGuitarSynth {
    pub fn new(sample_rate: f32) -> Self {
        let sr = sample_rate.max(8000.0);
        let haas_len = ((sr * 0.005) as usize).max(64);
        let d1 = ((sr * 0.0297) as usize).max(128);
        let d2 = ((sr * 0.0371) as usize).max(128);
        let d3 = ((sr * 0.0413) as usize).max(128);
        let mut s = Self {
            sample_rate: sr,
            voices: (0..MAX_GUITAR_VOICES).map(StringVoice::new).collect(),
            rng: Xorshift32::new(0x5E7A_F01C),
            age_counter: 0,
            amp_l: AmpChannel::default(),
            amp_r: AmpChannel::default(),
            last_bank: 255,
            last_cutoff_q: 0,
            last_res_q: 0,
            haas_buf: vec![0.0; haas_len],
            haas_idx: 0,
            sp_d1: vec![0.0; d1],
            sp_d2: vec![0.0; d2],
            sp_d3: vec![0.0; d3],
            sp_i1: 0,
            sp_i2: 0,
            sp_i3: 0,
            sp_lp: 0.0,
        };
        s.update_filters(0, 4400.0, 0.22);
        s
    }

    pub fn set_sample_rate(&mut self, sample_rate: f32) {
        self.sample_rate = sample_rate.max(8000.0);
        let haas_len = ((self.sample_rate * 0.005) as usize).max(64);
        let d1 = ((self.sample_rate * 0.0297) as usize).max(128);
        let d2 = ((self.sample_rate * 0.0371) as usize).max(128);
        let d3 = ((self.sample_rate * 0.0413) as usize).max(128);
        self.haas_buf.resize(haas_len, 0.0);
        self.sp_d1.resize(d1, 0.0);
        self.sp_d2.resize(d2, 0.0);
        self.sp_d3.resize(d3, 0.0);
        self.last_bank = 255;
        self.reset();
    }

    pub fn reset(&mut self) {
        for v in &mut self.voices {
            v.reset();
        }
        self.amp_l.reset();
        self.amp_r.reset();
        self.haas_buf.fill(0.0);
        self.sp_d1.fill(0.0);
        self.sp_d2.fill(0.0);
        self.sp_d3.fill(0.0);
        self.sp_lp = 0.0;
    }

    fn update_filters(&mut self, bank: u8, cutoff: f32, resonance: f32) {
        let cq = cutoff.round().clamp(100.0, 18_000.0) as u32;
        let rq = (resonance * 100.0).round().clamp(0.0, 100.0) as u32;
        if self.last_bank == bank && self.last_cutoff_q == cq && self.last_res_q == rq {
            return;
        }
        self.last_bank = bank;
        self.last_cutoff_q = cq;
        self.last_res_q = rq;
        self.amp_l.configure(self.sample_rate, bank, cutoff, resonance);
        self.amp_r.configure(self.sample_rate, bank, cutoff, resonance);
    }

    pub fn note_on(
        &mut self,
        note: u8,
        velocity: f32,
        _accent: bool,
        _slide: bool,
        poly: bool,
        bank: u8,
    ) {
        self.age_counter += 1;
        let rig = GuitarRigSpec::from_bank(bank);
        let sr = self.sample_rate;

        if !poly {
            for v in &mut self.voices[1..] {
                v.gate = false;
            }
            self.voices[0].trigger(note, velocity, sr, &rig, &mut self.rng, self.age_counter);
            return;
        }

        let idx = self
            .voices
            .iter()
            .position(|v| v.active && v.note == note)
            .or_else(|| self.voices.iter().position(|v| !v.active))
            .unwrap_or_else(|| {
                self.voices
                    .iter()
                    .enumerate()
                    .min_by_key(|(_, v)| (v.gate as u64 * 1_000_000_000) + v.age)
                    .map(|(i, _)| i)
                    .unwrap_or(0)
            });
        self.voices[idx].trigger(note, velocity, sr, &rig, &mut self.rng, self.age_counter);
    }

    pub fn note_off(&mut self, note: u8) {
        for v in &mut self.voices {
            if v.active && v.gate && v.note == note {
                v.gate = false;
            }
        }
    }

    pub fn all_notes_off(&mut self) {
        for v in &mut self.voices {
            v.gate = false;
        }
    }

    pub fn active_voice_count(&self) -> usize {
        self.voices.iter().filter(|v| v.active).count()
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
        decay: f32,
        release: f32,
        _poly: bool,
        _phaser_mix: f32,
        amp_cab: f32,
    ) -> (f32, f32) {
        let sr = self.sample_rate;
        let b = bank % 6;
        self.update_filters(b, cutoff, resonance);
        let rig = GuitarRigSpec::from_bank(b);

        let mut str_l = 0.0_f32;
        let mut str_r = 0.0_f32;
        for v in &mut self.voices {
            if !v.active {
                continue;
            }
            let (vl, vr) = v.process_stereo(sr, &rig, morph, decay, release, &mut self.rng);
            str_l += vl;
            str_r += vr;
        }

        // Subtle 1.5ms double-track cab-mic offset on R channel for thick stereo rock wall
        let haas_d = ((sr * 0.0015) as usize).clamp(4, self.haas_buf.len() - 1);
        let haas_r = (self.haas_idx + self.haas_buf.len() - haas_d) % self.haas_buf.len();
        let delayed_r = self.haas_buf[haas_r];
        self.haas_buf[self.haas_idx] = str_r;
        self.haas_idx = (self.haas_idx + 1) % self.haas_buf.len();
        let in_r = str_r * (1.0 - rig.double_track * 0.45) + delayed_r * (rig.double_track * 0.45);

        // Dual-Mono 2x Oversampled 12AX7 Preamp + 7-Band 4x12 Cabinet
        let cab_l = self.amp_l.process(sr, str_l, b, drive, amp_cab);
        let cab_r = self.amp_r.process(sr, in_r, b, drive, amp_cab);

        // Vintage Accutronics Spring Reverb Tank
        let sp_in = (cab_l + cab_r) * 0.5 * (0.24 + rig.spring_wet * 0.76);
        let y1 = self.sp_d1[self.sp_i1];
        let y2 = self.sp_d2[self.sp_i2];
        let y3 = self.sp_d3[self.sp_i3];
        let sp_mix = (y1 + y2 - y3) * 0.34;
        self.sp_lp += one_pole_coeff(3200.0, sr) * (sp_mix - self.sp_lp);
        let fb = 0.38 + rig.spring_wet * 0.35;
        self.sp_d1[self.sp_i1] = soft_tanh(sp_in + self.sp_lp * fb);
        self.sp_d2[self.sp_i2] = soft_tanh(sp_in * 0.85 - y1 * fb * 0.72);
        self.sp_d3[self.sp_i3] = soft_tanh(sp_in * 0.72 + y2 * fb * 0.68);
        self.sp_i1 = (self.sp_i1 + 1) % self.sp_d1.len();
        self.sp_i2 = (self.sp_i2 + 1) % self.sp_d2.len();
        self.sp_i3 = (self.sp_i3 + 1) % self.sp_d3.len();

        let wet = rig.spring_wet + morph * 0.08;
        let out_l = (cab_l * 0.92 + cab_r * 0.08 + y1 * wet * 0.38).clamp(-1.2, 1.2);
        let out_r = (cab_r * 0.92 + cab_l * 0.08 + y2 * wet * 0.38).clamp(-1.2, 1.2);
        (soft_tanh(out_l * 0.88), soft_tanh(out_r * 0.88))
    }
}
