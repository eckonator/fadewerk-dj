// SPDX-License-Identifier: GPL-3.0-or-later
//! Klangregelung (Einstellungen → Audio): sechs Bänder für den Lautsprecherweg, mit Voreinstellungen für Räume,
//! Anlagen und Musikrichtungen sowie eigenen, gespeicherten. Die Kurve zeigt die Pegel; Punkte lassen sich ziehen,
//! Doppel- oder Rechtsklick setzt ein Band auf 0 dB, Mausrad und Pfeiltasten verstellen in halben dB.

use eframe::egui::{self, Align2, Button, Color32, Pos2, Rect, RichText, Sense, Stroke, pos2, vec2};
use fw_engine::master_eq::{BANDS, FREQS, MAX_DB};
use serde::{Deserialize, Serialize};

use crate::fonts;
use crate::i18n::{tr, trf};
use crate::theme;

/// Eigene, unter einem Namen gespeicherte Einstellung.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct EqPreset {
    pub name: String,
    pub gains: [f32; BANDS],
}

/// Feste Voreinstellung: Schlüssel (gespeichert), Anzeigename (über `tr`), Pegel 60 Hz … 15 kHz.
struct Builtin {
    key: &'static str,
    name: &'static str,
    gains: [f32; BANDS],
}

/// Für Räume und Anlagen …
const ROOM: [Builtin; 6] = [
    Builtin { key: "natur", name: "Natürlich", gains: [0.0; BANDS] },
    Builtin { key: "saal", name: "Dröhnender Saal", gains: [-5.0, -4.0, -1.5, 0.0, 0.0, 0.0] },
    Builtin { key: "klein", name: "Kleine Lautsprecher", gains: [-6.0, 3.0, 1.0, 0.0, 1.0, 2.0] },
    Builtin { key: "draussen", name: "Draußen", gains: [2.0, 1.0, 0.0, 1.0, 2.0, 4.0] },
    Builtin { key: "sprache", name: "Sprache / Durchsage", gains: [-6.0, -3.0, 0.0, 3.0, 3.0, 0.0] },
    Builtin { key: "leise", name: "Leise im Hintergrund", gains: [4.0, 2.0, 0.0, 0.0, 1.0, 3.0] },
];

/// … und für Musikrichtungen.
const MUSIC: [Builtin; 6] = [
    Builtin { key: "dance", name: "Dance", gains: [5.0, 3.0, -1.0, 0.0, 1.0, 3.0] },
    Builtin { key: "hiphop", name: "Hip-Hop", gains: [6.0, 3.0, -2.0, 1.0, 2.0, 1.0] },
    Builtin { key: "rock", name: "Rock", gains: [4.0, 2.0, -1.0, 1.0, 3.0, 3.0] },
    Builtin { key: "pop", name: "Pop", gains: [-1.0, 1.0, 2.0, 2.0, 1.0, 0.0] },
    Builtin { key: "schlager", name: "Schlager", gains: [2.0, 1.0, 0.0, 1.0, 2.0, 2.0] },
    Builtin { key: "klassik", name: "Klassik", gains: [2.0, 1.0, -1.0, 0.0, 1.0, 2.0] },
];

/// Präfix gespeicherter Schlüssel für eigene Voreinstellungen.
const OWN: &str = "eigen:";

/// Anzeigename der gewählten Voreinstellung; leer = von Hand eingestellt.
fn label(key: &str) -> String {
    if let Some(b) = ROOM.iter().chain(&MUSIC).find(|b| b.key == key) {
        return tr(b.name).to_owned();
    }
    match key.strip_prefix(OWN) {
        Some(name) => name.to_owned(),
        None => tr("Eigene Einstellung").to_owned(),
    }
}

/// Was der Nutzer geändert hat.
pub enum EqEdit {
    /// Neue Pegel bzw. Voreinstellung (Schlüssel, leer = von Hand).
    Set { gains: [f32; BANDS], preset: String },
    /// Jetzige Pegel unter diesem Namen speichern.
    Save(String),
    /// Eigene Voreinstellung löschen.
    Delete(String),
}

/// Zustand des Bearbeitens: Name beim Speichern (offen = `Some`).
#[derive(Default)]
pub struct EqEditor {
    save_name: Option<String>,
}

impl EqEditor {
    /// Auswahl, Kurve und Tasten. `on` = Klangregelung eingeschaltet (sonst gedämpft gezeichnet).
    pub fn show(&mut self, ui: &mut egui::Ui, on: bool, gains: [f32; BANDS], preset: &str, custom: &[EqPreset]) -> Option<EqEdit> {
        let mut edit = None;
        ui.horizontal(|ui| {
            ui.label(RichText::new(tr("Voreinstellung")).color(theme::dim()));
            egui::ComboBox::from_id_salt("master-eq-preset").selected_text(label(preset)).width(240.0).height(420.0).show_ui(ui, |ui| {
                let mut group = |ui: &mut egui::Ui, title: &str, items: &[Builtin]| {
                    ui.label(RichText::new(title).size(11.0).color(theme::faint()));
                    for b in items {
                        if ui.selectable_label(preset == b.key, tr(b.name)).clicked() {
                            edit = Some(EqEdit::Set { gains: b.gains, preset: b.key.into() });
                        }
                    }
                };
                group(ui, tr("Raum und Anlage"), &ROOM);
                ui.separator();
                group(ui, tr("Musik"), &MUSIC);
                if !custom.is_empty() {
                    ui.separator();
                    ui.label(RichText::new(tr("Eigene")).size(11.0).color(theme::faint()));
                    for c in custom {
                        let key = format!("{OWN}{}", c.name);
                        if ui.selectable_label(preset == key, &c.name).clicked() {
                            edit = Some(EqEdit::Set { gains: c.gains, preset: key });
                        }
                    }
                }
            });
        });
        ui.add_space(6.0);
        if let Some(gains) = curve(ui, on, gains) {
            edit = Some(EqEdit::Set { gains, preset: String::new() });
        }
        ui.add_space(6.0);
        ui.horizontal(|ui| {
            if ui.add_enabled(gains != [0.0; BANDS], Button::new(tr("Zurücksetzen"))).on_hover_text(tr("Alle Bänder auf 0 dB (Natürlich)")).clicked() {
                edit = Some(EqEdit::Set { gains: [0.0; BANDS], preset: "natur".into() });
            }
            match self.save_name.as_mut() {
                None => {
                    if ui.button(tr("Speichern unter …")).on_hover_text(tr("Die jetzige Einstellung als eigene Voreinstellung merken, etwa für einen bestimmten Saal")).clicked() {
                        self.save_name = Some(preset.strip_prefix(OWN).unwrap_or_default().to_owned());
                    }
                }
                Some(name) => {
                    let r = ui.add(egui::TextEdit::singleline(name).hint_text(tr("Name, z. B. Bürgerhaus")).desired_width(180.0));
                    let enter = r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                    let valid = !name.trim().is_empty();
                    if (ui.add_enabled(valid, Button::new(tr("Speichern"))).clicked() || enter) && valid {
                        edit = Some(EqEdit::Save(name.trim().to_owned()));
                        self.save_name = None;
                    } else if ui.button(tr("Abbrechen")).clicked() || ui.input(|i| i.key_pressed(egui::Key::Escape)) {
                        self.save_name = None;
                    }
                }
            }
            if let Some(name) = preset.strip_prefix(OWN)
                && self.save_name.is_none()
                && ui.button(RichText::new(trf("„{}“ löschen", &[&name])).color(theme::cue())).clicked()
            {
                edit = Some(EqEdit::Delete(name.to_owned()));
            }
        });
        edit
    }
}

/// Höhe der Kurve.
const CURVE_H: f32 = 170.0;

/// Kurve mit sechs ziehbaren Punkten. Liefert neue Pegel, wenn sich etwas geändert hat.
fn curve(ui: &mut egui::Ui, on: bool, gains: [f32; BANDS]) -> Option<[f32; BANDS]> {
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), CURVE_H), Sense::hover());
    let p = ui.painter().clone();
    crate::hw::well(&p, rect, 6.0);
    // Platz für dB links und Frequenzen unten
    let plot = Rect::from_min_max(pos2(rect.left() + 46.0, rect.top() + 14.0), pos2(rect.right() - 24.0, rect.bottom() - 26.0));
    let y_of = |db: f32| plot.center().y - db / MAX_DB * plot.height() / 2.0;
    let db_of = |y: f32| ((plot.center().y - y) / (plot.height() / 2.0) * MAX_DB).clamp(-MAX_DB, MAX_DB);
    let x_of = |b: usize| plot.left() + plot.width() * b as f32 / (BANDS - 1) as f32;
    let ink = theme::well_ink();
    let grid = Stroke::new(1.0, ink.gamma_multiply(0.12));
    for db in [-MAX_DB, -6.0, 0.0, 6.0, MAX_DB] {
        let y = y_of(db);
        let stroke = if db == 0.0 { Stroke::new(1.0, ink.gamma_multiply(0.3)) } else { grid };
        p.hline(plot.x_range(), y, stroke);
        let text = if db == 0.0 { "0 dB".to_owned() } else { format!("{db:+.0}") };
        p.text(pos2(rect.left() + 38.0, y), Align2::RIGHT_CENTER, text, fonts::list(10.5), ink.gamma_multiply(0.55));
    }
    for (b, f) in FREQS.iter().enumerate() {
        p.vline(x_of(b), plot.y_range(), grid);
        let text = if *f >= 1000.0 { format!("{} kHz", (f / 1000.0).to_string().replace('.', if crate::i18n::lang() == crate::i18n::Lang::De { "," } else { "." })) } else { format!("{f:.0} Hz") };
        p.text(pos2(x_of(b), rect.bottom() - 13.0), Align2::CENTER_CENTER, text, fonts::list(10.5), ink.gamma_multiply(0.6));
    }

    // Punkte zuerst anmelden, damit Ziehen im selben Bild in der Kurve landet
    let mut new = gains;
    let mut hovered = None;
    for b in 0..BANDS {
        let center = pos2(x_of(b), y_of(gains[b]));
        let hit = Rect::from_center_size(pos2(center.x, plot.center().y), vec2(36.0, plot.height() + 20.0));
        let resp = ui.interact(hit, ui.id().with(("master-eq-band", b)), Sense::click_and_drag()).on_hover_cursor(egui::CursorIcon::ResizeVertical);
        if resp.dragged()
            && let Some(pt) = resp.interact_pointer_pos()
        {
            new[b] = (db_of(pt.y) * 2.0).round() / 2.0;
        }
        if resp.double_clicked() || resp.secondary_clicked() {
            new[b] = 0.0;
        }
        if let Some(v) = crate::hw::nudge(ui, &resp, new[b], 0.5, -MAX_DB, MAX_DB) {
            new[b] = v;
        }
        if resp.hovered() || resp.dragged() {
            hovered = Some(b);
        }
        resp.on_hover_text(tr("Ziehen, Mausrad oder Pfeiltasten; Doppelklick = 0 dB"));
    }

    // Kurve: weich durch die Punkte (Catmull-Rom), Fläche zur 0-Linie leicht gefärbt
    let accent = if on { theme::select_accent() } else { ink.gamma_multiply(0.45) };
    let pts: Vec<Pos2> = (0..BANDS).map(|b| pos2(x_of(b), y_of(new[b]))).collect();
    let mut line = Vec::new();
    for i in 0..BANDS - 1 {
        let (p0, p1, p2, p3) = (pts[i.saturating_sub(1)], pts[i], pts[i + 1], pts[(i + 2).min(BANDS - 1)]);
        for k in 0..12 {
            let t = k as f32 / 12.0;
            let (t2, t3) = (t * t, t * t * t);
            let c = |a: f32, b: f32, c: f32, d: f32| 0.5 * (2.0 * b + (-a + c) * t + (2.0 * a - 5.0 * b + 4.0 * c - d) * t2 + (-a + 3.0 * b - 3.0 * c + d) * t3);
            line.push(pos2(c(p0.x, p1.x, p2.x, p3.x), c(p0.y, p1.y, p2.y, p3.y).clamp(plot.top(), plot.bottom())));
        }
    }
    line.push(pts[BANDS - 1]);
    let zero = y_of(0.0);
    let fill = accent.gamma_multiply(if on { 0.16 } else { 0.08 });
    for w in line.windows(2) {
        let quad = vec![w[0], w[1], pos2(w[1].x, zero), pos2(w[0].x, zero)];
        p.add(egui::Shape::convex_polygon(quad, fill, Stroke::NONE));
    }
    p.add(egui::Shape::line(line, Stroke::new(2.0, accent)));
    for (b, pt) in pts.iter().enumerate() {
        let active = hovered == Some(b);
        p.circle_filled(*pt, if active { 6.5 } else { 5.0 }, if on { Color32::WHITE } else { ink.gamma_multiply(0.7) });
        if active || new[b] != 0.0 {
            let text = if new[b] == 0.0 { "0".to_owned() } else { format!("{:+.1}", new[b]).replace(".0", "") };
            let y = if new[b] >= 0.0 { pt.y - 14.0 } else { pt.y + 14.0 };
            p.text(pos2(pt.x, y), Align2::CENTER_CENTER, text, fonts::list(11.0), ink.gamma_multiply(if active { 1.0 } else { 0.7 }));
        }
    }
    (new != gains).then_some(new)
}

/// Pegel einer festen Voreinstellung (Entwicklerschalter `FW_EQ`).
pub fn builtin(key: &str) -> Option<[f32; BANDS]> {
    ROOM.iter().chain(&MUSIC).find(|b| b.key == key).map(|b| b.gains)
}

/// Begrenzt Pegel aus den Einstellungen (unendlich, zu groß).
pub fn sanitize(gains: &mut [f32; BANDS]) {
    for g in gains {
        *g = if g.is_finite() { g.clamp(-MAX_DB, MAX_DB) } else { 0.0 };
    }
}

/// Anzeigenamen der festen Voreinstellungen (für den Übersetzungstest).
#[cfg(test)]
pub fn builtin_names() -> Vec<&'static str> {
    ROOM.iter().chain(&MUSIC).map(|b| b.name).collect()
}
