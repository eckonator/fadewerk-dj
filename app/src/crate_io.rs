// SPDX-License-Identifier: GPL-3.0-or-later
//! Plattenkisten exportieren und importieren.
//!
//! Export als M3U8 (für andere Player), CSV (Tabelle) oder als FadeWerk-DJ-Kiste (JSON mit Fades, Notiz und
//! Seiten eines Sets). „Mit Musikdateien“ kopiert die Titel in einen eigenen Ordner, vorn nummeriert, damit
//! auch einfache USB-Player die Reihenfolge halten, dazu M3U8 und Kisten-Datei mit relativen Pfaden: so lässt
//! sich der Ordner auf einem anderen Rechner als Ganzes wieder importieren.
//! Import liest Kisten-Dateien, Historie-Dateien und M3U/M3U8; fehlende Titel werden in den Musikordnern gesucht.

use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, channel};

use crate::history::{Day, Entry, ExportFormat};
use crate::saved_lists::SavedList;

/// Kiste als Text im gewünschten Format. `sep` und `headers` wie bei [`crate::history::to_csv`].
pub fn export_text(l: &SavedList, format: ExportFormat, sep: char, headers: [&str; 8]) -> String {
    match format {
        ExportFormat::M3u => crate::history::to_m3u(&as_day(l)),
        ExportFormat::Csv => crate::history::to_csv(&as_day(l), sep, headers),
        ExportFormat::Json => crate::saved_lists::list_json(l),
    }
}

fn as_day(l: &SavedList) -> Day {
    Day { date: String::new(), name: l.name.clone(), entries: l.entries.clone() }
}

/// Name als Datei- bzw. Ordnername (ohne Zeichen, die Dateisysteme nicht mögen).
pub fn file_stem(name: &str) -> String {
    let s: String = name.trim().chars().map(|c| if c.is_alphanumeric() || " -_.()&,'".contains(c) { c } else { '_' }).collect();
    let s = s.trim_matches(|c: char| c == '.' || c.is_whitespace()).to_owned();
    if s.is_empty() { "FadeWerk DJ".into() } else { s }
}

// ---------- Import ----------

/// Gelesene Kiste samt Zahl der wiedergefundenen und weiter fehlenden Titel.
pub struct Imported {
    pub name: String,
    pub note: String,
    pub set: bool,
    pub entries: Vec<Entry>,
    pub found: usize,
    pub missing: usize,
}

/// Liest eine Kisten-, Historie- oder M3U-Datei. Relative Pfade gelten ab dem Ordner der Datei.
fn read(file: &Path) -> Result<Imported, String> {
    let bytes = std::fs::read(file).map_err(|e| e.to_string())?;
    let text = String::from_utf8_lossy(&bytes);
    let base = file.parent().unwrap_or(Path::new("."));
    let stem = file.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
    let (name, note, set, mut entries) = match crate::saved_lists::parse_list(&text, "import") {
        Ok(l) => (l.name, l.note, l.set, l.entries),
        // Keine Kiste: Historie (JSON) oder Playlist (M3U)
        Err(kiste_err) => match crate::history::read_import(file) {
            Ok(crate::history::Imported::Day(day)) => {
                let set = day.entries.iter().any(|e| e.deck.is_some());
                let label = day.label();
                let entries = day.entries.into_iter().map(|e| Entry { played_at: None, ..e }).collect();
                (label, String::new(), set, entries)
            }
            Ok(crate::history::Imported::List { name, entries }) => (name, String::new(), false, entries),
            Err(e) if text.trim_start().starts_with('{') => return Err(format!("{kiste_err}; {e}")),
            Err(e) => return Err(e),
        },
    };
    for e in &mut entries {
        if e.path.is_relative() {
            e.path = base.join(&e.path);
        }
    }
    let name = if name.trim().is_empty() { stem } else { name };
    Ok(Imported { name, note, set, entries, found: 0, missing: 0 })
}

/// Ergebnis je Datei: Kiste oder (Datei, Fehler).
pub type ImportResult = Vec<Result<Imported, (PathBuf, String)>>;

/// Liest die Dateien im Thread `fw-crate-import` und sucht fehlende Titel in `roots` (kann dauern).
pub fn import_in_background(files: Vec<PathBuf>, roots: Vec<PathBuf>, repaint: impl Fn() + Send + 'static) -> Receiver<ImportResult> {
    let (tx, rx) = channel();
    let spawned = std::thread::Builder::new().name("fw-crate-import".into()).spawn(move || {
        let results = files
            .into_iter()
            .map(|f| {
                let mut imp = read(&f).map_err(|e| (f.clone(), e))?;
                imp.found = crate::history::relocate(&mut imp.entries, &roots);
                imp.missing = imp.entries.iter().filter(|e| !e.path.is_file()).count();
                Ok(imp)
            })
            .collect();
        let _ = tx.send(results);
        repaint();
    });
    if let Err(e) = spawned {
        log::warn!("Import startet nicht: {e}");
    }
    rx
}

// ---------- Export mit Musikdateien ----------

pub enum CopyEvent {
    /// So viele Titel von allen sind erledigt.
    Progress { done: usize, total: usize },
    Done(Result<CopyReport, String>),
}

pub struct CopyReport {
    pub dir: PathBuf,
    pub copied: usize,
    /// Titel, deren Datei fehlte.
    pub missing: usize,
}

/// Freier Ordnername unter `parent`: „Name“, sonst „Name (2)“, „Name (3)“ …
fn free_dir(parent: &Path, name: &str) -> PathBuf {
    let first = parent.join(name);
    if !first.exists() {
        return first;
    }
    (2..).map(|n| parent.join(format!("{name} ({n})"))).find(|p| !p.exists()).unwrap_or(first)
}

/// Kopiert die Titel der Kiste in einen neuen Ordner unter `parent` (Thread `fw-crate-copy`). Die Dateien
/// heißen „01 Originalname.mp3“ usw.; dazu kommen `<Name>.m3u8` und `<Name>.json` mit relativen Pfaden.
pub fn export_with_files(list: SavedList, parent: PathBuf, repaint: impl Fn() + Send + 'static) -> Receiver<CopyEvent> {
    let (tx, rx) = channel();
    let spawned = std::thread::Builder::new().name("fw-crate-copy".into()).spawn(move || {
        let result = copy_all(&list, &parent, |done, total| {
            let _ = tx.send(CopyEvent::Progress { done, total });
            repaint();
        });
        let _ = tx.send(CopyEvent::Done(result));
        repaint();
    });
    if let Err(e) = spawned {
        log::warn!("Export startet nicht: {e}");
    }
    rx
}

fn copy_all(list: &SavedList, parent: &Path, progress: impl Fn(usize, usize)) -> Result<CopyReport, String> {
    let stem = file_stem(&list.name);
    let dir = free_dir(parent, &stem);
    std::fs::create_dir_all(&dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    let total = list.entries.len();
    let width = total.to_string().len().max(2);
    let (mut copied, mut missing) = (0, 0);
    let mut entries = Vec::new();
    for (k, e) in list.entries.iter().enumerate() {
        progress(k, total);
        if !e.path.is_file() {
            missing += 1;
            continue;
        }
        let original = e.path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        let name = format!("{:0width$} {original}", k + 1);
        std::fs::copy(&e.path, dir.join(&name)).map_err(|err| format!("{}: {err}", e.path.display()))?;
        copied += 1;
        entries.push(Entry { path: PathBuf::from(name), ..e.clone() });
    }
    progress(total, total);
    let rel = SavedList { entries, ..list.clone() };
    let write = |file: PathBuf, text: String| std::fs::write(&file, text).map_err(|e| format!("{}: {e}", file.display()));
    write(dir.join(format!("{stem}.m3u8")), crate::history::to_m3u(&as_day(&rel)))?;
    write(dir.join(format!("{stem}.json")), crate::saved_lists::list_json(&rel))?;
    Ok(CopyReport { dir, copied, missing })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn copy_with_files_and_import_again() {
        let tmp = std::env::temp_dir().join(format!("fw-crate-io-{}", std::process::id()));
        let src = tmp.join("quelle");
        std::fs::create_dir_all(&src).unwrap();
        let a = src.join("Lied A.mp3");
        let b = src.join("Lied B.mp3");
        std::fs::write(&a, b"aaa").unwrap();
        std::fs::write(&b, b"bbbb").unwrap();
        let fade = crate::fadewerk::TrackFade { fade_in: Some(crate::fadewerk::Region { start: 1.0, end: 3.0 }), fade_out: None };
        let list = SavedList {
            id: "l1".into(),
            name: "Feier/Teil 1".into(),
            note: "ab 20 Uhr".into(),
            set: true,
            entries: vec![
                Entry { path: a, title: "A".into(), deck: Some(0), fade: Some(fade), ..Default::default() },
                Entry { path: "/gibt/es/nicht.mp3".into(), ..Default::default() },
                Entry { path: b, title: "B".into(), deck: Some(1), ..Default::default() },
            ],
            smart: None,
        };
        let out = tmp.join("stick");
        std::fs::create_dir_all(&out).unwrap();
        let report = copy_all(&list, &out, |_, _| {}).unwrap();
        assert_eq!((report.copied, report.missing), (2, 1));
        assert_eq!(report.dir.file_name().unwrap(), "Feier_Teil 1");
        assert!(report.dir.join("01 Lied A.mp3").is_file());
        assert!(report.dir.join("03 Lied B.mp3").is_file());
        // Zweiter Export landet daneben
        assert_eq!(copy_all(&list, &out, |_, _| {}).unwrap().dir.file_name().unwrap(), "Feier_Teil 1 (2)");

        // Wieder einlesen: relative Pfade zeigen auf die Kopien, Fades, Seiten und Notiz sind da
        let back = read(&report.dir.join("Feier_Teil 1.json")).unwrap();
        assert_eq!((back.name.as_str(), back.note.as_str(), back.set), ("Feier/Teil 1", "ab 20 Uhr", true));
        assert_eq!(back.entries.len(), 2);
        assert!(back.entries.iter().all(|e| e.path.is_file()));
        assert_eq!(back.entries[0].fade, Some(fade));
        assert_eq!(back.entries[1].deck, Some(1));
        let m3u = read(&report.dir.join("Feier_Teil 1.m3u8")).unwrap();
        assert_eq!(m3u.entries.len(), 2);
        assert!(m3u.entries[1].path.is_file());
        let _ = std::fs::remove_dir_all(&tmp);
    }

    #[test]
    fn broken_import_files_give_errors() {
        let tmp = std::env::temp_dir().join(format!("fw-crate-bad-{}", std::process::id()));
        std::fs::create_dir_all(&tmp).unwrap();
        for (name, text) in [("a.json", "{"), ("b.json", r#"{"format":"etwas"}"#), ("c.m3u", "#EXTM3U\n")] {
            let f = tmp.join(name);
            std::fs::write(&f, text).unwrap();
            assert!(read(&f).is_err(), "{name}");
        }
        let _ = std::fs::remove_dir_all(&tmp);
    }
}
