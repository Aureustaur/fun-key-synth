use eframe::egui::{
    self, epaint::CubicBezierShape, Align2, Color32, FontId, Pos2, Rect, RichText, Rounding, Sense,
    Shape, Stroke, Vec2,
};
use std::f32::consts::{PI, TAU};

use crate::model::{
    note_name, Arp2600Params, ArpPatchCord, Cr78PanelState, DrumKitParams, DrumModel, DrumVoiceId,
    HardwarePanelKind, LeslieSpeed, MelodicTrackSeq, MidiCcTarget, MonologueOscWave,
    MonologueParams, MoogParams, MoogWave, OrganParams, Osc2ModMode, SynthEngine, Tb303Params,
    Tb303Wave, DRUM_PRESET_NAMES_808, DRUM_PRESET_NAMES_909, DRUM_PRESET_NAMES_LINN,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DrawbarColor {
    Brown,
    White,
    Black,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChassisStyle {
    TolexRoadCase,
    WalnutConsole,
    AluminumVintage,
    Tr808Dark,
    Tr909Silver,
    TweedAmp,
}

pub struct HardwareKeyboardState<'a> {
    pub base_midi: u8,
    pub octave_offset: i8,
    pub root_note: u8,
    pub scale_intervals: &'a [u8],
    pub held_midi: &'a [u8],
    pub latched_midi: &'a [u8],
    pub hold_latch: bool,
    pub show_wheels: bool,
    pub pitch_bend: f32,
    pub mod_wheel: f32,
    pub is_armed: bool,
    pub is_solo: bool,
    pub is_poly: bool,
    pub accent: Color32,
}

#[derive(Debug, Default, Clone, Copy)]
pub struct HardwareKeyboardOutput {
    pub pointer_down_midi: Option<u8>,
    pub pointer_released: bool,
    pub clicked_midi: Option<u8>,
    pub toggle_hold: bool,
    pub octave_delta: i8,
    pub pitch_bend: Option<f32>,
    pub mod_wheel: Option<f32>,
}

pub struct RackStepStripState<'a> {
    pub active_steps: [bool; 16],
    pub step_notes: [u8; 16],
    pub root_note: u8,
    pub current_step: Option<usize>,
    pub step_offset: usize,
    pub accent: Color32,
    pub label: &'a str,
}

pub struct RackDrumStripState {
    pub active_steps: [bool; 16],
    pub accent_steps: [bool; 16],
    pub current_step: Option<usize>,
    pub step_offset: usize,
    pub selected_preset: Option<usize>,
    pub is_hybrid: bool,
}

#[derive(Debug, Default, Clone, Copy)]
pub struct Patch2600Action {
    pub kb: HardwareKeyboardOutput,
    pub toggle_step: Option<usize>,
    pub set_step_note: Option<(usize, u8)>,
}

#[derive(Debug, Default, Clone, Copy)]
pub struct CompuBeat78Action {
    pub rebuild_pattern: bool,
    pub manual_fill: bool,
    pub trigger_voice: Option<usize>,
    pub toggle_step: Option<usize>,
    pub toggle_step_accent: Option<usize>,
    pub toggle_play: bool,
    pub set_bpm: Option<f32>,
    pub set_swing: Option<f32>,
    pub apply_drum_preset: Option<(DrumModel, usize)>,
    pub select_edit_voice: Option<usize>,
}

#[derive(Debug, Default, Clone, Copy)]
pub struct Tb303RackAction {
    pub kb: HardwareKeyboardOutput,
    pub toggle_step: Option<usize>,
    pub toggle_accent: Option<usize>,
    pub toggle_slide: Option<usize>,
    pub randomize_acid: bool,
}

const WHITE_SEMIS: [i8; 15] = [0, 2, 4, 5, 7, 9, 11, 12, 14, 16, 17, 19, 21, 23, 24];
const BLACK_LAYOUT: [(usize, i8); 10] = [
    (0, 1),
    (1, 3),
    (3, 6),
    (4, 8),
    (5, 10),
    (7, 13),
    (8, 15),
    (10, 18),
    (11, 20),
    (12, 22),
];
const KEY_HINT_FOR_SEMI: [(i8, &str); 18] = [
    (0, "A"),
    (1, "W"),
    (2, "S"),
    (3, "E"),
    (4, "D"),
    (5, "F"),
    (6, "T"),
    (7, "G"),
    (8, "Y"),
    (9, "H"),
    (10, "U"),
    (11, "J"),
    (12, "K"),
    (13, "O"),
    (14, "L"),
    (15, "P"),
    (16, ";"),
    (17, "'"),
];

pub fn road_case_enclosure(
    ui: &mut egui::Ui,
    title: &str,
    subtitle: &str,
    badge_color: Color32,
    style: ChassisStyle,
    body: impl FnOnce(&mut egui::Ui),
) {
    let (outer_bg, cheek_w, stroke_col) = match style {
        ChassisStyle::TolexRoadCase => (
            Color32::from_rgb(15, 16, 20),
            if ui.available_width() >= 540.0 { 10.0 } else { 4.0 },
            Color32::from_rgb(82, 88, 98),
        ),
        ChassisStyle::WalnutConsole => (
            Color32::from_rgb(76, 42, 22),
            if ui.available_width() >= 560.0 { 14.0 } else { 4.0 },
            Color32::from_rgb(122, 76, 44),
        ),
        ChassisStyle::AluminumVintage => (
            Color32::from_rgb(70, 42, 24),
            if ui.available_width() >= 560.0 { 12.0 } else { 4.0 },
            Color32::from_rgb(112, 74, 46),
        ),
        ChassisStyle::Tr808Dark => (
            Color32::from_rgb(18, 19, 22),
            if ui.available_width() >= 560.0 { 10.0 } else { 4.0 },
            Color32::from_rgb(236, 98, 42),
        ),
        ChassisStyle::Tr909Silver => (
            Color32::from_rgb(56, 58, 64),
            if ui.available_width() >= 560.0 { 10.0 } else { 4.0 },
            Color32::from_rgb(240, 126, 52),
        ),
        ChassisStyle::TweedAmp => (
            Color32::from_rgb(116, 86, 42),
            if ui.available_width() >= 560.0 { 12.0 } else { 4.0 },
            Color32::from_rgb(186, 146, 82),
        ),
    };
    let panel_bg = match style {
        ChassisStyle::TolexRoadCase => Color32::from_rgb(16, 17, 21),
        ChassisStyle::WalnutConsole => Color32::from_rgb(20, 21, 25),
        ChassisStyle::AluminumVintage => Color32::from_rgb(38, 36, 35),
        ChassisStyle::Tr808Dark => Color32::from_rgb(23, 24, 28),
        ChassisStyle::Tr909Silver => Color32::from_rgb(48, 50, 56),
        ChassisStyle::TweedAmp => Color32::from_rgb(26, 22, 18),
    };
    let panel_stroke = match style {
        ChassisStyle::TolexRoadCase => Color32::from_rgb(238, 136, 44).gamma_multiply(0.35),
        ChassisStyle::WalnutConsole => Color32::from_rgb(86, 84, 80),
        ChassisStyle::AluminumVintage => Color32::from_rgb(126, 120, 114),
        ChassisStyle::Tr808Dark => Color32::from_rgb(236, 112, 46).gamma_multiply(0.45),
        ChassisStyle::Tr909Silver => Color32::from_rgb(174, 178, 186),
        ChassisStyle::TweedAmp => Color32::from_rgb(232, 168, 74).gamma_multiply(0.55),
    };

    let outer_resp = egui::Frame::none()
        .fill(outer_bg)
        .rounding(Rounding::same(10.0))
        .inner_margin(egui::Margin {
            left: cheek_w,
            right: cheek_w,
            top: if style == ChassisStyle::TolexRoadCase { 12.0 } else { 8.0 },
            bottom: 8.0,
        })
        .stroke(Stroke::new(1.5_f32, stroke_col))
        .show(ui, |ui| {
            egui::Frame::none()
                .fill(panel_bg)
                .rounding(Rounding::same(5.0))
                .inner_margin(egui::Margin::same(9.0))
                .stroke(Stroke::new(1.0_f32, panel_stroke))
                .show(ui, |ui| {
                    ui.set_min_width(ui.available_width());
                    ui.horizontal_wrapped(|ui| {
                        ui.spacing_mut().item_spacing = Vec2::new(8.0, 2.0);
                        let (screw_r, _) =
                            ui.allocate_exact_size(Vec2::new(12.0, 14.0), Sense::hover());
                        let sc = screw_r.center();
                        let p = ui.painter();
                        p.circle_filled(
                            sc,
                            4.5,
                            if style == ChassisStyle::WalnutConsole {
                                Color32::from_rgb(196, 156, 88)
                            } else {
                                Color32::from_rgb(164, 170, 182)
                            },
                        );
                        p.line_segment(
                            [sc - Vec2::new(2.8, 1.0), sc + Vec2::new(2.8, 1.0)],
                            Stroke::new(1.2_f32, Color32::from_rgb(36, 38, 44)),
                        );
                        ui.label(RichText::new(title).strong().size(14.5).color(badge_color));
                        ui.label(
                            RichText::new(subtitle)
                                .size(10.0)
                                .color(Color32::from_rgb(184, 188, 198)),
                        );
                    });
                    let rule_rect = ui
                        .allocate_exact_size(Vec2::new(ui.available_width(), 4.0), Sense::hover())
                        .0;
                    ui.painter().line_segment(
                        [
                            Pos2::new(rule_rect.left(), rule_rect.center().y),
                            Pos2::new(rule_rect.right(), rule_rect.center().y),
                        ],
                        Stroke::new(1.2_f32, badge_color.gamma_multiply(0.65)),
                    );
                    ui.add_space(4.0);
                    body(ui);
                });
        });

    let r = outer_resp.response.rect;
    let p = ui.painter();
    match style {
        ChassisStyle::TolexRoadCase | ChassisStyle::Tr808Dark | ChassisStyle::Tr909Silver => {
            let metal = Color32::from_rgb(148, 154, 166);
            let dark = Color32::from_rgb(34, 38, 46);
            let arm = 16.0_f32;
            for &(cx, cy, sx, sy) in &[
                (r.left() + 1.0, r.top() + 1.0, 1.0_f32, 1.0_f32),
                (r.right() - 1.0, r.top() + 1.0, -1.0_f32, 1.0_f32),
                (r.left() + 1.0, r.bottom() - 1.0, 1.0_f32, -1.0_f32),
                (r.right() - 1.0, r.bottom() - 1.0, -1.0_f32, -1.0_f32),
            ] {
                p.line_segment(
                    [Pos2::new(cx, cy), Pos2::new(cx + sx * arm, cy)],
                    Stroke::new(3.2_f32, metal),
                );
                p.line_segment(
                    [Pos2::new(cx, cy), Pos2::new(cx, cy + sy * arm)],
                    Stroke::new(3.2_f32, metal),
                );
                p.circle_filled(Pos2::new(cx + sx * 5.5, cy + sy * 5.5), 1.8, dark);
            }
            let hx = r.center().x;
            let hy = r.top();
            p.rect_filled(
                Rect::from_center_size(Pos2::new(hx, hy + 3.0), Vec2::new(72.0, 6.0)),
                Rounding::same(2.5),
                Color32::from_rgb(44, 48, 56),
            );
            p.rect_stroke(
                Rect::from_center_size(Pos2::new(hx, hy + 3.0), Vec2::new(72.0, 6.0)),
                Rounding::same(2.5),
                Stroke::new(1.0_f32, metal),
            );
        }
        ChassisStyle::WalnutConsole
        | ChassisStyle::AluminumVintage
        | ChassisStyle::TweedAmp => {
            let grain = Color32::from_rgba_unmultiplied(40, 20, 10, 155);
            let hi = Color32::from_rgba_unmultiplied(134, 82, 46, 100);
            if cheek_w >= 8.0 {
                for &dx in &[3.0_f32, 6.5_f32, 9.5_f32] {
                    if dx < cheek_w - 1.0 {
                        p.line_segment(
                            [
                                Pos2::new(r.left() + dx, r.top() + 8.0),
                                Pos2::new(r.left() + dx, r.bottom() - 8.0),
                            ],
                            Stroke::new(1.0_f32, if (dx as i32) % 2 == 0 { hi } else { grain }),
                        );
                        p.line_segment(
                            [
                                Pos2::new(r.right() - dx, r.top() + 8.0),
                                Pos2::new(r.right() - dx, r.bottom() - 8.0),
                            ],
                            Stroke::new(1.0_f32, if (dx as i32) % 2 == 0 { hi } else { grain }),
                        );
                    }
                }
            }
        }
    }
}

/// Silkscreened hardware module bay with clean hairline frame and bold header plaque.
fn silkscreen_bay(
    ui: &mut egui::Ui,
    title: &str,
    accent: Color32,
    width: f32,
    min_h: f32,
    body: impl FnOnce(&mut egui::Ui),
) {
    let inner_w = (width - 2.0).max(58.0);
    egui::Frame::none()
        .fill(Color32::from_rgb(18, 20, 24))
        .rounding(Rounding::same(3.0))
        .inner_margin(egui::Margin::symmetric(5.0, 5.0))
        .stroke(Stroke::new(1.0_f32, accent.gamma_multiply(0.32)))
        .show(ui, |ui| {
            ui.set_width((inner_w - 10.0).max(48.0));
            ui.set_min_height((min_h - 10.0).max(36.0));
            ui.vertical(|ui| {
                ui.horizontal(|ui| {
                    egui::Frame::none()
                        .fill(accent)
                        .rounding(Rounding::same(2.0))
                        .inner_margin(egui::Margin::symmetric(5.0, 1.5))
                        .show(ui, |ui| {
                            ui.label(
                                RichText::new(title)
                                    .strong()
                                    .size(9.0)
                                    .color(Color32::from_rgb(14, 16, 20)),
                            );
                        });
                });
                ui.add_space(3.0);
                body(ui);
            });
        });
}

/// Bespoke 1978 Roland CompuRhythm square pastel latching push-key with glowing active LED pip.
pub fn cr78_latch_key(
    ui: &mut egui::Ui,
    id: impl std::hash::Hash,
    label: &str,
    latched: bool,
    pastel: Color32,
    width: f32,
) -> (bool, bool) {
    let _ = id;
    let height = 38.0_f32;
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(width.max(66.0), height), Sense::click());
    let clicked = resp.clicked();
    let rclicked = resp.secondary_clicked();
    let p = ui.painter();

    p.rect_filled(rect, Rounding::same(4.0), Color32::from_rgb(14, 15, 19));

    let shift = if latched { 2.0_f32 } else { 0.0_f32 };
    let cap_rect = Rect::from_min_max(
        Pos2::new(rect.left() + 2.0, rect.top() + 2.0 + shift),
        Pos2::new(rect.right() - 2.0, rect.bottom() - (if latched { 2.0 } else { 4.5 })),
    );
    let body_col = if latched {
        pastel
    } else if resp.hovered() {
        pastel.gamma_multiply(0.86)
    } else {
        pastel.gamma_multiply(0.70)
    };
    p.rect_filled(cap_rect, Rounding::same(3.5), body_col);

    p.line_segment(
        [
            Pos2::new(cap_rect.left() + 3.0, cap_rect.top() + 1.5),
            Pos2::new(cap_rect.right() - 3.0, cap_rect.top() + 1.5),
        ],
        Stroke::new(
            1.5_f32,
            Color32::from_rgba_unmultiplied(255, 255, 255, if latched { 90 } else { 145 }),
        ),
    );
    p.rect_stroke(
        cap_rect,
        Rounding::same(3.5),
        Stroke::new(
            if latched { 1.6_f32 } else { 1.0_f32 },
            if latched {
                Color32::WHITE
            } else {
                Color32::from_rgb(42, 46, 56)
            },
        ),
    );

    let pip = Pos2::new(cap_rect.right() - 7.0, cap_rect.top() + 7.0);
    if latched {
        p.circle_filled(pip, 4.0, Color32::from_rgba_unmultiplied(255, 86, 48, 120));
        p.circle_filled(pip, 2.6, Color32::from_rgb(255, 68, 42));
    } else {
        p.circle_filled(pip, 2.2, Color32::from_rgb(48, 52, 60));
    }

    p.text(
        Pos2::new(cap_rect.center().x, cap_rect.center().y + 2.0),
        Align2::CENTER_CENTER,
        label,
        FontId::proportional(9.5),
        Color32::from_rgb(18, 20, 26),
    );

    resp.on_hover_text(format!(
        "{label}: {}\nClick to latch DOWN/UP (press multiple together!) • Right-click to solo",
        if latched { "LATCHED ON" } else { "OFF" }
    ));
    (clicked, rclicked)
}

/// Chrome bat-handle toggle switch inside a hex nut bushing with indicator LED.
pub fn silver_toggle_switch(
    ui: &mut egui::Ui,
    id: impl std::hash::Hash,
    label: &str,
    on: &mut bool,
    led_col: Color32,
    col_w: f32,
) -> bool {
    let _ = id;
    let mut changed = false;
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(col_w.max(34.0), 46.0), Sense::click());
    if resp.clicked() {
        *on = !*on;
        changed = true;
    }
    let p = ui.painter();
    let cx = rect.center().x;
    let led_pos = Pos2::new(cx, rect.top() + 6.0);
    if *on {
        p.circle_filled(led_pos, 4.2, led_col.gamma_multiply(0.45));
        p.circle_filled(led_pos, 2.6, led_col);
    } else {
        p.circle_filled(led_pos, 2.2, Color32::from_rgb(38, 42, 50));
    }

    let nut_c = Pos2::new(cx, rect.top() + 22.0);
    p.circle_filled(nut_c, 5.8, Color32::from_rgb(112, 118, 130));
    p.circle_stroke(nut_c, 5.8, Stroke::new(1.0_f32, Color32::from_rgb(50, 54, 64)));
    p.circle_filled(nut_c, 2.5, Color32::from_rgb(20, 22, 28));

    let tip_y = if *on { nut_c.y - 10.0 } else { nut_c.y + 10.0 };
    p.line_segment(
        [nut_c, Pos2::new(cx, tip_y)],
        Stroke::new(3.2_f32, Color32::from_rgb(212, 218, 230)),
    );
    p.circle_filled(
        Pos2::new(cx, tip_y),
        2.5,
        if *on {
            Color32::from_rgb(245, 248, 255)
        } else {
            Color32::from_rgb(148, 154, 166)
        },
    );

    p.text(
        Pos2::new(cx, rect.bottom() - 5.5),
        Align2::CENTER_CENTER,
        label,
        FontId::proportional(8.5),
        if *on {
            Color32::from_rgb(220, 226, 238)
        } else {
            Color32::from_rgb(126, 132, 146)
        },
    );
    resp.on_hover_text(format!(
        "{label}: {} (click to flip switch)",
        if *on { "ACTIVE" } else { "OFF" }
    ));
    changed
}

/// Authentic cream ivory Hammond B-3 rocker tablet switch.
pub fn hammond_ivory_tablet(
    ui: &mut egui::Ui,
    id: impl std::hash::Hash,
    label: &str,
    on: &mut bool,
    width: f32,
) -> bool {
    let _ = id;
    let mut changed = false;
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(width.max(48.0), 38.0), Sense::click());
    if resp.clicked() {
        *on = !*on;
        changed = true;
    }
    let p = ui.painter();
    p.rect_filled(rect, Rounding::same(4.0), Color32::from_rgb(18, 16, 15));
    let tablet_col = if *on {
        Color32::from_rgb(244, 236, 212)
    } else {
        Color32::from_rgb(198, 190, 170)
    };
    let inner = Rect::from_min_max(
        Pos2::new(rect.left() + 2.0, rect.top() + if *on { 4.0 } else { 2.0 }),
        Pos2::new(rect.right() - 2.0, rect.bottom() - if *on { 2.0 } else { 5.0 }),
    );
    p.rect_filled(inner, Rounding::same(3.0), tablet_col);
    p.rect_stroke(
        inner,
        Rounding::same(3.0),
        Stroke::new(
            1.2_f32,
            if *on {
                Color32::from_rgb(242, 184, 88)
            } else {
                Color32::from_rgb(90, 82, 70)
            },
        ),
    );
    p.text(
        Pos2::new(inner.center().x, inner.center().y - 3.5),
        Align2::CENTER_CENTER,
        label,
        FontId::proportional(9.0),
        Color32::from_rgb(28, 22, 18),
    );
    p.text(
        Pos2::new(inner.center().x, inner.bottom() - 5.5),
        Align2::CENTER_CENTER,
        if *on { "ON" } else { "OFF" },
        FontId::proportional(7.5),
        if *on {
            Color32::from_rgb(176, 62, 24)
        } else {
            Color32::from_rgb(92, 84, 72)
        },
    );
    resp.on_hover_text(format!("{label}: {} (click tablet)", if *on { "ON" } else { "OFF" }));
    changed
}

/// 6-position Hammond B-3 scalloped Vibrato/Chorus selector dial (`V1, C1, V2, C2, V3, C3`).
pub fn hammond_vib_dial(ui: &mut egui::Ui, id: impl std::hash::Hash, mode: &mut u8) -> bool {
    let _ = id;
    let mut changed = false;
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(94.0, 70.0), Sense::click_and_drag());
    if resp.clicked() {
        *mode = (*mode + 1) % 6;
        changed = true;
    } else if resp.dragged() && resp.drag_delta().y.abs() > 8.0 {
        if resp.drag_delta().y < 0.0 {
            *mode = (*mode + 1) % 6;
        } else {
            *mode = (*mode + 5) % 6;
        }
        changed = true;
    }

    let p = ui.painter();
    let c = Pos2::new(rect.center().x, rect.top() + 33.0);
    let r = 15.0_f32;
    let cur = (*mode % 6) as usize;
    let angles = [-2.35_f32, -1.57, -0.78, 0.78, 1.57, 2.35];
    let offsets = [
        Vec2::new(-31.0, -21.0),
        Vec2::new(0.0, -26.0),
        Vec2::new(31.0, -21.0),
        Vec2::new(31.0, 21.0),
        Vec2::new(0.0, 26.0),
        Vec2::new(-31.0, 21.0),
    ];

    for (i, (&ang, &off)) in angles.iter().zip(offsets.iter()).enumerate() {
        let _ = ang;
        p.text(
            c + off,
            Align2::CENTER_CENTER,
            OrganParams::VIB_MODES[i],
            FontId::proportional(8.5),
            if i == cur {
                Color32::from_rgb(244, 198, 102)
            } else {
                Color32::from_rgb(156, 160, 172)
            },
        );
    }

    p.circle_filled(c, r, Color32::from_rgb(68, 42, 26));
    p.circle_stroke(c, r, Stroke::new(1.5_f32, Color32::from_rgb(212, 168, 96)));
    let pa = angles[cur] - PI * 0.5;
    let dir = Vec2::new(pa.cos(), pa.sin());
    p.line_segment(
        [c + dir * 2.0, c + dir * (r - 2.0)],
        Stroke::new(2.4_f32, Color32::from_rgb(255, 228, 168)),
    );
    resp.on_hover_text(format!(
        "Scanner Vibrato/Chorus: {} (click to cycle V1..C3)",
        OrganParams::VIB_MODES[cur]
    ));
    changed
}

/// Vertical Hammond B-3 dark-ribbed Expression / Swell foot pedal with 122 tube push bar.
pub fn hammond_swell_pedal(
    ui: &mut egui::Ui,
    id: impl std::hash::Hash,
    expression: &mut f32,
) -> bool {
    let _ = id;
    let mut changed = false;
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(50.0, 118.0), Sense::click_and_drag());
    let mut norm = ((*expression).clamp(0.05, 1.0) - 0.05) / 0.95;
    if resp.dragged() {
        let dy = resp.drag_delta().y;
        if dy.abs() > 0.01 {
            norm = (norm - dy / 80.0).clamp(0.0, 1.0);
            *expression = 0.05 + norm * 0.95;
            changed = true;
        }
    } else if resp.clicked() {
        if let Some(pos) = resp.interact_pointer_pos() {
            norm = ((rect.bottom() - 16.0 - pos.y) / 76.0).clamp(0.0, 1.0);
            *expression = 0.05 + norm * 0.95;
            changed = true;
        }
    }
    if resp.double_clicked() {
        *expression = 0.86;
        changed = true;
    }

    let p = ui.painter();
    let base = Rect::from_min_max(
        Pos2::new(rect.left() + 6.0, rect.top() + 8.0),
        Pos2::new(rect.right() - 6.0, rect.bottom() - 18.0),
    );
    p.rect_filled(base, Rounding::same(4.0), Color32::from_rgb(16, 15, 14));
    p.rect_stroke(base, Rounding::same(4.0), Stroke::new(1.0_f32, Color32::from_rgb(94, 72, 48)));

    // Ribbed pedal plate angled by expression
    let pedal_h = 34.0 + norm * 32.0;
    let pedal_rect = Rect::from_min_max(
        Pos2::new(base.left() + 3.0, base.bottom() - 4.0 - pedal_h),
        Pos2::new(base.right() - 3.0, base.bottom() - 4.0),
    );
    p.rect_filled(pedal_rect, Rounding::same(3.0), Color32::from_rgb(46, 44, 42));
    p.rect_stroke(pedal_rect, Rounding::same(3.0), Stroke::new(1.0_f32, Color32::from_rgb(168, 146, 108)));
    for r_i in 0..5 {
        let ry = pedal_rect.top() + 5.0 + r_i as f32 * 5.0;
        if ry < pedal_rect.bottom() - 3.0 {
            p.line_segment(
                [Pos2::new(pedal_rect.left() + 4.0, ry), Pos2::new(pedal_rect.right() - 4.0, ry)],
                Stroke::new(1.2_f32, Color32::from_rgb(24, 22, 20)),
            );
        }
    }
    p.text(
        Pos2::new(rect.center().x, rect.bottom() - 8.0),
        Align2::CENTER_CENTER,
        "SWELL",
        FontId::proportional(9.0),
        Color32::from_rgb(236, 198, 128),
    );
    resp.on_hover_text(format!(
        "Hammond Swell / Expression Pedal: {:.0}% (drag up/down for volume & 122 tube push)",
        *expression * 100.0
    ));
    changed
}

/// Iconic red or blue Minimoog 3D rocker paddle switch.
pub fn minimoog_rocker(
    ui: &mut egui::Ui,
    id: impl std::hash::Hash,
    label: &str,
    on: &mut bool,
    is_red: bool,
    width: f32,
) -> bool {
    let _ = id;
    let mut changed = false;
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(width.max(46.0), 30.0), Sense::click());
    if resp.clicked() {
        *on = !*on;
        changed = true;
    }
    let p = ui.painter();
    p.rect_filled(rect, Rounding::same(3.5), Color32::from_rgb(12, 13, 16));
    let base_col = if is_red {
        if *on {
            Color32::from_rgb(216, 62, 52)
        } else {
            Color32::from_rgb(104, 34, 32)
        }
    } else if *on {
        Color32::from_rgb(64, 146, 226)
    } else {
        Color32::from_rgb(36, 68, 108)
    };
    let cap = Rect::from_min_max(
        Pos2::new(rect.left() + 2.0, rect.top() + if *on { 3.0 } else { 2.0 }),
        Pos2::new(rect.right() - 2.0, rect.bottom() - if *on { 2.0 } else { 4.0 }),
    );
    p.rect_filled(cap, Rounding::same(2.5), base_col);
    p.rect_stroke(
        cap,
        Rounding::same(2.5),
        Stroke::new(
            1.0_f32,
            if *on { Color32::WHITE } else { Color32::from_rgb(64, 70, 82) },
        ),
    );
    p.text(
        cap.center(),
        Align2::CENTER_CENTER,
        label,
        FontId::proportional(8.8),
        if *on { Color32::WHITE } else { Color32::from_rgb(196, 202, 214) },
    );
    resp.on_hover_text(format!("{label}: {} (click rocker switch)", if *on { "ON" } else { "OFF" }));
    changed
}

/// Vector-drawn oscilloscope waveform icon selector (Saw, Tri, Square, Pulse).
pub fn waveform_icon_button(
    ui: &mut egui::Ui,
    id: impl std::hash::Hash,
    kind: u8, // 0=Tri, 1=TriSaw, 2=Saw, 3=WidePulse, 4=Square, 5=NarrowPulse
    active: bool,
    accent: Color32,
    tooltip: &str,
) -> bool {
    let _ = id;
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(23.0, 18.0), Sense::click());
    let clicked = resp.clicked();
    let p = ui.painter();
    p.rect_filled(
        rect,
        Rounding::same(2.5),
        if active { accent } else { Color32::from_rgb(32, 36, 44) },
    );
    p.rect_stroke(
        rect,
        Rounding::same(2.5),
        Stroke::new(
            1.0_f32,
            if active { Color32::WHITE } else { Color32::from_rgb(68, 74, 88) },
        ),
    );
    let col = if active {
        Color32::from_rgb(14, 16, 20)
    } else {
        Color32::from_rgb(206, 214, 228)
    };
    let r = rect.shrink(4.0);
    let y0 = r.top();
    let ym = r.center().y;
    let y1 = r.bottom();
    let x0 = r.left();
    let x1 = r.right();
    let w = r.width();
    let pts: Vec<Pos2> = match kind {
        0 => vec![
            Pos2::new(x0, ym),
            Pos2::new(x0 + w * 0.25, y0),
            Pos2::new(x0 + w * 0.75, y1),
            Pos2::new(x1, ym),
        ],
        1 => vec![
            Pos2::new(x0, y1),
            Pos2::new(x0 + w * 0.5, y0),
            Pos2::new(x0 + w * 0.5, ym),
            Pos2::new(x1, y0),
            Pos2::new(x1, y1),
        ],
        2 => vec![
            Pos2::new(x0, y1),
            Pos2::new(x0 + w * 0.75, y0),
            Pos2::new(x0 + w * 0.75, y1),
            Pos2::new(x1, ym),
        ],
        3 => vec![
            Pos2::new(x0, y1),
            Pos2::new(x0, y0),
            Pos2::new(x0 + w * 0.65, y0),
            Pos2::new(x0 + w * 0.65, y1),
            Pos2::new(x1, y1),
        ],
        4 => vec![
            Pos2::new(x0, y1),
            Pos2::new(x0, y0),
            Pos2::new(x0 + w * 0.5, y0),
            Pos2::new(x0 + w * 0.5, y1),
            Pos2::new(x1, y1),
            Pos2::new(x1, y0),
        ],
        _ => vec![
            Pos2::new(x0, y1),
            Pos2::new(x0, y0),
            Pos2::new(x0 + w * 0.28, y0),
            Pos2::new(x0 + w * 0.28, y1),
            Pos2::new(x1, y1),
        ],
    };
    p.add(Shape::line(pts, Stroke::new(1.4_f32, col)));
    resp.on_hover_text(tooltip);
    clicked
}

/// Miniature vector preview illustration of each hardware instrument for the `+ Add Synth` shelf.
pub fn draw_mini_hardware_preview(ui: &mut egui::Ui, panel: HardwarePanelKind, w: f32, h: f32) {
    let (rect, _) = ui.allocate_exact_size(Vec2::new(w.max(96.0), h), Sense::hover());
    let p = ui.painter();
    let [ar, ag, ab] = panel.accent_rgb();
    let acc = Color32::from_rgb(ar, ag, ab);
    p.rect_filled(rect, Rounding::same(4.0), Color32::from_rgb(14, 16, 20));
    p.rect_stroke(rect, Rounding::same(4.0), Stroke::new(1.0_f32, acc.gamma_multiply(0.5)));
    match panel {
        HardwarePanelKind::Patch2600 | HardwarePanelKind::Auto => {
            for i in 0..8 {
                let x = rect.left() + 10.0 + i as f32 * ((rect.width() - 20.0) / 7.0);
                p.line_segment(
                    [Pos2::new(x, rect.top() + 8.0), Pos2::new(x, rect.bottom() - 14.0)],
                    Stroke::new(1.4_f32, Color32::from_rgb(76, 82, 96)),
                );
                let ky = rect.top() + 10.0 + ((i * 5) % 13) as f32;
                p.circle_filled(Pos2::new(x, ky), 2.3, acc);
            }
            p.add(Shape::CubicBezier(CubicBezierShape::from_points_stroke(
                [
                    Pos2::new(rect.left() + 18.0, rect.bottom() - 10.0),
                    Pos2::new(rect.center().x - 10.0, rect.bottom() + 2.0),
                    Pos2::new(rect.center().x + 12.0, rect.bottom() + 2.0),
                    Pos2::new(rect.right() - 16.0, rect.bottom() - 10.0),
                ],
                false,
                Color32::TRANSPARENT,
                Stroke::new(1.6_f32, Color32::from_rgb(104, 224, 134)),
            )));
        }
        HardwarePanelKind::TonewheelB88 => {
            p.rect_stroke(
                rect.shrink(2.0),
                Rounding::same(3.0),
                Stroke::new(2.5_f32, Color32::from_rgb(104, 62, 34)),
            );
            for i in 0..9 {
                let x = rect.left() + 12.0 + i as f32 * ((rect.width() - 36.0) / 8.0);
                let len = if i < 3 { 19.0 } else { 8.0 };
                p.line_segment(
                    [Pos2::new(x, rect.top() + 7.0), Pos2::new(x, rect.top() + 7.0 + len)],
                    Stroke::new(2.2_f32, Color32::from_rgb(186, 192, 204)),
                );
                let col = if i < 2 {
                    Color32::from_rgb(126, 74, 42)
                } else if matches!(i, 2 | 3 | 5 | 8) {
                    Color32::from_rgb(236, 232, 220)
                } else {
                    Color32::from_rgb(48, 52, 60)
                };
                p.rect_filled(
                    Rect::from_center_size(Pos2::new(x, rect.top() + 8.0 + len), Vec2::new(5.0, 4.0)),
                    Rounding::same(1.0),
                    col,
                );
            }
            p.circle_stroke(
                Pos2::new(rect.right() - 13.0, rect.center().y),
                7.5,
                Stroke::new(1.4_f32, acc),
            );
        }
        HardwarePanelKind::CompuBeat78 => {
            let cols = [
                Color32::from_rgb(244, 146, 114),
                Color32::from_rgb(246, 198, 98),
                Color32::from_rgb(138, 224, 168),
                Color32::from_rgb(126, 198, 246),
                Color32::from_rgb(210, 158, 242),
                Color32::from_rgb(242, 142, 186),
            ];
            for row in 0..2 {
                for col in 0..6 {
                    let bx = rect.left() + 12.0 + col as f32 * ((rect.width() - 24.0) / 5.5);
                    let by = rect.top() + 12.0 + row as f32 * 13.0;
                    p.rect_filled(
                        Rect::from_center_size(Pos2::new(bx, by), Vec2::new(11.0, 9.0)),
                        Rounding::same(1.5),
                        cols[(row + col) % cols.len()],
                    );
                }
            }
        }
        HardwarePanelKind::MonolithD => {
            p.rect_stroke(
                rect.shrink(2.0),
                Rounding::same(3.0),
                Stroke::new(2.5_f32, Color32::from_rgb(104, 62, 34)),
            );
            for i in 0..5 {
                let cx = rect.left() + 14.0 + i as f32 * ((rect.width() - 28.0) / 4.0);
                p.circle_filled(Pos2::new(cx, rect.top() + 14.0), 5.0, Color32::from_rgb(44, 48, 58));
                p.circle_filled(Pos2::new(cx, rect.top() + 14.0), 2.5, Color32::from_rgb(168, 176, 190));
            }
            p.rect_filled(
                Rect::from_center_size(Pos2::new(rect.left() + 24.0, rect.bottom() - 9.0), Vec2::new(14.0, 6.0)),
                Rounding::same(1.5),
                Color32::from_rgb(66, 146, 226),
            );
            p.rect_filled(
                Rect::from_center_size(Pos2::new(rect.right() - 24.0, rect.bottom() - 9.0), Vec2::new(14.0, 6.0)),
                Rounding::same(1.5),
                Color32::from_rgb(212, 62, 54),
            );
        }
        HardwarePanelKind::GuitarAmp => {
            p.rect_stroke(
                rect.shrink(2.0),
                Rounding::same(3.0),
                Stroke::new(2.2_f32, Color32::from_rgb(186, 146, 82)),
            );
            for gx in (rect.left() as i32 + 12..rect.right() as i32 - 34).step_by(6) {
                p.line_segment(
                    [Pos2::new(gx as f32, rect.top() + 7.0), Pos2::new(gx as f32, rect.top() + 20.0)],
                    Stroke::new(1.0_f32, Color32::from_rgb(56, 48, 38)),
                );
            }
            for i in 0..4 {
                let kx = rect.left() + 18.0 + i as f32 * 22.0;
                p.circle_filled(Pos2::new(kx, rect.bottom() - 10.0), 4.2, Color32::from_rgb(212, 198, 168));
            }
            p.circle_filled(Pos2::new(rect.right() - 16.0, rect.top() + 12.0), 4.0, Color32::from_rgb(245, 92, 48));
        }
    }
}

#[allow(clippy::too_many_arguments)]
pub fn vertical_fader(
    ui: &mut egui::Ui,
    id: impl std::hash::Hash,
    label: &str,
    value: &mut f32,
    min: f32,
    max: f32,
    default_val: f32,
    log_scale: bool,
    accent: Color32,
    cap_color: Color32,
    height: f32,
    col_w: f32,
    midi_target: Option<MidiCcTarget>,
    midi_learn: &mut Option<MidiCcTarget>,
) -> bool {
    let _ = id;
    let mut changed = false;
    let is_learning = midi_target.is_some() && *midi_learn == midi_target;
    let total_h = height + 14.0;
    let (full_rect, resp) = ui.allocate_exact_size(Vec2::new(col_w, total_h), Sense::click_and_drag());

    let track_top = full_rect.top() + 6.0;
    let track_bot = full_rect.top() + height - 6.0;
    let span = (track_bot - track_top).max(12.0);

    let mut norm = if log_scale && min > 0.0 && max > min {
        ((*value).clamp(min, max) / min).ln() / (max / min).ln()
    } else {
        ((*value).clamp(min, max) - min) / (max - min).max(1e-6)
    }
    .clamp(0.0, 1.0);

    if resp.dragged() {
        let fine = ui.input(|i| i.modifiers.shift);
        let dy = resp.drag_delta().y;
        if dy.abs() > 0.01 {
            let sens = if fine { 0.35 / span } else { 1.0 / span };
            norm = (norm - dy * sens).clamp(0.0, 1.0);
            *value = if log_scale && min > 0.0 && max > min {
                min * (max / min).powf(norm)
            } else {
                min + norm * (max - min)
            };
            changed = true;
        }
    } else if resp.clicked() {
        if let Some(pos) = resp.interact_pointer_pos() {
            norm = ((track_bot - pos.y) / span).clamp(0.0, 1.0);
            *value = if log_scale && min > 0.0 && max > min {
                min * (max / min).powf(norm)
            } else {
                min + norm * (max - min)
            };
            changed = true;
        }
    }
    if resp.double_clicked() {
        *value = default_val.clamp(min, max);
        changed = true;
    }
    if let Some(tgt) = midi_target {
        resp.clone().context_menu(|ui| {
            if ui.button(format!("MIDI Learn: {}", tgt.name())).clicked() {
                *midi_learn = Some(tgt);
                ui.close_menu();
            }
            if ui.button("Reset to Default").clicked() {
                *value = default_val.clamp(min, max);
                ui.close_menu();
            }
        });
    }

    let p = ui.painter();
    let cx = full_rect.center().x;

    for i in 0..=8 {
        let f = i as f32 / 8.0;
        let ty = track_bot - f * span;
        let len = if i % 4 == 0 { 6.0 } else { 3.0 };
        p.line_segment(
            [Pos2::new(cx - 4.5 - len, ty), Pos2::new(cx - 4.5, ty)],
            Stroke::new(1.0_f32, Color32::from_rgb(138, 144, 158)),
        );
        p.line_segment(
            [Pos2::new(cx + 4.5, ty), Pos2::new(cx + 4.5 + len, ty)],
            Stroke::new(1.0_f32, Color32::from_rgb(138, 144, 158)),
        );
    }

    let slot_rect = Rect::from_min_max(
        Pos2::new(cx - 2.2, track_top - 3.0),
        Pos2::new(cx + 2.2, track_bot + 3.0),
    );
    p.rect_filled(slot_rect, Rounding::same(1.5), Color32::from_rgb(7, 8, 10));
    p.rect_stroke(slot_rect, Rounding::same(1.5), Stroke::new(1.0_f32, Color32::from_rgb(56, 62, 74)));

    let cap_y = track_bot - norm * span;
    if cap_y < track_bot - 1.0 {
        p.line_segment(
            [Pos2::new(cx, cap_y), Pos2::new(cx, track_bot)],
            Stroke::new(1.8_f32, accent.gamma_multiply(0.75)),
        );
    }

    let cap_w = (col_w - 6.0).clamp(14.0, 20.0);
    let cap_rect = Rect::from_center_size(Pos2::new(cx, cap_y), Vec2::new(cap_w, 10.0));
    p.rect_filled(cap_rect, Rounding::same(2.0), cap_color);
    p.rect_stroke(
        cap_rect,
        Rounding::same(2.0),
        Stroke::new(
            if is_learning { 1.8_f32 } else { 1.0_f32 },
            if is_learning {
                Color32::from_rgb(255, 210, 72)
            } else if resp.hovered() || resp.dragged() {
                accent
            } else {
                Color32::from_rgb(130, 138, 154)
            },
        ),
    );
    p.line_segment(
        [
            Pos2::new(cap_rect.left() + 2.0, cap_y),
            Pos2::new(cap_rect.right() - 2.0, cap_y),
        ],
        Stroke::new(1.5_f32, Color32::WHITE),
    );

    p.text(
        Pos2::new(cx, full_rect.bottom() - 5.5),
        Align2::CENTER_CENTER,
        label,
        FontId::proportional(8.2),
        if is_learning {
            Color32::from_rgb(255, 210, 80)
        } else {
            Color32::from_rgb(208, 214, 226)
        },
    );

    let val_str = if max >= 1000.0 {
        format!("{:.0} Hz", *value)
    } else if max <= 1.1 && min >= -0.01 {
        format!("{:.0}%", *value * 100.0)
    } else {
        format!("{:.2}", *value)
    };
    resp.on_hover_text(format!(
        "{label}: {val_str}\nDrag (Shift=fine) • Dbl-click reset • Right-click MIDI Learn"
    ));
    changed
}

/// Fluted Minimoog Model D / Vintage Roland rotary pointer knob with silver cap & radial 0-10 ticks.
#[allow(clippy::too_many_arguments)]
pub fn moog_pointer_knob(
    ui: &mut egui::Ui,
    id: impl std::hash::Hash,
    label: &str,
    value: &mut f32,
    min: f32,
    max: f32,
    default_val: f32,
    log_scale: bool,
    accent: Color32,
    size: f32,
    midi_target: Option<MidiCcTarget>,
    midi_learn: &mut Option<MidiCcTarget>,
) -> bool {
    let _ = id;
    let mut changed = false;
    let is_learning = midi_target.is_some() && *midi_learn == midi_target;
    let col_w = (size + 14.0).max(50.0);

    ui.vertical(|ui| {
        ui.set_width(col_w);
        ui.with_layout(egui::Layout::top_down(egui::Align::Center), |ui| {
            let (rect, resp) =
                ui.allocate_exact_size(Vec2::new(size, size), Sense::click_and_drag());
            let mut norm = if log_scale && min > 0.0 && max > min {
                ((*value).clamp(min, max) / min).ln() / (max / min).ln()
            } else {
                ((*value).clamp(min, max) - min) / (max - min).max(1e-6)
            }
            .clamp(0.0, 1.0);

            if resp.dragged() {
                let fine = ui.input(|i| i.modifiers.shift);
                let sens = if fine { 0.0018 } else { 0.006 };
                let dy = resp.drag_delta().y;
                if dy.abs() > 0.01 {
                    norm = (norm - dy * sens).clamp(0.0, 1.0);
                    *value = if log_scale && min > 0.0 && max > min {
                        min * (max / min).powf(norm)
                    } else {
                        min + norm * (max - min)
                    };
                    changed = true;
                }
            }
            if resp.double_clicked() {
                *value = default_val.clamp(min, max);
                changed = true;
            }
            if let Some(tgt) = midi_target {
                resp.clone().context_menu(|ui| {
                    if ui.button(format!("MIDI Learn: {}", tgt.name())).clicked() {
                        *midi_learn = Some(tgt);
                        ui.close_menu();
                    }
                    if ui.button("Reset to Default").clicked() {
                        *value = default_val.clamp(min, max);
                        ui.close_menu();
                    }
                });
            }

            let p = ui.painter();
            let c = rect.center();
            let r = (size * 0.40).clamp(12.0, 22.0);
            let start_ang = 0.75 * PI;
            let sweep = 1.5 * PI;

            for t in 0..=10 {
                let frac = t as f32 / 10.0;
                let a = start_ang + frac * sweep;
                let dir = Vec2::new(a.cos(), a.sin());
                let p0 = c + dir * (r + 1.8);
                let p1 = c + dir * (r + if t % 2 == 0 { 4.8 } else { 3.2 });
                let col = if frac <= norm + 0.01 {
                    accent
                } else {
                    Color32::from_rgb(136, 140, 148)
                };
                p.line_segment([p0, p1], Stroke::new(1.3_f32, col));
            }

            // Fluted dark-bakelite skirt
            p.circle_filled(c, r, Color32::from_rgb(20, 22, 26));
            for flute in 0..8 {
                let fa = flute as f32 * (TAU / 8.0) + norm * sweep;
                let fd = Vec2::new(fa.cos(), fa.sin());
                p.circle_filled(c + fd * (r - 1.5), 1.6, Color32::from_rgb(44, 48, 56));
            }
            p.circle_stroke(
                c,
                r,
                Stroke::new(
                    if is_learning { 2.0_f32 } else { 1.1_f32 },
                    if is_learning {
                        Color32::from_rgb(255, 200, 60)
                    } else if resp.hovered() || resp.dragged() {
                        accent
                    } else {
                        Color32::from_rgb(86, 92, 104)
                    },
                ),
            );
            // Brushed aluminum center cap
            p.circle_filled(c, r * 0.56, Color32::from_rgb(184, 190, 198));
            p.circle_stroke(c, r * 0.56, Stroke::new(0.8_f32, Color32::from_rgb(92, 96, 106)));

            let ptr_a = start_ang + norm * sweep;
            let ptr_dir = Vec2::new(ptr_a.cos(), ptr_a.sin());
            p.line_segment(
                [c + ptr_dir * 2.5, c + ptr_dir * (r - 1.5)],
                Stroke::new(2.1_f32, Color32::WHITE),
            );

            let val_str = if max >= 1000.0 {
                format!("{:.0} Hz", *value)
            } else if max <= 1.1 && min >= -0.01 {
                format!("{:.0}%", *value * 100.0)
            } else {
                format!("{:.2}", *value)
            };
            resp.on_hover_text(format!(
                "{label}: {val_str}\nDrag (Shift=fine) • Dbl-click reset • Right-click MIDI Learn"
            ));

            ui.label(
                RichText::new(label)
                    .size(9.0)
                    .color(if is_learning {
                        Color32::from_rgb(255, 210, 80)
                    } else {
                        Color32::from_rgb(212, 218, 228)
                    }),
            );
        });
    });
    changed
}

#[allow(clippy::too_many_arguments)]
pub fn rotary_knob(
    ui: &mut egui::Ui,
    id: impl std::hash::Hash,
    label: &str,
    value: &mut f32,
    min: f32,
    max: f32,
    default_val: f32,
    log_scale: bool,
    accent: Color32,
    midi_target: Option<MidiCcTarget>,
    midi_learn: &mut Option<MidiCcTarget>,
) -> bool {
    moog_pointer_knob(
        ui,
        id,
        label,
        value,
        min,
        max,
        default_val,
        log_scale,
        accent,
        40.0,
        midi_target,
        midi_learn,
    )
}

/// Interactive Pitch Bend (spring-back to 0) & Modulation wheels.
pub fn pitch_mod_wheels(
    ui: &mut egui::Ui,
    id_prefix: &str,
    pitch_bend: f32,
    mod_wheel: f32,
    accent: Color32,
) -> (Option<f32>, Option<f32>) {
    let _ = id_prefix;
    let mut out_pitch = None;
    let mut out_mod = None;
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 5.0;
        // Pitch wheel (-1..1, springs to 0 on pointer release)
        let (pr, presp) = ui.allocate_exact_size(Vec2::new(22.0, 74.0), Sense::click_and_drag());
        let mut pb = pitch_bend.clamp(-1.0, 1.0);
        if presp.dragged() {
            if let Some(pos) = presp.interact_pointer_pos() {
                pb = (((pr.center().y - pos.y) / (pr.height() * 0.45))).clamp(-1.0, 1.0);
                out_pitch = Some(pb);
            }
        } else if presp.drag_stopped() || (pb.abs() > 0.001 && !presp.is_pointer_button_down_on()) {
            pb = 0.0;
            out_pitch = Some(0.0);
        }
        draw_knurled_wheel(ui.painter(), pr, (pb + 1.0) * 0.5, "PCH", accent);
        presp.on_hover_text(format!("Pitch Bend Wheel: {:+.2} st (springs to center)", pb * 2.0));

        // Mod wheel (0..1, stays where set)
        let (mr, mresp) = ui.allocate_exact_size(Vec2::new(22.0, 74.0), Sense::click_and_drag());
        let mut mw = mod_wheel.clamp(0.0, 1.0);
        if mresp.dragged() {
            let dy = mresp.drag_delta().y;
            if dy.abs() > 0.01 {
                mw = (mw - dy / 56.0).clamp(0.0, 1.0);
                out_mod = Some(mw);
            }
        } else if mresp.clicked() {
            if let Some(pos) = mresp.interact_pointer_pos() {
                mw = ((mr.bottom() - 14.0 - pos.y) / 48.0).clamp(0.0, 1.0);
                out_mod = Some(mw);
            }
        } else if mresp.double_clicked() {
            mw = 0.0;
            out_mod = Some(0.0);
        }
        draw_knurled_wheel(ui.painter(), mr, mw, "MOD", accent);
        mresp.on_hover_text(format!("Modulation Wheel: {:.0}% (drag up/down)", mw * 100.0));
    });
    (out_pitch, out_mod)
}

fn draw_knurled_wheel(p: &egui::Painter, rect: Rect, norm: f32, lbl: &str, accent: Color32) {
    let slot = Rect::from_min_max(
        Pos2::new(rect.left() + 2.0, rect.top() + 2.0),
        Pos2::new(rect.right() - 2.0, rect.bottom() - 12.0),
    );
    p.rect_filled(slot, Rounding::same(3.0), Color32::from_rgb(10, 11, 14));
    p.rect_stroke(slot, Rounding::same(3.0), Stroke::new(1.0_f32, Color32::from_rgb(56, 62, 74)));
    let wheel = slot.shrink2(Vec2::new(3.0, 4.0));
    p.rect_filled(wheel, Rounding::same(2.0), Color32::from_rgb(36, 40, 48));
    for i in 0..7 {
        let y = wheel.top() + 5.0 + i as f32 * ((wheel.height() - 10.0) / 6.0);
        p.line_segment(
            [Pos2::new(wheel.left() + 2.0, y), Pos2::new(wheel.right() - 2.0, y)],
            Stroke::new(1.0_f32, Color32::from_rgb(20, 22, 26)),
        );
    }
    let notch_y = wheel.bottom() - 4.0 - norm.clamp(0.0, 1.0) * (wheel.height() - 8.0);
    p.line_segment(
        [Pos2::new(wheel.left() + 1.0, notch_y), Pos2::new(wheel.right() - 1.0, notch_y)],
        Stroke::new(2.6_f32, accent),
    );
    p.text(
        Pos2::new(rect.center().x, rect.bottom() - 5.5),
        Align2::CENTER_CENTER,
        lbl,
        FontId::proportional(8.0),
        Color32::from_rgb(196, 202, 214),
    );
}

pub fn drawbar_fader(
    ui: &mut egui::Ui,
    id: impl std::hash::Hash,
    footage: &str,
    color_kind: DrawbarColor,
    value: &mut f32,
) -> bool {
    let mut changed = false;
    let _ = id;
    ui.vertical(|ui| {
        ui.set_width(32.0);
        ui.with_layout(egui::Layout::top_down(egui::Align::Center), |ui| {
            let (rect, resp) =
                ui.allocate_exact_size(Vec2::new(26.0, 102.0), Sense::click_and_drag());
            if resp.dragged() || resp.clicked() {
                if let Some(pos) = resp.interact_pointer_pos() {
                    let top = rect.min.y + 11.0;
                    let bot = rect.max.y - 11.0;
                    let frac = ((pos.y - top) / (bot - top).max(1.0)).clamp(0.0, 1.0);
                    *value = frac;
                    changed = true;
                }
            }
            if resp.double_clicked() {
                *value = 0.0;
                changed = true;
            }

            let p = ui.painter();
            let cx = rect.center().x;
            let track_rect =
                Rect::from_center_size(rect.center(), Vec2::new(10.0, rect.height() - 10.0));
            p.rect_filled(track_rect, Rounding::same(2.0), Color32::from_rgb(14, 15, 19));
            p.rect_stroke(
                track_rect,
                Rounding::same(2.0),
                Stroke::new(1.0_f32, Color32::from_rgb(56, 60, 72)),
            );

            let top = rect.min.y + 11.0;
            let bot = rect.max.y - 11.0;
            for step in 0..=8 {
                let y = top + (step as f32 / 8.0) * (bot - top);
                p.line_segment(
                    [Pos2::new(cx - 9.0, y), Pos2::new(cx - 6.0, y)],
                    Stroke::new(1.0_f32, Color32::from_rgb(86, 92, 106)),
                );
            }
            let handle_y = top + value.clamp(0.0, 1.0) * (bot - top);

            p.rect_filled(
                Rect::from_min_max(
                    Pos2::new(cx - 2.5, rect.min.y + 4.0),
                    Pos2::new(cx + 2.5, handle_y),
                ),
                Rounding::same(1.0),
                Color32::from_rgb(174, 180, 192),
            );

            let (fill, txt_col) = match color_kind {
                DrawbarColor::Brown => (Color32::from_rgb(126, 74, 42), Color32::WHITE),
                DrawbarColor::White => (Color32::from_rgb(238, 234, 222), Color32::from_rgb(20, 22, 26)),
                DrawbarColor::Black => (Color32::from_rgb(40, 42, 50), Color32::WHITE),
            };
            let handle = Rect::from_center_size(Pos2::new(cx, handle_y), Vec2::new(23.0, 16.0));
            p.rect_filled(handle, Rounding::same(3.0), fill);
            p.rect_stroke(
                handle,
                Rounding::same(3.0),
                Stroke::new(1.0_f32, Color32::from_rgb(112, 118, 130)),
            );
            let step_num = (*value * 8.0).round() as u8;
            p.text(
                handle.center(),
                Align2::CENTER_CENTER,
                format!("{step_num}"),
                FontId::proportional(9.5),
                txt_col,
            );

            resp.on_hover_text(format!("{footage} Drawbar: {step_num}/8 (pull down to add)"));
            ui.label(
                RichText::new(footage)
                    .size(9.5)
                    .strong()
                    .color(Color32::from_rgb(218, 220, 230)),
            );
        });
    });
    changed
}

pub fn rhythm_push_button(ui: &mut egui::Ui, label: &str, active: bool, pastel: Color32) -> bool {
    let fill = if active {
        pastel
    } else {
        Color32::from_rgb(38, 42, 54)
    };
    let txt_col = if active {
        Color32::from_rgb(16, 18, 22)
    } else {
        Color32::from_rgb(216, 220, 234)
    };
    let btn = egui::Button::new(RichText::new(label).size(9.5).strong().color(txt_col))
        .fill(fill)
        .rounding(Rounding::same(3.0))
        .stroke(Stroke::new(
            1.0_f32,
            pastel.gamma_multiply(if active { 1.0 } else { 0.45 }),
        ));
    ui.add(btn).clicked()
}

/// Authentic curved dark-brown bakelite Leslie 122 half-moon switch + slatted cabinet rotor grille.
pub fn leslie_half_moon_switch(
    ui: &mut egui::Ui,
    speed: &mut LeslieSpeed,
    anim_time: f64,
    midi_learn: &mut Option<MidiCcTarget>,
) -> bool {
    let mut changed = false;
    egui::Frame::none()
        .fill(Color32::from_rgb(38, 24, 18))
        .rounding(Rounding::same(10.0))
        .inner_margin(egui::Margin::symmetric(8.0, 6.0))
        .stroke(Stroke::new(1.5_f32, Color32::from_rgb(138, 92, 56)))
        .show(ui, |ui| {
            ui.vertical(|ui| {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 6.0;
                    let (cab_r, cab_resp) =
                        ui.allocate_exact_size(Vec2::new(68.0, 30.0), Sense::click());
                    let horn_hz = match *speed {
                        LeslieSpeed::Brake => 0.0,
                        LeslieSpeed::Slow => 0.85,
                        LeslieSpeed::Fast => 6.6,
                    };
                    let drum_hz = horn_hz * 0.72;
                    let horn_a = (anim_time as f32) * horn_hz * TAU;
                    let drum_a = (anim_time as f32) * drum_hz * TAU;
                    let p = ui.painter();
                    p.rect_filled(cab_r, Rounding::same(4.0), Color32::from_rgb(22, 14, 10));
                    for slat in 0..4 {
                        let y = cab_r.top() + 5.0 + slat as f32 * 6.0;
                        p.line_segment(
                            [Pos2::new(cab_r.left() + 3.0, y), Pos2::new(cab_r.right() - 3.0, y)],
                            Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(112, 74, 48, 85)),
                        );
                    }
                    let hc = Pos2::new(cab_r.left() + 17.0, cab_r.center().y);
                    let dc = Pos2::new(cab_r.left() + 42.0, cab_r.center().y);
                    p.circle_stroke(hc, 9.5, Stroke::new(1.3_f32, Color32::from_rgb(226, 176, 98)));
                    let hdir = Vec2::new(horn_a.cos(), horn_a.sin()) * 7.5;
                    p.line_segment([hc - hdir, hc + hdir], Stroke::new(2.2_f32, Color32::from_rgb(255, 224, 148)));
                    p.circle_stroke(dc, 8.5, Stroke::new(1.1_f32, Color32::from_rgb(168, 124, 72)));
                    let ddir = Vec2::new(drum_a.cos(), drum_a.sin()) * 6.5;
                    p.line_segment([dc - ddir, dc + ddir], Stroke::new(1.8_f32, Color32::from_rgb(222, 178, 108)));
                    p.circle_filled(Pos2::new(cab_r.right() - 6.5, cab_r.center().y), 2.8, Color32::from_rgb(255, 132, 46));
                    cab_resp
                        .on_hover_text("Leslie 122 Cabinet (Horn + Bass Drum + Tube) • Right-click MIDI Learn")
                        .context_menu(|ui| {
                            if ui.button("MIDI Learn: Rotor Speed").clicked() {
                                *midi_learn = Some(MidiCcTarget::TrackLeslieSpeed);
                                ui.close_menu();
                            }
                        });

                    let (hm_r, hm_resp) =
                        ui.allocate_exact_size(Vec2::new(90.0, 30.0), Sense::click());
                    if hm_resp.clicked() {
                        if let Some(pos) = hm_resp.interact_pointer_pos() {
                            let fx = ((pos.x - hm_r.left()) / hm_r.width()).clamp(0.0, 1.0);
                            *speed = if fx < 0.33 {
                                LeslieSpeed::Slow
                            } else if fx < 0.67 {
                                LeslieSpeed::Brake
                            } else {
                                LeslieSpeed::Fast
                            };
                            changed = true;
                        }
                    }
                    let hp = ui.painter();
                    hp.rect_filled(
                        Rect::from_min_max(Pos2::new(hm_r.left(), hm_r.bottom() - 15.0), hm_r.max),
                        Rounding::same(7.0),
                        Color32::from_rgb(26, 18, 14),
                    );
                    let piv = Pos2::new(hm_r.center().x, hm_r.bottom() - 7.0);
                    let ang = match *speed {
                        LeslieSpeed::Slow => -2.35_f32,
                        LeslieSpeed::Brake => -PI * 0.5,
                        LeslieSpeed::Fast => -0.78_f32,
                    };
                    let tip = piv + Vec2::new(ang.cos(), ang.sin()) * 15.0;
                    hp.line_segment([piv, tip], Stroke::new(3.0_f32, Color32::from_rgb(218, 224, 234)));
                    hp.circle_filled(tip, 3.4, Color32::from_rgb(245, 226, 184));
                    hm_resp.on_hover_text("Bakelite Half-Moon Switch (Click Left=Chorale / Mid=Stop / Right=Tremolo)");
                });

                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 3.0;
                    for &(sp, lbl, col) in &[
                        (LeslieSpeed::Slow, "CHORALE", Color32::from_rgb(120, 220, 172)),
                        (LeslieSpeed::Brake, "STOP", Color32::from_rgb(228, 130, 108)),
                        (LeslieSpeed::Fast, "TREMOLO", Color32::from_rgb(255, 196, 86)),
                    ] {
                        let active = *speed == sp;
                        let btn = egui::Button::new(
                            RichText::new(lbl).size(9.0).strong().color(if active {
                                Color32::from_rgb(16, 18, 22)
                            } else {
                                Color32::WHITE
                            }),
                        )
                        .fill(if active { col } else { Color32::from_rgb(48, 36, 30) });
                        if ui.add(btn).clicked() {
                            *speed = sp;
                            changed = true;
                        }
                    }
                });
            });
        });
    changed
}

fn draw_patch_cable(painter: &egui::Painter, from: Pos2, to: Pos2, color: Color32) {
    let sag = 16.0 + (from.x - to.x).abs() * 0.10;
    let mid_y = from.y.max(to.y) + sag;
    let c1 = Pos2::new(from.x + (to.x - from.x) * 0.25, mid_y);
    let c2 = Pos2::new(from.x + (to.x - from.x) * 0.75, mid_y);
    painter.add(Shape::CubicBezier(CubicBezierShape::from_points_stroke(
        [from, c1, c2, to],
        false,
        Color32::TRANSPARENT,
        Stroke::new(4.2_f32, Color32::from_rgba_unmultiplied(6, 8, 10, 150)),
    )));
    painter.add(Shape::CubicBezier(CubicBezierShape::from_points_stroke(
        [from, c1, c2, to],
        false,
        Color32::TRANSPARENT,
        Stroke::new(2.2_f32, color),
    )));
    painter.circle_filled(from, 3.0, color);
    painter.circle_filled(to, 3.0, color);
}

pub fn draw_crt_oscilloscope(
    ui: &mut egui::Ui,
    width: f32,
    height: f32,
    scope_buf: &[f32],
    accent: Color32,
    adsr_opt: Option<(f32, f32, f32, f32)>,
) {
    let (rect, _) = ui.allocate_exact_size(Vec2::new(width.max(120.0), height), Sense::hover());
    let p = ui.painter();
    p.rect_filled(rect, Rounding::same(5.0), Color32::from_rgb(9, 13, 12));
    p.rect_stroke(
        rect,
        Rounding::same(5.0),
        Stroke::new(1.5_f32, Color32::from_rgb(56, 62, 74)),
    );

    let grid_col = Color32::from_rgba_unmultiplied(80, 130, 96, 55);
    for i in 1..4 {
        let y = rect.top() + rect.height() * (i as f32 / 4.0);
        p.line_segment(
            [Pos2::new(rect.left() + 4.0, y), Pos2::new(rect.right() - 4.0, y)],
            Stroke::new(1.0_f32, grid_col),
        );
    }
    for i in 1..6 {
        let x = rect.left() + rect.width() * (i as f32 / 6.0);
        p.line_segment(
            [Pos2::new(x, rect.top() + 4.0), Pos2::new(x, rect.bottom() - 4.0)],
            Stroke::new(1.0_f32, grid_col),
        );
    }

    if let Some((a, d, s, r)) = adsr_opt {
        let total = (a + d + 0.35 + r).max(0.4);
        let pad_x = rect.left() + 8.0;
        let usable_w = (rect.width() - 16.0).max(20.0);
        let base_y = rect.bottom() - 7.0;
        let peak_y = rect.top() + 7.0;
        let x1 = pad_x + usable_w * (a / total);
        let x2 = x1 + usable_w * (d / total);
        let x3 = x2 + usable_w * (0.35 / total);
        let x4 = rect.right() - 8.0;
        let sy = base_y - s.clamp(0.0, 1.0) * (base_y - peak_y);
        let env_pts = [
            Pos2::new(pad_x, base_y),
            Pos2::new(x1, peak_y),
            Pos2::new(x2, sy),
            Pos2::new(x3, sy),
            Pos2::new(x4, base_y),
        ];
        p.add(Shape::line(
            env_pts.to_vec(),
            Stroke::new(1.5_f32, accent.gamma_multiply(0.55)),
        ));
    }

    let cy = rect.center().y;
    let amp = (rect.height() * 0.36).max(6.0);
    let inner_w = (rect.width() - 10.0).max(16.0);
    if scope_buf.len() >= 2 {
        let n = scope_buf.len().min(128);
        let pts: Vec<Pos2> = (0..n)
            .map(|i| {
                let x = rect.left() + 5.0 + (i as f32 / (n - 1) as f32) * inner_w;
                let s = scope_buf[i * scope_buf.len() / n].clamp(-1.0, 1.0);
                Pos2::new(x, cy - s * amp)
            })
            .collect();
        p.add(Shape::line(
            pts,
            Stroke::new(1.8_f32, Color32::from_rgb(108, 244, 152)),
        ));
    } else {
        p.line_segment(
            [Pos2::new(rect.left() + 5.0, cy), Pos2::new(rect.right() - 5.0, cy)],
            Stroke::new(1.4_f32, Color32::from_rgb(90, 210, 130)),
        );
    }
}

pub fn draw_mini_step_strip(ui: &mut egui::Ui, state: &RackStepStripState<'_>) -> Option<usize> {
    let mut toggled: Option<usize> = None;
    ui.vertical(|ui| {
        ui.label(RichText::new(state.label).size(9.5).strong().color(state.accent));
        ui.add_space(3.0);
        let avail_w = ui.available_width().max(220.0);
        let gap = 3.0_f32;
        let led_w = ((avail_w - gap * 15.0) / 16.0).clamp(11.0, 30.0);
        let led_h = 22.0_f32;
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = gap;
            for i in 0..16 {
                let (rect, resp) =
                    ui.allocate_exact_size(Vec2::new(led_w, led_h), Sense::click());
                if resp.clicked() {
                    toggled = Some(i);
                }
                let active = state.active_steps[i];
                let is_cur = state.current_step == Some(i);
                let is_beat = i % 4 == 0;
                let fill = if active {
                    if is_cur { Color32::WHITE } else { state.accent }
                } else if is_cur {
                    state.accent.gamma_multiply(0.45)
                } else if is_beat {
                    Color32::from_rgb(42, 46, 58)
                } else {
                    Color32::from_rgb(30, 34, 44)
                };
                let p = ui.painter();
                p.rect_filled(rect, Rounding::same(3.0), fill);
                p.rect_stroke(
                    rect,
                    Rounding::same(3.0),
                    Stroke::new(
                        if is_cur { 1.6_f32 } else { 1.0_f32 },
                        if is_cur { Color32::WHITE } else { Color32::from_rgb(64, 70, 84) },
                    ),
                );
                let abs_step = state.step_offset + i + 1;
                if led_w >= 18.0 {
                    p.text(
                        rect.center(),
                        Align2::CENTER_CENTER,
                        format!("{}", abs_step),
                        FontId::proportional(8.5),
                        if active { Color32::from_rgb(16, 18, 22) } else { Color32::from_rgb(150, 158, 174) },
                    );
                }
                resp.on_hover_text(format!("Step {} (click to toggle)", abs_step));
            }
        });
    });
    toggled
}

pub fn render_hardware_keyboard_apron(
    ui: &mut egui::Ui,
    id_prefix: &str,
    state: &HardwareKeyboardState<'_>,
) -> HardwareKeyboardOutput {
    let _ = id_prefix;
    let mut out = HardwareKeyboardOutput::default();
    let total_w = ui.available_width();
    let cheek_w = if state.show_wheels { 196.0_f32 } else { 142.0_f32 };
    let kb_h = 84.0_f32;

    egui::Frame::none()
        .fill(Color32::from_rgb(14, 16, 20))
        .rounding(Rounding::same(5.0))
        .inner_margin(egui::Margin::symmetric(6.0, 6.0))
        .stroke(Stroke::new(1.0_f32, Color32::from_rgb(56, 62, 74)))
        .show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 6.0;
                ui.allocate_ui(Vec2::new(cheek_w, kb_h), |ui| {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 5.0;
                        if state.show_wheels {
                            let (pb, mw) = pitch_mod_wheels(
                                ui,
                                id_prefix,
                                state.pitch_bend,
                                state.mod_wheel,
                                state.accent,
                            );
                            out.pitch_bend = pb;
                            out.mod_wheel = mw;
                        }
                        ui.vertical(|ui| {
                            ui.horizontal(|ui| {
                                ui.spacing_mut().item_spacing.x = 3.0;
                                if ui.small_button("OCT-").clicked() {
                                    out.octave_delta = -1;
                                }
                                if ui.small_button("OCT+").clicked() {
                                    out.octave_delta = 1;
                                }
                                let hold_btn = egui::Button::new(
                                    RichText::new("HOLD")
                                        .size(9.5)
                                        .strong()
                                        .color(if state.hold_latch {
                                            Color32::from_rgb(16, 18, 22)
                                        } else {
                                            Color32::from_rgb(220, 226, 238)
                                        }),
                                )
                                .fill(if state.hold_latch {
                                    Color32::from_rgb(255, 198, 72)
                                } else {
                                    Color32::from_rgb(36, 40, 50)
                                });
                                if ui
                                    .add(hold_btn)
                                    .on_hover_text("HOLD / LATCH: click keys to latch notes sustained while tweaking knobs & cords")
                                    .clicked()
                                {
                                    out.toggle_hold = true;
                                }
                            });
                            let span_text = format!(
                                "{}–{} ({:+})",
                                note_name(state.base_midi),
                                note_name((state.base_midi + 24).min(108)),
                                state.octave_offset
                            );
                            ui.label(RichText::new(span_text).size(10.0).strong().color(state.accent));
                            ui.horizontal(|ui| {
                                ui.spacing_mut().item_spacing.x = 4.0;
                                let mode_col = if state.is_poly {
                                    Color32::from_rgb(112, 212, 255)
                                } else {
                                    Color32::from_rgb(245, 176, 86)
                                };
                                ui.label(
                                    RichText::new(if state.is_poly { "POLY" } else { "MONO" })
                                        .size(9.0)
                                        .strong()
                                        .color(mode_col),
                                );
                                if state.is_solo {
                                    ui.label(
                                        RichText::new("SOLO")
                                            .size(9.0)
                                            .strong()
                                            .color(Color32::from_rgb(255, 210, 68)),
                                    );
                                }
                                if state.is_armed {
                                    ui.label(
                                        RichText::new("●REC")
                                            .size(9.0)
                                            .strong()
                                            .color(Color32::from_rgb(236, 72, 86)),
                                    );
                                }
                            });
                            ui.label(RichText::new("QWERTY A–' or Click").size(9.0).weak());
                        });
                    });
                });

                let kb_w = (total_w - cheek_w - 22.0).max(200.0);
                let (kb_rect, kb_resp) =
                    ui.allocate_exact_size(Vec2::new(kb_w, kb_h), Sense::click_and_drag());

                let white_w = kb_rect.width() / 15.0;
                let black_w = (white_w * 0.60).clamp(10.0, 24.0);
                let black_h = (kb_rect.height() * 0.56).round();

                let white_rect = |wi: usize| {
                    let x0 = kb_rect.left() + wi as f32 * white_w;
                    let x1 = x0 + white_w - 1.5;
                    Rect::from_min_max(
                        Pos2::new(x0, kb_rect.top()),
                        Pos2::new(x1, kb_rect.bottom()),
                    )
                };
                let black_rect = |w_idx: usize| {
                    let cx = kb_rect.left() + (w_idx + 1) as f32 * white_w - 0.75;
                    Rect::from_min_max(
                        Pos2::new(cx - black_w * 0.5, kb_rect.top()),
                        Pos2::new(cx + black_w * 0.5, kb_rect.top() + black_h),
                    )
                };

                let find_semi = |pos: Pos2| -> Option<i8> {
                    for &(w_idx, semi) in &BLACK_LAYOUT {
                        if black_rect(w_idx).contains(pos) {
                            return Some(semi);
                        }
                    }
                    for (wi, &semi) in WHITE_SEMIS.iter().enumerate() {
                        if white_rect(wi).contains(pos) {
                            return Some(semi);
                        }
                    }
                    None
                };

                if kb_resp.clicked() {
                    if let Some(pos) = kb_resp.interact_pointer_pos() {
                        if let Some(semi) = find_semi(pos) {
                            out.clicked_midi =
                                Some((state.base_midi as i16 + semi as i16).clamp(12, 108) as u8);
                        }
                    }
                }
                if kb_resp.is_pointer_button_down_on() {
                    if let Some(pos) = kb_resp.interact_pointer_pos() {
                        if let Some(semi) = find_semi(pos) {
                            out.pointer_down_midi =
                                Some((state.base_midi as i16 + semi as i16).clamp(12, 108) as u8);
                        }
                    }
                } else {
                    out.pointer_released = true;
                }

                let active_col = if state.is_armed {
                    Color32::from_rgb(232, 62, 78)
                } else {
                    state.accent
                };
                let latch_col = Color32::from_rgb(255, 198, 72);
                let root_pc = state.root_note % 12;
                let painter = ui.painter();

                for (wi, &semi) in WHITE_SEMIS.iter().enumerate() {
                    let rect = white_rect(wi);
                    let midi = (state.base_midi as i16 + semi as i16).clamp(12, 108) as u8;
                    let held = state.held_midi.contains(&midi);
                    let latched = state.latched_midi.contains(&midi);
                    let pc = (midi + 12 - root_pc) % 12;
                    let in_scale = state.scale_intervals.contains(&pc);
                    let is_root = pc == 0;
                    let bg = if held {
                        active_col
                    } else if latched {
                        latch_col
                    } else if is_root {
                        Color32::from_rgb(246, 245, 240)
                    } else {
                        Color32::from_rgb(226, 224, 218)
                    };
                    painter.rect_filled(rect, Rounding::same(3.5), bg);
                    painter.rect_filled(
                        Rect::from_min_max(
                            Pos2::new(rect.left() + 1.0, rect.bottom() - 4.0),
                            Pos2::new(rect.right() - 1.0, rect.bottom()),
                        ),
                        Rounding::same(2.0),
                        if held {
                            active_col.gamma_multiply(0.8)
                        } else if latched {
                            latch_col.gamma_multiply(0.8)
                        } else {
                            Color32::from_rgb(176, 174, 168)
                        },
                    );
                    painter.rect_stroke(
                        rect,
                        Rounding::same(3.5),
                        Stroke::new(
                            1.0_f32,
                            if held || latched {
                                Color32::WHITE
                            } else {
                                Color32::from_rgb(64, 68, 78)
                            },
                        ),
                    );
                    if !held && !latched && in_scale {
                        painter.circle_filled(
                            Pos2::new(rect.center().x, rect.bottom() - 21.0),
                            2.2,
                            if is_root { state.accent } else { Color32::from_rgb(122, 130, 146) },
                        );
                    }
                    if white_w >= 24.0 {
                        if let Some(&(_, klbl)) = KEY_HINT_FOR_SEMI.iter().find(|&&(s, _)| s == semi) {
                            painter.text(
                                Pos2::new(rect.center().x, rect.bottom() - 10.5),
                                Align2::CENTER_CENTER,
                                klbl,
                                FontId::proportional(8.5),
                                if held || latched {
                                    Color32::from_rgb(16, 18, 22)
                                } else {
                                    Color32::from_rgb(76, 82, 94)
                                },
                            );
                        }
                    }
                }

                for &(w_idx, semi) in &BLACK_LAYOUT {
                    let rect = black_rect(w_idx);
                    let midi = (state.base_midi as i16 + semi as i16).clamp(12, 108) as u8;
                    let held = state.held_midi.contains(&midi);
                    let latched = state.latched_midi.contains(&midi);
                    let bg = if held {
                        active_col
                    } else if latched {
                        latch_col
                    } else {
                        Color32::from_rgb(24, 26, 32)
                    };
                    painter.rect_filled(rect, Rounding::same(2.5), bg);
                    painter.rect_stroke(
                        rect,
                        Rounding::same(2.5),
                        Stroke::new(
                            1.0_f32,
                            if held || latched {
                                Color32::WHITE
                            } else {
                                Color32::from_rgb(78, 84, 96)
                            },
                        ),
                    );
                    if black_w >= 14.0 {
                        if let Some(&(_, klbl)) = KEY_HINT_FOR_SEMI.iter().find(|&&(s, _)| s == semi) {
                            painter.text(
                                Pos2::new(rect.center().x, rect.bottom() - 9.0),
                                Align2::CENTER_CENTER,
                                klbl,
                                FontId::proportional(8.0),
                                if held || latched {
                                    Color32::from_rgb(14, 16, 20)
                                } else {
                                    Color32::from_rgb(190, 196, 210)
                                },
                            );
                        }
                    }
                }
            });
        });
    out
}

const fn green_cap_color() -> Color32 {
    Color32::from_rgb(104, 212, 134)
}

// ============================================================================
// 1. ARP 2600 SEMI-MODULAR ROAD-CASE SYNTHESIZER + SEQUENCER 1601
// ============================================================================

#[allow(clippy::too_many_arguments)]
fn bay_arp_vco1(
    ui: &mut egui::Ui,
    a: &mut Arp2600Params,
    w: f32,
    fh: f32,
    bh: f32,
    acc: Color32,
    wcap: Color32,
    ocap: Color32,
    bcap: Color32,
    ml: &mut Option<MidiCcTarget>,
    idp: &str,
) {
    let fw = ((w - 22.0) / 4.0).clamp(24.0, 32.0);
    silkscreen_bay(ui, "VCO 1", acc, w, bh, |ui| {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 2.0;
            vertical_fader(ui, (idp, "a_1c"), "CRS", &mut a.vco1_coarse, -24.0, 24.0, 0.0, false, acc, ocap, fh, fw, None, ml);
            vertical_fader(ui, (idp, "a_1f"), "FIN", &mut a.vco1_fine, -1.0, 1.0, 0.0, false, acc, wcap, fh, fw, None, ml);
            vertical_fader(ui, (idp, "a_1l"), "LVL", &mut a.vco1_level, 0.0, 1.0, 0.85, false, acc, wcap, fh, fw, None, ml);
            vertical_fader(ui, (idp, "a_1fm"), "FM", &mut a.vco1_fm_amt, 0.0, 1.0, 0.0, false, acc, bcap, fh, fw, None, ml);
        });
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 3.0;
            if waveform_icon_button(ui, (idp, "a_w1s"), 2, a.vco1_wave == 0, acc, "Sawtooth") {
                a.vco1_wave = 0;
            }
            if waveform_icon_button(ui, (idp, "a_w1q"), 4, a.vco1_wave == 1, acc, "Square") {
                a.vco1_wave = 1;
            }
        });
    });
}

#[allow(clippy::too_many_arguments)]
fn bay_arp_vco2(
    ui: &mut egui::Ui,
    a: &mut Arp2600Params,
    w: f32,
    fh: f32,
    bh: f32,
    acc: Color32,
    wcap: Color32,
    ocap: Color32,
    bcap: Color32,
    ml: &mut Option<MidiCcTarget>,
    idp: &str,
) {
    let fw = ((w - 26.0) / 5.0).clamp(24.0, 32.0);
    silkscreen_bay(ui, "VCO 2", acc, w, bh, |ui| {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 2.0;
            vertical_fader(ui, (idp, "a_2c"), "CRS", &mut a.vco2_coarse, -24.0, 24.0, 0.0, false, acc, ocap, fh, fw, None, ml);
            vertical_fader(ui, (idp, "a_2f"), "FIN", &mut a.vco2_fine, -1.0, 1.0, 0.09, false, acc, wcap, fh, fw, None, ml);
            vertical_fader(ui, (idp, "a_2pw"), "PW", &mut a.vco2_pw, 0.08, 0.92, 0.38, false, acc, bcap, fh, fw, None, ml);
            vertical_fader(ui, (idp, "a_2l"), "LVL", &mut a.vco2_level, 0.0, 1.0, 0.72, false, acc, wcap, fh, fw, None, ml);
            vertical_fader(ui, (idp, "a_2fm"), "FM", &mut a.vco2_fm_amt, 0.0, 1.0, 0.0, false, acc, bcap, fh, fw, None, ml);
        });
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = Vec2::new(2.0, 2.0);
            for (kind, wi, tip) in [(2u8, 0u8, "Saw"), (3, 1, "Pulse"), (0, 2, "Tri"), (1, 3, "Sine")] {
                if waveform_icon_button(ui, (idp, "a_w2", wi), kind, a.vco2_wave == wi, acc, tip) {
                    a.vco2_wave = wi;
                }
            }
            if rhythm_push_button(ui, "SYNC", a.vco2_sync, acc) {
                a.vco2_sync = !a.vco2_sync;
            }
        });
    });
}

#[allow(clippy::too_many_arguments)]
fn bay_arp_vco3(
    ui: &mut egui::Ui,
    a: &mut Arp2600Params,
    w: f32,
    fh: f32,
    bh: f32,
    acc: Color32,
    wcap: Color32,
    ocap: Color32,
    ml: &mut Option<MidiCcTarget>,
    idp: &str,
) {
    let fw = ((w - 20.0) / 3.0).clamp(24.0, 32.0);
    silkscreen_bay(ui, "VCO 3", acc, w, bh, |ui| {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 2.0;
            vertical_fader(ui, (idp, "a_3c"), "CRS", &mut a.vco3_coarse, -24.0, 24.0, -12.0, false, acc, ocap, fh, fw, None, ml);
            vertical_fader(ui, (idp, "a_3f"), "FIN", &mut a.vco3_fine, -1.0, 1.0, -0.06, false, acc, wcap, fh, fw, None, ml);
            vertical_fader(ui, (idp, "a_3l"), "LVL", &mut a.vco3_level, 0.0, 1.0, 0.55, false, acc, wcap, fh, fw, None, ml);
        });
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = Vec2::new(2.0, 2.0);
            for (kind, wi, tip) in [(2u8, 0u8, "Saw"), (4, 1, "Pulse"), (0, 2, "Tri")] {
                if waveform_icon_button(ui, (idp, "a_w3", wi), kind, a.vco3_wave == wi, acc, tip) {
                    a.vco3_wave = wi;
                }
            }
            if rhythm_push_button(ui, "LF", a.vco3_lfo_mode, green_cap_color()) {
                a.vco3_lfo_mode = !a.vco3_lfo_mode;
            }
            if rhythm_push_button(ui, "KBD", a.vco3_kbd_track, Color32::from_rgb(110, 190, 245)) {
                a.vco3_kbd_track = !a.vco3_kbd_track;
            }
        });
    });
}

#[allow(clippy::too_many_arguments)]
fn bay_arp_ring_sh(
    ui: &mut egui::Ui,
    a: &mut Arp2600Params,
    w: f32,
    fh: f32,
    bh: f32,
    acc: Color32,
    ycap: Color32,
    bcap: Color32,
    ml: &mut Option<MidiCcTarget>,
    idp: &str,
) {
    let fw = ((w - 32.0) / 7.0).clamp(22.0, 30.0);
    silkscreen_bay(ui, "RING MOD / NOISE / S&H", acc, w, bh, |ui| {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 2.0;
            vertical_fader(ui, (idp, "a_rng"), "RNG", &mut a.ring_mod_level, 0.0, 1.0, 0.0, false, acc, ycap, fh, fw, None, ml);
            vertical_fader(ui, (idp, "a_nos"), "NOS", &mut a.noise_level, 0.0, 1.0, 0.04, false, acc, bcap, fh, fw, None, ml);
            vertical_fader(ui, (idp, "a_clr"), "CLR", &mut a.noise_color, 0.0, 1.0, 0.35, false, acc, Color32::from_rgb(220, 90, 86), fh, fw, None, ml);
            vertical_fader(ui, (idp, "a_shr"), "RATE", &mut a.sh_rate, 0.4, 24.0, 6.2, true, acc, green_cap_color(), fh, fw, None, ml);
            vertical_fader(ui, (idp, "a_shl"), "LAG", &mut a.sh_lag, 0.0, 1.0, 0.08, false, acc, green_cap_color(), fh, fw, None, ml);
            vertical_fader(ui, (idp, "a_shv"), ">VCO", &mut a.sh_to_vco, 0.0, 1.0, 0.0, false, acc, green_cap_color(), fh, fw, None, ml);
            vertical_fader(ui, (idp, "a_shf"), ">VCF", &mut a.sh_to_vcf, 0.0, 1.0, 0.0, false, acc, green_cap_color(), fh, fw, None, ml);
        });
    });
}

#[allow(clippy::too_many_arguments)]
fn bay_arp_vcf(
    ui: &mut egui::Ui,
    a: &mut Arp2600Params,
    w: f32,
    fh: f32,
    bh: f32,
    acc: Color32,
    wcap: Color32,
    ocap: Color32,
    bcap: Color32,
    ml: &mut Option<MidiCcTarget>,
    idp: &str,
) {
    let fw = ((w - 28.0) / 6.0).clamp(24.0, 32.0);
    silkscreen_bay(ui, "VCF 4012 / 4072", acc, w, bh, |ui| {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 2.0;
            vertical_fader(ui, (idp, "a_cut"), "CUT", &mut a.vcf_cutoff, 30.0, 16_000.0, 1650.0, true, acc, ocap, fh, fw, Some(MidiCcTarget::TrackCutoff), ml);
            vertical_fader(ui, (idp, "a_res"), "RES", &mut a.vcf_res, 0.0, 0.97, 0.42, false, acc, ocap, fh, fw, Some(MidiCcTarget::TrackResonance), ml);
            vertical_fader(ui, (idp, "a_ktr"), "KTR", &mut a.vcf_kbd_track, 0.0, 1.0, 0.55, false, acc, bcap, fh, fw, None, ml);
            vertical_fader(ui, (idp, "a_ads"), "ADSR", &mut a.vcf_adsr_amt, -1.0, 1.0, 0.62, false, acc, wcap, fh, fw, None, ml);
            vertical_fader(ui, (idp, "a_arf"), "AR", &mut a.vcf_ar_amt, -1.0, 1.0, 0.15, false, acc, wcap, fh, fw, None, ml);
            vertical_fader(ui, (idp, "a_afm"), "FM2", &mut a.vcf_audio_mod, 0.0, 1.0, 0.0, false, acc, bcap, fh, fw, None, ml);
        });
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 4.0;
            if rhythm_push_button(ui, "4012 CRISP", a.vcf_filter_type == 0, acc) {
                a.vcf_filter_type = 0;
            }
            if rhythm_push_button(ui, "4072 WARM", a.vcf_filter_type == 1, Color32::from_rgb(245, 198, 92)) {
                a.vcf_filter_type = 1;
            }
        });
    });
}

#[allow(clippy::too_many_arguments)]
fn bay_arp_env_vca(
    ui: &mut egui::Ui,
    a: &mut Arp2600Params,
    w: f32,
    fh: f32,
    bh: f32,
    acc: Color32,
    wcap: Color32,
    ocap: Color32,
    bcap: Color32,
    ml: &mut Option<MidiCcTarget>,
    idp: &str,
) {
    let fw = ((w - 40.0) / 10.0).clamp(22.0, 30.0);
    silkscreen_bay(ui, "ADSR + AR ENVELOPES + VCA", acc, w, bh, |ui| {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 2.0;
            vertical_fader(ui, (idp, "a_aa"), "ATK", &mut a.adsr_a, 0.002, 1.5, 0.006, true, acc, wcap, fh, fw, None, ml);
            vertical_fader(ui, (idp, "a_ad"), "DEC", &mut a.adsr_d, 0.02, 2.5, 0.34, true, acc, wcap, fh, fw, None, ml);
            vertical_fader(ui, (idp, "a_as"), "SUS", &mut a.adsr_s, 0.0, 1.0, 0.58, false, acc, wcap, fh, fw, None, ml);
            vertical_fader(ui, (idp, "a_ar"), "REL", &mut a.adsr_r, 0.02, 3.0, 0.24, true, acc, wcap, fh, fw, None, ml);
            vertical_fader(ui, (idp, "a_ra"), "AR-A", &mut a.ar_a, 0.002, 1.5, 0.012, true, acc, bcap, fh, fw, None, ml);
            vertical_fader(ui, (idp, "a_rr"), "AR-R", &mut a.ar_r, 0.02, 3.0, 0.28, true, acc, bcap, fh, fw, None, ml);
            vertical_fader(ui, (idp, "a_va"), "AD>V", &mut a.vca_adsr_amt, 0.0, 1.0, 0.85, false, acc, ocap, fh, fw, None, ml);
            vertical_fader(ui, (idp, "a_vr"), "AR>V", &mut a.vca_ar_amt, 0.0, 1.0, 0.20, false, acc, ocap, fh, fw, None, ml);
            vertical_fader(ui, (idp, "a_vi"), "INIT", &mut a.vca_initial_gain, 0.0, 0.5, 0.0, false, acc, Color32::from_rgb(245, 200, 90), fh, fw, None, ml);
            vertical_fader(ui, (idp, "a_vd"), "DRV", &mut a.vca_drive, 0.0, 1.0, 0.18, false, acc, ocap, fh, fw, Some(MidiCcTarget::TrackDrive), ml);
        });
    });
}

#[allow(clippy::too_many_arguments)]
fn bay_arp_out(
    ui: &mut egui::Ui,
    a: &mut Arp2600Params,
    poly_mode_sync: &mut bool,
    w: f32,
    fh: f32,
    bh: f32,
    acc: Color32,
    bcap: Color32,
    ml: &mut Option<MidiCcTarget>,
    idp: &str,
) {
    let fw = ((w - 22.0) / 2.0).clamp(24.0, 32.0);
    silkscreen_bay(ui, "SPRING / MODE", acc, w, bh, |ui| {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 3.0;
            vertical_fader(ui, (idp, "a_spr"), "SPRG", &mut a.spring_reverb, 0.0, 1.0, 0.22, false, acc, bcap, fh, fw, None, ml);
            vertical_fader(ui, (idp, "a_gld"), "GLID", &mut a.portamento, 0.0, 0.8, 0.08, false, acc, bcap, fh, fw, None, ml);
        });
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = Vec2::new(2.0, 2.0);
            for &(vm, lbl) in &[(0u8, "MONO"), (1, "DUO"), (2, "POLY")] {
                if rhythm_push_button(ui, lbl, a.voice_mode == vm, acc) {
                    a.voice_mode = vm;
                    *poly_mode_sync = vm >= 1;
                }
            }
        });
    });
}

fn bay_arp_patchbay(
    ui: &mut egui::Ui,
    a: &mut Arp2600Params,
    w: f32,
    accent: Color32,
    idp: &str,
) {
    let cord_colors = [
        Color32::from_rgb(245, 138, 48),
        Color32::from_rgb(104, 224, 134),
        Color32::from_rgb(110, 196, 255),
        Color32::from_rgb(248, 212, 92),
        Color32::from_rgb(236, 98, 138),
        Color32::from_rgb(190, 148, 248),
    ];
    let mem_id = egui::Id::new((idp, "armed_patch_src"));
    let mut armed_src: Option<u8> = ui.ctx().data(|d| d.get_temp(mem_id)).unwrap_or(None);

    silkscreen_bay(ui, "INTERACTIVE PATCHBAY (CLICK SRC -> DST)", accent, w, 142.0, |ui| {
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = Vec2::new(4.0, 2.0);
            ui.label(
                RichText::new(if let Some(s) = armed_src {
                    format!("Plug: {} -> click DST jack", Arp2600Params::SRC_NAMES[s as usize % 8])
                } else {
                    format!("{} cords patched • Click SRC then DST", a.patch_cords.len())
                })
                .size(9.0)
                .color(Color32::from_rgb(196, 204, 218)),
            );
            if ui.small_button("Default").clicked() {
                a.patch_cords = vec![
                    ArpPatchCord { src: 3, dst: 4, amount: 0.55 },
                    ArpPatchCord { src: 0, dst: 2, amount: 0.32 },
                ];
                armed_src = None;
            }
            if ui.small_button("Unplug All").clicked() {
                a.patch_cords.clear();
                armed_src = None;
            }
        });

        let (pb_rect, _) =
            ui.allocate_exact_size(Vec2::new(ui.available_width().max(220.0), 92.0), Sense::hover());
        let src_y = pb_rect.top() + 18.0;
        let dst_y = pb_rect.bottom() - 20.0;
        let col_step = (pb_rect.width() - 28.0) / 7.0;
        let compact = col_step < 44.0;

        let src_short = ["O3", "S&H", "NOS", "ADSR", "AR", "RNG", "O1", "O2"];
        let dst_short = ["O1F", "O2F", "O2W", "O3F", "VCF", "RES", "VCA", "SHN"];

        let mut src_pos = [Pos2::ZERO; 8];
        let mut dst_pos = [Pos2::ZERO; 8];
        for i in 0..8 {
            let x = pb_rect.left() + 14.0 + i as f32 * col_step;
            src_pos[i] = Pos2::new(x, src_y);
            dst_pos[i] = Pos2::new(x, dst_y);
        }

        // Interaction hits first
        for i in 0..8 {
            let sr = Rect::from_center_size(src_pos[i], Vec2::new(22.0, 24.0));
            let sresp = ui.interact(sr, ui.id().with(("arp_src", i)), Sense::click());
            if sresp.clicked() {
                armed_src = if armed_src == Some(i as u8) { None } else { Some(i as u8) };
            }
            sresp.on_hover_text(format!("OUT: {} (click to patch)", Arp2600Params::SRC_NAMES[i]));

            let dr = Rect::from_center_size(dst_pos[i], Vec2::new(22.0, 24.0));
            let dresp = ui.interact(dr, ui.id().with(("arp_dst", i)), Sense::click());
            if dresp.clicked() {
                if let Some(s) = armed_src {
                    if let Some(pos) = a.patch_cords.iter().position(|c| c.src == s && c.dst == i as u8) {
                        a.patch_cords.remove(pos);
                    } else {
                        a.patch_cords.push(ArpPatchCord { src: s, dst: i as u8, amount: 0.62 });
                    }
                    armed_src = None;
                } else if let Some(pos) = a.patch_cords.iter().rposition(|c| c.dst == i as u8) {
                    a.patch_cords.remove(pos);
                }
            } else if dresp.secondary_clicked() {
                a.patch_cords.retain(|c| c.dst != i as u8);
            }
            dresp.on_hover_text(format!("IN: {} (click to plug/unplug • right-click clear)", Arp2600Params::DST_NAMES[i]));
        }

        let p = ui.painter();
        for i in 0..8 {
            let s_active = armed_src == Some(i as u8) || a.patch_cords.iter().any(|c| c.src == i as u8);
            let s_col = if armed_src == Some(i as u8) { Color32::WHITE } else { accent };
            p.circle_filled(src_pos[i], 6.5, Color32::from_rgb(148, 156, 170));
            p.circle_stroke(src_pos[i], 6.5, Stroke::new(1.3_f32, if s_active { s_col } else { Color32::from_rgb(66, 72, 84) }));
            p.circle_filled(src_pos[i], 3.3, Color32::from_rgb(10, 12, 16));
            p.text(
                Pos2::new(src_pos[i].x, src_pos[i].y - 12.0),
                Align2::CENTER_CENTER,
                if compact { src_short[i] } else { Arp2600Params::SRC_NAMES[i] },
                FontId::proportional(7.8),
                if s_active { s_col } else { Color32::from_rgb(184, 192, 206) },
            );

            let d_active = a.patch_cords.iter().any(|c| c.dst == i as u8);
            let d_col = Color32::from_rgb(104, 224, 134);
            p.circle_filled(dst_pos[i], 6.5, Color32::from_rgb(148, 156, 170));
            p.circle_stroke(dst_pos[i], 6.5, Stroke::new(1.3_f32, if d_active { d_col } else { Color32::from_rgb(66, 72, 84) }));
            p.circle_filled(dst_pos[i], 3.3, Color32::from_rgb(10, 12, 16));
            p.text(
                Pos2::new(dst_pos[i].x, dst_pos[i].y + 12.5),
                Align2::CENTER_CENTER,
                if compact { dst_short[i] } else { Arp2600Params::DST_NAMES[i] },
                FontId::proportional(7.8),
                if d_active { d_col } else { Color32::from_rgb(184, 192, 206) },
            );
        }

        for (ci, cord) in a.patch_cords.iter().enumerate() {
            let s = (cord.src as usize).min(7);
            let d = (cord.dst as usize).min(7);
            draw_patch_cable(p, src_pos[s], dst_pos[d], cord_colors[ci % cord_colors.len()]);
        }

        if !a.patch_cords.is_empty() {
            ui.add_space(3.0);
            let mut rm_idx: Option<usize> = None;
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = Vec2::new(3.0, 2.0);
                for (ci, cord) in a.patch_cords.iter().enumerate() {
                    let ccol = cord_colors[ci % cord_colors.len()];
                    let sn = src_short[(cord.src as usize).min(7)];
                    let dn = dst_short[(cord.dst as usize).min(7)];
                    let chip = egui::Button::new(
                        RichText::new(format!("{sn}→{dn} ×"))
                            .size(8.8)
                            .strong()
                            .color(Color32::from_rgb(16, 18, 22)),
                    )
                    .fill(ccol.gamma_multiply(0.92));
                    if ui.add(chip).on_hover_text("Click to unplug this patch cord").clicked() {
                        rm_idx = Some(ci);
                    }
                }
            });
            if let Some(ri) = rm_idx {
                a.patch_cords.remove(ri);
            }
        }
    });

    ui.ctx().data_mut(|d| d.insert_temp(mem_id, armed_src));
}

fn bay_arp_seq1601(
    ui: &mut egui::Ui,
    w: f32,
    accent: Color32,
    steps: &RackStepStripState<'_>,
) -> (Option<usize>, Option<(usize, u8)>) {
    let mut toggle_step = None;
    let mut set_note = None;
    let base = 48 + (steps.root_note % 12) as i32;

    silkscreen_bay(ui, "SEQUENCER MODEL 1601 (PITCH + GATE)", accent, w, 142.0, |ui| {
        let avail_w = ui.available_width().max(220.0);
        let gap = 2.5_f32;
        let sw = ((avail_w - gap * 15.0) / 16.0).clamp(12.0, 30.0);
        let slider_h = 56.0_f32;
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = gap;
            for i in 0..16 {
                let raw_note = if steps.step_notes[i] == 0 {
                    (base + 12) as u8
                } else {
                    steps.step_notes[i]
                };
                let mut offset = (raw_note as i32 - base).clamp(0, 24) as f32;
                let (srect, sresp) =
                    ui.allocate_exact_size(Vec2::new(sw, slider_h), Sense::click_and_drag());
                if sresp.dragged() {
                    let dy = sresp.drag_delta().y;
                    if dy.abs() > 0.2 {
                        offset = (offset - dy * (24.0 / (slider_h - 10.0))).clamp(0.0, 24.0);
                        set_note = Some((i, (base + offset.round() as i32).clamp(24, 96) as u8));
                    }
                } else if sresp.clicked() {
                    if let Some(pos) = sresp.interact_pointer_pos() {
                        let norm = ((srect.bottom() - 5.0 - pos.y) / (slider_h - 10.0)).clamp(0.0, 1.0);
                        set_note = Some((i, (base + (norm * 24.0).round() as i32).clamp(24, 96) as u8));
                    }
                }
                let norm = offset / 24.0;
                let p = ui.painter();
                let cx = srect.center().x;
                p.line_segment(
                    [Pos2::new(cx, srect.top() + 5.0), Pos2::new(cx, srect.bottom() - 5.0)],
                    Stroke::new(2.0_f32, Color32::from_rgb(10, 12, 16)),
                );
                let ky = srect.bottom() - 5.0 - norm * (slider_h - 10.0);
                let cap = Rect::from_center_size(Pos2::new(cx, ky), Vec2::new((sw - 2.0).clamp(10.0, 16.0), 7.0));
                p.rect_filled(cap, Rounding::same(1.5), if steps.active_steps[i] { accent } else { Color32::from_rgb(148, 154, 166) });
                sresp.on_hover_text(format!("1601 Step {} Pitch: {}", steps.step_offset + i + 1, note_name(raw_note)));
            }
        });

        ui.add_space(3.0);
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = gap;
            for i in 0..16 {
                let (rect, resp) = ui.allocate_exact_size(Vec2::new(sw, 22.0), Sense::click());
                if resp.clicked() {
                    toggle_step = Some(i);
                }
                let active = steps.active_steps[i];
                let is_cur = steps.current_step == Some(i);
                let fill = if active {
                    if is_cur { Color32::WHITE } else { accent }
                } else if is_cur {
                    accent.gamma_multiply(0.45)
                } else if i % 4 == 0 {
                    Color32::from_rgb(42, 46, 58)
                } else {
                    Color32::from_rgb(28, 32, 42)
                };
                let p = ui.painter();
                p.rect_filled(rect, Rounding::same(2.5), fill);
                p.rect_stroke(
                    rect,
                    Rounding::same(2.5),
                    Stroke::new(if is_cur { 1.5_f32 } else { 0.8_f32 }, if is_cur { Color32::WHITE } else { Color32::from_rgb(64, 70, 84) }),
                );
                let abs_step = steps.step_offset + i + 1;
                if sw >= 18.0 {
                    p.text(
                        rect.center(),
                        Align2::CENTER_CENTER,
                        format!("{}", abs_step),
                        FontId::proportional(8.0),
                        if active { Color32::from_rgb(16, 18, 22) } else { Color32::from_rgb(160, 168, 184) },
                    );
                }
                resp.on_hover_text(format!("1601 Gate Step {} (click to toggle)", abs_step));
            }
        });
    });

    (toggle_step, set_note)
}

#[allow(clippy::too_many_arguments)]
pub fn render_patch_2600(
    ui: &mut egui::Ui,
    arp: &mut Arp2600Params,
    poly_mode_sync: &mut bool,
    scope_buf: &[f32],
    kb: &HardwareKeyboardState<'_>,
    steps: &RackStepStripState<'_>,
    midi_learn: &mut Option<MidiCcTarget>,
    id_prefix: &str,
) -> Patch2600Action {
    let accent = Color32::from_rgb(238, 136, 44);
    let orange_cap = Color32::from_rgb(236, 128, 38);
    let blue_cap = Color32::from_rgb(110, 190, 245);
    let white_cap = Color32::from_rgb(228, 232, 240);
    let yellow_cap = Color32::from_rgb(246, 206, 92);
    let mut act = Patch2600Action::default();

    road_case_enclosure(
        ui,
        "PATCH-2600",
        "ARP 2600 Semi-Modular Road-Case Synthesizer + Sequencer 1601",
        accent,
        ChassisStyle::TolexRoadCase,
        |ui| {
            let avail = ui.available_width();
            let wide = avail >= 1060.0;
            let fh = 76.0_f32;
            let bh = 128.0_f32;
            let gap = 5.0_f32;

            if wide {
                let u = (avail - gap * 3.0) / 19.0;
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = gap;
                    bay_arp_vco1(ui, arp, u * 4.0, fh, bh, accent, white_cap, orange_cap, blue_cap, midi_learn, id_prefix);
                    bay_arp_vco2(ui, arp, u * 5.0, fh, bh, accent, white_cap, orange_cap, blue_cap, midi_learn, id_prefix);
                    bay_arp_vco3(ui, arp, u * 3.3, fh, bh, accent, white_cap, orange_cap, midi_learn, id_prefix);
                    bay_arp_ring_sh(ui, arp, u * 6.7, fh, bh, accent, yellow_cap, blue_cap, midi_learn, id_prefix);
                });
                ui.add_space(5.0);
                let u2 = (avail - gap * 2.0) / 18.0;
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = gap;
                    bay_arp_vcf(ui, arp, u2 * 5.8, fh, bh, accent, white_cap, orange_cap, blue_cap, midi_learn, id_prefix);
                    bay_arp_env_vca(ui, arp, u2 * 9.4, fh, bh, accent, white_cap, orange_cap, blue_cap, midi_learn, id_prefix);
                    bay_arp_out(ui, arp, poly_mode_sync, u2 * 2.8, fh, bh, accent, blue_cap, midi_learn, id_prefix);
                });
            } else {
                let half = (avail - gap) * 0.5;
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = gap;
                    bay_arp_vco1(ui, arp, half * 0.88, fh, bh, accent, white_cap, orange_cap, blue_cap, midi_learn, id_prefix);
                    bay_arp_vco2(ui, arp, half * 1.12, fh, bh, accent, white_cap, orange_cap, blue_cap, midi_learn, id_prefix);
                });
                ui.add_space(4.0);
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = gap;
                    bay_arp_vco3(ui, arp, avail * 0.36, fh, bh, accent, white_cap, orange_cap, midi_learn, id_prefix);
                    bay_arp_ring_sh(ui, arp, avail * 0.64 - gap, fh, bh, accent, yellow_cap, blue_cap, midi_learn, id_prefix);
                });
                ui.add_space(4.0);
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = gap;
                    bay_arp_vcf(ui, arp, avail * 0.65, fh, bh, accent, white_cap, orange_cap, blue_cap, midi_learn, id_prefix);
                    bay_arp_out(ui, arp, poly_mode_sync, avail * 0.35 - gap, fh, bh, accent, blue_cap, midi_learn, id_prefix);
                });
                ui.add_space(4.0);
                bay_arp_env_vca(ui, arp, avail, fh, 114.0, accent, white_cap, orange_cap, blue_cap, midi_learn, id_prefix);
            }

            ui.add_space(5.0);
            if avail >= 980.0 {
                let pb_w = avail * 0.36;
                let sc_w = avail * 0.19;
                let sq_w = (avail - pb_w - sc_w - gap * 2.0).max(200.0);
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = gap;
                    bay_arp_patchbay(ui, arp, pb_w, accent, id_prefix);
                    silkscreen_bay(ui, "CRT SCOPE", accent, sc_w, 142.0, |ui| {
                        draw_crt_oscilloscope(
                            ui,
                            ui.available_width(),
                            104.0,
                            scope_buf,
                            accent,
                            Some((arp.adsr_a, arp.adsr_d, arp.adsr_s, arp.adsr_r)),
                        );
                    });
                    let (ts, sn) = bay_arp_seq1601(ui, sq_w, accent, steps);
                    act.toggle_step = ts;
                    act.set_step_note = sn;
                });
            } else {
                let pb_w = avail * 0.62;
                let sc_w = (avail - pb_w - gap).max(130.0);
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = gap;
                    bay_arp_patchbay(ui, arp, pb_w, accent, id_prefix);
                    silkscreen_bay(ui, "CRT SCOPE", accent, sc_w, 142.0, |ui| {
                        draw_crt_oscilloscope(
                            ui,
                            ui.available_width(),
                            104.0,
                            scope_buf,
                            accent,
                            Some((arp.adsr_a, arp.adsr_d, arp.adsr_s, arp.adsr_r)),
                        );
                    });
                });
                ui.add_space(4.0);
                let (ts, sn) = bay_arp_seq1601(ui, avail, accent, steps);
                act.toggle_step = ts;
                act.set_step_note = sn;
            }

            ui.add_space(5.0);
            act.kb = render_hardware_keyboard_apron(ui, id_prefix, kb);
        },
    );
    act
}

// ============================================================================
// 2. HAMMOND TONEWHEEL B-88 + LESLIE 122 CABINET
// ============================================================================

const DRAWBAR_META: [(&str, DrawbarColor); 9] = [
    ("16'", DrawbarColor::Brown),
    ("5⅓'", DrawbarColor::Brown),
    ("8'", DrawbarColor::White),
    ("4'", DrawbarColor::White),
    ("2⅔'", DrawbarColor::Black),
    ("2'", DrawbarColor::White),
    ("1⅗'", DrawbarColor::Black),
    ("1⅓'", DrawbarColor::Black),
    ("1'", DrawbarColor::White),
];

const B88_REGISTRATIONS: [(&str, u8); 8] = [
    ("Jazz 888", 0),
    ("Gospel", 1),
    ("Onions", 2),
    ("Rock OD", 3),
    ("Ballad", 4),
    ("Funk", 5),
    ("Flute", 6),
    ("Cath.", 7),
];

#[allow(clippy::too_many_arguments)]
pub fn render_tonewheel_b88(
    ui: &mut egui::Ui,
    organ: &mut OrganParams,
    engine_bank: &mut u8,
    cutoff: &mut f32,
    drive: &mut f32,
    amp_cab: &mut f32,
    leslie_mix: &mut f32,
    leslie_speed: &mut LeslieSpeed,
    scope_buf: &[f32],
    kb: &HardwareKeyboardState<'_>,
    steps: &RackStepStripState<'_>,
    anim_time: f64,
    midi_learn: &mut Option<MidiCcTarget>,
    id_prefix: &str,
) -> (HardwareKeyboardOutput, Option<usize>) {
    let accent = Color32::from_rgb(242, 184, 88);
    let mut kb_out = HardwareKeyboardOutput::default();
    let mut step_toggle = None;

    road_case_enclosure(
        ui,
        "TONEWHEEL B-88",
        "Hammond B-3 Console • 9-Drawbar A#/B • V1-C3 Delay Scanner • Swell Pedal • Leslie 122",
        accent,
        ChassisStyle::WalnutConsole,
        |ui| {
            // Top Ivory Tablet Rail: Scanner Dial | Percussion Tablets | A#/B & 1' Steal | Leslie 122
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = Vec2::new(6.0, 5.0);
                hammond_vib_dial(ui, (id_prefix, "vib_dial"), &mut organ.vib_mode);
                hammond_ivory_tablet(ui, (id_prefix, "vib_on"), "VIBRATO", &mut organ.vib_on, 60.0);
                ui.separator();
                hammond_ivory_tablet(ui, (id_prefix, "p_on"), "PERC ON", &mut organ.perc_on, 58.0);
                hammond_ivory_tablet(ui, (id_prefix, "p_soft"), "SOFT", &mut organ.perc_soft, 50.0);
                hammond_ivory_tablet(ui, (id_prefix, "p_fast"), "FAST", &mut organ.perc_fast, 50.0);
                hammond_ivory_tablet(ui, (id_prefix, "p_3rd"), "3RD", &mut organ.perc_third, 48.0);
                hammond_ivory_tablet(ui, (id_prefix, "p_stl"), "1' STL", &mut organ.perc_steal_1ft, 52.0);
                hammond_ivory_tablet(ui, (id_prefix, "db_ab"), if organ.using_b_drawbars { "BANK B" } else { "BANK A#" }, &mut organ.using_b_drawbars, 58.0);
                if ui
                    .small_button("Copy A#→B")
                    .on_hover_text("Copy A# drawbar registration into Preset B")
                    .clicked()
                {
                    organ.b_drawbars = organ.drawbars;
                }
                ui.separator();
                leslie_half_moon_switch(ui, leslie_speed, anim_time, midi_learn);
            });

            ui.add_space(5.0);

            // Center Deck: 9 Active Drawbars + Swell Pedal + Console Knobs + CRT Scope
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = Vec2::new(4.0, 5.0);
                let active_bars = if organ.using_b_drawbars {
                    &mut organ.b_drawbars
                } else {
                    &mut organ.drawbars
                };
                ui.vertical(|ui| {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 4.0;
                        for &(lbl, fill, txt, w_bar) in &[
                            ("SUB (16'–5⅓')", Color32::from_rgb(104, 58, 32), Color32::from_rgb(244, 232, 212), 54.0_f32),
                            ("FUND (8'–2')", Color32::from_rgb(228, 222, 206), Color32::from_rgb(18, 20, 24), 112.0_f32),
                            ("HARM (1⅗'–1')", Color32::from_rgb(42, 46, 54), Color32::from_rgb(218, 224, 236), 83.0_f32),
                        ] {
                            let (r, _) = ui.allocate_exact_size(Vec2::new(w_bar, 13.0), Sense::hover());
                            ui.painter().rect_filled(r, Rounding::same(2.0), fill);
                            ui.painter().text(r.center(), Align2::CENTER_CENTER, lbl, FontId::proportional(8.0), txt);
                        }
                    });
                    ui.add_space(2.0);
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 4.0;
                        for (i, &(footage, col_kind)) in DRAWBAR_META.iter().enumerate() {
                            drawbar_fader(ui, (id_prefix, "db", i), footage, col_kind, &mut active_bars[i]);
                        }
                    });
                });
                ui.separator();
                hammond_swell_pedal(ui, (id_prefix, "swell"), &mut organ.expression);
                moog_pointer_knob(ui, (id_prefix, "click"), "Key Click", &mut organ.key_click, 0.0, 1.0, 0.22, false, accent, 34.0, None, midi_learn);
                moog_pointer_knob(ui, (id_prefix, "leak"), "Leakage", &mut organ.leakage, 0.0, 1.0, 0.28, false, accent, 34.0, None, midi_learn);
                moog_pointer_knob(ui, (id_prefix, "perc"), "Perc Lvl", &mut organ.perc_level, 0.0, 1.0, 0.28, false, accent, 34.0, None, midi_learn);
                moog_pointer_knob(ui, (id_prefix, "vib"), "Scanner", &mut organ.vibrato_chorus, 0.0, 1.0, 0.42, false, accent, 34.0, None, midi_learn);
                moog_pointer_knob(ui, (id_prefix, "drv"), "122 Drive", drive, 0.0, 1.0, 0.25, false, accent, 34.0, Some(MidiCcTarget::TrackDrive), midi_learn);
                moog_pointer_knob(ui, (id_prefix, "srev"), "Spring", &mut organ.spring_reverb, 0.0, 1.0, 0.16, false, accent, 34.0, None, midi_learn);
                moog_pointer_knob(ui, (id_prefix, "tone"), "Tone", cutoff, 350.0, 12_000.0, 4200.0, true, accent, 34.0, Some(MidiCcTarget::TrackCutoff), midi_learn);
                moog_pointer_knob(ui, (id_prefix, "hbal"), "Horn/Drm", &mut organ.horn_balance, 0.0, 1.0, 0.54, false, accent, 34.0, None, midi_learn);
                moog_pointer_knob(ui, (id_prefix, "les"), "Leslie", leslie_mix, 0.0, 1.0, 0.85, false, accent, 34.0, Some(MidiCcTarget::TrackLeslieMix), midi_learn);
                moog_pointer_knob(ui, (id_prefix, "cab"), "Cab", amp_cab, 0.0, 1.0, 0.0, false, accent, 34.0, None, midi_learn);
                draw_crt_oscilloscope(ui, 136.0, 56.0, scope_buf, accent, None);
            });

            ui.add_space(5.0);
            // Reverse-Color B-3 Preset Stop Keys
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = Vec2::new(4.0, 4.0);
                ui.label(RichText::new("PRESET KEYS:").size(9.5).strong().color(accent));
                for &(lbl, bank) in &B88_REGISTRATIONS {
                    let active = *engine_bank == bank;
                    let fill = if active { accent } else { Color32::from_rgb(14, 15, 18) };
                    let txt = if active { Color32::from_rgb(16, 18, 22) } else { Color32::from_rgb(236, 230, 214) };
                    let btn = egui::Button::new(RichText::new(lbl).size(9.5).strong().color(txt))
                        .fill(fill)
                        .stroke(Stroke::new(1.0_f32, if active { Color32::WHITE } else { Color32::from_rgb(92, 82, 66) }));
                    if ui.add(btn).clicked() {
                        *engine_bank = bank;
                        *organ = OrganParams::from_bank(bank);
                    }
                }
            });

            ui.add_space(5.0);
            if let Some(st) = draw_mini_step_strip(ui, steps) {
                step_toggle = Some(st);
            }
            ui.add_space(5.0);
            kb_out = render_hardware_keyboard_apron(ui, id_prefix, kb);
        },
    );
    (kb_out, step_toggle)
}

// ============================================================================
// 3. ROLAND COMPUBEAT-78 RHYTHM PROGRAMMER (CORE + SYNTH TRACKS)
// ============================================================================

const CR78_KEY_LABELS: [&str; 12] = [
    "ROCK 1", "DISCO", "BOSSA", "SAMBA", "WALTZ", "TANGO",
    "RHUMBA", "FOXTROT", "SWING", "METAL", "GOSPEL", "LOUNGE",
];

fn render_cr78_matrix_and_switches(
    ui: &mut egui::Ui,
    cr78: &mut Cr78PanelState,
    voice_mutes: &mut [bool; 8],
    accent: Color32,
    pastels: &[Color32; 6],
    id_prefix: &str,
) -> (bool, Option<usize>) {
    let mut rebuild = false;
    let mut select_lane = None;

    let active_names: Vec<&str> = CR78_KEY_LABELS
        .iter()
        .enumerate()
        .filter_map(|(i, &lbl)| if (cr78.latched_mask & (1u16 << i)) != 0 { Some(lbl) } else { None })
        .collect();
    let mix_summary = if active_names.is_empty() {
        "BOSSA (Default)".to_string()
    } else {
        active_names.join(" + ")
    };

    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = Vec2::new(6.0, 2.0);
        ui.label(
            RichText::new(format!("RHYTHM SELECTOR ({mix_summary})"))
                .size(10.0)
                .strong()
                .color(accent),
        );
        ui.label(
            RichText::new("Click keys to combine • Right-click to solo • Click voice name to edit steps")
                .size(9.0)
                .weak(),
        );
    });
    ui.add_space(3.0);

    let avail = ui.available_width();
    let row_cols = if avail < 460.0 { 4 } else { 6 };
    let gap = 5.0_f32;
    let key_w = ((avail - gap * (row_cols - 1) as f32) / row_cols as f32).clamp(66.0, 180.0);
    for row_chunk in (0..12).collect::<Vec<_>>().chunks(row_cols) {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = gap;
            for &idx in row_chunk {
                let bit = 1u16 << idx;
                let latched = (cr78.latched_mask & bit) != 0;
                let (clk, rclk) = cr78_latch_key(
                    ui,
                    (id_prefix, "cr78_k", idx),
                    CR78_KEY_LABELS[idx],
                    latched,
                    pastels[idx % pastels.len()],
                    key_w,
                );
                if clk {
                    if latched && (cr78.latched_mask & !bit) != 0 {
                        cr78.latched_mask &= !bit;
                    } else if !latched {
                        cr78.latched_mask |= bit;
                    }
                    rebuild = true;
                } else if rclk {
                    cr78.latched_mask = bit;
                    rebuild = true;
                }
            }
        });
        ui.add_space(3.0);
    }

    // Voice Cancel Bank (8 Silver Switches + selectable edit lane headers)
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = Vec2::new(4.0, 3.0);
        let cancel_names = ["BD", "SD", "GUIR", "CLAV", "MARA", "METL", "BONG", "CYM"];
        for (i, &lbl) in cancel_names.iter().enumerate() {
            ui.vertical(|ui| {
                ui.set_width(38.0);
                let is_sel = cr78.selected_edit_voice == i;
                if ui
                    .add(
                        egui::Button::new(
                            RichText::new(lbl).size(8.5).strong().color(if is_sel {
                                Color32::from_rgb(16, 18, 22)
                            } else {
                                pastels[i % pastels.len()]
                            }),
                        )
                        .fill(if is_sel { accent } else { Color32::from_rgb(28, 30, 36) })
                        .min_size(Vec2::new(36.0, 15.0)),
                    )
                    .on_hover_text(format!("Select {lbl} lane for 16-step Programmer"))
                    .clicked()
                {
                    cr78.selected_edit_voice = i;
                    select_lane = Some(i);
                }
                let mut active = !voice_mutes[i];
                if silver_toggle_switch(ui, (id_prefix, "vx", i), "", &mut active, pastels[i % pastels.len()], 36.0) {
                    voice_mutes[i] = !active;
                }
            });
        }
    });

    (rebuild, select_lane)
}

#[allow(clippy::too_many_arguments)]
pub fn render_compubeat_78_core(
    ui: &mut egui::Ui,
    drums: &mut DrumKitParams,
    bpm: &mut f32,
    playing: bool,
    anim_time: f64,
    steps: &RackStepStripState<'_>,
    midi_learn: &mut Option<MidiCcTarget>,
) -> CompuBeat78Action {
    let mut act = CompuBeat78Action::default();
    let accent = Color32::from_rgb(245, 142, 88);
    let pastels = [
        Color32::from_rgb(244, 152, 120),
        Color32::from_rgb(248, 204, 102),
        Color32::from_rgb(142, 228, 174),
        Color32::from_rgb(132, 204, 248),
        Color32::from_rgb(214, 166, 246),
        Color32::from_rgb(244, 148, 192),
    ];

    road_case_enclosure(
        ui,
        "COMPUBEAT-78",
        "Roland CR-78 CompuRhythm • Multi-Key Pattern Matrix • Metallic Beat • Voice Cancel Switches",
        accent,
        ChassisStyle::AluminumVintage,
        |ui| {
            // 1. Transport, Beat LED, Tempo, Balance, Metallic Beat, Fade, A/B, Fill-In
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = Vec2::new(6.0, 4.0);

                ui.vertical(|ui| {
                    let start_btn = egui::Button::new(
                        RichText::new(if playing { "■ STOP" } else { "▶ START" })
                            .strong()
                            .size(10.5)
                            .color(Color32::WHITE),
                    )
                    .fill(if playing {
                        Color32::from_rgb(212, 62, 54)
                    } else {
                        Color32::from_rgb(48, 152, 92)
                    });
                    if ui.add(start_btn).clicked() {
                        act.toggle_play = true;
                    }
                    ui.horizontal(|ui| {
                        let (led_r, _) = ui.allocate_exact_size(Vec2::new(14.0, 14.0), Sense::hover());
                        let beat_pulse = playing && ((anim_time * (*bpm as f64 / 60.0)).fract() < 0.28);
                        ui.painter().circle_filled(
                            led_r.center(),
                            4.5,
                            if beat_pulse {
                                Color32::from_rgb(255, 68, 52)
                            } else {
                                Color32::from_rgb(64, 24, 24)
                            },
                        );
                        ui.label(RichText::new(format!("{:.0} BPM", *bpm)).size(9.5).strong());
                    });
                });

                let mut tmp_bpm = *bpm;
                if moog_pointer_knob(ui, "cb_tempo", "Tempo", &mut tmp_bpm, 55.0, 210.0, 118.0, false, accent, 44.0, None, midi_learn) {
                    *bpm = tmp_bpm;
                    act.set_bpm = Some(tmp_bpm);
                }
                moog_pointer_knob(ui, "cb_acc", "Accent", &mut drums.accent_level, 0.0, 1.0, 0.4, false, accent, 40.0, None, midi_learn);
                moog_pointer_knob(ui, "cb_bal", "Balance", &mut drums.cr78.balance, -1.0, 1.0, 0.0, false, Color32::from_rgb(132, 204, 248), 40.0, None, midi_learn);
                if moog_pointer_knob(ui, "cb_metb", "Metallic", &mut drums.cr78.metallic_beat, 0.0, 1.0, 0.0, false, Color32::from_rgb(248, 204, 102), 40.0, None, midi_learn) {
                    act.rebuild_pattern = true;
                }
                moog_pointer_knob(ui, "cb_kdec", "Kick Dec", &mut drums.voices[0].decay, 0.05, 1.0, 0.34, false, accent, 36.0, None, midi_learn);
                moog_pointer_knob(ui, "cb_snap", "Snare", &mut drums.voices[1].snappy, 0.0, 1.0, 0.74, false, accent, 36.0, None, midi_learn);
                moog_pointer_knob(ui, "cb_btun", "Bongo", &mut drums.voices[6].tune, -12.0, 12.0, 0.0, false, accent, 36.0, None, midi_learn);

                ui.separator();
                if silver_toggle_switch(ui, "cb_ab", if drums.cr78.bank_b { "BANK B" } else { "BANK A" }, &mut drums.cr78.bank_b, Color32::from_rgb(248, 204, 102), 50.0) {
                    act.rebuild_pattern = true;
                }
                ui.vertical(|ui| {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 2.0;
                        ui.label(RichText::new("METL:").size(9.0).weak());
                        for &(mi, lbl) in &[(0u8, "8th"), (1, "16th"), (2, "Sync")] {
                            if rhythm_push_button(ui, lbl, drums.cr78.metal_beats_mode == mi, pastels[1]) {
                                drums.cr78.metal_beats_mode = mi;
                                act.rebuild_pattern = true;
                            }
                        }
                    });
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 2.0;
                        ui.label(RichText::new("FILL:").size(9.0).weak());
                        for &(r_idx, lbl) in &[(0u8, "OFF"), (1, "2B"), (2, "4B")] {
                            if rhythm_push_button(ui, lbl, drums.cr78.fill_rate == r_idx, accent) {
                                drums.cr78.fill_rate = r_idx;
                                act.rebuild_pattern = true;
                            }
                        }
                    });
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 3.0;
                        if rhythm_push_button(ui, "FADE IN", drums.cr78.fade_in, pastels[2]) {
                            drums.cr78.fade_in = !drums.cr78.fade_in;
                        }
                        if rhythm_push_button(ui, "FADE OUT", drums.cr78.fade_out, pastels[4]) {
                            drums.cr78.fade_out = !drums.cr78.fade_out;
                        }
                        let fill_btn = egui::Button::new(
                            RichText::new("● FILL NOW").strong().size(9.5).color(Color32::WHITE),
                        )
                        .fill(Color32::from_rgb(218, 62, 54));
                        if ui.add(fill_btn).clicked() {
                            act.manual_fill = true;
                        }
                    });
                });
            });

            ui.add_space(5.0);
            let mut voice_mutes = std::array::from_fn(|i| drums.voices[i].mute);
            let (reb, sel) = render_cr78_matrix_and_switches(
                ui,
                &mut drums.cr78,
                &mut voice_mutes,
                accent,
                &pastels,
                "cb_core",
            );
            for i in 0..8 {
                drums.voices[i].mute = voice_mutes[i];
            }
            if reb {
                act.rebuild_pattern = true;
            }
            act.select_edit_voice = sel;

            ui.add_space(4.0);
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = Vec2::new(4.0, 3.0);
                ui.label(RichText::new("VOICE ENGINE:").size(9.5).weak());
                for &(m, lbl) in &[
                    (DrumModel::Cr78, "CR-78 CompuRhythm"),
                    (DrumModel::HammondDrums, "Hammond Auto-Vari"),
                ] {
                    let all_match = drums.voices.iter().all(|v| v.model == m);
                    if rhythm_push_button(ui, lbl, all_match, accent) {
                        drums.set_all_model(m);
                    }
                }
            });

            ui.add_space(4.0);
            if let Some(st) = draw_mini_step_strip(ui, steps) {
                act.toggle_step = Some(st);
            }

            ui.add_space(4.0);
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = Vec2::new(4.0, 4.0);
                ui.label(RichText::new("PADS:").size(9.5).strong().color(accent));
                for (i, &vid) in DrumVoiceId::ALL.iter().enumerate() {
                    let lbl = vid.short_name_for_model(drums.voices[i].model);
                    let btn = egui::Button::new(RichText::new(lbl).strong().size(10.0))
                        .min_size(Vec2::new(58.0, 28.0))
                        .fill(Color32::from_rgb(36, 40, 50))
                        .stroke(Stroke::new(1.0_f32, pastels[i % pastels.len()].gamma_multiply(0.8)));
                    if ui.add(btn).clicked() {
                        act.trigger_voice = Some(i);
                    }
                }
            });
        },
    );
    act
}

#[allow(clippy::too_many_arguments)]
pub fn render_compubeat_78_synth(
    ui: &mut egui::Ui,
    m: &mut MoogParams,
    scope_buf: &[f32],
    kb: &HardwareKeyboardState<'_>,
    steps: &RackStepStripState<'_>,
    midi_learn: &mut Option<MidiCcTarget>,
    id_prefix: &str,
) -> (HardwareKeyboardOutput, Option<usize>) {
    let accent = Color32::from_rgb(245, 142, 88);
    let mut kb_out = HardwareKeyboardOutput::default();
    let mut step_toggle = None;
    let banks = SynthEngine::CompuRhythm.bank_names();
    let pastels = [
        Color32::from_rgb(244, 152, 120),
        Color32::from_rgb(248, 204, 102),
        Color32::from_rgb(142, 228, 174),
        Color32::from_rgb(132, 204, 248),
        Color32::from_rgb(214, 166, 246),
        Color32::from_rgb(244, 148, 192),
    ];

    road_case_enclosure(
        ui,
        "COMPUBEAT-78 SYNTH",
        "Playable CR-78 / Auto-Vari Drum & Combo Organ • Multi-Pattern Matrix",
        accent,
        ChassisStyle::AluminumVintage,
        |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = Vec2::new(4.0, 4.0);
                let pat_btn = egui::Button::new(
                    RichText::new(if m.cr78.pattern_playing {
                        "▶ AUTO PATTERN: ON"
                    } else {
                        "■ AUTO PATTERN: PAUSED"
                    })
                    .strong()
                    .size(10.0)
                    .color(Color32::WHITE),
                )
                .fill(if m.cr78.pattern_playing {
                    Color32::from_rgb(48, 152, 92)
                } else {
                    Color32::from_rgb(138, 56, 56)
                });
                if ui
                    .add(pat_btn)
                    .on_hover_text("Automatically play latched CR-78 pattern matrix with Studio transport")
                    .clicked()
                {
                    m.cr78.pattern_playing = !m.cr78.pattern_playing;
                }
                ui.label(RichText::new("MODE:").size(9.5).strong().color(accent));
                for (bi, &bn) in banks.iter().enumerate() {
                    if rhythm_push_button(ui, bn, m.engine_bank as usize == bi, pastels[bi % pastels.len()]) {
                        m.engine = SynthEngine::CompuRhythm;
                        m.engine_bank = bi as u8;
                    }
                }
            });
            ui.add_space(4.0);
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = Vec2::new(6.0, 5.0);
                moog_pointer_knob(ui, (id_prefix, "bal"), "Balance", &mut m.cr78.balance, -1.0, 1.0, 0.0, false, pastels[3], 38.0, None, midi_learn);
                moog_pointer_knob(ui, (id_prefix, "metb"), "Met Beat", &mut m.cr78.metallic_beat, 0.0, 1.0, 0.0, false, pastels[1], 38.0, None, midi_learn);
                moog_pointer_knob(ui, (id_prefix, "cut"), "Tone", &mut m.cutoff, 200.0, 16_000.0, 6500.0, true, accent, 38.0, Some(MidiCcTarget::TrackCutoff), midi_learn);
                moog_pointer_knob(ui, (id_prefix, "res"), "Res", &mut m.resonance, 0.0, 0.90, 0.18, false, accent, 38.0, Some(MidiCcTarget::TrackResonance), midi_learn);
                moog_pointer_knob(ui, (id_prefix, "drv"), "Drive", &mut m.drive, 0.0, 1.0, 0.25, false, accent, 38.0, Some(MidiCcTarget::TrackDrive), midi_learn);
                moog_pointer_knob(ui, (id_prefix, "mrph"), "Metallic", &mut m.engine_morph, 0.0, 1.0, 0.50, false, accent, 38.0, None, midi_learn);
                moog_pointer_knob(ui, (id_prefix, "dec"), "Decay", &mut m.amp_decay, 0.08, 1.6, 0.45, true, accent, 38.0, None, midi_learn);
                moog_pointer_knob(ui, (id_prefix, "cab"), "Tube Cab", &mut m.amp_cab, 0.0, 1.0, 0.12, false, accent, 38.0, None, midi_learn);
                silver_toggle_switch(ui, (id_prefix, "ab"), if m.cr78.bank_b { "BANK B" } else { "BANK A" }, &mut m.cr78.bank_b, pastels[1], 48.0);
                draw_crt_oscilloscope(ui, 148.0, 54.0, scope_buf, accent, None);
            });
            ui.add_space(4.0);
            let mut vm = m.cr78.voice_mutes;
            let _ = render_cr78_matrix_and_switches(ui, &mut m.cr78, &mut vm, accent, &pastels, id_prefix);
            m.cr78.voice_mutes = vm;

            ui.add_space(4.0);
            if let Some(st) = draw_mini_step_strip(ui, steps) {
                step_toggle = Some(st);
            }
            ui.add_space(4.0);
            kb_out = render_hardware_keyboard_apron(ui, id_prefix, kb);
        },
    );
    (kb_out, step_toggle)
}

// ============================================================================
// 4. MONOLITH-D (MINIMOOG MODEL D WALNUT CONSOLE)
// ============================================================================

fn moog_section(
    ui: &mut egui::Ui,
    title: &str,
    accent: Color32,
    width: f32,
    min_h: f32,
    body: impl FnOnce(&mut egui::Ui),
) {
    let inner_w = (width - 2.0).max(80.0);
    egui::Frame::none()
        .fill(Color32::from_rgb(20, 21, 25))
        .rounding(Rounding::same(3.0))
        .inner_margin(egui::Margin::symmetric(5.0, 5.0))
        .stroke(Stroke::new(1.0_f32, Color32::from_rgb(154, 158, 166)))
        .show(ui, |ui| {
            ui.set_width((inner_w - 10.0).max(70.0));
            ui.set_min_height((min_h - 10.0).max(40.0));
            ui.vertical(|ui| {
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new(title)
                            .strong()
                            .size(9.5)
                            .color(accent),
                    );
                });
                let r = ui.allocate_exact_size(Vec2::new(ui.available_width(), 2.0), Sense::hover()).0;
                ui.painter().line_segment(
                    [Pos2::new(r.left(), r.center().y), Pos2::new(r.right(), r.center().y)],
                    Stroke::new(1.0_f32, Color32::from_rgb(138, 142, 150)),
                );
                ui.add_space(3.0);
                body(ui);
            });
        });
}

#[allow(clippy::too_many_arguments)]
pub fn render_monolith_d_moog(
    ui: &mut egui::Ui,
    m: &mut MoogParams,
    scope_buf: &[f32],
    kb: &HardwareKeyboardState<'_>,
    steps: &RackStepStripState<'_>,
    anim_time: f64,
    midi_learn: &mut Option<MidiCcTarget>,
    id_prefix: &str,
) -> (HardwareKeyboardOutput, Option<usize>) {
    let accent = Color32::from_rgb(104, 198, 255);
    let mut kb_out = HardwareKeyboardOutput::default();
    let mut step_toggle = None;

    road_case_enclosure(
        ui,
        "MONOLITH-D",
        "Minimoog Model D Console • 3-Oscillator Bank • 24dB Ladder • Feedback Overload",
        accent,
        ChassisStyle::WalnutConsole,
        |ui| {
            // Engine switcher bar (so Sound Lab engines remain reachable if selected)
            if m.engine != SynthEngine::Analog {
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing = Vec2::new(6.0, 4.0);
                    ui.label(RichText::new("Engine:").size(10.0).weak());
                    egui::ComboBox::from_id_salt((id_prefix, "mono_d_eng"))
                        .width(120.0)
                        .selected_text(m.engine.name())
                        .show_ui(ui, |ui| {
                            for &e in &SynthEngine::ALL {
                                if ui.selectable_label(m.engine == e, e.name()).clicked() {
                                    m.engine = e;
                                }
                            }
                        });
                    if m.engine != SynthEngine::SoundFont {
                        let banks = m.engine.bank_names();
                        let cur = (m.engine_bank as usize) % banks.len().max(1);
                        egui::ComboBox::from_id_salt((id_prefix, "mono_d_bank"))
                            .width(155.0)
                            .selected_text(banks[cur])
                            .show_ui(ui, |ui| {
                                for (bi, &bn) in banks.iter().enumerate() {
                                    ui.selectable_value(&mut m.engine_bank, bi as u8, bn);
                                }
                            });
                    }
                });
                ui.add_space(4.0);
            }

            let avail = ui.available_width();
            let gap = 5.0_f32;
            let wide = avail >= 1120.0;
            let sec_h = 252.0_f32;

            let render_controllers = |ui: &mut egui::Ui, m: &mut MoogParams, ml: &mut Option<MidiCcTarget>, w: f32, mh: f32| {
                moog_section(ui, "CONTROLLERS", accent, w, mh, |ui| {
                    ui.horizontal_wrapped(|ui| {
                        ui.spacing_mut().item_spacing = Vec2::new(4.0, 4.0);
                        moog_pointer_knob(ui, (id_prefix, "gld"), "Glide", &mut m.glide, 0.0, 0.6, 0.08, false, accent, 36.0, None, ml);
                        moog_pointer_knob(ui, (id_prefix, "mmx"), "Mod Mix", &mut m.mod_mix, 0.0, 1.0, 0.0, false, accent, 36.0, None, ml);
                    });
                    ui.add_space(3.0);
                    ui.horizontal_wrapped(|ui| {
                        ui.spacing_mut().item_spacing = Vec2::new(3.0, 3.0);
                        minimoog_rocker(ui, (id_prefix, "r_gld"), "GLIDE", &mut m.glide_on, false, 48.0);
                        minimoog_rocker(ui, (id_prefix, "r_dec"), "DECAY", &mut m.decay_switch, false, 48.0);
                        minimoog_rocker(ui, (id_prefix, "r_omd"), "OSC MOD", &mut m.mod_to_osc, false, 56.0);
                        minimoog_rocker(ui, (id_prefix, "r_fmd"), "FLT MOD", &mut m.mod_to_filter, false, 56.0);
                        minimoog_rocker(ui, (id_prefix, "r_poly"), "POLY", &mut m.poly_mode, true, 48.0);
                    });
                });
            };

            let render_osc_bank = |ui: &mut egui::Ui, m: &mut MoogParams, ml: &mut Option<MidiCcTarget>, w: f32, mh: f32| {
                moog_section(ui, "OSCILLATOR BANK", accent, w, mh, |ui| {
                    // Row 1: OSC 1 Range + Waveform
                    ui.horizontal_wrapped(|ui| {
                        ui.spacing_mut().item_spacing = Vec2::new(2.0, 2.0);
                        ui.label(RichText::new("O1").strong().size(9.0).color(accent));
                        for &(oct, lbl) in &[(-2i8, "32"), (-1, "16"), (0, "8"), (1, "4"), (2, "2")] {
                            if rhythm_push_button(ui, lbl, m.osc1_octave == oct, accent) {
                                m.osc1_octave = oct;
                            }
                        }
                        for (kind, wv) in [(0u8, MoogWave::Triangle), (1, MoogWave::TriSaw), (2, MoogWave::Saw), (3, MoogWave::WidePulse), (4, MoogWave::Square), (5, MoogWave::NarrowPulse)] {
                            if waveform_icon_button(ui, (id_prefix, "md_w1", kind), kind, m.osc1_wave == wv, accent, wv.name()) {
                                m.osc1_wave = wv;
                            }
                        }
                    });
                    ui.add_space(3.0);
                    // Row 2: OSC 2 Range + Waveform
                    ui.horizontal_wrapped(|ui| {
                        ui.spacing_mut().item_spacing = Vec2::new(2.0, 2.0);
                        ui.label(RichText::new("O2").strong().size(9.0).color(accent));
                        for &(oct, lbl) in &[(-2i8, "32"), (-1, "16"), (0, "8"), (1, "4"), (2, "2")] {
                            if rhythm_push_button(ui, lbl, m.osc2_octave == oct, accent) {
                                m.osc2_octave = oct;
                            }
                        }
                        for (kind, wv) in [(0u8, MoogWave::Triangle), (1, MoogWave::TriSaw), (2, MoogWave::Saw), (3, MoogWave::WidePulse), (4, MoogWave::Square), (5, MoogWave::NarrowPulse)] {
                            if waveform_icon_button(ui, (id_prefix, "md_w2", kind), kind, m.osc2_wave == wv, accent, wv.name()) {
                                m.osc2_wave = wv;
                            }
                        }
                    });
                    ui.add_space(3.0);
                    // Row 3: OSC 3 Range + Waveform
                    ui.horizontal_wrapped(|ui| {
                        ui.spacing_mut().item_spacing = Vec2::new(2.0, 2.0);
                        ui.label(RichText::new("O3").strong().size(9.0).color(accent));
                        if rhythm_push_button(ui, "LO", m.osc3_lfo_mode, green_cap_color()) {
                            m.osc3_lfo_mode = !m.osc3_lfo_mode;
                        }
                        for &(oct, lbl) in &[(-2i8, "32"), (-1, "16"), (0, "8"), (1, "4")] {
                            if rhythm_push_button(ui, lbl, !m.osc3_lfo_mode && m.osc3_octave == oct, accent) {
                                m.osc3_lfo_mode = false;
                                m.osc3_octave = oct;
                            }
                        }
                        for (kind, wv) in [(0u8, MoogWave::Triangle), (2, MoogWave::Saw), (4, MoogWave::Square), (5, MoogWave::NarrowPulse)] {
                            if waveform_icon_button(ui, (id_prefix, "md_w3", kind), kind, m.osc3_wave == wv, accent, wv.name()) {
                                m.osc3_wave = wv;
                            }
                        }
                    });
                    ui.add_space(3.0);
                    // Row 4: Fine Detune Knobs + KBD 3 Track
                    ui.horizontal_wrapped(|ui| {
                        ui.spacing_mut().item_spacing = Vec2::new(6.0, 3.0);
                        moog_pointer_knob(ui, (id_prefix, "o2d"), "O2 Det", &mut m.osc2_detune, -35.0, 35.0, 9.0, false, accent, 32.0, None, ml);
                        moog_pointer_knob(ui, (id_prefix, "o3d"), "O3 Det", &mut m.osc3_detune, -35.0, 35.0, -6.0, false, accent, 32.0, None, ml);
                        minimoog_rocker(ui, (id_prefix, "r_o3k"), "KBD 3", &mut m.osc3_kbd_ctrl, true, 52.0);
                    });
                });
            };

            let render_mixer = |ui: &mut egui::Ui, m: &mut MoogParams, ml: &mut Option<MidiCcTarget>, w: f32, mh: f32| {
                moog_section(ui, "MIXER + OVERLOAD", accent, w, mh, |ui| {
                    ui.horizontal_wrapped(|ui| {
                        ui.spacing_mut().item_spacing = Vec2::new(4.0, 4.0);
                        moog_pointer_knob(ui, (id_prefix, "o1l"), "Osc 1", &mut m.osc1_level, 0.0, 1.0, 0.85, false, accent, 34.0, None, ml);
                        moog_pointer_knob(ui, (id_prefix, "o2l"), "Osc 2", &mut m.osc2_level, 0.0, 1.0, 0.72, false, accent, 34.0, None, ml);
                        moog_pointer_knob(ui, (id_prefix, "o3l"), "Osc 3", &mut m.osc3_level, 0.0, 1.0, 0.55, false, accent, 34.0, None, ml);
                        moog_pointer_knob(ui, (id_prefix, "nsl"), "Noise", &mut m.noise_level, 0.0, 1.0, 0.02, false, accent, 34.0, None, ml);
                        moog_pointer_knob(ui, (id_prefix, "ovld"), "Ext Ovld", &mut m.feedback_overload, 0.0, 1.0, 0.0, false, Color32::from_rgb(245, 132, 86), 34.0, None, ml);
                        moog_pointer_knob(ui, (id_prefix, "drv"), "CP3 Drv", &mut m.drive, 0.0, 1.0, 0.12, false, accent, 34.0, Some(MidiCcTarget::TrackDrive), ml);
                    });
                    ui.add_space(3.0);
                    ui.horizontal_wrapped(|ui| {
                        ui.spacing_mut().item_spacing = Vec2::new(3.0, 3.0);
                        minimoog_rocker(ui, (id_prefix, "r_o1"), "OSC 1", &mut m.osc1_on, false, 48.0);
                        minimoog_rocker(ui, (id_prefix, "r_o2"), "OSC 2", &mut m.osc2_on, false, 48.0);
                        minimoog_rocker(ui, (id_prefix, "r_o3"), "OSC 3", &mut m.osc3_on, false, 48.0);
                        minimoog_rocker(ui, (id_prefix, "r_ns"), "NOISE", &mut m.noise_on, false, 48.0);
                        minimoog_rocker(ui, (id_prefix, "r_pnk"), if m.noise_pink { "PINK" } else { "WHITE" }, &mut m.noise_pink, false, 48.0);
                    });
                });
            };

            let render_modifiers = |ui: &mut egui::Ui, m: &mut MoogParams, ml: &mut Option<MidiCcTarget>, w: f32, mh: f32| {
                moog_section(ui, "MODIFIERS (LADDER VCF + DUAL CONTOURS)", accent, w, mh, |ui| {
                    // Row 1: Hero Filter Knobs + Filter Contour
                    ui.horizontal_wrapped(|ui| {
                        ui.spacing_mut().item_spacing = Vec2::new(4.0, 4.0);
                        moog_pointer_knob(ui, (id_prefix, "cut"), "Cutoff", &mut m.cutoff, 35.0, 16_000.0, 1350.0, true, accent, 44.0, Some(MidiCcTarget::TrackCutoff), ml);
                        moog_pointer_knob(ui, (id_prefix, "res"), "Emphasis", &mut m.resonance, 0.0, 0.94, 0.36, false, accent, 44.0, Some(MidiCcTarget::TrackResonance), ml);
                        moog_pointer_knob(ui, (id_prefix, "env"), "Contour", &mut m.env_amount, -1.0, 1.0, 0.58, false, accent, 40.0, None, ml);
                        moog_pointer_knob(ui, (id_prefix, "fa"), "F.Atk", &mut m.filt_attack, 0.002, 1.5, 0.008, true, Color32::from_rgb(245, 198, 92), 32.0, None, ml);
                        moog_pointer_knob(ui, (id_prefix, "fd"), "F.Dec", &mut m.filt_decay, 0.02, 2.5, 0.38, true, Color32::from_rgb(245, 198, 92), 32.0, None, ml);
                        moog_pointer_knob(ui, (id_prefix, "fs"), "F.Sus", &mut m.filt_sustain, 0.0, 1.0, 0.25, false, Color32::from_rgb(245, 198, 92), 32.0, None, ml);
                    });
                    ui.add_space(3.0);
                    // Row 2: Loudness Contour + CRT Oscilloscope
                    ui.horizontal_wrapped(|ui| {
                        ui.spacing_mut().item_spacing = Vec2::new(4.0, 3.0);
                        moog_pointer_knob(ui, (id_prefix, "aa"), "A.Atk", &mut m.amp_attack, 0.002, 1.5, 0.006, true, accent, 32.0, None, ml);
                        moog_pointer_knob(ui, (id_prefix, "ad"), "A.Dec", &mut m.amp_decay, 0.02, 2.5, 0.28, true, accent, 32.0, None, ml);
                        moog_pointer_knob(ui, (id_prefix, "as"), "A.Sus", &mut m.amp_sustain, 0.0, 1.0, 0.65, false, accent, 32.0, None, ml);
                        moog_pointer_knob(ui, (id_prefix, "ar"), "Rel", &mut m.amp_release, 0.02, 3.0, 0.24, true, accent, 32.0, None, ml);
                        draw_crt_oscilloscope(ui, 120.0, 44.0, scope_buf, accent, Some((m.amp_attack, m.amp_decay, m.amp_sustain, m.amp_release)));
                    });
                    ui.add_space(3.0);
                    // Row 3: Keyboard Tracking + Outbound Rack FX
                    ui.horizontal_wrapped(|ui| {
                        ui.spacing_mut().item_spacing = Vec2::new(4.0, 3.0);
                        let mut k_changed = false;
                        k_changed |= minimoog_rocker(ui, (id_prefix, "r_k1"), "KBD 1", &mut m.kbd_ctrl_1, false, 46.0);
                        k_changed |= minimoog_rocker(ui, (id_prefix, "r_k2"), "KBD 2", &mut m.kbd_ctrl_2, false, 46.0);
                        if k_changed {
                            m.key_track = (if m.kbd_ctrl_1 { 0.333 } else { 0.0 })
                                + (if m.kbd_ctrl_2 { 0.667 } else { 0.0 });
                            m.filt_release = m.amp_release;
                        }
                        moog_pointer_knob(ui, (id_prefix, "phs"), "Phaser", &mut m.phaser_mix, 0.0, 1.0, 0.0, false, accent, 30.0, None, ml);
                        moog_pointer_knob(ui, (id_prefix, "cab"), "Cab", &mut m.amp_cab, 0.0, 1.0, 0.0, false, accent, 30.0, None, ml);
                        moog_pointer_knob(ui, (id_prefix, "les"), "Leslie", &mut m.leslie_mix, 0.0, 1.0, 0.0, false, accent, 30.0, Some(MidiCcTarget::TrackLeslieMix), ml);
                    });
                });
            };

            if wide {
                let u = (avail - gap * 3.0) / 18.0;
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = gap;
                    render_controllers(ui, m, midi_learn, u * 2.4, sec_h);
                    render_osc_bank(ui, m, midi_learn, u * 5.9, sec_h);
                    render_mixer(ui, m, midi_learn, u * 3.6, sec_h);
                    render_modifiers(ui, m, midi_learn, u * 6.1, sec_h);
                });
            } else if avail >= 960.0 {
                let w_l = avail * 0.34;
                let w_r = (avail - w_l - gap - 2.0).max(200.0);
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = gap;
                    render_controllers(ui, m, midi_learn, w_l, 154.0);
                    render_osc_bank(ui, m, midi_learn, w_r, 154.0);
                });
                ui.add_space(4.0);
                let w_m = avail * 0.42;
                let w_mod = (avail - w_m - gap - 2.0).max(200.0);
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = gap;
                    render_mixer(ui, m, midi_learn, w_m, 166.0);
                    render_modifiers(ui, m, midi_learn, w_mod, 166.0);
                });
            } else {
                let w_l = avail * 0.36;
                let w_r = (avail - w_l - gap - 2.0).max(200.0);
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = gap;
                    render_controllers(ui, m, midi_learn, w_l, 154.0);
                    render_osc_bank(ui, m, midi_learn, w_r, 154.0);
                });
                ui.add_space(4.0);
                render_mixer(ui, m, midi_learn, avail - 2.0, 108.0);
                ui.add_space(4.0);
                render_modifiers(ui, m, midi_learn, avail - 2.0, 128.0);
            }

            if m.leslie_mix > 0.01 {
                ui.add_space(4.0);
                leslie_half_moon_switch(ui, &mut m.leslie_speed, anim_time, midi_learn);
            }
            ui.add_space(5.0);
            if let Some(st) = draw_mini_step_strip(ui, steps) {
                step_toggle = Some(st);
            }
            ui.add_space(5.0);
            kb_out = render_hardware_keyboard_apron(ui, id_prefix, kb);
        },
    );
    (kb_out, step_toggle)
}

#[allow(clippy::too_many_arguments)]
pub fn render_monolith_d_mono(
    ui: &mut egui::Ui,
    m: &mut MonologueParams,
    scope_buf: &[f32],
    kb: &HardwareKeyboardState<'_>,
    steps: &RackStepStripState<'_>,
    anim_time: f64,
    midi_learn: &mut Option<MidiCcTarget>,
) -> (HardwareKeyboardOutput, Option<usize>) {
    let accent = Color32::from_rgb(104, 198, 255);
    let mut kb_out = HardwareKeyboardOutput::default();
    let mut step_toggle = None;

    road_case_enclosure(
        ui,
        "MONOLITH-D LEAD",
        "Analog Sync / Ring Lead Synth • Blue/Red Rocker Console",
        accent,
        ChassisStyle::WalnutConsole,
        |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = Vec2::new(6.0, 4.0);
                ui.label(RichText::new("Engine:").size(10.0).weak());
                egui::ComboBox::from_id_salt("mono_lead_d_eng")
                    .width(120.0)
                    .selected_text(m.engine.name())
                    .show_ui(ui, |ui| {
                        for &e in &SynthEngine::ALL {
                            if ui.selectable_label(m.engine == e, e.name()).clicked() {
                                m.engine = e;
                            }
                        }
                    });
                if m.engine == SynthEngine::Analog {
                    ui.label(RichText::new("VCO 1:").size(10.0).weak());
                    for (kind, wv) in [
                        (2u8, MonologueOscWave::Saw),
                        (0u8, MonologueOscWave::Triangle),
                        (4u8, MonologueOscWave::Square),
                    ] {
                        if waveform_icon_button(ui, ("ml_w1", kind), kind, m.vco1_wave == wv, accent, wv.name()) {
                            m.vco1_wave = wv;
                        }
                    }
                    ui.separator();
                    ui.label(RichText::new("Mod:").size(10.0).weak());
                    for &mm in &Osc2ModMode::ALL {
                        ui.selectable_value(&mut m.mod_mode, mm, mm.name());
                    }
                } else if m.engine != SynthEngine::SoundFont {
                    let banks = m.engine.bank_names();
                    let cur = (m.engine_bank as usize) % banks.len().max(1);
                    egui::ComboBox::from_id_salt("mono_lead_d_bank")
                        .width(155.0)
                        .selected_text(banks[cur])
                        .show_ui(ui, |ui| {
                            for (bi, &bn) in banks.iter().enumerate() {
                                ui.selectable_value(&mut m.engine_bank, bi as u8, bn);
                            }
                        });
                }
                ui.separator();
                minimoog_rocker(ui, "ml_sustain", "AMP GATE", &mut m.amp_sustain, true, 64.0);
            });
            ui.add_space(5.0);
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = Vec2::new(6.0, 5.0);
                moog_pointer_knob(ui, "ml_cut", "Cutoff", &mut m.cutoff, 35.0, 16_000.0, 1850.0, true, accent, 38.0, Some(MidiCcTarget::TrackCutoff), midi_learn);
                moog_pointer_knob(ui, "ml_res", "Resonance", &mut m.resonance, 0.0, 0.94, 0.42, false, accent, 38.0, Some(MidiCcTarget::TrackResonance), midi_learn);
                moog_pointer_knob(ui, "ml_drv", "Drive", &mut m.drive, 0.0, 1.0, 0.16, false, accent, 38.0, Some(MidiCcTarget::TrackDrive), midi_learn);
                moog_pointer_knob(ui, "ml_gld", "Glide", &mut m.glide, 0.0, 0.5, 0.12, false, accent, 38.0, None, midi_learn);
                moog_pointer_knob(ui, "ml_atk", "EG Attack", &mut m.eg_attack, 0.002, 1.5, 0.005, true, accent, 38.0, None, midi_learn);
                moog_pointer_knob(ui, "ml_dec", "EG Decay", &mut m.eg_decay, 0.02, 2.5, 0.28, true, accent, 38.0, None, midi_learn);
                moog_pointer_knob(ui, "ml_int", "EG Int", &mut m.eg_int, -1.0, 1.0, 0.55, false, accent, 38.0, None, midi_learn);
                moog_pointer_knob(ui, "ml_phs", "Phaser", &mut m.phaser_mix, 0.0, 1.0, 0.0, false, accent, 38.0, None, midi_learn);
                moog_pointer_knob(ui, "ml_cab", "Tube Cab", &mut m.amp_cab, 0.0, 1.0, 0.0, false, accent, 38.0, None, midi_learn);
                moog_pointer_knob(ui, "ml_les", "Leslie", &mut m.leslie_mix, 0.0, 1.0, 0.0, false, accent, 38.0, Some(MidiCcTarget::TrackLeslieMix), midi_learn);
                draw_crt_oscilloscope(ui, 152.0, 54.0, scope_buf, accent, Some((m.eg_attack, m.eg_decay, 0.35, 0.18)));
            });
            if m.leslie_mix > 0.01 {
                ui.add_space(5.0);
                leslie_half_moon_switch(ui, &mut m.leslie_speed, anim_time, midi_learn);
            }
            ui.add_space(5.0);
            if let Some(st) = draw_mini_step_strip(ui, steps) {
                step_toggle = Some(st);
            }
            ui.add_space(5.0);
            kb_out = render_hardware_keyboard_apron(ui, "rack_mono", kb);
        },
    );
    (kb_out, step_toggle)
}

// ============================================================================
// 5. VINTAGE DRUM MACHINES: TR-808, TR-909, LINNDRUM LM-2
// ============================================================================

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum VintageDrumStyle {
    Tr808,
    Tr909,
    LinnDrum,
}

#[allow(clippy::too_many_arguments)]
fn render_vintage_drum_console(
    ui: &mut egui::Ui,
    style_kind: VintageDrumStyle,
    drums: &mut DrumKitParams,
    bpm: &mut f32,
    swing: &mut f32,
    playing: bool,
    anim_time: f64,
    strip: &RackDrumStripState,
    midi_learn: &mut Option<MidiCcTarget>,
) -> CompuBeat78Action {
    let mut act = CompuBeat78Action::default();
    let (title, subtitle, accent, chassis, id_pfx, preset_names, target_model): (
        &str,
        &str,
        Color32,
        ChassisStyle,
        &str,
        &[&str; 6],
        DrumModel,
    ) = match style_kind {
        VintageDrumStyle::Tr808 => (
            if strip.is_hybrid { "TR-808 / HYBRID RHYTHM COMPOSER" } else { "RHYTHM COMPOSER TR-808" },
            "Roland TR-808 Analog Bridges & 6-Osc Metallic Circuit • 4-Color 16-Step Matrix",
            Color32::from_rgb(245, 118, 48),
            ChassisStyle::Tr808Dark,
            "tr808",
            &DRUM_PRESET_NAMES_808,
            DrumModel::Tr808,
        ),
        VintageDrumStyle::Tr909 => (
            "RHYTHM COMPOSER TR-909",
            "Roland TR-909 Punch Kick, Crisp Snare & 6-Bit Ride/Hats • Swing Sequencer",
            Color32::from_rgb(242, 134, 52),
            ChassisStyle::Tr909Silver,
            "tr909",
            &DRUM_PRESET_NAMES_909,
            DrumModel::Tr909,
        ),
        VintageDrumStyle::LinnDrum => (
            "LINNDRUM LM-2 COMPUTER",
            "Roger Linn 12-Bit Sampled Studio Percussion • Channel Faders, Tuning & Pads",
            Color32::from_rgb(104, 198, 255),
            ChassisStyle::WalnutConsole,
            "linn",
            &DRUM_PRESET_NAMES_LINN,
            DrumModel::Linn80s,
        ),
    };

    let step_colors_808 = [
        Color32::from_rgb(218, 56, 46),
        Color32::from_rgb(238, 126, 42),
        Color32::from_rgb(236, 198, 58),
        Color32::from_rgb(234, 228, 212),
    ];

    road_case_enclosure(ui, title, subtitle, accent, chassis, |ui| {
        // 1. Transport + Tempo + Swing + Accent + Preset Bank
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = Vec2::new(6.0, 4.0);
            ui.vertical(|ui| {
                let start_btn = egui::Button::new(
                    RichText::new(if playing { "■ STOP" } else { "▶ START" })
                        .strong()
                        .size(10.5)
                        .color(Color32::WHITE),
                )
                .fill(if playing {
                    Color32::from_rgb(212, 62, 54)
                } else {
                    Color32::from_rgb(48, 152, 92)
                });
                if ui.add(start_btn).clicked() {
                    act.toggle_play = true;
                }
                ui.horizontal(|ui| {
                    let (led_r, _) = ui.allocate_exact_size(Vec2::new(14.0, 14.0), Sense::hover());
                    let beat_pulse = playing && ((anim_time * (*bpm as f64 / 60.0)).fract() < 0.28);
                    ui.painter().circle_filled(
                        led_r.center(),
                        4.5,
                        if beat_pulse {
                            Color32::from_rgb(255, 68, 52)
                        } else {
                            Color32::from_rgb(64, 24, 24)
                        },
                    );
                    ui.label(RichText::new(format!("{:.0} BPM", *bpm)).size(9.5).strong());
                });
            });

            let mut tmp_bpm = *bpm;
            if moog_pointer_knob(ui, (id_pfx, "tempo"), "Tempo", &mut tmp_bpm, 55.0, 210.0, 122.0, false, accent, 42.0, None, midi_learn) {
                *bpm = tmp_bpm;
                act.set_bpm = Some(tmp_bpm);
            }
            moog_pointer_knob(ui, (id_pfx, "acc"), "Accent", &mut drums.accent_level, 0.0, 1.0, 0.4, false, accent, 38.0, None, midi_learn);
            if style_kind != VintageDrumStyle::Tr808 {
                let mut sw = *swing;
                if moog_pointer_knob(ui, (id_pfx, "swg"), "Swing", &mut sw, 0.0, 0.5, 0.08, false, accent, 38.0, None, midi_learn) {
                    *swing = sw;
                    act.set_swing = Some(sw);
                }
            }
            if style_kind == VintageDrumStyle::LinnDrum {
                let is_acou = drums.voices.iter().all(|v| v.model == DrumModel::Acoustic);
                ui.vertical(|ui| {
                    ui.label(RichText::new("EPROM KIT").size(9.0).weak());
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 3.0;
                        if rhythm_push_button(ui, "LM-2", !is_acou, accent) {
                            drums.set_all_model(DrumModel::Linn80s);
                        }
                        if rhythm_push_button(ui, "ACOUSTIC", is_acou, Color32::from_rgb(244, 198, 92)) {
                            drums.set_all_model(DrumModel::Acoustic);
                        }
                    });
                });
            }

            ui.separator();
            ui.vertical(|ui| {
                ui.label(RichText::new("FACTORY PATTERNS:").size(9.0).strong().color(accent));
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing = Vec2::new(3.0, 3.0);
                    for (pi, &pname) in preset_names.iter().enumerate() {
                        if rhythm_push_button(ui, pname, strip.selected_preset == Some(pi), accent) {
                            act.apply_drum_preset = Some((target_model, pi));
                        }
                    }
                });
            });
        });

        ui.add_space(6.0);

        // 2. 8 Voice Channel Strips (responsive 8 cols >= 1340px, 4x2 below)
        let avail = (ui.available_width() - 8.0).max(220.0);
        let cols = if avail >= 1340.0 { 8 } else { 4 };
        let gap = if cols == 8 { 5.0_f32 } else { 4.0_f32 };
        let strip_w = ((avail - gap * (cols - 1) as f32) / cols as f32).floor().max(96.0);
        let edit_lane = drums.cr78.selected_edit_voice.min(7);
        let short_labels = match style_kind {
            VintageDrumStyle::Tr808 => ["BD", "SD", "CP", "CB", "CH", "OH", "TOM", "CYM"],
            VintageDrumStyle::Tr909 => ["BD", "SD", "CP", "RIM", "CH", "OH", "TOM", "CYM"],
            VintageDrumStyle::LinnDrum => ["KICK", "SNR", "CLAP", "COWB", "CH", "OH", "TOM", "CYM"],
        };
        let third_knob_lbl = match style_kind {
            VintageDrumStyle::Tr808 => ["Tone", "Snap", "Tone", "Tone", "Tone", "Tone", "Tune", "Tone"],
            VintageDrumStyle::Tr909 => ["Atk", "Snap", "Tone", "Tune", "Tone", "Tone", "Tune", "Ride"],
            VintageDrumStyle::LinnDrum => ["Tune", "Snap", "Tune", "Tune", "Tone", "Tone", "Tune", "Tone"],
        };

        for row in 0..(8 / cols) {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = gap;
                for c in 0..cols {
                    let vi = row * cols + c;
                    let selected = edit_lane == vi;
                    let v = &mut drums.voices[vi];
                    let col_bar = match style_kind {
                        VintageDrumStyle::Tr808 => step_colors_808[vi % 4],
                        _ => accent,
                    };
                    let inner_w = (strip_w - 12.0).max(76.0);
                    egui::Frame::none()
                        .fill(if selected {
                            Color32::from_rgb(30, 32, 38)
                        } else {
                            Color32::from_rgb(19, 21, 25)
                        })
                        .rounding(Rounding::same(4.0))
                        .inner_margin(egui::Margin::symmetric(5.0, 4.0))
                        .stroke(Stroke::new(
                            if selected { 1.4_f32 } else { 1.0_f32 },
                            if selected { col_bar } else { Color32::from_rgb(56, 60, 70) },
                        ))
                        .show(ui, |ui| {
                            ui.set_width(inner_w);
                            ui.horizontal(|ui| {
                                ui.spacing_mut().item_spacing.x = 3.0;
                                let lbl_txt = if strip.is_hybrid {
                                    format!("{} {}", v.model.short_name(), short_labels[vi])
                                } else {
                                    short_labels[vi].to_string()
                                };
                                let sel_btn = egui::Button::new(
                                    RichText::new(lbl_txt)
                                        .strong()
                                        .size(9.5)
                                        .color(if selected { Color32::from_rgb(14, 16, 20) } else { col_bar }),
                                )
                                .fill(if selected { col_bar } else { Color32::from_rgb(34, 38, 46) });
                                if ui
                                    .add(sel_btn)
                                    .on_hover_text("Select voice lane in 16-step sequencer")
                                    .clicked()
                                {
                                    drums.cr78.selected_edit_voice = vi;
                                    act.select_edit_voice = Some(vi);
                                }
                                let mute_btn = egui::Button::new(
                                    RichText::new("M")
                                        .strong()
                                        .size(9.0)
                                        .color(if v.mute { Color32::WHITE } else { Color32::from_rgb(168, 174, 186) }),
                                )
                                .fill(if v.mute { Color32::from_rgb(200, 56, 64) } else { Color32::from_rgb(32, 34, 42) });
                                if ui.add(mute_btn).on_hover_text("Mute voice").clicked() {
                                    v.mute = !v.mute;
                                }
                            });
                            ui.add_space(3.0);
                            ui.horizontal(|ui| {
                                ui.spacing_mut().item_spacing.x = 3.0;
                                moog_pointer_knob(ui, (id_pfx, "lvl", vi), "Lvl", &mut v.level, 0.0, 1.5, 0.85, false, col_bar, 27.0, None, midi_learn);
                                moog_pointer_knob(ui, (id_pfx, "dec", vi), "Dec", &mut v.decay, 0.05, 1.0, 0.50, false, col_bar, 27.0, None, midi_learn);
                                if matches!(vi, 1 | 2) {
                                    moog_pointer_knob(ui, (id_pfx, "snp", vi), third_knob_lbl[vi], &mut v.snappy, 0.0, 1.0, 0.55, false, col_bar, 27.0, None, midi_learn);
                                } else if style_kind == VintageDrumStyle::LinnDrum || vi == 6 || (style_kind == VintageDrumStyle::Tr909 && vi == 3) {
                                    moog_pointer_knob(ui, (id_pfx, "tun", vi), third_knob_lbl[vi], &mut v.tune, -12.0, 12.0, 0.0, false, col_bar, 27.0, None, midi_learn);
                                } else {
                                    moog_pointer_knob(ui, (id_pfx, "ton", vi), third_knob_lbl[vi], &mut v.tone, 0.0, 1.0, 0.50, false, col_bar, 27.0, None, midi_learn);
                                }
                            });
                        });
                }
            });
            if row + 1 < 8 / cols {
                ui.add_space(4.0);
            }
        }

        ui.add_space(6.0);

        // 3. Signature 16-Step Sequencer (Left-click = Active, Right-click = Accent)
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = Vec2::new(8.0, 2.0);
            ui.label(
                RichText::new(format!(
                    "STEP SEQUENCER {}-{}: {} (LEFT-CLICK STEP • RIGHT-CLICK ACCENT)",
                    strip.step_offset + 1,
                    strip.step_offset + 16,
                    short_labels[edit_lane]
                ))
                    .strong()
                    .size(9.5)
                    .color(accent),
            );
        });
        ui.add_space(3.0);
        let step_gap = 3.0_f32;
        let step_w = ((avail - step_gap * 15.0) / 16.0).clamp(18.0, 56.0);
        let step_h = 34.0_f32;
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = step_gap;
            for i in 0..16 {
                let (rect, resp) = ui.allocate_exact_size(Vec2::new(step_w, step_h), Sense::click());
                if resp.clicked() {
                    act.toggle_step = Some(i);
                } else if resp.secondary_clicked() {
                    act.toggle_step_accent = Some(i);
                }
                let active = strip.active_steps[i];
                let accented = strip.accent_steps[i];
                let is_cur = strip.current_step == Some(i);

                let base_col = match style_kind {
                    VintageDrumStyle::Tr808 => step_colors_808[i / 4],
                    VintageDrumStyle::Tr909 => {
                        if i % 4 == 0 {
                            Color32::from_rgb(242, 134, 52)
                        } else {
                            Color32::from_rgb(206, 204, 198)
                        }
                    }
                    VintageDrumStyle::LinnDrum => {
                        if i % 4 == 0 {
                            Color32::from_rgb(96, 184, 240)
                        } else {
                            Color32::from_rgb(66, 72, 86)
                        }
                    }
                };
                let fill = if active {
                    if is_cur { base_col } else { base_col.gamma_multiply(0.92) }
                } else if is_cur {
                    base_col.gamma_multiply(0.45)
                } else {
                    base_col.gamma_multiply(0.32)
                };
                let p = ui.painter();
                p.rect_filled(rect, Rounding::same(3.0), fill);
                p.rect_stroke(
                    rect,
                    Rounding::same(3.0),
                    Stroke::new(
                        if is_cur { 1.8_f32 } else { 1.0_f32 },
                        if is_cur {
                            Color32::WHITE
                        } else if accented && active {
                            Color32::from_rgb(255, 224, 92)
                        } else {
                            Color32::from_rgb(38, 42, 50)
                        },
                    ),
                );
                // Top Step LED
                let led_col = if active {
                    Color32::from_rgb(255, 58, 44)
                } else if is_cur {
                    Color32::from_rgb(255, 190, 88)
                } else {
                    Color32::from_rgb(34, 20, 22)
                };
                p.circle_filled(Pos2::new(rect.center().x, rect.top() + 8.0), 3.3, led_col);
                if accented && active {
                    p.circle_filled(Pos2::new(rect.right() - 6.0, rect.top() + 7.0), 2.4, Color32::from_rgb(255, 228, 86));
                }
                let abs_step = strip.step_offset + i + 1;
                if step_w >= 20.0 {
                    p.text(
                        Pos2::new(rect.center().x, rect.bottom() - 8.5),
                        Align2::CENTER_CENTER,
                        format!("{}", abs_step),
                        FontId::proportional(8.5),
                        if style_kind == VintageDrumStyle::LinnDrum && !active {
                            Color32::from_rgb(212, 220, 232)
                        } else {
                            Color32::from_rgb(16, 18, 22)
                        },
                    );
                }
                resp.on_hover_text(format!("Step {} (Left-click = Hit • Right-click = Accent)", abs_step));
            }
        });

        ui.add_space(5.0);

        // 4. Trigger Pads
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = Vec2::new(4.0, 4.0);
            ui.label(RichText::new("TRIGGER PADS:").size(9.5).strong().color(accent));
            for (i, &vid) in DrumVoiceId::ALL.iter().enumerate() {
                let lbl = vid.short_name_for_model(drums.voices[i].model);
                let pad_col = if style_kind == VintageDrumStyle::Tr808 {
                    step_colors_808[i % 4]
                } else {
                    accent
                };
                let btn = egui::Button::new(RichText::new(lbl).strong().size(9.8))
                    .min_size(Vec2::new(62.0, 26.0))
                    .fill(if style_kind == VintageDrumStyle::LinnDrum {
                        Color32::from_rgb(24, 26, 32)
                    } else {
                        Color32::from_rgb(34, 38, 48)
                    })
                    .stroke(Stroke::new(1.1_f32, pad_col.gamma_multiply(0.85)));
                if ui.add(btn).clicked() {
                    act.trigger_voice = Some(i);
                }
            }
        });
    });

    act
}

#[allow(clippy::too_many_arguments)]
pub fn render_tr808_rack(
    ui: &mut egui::Ui,
    drums: &mut DrumKitParams,
    bpm: &mut f32,
    swing: &mut f32,
    playing: bool,
    anim_time: f64,
    strip: &RackDrumStripState,
    midi_learn: &mut Option<MidiCcTarget>,
) -> CompuBeat78Action {
    render_vintage_drum_console(
        ui,
        VintageDrumStyle::Tr808,
        drums,
        bpm,
        swing,
        playing,
        anim_time,
        strip,
        midi_learn,
    )
}

#[allow(clippy::too_many_arguments)]
pub fn render_tr909_rack(
    ui: &mut egui::Ui,
    drums: &mut DrumKitParams,
    bpm: &mut f32,
    swing: &mut f32,
    playing: bool,
    anim_time: f64,
    strip: &RackDrumStripState,
    midi_learn: &mut Option<MidiCcTarget>,
) -> CompuBeat78Action {
    render_vintage_drum_console(
        ui,
        VintageDrumStyle::Tr909,
        drums,
        bpm,
        swing,
        playing,
        anim_time,
        strip,
        midi_learn,
    )
}

#[allow(clippy::too_many_arguments)]
pub fn render_linndrum_rack(
    ui: &mut egui::Ui,
    drums: &mut DrumKitParams,
    bpm: &mut f32,
    swing: &mut f32,
    playing: bool,
    anim_time: f64,
    strip: &RackDrumStripState,
    midi_learn: &mut Option<MidiCcTarget>,
) -> CompuBeat78Action {
    render_vintage_drum_console(
        ui,
        VintageDrumStyle::LinnDrum,
        drums,
        bpm,
        swing,
        playing,
        anim_time,
        strip,
        midi_learn,
    )
}

// ============================================================================
// 6. ROLAND TB-303 BASS LINE (SILVER FACEPLATE + 16-STEP ACCENT/SLIDE GRID)
// ============================================================================

#[allow(clippy::too_many_arguments)]
pub fn render_tb303_rack(
    ui: &mut egui::Ui,
    p303: &mut Tb303Params,
    seq: &MelodicTrackSeq,
    page_start: usize,
    current_step: Option<usize>,
    scope_buf: &[f32],
    kb: &HardwareKeyboardState<'_>,
    midi_learn: &mut Option<MidiCcTarget>,
    id_prefix: &str,
) -> Tb303RackAction {
    let mut act = Tb303RackAction::default();
    let accent = Color32::from_rgb(192, 255, 72);

    road_case_enclosure(
        ui,
        "TB-303 ACID LINE",
        "Roland TB-303 Transistor Bass Line • 18dB Diode Ladder • Accent & Slide Sequencer",
        accent,
        ChassisStyle::AluminumVintage,
        |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = Vec2::new(6.0, 5.0);
                ui.vertical(|ui| {
                    ui.label(RichText::new("WAVE").size(9.0).weak());
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 3.0;
                        for (kind, wv, lbl) in [(2u8, Tb303Wave::Saw, "SAW"), (4u8, Tb303Wave::Square, "SQR")] {
                            if waveform_icon_button(ui, (id_prefix, "w303", kind), kind, p303.wave == wv, accent, lbl) {
                                p303.wave = wv;
                            }
                        }
                    });
                    ui.add_space(3.0);
                    if ui.small_button("🎲 Acid Line").on_hover_text("Generate acid 303 pattern").clicked() {
                        act.randomize_acid = true;
                    }
                });

                moog_pointer_knob(ui, (id_prefix, "tun"), "Tuning", &mut p303.tuning, -12.0, 12.0, 0.0, false, accent, 38.0, None, midi_learn);
                moog_pointer_knob(ui, (id_prefix, "cut"), "Cut Off", &mut p303.cutoff, 80.0, 8000.0, 420.0, true, accent, 44.0, Some(MidiCcTarget::TrackCutoff), midi_learn);
                moog_pointer_knob(ui, (id_prefix, "res"), "Resonance", &mut p303.resonance, 0.0, 0.96, 0.72, false, accent, 44.0, Some(MidiCcTarget::TrackResonance), midi_learn);
                moog_pointer_knob(ui, (id_prefix, "env"), "Env Mod", &mut p303.env_mod, 0.0, 1.0, 0.68, false, accent, 40.0, None, midi_learn);
                moog_pointer_knob(ui, (id_prefix, "dec"), "Decay", &mut p303.decay, 0.06, 1.8, 0.34, true, accent, 38.0, None, midi_learn);
                moog_pointer_knob(ui, (id_prefix, "acc"), "Accent", &mut p303.accent, 0.0, 1.0, 0.78, false, Color32::from_rgb(245, 198, 72), 38.0, None, midi_learn);
                moog_pointer_knob(ui, (id_prefix, "ovr"), "Overdrive", &mut p303.overdrive, 0.0, 1.0, 0.12, false, Color32::from_rgb(245, 118, 68), 38.0, Some(MidiCcTarget::TrackDrive), midi_learn);
                draw_crt_oscilloscope(ui, 136.0, 50.0, scope_buf, accent, Some((0.003, p303.decay, 0.0, 0.08)));
            });

            ui.add_space(6.0);
            ui.label(
                RichText::new(format!(
                    "303 STEPS {}-{} (GATE / ACCENT / SLIDE)",
                    page_start + 1,
                    page_start + 16
                ))
                .strong()
                .size(9.5)
                .color(accent),
            );
            ui.add_space(3.0);

            let avail = ui.available_width();
            let cols = if avail >= 1020.0 { 16 } else { 8 };
            let gap = 3.0_f32;
            let cw = ((avail - gap * (cols - 1) as f32) / cols as f32).max(48.0);
            let inner_w = (cw - 6.0).max(40.0);

            for row in 0..(16 / cols) {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = gap;
                    for c in 0..cols {
                        let i = row * cols + c;
                        let abs_i = (page_start + i).min(seq.steps.len().saturating_sub(1));
                        let st = seq.steps[abs_i];
                        let is_cur = current_step == Some(abs_i);
                        egui::Frame::none()
                            .fill(if is_cur {
                                accent.gamma_multiply(0.22)
                            } else if st.active {
                                Color32::from_rgb(28, 32, 36)
                            } else {
                                Color32::from_rgb(20, 22, 26)
                            })
                            .rounding(Rounding::same(3.0))
                            .inner_margin(egui::Margin::symmetric(3.0, 3.0))
                            .stroke(Stroke::new(
                                if is_cur { 1.4_f32 } else { 1.0_f32 },
                                if is_cur { Color32::WHITE } else if st.active { accent.gamma_multiply(0.55) } else { Color32::from_rgb(56, 62, 72) },
                            ))
                            .show(ui, |ui| {
                                ui.set_width(inner_w);
                                ui.vertical_centered(|ui| {
                                    ui.spacing_mut().item_spacing.y = 2.0;
                                    let note_txt = if st.active { note_name(st.note) } else { format!("{:02}", abs_i + 1) };
                                    let gate_btn = egui::Button::new(
                                        RichText::new(note_txt)
                                            .strong()
                                            .size(9.2)
                                            .color(if st.active { Color32::from_rgb(14, 16, 20) } else { Color32::from_rgb(150, 158, 174) }),
                                    )
                                    .fill(if st.active { accent } else { Color32::from_rgb(36, 40, 48) });
                                    if ui.add(gate_btn).on_hover_text("Toggle step gate").clicked() {
                                        act.toggle_step = Some(abs_i);
                                    }
                                    ui.horizontal(|ui| {
                                        ui.spacing_mut().item_spacing.x = 2.0;
                                        let a_btn = egui::Button::new(
                                            RichText::new("A")
                                                .strong()
                                                .size(8.5)
                                                .color(if st.accent { Color32::from_rgb(14, 16, 20) } else { Color32::from_rgb(174, 180, 192) }),
                                        )
                                        .fill(if st.accent { Color32::from_rgb(245, 198, 72) } else { Color32::from_rgb(32, 36, 44) });
                                        if ui.add(a_btn).on_hover_text("Toggle 303 Accent").clicked() {
                                            act.toggle_accent = Some(abs_i);
                                        }
                                        let s_btn = egui::Button::new(
                                            RichText::new("S")
                                                .strong()
                                                .size(8.5)
                                                .color(if st.slide { Color32::from_rgb(14, 16, 20) } else { Color32::from_rgb(174, 180, 192) }),
                                        )
                                        .fill(if st.slide { Color32::from_rgb(96, 196, 255) } else { Color32::from_rgb(32, 36, 44) });
                                        if ui.add(s_btn).on_hover_text("Toggle 303 Slide / Glide").clicked() {
                                            act.toggle_slide = Some(abs_i);
                                        }
                                    });
                                });
                            });
                    }
                });
                if row == 0 && cols == 8 {
                    ui.add_space(3.0);
                }
            }

            ui.add_space(5.0);
            act.kb = render_hardware_keyboard_apron(ui, id_prefix, kb);
        },
    );
    act
}

// ============================================================================
// 7. TUBE STACK-59 ELECTRIC GUITAR RIG + 12AX7 AMP HEAD
// ============================================================================

#[allow(clippy::too_many_arguments)]
pub fn render_guitar_amp_rack(
    ui: &mut egui::Ui,
    engine: &mut SynthEngine,
    bank: &mut u8,
    drive: &mut f32,
    cutoff: &mut f32,
    resonance: &mut f32,
    morph: &mut f32,
    decay: &mut f32,
    amp_cab: &mut f32,
    phaser_mix: &mut f32,
    poly_mode: &mut bool,
    show_poly_switch: bool,
    scope_buf: &[f32],
    kb: &HardwareKeyboardState<'_>,
    steps: &RackStepStripState<'_>,
    midi_learn: &mut Option<MidiCcTarget>,
    id_prefix: &str,
) -> (HardwareKeyboardOutput, Option<usize>) {
    let accent = Color32::from_rgb(232, 168, 74);
    let mut kb_out = HardwareKeyboardOutput::default();
    let mut step_toggle = None;
    let rigs = SynthEngine::ElectricGuitar.bank_names();

    road_case_enclosure(
        ui,
        "TUBE STACK-59",
        "Physical-Modeled Electric Guitar • Thiran Tuned Steel Strings • 12AX7 Tube Stack & 4×12 Cab",
        accent,
        ChassisStyle::TweedAmp,
        |ui| {
            // Rig Channel Selector
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = Vec2::new(4.0, 4.0);
                ui.label(RichText::new("AMP CHANNEL:").strong().size(9.5).color(accent));
                for (bi, &rn) in rigs.iter().enumerate() {
                    if rhythm_push_button(ui, rn, (*bank as usize % rigs.len()) == bi, accent) {
                        *engine = SynthEngine::ElectricGuitar;
                        *bank = bi as u8;
                    }
                }
            });

            ui.add_space(5.0);

            // Tube Preamp & Cabinet Controls
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = Vec2::new(6.0, 5.0);
                moog_pointer_knob(ui, (id_prefix, "drv"), "Gain", drive, 0.0, 1.0, 0.56, false, Color32::from_rgb(244, 118, 62), 44.0, Some(MidiCcTarget::TrackDrive), midi_learn);
                moog_pointer_knob(ui, (id_prefix, "tone"), "Tone", cutoff, 350.0, 12_000.0, 4400.0, true, accent, 44.0, Some(MidiCcTarget::TrackCutoff), midi_learn);
                moog_pointer_knob(ui, (id_prefix, "pres"), "Presence", resonance, 0.0, 0.94, 0.22, false, accent, 38.0, Some(MidiCcTarget::TrackResonance), midi_learn);
                moog_pointer_knob(ui, (id_prefix, "vib"), "Vib / Sprg", morph, 0.0, 1.0, 0.25, false, accent, 38.0, None, midi_learn);
                moog_pointer_knob(ui, (id_prefix, "sus"), "Sustain", decay, 0.08, 1.8, 0.68, true, accent, 38.0, None, midi_learn);
                moog_pointer_knob(ui, (id_prefix, "cab"), "Cab Weight", amp_cab, 0.0, 1.0, 0.70, false, accent, 38.0, None, midi_learn);
                moog_pointer_knob(ui, (id_prefix, "phs"), "Phaser", phaser_mix, 0.0, 1.0, 0.0, false, Color32::from_rgb(138, 210, 248), 36.0, None, midi_learn);
                if show_poly_switch {
                    minimoog_rocker(ui, (id_prefix, "poly"), "CHORD POLY", poly_mode, true, 64.0);
                }
                draw_crt_oscilloscope(ui, 144.0, 52.0, scope_buf, accent, Some((0.003, *decay, 0.7, 0.18)));
            });

            ui.add_space(5.0);
            if let Some(st) = draw_mini_step_strip(ui, steps) {
                step_toggle = Some(st);
            }
            ui.add_space(5.0);
            kb_out = render_hardware_keyboard_apron(ui, id_prefix, kb);
        },
    );
    (kb_out, step_toggle)
}
