// SPDX-License-Identifier: GPL-3.0-or-later
//! Gespeicherte Playlists: gezogene Titel aufnehmen.

use super::*;

impl FadeWerkDjApp {
    /// Titel auf eine gespeicherte Playlist gezogen (aus Titelliste, Historie oder Playlist A/B):
    /// als Einträge vor `at` einfügen (`None` = ans Ende).
    pub(super) fn drop_on_saved(&mut self, id: &str, item: DragItem, at: Option<usize>, now: f64) {
        let paths: Vec<PathBuf> = match item {
            DragItem::Files(paths) => paths,
            DragItem::Row { list, index } => self.playlists[list].entries.get(index).cloned().into_iter().collect(),
            DragItem::Rows { list, indices } => indices.iter().filter_map(|&i| self.playlists[list].entries.get(i).cloned()).collect(),
        };
        if paths.is_empty() {
            return;
        }
        let entries: Vec<Entry> = paths.into_iter().map(|p| self.saved_entry(p)).collect();
        let n = self.saved.insert(id, at, entries);
        let name = self.saved.name(id).unwrap_or_default().to_owned();
        self.notify(trf("{} Titel in „{}“ aufgenommen", &[&n, &name]), now);
    }

    /// Eintrag mit den bekannten Angaben, damit die Playlist auch ohne Datei lesbar bleibt.
    fn saved_entry(&self, path: PathBuf) -> Entry {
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
    /// (eine Datei fehlt), dazu eine Party-Playlist oben. Namen passend zur Sprache.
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
        let p = self.saved.new_list(None, party);
        let entries = tracks.iter().rev().take(4).cloned().map(|p| self.saved_entry(p)).collect();
        self.saved.insert(&p, None, entries);
        if folder {
            self.browser.open_saved(&w, true, None);
        } else {
            self.browser.open_saved(&l, false, None);
        }
    }
}
