## What's New in v1.8.0

**The Live Jam Turntable FX, Interactive Hardware Rack & Procedural Play Release** — bringing tactile DJ turntable & beat-repeat performance controls, skeuomorphic studio hardware faceplates (`PATCH-2600`, `TONEWHEEL B-88`, `COMPUBEAT-78`, `TUBE STACK-59`, `MONOLITH-D`), an autonomous quirky AI band director, and external MIDI controller locking.

### Live Jam Turntable & Beat-Repeat Performance Strip (`src/engine.rs`, `src/dsp/fx.rs`, `src/ui.rs`)
- **Selectable Stutter Length (`1/4` .. `1/64`):** Upgraded **`STUTTER`** with 1-click division pills (`1/4`, `1/8`, `1/8T`, `1/16`, `1/32`, `1/64`, plus right-click cycling), freeze-on-hold buffer locking, and loop-seam crossfading so you can sweep stutter speeds mid-hold with zero clicks.
- **`TAPE START` & `TAPE STOP`:** Added a high-torque turntable motor **`TAPE START`** spin-up alongside the `480 ms` **`TAPE STOP`** platter brake — clicking `TAPE START` while stopped launches playback from pitch-zero, or fires a live spin-up on cue while playing.
- **Live `SCRATCH` & Master `REVERSE`:** Added BPM-locked DJ vinyl **`SCRATCH`** (forward/pull-back platter scrub + transformer crossfader chirp cuts) and momentary master **`REVERSE`** (`-1.0x` backward audio buffer playback) on a 4.5-second stereo Hermite platter ring buffer.
- **Live Cuts, Fills & Quantized Bank Swaps Everywhere:** `DRUM CUT`, `BASS CUT`, `HOLD SNARE`, `HOLD WASH` (HPF + reverb/delay bloom), 6 genre-aware live drum fills (`FILL`, `SNARE`, `TOMS`, `HATS`, `1/2 BRK`, `CRASH`), and downbeat-quantized `NEXT PAT ->` switching — open out-of-the-box in **Studio**, **Rack**, and **Arrange & Party**.

### Interactive `RACK` Tab & Classic Hardware Faceplates (`src/panel_ui.rs`, `src/dsp/`)
- **Loadable Studio-Synced Rack Synths (`+ Load Synth`):** Spawn dedicated hardware faceplates as live-playable, soloable, muteable, and REC-armable tracks with full 64-step Bar 1–4 Studio/Rack parity and an integrated 25-key hardware keyboard apron:
  - **PATCH-2600** (`src/dsp/arp2600.rs`): 3-VCO semi-modular analog synth with Ring Mod, Sample & Hold, 4012 ladder filter, draggable Bezier patch cables, spring tank reverb, live CRT scope, and 1601 step LEDs.
  - **TONEWHEEL B-88** (`src/dsp/organ.rs`): True 9-drawbar Hammond B-3 organ with 2nd/3rd harmonic percussion, key click, C3 scanner vibrato, and curved **Leslie Half-Moon** rotary speaker switch.
  - **COMPUBEAT-78** (`src/dsp/compurhythm.rs`): Classic Roland CR-78 / Auto-Vari analog rhythm machine with 12 illuminated pastel rhythm push-buttons (*Bossa Nova, Rock, Disco, Rhumba, Cha-Cha*, and more) plus dedicated metallic analog percussion synthesis.
  - **TUBE STACK-59** (`src/dsp/guitar.rs`) & **MONOLITH-D** / **TR-808 / TR-909 / LinnDrum / TB-303** custom faceplates.

### Procedural Play AI Band & MIDI Controller Locking (`src/model/procedural.rs`, `src/midi.rs`, `src/ui.rs`)
- **Procedural Play — Autonomous Quirky AI Band:** Real-time procedural band mode on **Arrange & Party** that composes fresh grooves, mutates patterns bar-by-bar, flips Leslie speeds, injects CR-78 fills, and rerolls band instrumentation live.
- **KeyStep / External MIDI Locking & Channel Filter:** Selectable MIDI input channel (`All` or `Ch 1–16`), **MIDI Target Lock** (`Lock Here`) so external controllers stay pinned to your chosen synth while tweaking drums on other tabs, new `TrackLeslieMix` / `TrackLeslieSpeed` MIDI CC targets, and uninterrupted sustained live notes across sequencer steps.

### Installation
- **Debian / Ubuntu:** `sudo apt install ./fun-key-synth_1.8.0-1_amd64.deb`
- **Fedora / RHEL / openSUSE:** `sudo dnf install ./fun-key-synth-1.8.0-1.x86_64.rpm` (or `sudo zypper install ./fun-key-synth-1.8.0-1.x86_64.rpm`)
- **Arch / CachyOS:** `sudo pacman -U fun-key-synth-1.8.0-1-x86_64.pkg.tar.zst`
- **Generic Linux:** Extract `fun-key-synth-v1.8.0-linux-x86_64.tar.gz` and run `./fun-key-synth`
- **Windows:** Extract `fun-key-synth-windows-x86_64.zip` and run `fun-key-synth.exe`
- **macOS:** Extract the `arm64` (Apple Silicon) or `x86_64` (Intel) `.tar.gz` archive and run `./fun-key-synth`
