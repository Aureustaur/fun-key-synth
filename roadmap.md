# Fun Key Synth — Hardware Rack, Emulated Disks & Analog Emulation Roadmap

Inspired by classic studio hardware ("GTA-style" legally distinct tribute designs — unmistakably recognizable panels, knobs, wood cheeks, and switches without infringing trademarks) paired with Fun Key Synth's live multi-layer sequencer and Procedural Play AI.

---

## Phase 1: Hammond B-3 Fix + Interactive Rack Foundation *(Complete)*
- **Hammond B-3 Voicing & Preset Fixes**
  - True 9-drawbar `OrganParams` (`16'`, `5⅓'`, `8'`, `4'`, `2⅔'`, `2'`, `1⅗'`, `1⅓'`, `1'`), selectable 2nd/3rd harmonic percussion, fast/slow percussion decay, key click, and C3 scanner vibrato/chorus.
  - Eliminate unwanted upper-harmonic bleed on warm fundamental registrations (`888000000` Jazz B-3) and balance drawbar normalization across flute & gospel stops.
  - Add classic `Hammond B-3 Classic` and `Hammond B-3 Gospel` presets to Lead/Arp alongside Chords/Bass, and add `"Vintage / Organ"` category filtering in the Preset Browser.
  - Add MIDI CC Learn targets for `TrackLeslieMix` and `TrackLeslieSpeed`.
- **Custom Hardware Faceplate Widget Engine (`src/panel_ui.rs`)**
  - Skeuomorphic `egui::Painter` controls: `rotary_knob` (drag + Shift fine-tune + double-click reset + right-click MIDI Learn), `drawbar_fader` (`0–8` stepped Hammond drawbar), `rocker_switch`, `leslie_half_moon_switch` (with spinning horn/drum rotor indicator), and `rhythm_push_button`.
- **`RACK` Tab + Arturia-Style Loaded Instruments & Studio Track Sync**
  - **Loaded Instrument Tabs & Browser Drawer**: `+ Load Synth` drawer spawns **PATCH-2600**, **TONEWHEEL B-88**, **MONOLITH-D**, or **COMPUBEAT-78** as loaded Rack tabs AND synchronized Studio tracks (`ExtraTrack`s) — immediately playable live over the mix, **Soloable**, **Muteable**, or **REC-armable** straight into the Studio loop.
  - **PATCH-2600** *(ARP 2600 V tribute)*: Tolex road-case shell with corner brackets, vertical faders, 3 VCOs + VCF 4012 + ADSR + LFO/Patchbay with hanging Bezier patch cables, live phosphor CRT oscilloscope, clickable **Sequencer 1601** step LEDs, and integrated 25-key hardware keyboard apron.
  - **TONEWHEEL B-88** *(Hammond B-3 + Leslie 122)*: walnut cheeks, 8 instant registrations, 9 draggable drawbars, percussion/click/drive/C3 knobs, curved Leslie Half-Moon switch, and integrated keyboard apron.
  - **COMPUBEAT-78** *(Roland CompuRhythm CR-78 / Hammond Auto-Vari)*: 12 illuminated pastel rhythm push-buttons (plus playable 6-bank Synth edition), kit switcher, analog percussion knobs, 16-step LED bar, and 8 live trigger pads.
  - **MONOLITH-D** *(Minimoog Model D tribute)*: walnut cheeks, silver-capped pointer knobs, rocker switches, live CRT scope, and integrated keyboard apron.

---

## Phase 2: Emulated Floppy Disk Samplers & Computer Workstations
- **EMULON-II** *(E-mu Emulator II — the Ferris Bueller legend)*
  - **DSP:** 8-bit μ-law companded crunch, ~27.7 kHz sample-rate grit, and per-voice modeled **SSM2045 4-pole resonant analog lowpass filter**.
  - **Clickable 5.25" Floppy Disk Packs:**
    - *Disk 01 — "Day Off SFX & Vox"*: cough, sneeze, vocal hits, doorbell, quirky formant effects.
    - *Disk 02 — "Shakuhachi & World"*: breathy bamboo flute, pan pipe, marimba, koto.
    - *Disk 03 — "Marcato & Chamber"*: gritty 80s string stabs, solo cello, pizzicato.
    - *Disk 04 — "Cathedral Choir & Brass"*: lo-fi male/female choir & brass stabs.
    - *Disk 05 — "80s Drum & Bass Disk"*: punchy 8-bit gated drums + slap bass.
  - **Faceplate:** Matte charcoal chassis, cobalt accents, 2-line backlit LCD, clickable 5.25" floppy slot, filter sliders, and pitch/mod wheels.
- **STARLIGHT CMI** *(Fairlight CMI Series IIx/III — the iconic music computer)*
  - **DSP:** Gritty 8-bit/16-bit sampler + 16-harmonic additive resynthesis.
  - **Clickable 8" Floppy Disk Packs:** *Page R Classics* (`ORCH-V`, `ARR-1`, `SAR-VOX`), *Additive Lab*, and *80s Percussion Computer*.
  - **Faceplate:** Glowing green phosphor CRT displaying a live harmonic bar / waterfall graph (interactive click-and-drag harmonics like a light pen!).
- **Bonus Tape & Digital Legends:**
  - **TAPETRON-400** *(Mellotron M400)* with swappable 3-tape racks (Flute, 3 Violins, Choir, Cello), tape wow/flutter, and 8-second tape runout mode.
  - **NEBULA-II** *(Synclavier II)* with glowing red LED matrix buttons and FM + 24-harmonic additive synthesis.

---

## Phase 3: True Analog Emulation Mode + Hardware Faceplates
- **MONOLITH-D** *(Minimoog Model D)*: Discrete 3-VCO drift (Osc 3 switchable to audio/LFO mod), authentic CP3 asymmetric mixer overdrive, and 24 dB/oct ladder overload.
- **PATCH-2600** *(ARP 2600)*: 3 VCOs, Ring Mod, Sample & Hold, Noise, 24 dB resonant filter, built-in Spring Reverb tank, color-coded vertical sliders with LED tips, and clickable virtual patch cables.
- **SATURN-8** *(Roland Jupiter-8)*: True dual-layer 8-voice poly (Split / Dual stack), VCO Cross-Mod (X-Mod), switchable 12/24 dB LPF + HPF, and iconic orange/yellow/white/blue rainbow preset buttons.
- **ORACLE-5** *(Sequential Prophet-5)*: Classic Poly-Mod routing (Filter Env & Osc B → Osc A freq/PW/filter) + "Vintage Drift" knob for per-voice Rev 2/3 component tolerances, walnut frame, and red LED numeric readout.

---

## Phase 4: Modern Classics & Procedural Play Integration
- **POCKET-1** *(Teenage Engineering OP-1 tribute)*: Silver aluminum slab with 4 color-coded rotary encoders (Blue/Green/White/Orange), minimal playful OLED visualizer, and tape wobble.
- **HYPERION-WT** *(Serum / Virus TI tribute)*: Dual morphing wavetable oscillators (Sync/Bend/FM), 7-voice hyper-unison, and live 3D wavetable display.
- **Procedural Play AI Upgrades:** Let the quirky AI pop emulated floppy disks into Emulon-II / Starlight CMI, re-patch virtual cords on Patch-2600, and toggle dual-layer splits on Saturn-8 during live jams!
