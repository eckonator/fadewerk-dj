// SPDX-License-Identifier: GPL-3.0-or-later
//! Gespeicherte Playlists: Titellisten, die der Nutzer anlegt, in Ordnern sortiert und später auf
//! Playlist A und B verteilt. Nicht zu verwechseln mit den Playlists der Player (`playlist.rs`).
//!
//! Keine Datenbank: je Playlist eine Datei `gespeicherte-playlists/<id>.json` neben den Einstellungen,
//! der Baum (Ordner, Namen, Reihenfolge) steht in `gespeicherte-playlists/index.json`. Fehlt eine Playlist
//! im Baum (Index kaputt oder verloren), kommt sie beim Laden oben dazu; nichts geht verloren.
//! Einträge sind dieselben wie in der Historie ([`Entry`]): Titel, Interpret, Länge und Größe werden
//! mitgemerkt, damit die Liste lesbar bleibt und verschobene Dateien wiedergefunden werden.

use std::collections::{HashMap, HashSet};
use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use crate::history::Entry;
use crate::settings::{config_dir, write_atomic};

const LIST_FORMAT: &str = "fadewerk-dj-playlist";
const INDEX_FORMAT: &str = "fadewerk-dj-playlists-index";
const VERSION: u32 = 1;
const INDEX_FILE: &str = "index.json";
/// Kennung der Merkliste: feste Kiste ganz oben, steht nicht im Baum, lässt sich nicht löschen oder umbenennen.
pub const MERKLISTE: &str = "merkliste";
/// So viele zuletzt befüllte Playlists werden gemerkt.
const RECENT_MAX: usize = 12;
/// Tiefer verschachtelte Ordner werden beim Laden flachgeklopft (Schutz vor kaputten Dateien).
const MAX_DEPTH: usize = 32;

/// Ein Eintrag im Baum: Ordner mit Inhalt oder Verweis auf eine Playlist.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "lowercase")]
pub enum Node {
    Folder {
        id: String,
        #[serde(default)]
        name: String,
        #[serde(default)]
        children: Vec<Node>,
    },
    List {
        id: String,
    },
}

impl Node {
    pub fn id(&self) -> &str {
        match self {
            Self::Folder { id, .. } | Self::List { id } => id,
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct SavedList {
    pub id: String,
    pub name: String,
    /// Freitext, etwa Anlass und Ablauf (wird später über der Titelliste gezeigt).
    pub note: String,
    /// Set: jeder Eintrag gehört zu Playlist A oder B (`Entry::deck`); Laden stellt beide wieder her.
    pub set: bool,
    pub entries: Vec<Entry>,
    /// Intelligente Kiste: statt fester Einträge Ordner, Suchfilter und Sortierung (keine Datenbank: geöffnet wird
    /// die passende Ansicht im Ordnerbrowser, gezählt wird, was der Filter in dem Moment findet).
    pub smart: Option<Smart>,
}

/// Gespeicherte Ansicht einer intelligenten Kiste.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Smart {
    pub folders: Vec<PathBuf>,
    pub search: crate::search::AdvancedSearch,
    /// Text der Schnellsuche über der Titelliste.
    pub filter: String,
    /// Spaltenschlüssel und absteigend.
    pub sort: Option<(String, bool)>,
}

#[derive(Serialize, Deserialize)]
struct ListFile {
    #[serde(default)]
    format: String,
    #[serde(default)]
    version: u32,
    #[serde(default)]
    name: String,
    #[serde(default)]
    note: String,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    set: bool,
    #[serde(default)]
    entries: Vec<Entry>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    smart: Option<Smart>,
}

#[derive(Serialize, Deserialize)]
struct IndexFile {
    #[serde(default)]
    format: String,
    #[serde(default)]
    version: u32,
    #[serde(default)]
    tree: Vec<Node>,
    /// Zuletzt befüllte Playlists, die neueste zuerst (Menü „Zu Playlist hinzufügen“).
    #[serde(default)]
    recent: Vec<String>,
}

fn dir() -> Option<PathBuf> {
    config_dir().map(|d| d.join("gespeicherte-playlists"))
}

/// Nur Kennungen aus Buchstaben, Ziffern und `-` werden zu Dateinamen.
fn valid_id(id: &str) -> bool {
    !id.is_empty() && id.len() <= 64 && id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-')
}

#[derive(Default)]
pub struct SavedLists {
    tree: Vec<Node>,
    lists: HashMap<String, SavedList>,
    /// Seit dem letzten Speichern geänderte bzw. gelöschte Playlists; `index_dirty` = Baum geändert.
    dirty: HashSet<String>,
    deleted: HashSet<String>,
    index_dirty: bool,
    /// Zuletzt befüllte Playlists, die neueste zuerst.
    recent: Vec<String>,
    /// Zählt jede Änderung (Browser baut damit seine Titelliste neu).
    generation: u64,
    /// Für neue Kennungen.
    counter: u32,
}

impl SavedLists {
    pub fn load() -> Self {
        let mut s = Self::default();
        let Some(dir) = dir() else { return s };
        let Ok(files) = std::fs::read_dir(&dir) else { return s };
        let mut index: Option<(Vec<Node>, Vec<String>)> = None;
        for file in files.flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|e| e == "json")) {
            let Some(stem) = file.file_stem().map(|s| s.to_string_lossy().into_owned()) else { continue };
            let text = match std::fs::read_to_string(&file) {
                Ok(t) => t,
                Err(e) => {
                    log::warn!("Playlist {} unlesbar: {e}", file.display());
                    continue;
                }
            };
            if file.file_name().is_some_and(|n| n == INDEX_FILE) {
                match parse_index(&text) {
                    Ok(t) => index = Some(t),
                    Err(e) => log::warn!("Playlist-Baum {} unlesbar: {e}", file.display()),
                }
                continue;
            }
            if !valid_id(&stem) {
                continue;
            }
            match parse_list(&text, &stem) {
                Ok(l) => {
                    s.lists.insert(stem, l);
                }
                Err(e) => log::warn!("Playlist {} unlesbar: {e}", file.display()),
            }
        }
        (s.tree, s.recent) = index.unwrap_or_default();
        s.repair();
        s.ensure_merkliste();
        s
    }

    /// Legt die Merkliste an, falls es sie noch nicht gibt (gespeichert wird sie erst, wenn etwas hineinkommt).
    pub fn ensure_merkliste(&mut self) {
        self.lists.entry(MERKLISTE.to_owned()).or_insert_with(|| SavedList { id: MERKLISTE.to_owned(), name: "Merkliste".into(), ..Default::default() });
    }

    /// Steht dieser Titel schon in der Kiste?
    pub fn contains(&self, id: &str, path: &std::path::Path) -> bool {
        self.lists.get(id).is_some_and(|l| l.entries.iter().any(|e| e.path == path))
    }

    /// Notiz einer Kiste (Anlass, Ablauf, Wünsche).
    pub fn set_note(&mut self, id: &str, note: &str) {
        if let Some(l) = self.lists.get_mut(id)
            && l.note != note
        {
            l.note = note.to_owned();
            self.touch(id);
        }
    }

    /// Alle Einträge einer Kiste entfernen (Merkliste leeren).
    pub fn clear(&mut self, id: &str) {
        if let Some(l) = self.lists.get_mut(id)
            && !l.entries.is_empty()
        {
            l.entries.clear();
            self.touch(id);
        }
    }

    /// Bringt Baum und Playlists in Einklang: Verweise auf fehlende Playlists und doppelte Einträge
    /// fliegen raus, Playlists ohne Platz im Baum kommen oben dazu.
    fn repair(&mut self) {
        let mut seen = HashSet::new();
        let tree = std::mem::take(&mut self.tree);
        let before = count_nodes(&tree);
        self.tree = clean(tree, &self.lists, &mut seen, 0);
        let mut changed = count_nodes(&self.tree) != before;
        let mut orphans: Vec<&SavedList> = self.lists.values().filter(|l| !seen.contains(&l.id) && l.id != MERKLISTE).collect();
        orphans.sort_by_key(|l| crate::browser::fold(&l.name));
        for l in orphans {
            self.tree.push(Node::List { id: l.id.clone() });
            changed = true;
        }
        let lists = &self.lists;
        self.recent.retain(|id| lists.contains_key(id));
        if changed {
            self.index_dirty = true;
        }
    }

    pub fn save_dirty(&mut self) {
        let Some(dir) = dir() else { return };
        for id in std::mem::take(&mut self.deleted) {
            let file = dir.join(format!("{id}.json"));
            if let Err(e) = std::fs::remove_file(&file)
                && e.kind() != std::io::ErrorKind::NotFound
            {
                log::warn!("Playlist {} nicht gelöscht: {e}", file.display());
            }
        }
        for id in std::mem::take(&mut self.dirty) {
            let Some(list) = self.lists.get(&id) else { continue };
            let file = dir.join(format!("{id}.json"));
            if let Err(e) = write_atomic(&file, &list_json(list)) {
                log::warn!("Playlist {} nicht gespeichert: {e}", file.display());
                self.dirty.insert(id);
            }
        }
        if std::mem::take(&mut self.index_dirty) {
            let file = dir.join(INDEX_FILE);
            let text = serde_json::to_string_pretty(&IndexFile { format: INDEX_FORMAT.into(), version: VERSION, tree: self.tree.clone(), recent: self.recent.clone() }).unwrap_or_default();
            if let Err(e) = write_atomic(&file, &text) {
                log::warn!("Playlist-Baum {} nicht gespeichert: {e}", file.display());
                self.index_dirty = true;
            }
        }
    }

    pub fn generation(&self) -> u64 {
        self.generation
    }

    /// Oberste Ebene des Baums.
    pub fn tree(&self) -> &[Node] {
        &self.tree
    }

    pub fn list(&self, id: &str) -> Option<&SavedList> {
        self.lists.get(id)
    }

    /// Ordner mit dieser Kennung.
    pub fn folder(&self, id: &str) -> Option<&Node> {
        find(&self.tree, id).filter(|n| matches!(n, Node::Folder { .. }))
    }

    /// Inhalt eines Ordners, `None` = oberste Ebene.
    pub fn children(&self, folder: Option<&str>) -> &[Node] {
        match folder.and_then(|f| find(&self.tree, f)) {
            Some(Node::Folder { children, .. }) => children,
            _ => &self.tree,
        }
    }

    /// Anzeigename eines Ordners oder einer Playlist.
    pub fn name(&self, id: &str) -> Option<&str> {
        if let Some(l) = self.lists.get(id) {
            return Some(&l.name);
        }
        match find(&self.tree, id) {
            Some(Node::Folder { name, .. }) => Some(name),
            _ => None,
        }
    }

    /// Ordner von der obersten Ebene bis zum Eltern-Ordner von `id` (ohne `id` selbst).
    pub fn ancestors(&self, id: &str) -> Vec<String> {
        let mut chain = Vec::new();
        path_to(&self.tree, id, &mut chain);
        chain
    }

    /// Alle Playlists unter einem Ordner (rekursiv), etwa für die Rückfrage beim Löschen.
    pub fn lists_in(&self, folder: &str) -> Vec<String> {
        let mut out = Vec::new();
        if let Some(Node::Folder { children, .. }) = find(&self.tree, folder) {
            collect_lists(children, &mut out);
        }
        out
    }

    /// Alle Playlists, der Reihe nach wie im Baum (ohne Merkliste).
    pub fn all_lists(&self) -> Vec<String> {
        let mut out = Vec::new();
        collect_lists(&self.tree, &mut out);
        out
    }

    fn new_id(&mut self, prefix: &str) -> String {
        let millis = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis()).unwrap_or(0);
        loop {
            self.counter = self.counter.wrapping_add(1);
            let id = format!("{prefix}{millis:x}-{:x}", self.counter);
            if !self.lists.contains_key(&id) && find(&self.tree, &id).is_none() {
                return id;
            }
        }
    }

    fn changed_tree(&mut self) {
        self.index_dirty = true;
        self.generation += 1;
    }

    fn touch(&mut self, id: &str) {
        self.generation += 1;
        self.deleted.remove(id);
        self.dirty.insert(id.to_owned());
    }

    /// Kinderliste eines Ordners zum Ändern (`None` = oberste Ebene). Unbekannter Ordner = oberste Ebene.
    fn children_mut(&mut self, folder: Option<&str>) -> &mut Vec<Node> {
        let exists = folder.is_some_and(|f| matches!(find(&self.tree, f), Some(Node::Folder { .. })));
        match folder {
            Some(f) if exists => match find_mut(&mut self.tree, f) {
                Some(Node::Folder { children, .. }) => children,
                _ => unreachable!("eben gefunden"),
            },
            _ => &mut self.tree,
        }
    }

    /// Neue, leere Playlist am Ende des Ordners. Liefert ihre Kennung.
    pub fn new_list(&mut self, folder: Option<&str>, name: &str) -> String {
        self.new_list_with(folder, name, false, Vec::new())
    }

    /// Neue intelligente Kiste.
    pub fn new_smart(&mut self, folder: Option<&str>, name: &str, smart: Smart) -> String {
        let id = self.new_id("l");
        self.lists.insert(id.clone(), SavedList { id: id.clone(), name: name.trim().to_owned(), smart: Some(smart), ..Default::default() });
        self.children_mut(folder).push(Node::List { id: id.clone() });
        self.touch(&id);
        self.changed_tree();
        id
    }

    /// Neue Ansicht für eine intelligente Kiste.
    pub fn set_smart(&mut self, id: &str, smart: Smart) {
        if let Some(l) = self.lists.get_mut(id)
            && l.smart.is_some()
        {
            l.smart = Some(smart);
            self.touch(id);
        }
    }

    /// Ist das eine intelligente Kiste?
    pub fn is_smart(&self, id: &str) -> bool {
        self.lists.get(id).is_some_and(|l| l.smart.is_some())
    }

    /// Neue Playlist (oder mit `set` ein Set) mit diesen Einträgen.
    pub fn new_list_with(&mut self, folder: Option<&str>, name: &str, set: bool, entries: Vec<Entry>) -> String {
        let id = self.new_id("l");
        self.lists.insert(id.clone(), SavedList { id: id.clone(), name: name.trim().to_owned(), set, entries, ..Default::default() });
        self.used(&id);
        self.children_mut(folder).push(Node::List { id: id.clone() });
        self.touch(&id);
        self.changed_tree();
        id
    }

    /// Neuer Ordner hinter den vorhandenen Ordnern (vor den Playlists) dieser Ebene.
    pub fn new_folder(&mut self, parent: Option<&str>, name: &str) -> String {
        let id = self.new_id("f");
        let node = Node::Folder { id: id.clone(), name: name.trim().to_owned(), children: Vec::new() };
        let children = self.children_mut(parent);
        let at = children.iter().rposition(|n| matches!(n, Node::Folder { .. })).map_or(0, |i| i + 1);
        children.insert(at, node);
        self.changed_tree();
        id
    }

    pub fn rename(&mut self, id: &str, name: &str) {
        if id == MERKLISTE {
            return;
        }
        let name = name.trim().to_owned();
        if let Some(l) = self.lists.get_mut(id) {
            l.name = name;
            self.touch(id);
        } else if let Some(Node::Folder { name: n, .. }) = find_mut(&mut self.tree, id) {
            *n = name;
            self.changed_tree();
        }
    }

    /// Löscht eine Playlist oder einen Ordner samt Inhalt.
    pub fn delete(&mut self, id: &str) {
        if id == MERKLISTE {
            return;
        }
        let Some(node) = take(&mut self.tree, id) else { return };
        let mut gone = Vec::new();
        collect_lists(std::slice::from_ref(&node), &mut gone);
        for l in gone {
            self.lists.remove(&l);
            self.recent.retain(|r| *r != l);
            self.dirty.remove(&l);
            self.deleted.insert(l);
        }
        self.changed_tree();
    }

    /// Verschiebt einen Eintrag in einen Ordner (`None` = oberste Ebene), vor das Kind `before`
    /// (eine Kennung in diesem Ordner) oder ans Ende. Ein Ordner kann nicht in sich selbst wandern.
    pub fn move_node(&mut self, id: &str, folder: Option<&str>, before: Option<&str>) -> bool {
        if before == Some(id) || folder == Some(id) {
            return false;
        }
        if let Some(f) = folder
            && self.ancestors(f).iter().any(|a| a == id)
        {
            return false;
        }
        if folder.is_some_and(|f| self.folder(f).is_none()) {
            return false;
        }
        let Some(node) = take(&mut self.tree, id) else { return false };
        let children = self.children_mut(folder);
        let at = before.and_then(|b| children.iter().position(|n| n.id() == b)).unwrap_or(children.len());
        children.insert(at, node);
        self.changed_tree();
        true
    }

    /// Fügt Einträge vor `at` ein (`None` oder zu groß = ans Ende).
    pub fn insert(&mut self, id: &str, at: Option<usize>, entries: Vec<Entry>) -> usize {
        let Some(l) = self.lists.get_mut(id) else { return 0 };
        let n = entries.len();
        let at = at.unwrap_or(usize::MAX).min(l.entries.len());
        l.entries.splice(at..at, entries);
        self.touch(id);
        self.used(id);
        n
    }

    /// Merkt `id` als zuletzt befüllte Playlist.
    fn used(&mut self, id: &str) {
        if self.recent.first().is_some_and(|r| r == id) {
            return;
        }
        self.recent.retain(|r| r != id);
        self.recent.insert(0, id.to_owned());
        self.recent.truncate(RECENT_MAX);
        self.index_dirty = true;
    }

    /// Die zuletzt befüllten Kisten, höchstens `n`, je (Kennung, Name samt Ordnerpfad „Hochzeiten › 2026 › Müller“).
    pub fn recent_targets(&self, n: usize) -> Vec<(String, String)> {
        let mut ids: Vec<String> = self.recent.iter().filter(|id| self.lists.get(*id).is_some_and(|l| l.smart.is_none())).cloned().collect();
        ids.truncate(n);
        ids.into_iter()
            .map(|id| {
                let mut parts: Vec<String> = self.ancestors(&id).iter().filter_map(|f| self.name(f)).map(|n| n.trim().to_owned()).collect();
                parts.push(self.name(&id).unwrap_or_default().trim().to_owned());
                (id, parts.join(" › "))
            })
            .collect()
    }

    /// Entfernt Einträge (Stellen in `entries`).
    pub fn remove(&mut self, id: &str, slots: &[usize]) {
        let Some(l) = self.lists.get_mut(id) else { return };
        let drop: HashSet<usize> = slots.iter().copied().collect();
        let mut i = 0;
        l.entries.retain(|_| {
            let keep = !drop.contains(&i);
            i += 1;
            keep
        });
        self.touch(id);
    }

    /// Verschiebt Einträge (beliebige Stellen) zusammenhängend vor die Stelle `before` der alten Liste.
    pub fn move_entries(&mut self, id: &str, slots: &[usize], before: usize) {
        let Some(l) = self.lists.get_mut(id) else { return };
        let mut slots: Vec<usize> = slots.iter().copied().filter(|&s| s < l.entries.len()).collect();
        slots.sort_unstable();
        slots.dedup();
        if slots.is_empty() {
            return;
        }
        let before = before.min(l.entries.len());
        let shift = slots.iter().filter(|&&s| s < before).count();
        let mut moved = Vec::with_capacity(slots.len());
        for &s in slots.iter().rev() {
            moved.push(l.entries.remove(s));
        }
        moved.reverse();
        let at = before - shift;
        l.entries.splice(at..at, moved);
        self.touch(id);
    }
}

fn count_nodes(nodes: &[Node]) -> usize {
    nodes
        .iter()
        .map(|n| match n {
            Node::Folder { children, .. } => 1 + count_nodes(children),
            Node::List { .. } => 1,
        })
        .sum()
}

/// Entfernt Verweise auf unbekannte Playlists, doppelte Kennungen und zu tiefe Ebenen.
fn clean(nodes: Vec<Node>, lists: &HashMap<String, SavedList>, seen: &mut HashSet<String>, depth: usize) -> Vec<Node> {
    let mut out = Vec::new();
    for n in nodes {
        // Die Merkliste steht nie im Baum
        if !valid_id(n.id()) || n.id() == MERKLISTE || !seen.insert(n.id().to_owned()) {
            continue;
        }
        match n {
            Node::List { id } => {
                if lists.contains_key(&id) {
                    out.push(Node::List { id });
                }
            }
            Node::Folder { id, name, children } => {
                if depth >= MAX_DEPTH {
                    // Inhalt auf dieser Ebene behalten
                    out.extend(clean(children, lists, seen, depth));
                } else {
                    let children = clean(children, lists, seen, depth + 1);
                    out.push(Node::Folder { id, name, children });
                }
            }
        }
    }
    out
}

fn find<'a>(nodes: &'a [Node], id: &str) -> Option<&'a Node> {
    for n in nodes {
        if n.id() == id {
            return Some(n);
        }
        if let Node::Folder { children, .. } = n
            && let Some(f) = find(children, id)
        {
            return Some(f);
        }
    }
    None
}

fn find_mut<'a>(nodes: &'a mut [Node], id: &str) -> Option<&'a mut Node> {
    for n in nodes {
        if n.id() == id {
            return Some(n);
        }
        if let Node::Folder { children, .. } = n
            && let Some(f) = find_mut(children, id)
        {
            return Some(f);
        }
    }
    None
}

/// Nimmt einen Eintrag aus dem Baum heraus.
fn take(nodes: &mut Vec<Node>, id: &str) -> Option<Node> {
    if let Some(i) = nodes.iter().position(|n| n.id() == id) {
        return Some(nodes.remove(i));
    }
    for n in nodes.iter_mut() {
        if let Node::Folder { children, .. } = n
            && let Some(t) = take(children, id)
        {
            return Some(t);
        }
    }
    None
}

fn path_to(nodes: &[Node], id: &str, chain: &mut Vec<String>) -> bool {
    for n in nodes {
        if n.id() == id {
            return true;
        }
        if let Node::Folder { id: fid, children, .. } = n {
            chain.push(fid.clone());
            if path_to(children, id, chain) {
                return true;
            }
            chain.pop();
        }
    }
    false
}

fn collect_lists(nodes: &[Node], out: &mut Vec<String>) {
    for n in nodes {
        match n {
            Node::List { id } => out.push(id.clone()),
            Node::Folder { children, .. } => collect_lists(children, out),
        }
    }
}

pub(crate) fn list_json(l: &SavedList) -> String {
    let f = ListFile { format: LIST_FORMAT.into(), version: VERSION, name: l.name.clone(), note: l.note.clone(), set: l.set, entries: l.entries.clone(), smart: l.smart.clone() };
    serde_json::to_string_pretty(&f).unwrap_or_default()
}

pub(crate) fn parse_list(text: &str, id: &str) -> Result<SavedList, String> {
    if !text.trim_start().starts_with('{') {
        return Err("kein JSON-Objekt".into());
    }
    let f: ListFile = serde_json::from_str(text).map_err(|e| e.to_string())?;
    if !f.format.is_empty() && f.format != LIST_FORMAT {
        return Err(format!("unbekanntes Format „{}“", f.format));
    }
    let mut entries = f.entries;
    entries.retain(|e| !e.path.as_os_str().is_empty());
    for e in &mut entries {
        if !e.duration_secs.is_finite() || e.duration_secs < 0.0 {
            e.duration_secs = 0.0;
        }
        if e.deck.is_some_and(|d| d > 1) {
            e.deck = None;
        }
    }
    for e in &mut entries {
        if e.fade.is_some_and(|f| f.is_empty()) {
            e.fade = None;
        }
        e.fade = e.fade.map(|f| f.sanitized());
    }
    Ok(SavedList { id: id.to_owned(), name: f.name, note: f.note, set: f.set, entries, smart: f.smart.filter(|s| !s.folders.is_empty()) })
}

fn parse_index(text: &str) -> Result<(Vec<Node>, Vec<String>), String> {
    if !text.trim_start().starts_with('{') {
        return Err("kein JSON-Objekt".into());
    }
    let f: IndexFile = serde_json::from_str(text).map_err(|e| e.to_string())?;
    if !f.format.is_empty() && f.format != INDEX_FORMAT {
        return Err(format!("unbekanntes Format „{}“", f.format));
    }
    Ok((f.tree, f.recent))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(p: &str) -> Entry {
        Entry { path: p.into(), title: p.into(), ..Default::default() }
    }

    fn paths(s: &SavedLists, id: &str) -> Vec<String> {
        s.list(id).unwrap().entries.iter().map(|e| e.path.display().to_string()).collect()
    }

    #[test]
    fn folders_lists_and_moving() {
        let mut s = SavedLists::default();
        let wed = s.new_folder(None, " Hochzeiten ");
        let y26 = s.new_folder(Some(&wed), "2026");
        let l = s.new_list(Some(&y26), "Müller");
        let top = s.new_list(None, "Ü30");
        assert_eq!(s.name(&wed), Some("Hochzeiten"));
        assert_eq!(s.ancestors(&l), [wed.clone(), y26.clone()]);
        assert_eq!(s.lists_in(&wed), [l.clone()]);
        // Neue Ordner vor den Playlists
        let party = s.new_folder(None, "Partys");
        let ids: Vec<&str> = s.tree().iter().map(Node::id).collect();
        assert_eq!(ids, [wed.as_str(), party.as_str(), top.as_str()]);
        // Ordner nicht in sich selbst oder seine Unterordner
        assert!(!s.move_node(&wed, Some(&y26), None));
        assert!(!s.move_node(&wed, Some(&wed), None));
        // Playlist nach oben vor „Hochzeiten“
        assert!(s.move_node(&l, None, Some(&wed)));
        assert_eq!(s.tree()[0].id(), l);
        assert!(s.lists_in(&wed).is_empty());
        // Löschen eines Ordners nimmt seine Playlists mit
        assert!(s.move_node(&top, Some(&y26), None));
        s.delete(&wed);
        assert!(s.list(&top).is_none());
        assert!(s.deleted.contains(&top));
        assert_eq!(s.all_lists(), [l]);
    }

    #[test]
    fn entries_insert_remove_and_reorder() {
        let mut s = SavedLists::default();
        let id = s.new_list(None, "Test");
        s.insert(&id, None, ["/a", "/b", "/c", "/d", "/e"].map(entry).to_vec());
        s.insert(&id, Some(1), vec![entry("/x")]);
        assert_eq!(paths(&s, &id), ["/a", "/x", "/b", "/c", "/d", "/e"]);
        s.remove(&id, &[1]);
        // „/d“ und „/a“ vor „/c“
        s.move_entries(&id, &[3, 0], 2);
        assert_eq!(paths(&s, &id), ["/b", "/a", "/d", "/c", "/e"]);
        // Ans Ende
        s.move_entries(&id, &[0], usize::MAX);
        assert_eq!(paths(&s, &id), ["/a", "/d", "/c", "/e", "/b"]);
        // Unsinnige Stellen werden ignoriert
        s.move_entries(&id, &[99], 0);
        assert_eq!(paths(&s, &id).len(), 5);
    }

    #[test]
    fn broken_files_and_index_are_repaired() {
        for text in ["", "{", "[]", "null", r#"{"format":"etwas anderes"}"#, r#"{"entries":"kaputt"}"#] {
            assert!(parse_list(text, "l1").is_err(), "{text:?} sollte ein Fehler sein");
        }
        let l = parse_list(r#"{"name":"X","entries":[{"path":"/a.mp3","duration_secs":-3,"deck":9},{"path":""}]}"#, "l1").unwrap();
        assert_eq!(l.entries.len(), 1);
        assert_eq!((l.entries[0].duration_secs, l.entries[0].deck), (0.0, None));
        assert!(parse_index("{").is_err());

        // Baum mit unbekannter Playlist, doppelter Kennung und ungültiger Kennung; eine Playlist fehlt im Baum
        let mut s = SavedLists::default();
        for id in ["l1", "l2", "l3"] {
            s.lists.insert(id.into(), SavedList { id: id.into(), name: id.into(), ..Default::default() });
        }
        s.tree = parse_index(
            r#"{"tree":[{"type":"folder","id":"f1","name":"A","children":[{"type":"list","id":"l1"},{"type":"list","id":"weg"}]},
                {"type":"list","id":"l1"},{"type":"list","id":"../x"},{"type":"list","id":"l2"}]}"#,
        )
        .unwrap()
        .0;
        s.repair();
        assert_eq!(s.lists_in("f1"), ["l1"]);
        assert_eq!(s.all_lists(), ["l1", "l2", "l3"]);
        assert!(s.index_dirty);
    }

    #[test]
    fn merkliste_stays_out_of_the_tree() {
        let mut s = SavedLists::default();
        s.ensure_merkliste();
        s.repair();
        assert!(s.tree().is_empty());
        s.insert(MERKLISTE, None, vec![entry("/a")]);
        assert!(s.contains(MERKLISTE, std::path::Path::new("/a")));
        s.delete(MERKLISTE);
        s.rename(MERKLISTE, "Anders");
        assert!(!s.move_node(MERKLISTE, None, None));
        assert_eq!(s.list(MERKLISTE).unwrap().name, "Merkliste");
        s.clear(MERKLISTE);
        assert!(s.list(MERKLISTE).unwrap().entries.is_empty());
    }

    #[test]
    fn round_trip() {
        let mut e = entry("/Musik/a.mp3");
        e.deck = Some(1);
        e.fade = Some(crate::fadewerk::TrackFade { fade_in: Some(crate::fadewerk::Region { start: 1.0, end: 4.0 }), fade_out: None });
        let l = SavedList { id: "l1".into(), name: "Feier".into(), note: "ab 20 Uhr".into(), set: true, entries: vec![e], smart: None };
        assert_eq!(parse_list(&list_json(&l), "l1").unwrap(), l);
        let mut search = crate::search::AdvancedSearch::default();
        search.genre = "Rock".into();
        search.year = ("1980".into(), "1989".into());
        let smart = Smart { folders: vec!["/Musik".into()], search, filter: "live".into(), sort: Some(("bpm".into(), true)) };
        let l = SavedList { id: "l2".into(), name: "80er Rock".into(), smart: Some(smart), ..Default::default() };
        assert_eq!(parse_list(&list_json(&l), "l2").unwrap(), l);
    }
}
