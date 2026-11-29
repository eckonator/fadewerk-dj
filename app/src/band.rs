// SPDX-License-Identifier: GPL-3.0-or-later
//! Rahmen ziehen in Titellisten: mit gedrückter Maus über mehrere Titel ziehen markiert sie. Am oberen oder
//! unteren Rand scrollt die Liste mit, je weiter der Zeiger darüber hinaus ist, desto schneller.
//!
//! Rahmen mit ⌘ (Mac) bzw. Strg + Ziehen auf einer Zeile (Nutzerwahl 2026-11-30; Strg+Klick ist auf dem Mac ein
//! Rechtsklick, darum dort ⌘), ohne Taste bleibt es Drag & Drop. Im leeren Bereich unter den Titeln geht es ohne Taste. Gemerkt wird nur die Zeile, an der es begann, und die unter dem Zeiger:
//! markiert ist alles dazwischen, auch was beim Scrollen gerade nicht zu sehen ist.

use eframe::egui::{self, Rect, pos2, vec2};

use crate::theme;

/// So nah am Rand (Punkte) scrollt die Liste schon, damit es auch ohne Fensterrand darunter geht.
const EDGE: f32 = 14.0;

#[derive(Clone, Copy, Debug)]
pub struct Band {
    /// Zeile (Stelle in der angezeigten Liste), an der das Ziehen begann, und die unter dem Zeiger.
    pub anchor: usize,
    pub current: usize,
    /// Wo in der Anfangszeile gedrückt wurde (Abstand von ihrer Oberkante) und waagerecht.
    offset: f32,
    x: f32,
}

impl Band {
    /// Ziehen beginnt auf Zeile `row` mit der Fläche `rect`.
    pub fn begin(ctx: &egui::Context, row: usize, rect: Rect) -> Self {
        let press = ctx.input(|i| i.pointer.press_origin()).unwrap_or(rect.left_top());
        Self { anchor: row, current: row, offset: (press.y - rect.top()).clamp(0.0, rect.height()), x: press.x }
    }

    /// Laufender Rahmen dieser Liste; nach dem Loslassen keiner mehr.
    pub fn load(ctx: &egui::Context, id: egui::Id) -> Option<Self> {
        let band = ctx.data(|d| d.get_temp::<Self>(id))?;
        if ctx.input(|i| i.pointer.primary_down()) {
            Some(band)
        } else {
            ctx.data_mut(|d| d.remove::<Self>(id));
            None
        }
    }

    /// Wendet den Rahmen auf eine Auswahl an. Beginnt er im leeren Bereich unter den Titeln (Zeile `n` = hinter
    /// der letzten) und ist der Zeiger noch dort, ist nichts markiert.
    pub fn apply<T: Clone + Eq + std::hash::Hash>(&self, sel: &mut crate::selection::Selection<T>, rows: &[T]) {
        let n = rows.len();
        if self.anchor >= n && self.current >= n {
            sel.clear();
        } else {
            sel.select_range(rows, self.anchor, self.current);
        }
    }

    pub fn store(self, ctx: &egui::Context, id: egui::Id) {
        ctx.data_mut(|d| d.insert_temp(id, self));
    }

    /// Höhe des Zeigers, in den sichtbaren Bereich `clip` geholt: darüber hinaus gilt die Randzeile.
    pub fn pointer_y(ctx: &egui::Context, clip: Rect) -> Option<f32> {
        let y = ctx.pointer_latest_pos()?.y;
        if !clip.is_positive() || clip.height() < 4.0 {
            return Some(y);
        }
        Some(y.clamp(clip.top() + 1.0, clip.bottom() - 1.0))
    }

    /// Scrollt die umgebende Liste, solange der Zeiger am Rand oder darüber hinaus ist. Innerhalb des
    /// Inhalts einer `ScrollArea` aufrufen.
    pub fn autoscroll(ui: &egui::Ui, clip: Rect) {
        let Some(p) = ui.ctx().pointer_latest_pos() else { return };
        let dist = if p.y > clip.bottom() - EDGE {
            p.y - (clip.bottom() - EDGE)
        } else if p.y < clip.top() + EDGE {
            p.y - (clip.top() + EDGE)
        } else {
            return;
        };
        let dt = ui.input(|i| i.stable_dt).min(0.05);
        let speed = (dist.abs() * 14.0).clamp(120.0, 3000.0) * dist.signum();
        ui.scroll_with_delta_animation(vec2(0.0, -speed * dt), egui::style::ScrollAnimation::none());
        ui.ctx().request_repaint();
    }

    /// Zeichnet den Rahmen von der Anfangsstelle zum Zeiger. `anchor_rect` = Fläche der Anfangszeile, falls
    /// sichtbar; sonst beginnt er am Rand, hinter dem sie liegt (`anchor_above`).
    pub fn paint(&self, ui: &egui::Ui, clip: Rect, anchor_rect: Option<Rect>, anchor_above: bool) {
        let Some(p) = ui.ctx().pointer_latest_pos() else { return };
        let y0 = match anchor_rect {
            Some(r) => r.top() + self.offset,
            None if anchor_above => clip.top() - 2.0,
            None => clip.bottom() + 2.0,
        };
        let rect = Rect::from_two_pos(pos2(self.x, y0), pos2(p.x.clamp(clip.left(), clip.right()), p.y));
        let painter = egui::Painter::new(ui.ctx().clone(), egui::LayerId::new(egui::Order::Foreground, egui::Id::new("fw-band")), clip);
        let c = theme::select_accent();
        painter.rect_filled(rect, 2.0, c.gamma_multiply(0.10));
        painter.rect_stroke(rect, 2.0, egui::Stroke::new(1.0, c.gamma_multiply(0.8)), egui::StrokeKind::Inside);
    }
}
