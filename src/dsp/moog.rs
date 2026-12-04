use std::f32::consts::TAU;
use std::sync::Arc;

use crate::model::{midi_to_hz, MoogParams, MoogWave, MotionLocks, SynthEngine};

use super::{
    one_pole_coeff, osc_analog_pulse, osc_analog_saw, osc_sub_warm, osc_tri_aa, osc_trisaw,
    soft_ceiling, soft_tanh, AdsrEnv, AmpCabSim, AnalogDrift, Arp2600Synth, CompuRhythmSynth,
    ElectricGuitarSynth, FmSynth, HammondOrganSynth, LeslieRotary, MoogLadderFilter,
    MultiSampleSynth, SoundFontBank, SoundFontSynth, StereoPhaser, WavetableSynth, Xorshift32,
};

const MAX_VOICES: usize = 8;
const VOICE_PANS: [f32; MAX_VOICES] = [-0.42, 0.42, -0.28, 0.28, -0.48, 0.48, -0.18, 0.18];

#[derive(Debug, Clone)]
struct MoogVoice {
    active: bool,
    held: bool,
    slide_active: bool,
    note: u8,
    current_midi: f32,
    target_midi: f32,
    velocity: f32,
    accent: f32,
    age: u64,
    phase1: f32,
    phase2: f32,
    phase3: f32,
    phase1_b: f32,
    phase1_c: f32,
    phase2_b: f32,
    phase3_b: f32,
    sub_phase: f32,
    pwm_phase: f32,
    pitch_env: f32,
    drift_phase: f32,
    drift_rate: f32,
    pitch_tol_cents: f32,
    cutoff_tol: f32,
    env_rate_tol: f32,
    note_age_s: f32,
    voice_pan: f32,
    filter: MoogLadderFilter,
    filter_r: MoogLadderFilter,
    filt_env: AdsrEnv,
    amp_env: AdsrEnv,
    dc_l: f32,
    dc_r: f32,
    side_hp: f32,
    thermal: AnalogDrift,
    pluck_env: f32,
    pluck_lp: f32,
    svt_hp: f32,
    svt_lp: f32,
    svt_dc: f32,
    pink_b0: f32,
    pink_b1: f32,
    pink_b2: f32,
    fb_l: f32,
    fb_r: f32,
    fb_lp_l: f32,
    fb_lp_r: f32,
}

impl MoogVoice {
    fn new(sr: f32, idx: usize) -> Self {
        let fi = idx as f32;
        Self {
            active: false,
            held: false,
            slide_active: false,
            note: 48,
            current_midi: 48.0,
            target_midi: 48.0,
            velocity: 0.8,
            accent: 0.0,
            age: 0,
            phase1: (fi * 0.137).fract(),
            phase2: (fi * 0.293 + 0.19).fract(),
            phase3: (fi * 0.419 + 0.53).fract(),
            phase1_b: (fi * 0.521 + 0.11).fract(),
            phase1_c: (fi * 0.677 + 0.43).fract(),
            phase2_b: (fi * 0.613 + 0.31).fract(),
            phase3_b: (fi * 0.781 + 0.71).fract(),
            sub_phase: (fi * 0.111).fract(),
            pwm_phase: (fi * 0.271).fract(),
            pitch_env: 0.0,
            drift_phase: (fi * 0.37).fract(),
            drift_rate: 0.14 + (fi * 0.029) % 0.21,
            pitch_tol_cents: ((idx as i32 % 5) - 2) as f32 * 1.15,
            cutoff_tol: 0.97 + (fi / (MAX_VOICES as f32 - 1.0)) * 0.06,
            env_rate_tol: 0.95 + (fi / (MAX_VOICES as f32 - 1.0)) * 0.10,
            note_age_s: 0.0,
            voice_pan: VOICE_PANS[idx % MAX_VOICES],
            filter: MoogLadderFilter::new(sr),
            filter_r: MoogLadderFilter::new(sr),
            filt_env: AdsrEnv::new(sr),
            amp_env: AdsrEnv::new(sr),
            dc_l: 0.0,
            dc_r: 0.0,
            side_hp: 0.0,
            thermal: AnalogDrift::new(0x4D4F_4F47_u32.wrapping_add(idx as u32 * 0x1337)),
            pluck_env: 0.0,
            pluck_lp: 0.0,
            svt_hp: 0.0,
            svt_lp: 0.0,
            svt_dc: 0.0,
            pink_b0: 0.0,
            pink_b1: 0.0,
            pink_b2: 0.0,
            fb_l: 0.0,
            fb_r: 0.0,
            fb_lp_l: 0.0,
            fb_lp_r: 0.0,
        }
    }

    fn set_sample_rate(&mut self, sr: f32) {
        self.filter.set_sample_rate(sr);
        self.filter_r.set_sample_rate(sr);
        self.filt_env.set_sample_rate(sr);
        self.amp_env.set_sample_rate(sr);
    }
}

#[derive(Debug, Clone)]
pub struct MoogSynth {
    voices: [MoogVoice; MAX_VOICES],
    lfo_phase: f32,
    rng: Xorshift32,
    age_counter: u64,
    sample_rate: f32,
    motion_cutoff: Option<f32>,
    motion_res: Option<f32>,
    motion_drive: Option<f32>,
    motion_detune: Option<f32>,
    slew_cutoff: f32,
    slew_res: f32,
    slew_drive: f32,
    slew_leslie_mix: f32,
    prev_out_l: f32,
    prev_out_r: f32,
    fade_out_l: f32,
    fade_out_r: f32,
    xfade_rem: usize,
    xfade_total: usize,
    active_engine: SynthEngine,
    fm: FmSynth,
    wt: WavetableSynth,
    ms: MultiSampleSynth,
    sf2: SoundFontSynth,
    organ: HammondOrganSynth,
    compu: CompuRhythmSynth,
    arp2600: Box<Arp2600Synth>,
    guitar: Box<ElectricGuitarSynth>,
    bpm: f32,
    transport_playing: bool,
    phaser: StereoPhaser,
    amp_cab: AmpCabSim,
    leslie: LeslieRotary,
}

impl MoogSynth {
    pub fn new(sample_rate: f32) -> Self {
        let sr = sample_rate.max(8000.0);
        Self {
            voices: std::array::from_fn(|i| MoogVoice::new(sr, i)),
            lfo_phase: 0.0,
            rng: Xorshift32::new(0xA11CE5),
            age_counter: 0,
            sample_rate: sr,
            motion_cutoff: None,
            motion_res: None,
            motion_drive: None,
            motion_detune: None,
            slew_cutoff: 1350.0,
            slew_res: 0.36,
            slew_drive: 0.30,
            slew_leslie_mix: 0.0,
            prev_out_l: 0.0,
            prev_out_r: 0.0,
            fade_out_l: 0.0,
            fade_out_r: 0.0,
            xfade_rem: 0,
            xfade_total: ((sr * 0.025).round() as usize).max(64),
            active_engine: SynthEngine::Analog,
            fm: FmSynth::new(sr),
            wt: WavetableSynth::new(sr),
            ms: MultiSampleSynth::new(sr),
            sf2: SoundFontSynth::new(sr),
            organ: HammondOrganSynth::new(sr),
            compu: CompuRhythmSynth::new(sr),
            arp2600: Box::new(Arp2600Synth::new(sr)),
            guitar: Box::new(ElectricGuitarSynth::new(sr)),
            bpm: 120.0,
            transport_playing: false,
            phaser: StereoPhaser::new(sr),
            amp_cab: AmpCabSim::new(sr),
            leslie: LeslieRotary::new(sr),
        }
    }

    pub fn set_sample_rate(&mut self, sr: f32) {
        self.sample_rate = sr.max(8000.0);
        for v in &mut self.voices {
            v.set_sample_rate(self.sample_rate);
        }
        self.fm.set_sample_rate(self.sample_rate);
        self.wt.set_sample_rate(self.sample_rate);
        self.ms.set_sample_rate(self.sample_rate);
        self.sf2.set_sample_rate(self.sample_rate);
        self.organ.set_sample_rate(self.sample_rate);
        self.compu.set_sample_rate(self.sample_rate);
        self.arp2600.set_sample_rate(self.sample_rate);
        self.guitar.set_sample_rate(self.sample_rate);
        self.phaser.set_sample_rate(self.sample_rate);
        self.amp_cab.set_sample_rate(self.sample_rate);
        self.xfade_total = ((self.sample_rate * 0.025).round() as usize).max(64);
        self.leslie.set_sample_rate(self.sample_rate);
    }

    #[inline]
    fn begin_engine_crossfade(&mut self, next_engine: SynthEngine) {
        self.fade_out_l = self.prev_out_l;
        self.fade_out_r = self.prev_out_r;
        self.xfade_rem = self.xfade_total;
        self.all_notes_off();
        self.active_engine = next_engine;
    }

    pub fn set_soundfont_bank(&mut self, bank: Option<Arc<SoundFontBank>>) -> Option<Arc<SoundFontBank>> {
        self.sf2.set_bank(bank)
    }

    pub fn set_bpm(&mut self, bpm: f32) {
        self.bpm = bpm.clamp(40.0, 260.0);
    }

    pub fn set_transport_playing(&mut self, playing: bool) {
        self.transport_playing = playing;
    }

    pub fn set_motion_locks(&mut self, motion: MotionLocks) {
        self.motion_cutoff = motion.cutoff;
        self.motion_res = motion.resonance;
        self.motion_drive = motion.drive;
        self.motion_detune = motion.shape;
    }

    pub fn clear_motion_locks(&mut self) {
        self.motion_cutoff = None;
        self.motion_res = None;
        self.motion_drive = None;
        self.motion_detune = None;
    }

    pub fn note_on(&mut self, note: u8, velocity: f32, accent: bool, slide: bool, params: &MoogParams) {
        if params.engine != self.active_engine {
            self.begin_engine_crossfade(params.engine);
        }
        match params.engine {
            SynthEngine::FmDx7 => {
                self.fm.note_on(note, velocity, accent, slide, params.poly_mode, params.glide);
                return;
            }
            SynthEngine::Wavetable => {
                self.wt.note_on(note, velocity, accent, slide, params.poly_mode, params.glide);
                return;
            }
            SynthEngine::PhilharmoniaD50 => {
                self.ms.note_on(note, velocity, accent, params.poly_mode, params.engine_bank);
                return;
            }
            SynthEngine::SoundFont => {
                self.sf2.note_on(note, velocity, params.poly_mode, params.engine_bank as usize);
                return;
            }
            SynthEngine::HammondOrgan => {
                self.organ.note_on(note, velocity, accent, params.poly_mode);
                return;
            }
            SynthEngine::CompuRhythm => {
                self.compu.note_on(note, velocity, accent, params.engine_bank);
                return;
            }
            SynthEngine::Arp2600 => {
                self.arp2600.note_on(note, velocity, accent, slide, &params.arp2600);
                return;
            }
            SynthEngine::ElectricGuitar => {
                self.guitar.note_on(note, velocity, accent, slide, params.poly_mode, params.engine_bank);
                return;
            }
            SynthEngine::Analog => {}
        }

        self.age_counter += 1;
        let vel = velocity.clamp(0.05, 1.0);
        let acc = if accent { 0.35 } else { 0.0 };

        if !params.poly_mode {
            // Mono mode: use voice 0, glide from previous pitch, release any other poly voices smoothly
            for v in &mut self.voices[1..] {
                v.held = false;
                v.slide_active = false;
                v.amp_env.release();
                v.filt_env.release();
            }
            let v = &mut self.voices[0];
            let was_active = v.active && v.amp_env.is_active();
            v.note = note;
            v.target_midi = note as f32;
            v.slide_active = slide && was_active;
            if !v.slide_active && params.glide <= 0.005 {
                v.current_midi = note as f32;
            }
            v.velocity = vel;
            v.accent = acc;
            v.held = true;
            v.active = true;
            v.age = self.age_counter;
            if !(slide && was_active) {
                v.note_age_s = 0.0;
                v.filt_env.trigger();
                v.amp_env.trigger();
                v.pitch_env = if params.amp_attack < 0.01 { 1.0 } else { 0.0 };
                v.pluck_env = if params.amp_attack < 0.015 { 1.0 } else { 0.0 };
            }
            return;
        }

        // Poly mode: reuse same note if active, else idle voice, else oldest voice
        let idx = self
            .voices
            .iter()
            .position(|v| v.active && v.note == note)
            .or_else(|| self.voices.iter().position(|v| !v.active || !v.amp_env.is_active()))
            .unwrap_or_else(|| {
                self.voices
                    .iter()
                    .enumerate()
                    .min_by_key(|(_, v)| (v.held as u64 * 1_000_000_000) + v.age)
                    .map(|(i, _)| i)
                    .unwrap_or(0)
            });

        let v = &mut self.voices[idx];
        let was_active = v.active && v.amp_env.is_active();
        v.note = note;
        v.target_midi = note as f32;
        v.slide_active = slide && was_active;
        if !v.slide_active && !slide {
            v.current_midi = note as f32;
        }
        v.velocity = vel;
        v.accent = acc;
        v.held = true;
        v.active = true;
        v.age = self.age_counter;
        if !(slide && was_active) {
            v.note_age_s = 0.0;
            v.filt_env.trigger();
            v.amp_env.trigger();
        }
    }

    pub fn note_off(&mut self, note: u8) {
        for v in &mut self.voices {
            if v.active && v.held && v.note == note {
                v.held = false;
                v.filt_env.release();
                v.amp_env.release();
            }
        }
        self.fm.note_off(note);
        self.wt.note_off(note);
        self.ms.note_off(note);
        self.sf2.note_off(note);
        self.organ.note_off(note);
        self.compu.note_off(note);
        self.arp2600.note_off(note);
        self.guitar.note_off(note);
    }

    pub fn all_notes_off(&mut self) {
        for v in &mut self.voices {
            v.held = false;
            v.filt_env.release();
            v.amp_env.release();
        }
        self.fm.all_notes_off();
        self.wt.all_notes_off();
        self.ms.all_notes_off();
        self.sf2.all_notes_off();
        self.organ.all_notes_off();
        self.compu.all_notes_off();
        self.arp2600.all_notes_off();
        self.guitar.all_notes_off();
    }

    pub fn active_voice_count(&self) -> usize {
        self.voices.iter().filter(|v| v.active && v.amp_env.is_active()).count()
            + self.fm.active_voice_count()
            + self.wt.active_voice_count()
            + self.ms.active_voice_count()
            + self.sf2.active_voice_count()
            + self.organ.active_voice_count()
            + self.compu.active_voice_count()
            + self.arp2600.active_voice_count()
            + self.guitar.active_voice_count()
    }

    #[cfg(test)]
    pub fn current_mono_midi(&self) -> f32 {
        self.voices[0].current_midi
    }

    #[inline]
    pub fn process_sample(&mut self, params: &MoogParams) -> f32 {
        let (l, r) = self.process_stereo(params);
        (l + r) * 0.5
    }

    #[inline]
    pub fn process_stereo(&mut self, params: &MoogParams) -> (f32, f32) {
        let sr = self.sample_rate;
        let target_cutoff = self
            .motion_cutoff
            .map(|n| 35.0 * (16000.0_f32 / 35.0).powf(n.clamp(0.0, 1.0)))
            .unwrap_or(params.cutoff);
        let target_res = self.motion_res.unwrap_or(params.resonance);
        let target_drive = self.motion_drive.unwrap_or(params.drive);
        let detune_scale = self.motion_detune.map(|s| 0.3 + s * 2.0).unwrap_or(1.0);

        let slew = one_pole_coeff(55.0, sr);
        self.slew_cutoff += slew * (target_cutoff - self.slew_cutoff);
        self.slew_res += slew * (target_res - self.slew_res);
        self.slew_drive += slew * (target_drive - self.slew_drive);

        if params.engine != self.active_engine {
            self.begin_engine_crossfade(params.engine);
        }
        match params.engine {
            SynthEngine::FmDx7 => {
                let (l, r) = self.fm.process_stereo(
                    params.engine_bank,
                    params.engine_morph,
                    self.slew_cutoff,
                    self.slew_res,
                    self.slew_drive,
                    params.env_amount,
                    params.amp_attack,
                    params.amp_decay,
                    params.amp_sustain,
                    params.amp_release,
                    params.glide,
                    params.poly_mode,
                    params.phaser_mix,
                    params.amp_cab,
                );
                return self.finalize_output(l, r, params);
            }
            SynthEngine::Wavetable => {
                let (l, r) = self.wt.process_stereo(
                    params.engine_bank,
                    params.engine_morph,
                    self.slew_cutoff,
                    self.slew_res,
                    self.slew_drive,
                    params.env_amount,
                    params.filt_attack,
                    params.filt_decay,
                    params.filt_sustain,
                    params.filt_release,
                    params.amp_attack,
                    params.amp_decay,
                    params.amp_sustain,
                    params.amp_release,
                    params.glide,
                    params.poly_mode,
                    params.phaser_mix,
                    params.amp_cab,
                );
                return self.finalize_output(l, r, params);
            }
            SynthEngine::PhilharmoniaD50 => {
                let (l, r) = self.ms.process_stereo(
                    params.engine_bank,
                    params.engine_morph,
                    self.slew_cutoff,
                    self.slew_res,
                    self.slew_drive,
                    params.amp_attack,
                    params.amp_decay,
                    params.amp_sustain,
                    params.amp_release,
                    params.poly_mode,
                    params.phaser_mix,
                    params.amp_cab,
                );
                return self.finalize_output(l, r, params);
            }
            SynthEngine::SoundFont => {
                let (l, r) = self.sf2.process_stereo(
                    self.slew_cutoff,
                    self.slew_res,
                    self.slew_drive,
                    params.phaser_mix,
                    params.amp_cab,
                );
                return self.finalize_output(l, r, params);
            }
            SynthEngine::HammondOrgan => {
                let (l, r) = self.organ.process_stereo(
                    &params.organ,
                    self.slew_cutoff,
                    self.slew_drive,
                    params.amp_attack,
                    params.amp_release,
                    params.phaser_mix,
                    params.amp_cab,
                );
                return self.finalize_output(l, r, params);
            }
            SynthEngine::CompuRhythm => {
                let (l, r) = self.compu.process_stereo_cr78(
                    params.engine_bank,
                    params.engine_morph,
                    self.slew_cutoff,
                    self.slew_res,
                    self.slew_drive,
                    params.amp_decay,
                    params.phaser_mix,
                    params.amp_cab,
                    &params.cr78,
                    self.bpm,
                    self.transport_playing,
                );
                return self.finalize_output(l, r, params);
            }
            SynthEngine::Arp2600 => {
                let (l, r) = self.arp2600.process_stereo(
                    &params.arp2600,
                    self.motion_cutoff.map(|n| 35.0 * (16000.0_f32 / 35.0).powf(n.clamp(0.0, 1.0))),
                    self.motion_res,
                    self.motion_drive,
                    params.phaser_mix,
                    params.amp_cab,
                );
                return self.finalize_output(l, r, params);
            }
            SynthEngine::ElectricGuitar => {
                let (mut l, mut r) = self.guitar.process_stereo(
                    params.engine_bank,
                    params.engine_morph,
                    self.slew_cutoff,
                    self.slew_res,
                    self.slew_drive,
                    params.amp_decay,
                    params.amp_release,
                    params.poly_mode,
                    params.phaser_mix,
                    params.amp_cab,
                );
                if params.phaser_mix > 0.002 {
                    (l, r) = self.phaser.process_stereo(l, r, params.phaser_mix);
                }
                return self.finalize_output(l, r, params);
            }
            SynthEngine::Analog => {}
        }

        self.lfo_phase = (self.lfo_phase + params.lfo_rate.clamp(0.05, 30.0) / sr).fract();
        let lfo = (self.lfo_phase * TAU).sin();
        let pitch_mod_semi = lfo * params.lfo_to_pitch * 1.5;
        let filt_lfo_oct = lfo * params.lfo_to_filter * 2.2;

        let dc_alpha = one_pole_coeff(20.0, sr);
        let side_hp_alpha = one_pole_coeff(150.0, sr);
        let fb_lp_alpha = one_pole_coeff(3500.0, sr);
        let bend_semi = params.pitch_bend.clamp(-1.0, 1.0) * 2.0;

        let mut mix_l = 0.0_f32;
        let mut mix_r = 0.0_f32;
        let mut poly_env_sum = 0.0_f32;

        for v in &mut self.voices {
            if !v.active {
                continue;
            }
            let eff_glide = if v.slide_active {
                params.glide.max(0.045)
            } else if params.glide_on {
                params.glide
            } else {
                0.0
            };
            if eff_glide <= 0.005 {
                v.current_midi = v.target_midi;
            } else {
                let glide_coeff = 1.0 - (-1.0 / (eff_glide * 0.35 * sr)).exp();
                v.current_midi += glide_coeff * (v.target_midi - v.current_midi);
            }
            v.note_age_s += 1.0 / sr;
            let env_tol = if params.poly_mode { v.env_rate_tol } else { 1.0 };
            let eff_filt_rel = if params.decay_switch { params.filt_release } else { 0.009 };
            let eff_amp_rel = if params.decay_switch { params.amp_release } else { 0.009 };
            let f_env = v.filt_env.next(
                params.filt_attack * env_tol,
                params.filt_decay * env_tol,
                params.filt_sustain,
                eff_filt_rel,
            );
            let a_env = v.amp_env.next(
                params.amp_attack,
                params.amp_decay,
                params.amp_sustain,
                eff_amp_rel,
            );

            if !v.amp_env.is_active() {
                v.active = false;
                continue;
            }

            v.drift_phase = (v.drift_phase + v.drift_rate / sr).fract();
            v.pwm_phase = (v.pwm_phase + (0.34 + v.drift_rate * 0.35) / sr).fract();
            let therm = v.thermal.next(sr);
            let pwm_mod = (v.pwm_phase * TAU).sin() * 0.068 + therm * 0.018;
            let drift_cents = (v.drift_phase * TAU).sin() * 0.85 + therm * 1.65 + v.pitch_tol_cents;

            let pitch_punch = if !params.poly_mode && v.pitch_env > 0.001 {
                v.pitch_env *= (-1.0 / (0.0045 * sr)).exp();
                v.pitch_env * 0.42
            } else {
                0.0
            };

            let vib_bloom = if params.lfo_to_pitch > 0.0 {
                0.25 + 0.75 * ((v.note_age_s - 0.07) / 0.18).clamp(0.0, 1.0)
            } else {
                1.0
            };
            let base_midi = v.current_midi
                + bend_semi
                + pitch_mod_semi * vib_bloom
                + drift_cents * 0.01
                + pitch_punch;

            // Noise source (White or 3-pole Pink)
            let white = self.rng.next_bipolar();
            v.pink_b0 = 0.99765 * v.pink_b0 + white * 0.0990460;
            v.pink_b1 = 0.96300 * v.pink_b1 + white * 0.2965164;
            v.pink_b2 = 0.57000 * v.pink_b2 + white * 1.0526913;
            let pink = (v.pink_b0 + v.pink_b1 + v.pink_b2 + white * 0.1848) * 0.25;
            let noise_raw = if params.noise_pink { pink * 1.35 } else { white };
            let noise = if params.noise_on {
                noise_raw * params.noise_level
            } else {
                0.0
            };

            // Osc 3 (Audio or LO/LFO mode, optional keyboard tracking)
            let d3_cents = params.osc3_detune * detune_scale;
            let dt3 = if params.osc3_lfo_mode {
                let lfo_hz = (0.18
                    * 2.0_f32.powf((params.osc3_octave as f32 + 2.0) * 1.45 + d3_cents / 25.0))
                .clamp(0.1, 35.0);
                lfo_hz / sr
            } else {
                let key3 = if params.osc3_kbd_ctrl { base_midi } else { 48.0 };
                midi_to_hz(key3 + params.osc3_octave as f32 * 12.0 + d3_cents / 100.0)
                    .clamp(16.0, sr * 0.42)
                    / sr
            };
            v.phase3 = (v.phase3 + dt3).fract();
            let o3_raw = sample_moog_wave(params.osc3_wave, v.phase3, dt3, pwm_mod);

            // Minimoog Modulation Bus: Osc 3 / Noise crossfade -> Mod Wheel -> Pitch & Filter
            let mod_sig =
                o3_raw * (1.0 - params.mod_mix.clamp(0.0, 1.0)) + noise_raw * params.mod_mix.clamp(0.0, 1.0);
            let mod_depth = params.mod_wheel.clamp(0.0, 1.0);
            let osc_mod_semi = if params.mod_to_osc {
                mod_sig * mod_depth * 5.0
            } else {
                0.0
            };
            let filt_mod_oct = if params.mod_to_filter {
                mod_sig * mod_depth * 3.0
            } else {
                0.0
            };

            let f1 = midi_to_hz(base_midi + params.osc1_octave as f32 * 12.0 + osc_mod_semi)
                .clamp(16.0, sr * 0.42);
            let d2_cents = params.osc2_detune * detune_scale;
            let f2 = midi_to_hz(
                base_midi + params.osc2_octave as f32 * 12.0 + d2_cents / 100.0 + osc_mod_semi,
            )
            .clamp(16.0, sr * 0.42);

            let dt1 = f1 / sr;
            let dt2 = f2 / sr;
            v.phase1 = (v.phase1 + dt1).fract();
            v.phase2 = (v.phase2 + dt2).fract();

            let o1_lvl = if params.osc1_on { params.osc1_level } else { 0.0 };
            let o2_lvl = if params.osc2_on { params.osc2_level } else { 0.0 };
            let o3_lvl = if params.osc3_on && !params.osc3_lfo_mode {
                params.osc3_level
            } else {
                0.0
            };
            let o1 = sample_moog_wave(params.osc1_wave, v.phase1, dt1, pwm_mod) * o1_lvl;
            let o2 = sample_moog_wave(params.osc2_wave, v.phase2, dt2, pwm_mod) * o2_lvl;
            let o3 = o3_raw * o3_lvl;

            let key_oct = ((v.current_midi - 48.0) / 12.0) * params.key_track;
            let env_oct = (params.env_amount + v.accent * 0.5) * f_env * 4.5;
            let vel_oct = (v.velocity - 0.65) * 1.35;
            let cutoff_hz = self.slew_cutoff
                * v.cutoff_tol
                * (1.0 + therm * 0.018)
                * 2.0_f32.powf(key_oct + env_oct + vel_oct + filt_lfo_oct + filt_mod_oct);
            let pre_gain = 0.65 + self.slew_drive * 1.65;
            let weight_norm = (o1_lvl + o2_lvl + o3_lvl + 0.35).max(1.0).sqrt();
            let fb_amt = params.feedback_overload.clamp(0.0, 1.0) * 1.15;

            if !params.poly_mode {
                // Mono Bass Mode: phase-coherent center sub + wound-string pluck bite + VCO->VCF FM + stereo detune
                let dt_sub = (f1 * 0.5).clamp(16.0, sr * 0.42) / sr;
                v.sub_phase = (v.sub_phase + dt_sub).fract();
                let has_sub_osc = (params.osc2_octave < 0 && o2_lvl > 0.25)
                    || (params.osc3_octave < 0 && o3_lvl > 0.25);
                let sub_gain = if has_sub_osc { 0.16 } else { 0.26 };
                let sub = osc_sub_warm(v.sub_phase) * sub_gain;

                let pluck_bite = if v.pluck_env > 0.0005 {
                    v.pluck_env *= (-1.0 / (0.0068 * sr)).exp();
                    let raw = self.rng.next_bipolar() * 0.55 + o1 * 0.65;
                    let pluck_a = one_pole_coeff(2400.0, sr);
                    v.pluck_lp += pluck_a * (raw - v.pluck_lp);
                    v.pluck_lp * v.pluck_env * (0.14 + v.velocity * 0.14)
                } else {
                    0.0
                };

                let spread = (d2_cents.abs().max(d3_cents.abs()) / 24.0).clamp(0.0, 0.32);
                let in_l = (o1
                    + sub
                    + pluck_bite
                    + o2 * (1.0 + spread)
                    + o3 * (1.0 - spread)
                    + noise)
                    / weight_norm
                    + v.fb_l * fb_amt;
                let in_r = (o1
                    + sub
                    + pluck_bite
                    + o2 * (1.0 - spread)
                    + o3 * (1.0 + spread)
                    + noise)
                    / weight_norm
                    + v.fb_r * fb_amt;

                let asym = (self.slew_drive - 0.55).max(0.0) * 0.14;
                let mix_sum_l = 1.8 * soft_tanh((in_l * pre_gain + asym * in_l * in_l) / 1.8);
                let mix_sum_r = 1.8 * soft_tanh((in_r * pre_gain + asym * in_r * in_r) / 1.8);

                let hold_swell =
                    ((v.note_age_s - 0.14) / 0.35).clamp(0.0, 1.0) * (0.08 + self.slew_drive * 0.09);
                let fm_amt = (0.035 + self.slew_drive * 0.075).min(0.14);
                let bass_cutoff =
                    (cutoff_hz * (1.0 + hold_swell) * (1.0 + o1 * fm_amt)).clamp(28.0, sr * 0.44);

                let fl = v.filter.process(mix_sum_l, bass_cutoff, self.slew_res);
                let fr = v.filter_r.process(mix_sum_r, bass_cutoff, self.slew_res);

                v.dc_l += dc_alpha * (fl - v.dc_l);
                v.dc_r += dc_alpha * (fr - v.dc_r);
                let cl = fl - v.dc_l;
                let cr = fr - v.dc_r;

                v.fb_lp_l += fb_lp_alpha * (cl - v.fb_lp_l);
                v.fb_lp_r += fb_lp_alpha * (cr - v.fb_lp_r);
                v.fb_l = soft_tanh(v.fb_lp_l);
                v.fb_r = soft_tanh(v.fb_lp_r);

                // Lock < 150 Hz bass center mono so club sub hits dead-center
                let mid = (cl + cr) * 0.5;
                let side = (cl - cr) * 0.5;
                v.side_hp += side_hp_alpha * (side - v.side_hp);
                let side_clean = side - v.side_hp;

                // Parallel Ampeg SVT 175-1550 Hz midrange tube purr
                let svt_hp_a = one_pole_coeff(175.0, sr);
                let svt_lp_a = one_pole_coeff(1550.0, sr);
                v.svt_hp += svt_hp_a * (mid - v.svt_hp);
                let mid_hp = mid - v.svt_hp;
                v.svt_lp += svt_lp_a * (mid_hp - v.svt_lp);
                let svt_drive = 1.65 + self.slew_drive * 2.1;
                let svt_raw = soft_tanh(v.svt_lp * svt_drive + 0.18 * v.svt_lp * v.svt_lp);
                v.svt_dc += dc_alpha * (svt_raw - v.svt_dc);
                let svt_purr = svt_raw - v.svt_dc;
                let svt_mix = (0.14 + self.slew_drive * 0.16).clamp(0.14, 0.32);
                let bass_mid = mid * (1.0 - svt_mix * 0.30) + svt_purr * svt_mix;

                let amp = a_env * (v.velocity + v.accent * 0.25) * 0.78;
                mix_l += (bass_mid + side_clean) * amp;
                mix_r += (bass_mid - side_clean) * amp;
            } else {
                // Poly Chord / 7-Oscillator OB-Xa & Jupiter-8 Stereo Unison Mode
                let unison_on = d2_cents.abs() >= 3.0 || d3_cents.abs() >= 3.0;
                let (in_l, in_r) = if unison_on {
                    let spread_d = d2_cents.abs().max(6.0);
                    let f1_b = midi_to_hz(base_midi + params.osc1_octave as f32 * 12.0 + (spread_d * 0.55) / 100.0 + osc_mod_semi)
                        .clamp(16.0, sr * 0.42);
                    let f1_c = midi_to_hz(base_midi + params.osc1_octave as f32 * 12.0 - (spread_d * 0.55) / 100.0 + osc_mod_semi)
                        .clamp(16.0, sr * 0.42);
                    let f2_b = midi_to_hz(
                        base_midi + params.osc2_octave as f32 * 12.0 + (-d2_cents * 1.35) / 100.0 + osc_mod_semi,
                    )
                    .clamp(16.0, sr * 0.42);
                    let f3_b = if params.osc3_lfo_mode {
                        f2
                    } else {
                        let key3 = if params.osc3_kbd_ctrl { base_midi } else { 48.0 };
                        midi_to_hz(
                            key3
                                + params.osc3_octave as f32 * 12.0
                                + (d3_cents * 1.35 + 6.0) / 100.0,
                        )
                        .clamp(16.0, sr * 0.42)
                    };
                    let dt1b = f1_b / sr;
                    let dt1c = f1_c / sr;
                    let dt2b = f2_b / sr;
                    let dt3b = f3_b / sr;
                    v.phase1_b = (v.phase1_b + dt1b).fract();
                    v.phase1_c = (v.phase1_c + dt1c).fract();
                    v.phase2_b = (v.phase2_b + dt2b).fract();
                    v.phase3_b = (v.phase3_b + dt3b).fract();
                    let o1b = sample_moog_wave(params.osc1_wave, v.phase1_b, dt1b, pwm_mod) * o1_lvl;
                    let o1c = sample_moog_wave(params.osc1_wave, v.phase1_c, dt1c, pwm_mod) * o1_lvl;
                    let o2b = sample_moog_wave(params.osc2_wave, v.phase2_b, dt2b, pwm_mod) * o2_lvl;
                    let o3b = sample_moog_wave(params.osc3_wave, v.phase3_b, dt3b, pwm_mod) * o3_lvl;
                    let norm_u = weight_norm * 1.35;
                    let l = (o1 * 0.72 + o1b * 0.65 + o1c * 0.28 + o2 * 0.76 + o2b * 0.34 + o3 * 0.38 + o3b * 0.74 + noise) / norm_u + v.fb_l * fb_amt;
                    let r = (o1 * 0.72 + o1b * 0.28 + o1c * 0.65 + o2 * 0.34 + o2b * 0.76 + o3 * 0.74 + o3b * 0.38 + noise) / norm_u + v.fb_r * fb_amt;
                    (l, r)
                } else {
                    let mono = (o1 + o2 + o3 + noise) / weight_norm;
                    (mono + v.fb_l * fb_amt, mono + v.fb_r * fb_amt)
                };

                let mix_sum_l = 1.8 * soft_tanh(in_l * pre_gain / 1.8);
                let mix_sum_r = 1.8 * soft_tanh(in_r * pre_gain / 1.8);

                // Smooth continuous 12dB OB-Xa / SEM top-end sheen for open poly pads/brass
                let ob_blend = ((self.slew_cutoff - 1100.0) / 900.0).clamp(0.0, 1.0)
                    * ((0.45 - self.slew_res) / 0.25).clamp(0.0, 1.0)
                    * 0.42;
                let fl = v.filter.process_mode(mix_sum_l, cutoff_hz, self.slew_res, ob_blend);
                let fr = v.filter_r.process_mode(mix_sum_r, cutoff_hz, self.slew_res, ob_blend);

                v.dc_l += dc_alpha * (fl - v.dc_l);
                v.dc_r += dc_alpha * (fr - v.dc_r);
                let cl = fl - v.dc_l;
                let cr = fr - v.dc_r;

                v.fb_lp_l += fb_lp_alpha * (cl - v.fb_lp_l);
                v.fb_lp_r += fb_lp_alpha * (cr - v.fb_lp_r);
                v.fb_l = soft_tanh(v.fb_lp_l);
                v.fb_r = soft_tanh(v.fb_lp_r);

                let p = (v.voice_pan + 1.0) * 0.5;
                let pan_l = (1.0 - p).sqrt() * 1.4142;
                let pan_r = p.sqrt() * 1.4142;
                let amp = a_env * (v.velocity + v.accent * 0.25) * 0.62;
                poly_env_sum += a_env;
                mix_l += cl * amp * pan_l;
                mix_r += cr * amp * pan_r;
            }
        }

        if params.poly_mode && poly_env_sum > 1.0 {
            let norm = 1.0 / poly_env_sum.powf(0.22);
            mix_l *= norm;
            mix_r *= norm;
        }

        if params.amp_cab > 0.002 {
            (mix_l, mix_r) = self.amp_cab.process_stereo(mix_l, mix_r, params.amp_cab);
        }
        if params.phaser_mix > 0.002 {
            (mix_l, mix_r) = self.phaser.process_stereo(mix_l, mix_r, params.phaser_mix);
        }

        // Output stage: linear in the normal range, gentle soft-knee ceiling at extremes.
        self.finalize_output(
            soft_ceiling(mix_l, 1.6, 0.4),
            soft_ceiling(mix_r, 1.6, 0.4),
            params,
        )
    }

    #[inline]
    fn finalize_output(&mut self, l: f32, r: f32, params: &MoogParams) -> (f32, f32) {
        let slew = one_pole_coeff(35.0, self.sample_rate);
        self.slew_leslie_mix += slew * (params.leslie_mix.clamp(0.0, 1.0) - self.slew_leslie_mix);
        let (mut ol, mut or) = if self.slew_leslie_mix > 0.002 {
            let horn_bal = if params.engine == SynthEngine::HammondOrgan {
                params.organ.horn_balance
            } else {
                0.5
            };
            let (ll, lr) = self.leslie.process_stereo_balanced(
                l,
                r,
                self.slew_leslie_mix,
                params.leslie_speed,
                horn_bal,
            );
            (soft_ceiling(ll, 1.6, 0.4), soft_ceiling(lr, 1.6, 0.4))
        } else {
            (l, r)
        };
        if self.xfade_rem > 0 && self.xfade_total > 0 {
            let t = self.xfade_rem as f32 / self.xfade_total as f32;
            let new_g = 1.0 - t;
            let old_g = t * (-3.5 * new_g).exp();
            ol = ol * new_g + self.fade_out_l * old_g;
            or = or * new_g + self.fade_out_r * old_g;
            self.xfade_rem -= 1;
        }
        self.prev_out_l = ol;
        self.prev_out_r = or;
        (ol, or)
    }
}

#[inline]
fn sample_moog_wave(wave: MoogWave, phase: f32, dt: f32, pwm_mod: f32) -> f32 {
    match wave {
        MoogWave::Triangle => osc_tri_aa(phase, dt),
        MoogWave::TriSaw => osc_trisaw(phase, dt),
        MoogWave::Saw => osc_analog_saw(phase, dt),
        MoogWave::WidePulse => osc_analog_pulse(phase, dt, (0.35 + pwm_mod).clamp(0.08, 0.92)),
        MoogWave::Square => osc_analog_pulse(phase, dt, (0.50 + pwm_mod).clamp(0.08, 0.92)),
        MoogWave::NarrowPulse => osc_analog_pulse(phase, dt, (0.15 + pwm_mod * 0.6).clamp(0.06, 0.92)),
    }
}
