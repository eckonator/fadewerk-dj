// SPDX-License-Identifier: GPL-3.0-or-later
//! Gespeicherte Playlists: gezogene Titel aufnehmen.

use super::*;
use crate::browser::SavedLoad;
use crate::fadewerk::TrackFade;

impl FadeWerkDjApp {
    /// Titel auf eine gespeicherte Playlist gezogen (aus Titelliste, Historie oder Playlist A/B):
    /// als Einträge vor `at` einfügen (`None` = ans Ende).
    pub(super) fn drop_on_saved(&mut self, id: &str, item: DragItem, at: Option<usize>, now: f64) {
        if self.saved.is_smart(id) {
            self.notify(tr("Eine intelligente Kiste füllt sich selbst über ihre Filter"), now);
            return;
        }
        let entries: Vec<Entry> = match item {
            DragItem::Files(paths) => paths.into_iter().map(|p| self.saved_entry(p)).collect(),
            DragItem::Row { list, index } => self.entries_from_playlist(list, &[index]),
            DragItem::Rows { list, indices } => self.entries_from_playlist(list, &indices),
            // Andere gespeicherte Playlist hineingezogen: ihre Einträge (mit Fades) kommen dazu
            DragItem::Saved(src) if src != id => self.saved.list(&src).map(|l| l.entries.clone()).unwrap_or_default(),
            DragItem::Saved(_) => return,
        };
        if entries.is_empty() {
            return;
        }
        let n = self.saved.insert(id, at, entries);
        let name = self.saved.name(id).unwrap_or_default().to_owned();
        self.notify(trf("{} Titel in „{}“ aufgenommen", &[&n, &name]), now);
    }

    /// Einträge aus Playlist A/B samt Fade-Bereichen und Seite.
    pub(super) fn entries_from_playlist(&self, list: usize, indices: &[usize]) -> Vec<Entry> {
        indices
            .iter()
            .filter_map(|&i| {
                let p = self.playlists[list].entries.get(i)?.clone();
                let fade = self.playlists[list].fade(i);
                Some(Entry { fade: (!fade.is_empty()).then_some(fade), deck: Some(list as u8), ..self.saved_entry(p) })
            })
            .collect()
    }

    /// Vorhandene Titel einer gespeicherten Playlist mit Fade-Bereichen und Seite (bei Sets).
    pub(super) fn saved_items(&self, id: &str) -> Vec<(PathBuf, TrackFade, Option<usize>)> {
        let Some(l) = self.saved.list(id) else { return Vec::new() };
        l.entries
            .iter()
            .filter(|e| e.path.is_file())
            .map(|e| (e.path.clone(), e.fade.unwrap_or_default(), e.deck.map(usize::from).filter(|d| *d < 2)))
            .collect()
    }

    /// Lädt eine gespeicherte Playlist auf Playlist A/B: anhängen oder ersetzen, auf eine Seite, abwechselnd
    /// verteilt oder (Set) jeder Titel auf seine Seite. Ersetzen lässt einen laufenden Titel stehen; steht der
    /// Player, wird der erste neue Titel gleich bereitgelegt.
    pub(super) fn load_saved(&mut self, id: &str, how: SavedLoad, now: f64) {
        // Intelligente Kiste: erst die Ansicht öffnen, die Titel kommen, sobald Suche und Tags fertig sind
        if let Some(l) = self.saved.list(id)
            && let Some(s) = l.smart.clone()
        {
            let name = crate::browser::saved::list_label(l);
            self.browser.open_smart(id, &name, s);
            self.browser.queue_smart(crate::browser::saved::SmartOp::Load(how));
            return;
        }
        let items = self.saved_items(id);
        let name = self.saved.name(id).unwrap_or_default().to_owned();
        self.load_items(&name, items, how, now);
    }

    /// Titel (mit Fades und Seite) auf Playlist A/B bringen, siehe [`Self::load_saved`].
    pub(super) fn load_items(&mut self, name: &str, items: Vec<(PathBuf, TrackFade, Option<usize>)>, how: SavedLoad, now: f64) {
        if items.is_empty() {
            self.notify(trf("„{}“: keine der Dateien ist zu finden", &[&name]), now);
            return;
        }
        // Verteilen beginnt mit dem Player, der als Nächstes einblendet: spielt A, ist B dran
        let st = &self.ctl.shared.decks;
        let start = usize::from(st[0].is_playing() && !st[1].is_playing());
        let mut split: [Vec<(PathBuf, TrackFade)>; 2] = Default::default();
        let mut next = start;
        let mut alternate = || {
            next += 1;
            (next - 1) % 2
        };
        for (p, f, deck) in items {
            let d = match how {
                SavedLoad::Append(d) | SavedLoad::Replace(d) => d,
                SavedLoad::Distribute { .. } => alternate(),
                SavedLoad::Set { .. } => deck.unwrap_or_else(&mut alternate),
            };
            split[d].push((p, f));
        }
        let replace = match how {
            SavedLoad::Append(_) => false,
            SavedLoad::Replace(_) => true,
            SavedLoad::Distribute { replace } | SavedLoad::Set { replace } => replace,
        };
        let counts = [split[0].len(), split[1].len()];
        for (d, items) in split.into_iter().enumerate() {
            let target = match how {
                SavedLoad::Append(t) | SavedLoad::Replace(t) => t == d,
                _ => true,
            };
            if !target {
                continue;
            }
            let playing = self.has_track(d) && self.ctl.shared.decks[d].is_playing();
            if replace {
                self.playlists[d].clear_keep(playing);
            }
            let first = self.playlists[d].entries.len();
            let any = !items.is_empty();
            self.playlists[d].insert_with_fades(first, items);
            if replace && !playing && any {
                self.load_index(d, first, false, false);
            } else if any {
                self.fill_if_empty(d, first);
            }
        }
        self.notify(trf("„{}“: {} Titel in Playlist A, {} in B", &[&name, &counts[0], &counts[1]]), now);
    }

    /// Speichert Playlist A oder B (`Some`) bzw. beide als Set als neue gespeicherte Playlist und zeigt sie
    /// im Ordnerbrowser mit dem Namen zum Überschreiben.
    pub(super) fn save_as_saved(&mut self, which: Option<usize>, now: f64) {
        let date = crate::history::now_local().strftime("%d.%m.%Y").to_string();
        let (name, entries, set) = match which {
            Some(d) => {
                let n = self.playlists[d].entries.len();
                (trf("Playlist {} vom {}", &[&theme::deck_letter(d), &date]), self.entries_from_playlist(d, &(0..n).collect::<Vec<_>>()), false)
            }
            None => {
                // Abwechselnd A, B, A … wie gespielt wird; übrige hinten an
                let lists: [Vec<Entry>; 2] = [0, 1].map(|d| {
                    let n = self.playlists[d].entries.len();
                    self.entries_from_playlist(d, &(0..n).collect::<Vec<_>>())
                });
                let mut entries = Vec::new();
                let mut its = lists.map(|l| l.into_iter());
                loop {
                    let (a, b) = (its[0].next(), its[1].next());
                    if a.is_none() && b.is_none() {
                        break;
                    }
                    entries.extend(a);
                    entries.extend(b);
                }
                (trf("Set vom {}", &[&date]), entries, true)
            }
        };
        if entries.is_empty() {
            self.notify(tr("Nichts zu speichern: die Playlist ist leer"), now);
            return;
        }
        let n = entries.len();
        let id = self.saved.new_list_with(None, &name, set, entries);
        self.reveal_saved(&id, Some(&name));
        self.notify(trf("Gespeichert unter „Plattenkisten“: {} Titel", &[&n]), now);
    }

    /// Einen Historie-Tag als gespeicherte Playlist oder (`set`) als Set mit den Seiten von damals.
    pub(super) fn history_to_saved(&mut self, date: &str, set: bool, now: f64) {
        let Some(day) = self.history.day(date) else { return };
        let name = day.label();
        let entries: Vec<Entry> = day.entries.iter().map(|e| Entry { played_at: None, deck: if set { e.deck } else { None }, ..e.clone() }).collect();
        let n = entries.len();
        let id = self.saved.new_list_with(None, &name, set, entries);
        self.reveal_saved(&id, Some(&name));
        self.notify(trf("Gespeichert unter „Plattenkisten“: {} Titel", &[&n]), now);
    }

    /// Neue Playlist mit diesen Titeln (Menü „Zu Playlist hinzufügen › Neue Playlist …“).
    pub(super) fn new_saved_with(&mut self, entries: Vec<Entry>) {
        let name = tr("Neue Kiste");
        let id = self.saved.new_list_with(None, name, false, entries);
        self.reveal_saved(&id, Some(name));
    }

    /// Zeigt eine gespeicherte Playlist im Ordnerbrowser; in der kompakten Ansicht gleitet er dafür herein.
    pub(super) fn reveal_saved(&mut self, id: &str, rename: Option<&str>) {
        match self.saved.list(id).and_then(|l| l.smart.clone().map(|s| (crate::browser::saved::list_label(l), s))) {
            Some((name, s)) => self.browser.open_smart(id, &name, s),
            None => self.browser.open_saved(id, false, rename),
        }
        if self.compact() {
            self.browser_slid = true;
        }
    }

    /// Taste M bzw. MIDI „Merkliste“: legt den vorgehörten Titel auf die Merkliste, sonst die markierten Titel
    /// der Liste, in die zuletzt geklickt wurde (Ordner oder Playlist A/B). Doppelte kommen nicht noch einmal dazu.
    pub(super) fn bookmark(&mut self, ctx: &egui::Context, now: f64) {
        let previewing = self.preview.as_ref().filter(|p| p.clip.is_none()).map(|p| p.path.clone());
        let paths: Vec<PathBuf> = match previewing {
            Some(p) => vec![p],
            None => match crate::keynav::focused(ctx) {
                Some(crate::keynav::KeyList::Browser) => self.browser.selected_paths(),
                Some(crate::keynav::KeyList::Playlist(d)) => crate::playlist_ui::marked_paths(ctx, d, &self.playlists[d]),
                None => Vec::new(),
            },
        };
        if paths.is_empty() {
            self.notify(tr("Merkliste: erst einen Titel vorhören oder markieren, dann M drücken"), now);
            return;
        }
        let id = crate::saved_lists::MERKLISTE;
        let mut new: Vec<PathBuf> = paths.into_iter().filter(|p| !self.saved.contains(id, p)).collect();
        new.dedup();
        if new.is_empty() {
            self.notify(tr("Steht schon auf der Merkliste"), now);
            return;
        }
        let text = match new.as_slice() {
            [one] => {
                let m = self.metas.get(one).cloned().unwrap_or_else(|| TrackMeta::from_filename(one));
                trf("„{}“ auf der Merkliste", &[&m.title])
            }
            many => trf("{} Titel auf der Merkliste", &[&many.len()]),
        };
        let entries = new.into_iter().map(|p| self.saved_entry(p)).collect();
        self.saved.insert(id, None, entries);
        self.notify(text, now);
    }

    /// Kiste als M3U8, CSV oder Kisten-Datei speichern (Speicherort wählt der Nutzer).
    pub(super) fn export_saved(&mut self, id: &str, format: crate::history::ExportFormat, now: f64) {
        use crate::history::ExportFormat;
        let Some(l) = self.saved.list(id) else { return };
        let sep = if i18n::lang() == i18n::Lang::De { ';' } else { ',' };
        let headers = [tr("Nr."), tr("Uhrzeit"), tr("Interpret"), tr("Titel"), tr("Album"), tr("Länge"), tr("Player"), tr("Datei")];
        let text = crate::crate_io::export_text(l, format, sep, headers);
        let filter = match format {
            ExportFormat::M3u => tr("Playlist"),
            ExportFormat::Csv => tr("Tabelle"),
            ExportFormat::Json => tr("FadeWerk-DJ-Kiste"),
        };
        let ext = format.extension();
        let stem = crate::crate_io::file_stem(&crate::browser::saved::list_label(l));
        let Some(file) = rfd::FileDialog::new().set_title(tr("Kiste exportieren")).set_file_name(format!("{stem}.{ext}")).add_filter(filter, &[ext]).save_file() else {
            return;
        };
        match std::fs::write(&file, text) {
            Ok(()) => self.notify(trf("Exportiert: {}", &[&file.file_name().unwrap_or_default().to_string_lossy()]), now),
            Err(e) => self.notify(trf("Export fehlgeschlagen: {}", &[&e]), now),
        }
    }

    /// Titel der Kiste samt Playlist in einen neuen Ordner kopieren (Zielort wählt der Nutzer), im Hintergrund.
    pub(super) fn export_saved_files(&mut self, id: &str, now: f64) {
        if self.crate_copy.is_some() {
            return;
        }
        let Some(l) = self.saved.list(id) else { return };
        let mut list = l.clone();
        list.name = crate::browser::saved::list_label(l);
        let Some(parent) = rfd::FileDialog::new().set_title(tr("Ordner für den Export wählen (etwa ein USB-Stick)")).pick_folder() else { return };
        let ctx = self.repaint_ctx.clone();
        let name = list.name.clone();
        self.crate_copy = Some((crate::crate_io::export_with_files(list, parent, move || ctx.request_repaint()), name.clone()));
        self.notify(trf("„{}“: Kopieren beginnt …", &[&name]), now);
    }

    /// Kisten aus Dateien importieren (mehrere auf einmal), im Hintergrund.
    pub(super) fn import_saved(&mut self, folder: Option<String>) {
        if self.crate_import.is_some() {
            return;
        }
        let Some(files) = rfd::FileDialog::new()
            .set_title(tr("Kisten importieren"))
            .add_filter(tr("Kiste oder Playlist"), &["json", "m3u", "m3u8"])
            .pick_files()
        else {
            return;
        };
        let ctx = self.repaint_ctx.clone();
        self.crate_import = Some((crate::crate_io::import_in_background(files, self.music_roots(), move || ctx.request_repaint()), folder));
    }

    /// Ergebnisse von Import und Export mit Musikdateien abholen.
    pub(super) fn poll_crate_io(&mut self, now: f64) {
        if let Some((rx, folder)) = &self.crate_import
            && let Ok(results) = rx.try_recv()
        {
            let folder = folder.clone();
            self.crate_import = None;
            let mut last = None;
            let mut lines = Vec::new();
            for r in results {
                match r {
                    Ok(imp) => {
                        let n = imp.entries.len();
                        let id = self.saved.new_list_with(folder.as_deref(), &imp.name, imp.set, imp.entries);
                        if !imp.note.is_empty() {
                            self.saved.set_note(&id, &imp.note);
                        }
                        let mut line = trf("„{}“ importiert: {} Titel", &[&imp.name, &n]);
                        if imp.found > 0 {
                            line.push_str(&trf(" ({} wiedergefunden)", &[&imp.found]));
                        }
                        if imp.missing > 0 {
                            line.push_str(&trf(", {} fehlen", &[&imp.missing]));
                        }
                        lines.push(line);
                        last = Some(id);
                    }
                    Err((file, e)) => {
                        log::warn!("Kiste {} nicht importiert: {e}", file.display());
                        lines.push(trf("{}: nicht lesbar ({})", &[&file.file_name().unwrap_or_default().to_string_lossy(), &e]));
                    }
                }
            }
            if let Some(id) = last {
                self.reveal_saved(&id, None);
            }
            self.notify(lines.join(" · "), now);
        }
        while let Some((rx, name)) = &self.crate_copy {
            let Ok(ev) = rx.try_recv() else { break };
            let name = name.clone();
            match ev {
                crate::crate_io::CopyEvent::Progress { done, total } => self.notify(trf("„{}“: {} von {} Titeln kopiert …", &[&name, &done, &total]), now),
                crate::crate_io::CopyEvent::Done(result) => {
                    self.crate_copy = None;
                    match result {
                        Ok(r) => {
                            let mut text = trf("„{}“ exportiert: {} Titel nach {}", &[&name, &r.copied, &r.dir.display()]);
                            if r.missing > 0 {
                                text.push_str(&trf(" ({} fehlten)", &[&r.missing]));
                            }
                            self.notify(text, now);
                        }
                        Err(e) => self.notify(trf("Export fehlgeschlagen: {}", &[&e]), now),
                    }
                }
            }
        }
    }

    /// Eintrag mit den bekannten Angaben, damit die Playlist auch ohne Datei lesbar bleibt.
    pub(super) fn saved_entry(&self, path: PathBuf) -> Entry {
        let meta = self.metas.get(&path).cloned().unwrap_or_else(|| TrackMeta::from_filename(&path));
        Entry {
            size: std::fs::metadata(&path).ok().map(|m| m.len()),
            title: meta.title,
            artist: meta.artist,
            album: meta.album,
            duration_secs: meta.duration_secs,
            path,
            ..Default::default()
        }
    }

    /// Entwicklerschalter `FW_SAVED`: Ordner „Hochzeiten“ › „2026“ mit einer Playlist aus den Demo-Titeln
    /// (eine Datei fehlt), dazu ein Set oben (`FW_SAVED=set` öffnet es, `FW_SAVED=loeschen` fragt, ob es gelöscht werden soll, `loeschen-smart` dasselbe für eine intelligente Kiste). Namen passend zur Sprache.
    pub(super) fn demo_saved(&mut self, tracks: &[PathBuf], folder: bool) {
        let en = i18n::lang() == i18n::Lang::En;
        let (weddings, wedding, party) = if en { ("Weddings", "Smith & Jones", "Summer party") } else { ("Hochzeiten", "Müller & Schmidt", "Sommerfest") };
        let w = self.saved.new_folder(None, weddings);
        let y = self.saved.new_folder(Some(&w), "2026");
        self.saved.new_folder(None, if en { "Birthdays" } else { "Geburtstage" });
        let l = self.saved.new_list(Some(&y), wedding);
        let mut entries: Vec<Entry> = tracks.iter().take(6).cloned().map(|p| self.saved_entry(p)).collect();
        entries.insert(2, Entry { path: "/gibt/es/nicht/Unbekannt - Verschollen.mp3".into(), title: if en { "Lost Track" } else { "Verschollen" }.into(), artist: if en { "Unknown" } else { "Unbekannt" }.into(), ..Default::default() });
        self.saved.insert(&l, None, entries);
        let note = if en { "First dance at 9 pm, then party hits. No techno." } else { "Eröffnungstanz um 21 Uhr, danach Partyhits. Kein Techno." };
        self.saved.set_note(&l, note);
        // Ein Set: abwechselnd A und B
        let entries = tracks.iter().rev().take(4).enumerate().map(|(k, p)| Entry { deck: Some((k % 2) as u8), ..self.saved_entry(p.clone()) }).collect();
        let p = self.saved.new_list_with(None, party, true, entries);
        if folder {
            self.browser.open_saved(&w, true, None);
        } else if std::env::var_os("FW_SAVED").is_some_and(|v| v == "set") {
            self.browser.open_saved(&p, false, None);
        } else if std::env::var_os("FW_SAVED").is_some_and(|v| v == "loeschen") {
            // Rückfrage vor dem Löschen des Sets
            self.browser.open_saved(&p, false, None);
            self.browser_action(BrowserAction::SavedDelete(p.clone()), 0.0);
        } else if std::env::var_os("FW_SAVED").is_some_and(|v| v == "loeschen-smart") {
            // Rückfrage vor dem Löschen einer intelligenten Kiste
            let s = self.saved.new_smart(None, if en { "Rock 80s" } else { "Rock 80er" }, Default::default());
            self.browser_action(BrowserAction::SavedDelete(s), 0.0);
        } else {
            self.browser.open_saved(&l, false, None);
        }
    }
}
