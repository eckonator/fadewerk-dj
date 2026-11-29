// SPDX-License-Identifier: GPL-3.0-or-later
//! Gespeicherte Playlists im Ordnerbrowser: virtueller Ordner „Playlists“ unter der Historie, darin Ordner
//! (beliebig tief) und Playlists. Klick zeigt die Titel in der normalen Titelliste; Titel lassen sich auf
//! eine Playlist im Baum oder in die geöffnete Titelliste ziehen, Ordner und Playlists im Baum verschieben.

use eframe::egui::{self, Button, Key, RichText, Sense, vec2};

use super::{Browser, BrowserAction, BrowserCtx, HistView, SavedLoad, column_item, folder_column};
use crate::fonts;
use crate::i18n::{tr, trf};
use crate::playlist::DragItem;
use crate::saved_lists::{MERKLISTE, Node, SavedList};
use crate::theme;

/// Symbole im Baum: „Playlists“ selbst, Ordner darin, eine Playlist.
pub const LISTS_ICON: &str = "📦";
const FOLDER_ICON: &str = "🗀";
const LIST_ICON: &str = "🎶";
/// Set (Titel für A und B).
const SET_ICON: &str = "🔀";

/// Merkliste.
const MARK_ICON: &str = "📌";
/// Intelligente Kiste.
pub const SMART_ICON: &str = "🔍";

pub(super) fn icon(l: &SavedList) -> &'static str {
    if l.id == MERKLISTE {
        MARK_ICON
    } else if l.smart.is_some() {
        SMART_ICON
    } else if l.set {
        SET_ICON
    } else {
        LIST_ICON
    }
}

/// Name einer Playlist, ohne Namen ein Platzhalter.
pub fn list_label(l: &SavedList) -> String {
    if l.id == MERKLISTE {
        return tr("Merkliste").to_owned();
    }
    if l.name.trim().is_empty() { tr("Ohne Namen").to_owned() } else { l.name.trim().to_owned() }
}

fn folder_label(name: &str) -> String {
    if name.trim().is_empty() { tr("Ohne Namen").to_owned() } else { name.trim().to_owned() }
}

/// Wird ein Ordner oder eine Playlist im Baum gezogen (Kennung).
#[derive(Clone)]
struct NodeDrag(String);

/// Rechtsklick-Menü eines Eintrags.
enum NodeMenu {
    NewList,
    NewFolder,
    Load(SavedLoad),
    Rename,
    Delete,
    /// Merkliste leeren.
    Clear,
    Export(crate::history::ExportFormat),
    ExportFiles,
    /// Kisten in diesen Ordner importieren.
    Import,
    /// Intelligente Kiste: gefundene Titel als feste Kiste speichern.
    Freeze,
}

/// Was mit den gefundenen Titeln einer intelligenten Kiste geschehen soll, sobald Suche und Tags fertig sind.
#[derive(Clone, Copy, Debug)]
pub enum SmartOp {
    Load(SavedLoad),
    Freeze,
}

/// So lange wird höchstens auf fehlende Tags gewartet, dann zählt, was da ist.
const SMART_WAIT_SECS: f64 = 20.0;

fn smart_menu(ui: &mut egui::Ui) -> Option<NodeMenu> {
    let mut pick = None;
    for list in [0usize, 1] {
        if ui.button(trf("An Playlist {} anhängen", &[&theme::deck_letter(list)])).clicked() {
            pick = Some(NodeMenu::Load(SavedLoad::Append(list)));
        }
    }
    let hint = tr("Abwechselnd ein Titel nach A, der nächste nach B. Passt zum Auto-Fade.");
    if ui.button(tr("Auf Playlist A und B verteilen")).on_hover_text(hint).clicked() {
        pick = Some(NodeMenu::Load(SavedLoad::Distribute { replace: false }));
    }
    ui.separator();
    if ui.button(tr("Als feste Kiste speichern")).on_hover_text(tr("Legt eine normale Kiste mit den Titeln an, die jetzt gefunden werden (etwa zum Exportieren oder Umsortieren)")).clicked() {
        pick = Some(NodeMenu::Freeze);
    }
    ui.separator();
    if ui.button(tr("Umbenennen …")).clicked() {
        pick = Some(NodeMenu::Rename);
    }
    ui.separator();
    if ui.button(RichText::new(tr("Kiste löschen …")).color(theme::cue())).clicked() {
        pick = Some(NodeMenu::Delete);
    }
    if pick.is_some() {
        ui.close();
    }
    pick
}

/// Erklärung zum Import (Menüs und Hinweisseite).
const IMPORT_HINT: &str = "FadeWerk-DJ-Kisten (.json), Historie-Dateien oder Playlists anderer Programme (.m3u, .m3u8). Fehlende Titel werden in deinen Musikordnern gesucht.";

impl Browser {
    /// Klick und Menü auf „Playlists“ (Baum und Spalten). `true`, wenn geöffnet.
    pub(super) fn saved_root_input(&mut self, resp: egui::Response, _ctx: &BrowserCtx<'_>, out: &mut Vec<BrowserAction>) -> bool {
        let open = resp.clicked() || resp.secondary_clicked();
        // Gezogener Eintrag auf „Playlists“ = auf die oberste Ebene
        self.node_drop_target(&resp, None, None, out);
        resp.on_hover_text(tr("Eigene Plattenkisten: Titel für einen Abend, in Ordnern sortiert")).context_menu(|ui| {
            if ui.button(tr("Neue Kiste")).clicked() {
                out.push(BrowserAction::SavedNewList(None));
                ui.close();
            }
            if ui.button(tr("Neuer Ordner")).clicked() {
                out.push(BrowserAction::SavedNewFolder(None));
                ui.close();
            }
            ui.separator();
            if ui.add_enabled(!_ctx.crate_busy, Button::new(tr("Kisten importieren …"))).on_hover_text(tr(IMPORT_HINT)).clicked() {
                out.push(BrowserAction::SavedImport(None));
                ui.close();
            }
        });
        if open {
            self.hist = Some(HistView::SavedRoot);
            self.picked.clear();
        }
        open
    }

    /// „Playlists“ im Ordnerbaum, unter der Historie.
    pub(super) fn saved_tree(&mut self, ui: &mut egui::Ui, ctx: &BrowserCtx<'_>, out: &mut Vec<BrowserAction>) {
        self.forget_saved_drag(ui.ctx());
        let id = ui.id().with("saved-root");
        let mut state = egui::collapsing_header::CollapsingState::load_with_default_open(ui.ctx(), id, false);
        // Von außen geöffnet: „Playlists“ und alle Ordner bis dorthin aufklappen
        let expand: Vec<String> = match self.saved_expand.take() {
            Some(target) => {
                state.set_open(true);
                let mut chain = ctx.saved.ancestors(&target);
                chain.push(target);
                chain
            }
            None => Vec::new(),
        };
        let mut root_resp = None;
        let selected = self.hist == Some(HistView::SavedRoot);
        let open = state.is_open();
        let mut spring_open = false;
        state
            .show_header(ui, |ui| {
                let resp = super::tree_button_drag(ui, &format!("{LISTS_ICON} {}", tr("Plattenkisten")), selected, false);
                spring_open = !open && spring(&resp);
                root_resp = Some(resp);
            })
            .body(|ui| {
                // Merkliste immer zuoberst
                if let Some(l) = ctx.saved.list(MERKLISTE) {
                    let selected = self.hist.as_ref() == Some(&HistView::SavedList(MERKLISTE.to_owned()));
                    ui.horizontal(|ui| {
                        ui.add_space(ui.spacing().indent);
                        let resp = super::tree_button_drag(ui, &format!("{} {}", icon(l), list_label(l)), selected, true);
                        self.node_input(resp, ctx, &Node::List { id: MERKLISTE.to_owned() }, None, out);
                    });
                }
                self.saved_nodes(ui, ctx, ctx.saved.tree(), None, &expand, out);
            });
        if spring_open {
            open_collapsing(ui.ctx(), id);
        }
        if let Some(resp) = root_resp
            && self.saved_root_input(resp, ctx, out)
        {
            let mut st = egui::collapsing_header::CollapsingState::load_with_default_open(ui.ctx(), id, false);
            st.set_open(true);
            st.store(ui.ctx());
        }
    }

    fn saved_nodes(&mut self, ui: &mut egui::Ui, ctx: &BrowserCtx<'_>, nodes: &[Node], parent: Option<&str>, expand: &[String], out: &mut Vec<BrowserAction>) {
        for node in nodes {
            match node {
                Node::Folder { id, name, children } => {
                    let key = ui.id().with(("saved", id.as_str()));
                    let mut state = egui::collapsing_header::CollapsingState::load_with_default_open(ui.ctx(), key, false);
                    if expand.contains(id) {
                        state.set_open(true);
                    }
                    let selected = self.hist.as_ref() == Some(&HistView::SavedFolder(id.clone()));
                    let open = state.is_open();
                    let mut spring_open = false;
                    state
                        .show_header(ui, |ui| {
                            if !self.rename_field(ui, id, out) {
                                let resp = super::tree_button_drag(ui, &format!("{FOLDER_ICON} {}", folder_label(name)), selected, true);
                                spring_open = !open && spring(&resp);
                                self.node_input(resp, ctx, node, parent, out);
                            }
                        })
                        .body(|ui| {
                            if children.is_empty() {
                                ui.label(RichText::new(tr("leer")).font(fonts::list(12.0)).color(theme::faint()));
                            }
                            self.saved_nodes(ui, ctx, children, Some(id), expand, out);
                        });
                    if spring_open {
                        open_collapsing(ui.ctx(), key);
                    }
                }
                Node::List { id } => {
                    let Some(list) = ctx.saved.list(id) else { continue };
                    if self.rename_field(ui, id, out) {
                        continue;
                    }
                    let selected = self.hist.as_ref() == Some(&HistView::SavedList(id.clone())) || self.smart_open.as_ref().is_some_and(|s| s.0 == *id);
                    // Wie die Kinder eines aufgeklappten Ordners eingerückt
                    ui.horizontal(|ui| {
                        ui.add_space(ui.spacing().indent);
                        let resp = super::tree_button_drag(ui, &format!("{} {}", icon(list), list_label(list)), selected, true);
                        self.node_input(resp, ctx, node, parent, out);
                    });
                }
            }
        }
    }

    /// Spaltenansicht: eine Spalte für die oberste Ebene, dann je gewählten Ordner eine weitere.
    pub(super) fn saved_columns(&mut self, ui: &mut egui::Ui, ctx: &BrowserCtx<'_>, w: f32, h: f32, out: &mut Vec<BrowserAction>) -> Option<egui::Rect> {
        self.forget_saved_drag(ui.ctx());
        self.saved_expand = None;
        let chain: Vec<String> = match &self.hist {
            Some(HistView::SavedFolder(id)) => {
                let mut c = ctx.saved.ancestors(id);
                c.push(id.clone());
                c
            }
            Some(HistView::SavedList(id)) => ctx.saved.ancestors(id),
            _ => Vec::new(),
        };
        let levels: Vec<Option<&str>> = std::iter::once(None).chain(chain.iter().map(|c| Some(c.as_str()))).collect();
        let mut last = None;
        for (k, folder) in levels.iter().enumerate() {
            let nodes = ctx.saved.children(*folder);
            let next = chain.get(k);
            last = Some(folder_column(ui, ("col-saved", *folder), w, h, |ui| {
                if folder.is_none()
                    && let Some(l) = ctx.saved.list(MERKLISTE)
                {
                    let selected = self.hist.as_ref() == Some(&HistView::SavedList(MERKLISTE.to_owned()));
                    let resp = column_item(ui, &format!("{} {}", icon(l), list_label(l)), selected, false, false).interact(Sense::drag());
                    self.node_input(resp, ctx, &Node::List { id: MERKLISTE.to_owned() }, None, out);
                } else if nodes.is_empty() {
                    ui.label(RichText::new(tr("leer")).font(fonts::list(12.0)).color(theme::faint()));
                }
                for node in nodes {
                    if self.rename_field(ui, node.id(), out) {
                        continue;
                    }
                    let (label, folder_node) = match node {
                        Node::Folder { name, .. } => (format!("{FOLDER_ICON} {}", folder_label(name)), true),
                        Node::List { id } => match ctx.saved.list(id) {
                            Some(l) => (format!("{} {}", icon(l), list_label(l)), false),
                            None => continue,
                        },
                    };
                    let selected = match &self.hist {
                        Some(HistView::SavedFolder(id) | HistView::SavedList(id)) => id == node.id(),
                        _ => self.smart_open.as_ref().is_some_and(|s| s.0 == node.id()),
                    };
                    let open = next.is_some_and(|n| n == node.id());
                    let resp = column_item(ui, &label, selected, open, folder_node).interact(Sense::drag());
                    if folder_node && !open && spring(&resp) {
                        self.hist = Some(HistView::SavedFolder(node.id().to_owned()));
                    }
                    self.node_input(resp, ctx, node, *folder, out);
                }
            }));
        }
        last
    }

    /// Klick, Doppelklick, Menü, Ziehen und Ablegen auf einem Ordner oder einer Playlist.
    fn node_input(&mut self, resp: egui::Response, ctx: &BrowserCtx<'_>, node: &Node, parent: Option<&str>, out: &mut Vec<BrowserAction>) {
        let id = node.id().to_owned();
        let is_folder = matches!(node, Node::Folder { .. });
        let smart = ctx.saved.list(&id).and_then(|l| l.smart.clone().map(|s| (list_label(l), s)));
        let view = if is_folder { HistView::SavedFolder(id.clone()) } else { HistView::SavedList(id.clone()) };
        if let Some((name, s)) = &smart {
            if (resp.clicked() || resp.secondary_clicked()) && !self.smart_open.as_ref().is_some_and(|o| o.0 == id) {
                self.open_smart(&id, name, s.clone());
            }
        } else if resp.clicked() || (resp.secondary_clicked() && self.hist.as_ref() != Some(&view)) {
            if self.hist.as_ref() != Some(&view) {
                self.picked.clear();
                self.exists.clear();
            }
            self.hist = Some(view);
        }
        let mark = id == MERKLISTE;
        if resp.double_clicked() && !mark {
            self.start_rename(ctx, &id);
        }
        // Ordner wandern nur im Baum; Playlists lassen sich auch auf Playlist A/B und die Player ziehen
        if resp.drag_started() {
            if is_folder {
                resp.dnd_set_drag_payload(NodeDrag(id.clone()));
            } else {
                resp.dnd_set_drag_payload(DragItem::Saved(id.clone()));
            }
        }
        if is_folder {
            // Eintrag auf einen Ordner gezogen: hinein
            self.node_drop_target(&resp, Some(&id), None, out);
        } else {
            // Eintrag auf eine Playlist gezogen: davor; Titel darauf: hinein. Die Merkliste steht fest oben
            if !mark {
                self.node_drop_target(&resp, parent, Some(&id), out);
            }
            if smart.is_none() {
                self.track_drop_target(&resp, &id, out);
            }
        }
        let tip = match node {
            Node::List { id } if mark => ctx.saved.list(id).map(|l| trf("{} Titel · Taste M legt den vorgehörten oder die markierten Titel hierher", &[&l.entries.len()])).unwrap_or_default(),
            Node::List { .. } if smart.is_some() => tr("Intelligente Kiste: Klick zeigt die Titel, die jetzt zu Ordnern und Filtern passen").to_owned(),
            Node::List { id } => ctx.saved.list(id).map(|l| trf("{} Titel", &[&l.entries.len()])).unwrap_or_default(),
            Node::Folder { id, .. } => trf("{} Kisten", &[&ctx.saved.lists_in(id).len()]),
        };
        let set = !is_folder && ctx.saved.list(&id).is_some_and(|l| l.set);
        let mut pick = None;
        resp.on_hover_text(tip).context_menu(|ui| {
            pick = if smart.is_some() { smart_menu(ui) } else { node_menu(ui, is_folder, set, mark, ctx.crate_busy) };
        });
        let Some(m) = pick else { return };
        match m {
            NodeMenu::NewList => out.push(BrowserAction::SavedNewList(Some(id))),
            NodeMenu::NewFolder => out.push(BrowserAction::SavedNewFolder(Some(id))),
            NodeMenu::Rename => self.start_rename(ctx, &id),
            NodeMenu::Delete => out.push(BrowserAction::SavedDelete(id)),
            NodeMenu::Load(how) if smart.is_some() => {
                if let Some((name, s)) = smart {
                    self.open_smart(&id, &name, s);
                    self.smart_op = Some((SmartOp::Load(how), f64::NAN));
                }
            }
            NodeMenu::Freeze => {
                if let Some((name, s)) = smart {
                    self.open_smart(&id, &name, s);
                    self.smart_op = Some((SmartOp::Freeze, f64::NAN));
                }
            }
            NodeMenu::Load(how) => out.push(BrowserAction::SavedLoad { id, how }),
            NodeMenu::Clear => out.push(BrowserAction::SavedClear(id)),
            NodeMenu::Export(format) => out.push(BrowserAction::SavedExport { id, format }),
            NodeMenu::ExportFiles => out.push(BrowserAction::SavedExportFiles(id)),
            NodeMenu::Import => out.push(BrowserAction::SavedImport(Some(id))),
        }
    }

    fn start_rename(&mut self, ctx: &BrowserCtx<'_>, id: &str) {
        let name = ctx.saved.name(id).unwrap_or_default().to_owned();
        self.saved_renaming = Some((id.to_owned(), name, true));
    }

    /// Eingabefeld zum Umbenennen, falls `id` gerade umbenannt wird. Enter oder Klick daneben übernimmt,
    /// Esc bricht ab. `true`, wenn das Feld statt des Eintrags gezeigt wurde.
    fn rename_field(&mut self, ui: &mut egui::Ui, id: &str, out: &mut Vec<BrowserAction>) -> bool {
        let Some((rid, text, focus)) = self.saved_renaming.as_mut() else { return false };
        if rid != id {
            return false;
        }
        let r = ui.add(egui::TextEdit::singleline(text).hint_text(tr("Name, z. B. Hochzeit Müller")).desired_width((ui.available_width() - 8.0).max(80.0)));
        if std::mem::take(focus) {
            r.request_focus();
            // Ganzen Namen markieren, damit Tippen ihn ersetzt
            if let Some(mut st) = egui::TextEdit::load_state(ui.ctx(), r.id) {
                let n = text.chars().count();
                st.cursor.set_char_range(Some(egui::text::CCursorRange::two(egui::text::CCursor::new(0), egui::text::CCursor::new(n))));
                st.store(ui.ctx(), r.id);
            }
        }
        if ui.input(|i| i.key_pressed(Key::Escape)) {
            self.saved_renaming = None;
        } else if r.lost_focus() {
            out.push(BrowserAction::SavedRename { id: id.to_owned(), name: text.trim().to_owned() });
            self.saved_renaming = None;
        }
        true
    }

    /// Ablegen eines gezogenen Ordners/einer Playlist auf diesem Eintrag: in `folder` vor `before`.
    fn node_drop_target(&mut self, resp: &egui::Response, folder: Option<&str>, before: Option<&str>, out: &mut Vec<BrowserAction>) {
        let dragged = egui::DragAndDrop::payload::<NodeDrag>(&resp.ctx).map(|d| d.0.clone()).or_else(|| match egui::DragAndDrop::payload::<DragItem>(&resp.ctx).as_deref() {
            Some(DragItem::Saved(id)) => Some(id.clone()),
            _ => None,
        });
        let Some(dragged) = dragged else { return };
        if dragged == resp_id_hint(folder, before) || !resp.contains_pointer() {
            return;
        }
        let p = resp.ctx.layer_painter(resp.layer_id);
        let stroke = egui::Stroke::new(2.0, theme::select_accent());
        if before.is_some() {
            // Linie über dem Eintrag: hierhin kommt er
            p.hline(resp.rect.x_range(), resp.rect.top() - 1.0, stroke);
        } else {
            p.rect_stroke(resp.rect, 4.0, stroke, egui::StrokeKind::Inside);
        }
        if resp.ctx.input(|i| i.pointer.any_released()) {
            egui::DragAndDrop::clear_payload(&resp.ctx);
            out.push(BrowserAction::SavedMove { id: dragged, folder: folder.map(str::to_owned), before: before.map(str::to_owned) });
        }
    }

    /// Titel auf eine Playlist im Baum gezogen: ans Ende anhängen.
    fn track_drop_target(&mut self, resp: &egui::Response, id: &str, out: &mut Vec<BrowserAction>) {
        // Eine gezogene Playlist auf einer anderen wird verschoben, nicht hineinkopiert
        let tracks = egui::DragAndDrop::payload::<DragItem>(&resp.ctx).is_some_and(|d| !matches!(*d, DragItem::Saved(_)));
        if !tracks || !resp.contains_pointer() {
            return;
        }
        let c = theme::select_accent();
        let p = resp.ctx.layer_painter(resp.layer_id);
        p.rect_filled(resp.rect, 4.0, c.gamma_multiply(0.18));
        p.rect_stroke(resp.rect, 4.0, egui::Stroke::new(2.0, c), egui::StrokeKind::Inside);
        if resp.ctx.input(|i| i.pointer.any_released())
            && let Some(item) = egui::DragAndDrop::take_payload::<DragItem>(&resp.ctx)
        {
            self.saved_dropped(id, (*item).clone(), None, out);
        }
    }

    /// Titelliste einer gespeicherten Playlist als Ablage: leuchtet beim Ziehen, nimmt Titel ans Ende auf.
    pub(super) fn saved_drop_zone(&mut self, ui: &egui::Ui, rect: egui::Rect, id: &str, paint: bool, out: &mut Vec<BrowserAction>) {
        let ctx = ui.ctx();
        if !egui::DragAndDrop::has_payload_of_type::<DragItem>(ctx) || !ctx.pointer_latest_pos().is_some_and(|p| rect.contains(p)) {
            return;
        }
        // Aus derselben Playlist ohne Ziel-Zeile: nichts zu tun, nicht aufleuchten
        let own = self.saved_drag.as_ref().is_some_and(|(d, _)| d == id);
        if paint && !own {
            let c = theme::select_accent();
            ui.painter().rect_stroke(rect.shrink(1.0), 6.0, egui::Stroke::new(2.0, c), egui::StrokeKind::Inside);
        }
        if ctx.input(|i| i.pointer.any_released())
            && let Some(item) = egui::DragAndDrop::take_payload::<DragItem>(ctx)
            && !own
        {
            self.saved_dropped(id, (*item).clone(), None, out);
        }
    }

    /// Titel in einer gespeicherten Playlist abgelegt: aus derselben Playlist = umsortieren, sonst aufnehmen.
    pub(super) fn saved_dropped(&mut self, id: &str, item: DragItem, at: Option<usize>, out: &mut Vec<BrowserAction>) {
        if let (Some((from, slots)), DragItem::Files(_)) = (self.saved_drag.take(), &item)
            && from == id
        {
            out.push(BrowserAction::SavedReorder { id: id.to_owned(), slots, before: at.unwrap_or(usize::MAX) });
            return;
        }
        out.push(BrowserAction::SavedDrop { id: id.to_owned(), item, at });
    }

    /// Nach dem Loslassen gilt kein Ziehen mehr als aus einer Playlist kommend.
    fn forget_saved_drag(&mut self, ctx: &egui::Context) {
        if self.saved_drag.is_some() && !egui::DragAndDrop::has_payload_of_type::<DragItem>(ctx) {
            self.saved_drag = None;
        }
    }

    /// Hinweis, solange „Playlists“ oder ein Ordner darin gewählt ist.
    pub(super) fn saved_intro(&mut self, ui: &mut egui::Ui, ctx: &BrowserCtx<'_>, out: &mut Vec<BrowserAction>) {
        let folder = match &self.hist {
            Some(HistView::SavedFolder(id)) if ctx.saved.folder(id).is_some() => Some(id.clone()),
            Some(HistView::SavedFolder(_) | HistView::SavedList(_)) => {
                // Gelöscht: zurück auf „Playlists“
                self.hist = Some(HistView::SavedRoot);
                None
            }
            _ => None,
        };
        let title = match &folder {
            Some(id) => folder_label(ctx.saved.name(id).unwrap_or_default()),
            None => tr("Plattenkisten").to_owned(),
        };
        ui.label(RichText::new(title).font(fonts::bold(17.0)));
        ui.add_space(10.0);
        let empty = ctx.saved.children(folder.as_deref()).is_empty();
        let text = if folder.is_none() && empty {
            tr("Plattenkisten zum Vorbereiten, wie die Kiste Platten für einen Abend: anlegen, Titel aus der Titelliste oder aus Playlist A/B hineinziehen, später auf Playlist A und B verteilen.")
        } else if empty {
            tr("Dieser Ordner ist leer.")
        } else {
            tr("Links eine Kiste wählen.")
        };
        ui.label(RichText::new(text).color(theme::dim()));
        ui.add_space(6.0);
        ui.label(
            RichText::new(tr("Ordner und Kisten lassen sich im Baum verschieben. Rechtsklick: umbenennen, löschen, auf A und B verteilen."))
                .size(12.0)
                .color(theme::faint()),
        );
        ui.add_space(10.0);
        ui.horizontal(|ui| {
            ui.spacing_mut().interact_size.y = theme::CTRL_H;
            if ui.add(Button::new(tr("Neue Kiste")).min_size(vec2(0.0, theme::CTRL_H))).clicked() {
                out.push(BrowserAction::SavedNewList(folder.clone()));
            }
            let label = if folder.is_some() { tr("Neuer Unterordner") } else { tr("Neuer Ordner") };
            if ui.add(Button::new(label).min_size(vec2(0.0, theme::CTRL_H))).clicked() {
                out.push(BrowserAction::SavedNewFolder(folder.clone()));
            }
            let b = Button::new(tr("Importieren …")).min_size(vec2(0.0, theme::CTRL_H));
            if ui.add_enabled(!ctx.crate_busy, b).on_hover_text(tr(IMPORT_HINT)).clicked() {
                out.push(BrowserAction::SavedImport(folder.clone()));
            }
            if ctx.crate_busy {
                ui.add(egui::Spinner::new().size(14.0));
            }
        });
    }

    /// Öffnet die Ansicht einer intelligenten Kiste: ihre Ordner, Filter und Sortierung. Die bisherigen Filter
    /// kommen zurück, sobald der Nutzer die Ansicht verlässt.
    pub fn open_smart(&mut self, id: &str, name: &str, smart: crate::saved_lists::Smart) {
        if self.smart_open.is_none() {
            self.smart_prev = Some((self.adv.clone(), self.sort));
        }
        self.smart_op = None;
        self.hist = None;
        self.selected = smart.folders.clone();
        if let Some(f) = smart.folders.first() {
            self.note_root(&f.clone());
        }
        self.rescan();
        self.adv = smart.search.clone();
        self.filter = smart.filter.clone();
        self.set_sort(smart.sort.as_ref());
        self.smart_open = Some((id.to_owned(), name.to_owned(), smart));
        self.saved_expand = Some(id.to_owned());
    }

    /// Nach [`Self::open_smart`]: die gefundenen Titel gehen raus, sobald Suche und Tags fertig sind.
    pub fn queue_smart(&mut self, op: SmartOp) {
        self.smart_op = Some((op, f64::NAN));
    }

    /// Hat der Nutzer die Ansicht der intelligenten Kiste verlassen, kommen Filter und Sortierung von davor zurück.
    pub(super) fn leave_smart_if_gone(&mut self) {
        let Some((_, _, s)) = &self.smart_open else { return };
        if self.hist.is_none() && self.selected == s.folders {
            return;
        }
        self.smart_open = None;
        self.smart_op = None;
        if let Some((adv, sort)) = self.smart_prev.take() {
            self.adv = adv;
            self.sort = sort;
        }
    }

    /// Jetzige Ansicht als Gespeichertes einer intelligenten Kiste.
    fn current_smart(&self) -> crate::saved_lists::Smart {
        crate::saved_lists::Smart {
            folders: self.selected.clone(),
            search: self.adv.clone(),
            filter: self.filter.trim().to_owned(),
            sort: self.sort.map(|(c, d)| (c.key().to_owned(), d)),
        }
    }

    /// Zeile über der Titelliste: in einer intelligenten Kiste ihr Name und „Änderungen übernehmen“, sonst bei
    /// aktiver Suche „Als intelligente Kiste speichern“.
    pub(super) fn smart_bar(&mut self, ui: &mut egui::Ui, searching: bool, out: &mut Vec<BrowserAction>) {
        let now = self.current_smart();
        if let Some((id, _, stored)) = &self.smart_open {
            if *stored == now {
                return;
            }
            let (id, stored) = (id.clone(), stored.clone());
            ui.horizontal(|ui| {
                ui.label(RichText::new(tr("Ordner, Filter oder Sortierung geändert.")).size(12.0).color(theme::yellow()));
                if ui.small_button(tr("In die Kiste übernehmen")).clicked() {
                    out.push(BrowserAction::SmartUpdate { id: id.clone(), smart: Box::new(now.clone()) });
                    if let Some(o) = self.smart_open.as_mut() {
                        o.2 = now.clone();
                    }
                }
                if ui.small_button(tr("Verwerfen")).clicked() {
                    self.adv = stored.search.clone();
                    self.filter = stored.filter.clone();
                    self.set_sort(stored.sort.as_ref());
                }
            });
            return;
        }
        if !searching || self.selected.is_empty() {
            return;
        }
        ui.horizontal(|ui| {
            let tip = tr("Merkt sich Ordner, Filter und Sortierung unter „Plattenkisten“. Beim Öffnen zeigt sie, was dann dazu passt – neue Titel kommen von selbst dazu.");
            if ui.small_button(format!("{SMART_ICON} {}", tr("Als intelligente Kiste speichern"))).on_hover_text(tip).clicked() {
                let name = smart_name(&now);
                out.push(BrowserAction::SmartSave(Box::new(now), name));
            }
        });
    }

    /// Liefert die gefundenen Titel einer intelligenten Kiste aus, sobald die Suche durch ist und alle Tags gelesen
    /// sind (Filter und Sortierung brauchen sie), höchstens [`SMART_WAIT_SECS`] gewartet.
    pub(super) fn smart_ready(&mut self, ctx: &BrowserCtx<'_>, paths: &[std::path::PathBuf], now: f64, out: &mut Vec<BrowserAction>) {
        let Some((op, started)) = self.smart_op else { return };
        let Some((_, name, _)) = &self.smart_open else {
            self.smart_op = None;
            return;
        };
        if started.is_nan() {
            self.smart_op = Some((op, now));
            return;
        }
        let tags = self.tracks.iter().all(|p| ctx.metas.contains_key(p));
        let fresh = self.list_cache.as_ref().is_some_and(|c| c.data_gen == ctx.data_gen);
        if self.scanning || (!(tags && fresh) && now - started < SMART_WAIT_SECS) {
            return;
        }
        let (name, paths) = (name.clone(), paths.to_vec());
        self.smart_op = None;
        out.push(match op {
            SmartOp::Load(how) => BrowserAction::SmartLoad { name, paths, how },
            SmartOp::Freeze => BrowserAction::SmartFreeze { name, paths },
        });
    }

    /// Notiz einer Kiste über ihrer Titelliste: ohne Notiz ein schmaler Hinweis zum Anlegen, sonst der Text;
    /// ein Klick bearbeitet ihn. Wegklicken übernimmt, Esc verwirft.
    pub(super) fn note_area(&mut self, ui: &mut egui::Ui, id: &str, note: &str, out: &mut Vec<BrowserAction>) {
        if let Some((nid, text, focus)) = self.note_edit.as_mut().filter(|n| n.0 == id) {
            let r = ui.add(
                egui::TextEdit::multiline(text)
                    .hint_text(tr("Anlass, Ablauf, Wünsche … (z. B. „Eröffnungstanz 21 Uhr, danach Schlager“)"))
                    .desired_rows(3)
                    .desired_width(f32::INFINITY),
            );
            if std::mem::take(focus) {
                r.request_focus();
            }
            if ui.input(|i| i.key_pressed(Key::Escape)) {
                self.note_edit = None;
            } else if r.lost_focus() {
                out.push(BrowserAction::SavedNote { id: nid.clone(), note: text.trim_end().to_owned() });
                self.note_edit = None;
            }
            return;
        }
        let resp = if note.trim().is_empty() {
            ui.add(Button::new(RichText::new(tr("+ Notiz")).size(12.0).color(theme::faint())).frame(false)).on_hover_text(tr("Notiz zu dieser Kiste: Anlass, Ablauf, Wünsche"))
        } else {
            let frame = egui::Frame::new().fill(theme::select_accent().gamma_multiply(0.07)).stroke(egui::Stroke::new(1.0, theme::select_accent().gamma_multiply(0.35))).corner_radius(4.0).inner_margin(egui::Margin::symmetric(8, 5));
            frame
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.add(egui::Label::new(RichText::new(note.trim()).size(12.5).color(theme::dim())).wrap());
                })
                .response
                .interact(Sense::click())
                .on_hover_cursor(egui::CursorIcon::Text)
                .on_hover_text(tr("Klicken zum Bearbeiten"))
        };
        if resp.clicked() {
            self.note_edit = Some((id.to_owned(), note.to_owned(), true));
        }
    }

    /// Zeigt eine gespeicherte Playlist bzw. einen Ordner und klappt den Baum bis dorthin auf.
    /// Mit `rename` steht der Name gleich zum Überschreiben bereit (neu angelegt).
    pub fn open_saved(&mut self, id: &str, folder: bool, rename: Option<&str>) {
        let view = if folder { HistView::SavedFolder(id.to_owned()) } else { HistView::SavedList(id.to_owned()) };
        if self.hist.as_ref() != Some(&view) {
            self.picked.clear();
            self.exists.clear();
        }
        self.hist = Some(view);
        self.saved_expand = Some(id.to_owned());
        if let Some(name) = rename {
            self.saved_renaming = Some((id.to_owned(), name.to_owned(), true));
        }
    }
}

/// Kisten als Menüeinträge, Ordner als Untermenüs (Menü „Zu Plattenkiste hinzufügen“).
pub(super) fn crate_menu(ui: &mut egui::Ui, saved: &crate::saved_lists::SavedLists, nodes: &[Node], pick: &mut Option<Option<String>>) {
    for node in nodes {
        match node {
            Node::Folder { name, children, .. } => {
                ui.menu_button(format!("{FOLDER_ICON} {}", folder_label(name)), |ui| {
                    if children.is_empty() {
                        ui.label(RichText::new(tr("leer")).color(theme::faint()));
                    }
                    crate_menu(ui, saved, children, pick);
                });
            }
            Node::List { id } => {
                let Some(l) = saved.list(id).filter(|l| l.smart.is_none()) else { continue };
                if ui.button(format!("{} {}", icon(l), list_label(l))).clicked() {
                    *pick = Some(Some(id.clone()));
                }
            }
        }
    }
}

/// So lange muss man beim Ziehen über einem zugeklappten Ordner verweilen, bis er aufspringt (wie im Finder).
const SPRING_SECS: f64 = 0.6;

/// Aufspringende Ordner: Wird gerade etwas gezogen (Titel, Kiste, Ordner) und verweilt der Zeiger über `resp`,
/// leuchtet der Eintrag auf und liefert nach [`SPRING_SECS`] einmal `true`.
pub(super) fn spring(resp: &egui::Response) -> bool {
    let ctx = &resp.ctx;
    let key = resp.id.with("spring");
    if !dragging(ctx) || !resp.contains_pointer() {
        ctx.data_mut(|d| d.remove::<f64>(key));
        return false;
    }
    let now = ctx.input(|i| i.time);
    let since = ctx.data_mut(|d| *d.get_temp_mut_or_insert_with(key, || now));
    let t = ((now - since) / SPRING_SECS).min(1.0) as f32;
    // Füllt sich von links, bis der Ordner aufspringt
    let c = theme::select_accent();
    let p = ctx.layer_painter(resp.layer_id);
    let mut fill = resp.rect;
    fill.set_width(resp.rect.width() * t);
    p.rect_filled(fill, 4.0, c.gamma_multiply(0.18));
    p.rect_stroke(resp.rect, 4.0, egui::Stroke::new(1.5, c.gamma_multiply(0.8)), egui::StrokeKind::Inside);
    if t >= 1.0 {
        ctx.data_mut(|d| d.remove::<f64>(key));
        return true;
    }
    ctx.request_repaint_after(std::time::Duration::from_millis(30));
    false
}

/// Wird gerade ein Titel, eine Kiste oder ein Ordner gezogen?
pub(super) fn dragging(ctx: &egui::Context) -> bool {
    egui::DragAndDrop::has_payload_of_type::<DragItem>(ctx) || egui::DragAndDrop::has_payload_of_type::<NodeDrag>(ctx)
}

/// Klappt einen Eintrag im Baum auf (Kennung wie bei `CollapsingState::load_with_default_open`).
fn open_collapsing(ctx: &egui::Context, id: egui::Id) {
    let mut st = egui::collapsing_header::CollapsingState::load_with_default_open(ctx, id, false);
    st.set_open(true);
    st.store(ctx);
    ctx.request_repaint();
}

/// Vorschlag für den Namen einer neuen intelligenten Kiste aus ihren Filtern, etwa „Genre: Rock · Jahr: 1980–1989“.
fn smart_name(s: &crate::saved_lists::Smart) -> String {
    use crate::search::Field;
    let mut parts: Vec<String> = Field::ALL.into_iter().filter(|f| s.search.is_set(*f)).map(|f| format!("{}: {}", tr(f.name()), s.search.summary(f))).collect();
    if !s.filter.is_empty() {
        parts.insert(0, format!("„{}“", s.filter));
    }
    if parts.is_empty() { tr("Intelligente Kiste").to_owned() } else { parts.join(" · ") }
}

/// Kennung, die beim Ablegen auf sich selbst nichts bewirkt (Eintrag auf sich selbst gezogen).
fn resp_id_hint<'a>(folder: Option<&'a str>, before: Option<&'a str>) -> &'a str {
    before.or(folder).unwrap_or("")
}

fn node_menu(ui: &mut egui::Ui, folder: bool, set: bool, mark: bool, busy: bool) -> Option<NodeMenu> {
    let mut pick = None;
    let keep = tr("Ein gerade laufender Titel bleibt.");
    if folder {
        if ui.button(tr("Neue Kiste hier")).clicked() {
            pick = Some(NodeMenu::NewList);
        }
        if ui.button(tr("Neuer Unterordner")).clicked() {
            pick = Some(NodeMenu::NewFolder);
        }
        if ui.add_enabled(!busy, Button::new(tr("Kisten hierher importieren …"))).on_hover_text(tr(IMPORT_HINT)).clicked() {
            pick = Some(NodeMenu::Import);
        }
    } else if set {
        if ui.button(tr("Set laden (A und B)")).on_hover_text(tr(super::SET_LOAD_HINT)).clicked() {
            pick = Some(NodeMenu::Load(SavedLoad::Set { replace: true }));
        }
        if ui.button(tr("An Playlist A und B anhängen")).on_hover_text(tr("Jeder Titel kommt hinten an seine Seite")).clicked() {
            pick = Some(NodeMenu::Load(SavedLoad::Set { replace: false }));
        }
    } else {
        for list in [0usize, 1] {
            if ui.button(trf("An Playlist {} anhängen", &[&theme::deck_letter(list)])).clicked() {
                pick = Some(NodeMenu::Load(SavedLoad::Append(list)));
            }
        }
        let hint = tr("Abwechselnd ein Titel nach A, der nächste nach B. Passt zum Auto-Fade.");
        if ui.button(tr("Auf Playlist A und B verteilen")).on_hover_text(hint).clicked() {
            pick = Some(NodeMenu::Load(SavedLoad::Distribute { replace: false }));
        }
        ui.menu_button(tr("Ersetzen"), |ui| {
            for list in [0usize, 1] {
                if ui.button(trf("Playlist {} ersetzen", &[&theme::deck_letter(list)])).on_hover_text(keep).clicked() {
                    pick = Some(NodeMenu::Load(SavedLoad::Replace(list)));
                }
            }
            if ui.button(tr("A und B ersetzen (verteilt)")).on_hover_text(keep).clicked() {
                pick = Some(NodeMenu::Load(SavedLoad::Distribute { replace: true }));
            }
        });
    }
    if !folder {
        ui.menu_button(tr("Exportieren"), |ui| {
            use crate::history::ExportFormat;
            for (format, label, tip) in [
                (ExportFormat::M3u, "Als Playlist (M3U8) …", "Lässt sich in fast jedem Player öffnen"),
                (ExportFormat::Csv, "Als Tabelle (CSV) …", "Interpret, Titel, Album, Länge – etwa für Excel oder zum Ausdrucken"),
                (ExportFormat::Json, "Als FadeWerk-DJ-Kiste …", "Mit Fade-Bereichen, Notiz und Seiten, zum Sichern oder für einen anderen Rechner"),
            ] {
                if ui.button(tr(label)).on_hover_text(tr(tip)).clicked() {
                    pick = Some(NodeMenu::Export(format));
                }
            }
            ui.separator();
            let tip = tr("Kopiert die Titel in einen neuen Ordner (etwa auf einem USB-Stick), vorn nummeriert, dazu Playlist und Kisten-Datei. So lässt sich alles auf einem anderen Rechner wieder importieren.");
            if ui.add_enabled(!busy, Button::new(tr("Mit Musikdateien exportieren …"))).on_hover_text(tip).clicked() {
                pick = Some(NodeMenu::ExportFiles);
            }
        });
    }
    ui.separator();
    if mark {
        if ui.button(RichText::new(tr("Merkliste leeren")).color(theme::cue())).clicked() {
            pick = Some(NodeMenu::Clear);
        }
        if pick.is_some() {
            ui.close();
        }
        return pick;
    }
    if ui.button(tr("Umbenennen …")).clicked() {
        pick = Some(NodeMenu::Rename);
    }
    ui.separator();
    let label = if folder { tr("Ordner löschen …") } else { tr("Kiste löschen …") };
    if ui.button(RichText::new(label).color(theme::cue())).clicked() {
        pick = Some(NodeMenu::Delete);
    }
    if pick.is_some() {
        ui.close();
    }
    pick
}
