use std::f32::consts::TAU;

use crate::model::{midi_to_hz, Arp2600Params};

use super::{
    one_pole_coeff, osc_analog_pulse, osc_analog_saw, osc_tri_aa, soft_ceiling, soft_tanh, AdsrEnv,
    AmpCabSim, AnalogDrift, MoogLadderFilter, StereoPhaser, Xorshift32,
};

const MAX_ARP_VOICES: usize = 4;

#[derive(Debug, Clone)]
struct ArEnv {
    gate: bool,
    level: f32,
}

impl ArEnv {
    fn new() -> Self {
        Self {
            gate: false,
            level: 0.0,
        }
    }

    fn trigger(&mut self) {
        self.gate = true;
    }

    fn release(&mut self) {
        self.gate = false;
    }

    #[inline]
    fn next(&mut self, sr: f32, attack_s: f32, release_s: f32) -> f32 {
        if self.gate {
            let coeff = 1.0 - (-2.2 / (attack_s.max(0.001) * sr)).exp();
            self.level += coeff * (1.05 - self.level);
            self.level = self.level.min(1.0);
        } else {
            let coeff = 1.0 - (-4.2 / (release_s.max(0.004) * sr)).exp();
            self.level += coeff * (-0.002 - self.level);
            if self.level < 0.0002 {
                self.level = 0.0;
            }
        }
        self.level.max(0.0)
    }
}

#[derive(Debug, Clone)]
struct AllpassStage {
    buf: Vec<f32>,
    pos: usize,
    gain: f32,
}

impl AllpassStage {
    fn new(len: usize, gain: f32) -> Self {
        Self {
            buf: vec![0.0; len.max(4)],
            pos: 0,
            gain,
        }
    }

    fn resize(&mut self, len: usize) {
        self.buf.resize(len.max(4), 0.0);
        self.buf.fill(0.0);
        self.pos = 0;
    }

    #[inline]
    fn process(&mut self, input: f32) -> f32 {
        let delayed = self.buf[self.pos];
        let v = input - self.gain * delayed;
        self.buf[self.pos] = v;
        self.pos = (self.pos + 1) % self.buf.len();
        delayed + self.gain * v
    }
}

/// Dispersive mechanical Spring Reverb tank (4 cascaded Schroeder allpass diffusers +
/// 2 coupled damped spring delay lines with stereo cross-feedback).
#[derive(Debug, Clone)]
struct SpringReverbTank {
    sr: f32,
    ap_l: [AllpassStage; 4],
    ap_r: [AllpassStage; 4],
    spring_a: Vec<f32>,
    spring_b: Vec<f32>,
    pos_a: usize,
    pos_b: usize,
    damp_a: f32,
    damp_b: f32,
    dc_l: f32,
    dc_r: f32,
}

impl SpringReverbTank {
    fn new(sr: f32) -> Self {
        let sr = sr.max(8000.0);
        let ap_lens_l = [
            (0.0017 * sr) as usize,
            (0.0029 * sr) as usize,
            (0.0043 * sr) as usize,
            (0.0061 * sr) as usize,
        ];
        let ap_lens_r = [
            (0.0019 * sr) as usize,
            (0.0031 * sr) as usize,
            (0.0047 * sr) as usize,
            (0.0067 * sr) as usize,
        ];
        Self {
            sr,
            ap_l: [
                AllpassStage::new(ap_lens_l[0], 0.62),
                AllpassStage::new(ap_lens_l[1], 0.58),
                AllpassStage::new(ap_lens_l[2], 0.54),
                AllpassStage::new(ap_lens_l[3], 0.50),
            ],
            ap_r: [
                AllpassStage::new(ap_lens_r[0], 0.62),
                AllpassStage::new(ap_lens_r[1], 0.58),
                AllpassStage::new(ap_lens_r[2], 0.54),
                AllpassStage::new(ap_lens_r[3], 0.50),
            ],
            spring_a: vec![0.0; ((0.0317 * sr) as usize).max(32)],
            spring_b: vec![0.0; ((0.0431 * sr) as usize).max(32)],
            pos_a: 0,
            pos_b: 0,
            damp_a: 0.0,
            damp_b: 0.0,
            dc_l: 0.0,
            dc_r: 0.0,
        }
    }

    fn set_sample_rate(&mut self, sr: f32) {
        let sr = sr.max(8000.0);
        self.sr = sr;
        let l_ms = [0.0017, 0.0029, 0.0043, 0.0061];
        let r_ms = [0.0019, 0.0031, 0.0047, 0.0067];
        for i in 0..4 {
            self.ap_l[i].resize((l_ms[i] * sr) as usize);
            self.ap_r[i].resize((r_ms[i] * sr) as usize);
        }
        self.spring_a.resize(((0.0317 * sr) as usize).max(32), 0.0);
        self.spring_b.resize(((0.0431 * sr) as usize).max(32), 0.0);
        self.spring_a.fill(0.0);
        self.spring_b.fill(0.0);
        self.pos_a = 0;
        self.pos_b = 0;
        self.damp_a = 0.0;
        self.damp_b = 0.0;
        self.dc_l = 0.0;
        self.dc_r = 0.0;
    }

    #[inline]
    fn process(&mut self, in_l: f32, in_r: f32, mix: f32) -> (f32, f32) {
        let amt = mix.clamp(0.0, 1.0);
        if amt <= 0.002 {
            return (in_l, in_r);
        }
        let sr = self.sr;
        let damp_a = one_pole_coeff(4200.0, sr);
        let dc_a = one_pole_coeff(45.0, sr);

        let mut xl = in_l;
        let mut xr = in_r;
        for i in 0..4 {
            xl = self.ap_l[i].process(xl);
            xr = self.ap_r[i].process(xr);
        }

        let ta = self.spring_a[self.pos_a];
        let tb = self.spring_b[self.pos_b];
        self.damp_a += damp_a * (ta - self.damp_a);
        self.damp_b += damp_a * (tb - self.damp_b);

        let fb_a = soft_tanh(xl * 0.55 + self.damp_b * 0.44 + self.damp_a * 0.24);
        let fb_b = soft_tanh(xr * 0.55 + self.damp_a * 0.44 + self.damp_b * 0.24);
        self.spring_a[self.pos_a] = fb_a;
        self.spring_b[self.pos_b] = fb_b;
        self.pos_a = (self.pos_a + 1) % self.spring_a.len();
        self.pos_b = (self.pos_b + 1) % self.spring_b.len();

        let wet_raw_l = self.damp_a * 0.72 + self.damp_b * 0.34;
        let wet_raw_r = self.damp_b * 0.72 + self.damp_a * 0.34;
        self.dc_l += dc_a * (wet_raw_l - self.dc_l);
        self.dc_r += dc_a * (wet_raw_r - self.dc_r);
        let wet_l = wet_raw_l - self.dc_l;
        let wet_r = wet_raw_r - self.dc_r;

        (in_l + wet_l * amt * 0.85, in_r + wet_r * amt * 0.85)
    }
}

#[derive(Debug, Clone)]
struct ArpVoice {
    active: bool,
    held: bool,
    note: u8,
    current_midi: f32,
    target_midi: f32,
    current_midi_hi: f32,
    target_midi_hi: f32,
    velocity: f32,
    accent: f32,
    age: u64,
    phase1: f32,
    phase2: f32,
    phase3: f32,
    sh_phase: f32,
    sh_held: f32,
    sh_smooth: f32,
    pink_b0: f32,
    pink_b1: f32,
    pink_b2: f32,
    red_lp: f32,
    prev_srcs: [f32; 8],
    filter: MoogLadderFilter,
    warm_lp: f32,
    dc: f32,
    adsr: AdsrEnv,
    ar: ArEnv,
    thermal: AnalogDrift,
    voice_pan: f32,
}

impl ArpVoice {
    fn new(sr: f32, idx: usize) -> Self {
        const PANS: [f32; MAX_ARP_VOICES] = [-0.28, 0.28, -0.42, 0.42];
        let fi = idx as f32;
        Self {
            active: false,
            held: false,
            note: 60,
            current_midi: 60.0,
            target_midi: 60.0,
            current_midi_hi: 60.0,
            target_midi_hi: 60.0,
            velocity: 0.85,
            accent: 0.0,
            age: 0,
            phase1: (fi * 0.17).fract(),
            phase2: (fi * 0.31 + 0.19).fract(),
            phase3: (fi * 0.43 + 0.53).fract(),
            sh_phase: (fi * 0.23).fract(),
            sh_held: 0.0,
            sh_smooth: 0.0,
            pink_b0: 0.0,
            pink_b1: 0.0,
            pink_b2: 0.0,
            red_lp: 0.0,
            prev_srcs: [0.0; 8],
            filter: MoogLadderFilter::new(sr),
            warm_lp: 0.0,
            dc: 0.0,
            adsr: AdsrEnv::new(sr),
            ar: ArEnv::new(),
            thermal: AnalogDrift::new(0x2600_0001_u32.wrapping_add(idx as u32 * 131)),
            voice_pan: PANS[idx % MAX_ARP_VOICES],
        }
    }

    fn set_sample_rate(&mut self, sr: f32) {
        self.filter.set_sample_rate(sr);
        self.adsr.set_sample_rate(sr);
    }
}

/// Dedicated ARP 2600 Semi-Modular Analog Synthesizer DSP engine:
/// 3 discrete VCOs with VCO2 hard sync, 4-quadrant diode Ring Modulator,
/// White/Pink/Red noise, S&H + Lag, interactive 8x8 Patch Matrix,
/// ADSR + AR envelopes, 4012/4072 24dB Ladder VCF, 3620 Duophonic split,
/// and dispersive mechanical Spring Reverb tank.
#[derive(Debug, Clone)]
pub struct Arp2600Synth {
    voices: [ArpVoice; MAX_ARP_VOICES],
    held_notes: [u8; 16],
    held_len: usize,
    age_counter: u64,
    sample_rate: f32,
    rng: Xorshift32,
    spring: SpringReverbTank,
    phaser: StereoPhaser,
    amp_cab: AmpCabSim,
}

impl Arp2600Synth {
    pub fn new(sample_rate: f32) -> Self {
        let sr = sample_rate.max(8000.0);
        Self {
            voices: std::array::from_fn(|i| ArpVoice::new(sr, i)),
            held_notes: [0; 16],
            held_len: 0,
            age_counter: 0,
            sample_rate: sr,
            rng: Xorshift32::new(0xA260_0777),
            spring: SpringReverbTank::new(sr),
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
        self.spring.set_sample_rate(sr);
        self.phaser.set_sample_rate(sr);
        self.amp_cab.set_sample_rate(sr);
    }

    fn push_held_note(&mut self, note: u8) {
        if !self.held_notes[..self.held_len].contains(&note) && self.held_len < 16 {
            self.held_notes[self.held_len] = note;
            self.held_len += 1;
        }
    }

    fn remove_held_note(&mut self, note: u8) {
        if let Some(pos) = self.held_notes[..self.held_len].iter().position(|&n| n == note) {
            for i in pos..self.held_len - 1 {
                self.held_notes[i] = self.held_notes[i + 1];
            }
            self.held_len -= 1;
        }
    }

    fn duo_low_high(&self, fallback: u8) -> (u8, u8) {
        if self.held_len == 0 {
            (fallback, fallback)
        } else {
            let mut lo = self.held_notes[0];
            let mut hi = self.held_notes[0];
            for &n in &self.held_notes[1..self.held_len] {
                lo = lo.min(n);
                hi = hi.max(n);
            }
            (lo, hi)
        }
    }

    pub fn note_on(
        &mut self,
        note: u8,
        velocity: f32,
        accent: bool,
        slide: bool,
        params: &Arp2600Params,
    ) {
        self.age_counter = self.age_counter.wrapping_add(1);
        let vel = velocity.clamp(0.05, 1.0);
        let acc = if accent { 0.32 } else { 0.0 };
        self.push_held_note(note);

        if params.voice_mode < 2 {
            // 0 = Mono, 1 = ARP 3620 Duophonic (low key -> VCO1, high key -> VCO2/3)
            for v in &mut self.voices[1..] {
                v.held = false;
                v.adsr.release();
                v.ar.release();
            }
            let (lo, hi) = if params.voice_mode == 1 {
                self.duo_low_high(note)
            } else {
                (note, note)
            };
            let v = &mut self.voices[0];
            let was_active = v.active && v.adsr.is_active();
            v.note = note;
            v.target_midi = lo as f32;
            v.target_midi_hi = hi as f32;
            if !was_active && !slide && params.portamento <= 0.005 {
                v.current_midi = lo as f32;
                v.current_midi_hi = hi as f32;
            }
            v.velocity = vel;
            v.accent = acc;
            v.held = true;
            v.active = true;
            v.age = self.age_counter;
            if !(slide && was_active) {
                v.adsr.trigger();
                v.ar.trigger();
            }
            return;
        }

        // 2 = 4-voice Polyphonic
        let idx = self
            .voices
            .iter()
            .position(|v| v.active && v.note == note)
            .or_else(|| {
                self.voices
                    .iter()
                    .position(|v| !v.active || !v.adsr.is_active())
            })
            .unwrap_or_else(|| {
                self.voices
                    .iter()
                    .enumerate()
                    .min_by_key(|(_, v)| (v.held as u64 * 1_000_000) + v.age)
                    .map(|(i, _)| i)
                    .unwrap_or(0)
            });

        let v = &mut self.voices[idx];
        let was_active = v.active && v.adsr.is_active();
        v.note = note;
        v.target_midi = note as f32;
        v.target_midi_hi = note as f32;
        if !slide {
            v.current_midi = note as f32;
            v.current_midi_hi = note as f32;
        }
        v.velocity = vel;
        v.accent = acc;
        v.held = true;
        v.active = true;
        v.age = self.age_counter;
        if !(slide && was_active) {
            v.adsr.trigger();
            v.ar.trigger();
        }
    }

    pub fn note_off(&mut self, note: u8) {
        self.remove_held_note(note);
        let duo_pair = (self.held_len > 0).then(|| self.duo_low_high(note));
        for (vi, v) in self.voices.iter_mut().enumerate() {
            if v.active && v.held && v.note == note {
                // In Mono/Duo, only release when no keys remain held
                if let Some((lo, hi)) = duo_pair.filter(|_| vi == 0) {
                    v.note = lo;
                    v.target_midi = lo as f32;
                    v.target_midi_hi = hi as f32;
                } else {
                    v.held = false;
                    v.adsr.release();
                    v.ar.release();
                }
            }
        }
        if self.held_len == 0 {
            for v in &mut self.voices {
                if v.held {
                    v.held = false;
                    v.adsr.release();
                    v.ar.release();
                }
            }
        }
    }

    pub fn all_notes_off(&mut self) {
        self.held_len = 0;
        for v in &mut self.voices {
            v.held = false;
            v.adsr.release();
            v.ar.release();
        }
    }

    pub fn active_voice_count(&self) -> usize {
        self.voices
            .iter()
            .filter(|v| v.active && (v.adsr.is_active() || v.ar.level > 0.001))
            .count()
    }

    #[inline]
    pub fn process_stereo(
        &mut self,
        params: &Arp2600Params,
        cutoff_override: Option<f32>,
        res_override: Option<f32>,
        drive_override: Option<f32>,
        phaser_mix: f32,
        amp_cab: f32,
    ) -> (f32, f32) {
        let sr = self.sample_rate;
        let dc_alpha = one_pole_coeff(22.0, sr);
        let is_poly = params.voice_mode >= 2;
        let base_cutoff = cutoff_override.unwrap_or(params.vcf_cutoff);
        let base_res = res_override.unwrap_or(params.vcf_res);
        let base_drive = drive_override.unwrap_or(params.vca_drive);
        let bend_semi = params.pitch_bend.clamp(-1.0, 1.0) * 2.0;

        let mut mix_l = 0.0_f32;
        let mut mix_r = 0.0_f32;
        let mut active_sum = 0.0_f32;

        for (vi, v) in self.voices.iter_mut().enumerate() {
            if !v.active && params.vca_initial_gain <= 0.004 {
                continue;
            }
            if !v.active && vi != 0 {
                continue;
            }

            if params.portamento <= 0.005 {
                v.current_midi = v.target_midi;
                v.current_midi_hi = v.target_midi_hi;
            } else {
                let g_c = 1.0 - (-1.0 / (params.portamento * 0.38 * sr)).exp();
                v.current_midi += g_c * (v.target_midi - v.current_midi);
                v.current_midi_hi += g_c * (v.target_midi_hi - v.current_midi_hi);
            }

            let adsr = v.adsr.next(params.adsr_a, params.adsr_d, params.adsr_s, params.adsr_r);
            let ar = v.ar.next(sr, params.ar_a, params.ar_r);

            if !v.adsr.is_active() && ar <= 0.0005 && params.vca_initial_gain <= 0.004 {
                v.active = false;
                continue;
            }

            // 1. Colored Noise (White -> 3-pole Pink -> Red)
            let white = self.rng.next_bipolar();
            v.pink_b0 = 0.99765 * v.pink_b0 + white * 0.0990460;
            v.pink_b1 = 0.96300 * v.pink_b1 + white * 0.2965164;
            v.pink_b2 = 0.57000 * v.pink_b2 + white * 1.0526913;
            let pink = (v.pink_b0 + v.pink_b1 + v.pink_b2 + white * 0.1848) * 0.25;
            v.red_lp += one_pole_coeff(240.0, sr) * (white - v.red_lp);
            let red = v.red_lp * 2.2;
            let nc = params.noise_color.clamp(0.0, 1.0);
            let noise_sig = if nc < 0.5 {
                white * (1.0 - nc * 2.0) + pink * (nc * 2.0)
            } else {
                pink * (1.0 - (nc - 0.5) * 2.0) + red * ((nc - 0.5) * 2.0)
            };

            // 2. Evaluate 8x8 Interactive Patch Matrix from previous sample sources
            // Sources: 0=VCO3, 1=S&H, 2=NOISE, 3=ADSR, 4=AR, 5=RING, 6=VCO1, 7=VCO2
            let mut dst = [0.0_f32; 8];
            for cord in &params.patch_cords {
                let s_idx = (cord.src as usize).min(7);
                let d_idx = (cord.dst as usize).min(7);
                dst[d_idx] += v.prev_srcs[s_idx] * cord.amount;
            }

            // 3. Sample & Hold + Lag Processor
            v.sh_phase += params.sh_rate.clamp(0.3, 30.0) / sr;
            if v.sh_phase >= 1.0 {
                v.sh_phase -= 1.0;
                let sh_input = if dst[7].abs() > 0.001 { dst[7] } else { noise_sig };
                v.sh_held = sh_input.clamp(-1.0, 1.0);
            }
            let lag_hz = 220.0 * (2.5 / 220.0_f32).powf(params.sh_lag.clamp(0.0, 1.0));
            v.sh_smooth += one_pole_coeff(lag_hz, sr) * (v.sh_held - v.sh_smooth);

            // 4. Discrete VCO 1, VCO 2 (w/ Hard Sync & PWM), VCO 3 (Audio/LFO)
            let therm = v.thermal.next(sr);
            let sh_vco_semi = v.sh_smooth * params.sh_to_vco * 12.0;
            let vco3_lfo_mod = if params.vco3_lfo_mode {
                v.prev_srcs[0] * params.mod_wheel * 3.5
            } else {
                0.0
            };

            let m1 = v.current_midi
                + bend_semi
                + params.vco1_coarse
                + params.vco1_fine
                + therm * 0.014
                + sh_vco_semi
                + vco3_lfo_mod
                + (params.vco1_fm_amt * 6.0 + dst[0] * 7.0) * v.prev_srcs[0];
            let f1 = midi_to_hz(m1).clamp(12.0, sr * 0.42);
            let dt1 = f1 / sr;
            let prev_p1 = v.phase1;
            v.phase1 = (v.phase1 + dt1).fract();
            let p1_wrapped = v.phase1 < prev_p1;

            let base_hi = if params.voice_mode == 1 {
                v.current_midi_hi
            } else {
                v.current_midi
            };
            let m2 = base_hi
                + bend_semi
                + params.vco2_coarse
                + params.vco2_fine
                + therm * 0.018
                + sh_vco_semi
                + vco3_lfo_mod
                + (params.vco2_fm_amt * 6.0 + dst[1] * 7.0) * v.prev_srcs[0];
            let f2 = midi_to_hz(m2).clamp(12.0, sr * 0.42);
            let dt2 = f2 / sr;
            if params.vco2_sync && p1_wrapped {
                v.phase2 = 0.0;
            } else {
                v.phase2 = (v.phase2 + dt2).fract();
            }

            let dt3 = if params.vco3_lfo_mode {
                let lfo_hz = (2.0 * 2.0_f32.powf((params.vco3_coarse + params.vco3_fine) / 6.0))
                    .clamp(0.08, 35.0);
                lfo_hz / sr
            } else {
                let key3 = if params.vco3_kbd_track { base_hi } else { 48.0 };
                let m3 = key3
                    + bend_semi
                    + params.vco3_coarse
                    + params.vco3_fine
                    + dst[3] * 6.0;
                midi_to_hz(m3).clamp(8.0, sr * 0.42) / sr
            };
            v.phase3 = (v.phase3 + dt3).fract();

            let o1_raw = if params.vco1_wave == 0 {
                osc_analog_saw(v.phase1, dt1)
            } else {
                osc_analog_pulse(v.phase1, dt1, 0.5)
            };
            let pw2 = (params.vco2_pw + dst[2] * 0.35).clamp(0.06, 0.94);
            let o2_raw = match params.vco2_wave % 4 {
                0 => osc_analog_saw(v.phase2, dt2),
                1 => osc_analog_pulse(v.phase2, dt2, pw2),
                2 => osc_tri_aa(v.phase2, dt2),
                _ => (v.phase2 * TAU).sin(),
            };
            let o3_raw = match params.vco3_wave % 3 {
                0 => osc_analog_saw(v.phase3, dt3),
                1 => osc_analog_pulse(v.phase3, dt3, 0.5),
                _ => osc_tri_aa(v.phase3, dt3),
            };

            // 5. Four-Quadrant Diode Ring Modulator
            let ring_raw = soft_tanh(o1_raw * o2_raw * 1.85);

            // Store sources for next sample's patchbay routing
            v.prev_srcs = [o3_raw, v.sh_smooth, noise_sig, adsr, ar, ring_raw, o1_raw, o2_raw];

            // 6. Mixer -> 4012 / 4072 VCF
            let vco3_audio = if params.vco3_lfo_mode { 0.0 } else { params.vco3_level };
            let mix_in = (o1_raw * params.vco1_level
                + o2_raw * params.vco2_level
                + o3_raw * vco3_audio
                + ring_raw * params.ring_mod_level
                + noise_sig * params.noise_level)
                * 0.58;
            let pre_gain = 0.72 + base_drive.clamp(0.0, 1.0) * 1.95;
            let driven = 1.65 * soft_tanh((mix_in * pre_gain + 0.06 * mix_in * mix_in) / 1.65);

            let key_oct = ((v.current_midi - 48.0) / 12.0) * params.vcf_kbd_track;
            let mod_oct = params.vcf_adsr_amt * adsr * 4.2
                + params.vcf_ar_amt * ar * 3.8
                + params.sh_to_vcf * v.sh_smooth * 3.2
                + dst[4] * 3.8
                + params.vcf_audio_mod * o2_raw * 1.6;
            let max_cut = if params.vcf_filter_type == 1 {
                11_200.0_f32.min(sr * 0.42)
            } else {
                sr * 0.44
            };
            let cutoff_hz = (base_cutoff * 2.0_f32.powf(key_oct + mod_oct)).clamp(24.0, max_cut);
            let res = (base_res + dst[5] * 0.35).clamp(0.0, 0.96);

            let mut flt = v.filter.process(driven, cutoff_hz, res);
            if params.vcf_filter_type == 1 {
                // 4072 warm vintage 9.5 kHz rolloff + gentle midrange saturation
                v.warm_lp += one_pole_coeff(9200.0, sr) * (flt - v.warm_lp);
                flt = soft_tanh(v.warm_lp * 1.12);
            }

            v.dc += dc_alpha * (flt - v.dc);
            let clean = flt - v.dc;

            // 7. VCA (Initial Gain + ADSR + AR + Patch)
            let vca_gain = (params.vca_initial_gain
                + adsr * params.vca_adsr_amt
                + ar * params.vca_ar_amt
                + dst[6] * 0.75)
                .clamp(0.0, 1.5);
            let vel_scale = if params.vca_initial_gain > 0.05 && !v.active {
                0.75
            } else {
                v.velocity + v.accent * 0.25
            };
            let amp = vca_gain * vel_scale * 0.72;
            active_sum += vca_gain;

            if is_poly {
                let p = (v.voice_pan + 1.0) * 0.5;
                mix_l += clean * amp * (1.0 - p).sqrt() * 1.4142;
                mix_r += clean * amp * p.sqrt() * 1.4142;
            } else {
                mix_l += clean * amp;
                mix_r += clean * amp;
            }
        }

        if is_poly && active_sum > 1.0 {
            let norm = 1.0 / active_sum.powf(0.24);
            mix_l *= norm;
            mix_r *= norm;
        }

        // 8. Mechanical Spring Reverb Tank + Post FX
        (mix_l, mix_r) = self.spring.process(mix_l, mix_r, params.spring_reverb);
        if amp_cab > 0.002 {
            (mix_l, mix_r) = self.amp_cab.process_stereo(mix_l, mix_r, amp_cab);
        }
        if phaser_mix > 0.002 {
            (mix_l, mix_r) = self.phaser.process_stereo(mix_l, mix_r, phaser_mix);
        }

        (
            soft_ceiling(mix_l, 1.55, 0.38),
            soft_ceiling(mix_r, 1.55, 0.38),
        )
    }
}
