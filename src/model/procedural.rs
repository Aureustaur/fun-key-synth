use std::collections::VecDeque;

use super::{
    apply_extra_track_preset, apply_voice_preset, euclidean_rhythm, generate_classic_drum_pattern,
    voice_preset_names, ChordType, ClassicDrumPattern, DrumTrackSeq, DrumVoiceId, LeslieSpeed,
    MelodicTrackSeq, ProceduralStyle, Project, Scale, StepCount, SynthEngine, TrackId,
};

const MOODS: [&str; 8] = [
    "Basement B-3 Jam",
    "CR-78 Lounge Robot",
    "Glitchy Bedroom AI",
    "Accidental Funk",
    "Dusty Tape Ensemble",
    "2AM Acid Noodle",
    "Sleepy Tonewheel Club",
    "Chaotic Synth Gremlin",
];

#[derive(Debug, Clone)]
pub struct ProceduralState {
    pub rng: u32,
    pub bars_elapsed: usize,
    pub swaps_done: usize,
    pub mood_label: String,
    pub last_short_action: String,
    pub action_log: VecDeque<String>,
    pub chord_offsets: [u8; 4],
}

impl Default for ProceduralState {
    fn default() -> Self {
        Self {
            rng: 0xA1B0_75ED,
            bars_elapsed: 0,
            swaps_done: 0,
            mood_label: "Basement B-3 Jam".into(),
            last_short_action: "Ready to jam".into(),
            action_log: VecDeque::from(["AI: standing by to mess with your tracks".to_string()]),
            chord_offsets: [0, 5, 7, 3],
        }
    }
}

impl ProceduralState {
    fn next_u32(&mut self) -> u32 {
        let mut x = self.rng.max(1);
        x ^= x << 13;
        x ^= x >> 17;
        x ^= x << 5;
        self.rng = x;
        x
    }

    fn next_f32(&mut self) -> f32 {
        (self.next_u32() as f32) / (u32::MAX as f32)
    }

    fn range(&mut self, max: usize) -> usize {
        if max == 0 {
            0
        } else {
            (self.next_u32() as usize) % max
        }
    }

    fn chance(&mut self, p: f32) -> bool {
        self.next_f32() < p.clamp(0.0, 1.0)
    }

    fn log(&mut self, msg: impl Into<String>) {
        let s = msg.into();
        self.last_short_action = s.clone();
        self.action_log.push_front(s);
        while self.action_log.len() > 8 {
            self.action_log.pop_back();
        }
    }
}

fn is_locked(proj: &Project, track: TrackId) -> bool {
    track
        .studio_index()
        .map(|i| proj.procedural.track_locks[i])
        .unwrap_or(false)
}

fn is_muted(proj: &Project, track: TrackId) -> bool {
    if track == TrackId::MoogPad {
        proj.mixer.moog_pad_mute
    } else {
        proj.mixer.channels[track.index()].mute
    }
}

fn set_muted(proj: &mut Project, track: TrackId, mute: bool) {
    if track == TrackId::MoogPad {
        proj.mixer.moog_pad_mute = mute;
    } else {
        proj.mixer.channels[track.index()].mute = mute;
    }
}

fn pick_preset_for_track(state: &mut ProceduralState, style: ProceduralStyle, track: TrackId) -> usize {
    let total = voice_preset_names(track).len().max(1);
    let pick_from = |state: &mut ProceduralState, pool: &[usize]| -> usize {
        pool[state.range(pool.len())] % total
    };
    match style {
        ProceduralStyle::VintageOrganCr78 => match track {
            TrackId::Drums => {
                if state.chance(0.75) {
                    pick_from(state, &[24, 25, 26]) // CR-78 Classic, CR-78 Metal Disco, Hammond Auto-Vari
                } else {
                    pick_from(state, &[2, 4, 13, 17, 21])
                }
            }
            TrackId::Moog => {
                if state.chance(0.65) {
                    pick_from(state, &[30, 31, 0, 5, 26]) // Hammond Pedal Bass, CR-78 Tuned, Warm Sub, Upright
                } else {
                    state.range(total)
                }
            }
            TrackId::MoogPad => {
                if state.chance(0.82) {
                    pick_from(state, &[30, 31, 32, 33, 34, 35, 7, 14, 26]) // Hammond B-3s, CR-78 + B-3 Combo, Wurli
                } else {
                    state.range(total)
                }
            }
            TrackId::Monologue => {
                if state.chance(0.76) {
                    pick_from(state, &[30, 31, 32, 2, 24, 26, 29]) // Hammond Perc Lead, Auto-Rhythm, Flute, Sax
                } else {
                    state.range(total)
                }
            }
            TrackId::Tb303 => pick_from(state, &[1, 3, 5, 18]),
            TrackId::Sampler => pick_from(state, &[0, 7, 15, 17]),
            TrackId::MidiOut => 0,
        },
        ProceduralStyle::AcidElectro => match track {
            TrackId::Drums => pick_from(state, &[0, 1, 2, 6, 10, 19, 20, 24, 25]),
            TrackId::Moog => pick_from(state, &[0, 1, 2, 3, 7, 10, 13, 14, 15, 31]),
            TrackId::MoogPad => pick_from(state, &[0, 2, 3, 8, 9, 12, 13, 19, 34]),
            TrackId::Monologue => pick_from(state, &[0, 3, 7, 9, 12, 13, 17, 18, 20, 31]),
            TrackId::Tb303 => state.range(total),
            TrackId::Sampler => pick_from(state, &[1, 3, 10, 14, 16]),
            TrackId::MidiOut => 0,
        },
        ProceduralStyle::LofiChamber => match track {
            TrackId::Drums => pick_from(state, &[3, 11, 13, 14, 17, 21, 24, 26]),
            TrackId::Moog => pick_from(state, &[0, 5, 16, 26, 27, 28, 30]),
            TrackId::MoogPad => pick_from(state, &[1, 7, 14, 21, 22, 23, 24, 25, 27, 30, 33]),
            TrackId::Monologue => pick_from(state, &[1, 14, 22, 24, 25, 26, 27, 29]),
            TrackId::Tb303 => pick_from(state, &[3, 5, 18, 20]),
            TrackId::Sampler => pick_from(state, &[0, 4, 9, 13, 15, 18]),
            TrackId::MidiOut => 0,
        },
        ProceduralStyle::AnythingGoes => {
            // Biased slightly toward fun vintage organ/CR-78 toys alongside everything else
            if state.chance(0.28) {
                pick_preset_for_track(state, ProceduralStyle::VintageOrganCr78, track)
            } else {
                state.range(total)
            }
        }
        ProceduralStyle::UnhingedChaos => state.range(total),
    }
}

fn pick_classic_pattern_for_style(state: &mut ProceduralState, style: ProceduralStyle) -> ClassicDrumPattern {
    let all = &ClassicDrumPattern::ALL;
    match style {
        ProceduralStyle::VintageOrganCr78 => {
            let pool = [
                ClassicDrumPattern::Cr78BossaNova,
                ClassicDrumPattern::Cr78Disco,
                ClassicDrumPattern::Cr78MetalBeat,
                ClassicDrumPattern::Cr78Rock1,
                ClassicDrumPattern::Cr78Samba,
                ClassicDrumPattern::Cr78Swing,
                ClassicDrumPattern::HammondGospel,
                ClassicDrumPattern::HammondLounge,
            ];
            pool[state.range(pool.len())]
        }
        _ => all[state.range(all.len())],
    }
}

fn ensure_steps64(pat: &mut super::Pattern) {
    pat.drums.step_count = StepCount::Steps64;
    for l in &mut pat.drums.lanes {
        l.step_count = StepCount::Steps64;
    }
    for seq in [
        &mut pat.moog,
        &mut pat.moog_pad,
        &mut pat.monologue,
        &mut pat.tb303,
        &mut pat.sampler,
    ] {
        if seq.step_count != StepCount::Steps64 {
            seq.expand_to(StepCount::Steps64);
        }
    }
}

fn build_chord_offsets(state: &mut ProceduralState, style: ProceduralStyle) -> [u8; 4] {
    let presets: &[[u8; 4]] = match style {
        ProceduralStyle::VintageOrganCr78 => &[
            [0, 5, 7, 5],
            [0, 3, 7, 10],
            [0, 5, 10, 7],
            [0, 7, 5, 3],
        ],
        ProceduralStyle::AcidElectro => &[[0, 0, 3, 7], [0, 5, 3, 10], [0, 7, 8, 7]],
        _ => &[
            [0, 5, 7, 3],
            [0, 8, 5, 7],
            [0, 3, 5, 7],
            [0, 7, 10, 5],
        ],
    };
    presets[state.range(presets.len())]
}

fn compose_drums(proj: &mut Project, state: &mut ProceduralState) -> String {
    let style = proj.procedural.style;
    let chaos = proj.procedural.chaos;
    let use_classic = matches!(style, ProceduralStyle::VintageOrganCr78) || state.chance(0.40);
    if use_classic {
        let cpat = pick_classic_pattern_for_style(state, style);
        let mut dseq = generate_classic_drum_pattern(cpat, state.next_u32());
        if chaos > 0.45 {
            // Quirky procedural ghost notes / extra bongo or metal hits
            for lane in 0..8 {
                for step in 0..64 {
                    if state.chance(chaos * 0.07) {
                        dseq.lanes[lane].steps[step].active = !dseq.lanes[lane].steps[step].active;
                        dseq.lanes[lane].steps[step].velocity = 0.55 + state.next_f32() * 0.35;
                    }
                }
            }
        }
        proj.current_pattern_mut().drums = dseq;
        format!("loaded {} groove", cpat.name())
    } else {
        let mut dseq = DrumTrackSeq::default();
        dseq.step_count = StepCount::Steps64;
        for l in &mut dseq.lanes {
            l.step_count = StepCount::Steps64;
            l.clear();
        }
        let kick_pulses = 4 + state.range(5);
        let kick_rot = state.range(4);
        let snare_pulses = 2 + state.range(3);
        let snare_rot = 2 + state.range(3);
        let hat_pulses = 8 + state.range(8);
        let perc_pulses = 3 + state.range(5);

        let k16 = euclidean_rhythm(16, kick_pulses, kick_rot);
        let s16 = euclidean_rhythm(16, snare_pulses, snare_rot);
        let h16 = euclidean_rhythm(16, hat_pulses, state.range(4));
        let p16 = euclidean_rhythm(16, perc_pulses, state.range(8));

        for bar in 0..4 {
            let base = bar * 16;
            for i in 0..16 {
                if k16[i] || (i == 0 && state.chance(0.85)) {
                    let st = &mut dseq.lanes[DrumVoiceId::Kick.index()].steps[base + i];
                    st.active = true;
                    st.velocity = if i % 4 == 0 { 0.94 } else { 0.76 };
                    st.accent = i == 0;
                }
                if s16[i] {
                    let lane = if state.chance(0.22 * chaos) {
                        DrumVoiceId::Clap.index()
                    } else {
                        DrumVoiceId::Snare.index()
                    };
                    let st = &mut dseq.lanes[lane].steps[base + i];
                    st.active = true;
                    st.velocity = 0.82;
                    st.accent = i == 4 || i == 12;
                }
                if h16[i] {
                    let lane = if i % 4 == 2 && state.chance(0.35) {
                        DrumVoiceId::OpenHat.index()
                    } else {
                        DrumVoiceId::ClosedHat.index()
                    };
                    let st = &mut dseq.lanes[lane].steps[base + i];
                    st.active = true;
                    st.velocity = 0.50 + state.next_f32() * 0.25;
                }
                if p16[i] {
                    let lane = [DrumVoiceId::CowbellRim, DrumVoiceId::Tom, DrumVoiceId::Clap]
                        [state.range(3)]
                    .index();
                    let st = &mut dseq.lanes[lane].steps[base + i];
                    st.active = true;
                    st.velocity = 0.62;
                }
            }
        }
        proj.current_pattern_mut().drums = dseq;
        format!("cooked Euclidean beat ({kick_pulses}k/{snare_pulses}s/{hat_pulses}h)")
    }
}

fn compose_melodic_tracks_from_state(proj: &mut Project, state: &mut ProceduralState) {
    let root = proj.root_note % 12;
    let scale = proj.scale;
    let chaos = proj.procedural.chaos;
    let offsets = state.chord_offsets;

    let mut bass_seq = MelodicTrackSeq::new(StepCount::Steps64);
    let mut pad_seq = MelodicTrackSeq::new(StepCount::Steps64);
    let mut lead_seq = MelodicTrackSeq::new(StepCount::Steps64);
    let mut acid_seq = MelodicTrackSeq::new(StepCount::Steps64);
    let mut samp_seq = MelodicTrackSeq::new(StepCount::Steps64);

    let drums_snapshot = proj.current_pattern().drums.clone();
    let scale_high = scale.notes_in_range(root, 60, 84);
    let mut walk_idx = state.range(scale_high.len().max(1));

    for bar in 0..4 {
        let base = bar * 16;
        let deg_off = offsets[bar % 4];
        let chord_root = 48 + root + deg_off;
        let bass_root = (36 + root + deg_off).clamp(28, 52);
        let chord_type = if deg_off == 0 || deg_off == 5 || deg_off == 7 {
            if matches!(scale, Scale::Major | Scale::Lydian | Scale::Mixolydian) {
                if deg_off == 7 { ChordType::Dom7 } else { ChordType::Major7 }
            } else {
                ChordType::Minor7
            }
        } else {
            ChordType::Minor9
        };

        // Bass follows kick + syncopated fifth/octave jumps
        for i in 0..16 {
            let kick_hit = drums_snapshot.lanes[0].steps[base + i].active;
            if kick_hit || (i % 4 == 2 && state.chance(0.32 + chaos * 0.25)) {
                let st = &mut bass_seq.steps[base + i];
                st.active = true;
                let mut note = bass_root;
                if i % 8 == 6 && state.chance(0.55) {
                    note += 7;
                } else if i % 4 == 2 && state.chance(0.45) {
                    note += 12;
                } else if chaos > 0.65 && state.chance(0.18) {
                    note = note.saturating_add(3);
                }
                st.note = scale.quantize(root, note.clamp(28, 60));
                st.velocity = if i == 0 { 0.94 } else { 0.78 };
                st.gate = if i % 4 == 0 { 1.4 } else { 0.85 };
                st.accent = i == 0;
            }
        }

        // Chords / Hammond Organ comping
        let comp_hits: &[usize] = match state.range(3) {
            0 => &[0, 6, 10],
            1 => &[0, 8, 12],
            _ => &[0, 3, 10, 14],
        };
        for &h in comp_hits {
            let st = &mut pad_seq.steps[base + h];
            st.active = true;
            st.note = (chord_root + 12).clamp(48, 76);
            st.chord = chord_type;
            st.velocity = if h == 0 { 0.84 } else { 0.70 };
            st.gate = if h == 0 { 4.5 } else { 2.4 };
            st.accent = h == 0;
        }

        // Lead / Arp Markov random walk with call-and-response density
        let bar_density = if bar % 2 == 0 { 0.56 } else { 0.36 };
        for i in 0..16 {
            if (i % 2 == 0 || state.chance(chaos * 0.45)) && state.chance(bar_density) {
                let delta = match state.range(5) {
                    0 => -2isize,
                    1 => -1,
                    2 => 1,
                    3 => 2,
                    _ => 0,
                };
                let nlen = scale_high.len().max(1) as isize;
                walk_idx = ((walk_idx as isize + delta).rem_euclid(nlen)) as usize;
                let mut note = scale_high[walk_idx];
                if chaos > 0.70 && state.chance(0.12) {
                    // Charming "shitty AI" accidental chromatic neighbor!
                    note = note.saturating_add(1).min(90);
                }
                let st = &mut lead_seq.steps[base + i];
                st.active = true;
                st.note = note;
                st.velocity = 0.68 + state.next_f32() * 0.26;
                st.gate = if state.chance(0.25) { 2.0 } else { 0.85 };
                st.slide = state.chance(0.22 * chaos);
                st.accent = i % 4 == 0;
            }
        }

        // 303 Acid sparse bounce
        for i in 0..16 {
            if state.chance(0.24 + chaos * 0.20) {
                let st = &mut acid_seq.steps[base + i];
                st.active = true;
                let n = bass_root + if state.chance(0.30) { 12 } else { 0 };
                st.note = scale.quantize(root, n.clamp(32, 64));
                st.velocity = 0.78;
                st.accent = state.chance(0.35);
                st.slide = state.chance(0.30);
                st.gate = 0.9;
            }
        }

        // Sampler occasional stab
        for &h in &[0usize, 10] {
            if state.chance(0.45) {
                let st = &mut samp_seq.steps[base + h];
                st.active = true;
                st.note = 60 + ((root + deg_off) % 12);
                st.velocity = 0.74;
                st.gate = 2.0;
            }
        }
    }

    let locks = proj.procedural.track_locks;
    let pat = proj.current_pattern_mut();
    if !locks[TrackId::Moog.studio_index().unwrap()] {
        pat.moog = bass_seq;
    }
    if !locks[TrackId::MoogPad.studio_index().unwrap()] {
        pat.moog_pad = pad_seq;
    }
    if !locks[TrackId::Monologue.studio_index().unwrap()] {
        pat.monologue = lead_seq;
    }
    if !locks[TrackId::Tb303.studio_index().unwrap()] {
        pat.tb303 = acid_seq;
    }
    if !locks[TrackId::Sampler.studio_index().unwrap()] {
        pat.sampler = samp_seq;
    }
}

pub fn procedural_start(proj: &mut Project, state: &mut ProceduralState) {
    proj.party_mode = false;
    proj.auto_beat_mode = false;
    state.rng = proj.procedural.seed.max(1);
    state.bars_elapsed = 0;
    state.swaps_done = 0;
    state.mood_label = MOODS[state.range(MOODS.len())].to_string();
    state.chord_offsets = build_chord_offsets(state, proj.procedural.style);
    ensure_steps64(proj.current_pattern_mut());

    if !proj.procedural.remix_existing {
        procedural_compose_fresh(proj, state);
    } else {
        if proj.procedural.auto_pick_instruments {
            let msg = procedural_reroll_band(proj, state);
            state.log(format!("AI ({}) started: {msg}", state.mood_label));
        } else {
            state.log(format!("AI ({}) listening to your tracks...", state.mood_label));
        }
    }
}

pub fn procedural_reroll_band(proj: &mut Project, state: &mut ProceduralState) -> String {
    let style = proj.procedural.style;
    let mut picked = Vec::new();
    for &track in &TrackId::STUDIO_TRACKS {
        if is_locked(proj, track) {
            continue;
        }
        let idx = pick_preset_for_track(state, style, track);
        apply_voice_preset(proj, track, idx);
        let pname = voice_preset_names(track)[idx % voice_preset_names(track).len()];
        picked.push(format!("{}:{pname}", track.short_name()));
    }
    // Also randomly give extra tracks an instrument flavor when unlocked
    let extra_len = proj.extra_tracks.len();
    for i in 0..extra_len {
        let p_idx = pick_preset_for_track(state, style, TrackId::MoogPad);
        apply_extra_track_preset(&mut proj.extra_tracks[i], p_idx);
    }
    state.swaps_done += 1;
    let summary = if picked.is_empty() {
        "all tracks locked — kept your instruments".to_string()
    } else {
        format!("new band -> {}", picked.join(", "))
    };
    state.log(format!("AI: {summary}"));
    summary
}

pub fn procedural_compose_fresh(proj: &mut Project, state: &mut ProceduralState) -> String {
    let style = proj.procedural.style;
    state.chord_offsets = build_chord_offsets(state, style);

    let (min_bpm, max_bpm) = match style {
        ProceduralStyle::VintageOrganCr78 => (98.0_f32, 124.0_f32),
        ProceduralStyle::AcidElectro => (118.0, 138.0),
        ProceduralStyle::LofiChamber => (78.0, 102.0),
        ProceduralStyle::AnythingGoes => (94.0, 132.0),
        ProceduralStyle::UnhingedChaos => (82.0, 148.0),
    };
    proj.bpm = (min_bpm + state.next_f32() * (max_bpm - min_bpm)).round();

    if proj.procedural.auto_pick_instruments {
        let _ = procedural_reroll_band(proj, state);
    }
    let drum_msg = if !is_locked(proj, TrackId::Drums) {
        compose_drums(proj, state)
    } else {
        "kept locked drums".to_string()
    };
    compose_melodic_tracks_from_state(proj, state);

    // Ensure at least Drums & Chords are unmuted
    for &t in &[TrackId::Drums, TrackId::Moog, TrackId::MoogPad, TrackId::Monologue] {
        if !is_locked(proj, t) {
            set_muted(proj, t, false);
        }
    }

    let msg = format!("AI: composed fresh @ {:.0} BPM ({drum_msg})", proj.bpm);
    state.log(msg.clone());
    msg
}

fn mutate_one_track(proj: &mut Project, state: &mut ProceduralState, bar_idx: usize) -> String {
    let chaos = proj.procedural.chaos;
    let style = proj.procedural.style;
    let root = proj.root_note % 12;
    let scale = proj.scale;

    let unlocked: Vec<TrackId> = TrackId::STUDIO_TRACKS
        .iter()
        .copied()
        .filter(|&t| !is_locked(proj, t))
        .collect();
    if unlocked.is_empty() {
        return "AI: everything is locked — just vibing".to_string();
    }

    let choice = unlocked[state.range(unlocked.len())];
    match choice {
        TrackId::Drums => {
            if bar_idx % 4 == 3 && state.chance(0.45) {
                let cpat = pick_classic_pattern_for_style(state, style);
                let fill_src = generate_classic_drum_pattern(cpat, state.next_u32());
                let drums = &mut proj.current_pattern_mut().drums;
                for lane in 0..8 {
                    for s in 48..64 {
                        drums.lanes[lane].steps[s] = fill_src.lanes[lane].steps[s];
                    }
                }
                return format!("AI: spliced {} bar-4 turnaround into Drums", cpat.name());
            }
            let drums = &mut proj.current_pattern_mut().drums;
            let flips = 1 + ((chaos * 4.0) as usize);
            for _ in 0..flips {
                let lane = state.range(8);
                let step = state.range(64);
                let st = &mut drums.lanes[lane].steps[step];
                st.active = !st.active;
                if st.active {
                    st.velocity = 0.52 + state.next_f32() * 0.44;
                    st.accent = step % 16 == 0;
                }
            }
            format!("AI: tweaked {flips} drum steps")
        }
        TrackId::Moog => {
            let seq = &mut proj.current_pattern_mut().moog;
            let len = seq.step_count.as_usize().min(seq.steps.len()).max(1);
            let s = state.range(len);
            let st = &mut seq.steps[s];
            if st.active && state.chance(0.30) {
                st.active = false;
                "AI: gave the bass a breather".to_string()
            } else {
                st.active = true;
                let base = 36 + root + state.chord_offsets[(s / 16) % 4];
                let offset = [0i8, 0, 5, 7, 12, -5][state.range(6)];
                let raw = (base as i16 + offset as i16).clamp(28, 60) as u8;
                st.note = if chaos > 0.72 && state.chance(0.20) {
                    raw // quirky non-scale blue/chromatic passing tone!
                } else {
                    scale.quantize(root, raw)
                };
                st.velocity = 0.72 + state.next_f32() * 0.25;
                st.slide = state.chance(0.25 * chaos);
                "AI: nudged bassline groove".to_string()
            }
        }
        TrackId::MoogPad => {
            // Flip Leslie Slow <-> Fast if Leslie or Hammond is active!
            if (proj.moog_pad.engine == SynthEngine::HammondOrgan || proj.moog_pad.leslie_mix > 0.05)
                && state.chance(0.55)
            {
                proj.moog_pad.leslie_speed = match proj.moog_pad.leslie_speed {
                    LeslieSpeed::Slow => LeslieSpeed::Fast,
                    LeslieSpeed::Fast => LeslieSpeed::Slow,
                    LeslieSpeed::Brake => LeslieSpeed::Fast,
                };
                return format!(
                    "AI: spun Organ Leslie -> {}",
                    proj.moog_pad.leslie_speed.name()
                );
            }
            let seq = &mut proj.current_pattern_mut().moog_pad;
            let len = seq.step_count.as_usize().min(seq.steps.len()).max(1);
            let s = state.range(len);
            let st = &mut seq.steps[s];
            st.active = !st.active || state.chance(0.65);
            let deg = state.chord_offsets[(s / 16) % 4];
            st.note = (60 + root + deg).clamp(48, 78);
            st.chord = [ChordType::Minor7, ChordType::Major7, ChordType::Minor9, ChordType::Dom7]
                [state.range(4)];
            st.gate = 2.0 + state.next_f32() * 3.5;
            st.velocity = 0.62 + state.next_f32() * 0.28;
            "AI: re-comped chord stab".to_string()
        }
        TrackId::Monologue => {
            let seq = &mut proj.current_pattern_mut().monologue;
            let len = seq.step_count.as_usize().min(seq.steps.len()).max(1);
            let notes = scale.notes_in_range(root, 60, 86);
            let edits = 1 + ((chaos * 3.0) as usize);
            let mut weird = false;
            for _ in 0..edits {
                let s = state.range(len);
                let st = &mut seq.steps[s];
                if st.active && state.chance(0.35) {
                    st.active = false;
                } else {
                    st.active = true;
                    let mut n = notes[state.range(notes.len())];
                    if chaos > 0.65 && state.chance(0.22) {
                        n = n.saturating_add(1).min(92);
                        weird = true;
                    }
                    st.note = n;
                    st.velocity = 0.64 + state.next_f32() * 0.32;
                    st.slide = state.chance(0.20);
                }
            }
            if weird {
                "AI: oops, slipped a wonky blue note into Lead".to_string()
            } else {
                format!("AI: improvised {edits} lead notes")
            }
        }
        TrackId::Tb303 => {
            let seq = &mut proj.current_pattern_mut().tb303;
            let len = seq.step_count.as_usize().min(seq.steps.len()).max(1);
            let s = state.range(len);
            let st = &mut seq.steps[s];
            st.active = !st.active || state.chance(0.55);
            st.note = scale.quantize(root, (36 + root + [0, 3, 7, 10, 12][state.range(5)]).clamp(30, 65));
            st.accent = state.chance(0.45);
            st.slide = state.chance(0.35);
            proj.tb303.cutoff = (proj.tb303.cutoff * (0.86 + state.next_f32() * 0.30)).clamp(180.0, 2600.0);
            proj.tb303.resonance = (proj.tb303.resonance + (state.next_f32() - 0.5) * 0.14).clamp(0.15, 0.90);
            "AI: squelched the 303 filter".to_string()
        }
        TrackId::Sampler => {
            let seq = &mut proj.current_pattern_mut().sampler;
            let len = seq.step_count.as_usize().min(seq.steps.len()).max(1);
            let s = state.range(len);
            let st = &mut seq.steps[s];
            st.active = !st.active;
            st.note = 60 + ((root + state.chord_offsets[(s / 16) % 4]) % 12);
            st.velocity = 0.65 + state.next_f32() * 0.25;
            "AI: flipped a sampler chop".to_string()
        }
        TrackId::MidiOut => "AI: checked MIDI out".to_string(),
    }
}

pub fn procedural_tick_bar(proj: &mut Project, state: &mut ProceduralState, bar_idx: usize) -> String {
    state.bars_elapsed = state.bars_elapsed.saturating_add(1);
    ensure_steps64(proj.current_pattern_mut());

    let chaos = proj.procedural.chaos;
    let style = proj.procedural.style;
    let swap_every = proj.procedural.swap_every_bars.max(1) as usize;

    // 1. Periodic instrument / classic drum kit swap on unlocked tracks
    if proj.procedural.auto_pick_instruments && state.bars_elapsed % swap_every == 0 {
        let unlocked: Vec<TrackId> = TrackId::STUDIO_TRACKS
            .iter()
            .copied()
            .filter(|&t| !is_locked(proj, t))
            .collect();
        if !unlocked.is_empty() {
            let track = unlocked[state.range(unlocked.len())];
            let idx = pick_preset_for_track(state, style, track);
            apply_voice_preset(proj, track, idx);
            let pname = voice_preset_names(track)[idx % voice_preset_names(track).len()];
            state.swaps_done += 1;

            // Occasionally also drop in a fresh Classic CR-78 / Hammond pattern when Drums swaps!
            if track == TrackId::Drums && (idx >= 24 || state.chance(0.45)) {
                let dmsg = compose_drums(proj, state);
                let msg = format!("AI: swapped Drums -> {pname} & {dmsg}");
                state.log(msg.clone());
                return msg;
            }

            let leslie_note = if track == TrackId::MoogPad && proj.moog_pad.leslie_mix > 0.05 {
                format!(" (Leslie {})", proj.moog_pad.leslie_speed.short_name())
            } else {
                String::new()
            };
            let msg = format!("AI: swapped {} -> {pname}{leslie_note}", track.role_name());
            state.log(msg.clone());
            return msg;
        }
    }

    // 2. Periodic arrangement mute/unmute move (every 4 bars, keep >= 2 tracks active)
    if state.bars_elapsed % 4 == 0 && state.chance(0.45 + chaos * 0.35) {
        let unlocked: Vec<TrackId> = TrackId::STUDIO_TRACKS
            .iter()
            .copied()
            .filter(|&t| !is_locked(proj, t))
            .collect();
        if !unlocked.is_empty() {
            let unmuted_count = TrackId::STUDIO_TRACKS
                .iter()
                .filter(|&&t| !is_muted(proj, t))
                .count();
            let target = unlocked[state.range(unlocked.len())];
            let currently_muted = is_muted(proj, target);
            if currently_muted {
                set_muted(proj, target, false);
                let msg = format!("AI: brought {} back into the mix", target.role_name());
                state.log(msg.clone());
                return msg;
            } else if unmuted_count > 2 {
                set_muted(proj, target, true);
                let msg = format!("AI: dropped out {} for a little break", target.role_name());
                state.log(msg.clone());
                return msg;
            }
        }
    }

    // 3. Subtle FX / tempo / key-drift antics at higher chaos
    if chaos > 0.68 && state.bars_elapsed % 8 == 0 && state.chance(0.40) {
        let nudge = [-2.0_f32, -1.0, 1.0, 2.0][state.range(4)];
        proj.bpm = (proj.bpm + nudge).clamp(72.0, 156.0);
        let msg = format!("AI: nudged tempo to {:.0} BPM", proj.bpm);
        state.log(msg.clone());
        return msg;
    }

    // 4. Musical + quirky pattern mutation
    let msg = mutate_one_track(proj, state, bar_idx);
    state.log(msg.clone());
    msg
}

pub fn procedural_mutate_now(proj: &mut Project, state: &mut ProceduralState) -> String {
    ensure_steps64(proj.current_pattern_mut());
    let m1 = mutate_one_track(proj, state, state.bars_elapsed);
    let m2 = mutate_one_track(proj, state, state.bars_elapsed + 1);
    let msg = if m1 == m2 {
        m1
    } else {
        format!("{m1} • {}", m2.trim_start_matches("AI: "))
    };
    state.log(msg.clone());
    msg
}
