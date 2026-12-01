// SPDX-License-Identifier: GPL-3.0-or-later
//! Ordnerbrowser: Ordner anklicken, Titel sind sofort da. Kein Einlesen in eine Datenbank.

use std::borrow::Cow;
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

use eframe::egui::{self, Button, CursorIcon, Key, Rect, RichText, Sense, pos2, vec2};
use egui_extras::{Column, TableBuilder};
use fw_library::{Camelot, SCAN_LIMIT, TrackMeta, is_system_dir, list_dir};

use crate::deck_ui::fmt_time;
use crate::history::{Entry, ExportFormat, History};
use crate::playlist::DragItem;
use crate::search::{AdvancedSearch, Field};
use crate::keynav::KeyList;
use crate::selection::Selection;
use crate::i18n::{count_tracks, tr, trf};
use crate::theme;
use crate::fonts;
use crate::saved_lists::SavedLists;

pub mod saved;

pub enum BrowserAction {
    /// Hinten an die Playlist anhängen.
    Add { list: usize, paths: Vec<PathBuf> },
    /// Direkt hinter den geladenen Titel einreihen.
    AddNext { list: usize, paths: Vec<PathBuf> },
    /// In zufälliger Reihenfolge anhängen.
    AddShuffled { list: usize, paths: Vec<PathBuf> },
    /// Abwechselnd auf beide Playlists verteilen.
    Distribute(Vec<PathBuf>),
    LoadDeck { deck: usize, path: PathBuf },
    /// Im Finder (Explorer, Dateimanager) zeigen.
    Reveal(PathBuf),
    /// Fenster „Titelinfo & Tags“ öffnen.
    EditTags(PathBuf),
    /// Titel bewerten (0 = Bewertung entfernen).
    Rate { paths: Vec<PathBuf>, stars: u8 },
    /// Beliebtheit dieser Titel bei ListenBrainz abfragen bzw. die Abfrage stoppen.
    Popularity(Vec<PathBuf>),
    StopPopularity,
    /// Der Nutzer hat die Breite des Ordnerbaums geändert.
    TreeWidth(f32),
    /// Höhe des Ordnerbaums, wenn er über der Titelliste steht (Browser rechts).
    TreeHeight(f32),
    /// Ordner in Spalten statt als Baum zeigen.
    FolderColumns(bool),
    /// Anteil der Spalten an der Breite, wenn der Browser unten steht (0 = Standard).
    ColumnsShare(f32),
    /// Erweiterte Suche zum Speichern: „Suchfilter merken“ an/aus, „Doppelte Titel ausblenden“,
    /// „Nur ganze Wörter“ und die Suche (leer, wenn nicht gemerkt).
    SearchMemory(bool, bool, bool, Box<AdvancedSearch>),
    /// Sichtbare Spalten der Titelliste oder ihre Breiten haben sich geändert (Schlüssel, Breiten je Schlüssel).
    TrackColumns(Vec<String>, Vec<(String, f32)>),
    /// Sortierung der Titelliste (Spaltenschlüssel, absteigend) oder `None` = Reihenfolge der Ordner bzw. Historie.
    TrackSort(Option<(String, bool)>),
    /// Laufende Suche abbrechen.
    StopScan,
    /// BPM und Tonart im Hintergrund ermitteln. Ohne `force` nur für Titel, denen eines davon fehlt (Tag oder gemerkt).
    Analyze { paths: Vec<PathBuf>, force: bool },
    /// Wartende Analysen verwerfen.
    StopBpm,
    /// Fenster „Tags online ergänzen“ aus dem Hintergrund zurückholen bzw. die Erkennung dort stoppen.
    ShowTagBatch,
    StopTagBatch,
    /// Tags dieser Titel online ergänzen (Fenster mit Übersicht).
    OnlineTags(Vec<PathBuf>),
    /// Gemerkte Einstellungen „Mit Unterordnern“ je Ordner (nur Abweichungen vom Standard).
    FolderRecursion(Vec<(PathBuf, bool)>),
    /// Historie: Tag umbenennen, löschen, exportieren; Einträge entfernen; Datei importieren.
    HistoryRename { date: String, name: String },
    HistoryDelete(String),
    HistoryExport { date: String, format: ExportFormat },
    HistoryRemove { date: String, slots: Vec<usize> },
    /// Playlists A und B wieder so füllen, wie an diesem Tag gespielt wurde.
    HistoryRestore(String),
    HistoryImport,
    /// Gespeicherte Playlists: neue Playlist bzw. neuer Ordner (in einem Ordner, `None` = oberste Ebene).
    SavedNewList(Option<String>),
    SavedNewFolder(Option<String>),
    SavedRename { id: String, name: String },
    /// Playlist oder Ordner löschen (mit Rückfrage).
    SavedDelete(String),
    /// Eintrag im Baum verschieben: in einen Ordner (`None` = oberste Ebene), vor `before` oder ans Ende.
    SavedMove { id: String, folder: Option<String>, before: Option<String> },
    /// Gezogene Titel in eine gespeicherte Playlist aufnehmen, vor der Stelle `at` (`None` = ans Ende).
    SavedDrop { id: String, item: DragItem, at: Option<usize> },
    SavedRemove { id: String, slots: Vec<usize> },
    /// Einträge innerhalb der Playlist verschieben, vor die Stelle `before`.
    SavedReorder { id: String, slots: Vec<usize>, before: usize },
    /// Gespeicherte Playlist auf Playlist A/B bringen.
    SavedLoad { id: String, how: SavedLoad },
    /// Notiz einer Kiste geändert.
    SavedNote { id: String, note: String },
    /// Alle Titel aus einer Kiste entfernen (Merkliste leeren).
    SavedClear(String),
    /// Kiste als Datei exportieren bzw. samt Musikdateien in einen Ordner kopieren.
    SavedExport { id: String, format: ExportFormat },
    SavedExportFiles(String),
    /// Kisten aus Dateien importieren, in diesen Ordner (`None` = oberste Ebene).
    SavedImport(Option<String>),
    /// Jetzige Ansicht (Ordner, Filter, Sortierung) als intelligente Kiste speichern bzw. in eine übernehmen.
    SmartSave(Box<crate::saved_lists::Smart>, String),
    SmartUpdate { id: String, smart: Box<crate::saved_lists::Smart> },
    /// Gefundene Titel einer intelligenten Kiste auf Playlist A/B bringen bzw. als feste Kiste speichern.
    SmartLoad { name: String, paths: Vec<PathBuf>, how: SavedLoad },
    SmartFreeze { name: String, paths: Vec<PathBuf> },
    /// Titel in eine gespeicherte Playlist aufnehmen (`None` = in eine neue).
    SavedAddPaths { id: Option<String>, paths: Vec<PathBuf> },
    /// Historie-Tag als gespeicherte Playlist bzw. (`set`) als Set mit den Seiten von damals.
    HistorySaveAs { date: String, set: bool },
    Preview(PathBuf),
    StopPreview,
    PreviewSeek(f64),
    NeedMeta(PathBuf),
    /// Tags einer sichtbaren Zeile, vor allen anderen.
    ShowMeta(PathBuf),
    AddRoot,
    RemoveRoot(PathBuf),
    OpenSettings,
    /// Browser zwischen unten und rechts umsetzen.
    ToggleSide,
    /// Browser in ein eigenes Fenster ausklinken (`true`) oder zurückholen.
    Detach(bool),
    /// Im eigenen Fenster: Ordner links neben den Titeln (`true`) oder darüber.
    TreeLeft(bool),
}

/// Wie eine gespeicherte Playlist auf Playlist A/B kommt. `replace` = die Playlist(s) vorher leeren
/// (ein laufender Titel bleibt).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum SavedLoad {
    Append(usize),
    Replace(usize),
    /// Abwechselnd auf A und B.
    Distribute { replace: bool },
    /// Set: jeder Titel auf seine Seite.
    Set { replace: bool },
}

/// So viele zuletzt befüllte Kisten stehen oben im Menü „Zu Plattenkiste hinzufügen“.
const RECENT_IN_MENU: usize = 5;

/// Untermenü „Zu Plattenkiste hinzufügen“: alle Kisten wie im Baum (Ordner als Untermenüs), darüber die
/// zuletzt befüllten, darunter „Neue Kiste …“. Liefert das Ziel, `Some(None)` = neue Kiste.
pub fn add_to_saved_menu(ui: &mut egui::Ui, saved: &SavedLists) -> Option<Option<String>> {
    let mut pick = None;
    ui.menu_button(tr("Zu Plattenkiste hinzufügen"), |ui| {
        // Abkürzung zu den zuletzt befüllten, nur wenn Kisten in Ordnern stecken (sonst steht ohnehin alles hier)
        let nested = saved.tree().iter().any(|n| matches!(n, crate::saved_lists::Node::Folder { .. }));
        let recent = saved.recent_targets(RECENT_IN_MENU);
        if nested && !recent.is_empty() {
            ui.label(RichText::new(tr("Zuletzt")).size(11.0).color(theme::faint()));
            for (id, label) in &recent {
                if ui.button(label).clicked() {
                    pick = Some(Some(id.clone()));
                }
            }
            ui.separator();
        }
        if let Some(l) = saved.list(crate::saved_lists::MERKLISTE)
            && ui.button(format!("{} {}", saved::icon(l), saved::list_label(l))).on_hover_text(tr("Auch mit der Taste M")).clicked()
        {
            pick = Some(Some(l.id.clone()));
        }
        saved::crate_menu(ui, saved, saved.tree(), &mut pick);
        ui.separator();
        if ui.button(tr("Neue Kiste …")).on_hover_text(tr("Legt unter „Plattenkisten“ eine neue Kiste mit diesen Titeln an")).clicked() {
            pick = Some(None);
        }
    });
    if pick.is_some() {
        ui.close();
    }
    pick
}

/// Spalten der Titelliste mit veränderbarer Breite. Der Titel ist immer da, die übrigen sind wählbar;
/// Vorhören, Nummer und die A/B-Tasten haben eine feste Breite. Reihenfolge hier = Reihenfolge in der Tabelle.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum TrackColumn {
    Title,
    Artist,
    Album,
    Genre,
    Year,
    Comment,
    Subfolder,
    FileName,
    Format,
    Rating,
    Popularity,
    Plays,
    Bpm,
    Key,
    Time,
}

impl TrackColumn {
    pub const ALL: [Self; 14] = [
        Self::Artist,
        Self::Album,
        Self::Genre,
        Self::Year,
        Self::Comment,
        Self::Subfolder,
        Self::FileName,
        Self::Format,
        Self::Rating,
        Self::Popularity,
        Self::Plays,
        Self::Bpm,
        Self::Key,
        Self::Time,
    ];
    pub const DEFAULT: [Self; 6] = [Self::Artist, Self::Subfolder, Self::Rating, Self::Bpm, Self::Key, Self::Time];

    /// Schlüssel in den Einstellungen (bleibt stabil, auch wenn sich die Anzeige ändert).
    pub fn key(self) -> &'static str {
        match self {
            Self::Title => "title",
            Self::Artist => "artist",
            Self::Album => "album",
            Self::Genre => "genre",
            Self::Year => "year",
            Self::Comment => "comment",
            Self::Subfolder => "subfolder",
            Self::FileName => "file",
            Self::Format => "format",
            Self::Rating => "rating",
            Self::Popularity => "popularity",
            Self::Plays => "plays",
            Self::Bpm => "bpm",
            Self::Key => "key",
            Self::Time => "time",
        }
    }

    pub fn from_key(key: &str) -> Option<Self> {
        std::iter::once(Self::Title).chain(Self::ALL).find(|c| c.key() == key)
    }

    /// Anzeigename (deutscher Schlüssel für `tr`).
    pub fn name(self) -> &'static str {
        match self {
            Self::Title => "Titel",
            Self::Artist => "Interpret",
            Self::Album => "Album",
            Self::Genre => "Genre",
            Self::Year => "Jahr",
            Self::Comment => "Kommentar",
            Self::Subfolder => "Unterordner",
            Self::FileName => "Dateiname",
            Self::Format => "Format",
            Self::Rating => "Bewertung",
            Self::Popularity => "Beliebtheit",
            Self::Plays => "Gespielt",
            Self::Bpm => "BPM",
            Self::Key => "Tonart",
            Self::Time => "Zeit",
        }
    }

    /// Hängt der Wert der Spalte von den Tags ab (sonst reicht der Pfad)?
    fn needs_tags(self) -> bool {
        !matches!(self, Self::Subfolder | Self::FileName | Self::Format | Self::Plays)
    }

    fn default_width(self) -> f32 {
        match self {
            Self::Title => 300.0,
            Self::Artist | Self::Album | Self::Comment => 180.0,
            Self::Genre => 110.0,
            Self::Subfolder | Self::FileName => 200.0,
            Self::Year | Self::Format | Self::Bpm | Self::Key => 52.0,
            Self::Rating => 84.0,
            Self::Popularity => 90.0,
            Self::Plays => 64.0,
            Self::Time => 48.0,
        }
    }

    fn min_width(self) -> f32 {
        match self {
            Self::Title => 120.0,
            Self::Year | Self::Format | Self::Bpm | Self::Key | Self::Time | Self::Plays => 36.0,
            Self::Rating => 70.0,
            Self::Popularity => 50.0,
            _ => 60.0,
        }
    }
}

pub struct BrowserCtx<'a> {
    pub metas: &'a HashMap<PathBuf, TrackMeta>,
    pub bpms: &'a HashMap<PathBuf, f32>,
    /// Eigene Bewertungen (Bewertungen aus Tags stehen in `metas`).
    pub ratings: &'a crate::ratings::Ratings,
    /// Wie oft jeder Titel laut Historie gespielt wurde.
    pub plays: &'a HashMap<PathBuf, u32>,
    /// Beliebtheit bei ListenBrainz (gemerkt je Interpret) und laufende Abfrage.
    pub popularity: &'a crate::popularity::Popularity,
    /// Ermittelte Tonarten (`None` = unsicher); Tonarten aus Tags stehen in `metas`.
    pub keys: &'a HashMap<PathBuf, Option<Camelot>>,
    /// Laufende Analyse: (fertig, gesamt).
    pub bpm_progress: Option<(usize, usize)>,
    /// „Tags online ergänzen“ läuft im Hintergrund.
    pub tag_batch: Option<crate::tag_batch::BatchStatus>,
    pub preview: Option<&'a Path>,
    pub preview_pos: f64,
    pub preview_dur: f64,
    /// Spielt Player A bzw. B gerade? Dann lässt er sich nicht neu laden.
    pub deck_playing: [bool; 2],
    /// Steht der Browser rechts neben den Playern? Und ist das Fenster breit genug dafür?
    pub side: bool,
    pub side_possible: bool,
    /// Kompakte Ansicht: Der Browser gleitet über die Oberfläche; Einstellungen und Vollbild stehen schon in der
    /// Leiste daneben, unten/rechts gibt es nicht.
    pub compact: bool,
    /// Läuft der Browser in einem eigenen Fenster?
    pub detached: bool,
    pub history: &'a History,
    pub saved: &'a SavedLists,
    /// Ein Import oder Export von Kisten läuft gerade.
    pub crate_busy: bool,
    /// Ein Import der Historie läuft gerade.
    pub importing: bool,
    /// Zählt jede Änderung an `metas` und `bpms`, damit die Titelliste weiß, wann sie neu filtern muss.
    pub data_gen: u64,
}

/// Wie oft die Titelliste höchstens neu gefiltert und sortiert wird, solange nur Tags und BPM
/// nachkommen (beim Einlesen großer Ordner kommen sie in fast jedem Bild).
const LIST_REBUILD_SECS: f64 = 0.5;
/// Bis zu so vielen Titeln werden beim Öffnen eines Ordners alle Tags gelesen, damit die Gesamtdauer stimmt.
const ALL_TAGS_LIMIT: usize = 2000;

/// Fertig gefilterte und sortierte Titelliste samt Angaben, die sonst jedes Bild alle Titel durchgehen müssten.
/// Neu berechnet nur, wenn sich Ordner, Suche, Sortierung oder (gedrosselt) Tags/BPM ändern.
struct ListData {
    rows: Vec<Row>,
    /// Pfade der abspielbaren Zeilen (in der Historie ohne fehlende Dateien).
    paths: Vec<PathBuf>,
    total_secs: f64,
    /// Für manche Titel ist die Länge noch nicht bekannt (Tags nicht gelesen): dann keine Gesamtdauer zeigen.
    duration_unknown: bool,
    has_subfolders: bool,
    hidden_dups: usize,
    /// Titel der Liste ohne bekannte BPM.
    missing_analysis: usize,
}

struct ListCache {
    /// Fingerabdruck von Ordnern, Suche, Sortierung und Titelbestand.
    key: u64,
    data_gen: u64,
    built_at: f64,
    data: std::rc::Rc<ListData>,
}

/// Zeile der Titelliste. In der Historie kann derselbe Titel mehrmals vorkommen, deshalb zählt neben dem
/// Pfad die Stelle im Tag (`slot`); im Ordner ist sie immer 0.
#[derive(Clone, PartialEq, Eq, Hash, Debug)]
struct Row {
    path: PathBuf,
    slot: usize,
}

/// Gewählter virtueller Ordner statt echter Ordner: die Historie (Hinweis) oder ein Tag darin,
/// „Playlists“ selbst, ein Ordner darin oder eine gespeicherte Playlist.
#[derive(Clone, PartialEq, Debug)]
enum HistView {
    Root,
    Day(String),
    SavedRoot,
    SavedFolder(String),
    SavedList(String),
}

impl HistView {
    fn is_history(&self) -> bool {
        matches!(self, Self::Root | Self::Day(_))
    }
}

/// Virtuelle Titelliste: ein Tag der Historie oder eine gespeicherte Playlist.
struct VList<'a> {
    label: String,
    entries: &'a [Entry],
    kind: VKind<'a>,
    /// Gespeichertes Set: jeder Titel gehört zu A oder B.
    set: bool,
}

impl VList<'_> {
    fn day(&self) -> Option<&str> {
        match self.kind {
            VKind::Day(d) => Some(d),
            VKind::Saved(_) => None,
        }
    }

    fn saved(&self) -> Option<&str> {
        match self.kind {
            VKind::Saved(id) => Some(id),
            VKind::Day(_) => None,
        }
    }
}

#[derive(Clone, Copy)]
enum VKind<'a> {
    Day(&'a str),
    Saved(&'a str),
}

impl VKind<'_> {
    fn id(&self) -> (u8, &str) {
        match self {
            Self::Day(d) => (0, d),
            Self::Saved(id) => (1, id),
        }
    }

    fn owned(&self) -> Remove {
        match self {
            Self::Day(d) => Remove::Day(d.to_string(), Vec::new()),
            Self::Saved(id) => Remove::Saved(id.to_string(), Vec::new()),
        }
    }
}

/// Einträge aus der Historie bzw. einer gespeicherten Playlist entfernen (Stellen in der Liste).
#[derive(Clone)]
enum Remove {
    Day(String, Vec<usize>),
    Saved(String, Vec<usize>),
}

impl Remove {
    fn with(&self, slots: Vec<usize>) -> Self {
        match self {
            Self::Day(d, _) => Self::Day(d.clone(), slots),
            Self::Saved(id, _) => Self::Saved(id.clone(), slots),
        }
    }
}

/// Angaben zu einem Titel: gelesene Tags, sonst die in der Historie gemerkten, sonst aus dem Dateinamen.
fn meta_for<'a>(metas: &'a HashMap<PathBuf, TrackMeta>, path: &Path, entry: Option<&Entry>) -> Cow<'a, TrackMeta> {
    if let Some(m) = metas.get(path) {
        return Cow::Borrowed(m);
    }
    let mut m = TrackMeta::from_filename(path);
    if let Some(e) = entry {
        if !e.title.is_empty() {
            m.title = e.title.clone();
            m.artist = e.artist.clone();
        }
        m.album = e.album.clone();
        m.duration_secs = e.duration_secs;
    }
    Cow::Owned(m)
}

/// Was ein Ordner-Kontextmenü mit allen Titeln der ausgewählten Ordner macht. Läuft die Suche
/// noch, wird die Aktion vorgemerkt und ausgeführt, sobald alle Titel gefunden sind.
#[derive(Clone, Copy)]
enum FolderOp {
    Add(usize),
    Shuffled(usize),
    Distribute,
    /// BPM und Tonart aller Titel ermitteln, denen eines davon fehlt.
    Analyze,
    /// Tags online ergänzen.
    OnlineTags,
    /// Beliebtheit bei ListenBrainz abfragen.
    Popularity,
}

/// Breite des Ordnerbaums ohne gespeicherten Wert und Grenzen beim Ziehen.
pub const DEFAULT_TREE_W: f32 = 250.0;
/// Ab dieser Breite passt die Kopfzeile des Browsers in eine Zeile.
const HEADER_ONE_ROW_W: f32 = 1000.0;
/// Dasselbe in der kompakten Ansicht: Einstellungen, Vollbild und die Lage-Taste stehen in der Leiste,
/// der Hinweis „Live gelesen“ entfällt.
const HEADER_ONE_ROW_W_COMPACT: f32 = 700.0;
const TREE_MIN_W: f32 = 140.0;
/// Kleinste Höhe des Baums, wenn er über der Titelliste steht.
const TREE_MIN_H: f32 = 90.0;
/// Breite des Griffs zwischen Baum und Titelliste.
const SPLIT_W: f32 = 9.0;
/// Breite einer Spalte in der Spaltenansicht der Ordner: drei passen nebeneinander, in diesen Grenzen.
const FOLDER_COL_W: std::ops::RangeInclusive<f32> = 140.0..=240.0;
/// Anteil der Spaltenansicht an der Breite, wenn der Browser unten steht (Rest: Titelliste).
const DEFAULT_COLUMNS_SHARE: f32 = 0.4;

/// Ein Einstiegspunkt im Ordnerbaum.
#[derive(Clone)]
struct Root {
    /// Fester Name (übersetzt angezeigt) oder `None` für den Ordnernamen.
    label: Option<&'static str>,
    path: PathBuf,
    /// Vom Nutzer hinzugefügt: wird gespeichert und lässt sich wieder entfernen.
    user: bool,
    /// Gerade nicht erreichbar (Netzwerkfreigabe noch nicht eingehängt, Platte abgezogen): bleibt ausgegraut im
    /// Baum und erscheint wieder, sobald sie da ist (siehe [`RootWatch`]).
    offline: bool,
}

impl Root {
    fn name(&self) -> String {
        match self.label {
            Some(l) => tr(l).to_owned(),
            None => dir_name(&self.path),
        }
    }
}

pub struct Browser {
    roots: Vec<Root>,
    /// Prüft im Hintergrund, ob die eigenen Ordner erreichbar sind.
    watch: RootWatch,
    /// Ausgewählte Ordner (⌘/Strg-Klick wählt mehrere); ihre Titel stehen zusammen in der Liste.
    selected: Vec<PathBuf>,
    /// Alle Titel in den Ordnern und ihren Unterordnern, kommen nach und nach aus der Hintergrundsuche.
    tracks: Vec<PathBuf>,
    /// `tracks` kommt aus dem Ordner-Cache; die Live-Suche sammelt in `live` und ersetzt die Liste am Ende.
    prefilled: bool,
    live: Vec<PathBuf>,
    /// Höhe des Baums über der Titelliste (Browser rechts) in Punkten, 0 = automatisch.
    pub tree_height: f32,
    /// Ordner in Spalten statt als Baum.
    pub folder_columns: bool,
    /// Anteil der Spalten an der Breite, wenn der Browser unten steht, 0 = [`DEFAULT_COLUMNS_SHARE`].
    pub columns_share: f32,
    /// Wurzel, unter der die Spaltenansicht die Ordnerkette zeigt (Wurzeln können ineinander liegen).
    col_root: Option<PathBuf>,
    /// Zuletzt gezeigte Kette der Spaltenansicht (gewählter Ordner, Historie); ändert sie sich, wird mitgescrollt.
    col_seen: Option<(Option<PathBuf>, Option<HistView>)>,
    /// Ausgewählte Titel in der Liste.
    picked: Selection<Row>,
    /// Statt der Ordner ist die Historie gewählt.
    hist: Option<HistView>,
    /// Gibt es die Datei eines Historien-Eintrags noch? Einmal geprüft, bis zum Aktualisieren.
    exists: HashMap<PathBuf, bool>,
    /// Tag, der gerade umbenannt wird: (Datum, Eingabe, Feld noch fokussieren).
    renaming: Option<(String, String, bool)>,
    /// Den Ordner „Historie“ im Baum aufklappen (ein Tag wurde von außen geöffnet).
    expand_history: bool,
    /// Gespeicherte Playlist oder Ordner, der gerade umbenannt wird: (Kennung, Eingabe, Feld noch fokussieren).
    saved_renaming: Option<(String, String, bool)>,
    /// „Playlists“ und die Ordner bis zu dieser Kennung im Baum aufklappen (etwas wurde von außen geöffnet).
    saved_expand: Option<String>,
    /// Sichtbarer Bereich der Tabellenzeilen im letzten Bild (Rahmen ziehen: Rand zum Mitscrollen).
    rows_clip: Rect,
    /// Geöffnete intelligente Kiste: (Kennung, Name, gespeicherte Ansicht). Verlässt der Nutzer die Ansicht
    /// (anderer Ordner, Historie, Kiste), kommen Suchfilter und Sortierung von davor zurück (`smart_prev`).
    smart_open: Option<(String, String, crate::saved_lists::Smart)>,
    smart_prev: Option<(AdvancedSearch, Option<(TrackColumn, bool)>)>,
    /// Wartet darauf, dass Suche und Tags fertig sind: dann gehen die gefundenen Titel raus (mit Startzeit).
    smart_op: Option<(saved::SmartOp, f64)>,
    /// Notiz einer Kiste, die gerade bearbeitet wird: (Kennung, Eingabe, Feld noch fokussieren).
    note_edit: Option<(String, String, bool)>,
    /// Titel werden aus dieser gespeicherten Playlist gezogen (Kennung, Stellen): Ablegen in derselben = umsortieren.
    saved_drag: Option<(String, Vec<usize>)>,
    /// Ordner-Aktion, die auf das Ende der Suche wartet.
    queued: Option<FolderOp>,
    tree_width: f32,
    /// Sichtbare wählbare Spalten der Titelliste, in der Reihenfolge von [`TrackColumn::ALL`].
    columns: Vec<TrackColumn>,
    /// Von außen geänderte Spalten, noch zu speichern ([`Self::show_column`]).
    columns_pending: bool,
    /// Vom Nutzer gezogene Spaltenbreiten; fehlt eine, gilt [`TrackColumn::default_width`].
    widths: HashMap<TrackColumn, f32>,
    /// Wird erhöht, wenn die Breiten zurückgesetzt werden; egui merkt sich die Tabelle sonst weiter.
    table_gen: u32,
    /// Sortierung per Klick auf den Spaltenkopf: (Spalte, absteigend).
    sort: Option<(TrackColumn, bool)>,
    /// Zuletzt berechnete Reihenfolge (Fingerabdruck von Zeilen, Sortierung und Tags; Stellen in der Liste).
    list_cache: Option<ListCache>,
    /// Zählt Änderungen an `tracks` (für den Fingerabdruck der Titelliste).
    tracks_gen: u64,
    /// Entwicklerschalter `FW_SELECT`: wählt zum Prüfen einige Titel aus.
    pub demo_select: bool,
    /// Entwicklerschalter `FW_BPM`: ermittelt einmal die fehlenden BPM des geöffneten Ordners.
    pub demo_bpm: bool,
    scanning: bool,
    /// Laufende Suche: geschätzter erledigter Anteil, Startzeit, Titelzahl der gemerkten Liste (0 = keine)
    /// und die zuletzt gezeigte Restzeit (wird höchstens einmal je Sekunde neu gerechnet, sonst flackert sie).
    scan_progress: f32,
    scan_started: Option<std::time::Instant>,
    scan_expected: usize,
    scan_eta: Option<(std::time::Instant, f32)>,
    limited: bool,
    scan_token: u64,
    pending_scan: Option<Vec<(PathBuf, bool)>>,
    error: Option<String>,
    filter: String,
    /// Für so viele Titel (von vorn) wurden die Tags für die Suche schon angefordert. Die Hintergrundsuche
    /// liefert Titel nach und nach, die später eintreffenden werden nachgefordert.
    meta_requested_upto: usize,
    subdirs: HashMap<PathBuf, Vec<PathBuf>>,
    /// „Mit Unterordnern“ je Ordner, nur wo der Nutzer vom Standard abweicht (siehe [`default_recursive`]).
    recursion: HashMap<PathBuf, bool>,
    /// Der Nutzer hat die Suche angehalten.
    stopped: bool,
    /// Erweiterte Suche (Lupe neben dem Suchfeld, ⇧⌘F); filtert die Titelliste zusätzlich zur Schnellsuche.
    adv: AdvancedSearch,
    adv_open: bool,
    /// Breiten von Angaben und Tasten über der Titelliste im letzten Bild (für den Umbruch).
    head_widths: (f32, f32),
    /// Beim Öffnen das erste Feld fokussieren.
    adv_focus: bool,
    /// Oberkante des Browsers: das Suchfenster geht mittig über den Playern darüber auf.
    players_bottom: f32,
    /// Suche beim Schließen und Beenden behalten.
    remember: bool,
    /// Beim Suchen jeden Titel nur einmal zeigen (Kopien in anderen Ordnern ausblenden).
    hide_duplicates: bool,
    /// Textfelder der erweiterten Suche treffen nur ganze Wörter („Cro“ nicht in „Crosby“).
    whole_words: bool,
    /// Zuletzt gemeldeter Stand (`remember`, `hide_duplicates`, `whole_words`, Suche), um Änderungen zum Speichern zu erkennen.
    reported: (bool, bool, bool, AdvancedSearch),
}

impl Browser {
    /// `user_roots` sind gespeicherte, vom Nutzer hinzugefügte Ordner, `tree_width` die gespeicherte
    /// Breite des Ordnerbaums (0 = Standard).
    pub fn new(start_dir: Option<PathBuf>, user_roots: &[PathBuf], tree_width: f32, recursion: &[(PathBuf, bool)]) -> Self {
        let mut roots = Vec::new();
        let fixed = |label, path| Root { label: Some(label), path, user: false, offline: false };
        if let Some(m) = dirs::audio_dir() {
            roots.push(fixed("Musik", m));
        }
        if let Some(h) = dirs::home_dir() {
            roots.push(fixed("Benutzerordner", h));
        }
        if cfg!(target_os = "macos") {
            roots.push(fixed("Laufwerke", PathBuf::from("/Volumes")));
        } else if cfg!(target_os = "linux") {
            roots.push(fixed("Laufwerke", PathBuf::from("/media")));
        }
        for p in user_roots {
            // Doppelt gespeichert (ältere Versionen, siehe `BrowserAction::AddRoot`): nur einmal zeigen
            if !roots.iter().any(|r| r.user && r.path == *p) {
                roots.push(Root { label: None, path: p.clone(), user: true, offline: !p.is_dir() });
            }
        }
        let watch = RootWatch::start(roots.iter().filter(|r| r.user).map(|r| r.path.clone()).collect());
        let mut b = Self {
            roots,
            watch,
            selected: Vec::new(),
            tracks: Vec::new(),
            prefilled: false,
            live: Vec::new(),
            picked: Selection::default(),
            hist: None,
            exists: HashMap::new(),
            renaming: None,
            expand_history: false,
            saved_renaming: None,
            saved_expand: None,
            saved_drag: None,
            note_edit: None,
            smart_open: None,
            smart_prev: None,
            smart_op: None,
            rows_clip: Rect::NOTHING,
            queued: None,
            tree_width: if tree_width > 0.0 { tree_width } else { DEFAULT_TREE_W },
            tree_height: 0.0,
            folder_columns: false,
            columns_share: 0.0,
            col_root: None,
            col_seen: None,
            columns: TrackColumn::DEFAULT.to_vec(),
            columns_pending: false,
            widths: HashMap::new(),
            table_gen: 0,
            sort: None,
            list_cache: None,
            tracks_gen: 0,
            demo_select: false,
            demo_bpm: false,
            scanning: false,
            scan_progress: 0.0,
            scan_started: None,
            scan_expected: 0,
            scan_eta: None,
            limited: false,
            scan_token: 0,
            pending_scan: None,
            error: None,
            filter: String::new(),
            meta_requested_upto: 0,
            subdirs: HashMap::new(),
            recursion: recursion.iter().cloned().collect(),
            stopped: false,
            adv: AdvancedSearch::default(),
            adv_open: false,
            head_widths: (0.0, 0.0),
            adv_focus: false,
            players_bottom: 0.0,
            remember: true,
            hide_duplicates: true,
            whole_words: false,
            reported: (true, true, false, AdvancedSearch::default()),
        };
        match start_dir {
            Some(dir) => {
                b.add_root(dir);
            }
            None => {
                if let Some(first) = b.roots.iter().find(|r| r.user && !r.offline).or(b.roots.first()).map(|r| r.path.clone()) {
                    b.open(first);
                }
            }
        }
        b
    }

    /// Übernimmt die gespeicherten Spalten der Titelliste (unbekannte Schlüssel fallen heraus).
    pub fn set_columns(&mut self, visible: &[String], widths: &[(String, f32)]) {
        let visible: Vec<TrackColumn> = visible.iter().filter_map(|k| TrackColumn::from_key(k)).collect();
        self.columns = TrackColumn::ALL.into_iter().filter(|c| visible.contains(c)).collect();
        // Der Titel ist immer da und steht nicht in der Auswahl
        self.widths = widths
            .iter()
            .filter_map(|(k, w)| Some((TrackColumn::from_key(k)?, *w)))
            .filter(|(_, w)| w.is_finite() && *w > 0.0)
            .collect();
    }

    /// Übernimmt die gespeicherte Sortierung der Titelliste.
    pub fn set_sort(&mut self, sort: Option<&(String, bool)>) {
        self.sort = sort.and_then(|(k, desc)| Some((TrackColumn::from_key(k)?, *desc)));
    }

    /// Klick auf einen Spaltenkopf: aufsteigend, absteigend, dann wieder ungeordnet.
    fn click_sort(&mut self, c: Option<TrackColumn>, out: &mut Vec<BrowserAction>) {
        self.sort = match (c, self.sort) {
            (None, _) => None,
            (Some(c), Some((s, false))) if s == c => Some((c, true)),
            (Some(c), Some((s, true))) if s == c => None,
            (Some(c), _) => Some((c, false)),
        };
        if self.smart_open.is_none() {
            out.push(BrowserAction::TrackSort(self.sort.map(|(c, desc)| (c.key().to_owned(), desc))));
        }
    }

    fn width(&self, c: TrackColumn) -> f32 {
        self.widths.get(&c).copied().unwrap_or(c.default_width()).max(c.min_width())
    }

    /// Spalte einblenden (etwa nach einer Abfrage, deren Ergebnis dort steht); gemeldet wird beim nächsten Bild.
    pub fn show_column(&mut self, c: TrackColumn) {
        if !self.columns.contains(&c) {
            self.columns = TrackColumn::ALL.into_iter().filter(|x| *x == c || self.columns.contains(x)).collect();
            self.columns_pending = true;
        }
    }

    fn columns_changed(&self, out: &mut Vec<BrowserAction>) {
        let visible = self.columns.iter().map(|c| c.key().to_owned()).collect();
        let mut widths: Vec<(String, f32)> = self.widths.iter().map(|(c, w)| (c.key().to_owned(), w.round())).collect();
        widths.sort_by(|a, b| a.0.cmp(&b.0));
        out.push(BrowserAction::TrackColumns(visible, widths));
    }

    /// Auswahl der Spalten (Rechtsklick auf den Tabellenkopf oder Taste „Spalten“).
    fn columns_menu(&mut self, ui: &mut egui::Ui, out: &mut Vec<BrowserAction>) {
        ui.label(RichText::new(tr("Spalten anzeigen")).size(11.0).color(theme::faint()));
        let mut on = true;
        ui.add_enabled(false, egui::Checkbox::new(&mut on, tr("Titel")));
        for c in TrackColumn::ALL {
            let mut on = self.columns.contains(&c);
            if ui.checkbox(&mut on, tr(c.name())).changed() {
                self.columns = TrackColumn::ALL.into_iter().filter(|x| if *x == c { on } else { self.columns.contains(x) }).collect();
                self.columns_changed(out);
            }
        }
        ui.separator();
        if ui.add_enabled(!self.widths.is_empty(), Button::new(tr("Spaltenbreiten zurücksetzen"))).clicked() {
            self.widths.clear();
            self.table_gen += 1;
            self.columns_changed(out);
            ui.close();
        }
    }

    /// Leiste mit den aktiven Feldern der erweiterten Suche; ein Klick entfernt das Feld.
    fn filter_bar(&mut self, ui: &mut egui::Ui) {
        ui.horizontal_wrapped(|ui| {
            ui.label(RichText::new(tr("FILTER")).size(10.5).color(theme::faint()));
            let accent = theme::select_accent();
            let set: Vec<Field> = Field::ALL.into_iter().filter(|f| self.adv.is_set(*f)).collect();
            for f in set {
                let text = format!("{}: {}  ×", tr(f.name()), self.adv.summary(f));
                let b = Button::new(RichText::new(text).size(12.0).color(accent))
                    .fill(accent.gamma_multiply(0.10))
                    .stroke(egui::Stroke::new(1.0, accent.gamma_multiply(0.55)))
                    .corner_radius(10.0);
                if ui.add(b).on_hover_text(tr("Filter entfernen")).clicked() {
                    self.adv.clear(f);
                }
            }
            if ui.small_button(tr("Alle entfernen")).clicked() {
                self.adv = AdvancedSearch::default();
            }
            if !self.adv_open && ui.small_button(tr("Bearbeiten …")).clicked() {
                self.toggle_search();
            }
        });
    }

    /// Gespeicherte erweiterte Suche übernehmen.
    pub fn set_search_memory(&mut self, remember: bool, hide_duplicates: bool, whole_words: bool, search: &AdvancedSearch) {
        self.remember = remember;
        self.hide_duplicates = hide_duplicates;
        self.whole_words = whole_words;
        self.adv = if remember { search.clone() } else { AdvancedSearch::default() };
        self.reported = (self.remember, self.hide_duplicates, self.whole_words, self.adv.clone());
    }

    /// Entwicklerschalter `FW_SEARCH`: erweiterte Suche vorbelegt und offen.
    pub fn demo_search(&mut self, spec: &str) {
        self.adv = AdvancedSearch::from_dev_spec(spec);
        self.adv_open = true;
        self.adv_focus = true;
    }

    fn toggle_search(&mut self) {
        if self.adv_open {
            self.close_search();
        } else {
            self.adv_open = true;
            self.adv_focus = true;
        }
    }

    /// Ohne „Suchfilter merken“ endet die Suche mit dem Schließen des Fensters.
    fn close_search(&mut self) {
        self.adv_open = false;
        if !self.remember {
            self.adv = AdvancedSearch::default();
        }
    }

    /// Fenster der erweiterten Suche. Sperrt nichts: die Liste filtert schon beim Tippen.
    fn search_window(&mut self, ctx: &egui::Context) {
        if !self.adv_open {
            return;
        }
        let mut open = true;
        let mut close = false;
        let mut window = egui::Window::new(tr("Erweiterte Suche"))
            .id(egui::Id::new("erweiterte-suche"))
            .open(&mut open)
            .collapsible(false)
            .resizable(false)
            .pivot(egui::Align2::CENTER_CENTER);
        // Beim Öffnen immer mittig über den Playern, damit die gefilterte Liste frei bleibt; danach verschiebbar
        if self.adv_focus {
            let screen = ctx.content_rect();
            let bottom = if self.players_bottom > screen.top() { self.players_bottom } else { screen.bottom() };
            window = window.current_pos(egui::pos2(screen.center().x, (screen.top() + bottom) / 2.0));
        }
        window
            .frame(egui::Frame::window(&ctx.global_style()).fill(theme::panel()).inner_margin(egui::Margin::same(14)))
            .show(ctx, |ui| {
                ui.set_width(340.0);
                let mut focus = std::mem::take(&mut self.adv_focus);
                egui::Grid::new("erweiterte-suche-felder").num_columns(2).spacing(vec2(10.0, 8.0)).show(ui, |ui| {
                    for f in Field::ALL {
                        ui.label(RichText::new(tr(f.name())).color(theme::dim()));
                        match self.adv.range_mut(f) {
                            Some((from, to)) => {
                                ui.horizontal(|ui| {
                                    ui.add(egui::TextEdit::singleline(from).hint_text(tr("von")).desired_width(80.0));
                                    ui.label(RichText::new("–").color(theme::faint()));
                                    ui.add(egui::TextEdit::singleline(to).hint_text(tr("bis")).desired_width(80.0));
                                });
                            }
                            None => {
                                let r = ui.add(egui::TextEdit::singleline(self.adv.text_mut(f)).desired_width(240.0));
                                // Beim Öffnen gleich ins erste Feld tippen können
                                if std::mem::take(&mut focus) {
                                    r.request_focus();
                                }
                            }
                        }
                        ui.end_row();
                    }
                });
                ui.add_space(6.0);
                ui.label(
                    RichText::new(tr("Sucht in den gewählten Ordnern. Titel und Interpret stammen aus den Tags, fehlen sie, aus dem Dateinamen („Interpret - Titel“). Bei Jahr und BPM fallen Titel ohne Angabe heraus; BPM kennt FadeWerk DJ aus den Tags oder nach dem Laden in einen Player."))
                        .size(11.5)
                        .color(theme::faint()),
                );
                ui.add_space(4.0);
                ui.checkbox(&mut self.whole_words, tr("Nur ganze Wörter"))
                    .on_hover_text(tr("„Cro“ findet dann „Cro“ und „Cro & Bausa“, aber nicht „Crosby“ oder „Macro“. Gilt für alle Textfelder dieses Fensters."));
                ui.checkbox(&mut self.hide_duplicates, tr("Doppelte Titel ausblenden"))
                    .on_hover_text(tr("Liegt derselbe Titel mehrfach in den Ordnern (gleicher Interpret und Titel, fast gleich lang), zeigt die Suche nur das erste Exemplar."));
                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    if ui.add_enabled(!self.adv.is_empty(), Button::new(tr("Alles löschen"))).clicked() {
                        self.adv = AdvancedSearch::default();
                    }
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui.button(tr("Fertig")).clicked() {
                            close = true;
                        }
                        ui.add_space(6.0);
                        ui.checkbox(&mut self.remember, tr("Suchfilter merken"))
                            .on_hover_text(tr("Die Suchfilter bleiben nach dem Schließen des Fensters und nach einem Neustart erhalten."));
                    });
                });
            });
        if close || !open || ctx.input(|i| i.key_pressed(Key::Escape)) && ctx.memory(|m| m.focused().is_none()) {
            self.close_search();
        }
    }

    /// Fügt einen Ordner hinzu und öffnet ihn. `true`, wenn er neu in der Liste ist.
    pub fn add_root(&mut self, path: PathBuf) -> bool {
        let new = !self.roots.iter().any(|r| r.path == path);
        if new {
            self.roots.push(Root { label: None, path: path.clone(), user: true, offline: false });
        } else if let Some(r) = self.roots.iter_mut().find(|r| r.path == path && r.offline) {
            // Gerade ausgewählt, also erreichbar, auch wenn die Prüfung es noch nicht gemerkt hat
            r.offline = false;
            self.forget_dirs(&path);
        }
        self.watch.set_paths(self.roots.iter().filter(|r| r.user).map(|r| r.path.clone()).collect());
        self.open(path);
        new
    }

    pub fn remove_root(&mut self, path: &Path) {
        self.roots.retain(|r| !(r.user && r.path == path));
        self.watch.set_paths(self.roots.iter().filter(|r| r.user).map(|r| r.path.clone()).collect());
    }

    /// Übernimmt das Ergebnis der Hintergrundprüfung. Wird ein Ordner wieder erreichbar, liest der Baum ihn neu und
    /// eine schon gewählte Titelliste füllt sich.
    fn update_offline(&mut self) {
        let Some(up) = self.watch.take() else { return };
        let mut back = Vec::new();
        for r in self.roots.iter_mut().filter(|r| r.user) {
            let Some(&ok) = up.get(&r.path) else { continue };
            if r.offline == ok {
                r.offline = !ok;
                log::info!("Ordner {}: {}", r.path.display(), if ok { "wieder erreichbar" } else { "nicht erreichbar" });
                back.extend(ok.then(|| r.path.clone()));
            }
        }
        for path in back {
            self.forget_dirs(&path);
            if self.hist.is_none() && self.selected.iter().any(|s| s.starts_with(&path)) {
                let keep = std::mem::take(&mut self.picked);
                self.rescan();
                self.picked = keep;
            }
        }
    }

    /// Vergisst die gemerkten Unterordner unter `path` (waren leer, solange er fehlte).
    fn forget_dirs(&mut self, path: &Path) {
        self.subdirs.retain(|p, _| !p.starts_with(path));
    }

    /// Öffnet einen Ordner (und nur diesen). Die Titel samt Unterordnern sucht die Bibliothek im
    /// Hintergrund (siehe [`Self::take_pending_scan`]); sie erscheinen, sobald sie gefunden sind.
    pub fn open(&mut self, path: PathBuf) {
        self.note_root(&path);
        self.hist = None;
        self.selected = vec![path];
        self.filter.clear();
        self.rescan();
    }

    /// ⌘/Strg-Klick: Ordner zur Auswahl hinzufügen oder herausnehmen. Einer bleibt immer ausgewählt.
    fn toggle_folder(&mut self, path: &Path) {
        if self.hist.take().is_some() {
            self.open(path.to_path_buf());
            return;
        }
        if let Some(i) = self.selected.iter().position(|p| p == path) {
            if self.selected.len() == 1 {
                return;
            }
            self.selected.remove(i);
        } else {
            self.note_root(path);
            self.selected.push(path.to_path_buf());
        }
        self.rescan();
    }

    /// Wurde eine Wurzel gewählt, zeigt die Spaltenansicht die Ordner unter ihr (auch wenn eine andere
    /// Wurzel wie „Musik“ im Benutzerordner näher läge).
    fn note_root(&mut self, path: &Path) {
        if self.roots.iter().any(|r| r.path == path) {
            self.col_root = Some(path.to_path_buf());
        }
    }

    /// Liest Ordnerbaum und Titelliste neu ein (Taste „Aktualisieren“, ⌘R, F5).
    /// Die Auswahl in der Liste bleibt, soweit die Titel noch da sind.
    pub fn refresh(&mut self) {
        self.subdirs.clear();
        self.exists.clear();
        let keep = std::mem::take(&mut self.picked);
        self.rescan();
        self.picked = keep;
    }

    fn rescan(&mut self) {
        // Ergebnisse der bisherigen Suche ab sofort verwerfen, nicht erst ab `begin_scan` im nächsten Bild:
        // dazwischen kamen sonst noch Titel des alten Ordners an, beendeten die Suche scheinbar, und eine
        // vorgemerkte Ordner-Aktion (etwa „verteilen“ per Rechtsklick) lief mit den falschen Titeln
        self.scan_token = 0;
        self.tracks.clear();
        self.prefilled = false;
        self.live.clear();
        self.tracks_gen += 1;
        self.limited = false;
        self.picked.clear();
        self.queued = None;
        self.meta_requested_upto = 0;
        let mut readable = Vec::new();
        self.error = None;
        for path in &self.selected {
            match list_dir(path) {
                Ok(l) => {
                    self.subdirs.insert(path.clone(), l.dirs);
                    readable.push(path.clone());
                }
                Err(e) => {
                    self.error.get_or_insert_with(|| trf("{} lässt sich nicht lesen: {}", &[&path.display(), &e]));
                }
            }
        }
        self.stopped = false;
        // Liegt ein ausgewählter Ordner in einem anderen, der mit Unterordnern durchsucht wird,
        // wird er nicht doppelt gesucht
        let roots: Vec<(PathBuf, bool)> = readable
            .iter()
            .filter(|p| !readable.iter().any(|q| q != *p && p.starts_with(q) && self.recursive(q)))
            .map(|p| (p.clone(), self.recursive(p)))
            .collect();
        self.scanning = !roots.is_empty();
        self.scan_progress = 0.0;
        self.scan_started = Some(std::time::Instant::now());
        self.scan_expected = 0;
        self.scan_eta = None;
        self.pending_scan = (!roots.is_empty()).then_some(roots);
    }

    /// Wird dieser Ordner mit Unterordnern durchsucht?
    fn recursive(&self, path: &Path) -> bool {
        self.recursion.get(path).copied().unwrap_or_else(|| default_recursive(path))
    }

    /// Schalter „Mit Unterordnern“ für alle ausgewählten Ordner.
    fn set_recursive(&mut self, on: bool, out: &mut Vec<BrowserAction>) {
        for p in self.selected.clone() {
            if on == default_recursive(&p) {
                self.recursion.remove(&p);
            } else {
                self.recursion.insert(p, on);
            }
        }
        let mut list: Vec<(PathBuf, bool)> = self.recursion.iter().map(|(p, r)| (p.clone(), *r)).collect();
        list.sort();
        out.push(BrowserAction::FolderRecursion(list));
        self.rescan();
    }

    /// Ordner, für die eine Suche gestartet werden soll, je mit „Unterordner ja/nein“.
    pub fn take_pending_scan(&mut self) -> Option<Vec<(PathBuf, bool)>> {
        self.pending_scan.take()
    }

    pub fn begin_scan(&mut self, token: u64) {
        self.scan_token = token;
    }

    /// Ergebnisse der Hintergrundsuche. Ergebnisse alter Suchen werden verworfen.
    pub fn receive_scan(&mut self, token: u64, tracks: Vec<PathBuf>, progress: f32, done: bool, limited: bool) {
        if token != self.scan_token {
            return;
        }
        self.scan_progress = self.scan_progress.max(progress);
        if self.prefilled {
            // Gemerkte Liste bleibt stehen, bis die Live-Suche fertig ist; dann gilt deren Ergebnis
            self.live.extend(tracks);
            if done {
                self.prefilled = false;
                let live = std::mem::take(&mut self.live);
                if live != self.tracks {
                    log::debug!("Ordner-Cache: Liste geändert ({} → {} Titel)", self.tracks.len(), live.len());
                    self.tracks = live;
                    self.tracks_gen += 1;
                    self.meta_requested_upto = 0;
                }
            }
        } else {
            self.tracks.extend(tracks);
            self.tracks_gen += 1;
        }
        if done {
            self.scanning = false;
            self.limited = limited;
        }
    }

    /// Zeigt die gemerkte Titelliste, solange die gerade gestartete Live-Suche läuft.
    pub fn prefill(&mut self, tracks: Vec<PathBuf>) {
        if self.scanning && self.tracks.is_empty() {
            log::debug!("Ordner-Cache: {} Titel gleich gezeigt, Live-Suche läuft", tracks.len());
            self.scan_expected = tracks.len();
            self.tracks = tracks;
            self.tracks_gen += 1;
            self.prefilled = true;
        }
    }

    /// Erledigter Anteil der laufenden Suche. Gibt es eine gemerkte Liste, zählt die Live-Suche gegen deren
    /// Titelzahl (fast genau), sonst gilt die Schätzung aus der Ordnerstruktur. 100 % erst am Ende.
    fn scan_fraction(&self) -> f32 {
        let p = if self.prefilled && self.scan_expected > 0 {
            self.live.len() as f32 / self.scan_expected as f32
        } else {
            self.scan_progress
        };
        p.clamp(0.0, 0.99)
    }

    /// Stand der laufenden Suche in der Kopfzeile: was sie tut, Balken, Prozent, Restzeit, Stopp.
    fn scan_status(&mut self, ui: &mut egui::Ui, out: &mut Vec<BrowserAction>) {
        let text = if self.prefilled { tr("Prüft auf Änderungen …") } else { tr("Durchsucht Unterordner …") };
        let how = if self.prefilled && self.scan_expected > 0 {
            tr("Gerechnet mit der Titelzahl der letzten Suche.")
        } else {
            tr("Geschätzt nach der Ordnerstruktur, bei sehr unterschiedlich großen Unterordnern ungenau.")
        };
        let tip = format!("{text}\n{how}");
        let frac = self.scan_fraction();
        ui.label(RichText::new(text).size(12.0).color(theme::dim())).on_hover_text(&tip);
        scan_bar(ui, frac).on_hover_text(&tip);
        let mut label = format!("{} %", (frac * 100.0).floor() as u32);
        if let Some(rest) = self.scan_rest_secs() {
            label.push_str(" · ");
            label.push_str(&fmt_rest(rest));
        }
        // Platz für die längste Angabe, damit die Stopp-Taste und alles dahinter stehen bleiben
        let font = egui::FontId::proportional(12.0);
        let widest = format!("100 % · {}", trf("noch ca. {} Min.", &[&55]));
        let w = ui.painter().layout_no_wrap(widest, font.clone(), theme::dim()).size().x;
        let h = ui.spacing().interact_size.y;
        ui.allocate_ui_with_layout(vec2(w, h), egui::Layout::left_to_right(egui::Align::Center), |ui| {
            ui.set_min_width(w);
            ui.label(RichText::new(label).font(font).color(theme::dim())).on_hover_text(&tip);
        });
        if ui.small_button(tr("Stopp")).on_hover_text(tr("Suche anhalten, gefundene Titel bleiben")).clicked() {
            self.scanning = false;
            self.stopped = true;
            out.push(BrowserAction::StopScan);
        }
    }

    /// Geschätzte Restzeit der Suche in Sekunden, aus dem bisherigen Tempo. Erst nach ein paar Sekunden.
    fn scan_rest_secs(&mut self) -> Option<f32> {
        let now = std::time::Instant::now();
        if let Some((at, rest)) = self.scan_eta
            && now.duration_since(at).as_secs_f32() < 1.0
        {
            return Some((rest - now.duration_since(at).as_secs_f32()).max(0.0));
        }
        let elapsed = self.scan_started?.elapsed().as_secs_f32();
        let p = self.scan_fraction();
        if elapsed < 3.0 || p < 0.02 {
            return None;
        }
        let rest = elapsed * (1.0 - p) / p;
        self.scan_eta = Some((now, rest));
        Some(rest)
    }

    /// Titel in den ausgewählten Ordnern samt Unterordnern (soweit schon gefunden).
    pub fn tracks(&self) -> &[PathBuf] {
        &self.tracks
    }

    fn children(&mut self, path: &Path) -> Vec<PathBuf> {
        if let Some(c) = self.subdirs.get(path) {
            return c.clone();
        }
        let c = list_dir(path).map(|l| l.dirs).unwrap_or_default();
        self.subdirs.insert(path.to_path_buf(), c.clone());
        c
    }

    pub fn show(&mut self, ui: &mut egui::Ui, ctx: &BrowserCtx<'_>, out: &mut Vec<BrowserAction>) {
        self.update_offline();
        // Nicht innerhalb von `ui.input` abfragen: egui hielte sonst dieselbe Sperre zweimal
        let typing = ui.ctx().egui_wants_keyboard_input();
        let (refocused, refresh_key, search_key) = ui.input(|i| {
            (
                i.events.iter().any(|e| matches!(e, egui::Event::WindowFocused(true))),
                !typing && ((i.modifiers.command && i.key_pressed(Key::R)) || i.key_pressed(Key::F5)),
                i.modifiers.command && i.modifiers.shift && i.key_pressed(Key::F),
            )
        });
        if search_key {
            self.toggle_search();
        }
        if std::mem::take(&mut self.columns_pending) {
            self.table_gen += 1;
            self.columns_changed(out);
        }
        self.players_bottom = ui.max_rect().top();
        // Vor der Liste, damit Eingaben noch in diesem Bild filtern
        self.search_window(&ui.ctx().clone());
        // Geänderte Suche oder „Suchfilter merken“ zum Speichern melden (ohne Merken wird eine leere Suche gespeichert)
        self.leave_smart_if_gone();
        let now = (self.remember, self.hide_duplicates, self.whole_words, if self.remember { self.adv.clone() } else { AdvancedSearch::default() });
        // Filter einer intelligenten Kiste werden nicht als eigene Suche gemerkt
        if now != self.reported && self.smart_open.is_none() {
            self.reported = now.clone();
            out.push(BrowserAction::SearchMemory(now.0, now.1, now.2, Box::new(now.3)));
        }
        if refresh_key {
            self.refresh();
        } else if refocused {
            // Zurück im Fenster, etwa nach dem Anlegen eines Ordners im Finder: Baum neu lesen.
            // Die Titelliste bleibt, damit Auswahl und Scrollstand nicht springen.
            self.subdirs.clear();
        }
        if self.demo_bpm && !self.scanning && !self.tracks.is_empty() {
            self.demo_bpm = false;
            self.queued = Some(FolderOp::Analyze);
        }
        // Vorgemerkte Ordner-Aktion ausführen, sobald alle Titel gefunden sind
        if !self.scanning
            && let Some(op) = self.queued.take()
            && !self.tracks.is_empty()
        {
            let paths = self.tracks.clone();
            out.push(match op {
                FolderOp::Add(list) => BrowserAction::Add { list, paths },
                FolderOp::Shuffled(list) => BrowserAction::AddShuffled { list, paths },
                FolderOp::Distribute => BrowserAction::Distribute(paths),
                FolderOp::Analyze => BrowserAction::Analyze { paths, force: false },
                FolderOp::OnlineTags => BrowserAction::OnlineTags(paths),
                FolderOp::Popularity => BrowserAction::Popularity(paths),
            });
        }

        // Kopfzeile. Ist sie zu schmal (Browser rechts neben den Playern), kommen Suche, Fortschritt und Pfad
        // in eine zweite Zeile, und der Hinweis „Live gelesen“ entfällt.
        let one_row_w = if ctx.compact { HEADER_ONE_ROW_W_COMPACT } else { HEADER_ONE_ROW_W };
        let compact = ctx.side || ui.available_width() < one_row_w;
        ui.horizontal(|ui| {
            // Alle Tasten und Felder der Kopfzeile gleich hoch, wie in den Playlists
            ui.spacing_mut().interact_size.y = theme::CTRL_H;
            ui.label(RichText::new(tr("ORDNER")).font(fonts::bold(16.0)).extra_letter_spacing(1.5))
                .on_hover_text(tr("Live gelesen, keine Datenbank: Ordner anklicken, Titel sind sofort da."));
            if !compact {
                self.view_switch(ui, out);
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let icon_size = vec2(theme::ICON_BTN_W, theme::CTRL_H);
                // Einstellungen und Vollbild sitzen in der Statuszeile des Hauptfensters; im eigenen Fenster
                // fehlt sie, dort bleibt das Zahnrad
                if ctx.detached && ui.add(Button::new(RichText::new("⚙").size(15.0)).min_size(icon_size)).on_hover_text(tr("Einstellungen (⌘,)")).clicked() {
                    out.push(BrowserAction::OpenSettings);
                }
                if detach_button(ui, ctx.detached).clicked() {
                    out.push(BrowserAction::Detach(!ctx.detached));
                }
                // Im eigenen Fenster gibt es kein unten oder rechts, dafür Ordner über oder neben den Titeln
                if ctx.detached {
                    if tree_layout_button(ui, !ctx.side).clicked() {
                        out.push(BrowserAction::TreeLeft(ctx.side));
                    }
                } else if !ctx.compact && layout_button(ui, ctx.side, ctx.side_possible).clicked() {
                    out.push(BrowserAction::ToggleSide);
                }
                let tip = if cfg!(target_os = "macos") { tr("Ordner neu einlesen (⌘R)") } else { tr("Ordner neu einlesen (F5)") };
                if ui.add(Button::new(RichText::new("🔄").size(14.0)).min_size(icon_size)).on_hover_text(tip).clicked() {
                    self.refresh();
                }
                if ui.button(tr("Ordner hinzufügen …")).clicked() {
                    out.push(BrowserAction::AddRoot);
                }
                if compact {
                    self.header_path(ui);
                } else {
                    self.header_tools(ui, ctx, out, false);
                }
            });
        });
        if compact {
            ui.horizontal(|ui| {
                ui.spacing_mut().interact_size.y = theme::CTRL_H;
                // In der schmalen Kopfzeile stehen Baum/Spalten vorn in der zweiten Zeile
                self.view_switch(ui, out);
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    self.header_tools(ui, ctx, out, true);
                });
            });
        }
        ui.separator();

        // Feste Aufteilung: Liste oben, Vorhör-Leiste unten. Die Kinder dürfen das Panel nicht vergrößern,
        // sonst schiebt sich der Browser beim Vorhören über die Player.
        let full = ui.available_rect_before_wrap();
        ui.allocate_rect(full, Sense::hover());
        let preview_h = if ctx.preview.is_some() { PREVIEW_BAR_H } else { 0.0 };
        let list_rect = egui::Rect::from_min_max(full.min, egui::pos2(full.right(), full.bottom() - preview_h));
        let avail = list_rect.height();
        let mut bar_ui = ui.new_child(egui::UiBuilder::new().max_rect(full).layout(egui::Layout::top_down(egui::Align::Min)));
        let mut list_ui = ui.new_child(egui::UiBuilder::new().max_rect(list_rect).layout(egui::Layout::top_down(egui::Align::Min)));
        let ui = &mut list_ui;
        ui.set_clip_rect(list_rect.intersect(ui.clip_rect()));
        crate::hw::calm_plate(ui.painter(), list_rect);
        if ctx.side {
            // Browser rechts: hohe, schmale Spalte, darum Baum über der Titelliste
            let auto_h = (avail * 0.3).max(TREE_MIN_H);
            let max_h = (avail * 0.6).max(TREE_MIN_H);
            let tree_h = if self.tree_height > 0.0 { self.tree_height } else { auto_h }.clamp(TREE_MIN_H, max_h);
            ui.spacing_mut().item_spacing.y = 0.0;
            ui.allocate_ui_with_layout(vec2(ui.available_width(), tree_h), egui::Layout::top_down(egui::Align::Min), |ui| {
                ui.spacing_mut().item_spacing = vec2(6.0, 4.0);
                if self.folder_columns {
                    self.folder_columns(ui, ctx, out);
                } else {
                    self.tree(ui, ctx, out);
                }
            });
            self.row_splitter(ui, tree_h, max_h, out);
            let list_h = ui.available_height();
            ui.allocate_ui_with_layout(vec2(ui.available_width(), list_h), egui::Layout::top_down(egui::Align::Min), |ui| {
                ui.spacing_mut().item_spacing = vec2(6.0, 4.0);
                self.track_list(ui, ctx, out);
            });
        } else {
            ui.horizontal_top(|ui| {
                ui.spacing_mut().item_spacing.x = 0.0;
                let total = ui.available_width();
                let max_w = (total * 0.6).max(TREE_MIN_W);
                // Spalten brauchen mehr Platz als der Baum: Standard 40 % der Breite
                let tree_w = if self.folder_columns { self.columns_share() * total } else { self.tree_width }.clamp(TREE_MIN_W, max_w);
                ui.allocate_ui_with_layout(vec2(tree_w, avail), egui::Layout::top_down(egui::Align::Min), |ui| {
                    ui.spacing_mut().item_spacing.x = 6.0;
                    if self.folder_columns {
                        self.folder_columns(ui, ctx, out);
                    } else {
                        self.tree(ui, ctx, out);
                    }
                });
                self.splitter(ui, avail, tree_w, total, max_w, out);
                ui.allocate_ui_with_layout(vec2(ui.available_width(), avail), egui::Layout::top_down(egui::Align::Min), |ui| {
                    ui.spacing_mut().item_spacing.x = 6.0;
                    self.track_list(ui, ctx, out);
                });
            });
        }

        if let Some(p) = ctx.preview {
            let bar = egui::Rect::from_min_max(egui::pos2(full.left(), full.bottom() - PREVIEW_BAR_H + 4.0), full.max);
            preview_bar(&mut bar_ui, bar, p, ctx, out);
        }
    }

    /// Ordnerbaum samt Historie, scrollbar.
    fn tree(&mut self, ui: &mut egui::Ui, ctx: &BrowserCtx<'_>, out: &mut Vec<BrowserAction>) {
        egui::ScrollArea::vertical().id_salt("tree").auto_shrink([false, false]).min_scrolled_height(0.0).show(ui, |ui| {
            // Beim Ziehen (Titel, Kisten) am Rand des Baums mitscrollen, damit tiefer liegende Ordner erreichbar sind
            let clip = ui.clip_rect();
            if saved::dragging(ui.ctx()) && ui.ctx().pointer_latest_pos().is_some_and(|p| clip.contains(p)) {
                crate::band::Band::autoscroll(ui, clip);
            }
            for root in self.roots.clone() {
                if root.offline {
                    ui.scope(|ui| {
                        ui.multiply_opacity(OFFLINE_OPACITY);
                        self.tree_node(ui, &root.name(), &root.path, 0, root.user, out);
                    });
                } else {
                    self.tree_node(ui, &root.name(), &root.path, 0, root.user, out);
                }
            }
            // Virtuelle Ordner unter den echten
            self.saved_tree(ui, ctx, out);
            self.history_tree(ui, ctx, out);
        });
    }

    /// Griff zwischen Baum und Titelliste, wenn der Baum darüber steht: ziehen ändert die Höhe,
    /// Doppelklick stellt sie wieder automatisch ein.
    fn row_splitter(&mut self, ui: &mut egui::Ui, tree_h: f32, max_h: f32, out: &mut Vec<BrowserAction>) {
        let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), SPLIT_W), Sense::click_and_drag());
        let resp = resp.on_hover_cursor(CursorIcon::ResizeVertical);
        if resp.dragged() {
            ui.ctx().set_cursor_icon(CursorIcon::ResizeVertical);
            self.tree_height = (tree_h + resp.drag_delta().y).clamp(TREE_MIN_H, max_h);
        }
        if resp.drag_stopped() {
            out.push(BrowserAction::TreeHeight(self.tree_height.round()));
        }
        if resp.double_clicked() {
            self.tree_height = 0.0;
            out.push(BrowserAction::TreeHeight(0.0));
        }
        let active = resp.hovered() || resp.dragged();
        let (w, color) = if active { (2.0, theme::ink().gamma_multiply(0.5)) } else { (1.0, theme::line()) };
        let y = rect.center().y;
        ui.painter().hline(rect.x_range(), y, egui::Stroke::new(w, color));
        if active {
            for dx in [-6.0, 0.0, 6.0] {
                let x = rect.center().x + dx;
                ui.painter().vline(x, y - 3.0..=y + 3.0, egui::Stroke::new(1.0, color));
            }
        }
    }

    fn columns_share(&self) -> f32 {
        if self.columns_share > 0.0 { self.columns_share } else { DEFAULT_COLUMNS_SHARE }
    }

    /// Griff zwischen Ordnerbaum (oder Spalten) und Titelliste: ziehen ändert die Breite, Doppelklick setzt
    /// sie zurück. Der Baum merkt sich Punkte, die Spalten einen Anteil an der Breite `total`.
    fn splitter(&mut self, ui: &mut egui::Ui, height: f32, tree_w: f32, total: f32, max_w: f32, out: &mut Vec<BrowserAction>) {
        let (rect, resp) = ui.allocate_exact_size(vec2(SPLIT_W, height), Sense::click_and_drag());
        let resp = resp.on_hover_cursor(CursorIcon::ResizeHorizontal);
        if resp.dragged() {
            ui.ctx().set_cursor_icon(CursorIcon::ResizeHorizontal);
            let w = (tree_w + resp.drag_delta().x).clamp(TREE_MIN_W, max_w);
            if self.folder_columns {
                self.columns_share = w / total.max(1.0);
            } else {
                self.tree_width = w;
            }
        }
        if resp.drag_stopped() {
            out.push(if self.folder_columns {
                BrowserAction::ColumnsShare((self.columns_share * 1000.0).round() / 1000.0)
            } else {
                BrowserAction::TreeWidth(self.tree_width.round())
            });
        }
        if resp.double_clicked() {
            if self.folder_columns {
                self.columns_share = 0.0;
                out.push(BrowserAction::ColumnsShare(0.0));
            } else {
                self.tree_width = DEFAULT_TREE_W;
                out.push(BrowserAction::TreeWidth(DEFAULT_TREE_W));
            }
        }
        let active = resp.hovered() || resp.dragged();
        let (w, color) = if active { (2.0, theme::ink().gamma_multiply(0.5)) } else { (1.0, theme::line()) };
        let x = rect.center().x;
        ui.painter().vline(x, rect.y_range(), egui::Stroke::new(w, color));
        if active {
            // Drei Rillen in der Mitte als Griff
            for dy in [-6.0, 0.0, 6.0] {
                let y = rect.center().y + dy;
                ui.painter().hline(x - 3.0..=x + 3.0, y, egui::Stroke::new(1.0, color));
            }
        }
    }

    /// Zeichnet einen Ordner im Baum samt aufgeklappter Unterordner.
    fn tree_node(&mut self, ui: &mut egui::Ui, name: &str, path: &Path, depth: usize, removable: bool, out: &mut Vec<BrowserAction>) {
        let id = ui.id().with(("tree", path));
        let selected = self.is_selected(path);
        let count = self.menu_count(selected);
        let state = egui::collapsing_header::CollapsingState::load_with_default_open(ui.ctx(), id, depth == 0 && selected);
        let mut input = FolderInput::default();
        state
            .show_header(ui, |ui| {
                let icon = if depth == 0 { "🗀" } else { "📁" };
                let mut resp = tree_button(ui, &format!("{icon} {name}"), selected);
                if depth == 0 && self.roots.iter().any(|r| r.path == path && r.offline) {
                    resp = resp.on_hover_text(tr(OFFLINE_HINT));
                }
                input = folder_input(ui, resp, selected, count, removable);
            })
            .body(|ui| {
                for child in self.children(path) {
                    let n = dir_name(&child);
                    self.tree_node(ui, &n, &child, depth + 1, false, out);
                }
            });
        self.apply_folder_input(path, input, out);
    }

    fn is_selected(&self, path: &Path) -> bool {
        self.hist.is_none() && self.selected.iter().any(|p| p == path)
    }

    /// Ein Menü auf einem ausgewählten Ordner gilt für alle ausgewählten.
    fn menu_count(&self, selected: bool) -> usize {
        if selected { self.selected.len() } else { 1 }
    }

    /// Führt Klick, ⌘/Strg-Klick oder Menüeintrag auf einem Ordner aus (Baum und Spalten).
    fn apply_folder_input(&mut self, path: &Path, input: FolderInput, out: &mut Vec<BrowserAction>) {
        if input.open {
            self.open(path.to_path_buf());
        } else if input.toggle {
            self.toggle_folder(path);
        }
        match input.menu {
            Some(FolderMenu::Op(op)) => {
                if !self.selected.iter().any(|p| p == path) {
                    self.open(path.to_path_buf());
                }
                self.queued = Some(op);
            }
            Some(FolderMenu::Reveal) => out.push(BrowserAction::Reveal(path.to_path_buf())),
            Some(FolderMenu::Remove) => out.push(BrowserAction::RemoveRoot(path.to_path_buf())),
            None => {}
        }
    }

    /// Spaltenansicht: links die Wurzeln und die Historie, rechts daneben je eine Spalte
    /// mit den Unterordnern des gewählten Ordners und seiner Eltern. Die Titel stehen darunter in der Liste.
    fn folder_columns(&mut self, ui: &mut egui::Ui, ctx: &BrowserCtx<'_>, out: &mut Vec<BrowserAction>) {
        let focus = if self.hist.is_some() { None } else { self.selected.last().cloned() };
        // Ordner von der Wurzel bis zum gewählten; jeder bekommt eine Spalte mit seinen Unterordnern
        let mut chain = Vec::new();
        if let Some(f) = &focus
            && let Some(root) = self.column_root(f)
        {
            chain = f.ancestors().take_while(|p| p.starts_with(&root)).map(Path::to_path_buf).collect();
            chain.reverse();
        }
        let seen = Some((focus.clone(), self.hist.clone()));
        let follow = self.col_seen != seen;
        self.col_seen = seen;
        let h = ui.available_height();
        let w = (ui.available_width() / 3.0).clamp(*FOLDER_COL_W.start(), *FOLDER_COL_W.end()).floor();
        egui::ScrollArea::horizontal().id_salt("folder-columns").auto_shrink([false, false]).show(ui, |ui| {
            ui.horizontal_top(|ui| {
                ui.spacing_mut().item_spacing.x = 0.0;
                let mut last = folder_column(ui, "col-roots", w, h, |ui| {
                    for root in self.roots.clone() {
                        let selected = self.is_selected(&root.path);
                        let open = chain.first() == Some(&root.path);
                        let resp = ui
                            .scope(|ui| {
                                if root.offline {
                                    ui.multiply_opacity(OFFLINE_OPACITY);
                                }
                                column_item(ui, &format!("🗀 {}", root.name()), selected, open, true)
                            })
                            .inner;
                        let resp = if root.offline { resp.on_hover_text(tr(OFFLINE_HINT)) } else { resp };
                        if follow && focus.as_ref() == Some(&root.path) {
                            resp.scroll_to_me(None);
                        }
                        let input = folder_input(ui, resp, selected, self.menu_count(selected), root.user);
                        self.apply_folder_input(&root.path, input, out);
                    }
                    let saved = self.hist.as_ref().is_some_and(|h| !h.is_history());
                    let resp = column_item(ui, &format!("{} {}", saved::LISTS_ICON, tr("Plattenkisten")), self.hist == Some(HistView::SavedRoot), saved, true);
                    if !saved && saved::spring(&resp) {
                        self.hist = Some(HistView::SavedRoot);
                    }
                    self.saved_root_input(resp, ctx, out);
                    let history = self.hist.as_ref().is_some_and(HistView::is_history);
                    let resp = column_item(ui, &format!("🕘 {}", tr("Historie")), self.hist == Some(HistView::Root), history, true);
                    self.history_root_input(resp, ctx, out);
                });
                if self.hist.as_ref().is_some_and(HistView::is_history) {
                    last = folder_column(ui, "col-history", w, h, |ui| {
                        let (day, menu) = self.history_days(ui, ctx, true);
                        self.apply_day(day, menu, ctx, out);
                    });
                } else if self.hist.is_some() {
                    last = self.saved_columns(ui, ctx, w, h, out).unwrap_or(last);
                }
                for (k, dir) in chain.iter().enumerate() {
                    let children = self.children(dir);
                    if children.is_empty() {
                        break;
                    }
                    last = folder_column(ui, ("col", dir), w, h, |ui| {
                        for child in children {
                            let n = dir_name(&child);
                            let selected = self.is_selected(&child);
                            let open = chain.get(k + 1) == Some(&child);
                            let resp = column_item(ui, &format!("📁 {n}"), selected, open, true);
                            if follow && focus.as_ref() == Some(&child) {
                                resp.scroll_to_me(None);
                            }
                            let input = folder_input(ui, resp, selected, self.menu_count(selected), false);
                            self.apply_folder_input(&child, input, out);
                        }
                    });
                }
                // Neue Spalte rechts ins Bild holen (nach den Zeilen, damit dieses Ziel gilt)
                if follow {
                    ui.scroll_to_rect(last, None);
                }
            });
        });
    }

    /// Wurzel, unter der die Spalten den Ordner zeigen: die zuletzt gewählte, sonst die nächstliegende.
    fn column_root(&self, path: &Path) -> Option<PathBuf> {
        let roots = || self.roots.iter().map(|r| &r.path).filter(|r| path.starts_with(r));
        roots()
            .find(|r| self.col_root.as_ref() == Some(*r))
            .or_else(|| roots().max_by_key(|r| r.components().count()))
            .cloned()
    }

    /// Virtueller Ordner „Historie“ unter den Ordnern im Baum, darin die Tage (neueste zuerst).
    fn history_tree(&mut self, ui: &mut egui::Ui, ctx: &BrowserCtx<'_>, out: &mut Vec<BrowserAction>) {
        let id = ui.id().with("history-root");
        let mut state = egui::collapsing_header::CollapsingState::load_with_default_open(ui.ctx(), id, false);
        if std::mem::take(&mut self.expand_history) {
            state.set_open(true);
        }
        let mut root_resp = None;
        let mut picked = (None, None);
        let root_selected = self.hist == Some(HistView::Root);
        state
            .show_header(ui, |ui| {
                root_resp = Some(tree_button(ui, &format!("🕘 {}", tr("Historie")), root_selected));
            })
            .body(|ui| picked = self.history_days(ui, ctx, false));
        if let Some(resp) = root_resp {
            let opened = self.history_root_input(resp, ctx, out);
            if opened {
                let mut st = egui::collapsing_header::CollapsingState::load_with_default_open(ui.ctx(), id, false);
                st.set_open(true);
                st.store(ui.ctx());
            }
        }
        self.apply_day(picked.0, picked.1, ctx, out);
    }

    /// Klick und Menü auf dem Ordner „Historie“ (Baum und Spalten). `true`, wenn er geöffnet wurde.
    fn history_root_input(&mut self, resp: egui::Response, ctx: &BrowserCtx<'_>, out: &mut Vec<BrowserAction>) -> bool {
        let open = resp.clicked() || resp.secondary_clicked();
        let mut import = false;
        resp.on_hover_text(tr("Gespielte Titel, Tag für Tag")).context_menu(|ui| {
            if ui.add_enabled(!ctx.importing, Button::new(tr("Historie importieren …"))).clicked() {
                import = true;
                ui.close();
            }
        });
        if open {
            self.hist = Some(HistView::Root);
            self.picked.clear();
        }
        if import {
            out.push(BrowserAction::HistoryImport);
        }
        open
    }

    /// Tage der Historie als Einträge, im Baum oder als Spalte. Liefert den angeklickten Tag und ein
    /// gewähltes Menü; ausgeführt wird beides in [`Self::apply_day`].
    fn history_days(&mut self, ui: &mut egui::Ui, ctx: &BrowserCtx<'_>, columns: bool) -> (Option<String>, Option<(String, DayMenu)>) {
        let mut open_day: Option<String> = None;
        let mut day_menu: Option<(String, DayMenu)> = None;
        if ctx.history.is_empty() {
            ui.label(RichText::new(tr("noch leer")).font(fonts::list(12.0)).color(theme::faint()));
        }
        for day in ctx.history.days() {
            let selected = self.hist == Some(HistView::Day(day.date.clone()));
            // Umbenennen direkt im Baum: Enter oder Klick daneben übernimmt, Esc bricht ab
            if let Some((date, text, focus)) = self.renaming.as_mut().filter(|r| r.0 == day.date) {
                let r = ui.add(egui::TextEdit::singleline(text).hint_text(tr("Name, z. B. Omas Geburtstag")).desired_width(ui.available_width() - 8.0));
                if std::mem::take(focus) {
                    r.request_focus();
                }
                let esc = ui.input(|i| i.key_pressed(Key::Escape));
                if esc {
                    self.renaming = None;
                } else if r.lost_focus() {
                    day_menu = Some((date.clone(), DayMenu::Renamed(text.trim().to_owned())));
                    self.renaming = None;
                }
                continue;
            }
            let label = format!("📅 {}", day.label());
            let resp = if columns { column_item(ui, &label, selected, false, false) } else { tree_button(ui, &label, selected) };
            if resp.clicked() || (resp.secondary_clicked() && !selected) {
                open_day = Some(day.date.clone());
            }
            if resp.double_clicked() {
                day_menu = Some((day.date.clone(), DayMenu::Rename));
            }
            let n = day.entries.len();
            resp.on_hover_text(trf("{} Titel", &[&n])).context_menu(|ui| {
                if let Some(m) = history_menu(ui) {
                    day_menu = Some((day.date.clone(), m));
                }
            });
        }
        (open_day, day_menu)
    }

    fn apply_day(&mut self, open_day: Option<String>, day_menu: Option<(String, DayMenu)>, ctx: &BrowserCtx<'_>, out: &mut Vec<BrowserAction>) {
        if let Some(date) = open_day {
            self.open_history_day(date);
        }
        if let Some((date, m)) = day_menu {
            if let DayMenu::Renamed(name) = m {
                out.push(BrowserAction::HistoryRename { date, name });
                return;
            }
            let Some(day) = ctx.history.day(&date) else { return };
            // Nur vorhandene Dateien gehen in die Playlists
            let mut paths = || day.entries.iter().map(|e| e.path.clone()).filter(|p| *self.exists.entry(p.clone()).or_insert_with(|| p.is_file())).collect::<Vec<_>>();
            match m {
                DayMenu::Restore => out.push(BrowserAction::HistoryRestore(date.clone())),
                DayMenu::Add(list) => out.push(BrowserAction::Add { list, paths: paths() }),
                DayMenu::Distribute => out.push(BrowserAction::Distribute(paths())),
                DayMenu::Rename => self.renaming = Some((date.clone(), day.name.clone(), true)),
                DayMenu::Renamed(_) => {}
                DayMenu::Export(format) => out.push(BrowserAction::HistoryExport { date: date.clone(), format }),
                DayMenu::Delete => out.push(BrowserAction::HistoryDelete(date.clone())),
                DayMenu::SaveAs(set) => out.push(BrowserAction::HistorySaveAs { date: date.clone(), set }),
            }
        }
    }

    /// Markierte Titel der Liste in ihrer Reihenfolge (fehlende Dateien ausgelassen), etwa für die Merkliste.
    pub fn selected_paths(&self) -> Vec<PathBuf> {
        let Some(cache) = &self.list_cache else { return Vec::new() };
        self.picked.ordered(&cache.data.rows).into_iter().map(|r| r.path).filter(|p| self.exists.get(p).copied().unwrap_or(true)).collect()
    }

    /// Zeigt einen Tag der Historie in der Titelliste.
    pub fn open_history_day(&mut self, date: String) {
        if self.hist.as_ref() != Some(&HistView::Day(date.clone())) {
            self.picked.clear();
            self.exists.clear();
        }
        self.hist = Some(HistView::Day(date));
        self.expand_history = true;
    }

    /// Hinweis, solange in der Historie kein Tag gewählt ist.
    fn history_intro(&mut self, ui: &mut egui::Ui, ctx: &BrowserCtx<'_>, out: &mut Vec<BrowserAction>) {
        ui.horizontal(|ui| {
            ui.label(RichText::new(tr("Historie")).font(fonts::bold(17.0)));
            if ctx.importing {
                ui.add(egui::Spinner::new().size(14.0));
                ui.label(RichText::new(tr("Importiert …")).size(12.0).color(theme::dim()));
            }
        });
        ui.add_space(10.0);
        let text = if ctx.history.is_empty() {
            tr("Noch nichts gespielt. Hier landen die gespielten Titel, Tag für Tag der Reihe nach: ein Titel zählt, sobald er 30 Sekunden über Master zu hören war.")
        } else {
            tr("Links einen Tag wählen. Ein Titel zählt, sobald er 30 Sekunden über Master zu hören war; Titel bis 6 Uhr früh gehören zum Vortag.")
        };
        ui.label(RichText::new(text).color(theme::dim()));
        ui.add_space(6.0);
        ui.label(RichText::new(tr("Rechtsklick auf einen Tag: umbenennen (z. B. „Omas Geburtstag“), exportieren oder löschen.")).size(12.0).color(theme::faint()));
        ui.add_space(10.0);
        if ui.add_enabled(!ctx.importing, Button::new(tr("Historie importieren …"))).on_hover_text(tr("FadeWerk-DJ-Historie (.json) oder Playlist (.m3u, .m3u8)")).clicked() {
            out.push(BrowserAction::HistoryImport);
        }
    }

    /// Filtert und sortiert die Titelliste und rechnet die Angaben darüber aus. Teuer bei großen Ordnern,
    /// darum nur über den Zwischenspeicher in [`Self::track_list`] aufgerufen.
    fn build_list(&self, ctx: &BrowserCtx<'_>, dirs: &[PathBuf], f: &str, virt: Option<&[Entry]>, missing: &HashSet<usize>) -> ListData {
        let entry_of = |r: &Row| virt.and_then(|v| v.get(r.slot));
        let searching = !f.is_empty() || !self.adv.is_empty();
        // Alle Suchwörter müssen vorkommen, in beliebiger Reihenfolge
        let words: Vec<&str> = f.split_whitespace().collect();
        let adv = (!self.adv.is_empty()).then(|| self.adv.prepare(self.whole_words));
        let all: Box<dyn Iterator<Item = Row>> = match virt {
            Some(entries) => Box::new(entries.iter().enumerate().map(|(slot, e)| Row { path: e.path.clone(), slot })),
            None => Box::new(self.tracks.iter().map(|p| Row { path: p.clone(), slot: 0 })),
        };
        let mut rows: Vec<Row> = all
            .filter(|r| {
                if !searching {
                    return true;
                }
                let m = meta_for(ctx.metas, &r.path, entry_of(r));
                let p = &r.path;
                if let Some(adv) = &adv {
                    let bpm = ctx.bpms.get(p).copied().or(m.bpm);
                    if !adv.matches(&m, p, bpm, ctx.ratings.stars(p, Some(&m))) {
                        return false;
                    }
                }
                if words.is_empty() {
                    return true;
                }
                let hay = format!(
                    "{} {} {} {} {} {} {}",
                    subfolder(dirs, p),
                    p.file_name().unwrap_or_default().to_string_lossy(),
                    m.title,
                    m.artist,
                    m.album,
                    m.genre,
                    m.year
                )
                .to_lowercase();
                words.iter().all(|w| hay.contains(w))
            })
            .collect();
        if let Some((col, desc)) = self.sort {
            let keys: Vec<Option<SortKey>> = rows
                .iter()
                .map(|r| {
                    let m = meta_for(ctx.metas, &r.path, entry_of(r));
                    let pop = ctx.popularity.of(&r.path, &m);
                    let popularity = match pop {
                        crate::popularity::Pop::Found { listens, .. } => pop.share().map(|s| (s, listens)),
                        _ => None,
                    };
                    let known = Known { bpm: ctx.bpms.get(&r.path).copied(), key: key_of(ctx.metas, ctx.keys, &r.path), stars: ctx.ratings.stars(&r.path, Some(&m)), plays: ctx.plays.get(&r.path).copied().unwrap_or(0), popularity };
                    sort_key(col, &m, &r.path, dirs, known)
                })
                .collect();
            let order = sort_order(&keys, desc);
            rows = order.iter().filter_map(|&i| rows.get(i).cloned()).collect();
        }
        // Beim Suchen Kopien desselben Titels ausblenden (nicht in Historie und gespeicherten Playlists:
        // dort sind Wiederholungen gewollt)
        let mut hidden_dups = 0;
        if searching && self.hide_duplicates && virt.is_none() {
            let before = rows.len();
            rows = without_duplicates(rows, |p| ctx.metas.get(p));
            hidden_dups = before - rows.len();
        }
        let paths: Vec<PathBuf> = rows.iter().filter(|r| virt.is_none() || !missing.contains(&r.slot)).map(|r| r.path.clone()).collect();
        let duration = |r: &Row| ctx.metas.get(&r.path).map(|m| m.duration_secs).or_else(|| entry_of(r).map(|e| e.duration_secs));
        ListData {
            total_secs: rows.iter().filter_map(duration).sum(),
            duration_unknown: rows.iter().any(|r| duration(r).is_none()),
            has_subfolders: virt.is_none() && (dirs.len() > 1 || self.tracks.iter().any(|p| p.parent() != Some(dirs[0].as_path()))),
            missing_analysis: paths.iter().filter(|p| !analyzed(ctx, p)).count(),
            hidden_dups,
            paths,
            rows,
        }
    }

    fn track_list(&mut self, ui: &mut egui::Ui, ctx: &BrowserCtx<'_>, out: &mut Vec<BrowserAction>) {
        // Historie: ein Tag als Titelliste, ohne gewählten Tag ein Hinweis; ebenso gespeicherte Playlists
        let vlist = match &self.hist {
            Some(HistView::Day(d)) => ctx.history.day(d).map(|day| VList { label: day.label(), entries: &day.entries, kind: VKind::Day(&day.date), set: false }),
            Some(HistView::SavedList(id)) => ctx.saved.list(id).map(|l| VList { label: saved::list_label(l), entries: &l.entries, kind: VKind::Saved(&l.id), set: l.set }),
            _ => None,
        };
        if self.hist.is_some() && vlist.is_none() {
            if self.hist.as_ref().is_some_and(HistView::is_history) {
                self.history_intro(ui, ctx, out);
            } else {
                self.saved_intro(ui, ctx, out);
            }
            return;
        }
        if vlist.is_none() && self.selected.is_empty() {
            return;
        }
        let hist_day = vlist.as_ref().and_then(|v| v.day());
        let saved_id = vlist.as_ref().and_then(|v| v.saved()).map(str::to_owned);
        // Geöffnetes Set: Taste „Set laden“ über der Liste
        let saved_set = saved_id.clone().filter(|_| vlist.as_ref().is_some_and(|v| v.set));
        let list_area = ui.max_rect();
        let dirs = self.selected.clone();
        let f = self.filter.trim().to_lowercase();
        let searching = !f.is_empty() || !self.adv.is_empty();
        // Zum Sortieren nach Tags werden wie bei der Suche alle Tags gelesen, in nicht zu großen Ordnern
        // auch sonst (für die Gesamtdauer in der Kopfzeile)
        let need_all_meta = searching || self.sort.is_some_and(|(c, _)| c.needs_tags()) || self.tracks.len() <= ALL_TAGS_LIMIT;
        // Einträge der Historie, deren Datei fehlt (ausgegraut, nicht abspielbar)
        let mut missing: HashSet<usize> = HashSet::new();
        if let Some(v) = &vlist {
            for (i, e) in v.entries.iter().enumerate() {
                let exists = *self.exists.entry(e.path.clone()).or_insert_with(|| e.path.is_file());
                if !exists {
                    missing.insert(i);
                } else if need_all_meta && !ctx.metas.contains_key(&e.path) {
                    out.push(BrowserAction::NeedMeta(e.path.clone()));
                }
            }
        } else if need_all_meta && self.meta_requested_upto < self.tracks.len() {
            // Für die Suche alle Tags im Hintergrund anfordern, auch für Titel, die die Ordnersuche noch nachliefert
            let new = &self.tracks[self.meta_requested_upto..];
            out.extend(new.iter().filter(|p| !ctx.metas.contains_key(*p)).map(|p| BrowserAction::NeedMeta(p.clone())));
            self.meta_requested_upto = self.tracks.len();
        } else if !need_all_meta {
            self.meta_requested_upto = 0;
        }
        let entry_of = |r: &Row| vlist.as_ref().and_then(|v| v.entries.get(r.slot));
        let key = {
            use std::hash::{Hash, Hasher};
            let mut h = std::hash::DefaultHasher::new();
            (&dirs, &f, &self.adv, self.hide_duplicates, self.whole_words, self.sort, self.tracks_gen, self.tracks.len()).hash(&mut h);
            vlist.as_ref().map(|v| (v.kind.id(), v.entries.len(), missing.len())).hash(&mut h);
            // Umsortieren ändert die Länge nicht
            saved_id.is_some().then(|| ctx.saved.generation()).hash(&mut h);
            h.finish()
        };
        let now = ui.input(|i| i.time);
        let stale = match &self.list_cache {
            None => true,
            // Neue Tags/BPM nur gedrosselt einarbeiten; geänderte Suche oder Ordner sofort
            Some(c) => c.key != key || (c.data_gen != ctx.data_gen && now - c.built_at >= LIST_REBUILD_SECS),
        };
        if stale {
            let data = self.build_list(ctx, &dirs, &f, vlist.as_ref().map(|v| v.entries), &missing);
            self.list_cache = Some(ListCache { key, data_gen: ctx.data_gen, built_at: now, data: std::rc::Rc::new(data) });
        } else if self.list_cache.as_ref().is_some_and(|c| c.data_gen != ctx.data_gen) {
            // Noch gedrosselt: in einem späteren Bild nachholen, auch wenn sonst nichts neu zeichnet
            ui.ctx().request_repaint_after(std::time::Duration::from_secs_f64(LIST_REBUILD_SECS));
        }
        let Some(data) = self.list_cache.as_ref().map(|c| c.data.clone()) else { return };
        let rows = &data.rows;
        let (hidden_dups, has_subfolders) = (data.hidden_dups, data.has_subfolders);
        let total_count = vlist.as_ref().map_or(self.tracks.len(), |v| v.entries.len());
        // Pfade der Zeilen ohne fehlende Dateien: nur die lassen sich laden, vorhören, analysieren
        let playable = |rows: &[Row]| rows.iter().filter(|r| vlist.is_none() || !missing.contains(&r.slot)).map(|r| r.path.clone()).collect::<Vec<_>>();

        if self.demo_select && rows.len() >= 4 && !self.scanning {
            self.demo_select = false;
            self.picked.click(rows, &rows[1], false, false);
            self.picked.click(rows, &rows[3], false, true);
        }

        // ⌘A wählt alle sichtbaren Titel, Esc hebt die Auswahl auf (nur mit der Maus über der Liste)
        if ui.rect_contains_pointer(ui.max_rect()) && !ui.ctx().egui_wants_keyboard_input() {
            let (all, esc) = ui.input(|i| (i.modifiers.command && i.key_pressed(Key::A), i.key_pressed(Key::Escape)));
            if all {
                self.picked.select_all(rows);
            }
            if esc {
                self.picked.clear();
            }
        }
        // Pfeiltasten (nach einem Klick in die Liste): Auswahl eine Zeile weiter, mit ⇧ erweitern.
        // Enter hört den markierten Titel vor (noch einmal Enter beendet es).
        let keys = crate::keynav::take(ui.ctx(), KeyList::Browser);
        let scroll_row = keys.filter(|k| k.steps != 0).and_then(|k| self.picked.step(rows, k.steps, k.extend));
        if keys.is_some_and(|k| k.enter)
            && let Some(r) = self.picked.cursor().filter(|r| rows.contains(r))
            && (vlist.is_none() || !missing.contains(&r.slot))
        {
            out.push(if ctx.preview == Some(r.path.as_path()) { BrowserAction::StopPreview } else { BrowserAction::Preview(r.path.clone()) });
        }
        let sel_rows = self.picked.ordered(rows);
        let row_paths = &data.paths;
        let sel_paths = playable(&sel_rows);
        // ⌥0 bis ⌥5 (Alt) bewertet die Auswahl, wenn zuletzt in diese Liste geklickt wurde oder die Maus darüber ist
        let listening = ui.rect_contains_pointer(ui.max_rect()) || crate::keynav::focused(ui.ctx()) == Some(KeyList::Browser);
        if !sel_paths.is_empty() && listening && !ui.ctx().egui_wants_keyboard_input()
            && let Some(stars) = ui.input(rating_key)
        {
            out.push(BrowserAction::Rate { paths: sel_paths.clone(), stars });
        }

        // Reicht die Breite nicht für Angaben und Tasten nebeneinander, kommen die Tasten in eine eigene Zeile
        // (gemessen im letzten Bild, sonst überdecken sie „Mit Unterordnern“)
        let wrap_tools = self.head_widths.0 + self.head_widths.1 + 24.0 > ui.available_width();
        let mut tools_w = self.head_widths.1;
        ui.horizontal(|ui| {
            let left = ui.horizontal(|ui| {
                let folder = match (&vlist, dirs.as_slice()) {
                    (Some(v), _) => v.label.clone(),
                    (None, _) if self.smart_open.is_some() => self.smart_open.as_ref().map(|s| format!("{} {}", saved::SMART_ICON, s.1)).unwrap_or_default(),
                    (None, [one]) => dir_name(one),
                    (None, many) => trf("{} Ordner", &[&many.len()]),
                };
                ui.label(RichText::new(folder).font(fonts::bold(17.0)));
                // Fortschritt direkt hinter dem Namen und in fester Breite: so wandert nichts hin und her,
                // während die Titelzahl dahinter wächst
                if self.scanning {
                    self.scan_status(ui, out);
                }
                let count = if f.is_empty() && self.adv.is_empty() {
                    count_tracks(rows.len(), &if data.duration_unknown { "…".to_owned() } else { fmt_time(data.total_secs) })
                } else {
                    trf("{} von {} Titeln", &[&rows.len(), &total_count])
                };
                ui.label(RichText::new(count).color(theme::dim()));
                if hidden_dups > 0 {
                    ui.label(RichText::new(trf("· {} doppelt", &[&hidden_dups])).size(12.0).color(theme::faint()))
                        .on_hover_text(tr("Kopien desselben Titels sind ausgeblendet. Abschalten in der erweiterten Suche (Lupe)."));
                }
                if !sel_rows.is_empty() {
                    ui.label(RichText::new(trf("· {} ausgewählt", &[&sel_rows.len()])).font(fonts::list(12.5)).color(theme::ink()));
                }
                if vlist.is_some() {
                    if !missing.is_empty() {
                        let tip = if hist_day.is_some() {
                            tr("Diese Dateien gibt es nicht mehr an ihrem Platz. Sie bleiben in der Historie, lassen sich aber nicht abspielen.")
                        } else {
                            tr("Diese Dateien gibt es nicht mehr an ihrem Platz. Sie bleiben in der Kiste, lassen sich aber nicht abspielen.")
                        };
                        ui.label(RichText::new(trf("{} nicht gefunden", &[&missing.len()])).size(12.0).color(theme::yellow())).on_hover_text(tip);
                    }
                    return;
                }
                let all_recursive = dirs.iter().all(|d| self.recursive(d));
                let mut rec = all_recursive;
                let tip = tr("Auch alle Unterordner durchsuchen. Bei Laufwerken und dem Benutzerordner ist das anfangs aus, damit nicht die ganze Platte durchsucht wird. Systemordner werden immer ausgelassen.");
                if ui.checkbox(&mut rec, tr("Mit Unterordnern")).on_hover_text(tip).changed() {
                    self.set_recursive(rec, out);
                }
                if self.stopped {
                    ui.label(RichText::new(tr("Suche angehalten")).size(12.0).color(theme::yellow()));
                } else if self.limited {
                    ui.label(RichText::new(trf("Nur die ersten {} Titel. Für mehr einen Unterordner wählen.", &[&SCAN_LIMIT])).size(12.0).color(theme::yellow()));
                }
                if let Some(e) = &self.error {
                    ui.label(RichText::new(e).size(12.0).color(theme::cue()));
                }
            });
            self.head_widths.0 = left.response.rect.width();
            if !wrap_tools {
                tools_w = list_tools(ui, ctx, row_paths, data.missing_analysis, &sel_paths, vlist.is_some(), hist_day, saved_set.as_deref(), out);
            }
        });
        if wrap_tools {
            // Eigene Zeile mit fester Breite: reicht sie nicht, verschwinden die linken Tasten hinter der Kante,
            // statt die ganze Liste darunter nach links zu schieben (die A/B-Tasten bleiben rechts sichtbar)
            let row = Rect::from_min_size(ui.cursor().min, vec2(ui.available_width(), theme::CTRL_H));
            let mut child = ui.new_child(egui::UiBuilder::new().max_rect(row).layout(egui::Layout::left_to_right(egui::Align::Center)));
            child.set_clip_rect(row.intersect(ui.clip_rect()));
            tools_w = list_tools(&mut child, ctx, row_paths, data.missing_analysis, &sel_paths, vlist.is_some(), hist_day, saved_set.as_deref(), out);
            ui.advance_cursor_after_rect(row);
        }
        self.head_widths.1 = tools_w;

        // Gefundene Titel einer intelligenten Kiste ausliefern, sobald Suche und Tags fertig sind
        self.smart_ready(ctx, &data.paths, ui.input(|i| i.time), out);
        if vlist.is_none() {
            self.smart_bar(ui, searching, out);
        }
        // Kiste: Notiz über der Liste (Anlass, Ablauf, Wünsche)
        if let Some(l) = saved_id.as_deref().and_then(|id| ctx.saved.list(id)) {
            self.note_area(ui, &l.id, &l.note, out);
        }
        if !self.adv.is_empty() {
            self.filter_bar(ui);
        }

        if total_count == 0 {
            ui.add_space(20.0);
            let text = if hist_day.is_some() {
                tr("An diesem Tag ist nichts mehr eingetragen.")
            } else if saved_id.is_some() {
                tr("Noch leer. Titel aus der Titelliste oder aus Playlist A/B hierher ziehen.")
            } else if self.scanning {
                tr("Suche läuft …")
            } else if !dirs.iter().all(|d| self.recursive(d)) {
                tr("Keine Audiodateien direkt in diesem Ordner. „Mit Unterordnern“ durchsucht auch die Ordner darin.")
            } else {
                tr("Keine Audiodateien in diesem Ordner und seinen Unterordnern.")
            };
            ui.vertical_centered(|ui| ui.label(RichText::new(text).color(theme::faint())));
            if let Some(id) = &saved_id {
                self.saved_drop_zone(ui, list_area, id, true, out);
            }
            return;
        }

        // Unterordner nur, wenn die Titel aus mehreren Ordnern kommen
        let cols: Vec<TrackColumn> = std::iter::once(TrackColumn::Title)
            .chain(self.columns.iter().copied().filter(|c| *c != TrackColumn::Subfolder || has_subfolders))
            .collect();
        let spacing = ui.spacing().item_spacing.x;
        // In der Historie vorn Uhrzeit und Player
        // Historie: Uhrzeit und Player; Set: nur die Seite
        let hist_cols = hist_day.is_some();
        let deck_col = hist_cols || vlist.as_ref().is_some_and(|v| v.set);
        // Gespeicherte Playlist ohne Sortierung: Ziehen auf eine Zeile fügt dort ein bzw. sortiert um
        let reorder = saved_id.is_some() && self.sort.is_none();
        let mut drop_at: Option<(usize, DragItem)> = None;
        let mut drop_line: Option<(f32, egui::Rangef)> = None;
        let mut drag_slots: Option<Vec<usize>> = None;
        let (clock_w, deck_w) = (60.0, 22.0);
        // Feste Spalten (Vorhören, Nummer, A/B, ggf. Uhrzeit und Player) samt Abständen
        let fixed_w = 30.0 + 40.0 + 80.0 + spacing * (cols.len() + 3) as f32 + if hist_cols { clock_w + spacing } else { 0.0 } + if deck_col { deck_w + spacing } else { 0.0 };
        // Platz für die Spalten mit veränderbarer Breite
        let space = ui.available_width() - fixed_w;
        let col_widths = fit_widths(&cols, |c| self.widths.get(&c).copied(), |c| self.width(c), space);
        // Hängen die Breiten gerade vom Platz ab (Titel füllt oder Spalten geben nach), rechnet egui sie bei
        // geänderter Fenstergröße neu; sonst behält die Tabelle die gezogenen Breiten
        let flexible = !self.widths.contains_key(&TrackColumn::Title)
            || cols.iter().zip(&col_widths).any(|(c, w)| (self.width(*c) - w).abs() > 0.5);
        let fill_key: Vec<i32> = if flexible { col_widths.iter().map(|w| (w / 4.0).round() as i32).collect() } else { Vec::new() };
        // Tatsächliche Breiten der Spalten in diesem Bild, aus dem Tabellenkopf gemessen
        let mut measured: Vec<f32> = Vec::new();
        let mut header_resp: Option<egui::Response> = None;
        let mut menu_button: Option<egui::Response> = None;
        // Angeklickter Spaltenkopf: Some(None) = „#“ (ursprüngliche Reihenfolge)
        let mut sort_click: Option<Option<TrackColumn>> = None;
        let sort = self.sort;
        if rows.is_empty() && searching {
            ui.add_space(20.0);
            ui.vertical_centered(|ui| ui.label(RichText::new(tr("Keine Titel passen zur Suche.")).color(theme::faint())));
            return;
        }
        let remove_kind = vlist.as_ref().map(|v| v.kind.owned());
        // Rahmen ziehen: läuft er, markiert er die Zeilen zwischen Anfang und Zeiger
        let band_id = ui.id().with("band");
        let mut band = crate::band::Band::load(ui.ctx(), band_id);
        let mut band_anchor: Option<Rect> = None;
        let mut band_first: Option<usize> = None;
        let mut band_scrolled = false;
        // Unterkante der letzten Zeile, falls zu sehen: darunter liegt der leere Bereich, in dem ein Rahmen auch beginnen kann
        let mut last_bottom: Option<f32> = None;
        // Eine Zelle kennt nur ihren eigenen Ausschnitt; der ganze Sichtbereich stammt aus dem letzten Bild
        let rows_clip = self.rows_clip;
        let mut seen_clip = Rect::NOTHING;
        let picked = &mut self.picked;
        // Spalte „#“ nur so breit wie die längste Nummer (mindestens zwei Ziffern) plus kleiner Abstand zum Titel
        let digits = rows.len().max(1).ilog10() as usize + 1;
        let num_w = {
            let font = egui::FontId::monospace(11.0);
            let w = ui.painter().layout_no_wrap("0".repeat(digits.max(2)), font, theme::faint()).size().x;
            (w + 4.0).ceil()
        };
        let table_id = ("tracks", self.table_gen, fill_key, &cols, hist_cols, deck_col);
        ui.visuals_mut().selection.bg_fill = theme::row_selected();
        // Text ausgewählter Zeilen behält seine Farbe (egui färbt ihn sonst einheitlich ein)
        ui.visuals_mut().selection.stroke.color = theme::ink();
        // Sind die Spalten breiter als die Liste, lässt sie sich waagerecht schieben
        egui::ScrollArea::horizontal().id_salt("tracks_h").auto_shrink([false, false]).show(ui, |ui| {
            // Rahmen der Auswahl erst nach der Tabelle zeichnen, sonst überdeckt die nächste Zeile ihn im Zwischenraum
            let mut frames: Vec<(egui::Rect, bool, bool)> = Vec::new();
            // Sichtbarer Bereich der Tabellenzeilen (ohne Kopf), zusammengesetzt aus den Zellen
            let mut body_clip = egui::Rect::NOTHING;
            // Breite der Tabelle: Liegt der Zeiger darin auf Höhe einer Zeile, zeigt sie ihre Tasten
            let table_x = ui.available_rect_before_wrap().x_range();
            let pointer = ui.ctx().pointer_hover_pos();
            let mut table = TableBuilder::new(ui)
                // Eigene Kennung je Spaltensatz, damit egui keine Breiten einer anderen Aufteilung übernimmt
                .id_salt(table_id)
                .striped(true)
                // Inhalt jeder Zelle senkrecht mittig zur Zebra-Zeile
                .cell_layout(egui::Layout::left_to_right(egui::Align::Center))
                .sense(Sense::click_and_drag())
                .auto_shrink([false, false])
                // Ohne das hält egui die Tabelle mindestens 200 Punkte hoch und bläht den Ordnerbereich auf
                .min_scrolled_height(0.0)
                .column(Column::exact(30.0))
                .column(Column::exact(num_w));
            if let Some(r) = scroll_row {
                table = table.scroll_to_row(r, None);
            }
            if hist_cols {
                table = table.column(Column::exact(clock_w));
            }
            if deck_col {
                table = table.column(Column::exact(deck_w));
            }
            // Jede Spalte zieht man an ihrem rechten Rand; was rechts davon liegt, rückt mit
            for (c, w) in cols.iter().zip(&col_widths) {
                table = table.column(Column::initial(*w).at_least(c.min_width()).at_most(1200.0).clip(true).resizable(true));
            }
            table
                // Leerer Rest vor den A/B-Tasten: das Ziehen einer Spalte verschiebt keine andere,
                // und die Tasten bleiben am rechten Rand
                .column(Column::remainder())
                .column(Column::exact(80.0))
                .header(20.0, |mut h| {
                    let head = |ui: &mut egui::Ui, t: &str| {
                        ui.add(egui::Label::new(RichText::new(t).size(10.5).color(theme::faint())).truncate().selectable(false));
                    };
                    h.col(|ui| head(ui, ""));
                    let (_, r) = h.col(|ui| head(ui, "#"));
                    if sort.is_some() && r.on_hover_cursor(CursorIcon::PointingHand).on_hover_text(tr("Ursprüngliche Reihenfolge")).clicked() {
                        sort_click = Some(None);
                    }
                    if hist_cols {
                        h.col(|ui| head(ui, &tr("Gespielt").to_uppercase()));
                    }
                    if deck_col {
                        h.col(|ui| head(ui, ""));
                    }
                    for c in &cols {
                        let dir = sort.filter(|(s, _)| s == c).map(|(_, desc)| desc);
                        let (_, r) = h.col(|ui| {
                            measured.push(ui.max_rect().width());
                            sort_head(ui, &tr(c.name()).to_uppercase(), dir);
                        });
                        let tip = match dir {
                            None => tr("Aufsteigend sortieren"),
                            Some(false) => tr("Absteigend sortieren"),
                            Some(true) => tr("Sortierung aufheben"),
                        };
                        if r.on_hover_cursor(CursorIcon::PointingHand).on_hover_text(tip).clicked() {
                            sort_click = Some(Some(*c));
                        }
                    }
                    h.col(|_| {});
                    h.col(|ui| {
                        let b = Button::new(RichText::new(tr("SPALTEN")).size(10.5).color(theme::faint())).frame(false);
                        menu_button = Some(ui.add(b).on_hover_text(tr("Spalten auswählen (auch mit Rechtsklick auf den Tabellenkopf)")));
                    });
                    header_resp = Some(h.response());
                })
                .body(|body| {
                    body.rows(26.0, rows.len(), |mut row| {
                        let i = row.index();
                        let r = &rows[i];
                        let path = &r.path;
                        let entry = entry_of(r);
                        let gone = remove_kind.is_some() && missing.contains(&r.slot);
                        if !gone && !ctx.metas.contains_key(path) {
                            out.push(BrowserAction::ShowMeta(path.clone()));
                        }
                        let m = meta_for(ctx.metas, path, entry);
                        let previewing = ctx.preview == Some(path.as_path());
                        let in_sel = picked.contains(r);
                        // Gilt eine Aktion dieser Zeile für die ganze Auswahl oder nur für diesen Titel?
                        let targets = || if in_sel { sel_paths.clone() } else if gone { Vec::new() } else { vec![path.clone()] };
                        row.set_selected(in_sel);
                        // Kopfhörer- und A/B-Tasten nur bei Bedarf: Maus über der Zeile, markiert oder beim Vorhören
                        let mut hot = previewing || in_sel;
                        row.col(|ui| {
                            body_clip = body_clip.union(ui.clip_rect());
                            // Am Rand mitscrollen (einmal je Bild, aus einer Zelle heraus erreicht es die Tabelle)
                            if band.is_some() && !std::mem::replace(&mut band_scrolled, true) {
                                crate::band::Band::autoscroll(ui, rows_clip);
                            }
                            let rows_y = ui.max_rect().y_range();
                            hot |= pointer.is_some_and(|pt| rows_y.contains(pt.y) && table_x.contains(pt.x) && ui.clip_rect().y_range().contains(pt.y));
                            if hot && !gone && crate::hw::preview_button(ui, vec2(28.0, 20.0), previewing).clicked() {
                                out.push(if previewing { BrowserAction::StopPreview } else { BrowserAction::Preview(path.clone()) });
                            }
                        });
                        row.col(|ui| {
                            ui.label(RichText::new(format!("{:02}", i + 1)).monospace().size(11.0).color(theme::faint()));
                        });
                        if hist_cols {
                            row.col(|ui| {
                                let t = entry.map(|e| e.clock()).unwrap_or_default();
                                ui.label(RichText::new(if t.is_empty() { "–".into() } else { t }).monospace().size(12.0).color(theme::dim()));
                            });
                        }
                        if deck_col {
                            row.col(|ui| {
                                if let Some(d) = entry.and_then(|e| e.deck).map(usize::from).filter(|d| *d < 2) {
                                    ui.label(RichText::new(theme::deck_letter(d)).font(fonts::bold(12.0)).color(theme::deck_color(d)));
                                }
                            });
                        }
                        // Voller Text der abgeschnittenen Zelle unter der Maus, als Tooltip der Zeile
                        let mut tip: Option<String> = None;
                        // Fehlende Dateien ausgegraut
                        let shade = |c: egui::Color32| if gone { theme::faint().gamma_multiply(0.8) } else { c };
                        for c in &cols {
                            row.col(|ui| {
                                if *c == TrackColumn::Rating {
                                    let stars = ctx.ratings.stars(path, ctx.metas.get(path));
                                    let rect = Rect::from_min_size(ui.max_rect().left_top(), vec2(ui.max_rect().width().min(80.0), ui.max_rect().height())).shrink2(vec2(0.0, 5.0));
                                    if let Some(stars) = crate::hw::star_rating(ui, ui.id().with("stars"), rect, stars, !gone, hot) {
                                        out.push(BrowserAction::Rate { paths: targets(), stars });
                                    }
                                    return;
                                }
                                if *c == TrackColumn::Popularity {
                                    if !gone {
                                        popularity_cell(ui, ctx.popularity.of(path, &m), &mut tip);
                                    }
                                    return;
                                }
                                let text_cell = |t: &str, size: f32, color| RichText::new(t).font(fonts::list(size)).color(shade(color));
                                let number_cell = |t: &str| RichText::new(t).monospace().size(12.0).color(shade(theme::dim()));
                                let text = match c {
                                    TrackColumn::Title => {
                                        let t = text_cell(&m.title, 12.5, theme::ink());
                                        if gone { t.strikethrough() } else { t }
                                    }
                                    TrackColumn::Artist => text_cell(&m.artist, 12.5, theme::dim()),
                                    TrackColumn::Album => text_cell(&m.album, 12.5, theme::dim()),
                                    TrackColumn::Genre => text_cell(&m.genre, 12.0, theme::dim()),
                                    TrackColumn::Year => number_cell(&m.year),
                                    TrackColumn::Comment => text_cell(&m.comment, 12.0, theme::faint()),
                                    // Unterordner relativ zum ausgewählten Ordner, leer für Titel direkt darin
                                    TrackColumn::Subfolder => text_cell(&subfolder(&dirs, path), 12.0, theme::faint()),
                                    TrackColumn::FileName => {
                                        text_cell(&path.file_name().unwrap_or_default().to_string_lossy(), 12.0, theme::faint())
                                    }
                                    TrackColumn::Format => {
                                        let ext = path.extension().unwrap_or_default().to_string_lossy().to_uppercase();
                                        text_cell(&ext, 11.5, theme::faint())
                                    }
                                    TrackColumn::Bpm => {
                                        let bpm = ctx.bpms.get(path).copied().or(m.bpm);
                                        number_cell(&bpm.map(|b| format!("{b:.0}")).unwrap_or_else(|| "–".into()))
                                    }
                                    // Farbe nach dem Camelot-Rad, wie in Playlist und Player
                                    TrackColumn::Rating | TrackColumn::Popularity => unreachable!("oben gezeichnet"),
                                    TrackColumn::Plays => match ctx.plays.get(path) {
                                        Some(n) => number_cell(&format!("{n}×")),
                                        None => number_cell(""),
                                    },
                                    TrackColumn::Key => match key_of(ctx.metas, ctx.keys, path) {
                                        Some(k) => text_cell(&k.label(), 12.5, theme::key_color(k)),
                                        None => number_cell("–"),
                                    },
                                    TrackColumn::Time => {
                                        // „…“ = Tags werden noch gelesen; fehlende Dateien ohne bekannte Länge zeigen „–“
                                        let t = if m.duration_secs > 0.0 { fmt_time(m.duration_secs) } else if gone { "–".into() } else { "…".into() };
                                        number_cell(&t)
                                    }
                                };
                                elided_cell(ui, text, &mut tip);
                            });
                        }
                        let mut right_edge = f32::INFINITY;
                        row.col(|_| {});
                        row.col(|ui| {
                            right_edge = ui.max_rect().right() + ui.spacing().item_spacing.x / 2.0;
                            // Feste Größe, damit die Tasten in die Zeilenhöhe passen und mittig sitzen
                            for list in [0usize, 1].into_iter().filter(|_| hot) {
                                let letter = theme::deck_letter(list);
                                let b = crate::hw::button(ui, vec2(30.0, 20.0), letter, fonts::bold(12.0), crate::hw::Look::Color(theme::deck_color(list)), false, !gone);
                                let hint = if in_sel && sel_rows.len() > 1 {
                                    trf("Auswahl ({} Titel) in Playlist {}", &[&sel_paths.len(), &letter])
                                } else {
                                    trf("In Playlist {}", &[&letter])
                                };
                                if b.on_hover_text(hint).clicked() {
                                    out.push(BrowserAction::Add { list, paths: targets() });
                                }
                            }
                        });
                        let mut resp = row.response();
                        if gone {
                            tip = Some(trf("Datei nicht gefunden: {}", &[&path.display()]));
                        }
                        if let Some(t) = tip {
                            resp = resp.on_hover_ui_at_pointer(|ui| {
                                ui.label(t);
                            });
                        }
                        if in_sel {
                            // Rahmen um die Auswahl; zusammenhängende Zeilen bekommen einen gemeinsamen Rahmen
                            let above = i > 0 && picked.contains(&rows[i - 1]);
                            let below = rows.get(i + 1).is_some_and(|p| picked.contains(p));
                            // Die Zeilenfläche reicht über die letzte Spalte hinaus; der Rahmen endet an der Spalte
                            // Wie die Hinterlegung über den halben Zeilenabstand hinweg, damit die Kanten durchlaufen
                            let gap = resp.ctx.global_style().spacing.item_spacing.y / 2.0;
                            let mut fr = resp.rect.expand2(vec2(-1.0, gap)).shrink(0.75);
                            fr.max.x = fr.max.x.min(right_edge - 1.5);
                            frames.push((fr, above, below));
                        }
                        if resp.clicked() {
                            let m = resp.ctx.input(|i| i.modifiers);
                            picked.click(rows, r, m.command, m.shift);
                        }
                        if resp.secondary_clicked() && !in_sel {
                            picked.select_only(r);
                        }
                        if resp.clicked() || resp.secondary_clicked() {
                            crate::keynav::focus(&resp.ctx, KeyList::Browser);
                        }
                        if i + 1 == rows.len() {
                            last_bottom = Some(resp.rect.bottom());
                        }
                        if let Some(b) = band.as_mut() {
                            band_first.get_or_insert(i);
                            if i == b.anchor {
                                band_anchor = Some(resp.rect);
                            }
                            let gap = resp.ctx.global_style().spacing.item_spacing.y / 2.0;
                            if crate::band::Band::pointer_y(&resp.ctx, rows_clip).is_some_and(|y| resp.rect.expand2(vec2(0.0, gap)).y_range().contains(y)) {
                                b.current = i;
                            }
                        }
                        // ⌘/Strg + Ziehen zieht einen Rahmen, sonst werden die Titel gezogen (Drag & Drop)
                        if resp.drag_started() && resp.ctx.input(|i| i.modifiers.command) {
                            band = Some(crate::band::Band::begin(&resp.ctx, i, resp.rect));
                            picked.select_only(r);
                            crate::keynav::focus(&resp.ctx, KeyList::Browser);
                        } else if resp.drag_started() {
                            let t = targets();
                            if !t.is_empty() {
                                resp.dnd_set_drag_payload(DragItem::Files(t));
                                drag_slots = Some(if in_sel { sel_rows.iter().filter(|r| !missing.contains(&r.slot)).map(|r| r.slot).collect() } else { vec![r.slot] });
                            }
                        }
                        // Titel über dieser Zeile einer gespeicherten Playlist: davor oder dahinter einfügen
                        if reorder
                            && egui::DragAndDrop::has_payload_of_type::<DragItem>(&resp.ctx)
                            && let Some(pt) = resp.ctx.pointer_latest_pos().filter(|pt| resp.rect.y_range().contains(pt.y) && table_x.contains(pt.x))
                        {
                            let lower = pt.y > resp.rect.center().y;
                            let before = r.slot + usize::from(lower);
                            let gap = resp.ctx.global_style().spacing.item_spacing.y / 2.0;
                            let y = if lower { resp.rect.bottom() + gap } else { resp.rect.top() - gap };
                            drop_line = Some((y, resp.rect.x_range()));
                            if resp.ctx.input(|i| i.pointer.any_released())
                                && let Some(item) = egui::DragAndDrop::take_payload::<DragItem>(&resp.ctx)
                            {
                                drop_at = Some((before, (*item).clone()));
                            }
                        }
                        // In der Historie und in gespeicherten Playlists lassen sich Einträge (auch fehlende) entfernen
                        let remove = remove_kind.as_ref().map(|kind| {
                            let slots = if in_sel { sel_rows.iter().map(|r| r.slot).collect() } else { vec![r.slot] };
                            kind.with(slots)
                        });
                        resp.context_menu(|ui| track_menu(ui, &targets(), remove.clone(), ctx, out));
                    });
                });
            seen_clip = body_clip;
            // Leerer Bereich unter der letzten Zeile: Ziehen beginnt dort einen Rahmen
            let n = rows.len();
            // Die Zellen kennen nur ihre Zeilen; unten endet der leere Bereich am Rand der Liste
            let list_bottom = ui.clip_rect().bottom();
            if let Some(top) = last_bottom.filter(|t| t.is_finite() && *t < list_bottom - 2.0) {
                let empty = Rect::from_x_y_ranges(table_x, (top + 1.0)..=list_bottom);
                let resp = ui.interact(empty, ui.id().with("tracks-empty"), Sense::click_and_drag());
                if resp.drag_started() {
                    band = Some(crate::band::Band::begin(ui.ctx(), n, empty));
                    picked.clear();
                    crate::keynav::focus(ui.ctx(), KeyList::Browser);
                }
                if resp.clicked() {
                    picked.clear();
                }
                if let Some(b) = band.as_mut() {
                    if b.anchor >= n {
                        band_anchor = Some(empty);
                    }
                    if crate::band::Band::pointer_y(ui.ctx(), rows_clip).is_some_and(|y| y > top) {
                        b.current = n;
                    }
                }
            }
            if let Some(b) = &band {
                b.paint(ui, body_clip, band_anchor, band_first.is_some_and(|f| b.anchor < f));
            }
            if let Some((y, x)) = drop_line {
                let clip = egui::Rect::from_x_y_ranges(x, body_clip.y_range().expand(2.0));
                egui::Painter::new(ui.ctx().clone(), ui.layer_id(), clip).hline(x, y, egui::Stroke::new(2.5, theme::select_accent()));
            }
            let stroke = egui::Stroke::new(1.5, theme::select_accent());
            for (r, above, below) in frames {
                let clip = egui::Rect::from_x_y_ranges(r.expand(2.0).x_range(), body_clip.y_range()).intersect(ui.clip_rect());
                let p = egui::Painter::new(ui.ctx().clone(), ui.layer_id(), clip);
                p.vline(r.left(), r.y_range(), stroke);
                p.vline(r.right(), r.y_range(), stroke);
                if !above {
                    p.hline(r.x_range(), r.top(), stroke);
                }
                if !below {
                    p.hline(r.x_range(), r.bottom(), stroke);
                }
            }
        });
        self.rows_clip = seen_clip;
        if let Some(b) = band {
            b.apply(&mut self.picked, rows);
            b.store(ui.ctx(), band_id);
        }
        if let Some(c) = sort_click {
            self.click_sort(c, out);
        }
        if let Some(id) = &saved_id {
            if let Some(slots) = drag_slots {
                self.saved_drag = Some((id.clone(), slots));
            }
            match drop_at {
                Some((before, item)) => self.saved_dropped(id, item, Some(before), out),
                // Unter den Zeilen oder sortiert: ans Ende
                None => self.saved_drop_zone(ui, list_area, id, drop_line.is_none(), out),
            }
        }
        // Spaltenwahl: Rechtsklick auf den Kopf oder Taste „Spalten“; bleibt beim Anhaken offen
        if let Some(h) = header_resp {
            egui::Popup::context_menu(&h)
                .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
                .show(|ui| self.columns_menu(ui, out));
        }
        if let Some(b) = menu_button {
            egui::Popup::menu(&b)
                .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
                .show(|ui| self.columns_menu(ui, out));
        }
        // Gezogene Breiten merken, sobald die Maus losgelassen ist
        // Im unsichtbaren Messdurchgang von egui haben die Zellen noch keine Fläche
        let valid = measured.len() == cols.len() && measured.iter().all(|w| w.is_finite() && *w > 0.0);
        if valid && !ui.is_sizing_pass() && !ui.input(|i| i.pointer.any_down()) {
            let mut changed = false;
            for (c, (w, old)) in cols.iter().zip(measured.iter().zip(&col_widths)) {
                if (w - old).abs() > 0.5 {
                    self.widths.insert(*c, w.round());
                    changed = true;
                }
            }
            if changed {
                self.columns_changed(out);
            }
        }
    }
}

/// Kopf einer sortierbaren Spalte; `dir` = sortiert (absteigend?), dann mit Dreieck hinter dem Namen.
fn sort_head(ui: &mut egui::Ui, text: &str, dir: Option<bool>) {
    let color = if dir.is_some() { theme::ink() } else { theme::faint() };
    let arrow_w = if dir.is_some() { 12.0 } else { 0.0 };
    let label = egui::Label::new(RichText::new(text).size(10.5).color(color)).truncate().selectable(false);
    let r = ui.scope(|ui| {
        ui.set_max_width((ui.available_width() - arrow_w).max(0.0));
        ui.add(label)
    });
    if let Some(desc) = dir {
        let c = egui::pos2(r.inner.rect.right() + 7.0, r.inner.rect.center().y);
        let (w, h) = (3.5, 3.0);
        let pts = if desc {
            vec![c + vec2(-w, -h), c + vec2(w, -h), c + vec2(0.0, h)]
        } else {
            vec![c + vec2(-w, h), c + vec2(w, h), c + vec2(0.0, -h)]
        };
        ui.painter().add(egui::Shape::convex_polygon(pts, theme::select_accent(), egui::Stroke::NONE));
    }
}

/// Wert einer Zeile zum Sortieren; `None` = leer, steht immer am Ende.
#[derive(Debug)]
enum SortKey {
    Text(String),
    Number(f64),
}

/// Angaben zu einem Titel, die nicht in den Tags stehen (ermittelt, bewertet, gezählt).
struct Known {
    bpm: Option<f32>,
    key: Option<Camelot>,
    stars: u8,
    plays: u32,
    /// Beliebtheit: Länge des Balkens (Anteil am größten Hit der Gruppe) und Wiedergaben bei ListenBrainz.
    popularity: Option<(f32, u64)>,
}

fn sort_key(col: TrackColumn, m: &TrackMeta, path: &Path, dirs: &[PathBuf], known: Known) -> Option<SortKey> {
    let Known { bpm, key, stars, plays, popularity } = known;
    let text = |t: &str| (!t.trim().is_empty()).then(|| SortKey::Text(fold(t)));
    match col {
        TrackColumn::Title => text(&m.title),
        TrackColumn::Artist => text(&m.artist),
        TrackColumn::Album => text(&m.album),
        TrackColumn::Genre => text(&m.genre),
        TrackColumn::Comment => text(&m.comment),
        TrackColumn::Subfolder => text(&subfolder(dirs, path)),
        TrackColumn::FileName => text(&path.file_name().unwrap_or_default().to_string_lossy()),
        TrackColumn::Format => text(&path.extension().unwrap_or_default().to_string_lossy()),
        TrackColumn::Year => m.year.trim().parse::<f64>().ok().map(SortKey::Number),
        TrackColumn::Bpm => bpm.or(m.bpm).map(|b| SortKey::Number(b as f64)),
        // Reihenfolge des Rades: 1A, 1B, 2A, …
        TrackColumn::Key => key.map(|k| SortKey::Number(k.code() as f64)),
        // Unbewertete und nie gespielte Titel stehen wie leere Werte am Ende
        TrackColumn::Rating => (stars > 0).then_some(SortKey::Number(stars as f64)),
        TrackColumn::Plays => (plays > 0).then_some(SortKey::Number(plays as f64)),
        // Wie der Balken (Anteil am größten Hit des Albums bzw. Ordners), bei gleichem Balken nach Wiedergaben;
        // so werden die Balken absteigend von oben nach unten kürzer
        TrackColumn::Popularity => popularity.map(|(share, n)| SortKey::Number(share as f64 * 1e12 + n as f64)),
        TrackColumn::Time => (m.duration_secs > 0.0).then_some(SortKey::Number(m.duration_secs)),
    }
}

/// Sind BPM und Tonart bekannt (aus dem Tag oder gemerkt; auch „Tonart unsicher“ gilt als bekannt)?
fn analyzed(ctx: &BrowserCtx<'_>, p: &Path) -> bool {
    let tag = ctx.metas.get(p);
    (ctx.bpms.contains_key(p) || tag.is_some_and(|m| m.bpm.is_some())) && (ctx.keys.contains_key(p) || tag.is_some_and(|m| m.key.is_some()))
}

/// Tonart eines Titels: aus dem Tag, sonst aus der Erkennung.
pub fn key_of(metas: &HashMap<PathBuf, TrackMeta>, keys: &HashMap<PathBuf, Option<Camelot>>, p: &Path) -> Option<Camelot> {
    metas.get(p).and_then(|m| m.key).or_else(|| keys.get(p).copied().flatten())
}

/// Gleich lang genug, um als derselbe Titel zu gelten (Sekunden).
const DUPLICATE_SECS: f64 = 3.0;

/// Lässt von mehreren Exemplaren desselben Titels nur das erste stehen. Derselbe Titel = gleicher
/// Interpret und Titel aus den Tags (ohne Tags: gleicher Dateiname), Groß/Klein, Umlaute und Satzzeichen
/// egal, und höchstens `DUPLICATE_SECS` Unterschied in der Länge (Live- oder Extended-Fassung bleibt).
fn without_duplicates<'a>(rows: Vec<Row>, meta: impl Fn(&Path) -> Option<&'a TrackMeta>) -> Vec<Row> {
    let flags = duplicate_flags(rows.iter().map(|r| r.path.as_path()), meta);
    rows.into_iter().zip(flags).filter(|(_, dup)| !dup).map(|(r, _)| r).collect()
}

/// Für jeden Pfad, ob er ein weiteres Exemplar eines früheren ist (Regeln wie [`without_duplicates`]).
pub fn duplicate_flags<'a, 'p>(paths: impl IntoIterator<Item = &'p Path>, meta: impl Fn(&Path) -> Option<&'a TrackMeta>) -> Vec<bool> {
    let key = |t: &str| fold(t).split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).collect::<Vec<_>>().join(" ");
    let mut seen: HashMap<String, Vec<f64>> = HashMap::new();
    paths
        .into_iter()
        .map(|path| {
            let m = meta(path);
            let (k, secs) = match m {
                Some(m) if !m.title.trim().is_empty() => (format!("{}\u{1f}{}", key(&m.artist), key(&m.title)), m.duration_secs),
                _ => (key(&path.file_stem().unwrap_or_default().to_string_lossy()), m.map_or(0.0, |m| m.duration_secs)),
            };
            let lens = seen.entry(k).or_default();
            // Unbekannte Länge (0) passt zu allem
            if lens.iter().any(|&l| l == 0.0 || secs == 0.0 || (l - secs).abs() <= DUPLICATE_SECS) {
                return true;
            }
            lens.push(secs);
            false
        })
        .collect()
}

/// Kleinbuchstaben, Umlaute wie ihr Grundbuchstabe („Ärzte“ bei A), führende Artikel bleiben.
pub fn fold(t: &str) -> String {
    t.trim()
        .chars()
        .flat_map(char::to_lowercase)
        .map(|c| match c {
            'ä' | 'à' | 'á' | 'â' | 'å' => 'a',
            'ö' | 'ò' | 'ó' | 'ô' => 'o',
            'ü' | 'ù' | 'ú' | 'û' => 'u',
            'é' | 'è' | 'ê' | 'ë' => 'e',
            'í' | 'ì' | 'î' | 'ï' => 'i',
            'ç' => 'c',
            'ñ' => 'n',
            'ß' => 's',
            c => c,
        })
        .collect()
}

/// Vergleicht Texte mit Zahlen darin nach ihrem Wert („Track 2“ vor „Track 10“).
fn natural_cmp(a: &str, b: &str) -> std::cmp::Ordering {
    use std::cmp::Ordering;
    let (mut a, mut b) = (a.chars().peekable(), b.chars().peekable());
    loop {
        match (a.peek().copied(), b.peek().copied()) {
            (None, None) => return Ordering::Equal,
            (None, _) => return Ordering::Less,
            (_, None) => return Ordering::Greater,
            (Some(x), Some(y)) if x.is_ascii_digit() && y.is_ascii_digit() => {
                let num = |it: &mut std::iter::Peekable<std::str::Chars>| {
                    let mut s = String::new();
                    while let Some(c) = it.peek().copied().filter(char::is_ascii_digit) {
                        s.push(c);
                        it.next();
                    }
                    s
                };
                let (x, y) = (num(&mut a), num(&mut b));
                let (xt, yt) = (x.trim_start_matches('0'), y.trim_start_matches('0'));
                let o = xt.len().cmp(&yt.len()).then_with(|| xt.cmp(yt)).then_with(|| x.len().cmp(&y.len()));
                if o != Ordering::Equal {
                    return o;
                }
            }
            (Some(x), Some(y)) => {
                if x != y {
                    return x.cmp(&y);
                }
                a.next();
                b.next();
            }
        }
    }
}

/// Reihenfolge der Zeilen (Stellen in `keys`); leere Werte immer am Ende, Gleiches bleibt in der alten Reihenfolge.
fn sort_order(keys: &[Option<SortKey>], desc: bool) -> Vec<usize> {
    use std::cmp::Ordering;
    let mut order: Vec<usize> = (0..keys.len()).collect();
    order.sort_by(|&i, &j| match (&keys[i], &keys[j]) {
        (None, None) => Ordering::Equal,
        (None, _) => Ordering::Greater,
        (_, None) => Ordering::Less,
        (Some(a), Some(b)) => {
            let o = match (a, b) {
                (SortKey::Text(a), SortKey::Text(b)) => natural_cmp(a, b),
                (SortKey::Number(a), SortKey::Number(b)) => a.total_cmp(b),
                (SortKey::Text(_), SortKey::Number(_)) => Ordering::Greater,
                (SortKey::Number(_), SortKey::Text(_)) => Ordering::Less,
            };
            if desc { o.reverse() } else { o }
        }
    });
    order
}

/// Zelle mit Text, der bei zu schmaler Spalte mit „…“ endet. Ist er abgeschnitten und steht die Maus
/// darüber, landet der volle Text in `tip`. Der eigene Tooltip des Labels kommt unter der anklickbaren
/// Zeile nicht zuverlässig an, deshalb zeigt ihn die Zeile.
fn elided_cell(ui: &mut egui::Ui, text: RichText, tip: &mut Option<String>) {
    let full_w = egui::WidgetText::from(text.clone())
        .into_galley(ui, Some(egui::TextWrapMode::Extend), f32::INFINITY, egui::FontSelection::Default)
        .size()
        .x;
    if full_w > ui.available_width() + 0.5 && ui.rect_contains_pointer(ui.max_rect()) {
        *tip = Some(text.text().to_owned());
    }
    ui.add(egui::Label::new(text).truncate().show_tooltip_when_elided(false).selectable(false));
}

/// Tooltip zu „Analysieren (BPM, Tonart)“ in den Titelmenüen von Browser und Playlist.
pub const ANALYZE_HINT: &str = "Tempo und Tonart im Hintergrund neu ermitteln, auch wenn Angaben im Tag stehen. Die Werte werden gemerkt.";

/// Tasten über der Titelliste (Analysieren, in Playlist A/B), rechtsbündig. Liefert die belegte Breite.
/// `history` = Datum, wenn ein Tag der Historie gezeigt wird (dann gibt es „Wiederherstellen“).
/// `rows_missing_analysis` = Titel der Liste ohne bekannte BPM oder Tonart (vorberechnet, die Liste kann sehr lang sein).
#[allow(clippy::too_many_arguments)]
fn list_tools(ui: &mut egui::Ui, ctx: &BrowserCtx<'_>, rows: &[PathBuf], rows_missing_analysis: usize, sel_rows: &[PathBuf], virt: bool, history: Option<&str>, set: Option<&str>, out: &mut Vec<BrowserAction>) -> f32 {
    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
        ui.spacing_mut().interact_size.y = theme::CTRL_H;
        // Set ohne Auswahl: beide Seiten auf einmal laden statt alles nach A oder B
        if let Some(id) = set.filter(|_| sel_rows.is_empty()) {
            let c = theme::select_accent();
            let b = Button::new(RichText::new(tr("Set laden (A und B)")).color(c).strong()).fill(c.gamma_multiply(0.12)).stroke(egui::Stroke::new(1.0, c.gamma_multiply(0.6)));
            if ui.add_enabled(!rows.is_empty(), b).on_hover_text(tr(SET_LOAD_HINT)).clicked() {
                out.push(BrowserAction::SavedLoad { id: id.to_owned(), how: SavedLoad::Set { replace: true } });
            }
            return ui.min_rect().width();
        }
        // Mit Auswahl gelten die Tasten nur für die ausgewählten Titel
        // Kurze Beschriftung (passt auch auf Laptops in eine Zeile); wofür die Tasten gelten, steht im Tooltip
        let paths = if sel_rows.is_empty() { rows } else { sel_rows };
        let n = paths.len();
        let whom = |what: &str| match (sel_rows.is_empty(), virt) {
            (false, _) => trf("Die {} ausgewählten Titel", &[&n]) + what,
            (true, false) => trf("Alle {} Titel des Ordners", &[&n]) + what,
            (true, true) => trf("Alle {} Titel der Liste", &[&n]) + what,
        };
        // Ganz rechts eine Tastengruppe: an A, an B, abwechselnd verteilen
        let tips = [
            whom(&trf(" hinten an Playlist {} anhängen", &[&theme::deck_letter(0)])),
            whom(&trf(" hinten an Playlist {} anhängen", &[&theme::deck_letter(1)])),
            whom(tr(" abwechselnd auf Playlist A und B verteilen: ein Titel nach A, der nächste nach B (passt zum Auto-Fade)")),
        ];
        match playlist_group(ui, n > 0, &tips) {
            Some(2) => out.push(BrowserAction::Distribute(paths.to_vec())),
            Some(list) => out.push(BrowserAction::Add { list, paths: paths.to_vec() }),
            None => {}
        }
        // Seltener gebraucht: Analysieren, Tags online, Beliebtheit in einem Menü
        // Angaben aus dem Tag zählen als bekannt; Titel mit noch ungelesenen Tags gelten als offen
        let missing = if sel_rows.is_empty() { rows_missing_analysis } else { sel_rows.iter().filter(|p| !analyzed(ctx, p)).count() };
        let tools = tools_button(ui, n > 0).on_hover_text(if sel_rows.is_empty() {
            tr("Analysieren, Tags online ergänzen, Beliebtheit – für die Titel der Liste")
        } else {
            tr("Analysieren, Tags online ergänzen, Beliebtheit – für die ausgewählten Titel")
        });
        egui::Popup::menu(&tools).show(|ui| {
            let tip = if missing == 0 {
                tr("BPM und Tonart sind überall bekannt")
            } else if sel_rows.is_empty() {
                tr("Fehlende BPM und Tonarten der Titel in der Liste im Hintergrund ermitteln (Angaben aus den Tags werden übernommen)")
            } else {
                tr("Fehlende BPM und Tonarten der ausgewählten Titel im Hintergrund ermitteln (Angaben aus den Tags werden übernommen)")
            };
            // Wie viele fehlen, steht gleich dabei: sonst wirkt es, als würde nur ein Teil der Liste bearbeitet
            let label = match missing {
                0 => tr("Analysieren (BPM, Tonart) · alles bekannt").to_owned(),
                1 => tr("Analysieren (BPM, Tonart) · 1 fehlt").to_owned(),
                n => trf("Analysieren (BPM, Tonart) · {} fehlen", &[&n]),
            };
            if ui.add_enabled(missing > 0, Button::new(label)).on_hover_text(tip).on_disabled_hover_text(tip).clicked() {
                out.push(BrowserAction::Analyze { paths: paths.to_vec(), force: false });
            }
            let tip = if sel_rows.is_empty() {
                tr("BPM, Tonart und Beatraster aller Titel der Liste neu berechnen, auch wenn sie schon bekannt sind")
            } else {
                tr("BPM, Tonart und Beatraster der ausgewählten Titel neu berechnen, auch wenn sie schon bekannt sind")
            };
            let label = trf("Alle neu analysieren ({})", &[&n]);
            if ui.add_enabled(n > 0, Button::new(label)).on_hover_text(tip).clicked() {
                out.push(BrowserAction::Analyze { paths: paths.to_vec(), force: true });
            }
            let tip = if sel_rows.is_empty() {
                tr("Tags der Titel in der Liste online ergänzen (erst Übersicht, dann schreiben)")
            } else {
                tr("Tags der ausgewählten Titel online ergänzen (erst Übersicht, dann schreiben)")
            };
            if ui.add_enabled(!paths.is_empty() && !virt, Button::new(tr("Tags online ergänzen …"))).on_hover_text(tip).clicked() {
                out.push(BrowserAction::OnlineTags(paths.to_vec()));
            }
            let tip = if sel_rows.is_empty() { tr(POPULARITY_HINT) } else { tr("Wie oft die ausgewählten Titel bei ListenBrainz gehört werden, im Vergleich zum größten Hit des Albums. Gefragt wird mit Interpret und Titel.") };
            if ui.add_enabled(!paths.is_empty(), Button::new(tr("Beliebtheit abfragen"))).on_hover_text(tip).clicked() {
                out.push(BrowserAction::Popularity(paths.to_vec()));
            }
        });
        if let Some(date) = history
            && ui.add_enabled(!rows.is_empty(), Button::new(tr("Wiederherstellen"))).on_hover_text(tr(RESTORE_HINT)).clicked()
        {
            out.push(BrowserAction::HistoryRestore(date.to_owned()));
        }
        ui.min_rect().width()
    })
    .inner
}

/// Taste „Werkzeuge“ mit kleinem Dreieck nach unten (öffnet ein Menü).
fn tools_button(ui: &mut egui::Ui, enabled: bool) -> egui::Response {
    let font = egui::TextStyle::Button.resolve(ui.style());
    let text_w = ui.painter().layout_no_wrap(tr("Werkzeuge").to_owned(), font.clone(), theme::ink()).size().x;
    let pad = ui.spacing().button_padding.x;
    let size = vec2(pad + text_w + 8.0 + 8.0 + pad, theme::CTRL_H);
    let resp = ui.add_enabled(enabled, Button::new("").min_size(size));
    let color = ui.style().interact(&resp).fg_stroke.color;
    let color = if enabled { color } else { ui.visuals().weak_text_color() };
    let r = resp.rect;
    ui.painter().text(egui::pos2(r.left() + pad, r.center().y), egui::Align2::LEFT_CENTER, tr("Werkzeuge"), font, color);
    let c = egui::pos2(r.right() - pad - 4.0, r.center().y + 1.0);
    ui.painter().add(egui::Shape::convex_polygon(vec![c + vec2(-4.0, -2.5), c + vec2(4.0, -2.5), c + vec2(0.0, 2.5)], color, egui::Stroke::NONE));
    resp
}

/// Tastengruppe „→ A | → B | A/B“ mit gemeinsamem Rahmen: A und B in ihren Farben, Verteilen neutral.
/// Liefert den angeklickten Teil (0 = A, 1 = B, 2 = verteilen).
fn playlist_group(ui: &mut egui::Ui, enabled: bool, tips: &[String; 3]) -> Option<usize> {
    let font = egui::TextStyle::Button.resolve(ui.style());
    let labels = [format!("→ {}", theme::deck_letter(0)), format!("→ {}", theme::deck_letter(1)), format!("{}/{}", theme::deck_letter(0), theme::deck_letter(1))];
    let colors = [theme::deck_color(0), theme::deck_color(1), theme::ink()];
    let pad = ui.spacing().button_padding.x + 4.0;
    // Vor „A/B“ zwei sich S-förmig kreuzende Pfeile (verteilen), statt eines Textpfeils
    const CROSS_W: f32 = 12.0;
    const CROSS_GAP: f32 = 5.0;
    let text_w: Vec<f32> = labels.iter().map(|l| ui.painter().layout_no_wrap(l.clone(), font.clone(), theme::ink()).size().x).collect();
    let widths: Vec<f32> = text_w.iter().enumerate().map(|(k, w)| w + 2.0 * pad + if k == 2 { CROSS_W + CROSS_GAP } else { 0.0 }).collect();
    let seg_w = widths.iter().cloned().fold(0.0, f32::max);
    let (rect, _) = ui.allocate_exact_size(vec2(seg_w * 3.0, theme::CTRL_H), Sense::hover());
    let v = ui.visuals().clone();
    let radius = v.widgets.inactive.corner_radius;
    let p = ui.painter();
    p.rect_filled(rect, radius, v.widgets.inactive.weak_bg_fill);
    let mut clicked = None;
    for k in 0..3 {
        let seg = Rect::from_min_size(rect.min + vec2(seg_w * k as f32, 0.0), vec2(seg_w, rect.height()));
        let resp = ui.interact(seg, ui.id().with(("pl-group", k)), if enabled { Sense::click() } else { Sense::hover() });
        if enabled && (resp.hovered() || resp.is_pointer_button_down_on()) {
            let fill = if resp.is_pointer_button_down_on() { v.widgets.active.weak_bg_fill } else { v.widgets.hovered.weak_bg_fill };
            let cr = egui::CornerRadius {
                nw: if k == 0 { radius.nw } else { 0 },
                sw: if k == 0 { radius.sw } else { 0 },
                ne: if k == 2 { radius.ne } else { 0 },
                se: if k == 2 { radius.se } else { 0 },
            };
            p.rect_filled(seg, cr, fill);
        }
        let color = if enabled { colors[k] } else { v.weak_text_color() };
        let font = if k < 2 { fonts::bold(font.size) } else { font.clone() };
        if k == 2 {
            let left = seg.center().x - (CROSS_W + CROSS_GAP + text_w[k]) / 2.0;
            // So hoch wie die Großbuchstaben, mittig auf ihnen (Mitte der Zeile liegt wegen der Unterlängen etwas tiefer)
            // Linien samt Pfeilspitzen (`CROSS_HEAD`) bleiben innerhalb der Höhe der Großbuchstaben
            let cap = font.size * 0.64;
            let y = seg.center().y;
            paint_cross_arrows(p, Rect::from_center_size(egui::pos2(left + CROSS_W / 2.0, y), vec2(CROSS_W, cap - 2.0 * CROSS_HEAD)), color);
            p.text(egui::pos2(left + CROSS_W + CROSS_GAP, seg.center().y), egui::Align2::LEFT_CENTER, &labels[k], font, color);
        } else {
            p.text(seg.center(), egui::Align2::CENTER_CENTER, &labels[k], font, color);
        }
        if k > 0 {
            p.vline(seg.left(), seg.y_range().shrink(5.0), egui::Stroke::new(1.0, theme::line()));
        }
        if resp.on_hover_text(&tips[k]).clicked() {
            clicked = Some(k);
        }
    }
    p.rect_stroke(rect, radius, v.widgets.inactive.bg_stroke, egui::StrokeKind::Inside);
    clicked
}

/// Größe der Pfeilspitzen der gekreuzten Pfeile.
const CROSS_HEAD: f32 = 1.8;

/// Zwei Pfeile nach rechts, die sich S-förmig kreuzen (oben → unten, unten → oben): Symbol für „verteilen“.
fn paint_cross_arrows(p: &egui::Painter, r: Rect, color: egui::Color32) {
    let stroke = egui::Stroke::new(1.4, color);
    let head = CROSS_HEAD;
    // S-Kurve, dann ein kurzes gerades Stück, damit die Spitzen waagerecht auf den Text zeigen
    let straight = 3.0;
    let tip_x = r.right();
    let end_x = tip_x - straight;
    for (from, to) in [(r.top(), r.bottom()), (r.bottom(), r.top())] {
        let a = egui::pos2(r.left(), from);
        let b = egui::pos2(end_x, to);
        let mid = (a.x + b.x) / 2.0;
        p.add(egui::epaint::CubicBezierShape::from_points_stroke(
            [a, egui::pos2(mid, from), egui::pos2(mid, to), b],
            false,
            egui::Color32::TRANSPARENT,
            stroke,
        ));
        let tip = egui::pos2(tip_x, to);
        p.line_segment([b, tip], stroke);
        p.line_segment([tip, tip + vec2(-head, -head)], stroke);
        p.line_segment([tip, tip + vec2(-head, head)], stroke);
    }
}

/// Eintrag im Ordnerbaum, ausgewählt mit Rahmen in der Auswahlfarbe. Selbst gezeichnet mit fester Größe:
/// Der egui-Button bekommt beim Überfahren einen Rahmen, der den Text um einen Punkt verschiebt.
fn tree_button(ui: &mut egui::Ui, text: &str, selected: bool) -> egui::Response {
    tree_button_drag(ui, text, selected, false)
}

/// Wie [`tree_button`], mit `drag` auch zum Ziehen (gespeicherte Playlists und ihre Ordner).
fn tree_button_drag(ui: &mut egui::Ui, text: &str, selected: bool, drag: bool) -> egui::Response {
    let galley = ui.painter().layout_no_wrap(text.to_owned(), fonts::list(12.5), theme::dim());
    let pad = ui.spacing().button_padding;
    let size = vec2(galley.size().x + 2.0 * pad.x, (galley.size().y + 2.0 * pad.y).max(ui.spacing().interact_size.y));
    let (rect, resp) = ui.allocate_exact_size(size, if drag { Sense::click_and_drag() } else { Sense::click() });
    if ui.is_rect_visible(rect) {
        let p = ui.painter();
        let hovered = resp.hovered();
        if selected {
            p.rect_filled(rect, 4.0, theme::row_selected());
        } else if hovered {
            p.rect_filled(rect, 4.0, theme::row_hover());
        }
        let color = if selected || hovered { theme::ink() } else { theme::dim() };
        let pos = egui::pos2(rect.left() + pad.x, rect.center().y - galley.size().y / 2.0);
        p.galley_with_override_text_color(pos, galley, color);
        if selected {
            p.rect_stroke(rect, 4.0, egui::Stroke::new(1.5, theme::select_accent()), egui::StrokeKind::Inside);
        }
    }
    resp
}

/// Erklärung zu „Set laden“ (Taste über der Liste und Menü).
pub const SET_LOAD_HINT: &str = "Füllt Playlist A und B mit den Titeln des Sets, jeden auf seiner Seite. Ersetzt die jetzigen Playlists; ein gerade laufender Titel bleibt.";

/// Erklärung zu „Wiederherstellen“ (Taste über der Liste und Tag-Menü).
const RESTORE_HINT: &str = "Playlists A und B wieder so füllen, wie an diesem Tag gespielt wurde. Ersetzt die jetzigen Playlists; ein gerade laufender Titel bleibt.";

/// Rechtsklick-Menü eines Tages der Historie.
enum DayMenu {
    Restore,
    Add(usize),
    Distribute,
    Rename,
    /// Umbenennen im Baum abgeschlossen, mit dem neuen Namen.
    Renamed(String),
    Export(ExportFormat),
    Delete,
    /// Als gespeicherte Playlist (`true` = als Set).
    SaveAs(bool),
}

fn history_menu(ui: &mut egui::Ui) -> Option<DayMenu> {
    let mut pick = None;
    if ui.button(tr("Wiederherstellen")).on_hover_text(tr(RESTORE_HINT)).clicked() {
        pick = Some(DayMenu::Restore);
    }
    ui.separator();
    for list in [0usize, 1] {
        if ui.button(trf("An Playlist {} anhängen", &[&theme::deck_letter(list)])).clicked() {
            pick = Some(DayMenu::Add(list));
        }
    }
    let hint = tr("Abwechselnd ein Titel nach A, der nächste nach B. Passt zum Auto-Fade.");
    if ui.button(tr("Auf Playlist A und B verteilen")).on_hover_text(hint).clicked() {
        pick = Some(DayMenu::Distribute);
    }
    ui.separator();
    if ui.button(tr("Als Kiste speichern")).on_hover_text(tr("Legt unter „Plattenkisten“ eine Kiste mit den Titeln dieses Tages an")).clicked() {
        pick = Some(DayMenu::SaveAs(false));
    }
    if ui.button(tr("Als Set speichern (A und B)")).on_hover_text(tr("Wie eine Kiste, merkt sich aber, welcher Titel auf A und welcher auf B lief")).clicked() {
        pick = Some(DayMenu::SaveAs(true));
    }
    ui.separator();
    if ui.button(tr("Umbenennen …")).on_hover_text(tr("Eigener Name für diesen Tag, z. B. „Omas Geburtstag“")).clicked() {
        pick = Some(DayMenu::Rename);
    }
    ui.menu_button(tr("Exportieren"), |ui| {
        for (format, label, tip) in [
            (ExportFormat::M3u, "Als Playlist (M3U8) …", "Lässt sich in fast jedem Player öffnen"),
            (ExportFormat::Csv, "Als Tabelle (CSV) …", "Uhrzeit, Interpret, Titel, Album, Länge – etwa für Excel oder eine Musikfolge-Meldung"),
            (ExportFormat::Json, "Als FadeWerk-DJ-Historie …", "Mit allen Angaben, zum Sichern oder für einen anderen Rechner"),
        ] {
            if ui.button(tr(label)).on_hover_text(tr(tip)).clicked() {
                pick = Some(DayMenu::Export(format));
            }
        }
    });
    ui.separator();
    if ui.button(RichText::new(tr("Tag löschen …")).color(theme::cue())).clicked() {
        pick = Some(DayMenu::Delete);
    }
    if pick.is_some() {
        ui.close();
    }
    pick
}

enum FolderMenu {
    Op(FolderOp),
    Reveal,
    Remove,
}

/// Was der Nutzer mit einem Ordner im Baum oder in den Spalten gemacht hat.
#[derive(Default)]
struct FolderInput {
    open: bool,
    /// ⌘/Strg-Klick: zur Auswahl hinzufügen oder herausnehmen.
    toggle: bool,
    menu: Option<FolderMenu>,
}

/// Wertet Klick, ⌘/Strg-Klick und Rechtsklick (samt Menü) auf einem Ordner aus.
fn folder_input(ui: &egui::Ui, resp: egui::Response, selected: bool, count: usize, removable: bool) -> FolderInput {
    let mut input = FolderInput::default();
    if resp.clicked() {
        if ui.input(|i| i.modifiers.command) { input.toggle = true } else { input.open = true }
    }
    // Rechtsklick auf einen nicht ausgewählten Ordner wählt ihn aus, wie im Finder
    if resp.secondary_clicked() && !selected {
        input.open = true;
    }
    resp.context_menu(|ui| input.menu = folder_menu(ui, count, removable));
    input
}

/// Eine Spalte der Spaltenansicht: feste Breite, senkrecht scrollbar, Trennlinie rechts. Liefert ihre Fläche.
fn folder_column(ui: &mut egui::Ui, id: impl std::hash::Hash + std::fmt::Debug, width: f32, height: f32, add: impl FnOnce(&mut egui::Ui)) -> egui::Rect {
    let (rect, _) = ui.allocate_exact_size(vec2(width, height), Sense::hover());
    let inner = rect.shrink2(vec2(4.0, 2.0));
    let mut col = ui.new_child(egui::UiBuilder::new().max_rect(inner).layout(egui::Layout::top_down(egui::Align::Min)));
    egui::ScrollArea::vertical().id_salt(id).auto_shrink([false, false]).min_scrolled_height(0.0).show(&mut col, |ui| {
        ui.spacing_mut().item_spacing.y = 1.0;
        add(ui);
    });
    ui.painter().vline(rect.right() - 0.5, rect.y_range(), egui::Stroke::new(1.0, theme::line()));
    rect
}

/// Zeile in der Spaltenansicht über die volle Spaltenbreite. `selected` = gewählt (Rahmen in der
/// Auswahlfarbe), `open` = liegt auf dem Weg zum gewählten Ordner (schwach hinterlegt), `chevron` = Pfeil rechts.
fn column_item(ui: &mut egui::Ui, text: &str, selected: bool, open: bool, chevron: bool) -> egui::Response {
    let pad = ui.spacing().button_padding;
    let size = vec2(ui.available_width(), ui.spacing().interact_size.y + 2.0);
    let (rect, resp) = ui.allocate_exact_size(size, Sense::click());
    if !ui.is_rect_visible(rect) {
        return resp;
    }
    let hovered = resp.hovered();
    let p = ui.painter();
    if selected {
        p.rect_filled(rect, 4.0, theme::row_selected());
    } else if open {
        p.rect_filled(rect, 4.0, theme::ink().gamma_multiply(0.10));
    } else if hovered {
        p.rect_filled(rect, 4.0, theme::row_hover());
    }
    let color = if selected || open || hovered { theme::ink() } else { theme::dim() };
    let arrow_w = if chevron { 12.0 } else { 0.0 };
    let mut job = egui::text::LayoutJob::simple_singleline(text.to_owned(), fonts::list(12.5), color);
    job.wrap = egui::text::TextWrapping::truncate_at_width(rect.width() - 2.0 * pad.x - arrow_w);
    let galley = ui.fonts_mut(|f| f.layout_job(job));
    let elided = galley.elided;
    let pos = egui::pos2(rect.left() + pad.x, rect.center().y - galley.size().y / 2.0);
    let p = ui.painter();
    p.galley(pos, galley, color);
    if chevron {
        let c = egui::pos2(rect.right() - pad.x - 3.0, rect.center().y);
        let stroke = egui::Stroke::new(1.4, color.gamma_multiply(if selected || open { 1.0 } else { 0.7 }));
        p.line_segment([c + vec2(-2.5, -4.0), c + vec2(1.5, 0.0)], stroke);
        p.line_segment([c + vec2(1.5, 0.0), c + vec2(-2.5, 4.0)], stroke);
    }
    if selected {
        p.rect_stroke(rect, 4.0, egui::Stroke::new(1.5, theme::select_accent()), egui::StrokeKind::Inside);
    }
    // Abgeschnittene Namen ganz als Tooltip
    let name = text.split_once(' ').map_or(text, |(_, n)| n).to_owned();
    if elided { resp.on_hover_text(name) } else { resp }
}

/// Umschalter der Ordneransicht: Baum (eingerückte Zeilen) oder Spalten (Rahmen mit Fächern).
/// Die gewählte Ansicht leuchtet in der Auswahlfarbe.
fn view_button(ui: &mut egui::Ui, columns: bool, active: bool) -> egui::Response {
    let tip = if columns { tr("Ordner in Spalten zeigen") } else { tr("Ordner als Baum zeigen") };
    let h = ui.spacing().interact_size.y;
    let resp = ui.add(egui::Button::new("").min_size(egui::vec2(theme::ICON_BTN_W, h))).on_hover_text(tip);
    let color = if active { theme::select_accent() } else { ui.style().interact(&resp).fg_stroke.color };
    let stroke = egui::Stroke::new(1.4, color);
    let c = resp.rect.center();
    let p = ui.painter();
    if columns {
        let frame = egui::Rect::from_center_size(c, egui::vec2(16.0, 11.0));
        p.rect_stroke(frame, 1.5, stroke, egui::StrokeKind::Middle);
        for dx in [-2.5, 2.5] {
            p.vline(c.x + dx, frame.y_range(), stroke);
        }
    } else {
        for (dy, indent) in [(-4.0, 0.0), (0.0, 4.0), (4.0, 4.0)] {
            p.circle_filled(egui::pos2(c.x - 6.0 + indent, c.y + dy), 1.1, color);
            p.hline(c.x - 3.5 + indent..=c.x + 7.0, c.y + dy, stroke);
        }
    }
    resp
}

/// Rechtsklick-Menü eines Ordners. `count` = Anzahl der Ordner, für die es gilt.
fn folder_menu(ui: &mut egui::Ui, count: usize, removable: bool) -> Option<FolderMenu> {
    let mut pick = None;
    if count > 1 {
        ui.label(RichText::new(trf("{} Ordner ausgewählt", &[&count])).color(theme::dim()));
        ui.separator();
    }
    for list in [0usize, 1] {
        if ui.button(trf("An Playlist {} anhängen", &[&theme::deck_letter(list)])).clicked() {
            pick = Some(FolderMenu::Op(FolderOp::Add(list)));
        }
    }
    for list in [0usize, 1] {
        if ui.button(trf("Gemischt an Playlist {} anhängen", &[&theme::deck_letter(list)])).clicked() {
            pick = Some(FolderMenu::Op(FolderOp::Shuffled(list)));
        }
    }
    let hint = tr("Abwechselnd ein Titel nach A, der nächste nach B. Passt zum Auto-Fade.");
    if ui.button(tr("Auf Playlist A und B verteilen")).on_hover_text(hint).clicked() {
        pick = Some(FolderMenu::Op(FolderOp::Distribute));
    }
    ui.separator();
    let hint = tr("Im Hintergrund für alle Titel, denen BPM oder Tonart fehlt (im Tag oder schon ermittelt). Die Werte werden gemerkt.");
    if ui.button(tr("Fehlende BPM und Tonarten ermitteln")).on_hover_text(hint).clicked() {
        pick = Some(FolderMenu::Op(FolderOp::Analyze));
    }
    let hint = tr("Erkennt alle Titel am Klang und ergänzt leere oder offensichtlich falsche Tags. Vorher siehst du eine Übersicht.");
    if ui.button(tr("Tags online ergänzen …")).on_hover_text(hint).clicked() {
        pick = Some(FolderMenu::Op(FolderOp::OnlineTags));
    }
    if ui.button(tr("Beliebtheit online abfragen")).on_hover_text(tr(POPULARITY_HINT)).clicked() {
        pick = Some(FolderMenu::Op(FolderOp::Popularity));
    }
    ui.separator();
    if ui.button(reveal_label()).clicked() {
        pick = Some(FolderMenu::Reveal);
    }
    if removable {
        ui.separator();
        if ui.button(tr("Aus der Liste entfernen")).clicked() {
            pick = Some(FolderMenu::Remove);
        }
    }
    if pick.is_some() {
        ui.close();
    }
    pick
}

/// Rechtsklick-Menü für einen oder mehrere Titel.
/// `remove` = Tag und Einträge der Historie, die „Aus der Historie entfernen“ löscht (nur in der Historie).
/// Gedrückte Taste ⌥0 bis ⌥5 (Alt), ohne Tastenwiederholung. Auf dem Mac liefert ⌥1 ein Sonderzeichen,
/// darum zählt auch die Taste selbst (`physical_key`).
pub fn rating_key(i: &egui::InputState) -> Option<u8> {
    const KEYS: [Key; 6] = [Key::Num0, Key::Num1, Key::Num2, Key::Num3, Key::Num4, Key::Num5];
    i.events.iter().find_map(|e| match e {
        egui::Event::Key { key, physical_key, pressed: true, repeat: false, modifiers, .. }
            if modifiers.alt && !modifiers.command && !modifiers.ctrl =>
        {
            KEYS.iter().position(|k| k == key || Some(*k) == *physical_key).map(|n| n as u8)
        }
        _ => None,
    })
}

/// Erklärung zu „Beliebtheit online abfragen“.
pub const POPULARITY_HINT: &str = "Wie oft die Titel bei ListenBrainz (offene Hördaten) gehört werden, im Vergleich zum größten Hit des Albums. Gefragt wird mit Interpret und Titel (etwa 1,5 s je Titel); die Werte werden gemerkt.";

/// Zelle „Beliebtheit“: Balken im Verhältnis zum größten Hit des Albums, die Top 3 in der Auswahlfarbe.
/// Der Tooltip nennt Wiedergaben und Platz.
fn popularity_cell(ui: &mut egui::Ui, pop: crate::popularity::Pop, tip: &mut Option<String>) {
    use crate::popularity::{Pop, fmt_listens};
    let cell = ui.max_rect();
    let hovered = ui.rect_contains_pointer(cell);
    match pop {
        Pop::Unknown => {}
        Pop::NotFound => {
            ui.label(RichText::new("–").monospace().size(12.0).color(theme::faint()));
            if hovered {
                *tip = Some(tr("Bei ListenBrainz nicht gefunden").to_owned());
            }
        }
        Pop::Found { listens, rank, group_size, by_folder, .. } => {
            let share = pop.share().unwrap_or(0.0);
            let hit = pop.is_hit();
            let track = Rect::from_min_size(pos2(cell.left(), cell.center().y - 3.0), vec2((cell.width() - 6.0).clamp(10.0, 80.0), 6.0));
            let p = ui.painter();
            p.rect_filled(track, 3.0, theme::faint().gamma_multiply(0.18));
            let mut bar = track;
            bar.max.x = track.left() + (track.width() * share).max(3.0);
            let color = if hit { theme::select_accent() } else { theme::dim().gamma_multiply(0.8) };
            p.rect_filled(bar, 3.0, color);
            if hovered {
                let text = match (group_size, by_folder, hit) {
                    (0, ..) => trf("{} Wiedergaben bei ListenBrainz", &[&fmt_listens(listens)]),
                    (_, false, true) => trf("{} Wiedergaben · Hit Nr. {} im Album", &[&fmt_listens(listens), &rank]),
                    (_, false, false) => trf("{} Wiedergaben · Platz {} von {} im Album", &[&fmt_listens(listens), &rank, &group_size]),
                    (_, true, true) => trf("{} Wiedergaben · Hit Nr. {} im Ordner", &[&fmt_listens(listens), &rank]),
                    (_, true, false) => trf("{} Wiedergaben · Platz {} von {} im Ordner", &[&fmt_listens(listens), &rank, &group_size]),
                };
                *tip = Some(text);
            }
        }
    }
}

/// Untermenü „Bewerten“ (auch für die Playlists): fünf Zeilen mit Sternen, darunter „Bewertung entfernen“.
/// `current` = Bewertung des einzelnen Titels (bei mehreren Titeln `None`). Liefert die gewählte Bewertung.
pub fn rating_menu(ui: &mut egui::Ui, current: Option<u8>) -> Option<u8> {
    let mut chosen = None;
    ui.menu_button(tr("Bewerten"), |ui| {
        for n in (1..=crate::ratings::MAX_STARS).rev() {
            let (rect, resp) = ui.allocate_exact_size(vec2(150.0, 22.0), Sense::click());
            if resp.hovered() {
                ui.painter().rect_filled(rect, 3.0, ui.visuals().widgets.hovered.weak_bg_fill);
            }
            let stars = Rect::from_min_size(rect.left_top() + vec2(6.0, 4.0), vec2(80.0, 14.0));
            crate::hw::star_rating(ui, ui.id().with(("menu_stars", n)), stars, n, false, true);
            if current == Some(n) {
                ui.painter().rect_stroke(rect.shrink(1.0), 3.0, egui::Stroke::new(1.0, theme::select_accent()), egui::StrokeKind::Inside);
            }
            if resp.on_hover_text(crate::i18n::count_stars(n)).clicked() {
                chosen = Some(n);
            }
        }
        ui.separator();
        if ui.add_enabled(current != Some(0), Button::new(tr("Bewertung entfernen"))).clicked() {
            chosen = Some(0);
        }
        let alt = if cfg!(target_os = "macos") { "⌥" } else { "Alt+" };
        ui.label(RichText::new(trf("{}1 bis {}5 bewertet die Auswahl, {}0 entfernt", &[&alt, &alt, &alt])).size(11.0).color(theme::faint()));
    });
    chosen
}

fn track_menu(ui: &mut egui::Ui, paths: &[PathBuf], remove: Option<Remove>, ctx: &BrowserCtx<'_>, out: &mut Vec<BrowserAction>) {
    let mut act = None;
    if let Some(remove) = remove {
        let (label, action) = match remove {
            Remove::Day(date, slots) => (
                if slots.len() > 1 { trf("{} Einträge aus der Historie entfernen", &[&slots.len()]) } else { tr("Aus der Historie entfernen").to_owned() },
                BrowserAction::HistoryRemove { date, slots },
            ),
            Remove::Saved(id, slots) => (
                if slots.len() > 1 { trf("{} Einträge aus der Kiste entfernen", &[&slots.len()]) } else { tr("Aus der Kiste entfernen").to_owned() },
                BrowserAction::SavedRemove { id, slots },
            ),
        };
        if ui.button(label).clicked() {
            act = Some(action);
        }
        if !paths.is_empty() {
            ui.separator();
        }
    }
    if paths.is_empty() {
        if let Some(a) = act {
            out.push(a);
            ui.close();
        }
        return;
    }
    if paths.len() > 1 {
        ui.label(RichText::new(trf("{} Titel ausgewählt", &[&paths.len()])).color(theme::dim()));
        ui.separator();
    }
    for list in [0usize, 1] {
        if ui.button(trf("An Playlist {} anhängen", &[&theme::deck_letter(list)])).clicked() {
            act = Some(BrowserAction::Add { list, paths: paths.to_vec() });
        }
    }
    for list in [0usize, 1] {
        let b = ui.button(trf("Als Nächstes in Playlist {}", &[&theme::deck_letter(list)]));
        if b.on_hover_text(tr("Direkt hinter den geladenen Titel")).clicked() {
            act = Some(BrowserAction::AddNext { list, paths: paths.to_vec() });
        }
    }
    if paths.len() > 1 {
        let hint = tr("Abwechselnd ein Titel nach A, der nächste nach B. Passt zum Auto-Fade.");
        if ui.button(tr("Auf Playlist A und B verteilen")).on_hover_text(hint).clicked() {
            act = Some(BrowserAction::Distribute(paths.to_vec()));
        }
    }
    if let Some(id) = add_to_saved_menu(ui, ctx.saved) {
        act = Some(BrowserAction::SavedAddPaths { id, paths: paths.to_vec() });
    }
    ui.separator();
    let current = (paths.len() == 1).then(|| ctx.ratings.stars(&paths[0], ctx.metas.get(&paths[0])));
    if let Some(stars) = rating_menu(ui, current) {
        act = Some(BrowserAction::Rate { paths: paths.to_vec(), stars });
    }
    let hint = tr(ANALYZE_HINT);
    if ui.button(tr("Analysieren (BPM, Tonart)")).on_hover_text(hint).clicked() {
        act = Some(BrowserAction::Analyze { paths: paths.to_vec(), force: true });
    }
    if ui.button(tr("Beliebtheit online abfragen")).on_hover_text(tr(POPULARITY_HINT)).clicked() {
        act = Some(BrowserAction::Popularity(paths.to_vec()));
    }
    if let [path] = paths {
        ui.separator();
        for deck in [0usize, 1] {
            let b = ui.add_enabled(!ctx.deck_playing[deck], Button::new(trf("In Player {} laden", &[&theme::deck_letter(deck)])));
            if b.on_disabled_hover_text(tr("Spielt gerade. Erst stoppen.")).clicked() {
                act = Some(BrowserAction::LoadDeck { deck, path: path.clone() });
            }
        }
        if ctx.preview == Some(path.as_path()) {
            if ui.button(tr("Vorhören beenden")).clicked() {
                act = Some(BrowserAction::StopPreview);
            }
        } else if ui.button(tr("Vorhören")).clicked() {
            act = Some(BrowserAction::Preview(path.clone()));
        }
        ui.separator();
        if ui.button(tr("Titelinfo & Tags …")).clicked() {
            act = Some(BrowserAction::EditTags(path.clone()));
        }
        if ui.button(reveal_label()).clicked() {
            act = Some(BrowserAction::Reveal(path.clone()));
        }
    }
    if let Some(a) = act {
        out.push(a);
        ui.close();
    }
}

/// Standard für „Mit Unterordnern“: an für normale Ordner, aus für Laufwerke, den Benutzerordner,
/// den Laufwerks-Sammelordner und Systemordner. Dort würde eine Suche sonst die ganze Platte lesen.
pub fn default_recursive(path: &Path) -> bool {
    // Wurzel eines Laufwerks: `/`, `C:\`
    if path.parent().is_none() {
        return false;
    }
    if dirs::home_dir().is_some_and(|h| h == path) || is_system_dir(path) {
        return false;
    }
    // Eingehängte Laufwerke und ihr Sammelordner: /Volumes, /Volumes/X, /media, /media/user/X, /mnt/X
    let parts: Vec<_> = path.components().map(|c| c.as_os_str().to_string_lossy().into_owned()).collect();
    let mount = |base: &str, depth: usize| parts.get(1).is_some_and(|p| p == base) && parts.len() <= depth;
    !(mount("Volumes", 3) || mount("media", 4) || mount("mnt", 3) || (mount("run", 5) && parts.get(2).is_some_and(|p| p == "media")))
}

pub fn reveal_label() -> &'static str {
    if cfg!(target_os = "macos") {
        tr("Im Finder zeigen")
    } else if cfg!(windows) {
        tr("Im Explorer zeigen")
    } else {
        tr("Im Dateimanager zeigen")
    }
}

/// Deckkraft eines nicht erreichbaren Ordners im Baum.
const OFFLINE_OPACITY: f32 = 0.45;
/// Tooltip an einem nicht erreichbaren Ordner.
const OFFLINE_HINT: &str = "Gerade nicht erreichbar. Erscheint von selbst, sobald die Freigabe eingehängt bzw. das Laufwerk angeschlossen ist.";
/// So oft prüft [`RootWatch`], ob die eigenen Ordner erreichbar sind.
const ROOT_CHECK_SECS: u64 = 3;

/// Prüft in einem eigenen Thread, ob die eigenen Ordner da sind. Nicht im Bild-Takt: Ein Zugriff auf eine hängende
/// Netzwerkfreigabe kann Sekunden dauern.
struct RootWatch {
    shared: std::sync::Arc<std::sync::Mutex<WatchState>>,
}

#[derive(Default)]
struct WatchState {
    paths: Vec<PathBuf>,
    /// Neues Ergebnis seit dem letzten [`RootWatch::take`].
    result: Option<HashMap<PathBuf, bool>>,
}

impl RootWatch {
    fn start(paths: Vec<PathBuf>) -> Self {
        let shared = std::sync::Arc::new(std::sync::Mutex::new(WatchState { paths, result: None }));
        let weak = std::sync::Arc::downgrade(&shared);
        let spawned = std::thread::Builder::new().name("fw-roots".into()).spawn(move || {
            // Endet, sobald der Browser weg ist
            while let Some(shared) = weak.upgrade() {
                let paths = shared.lock().map(|s| s.paths.clone()).unwrap_or_default();
                drop(shared);
                let up: HashMap<PathBuf, bool> = paths.into_iter().map(|p| {
                    let ok = p.is_dir();
                    (p, ok)
                }).collect();
                if let Some(shared) = weak.upgrade()
                    && let Ok(mut s) = shared.lock()
                {
                    s.result = Some(up);
                }
                std::thread::sleep(std::time::Duration::from_secs(ROOT_CHECK_SECS));
            }
        });
        if let Err(e) = spawned {
            log::warn!("Ordnerprüfung nicht gestartet: {e}");
        }
        RootWatch { shared }
    }

    fn set_paths(&self, paths: Vec<PathBuf>) {
        if let Ok(mut s) = self.shared.lock() {
            s.paths = paths;
        }
    }

    fn take(&self) -> Option<HashMap<PathBuf, bool>> {
        self.shared.lock().ok()?.result.take()
    }
}

fn dir_name(p: &Path) -> String {
    if let Some(mount) = Gvfs::parse(p) {
        return mount.name();
    }
    p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| p.display().to_string())
}

/// Netzwerkfreigabe, die GVFS (Linux, Dateimanager) unter `/run/user/<uid>/gvfs/` einhängt. Der Ordner heißt dort
/// z. B. `smb-share:server=diskstation.local,share=music`; gezeigt wird „music auf diskstation“ bzw. `smb://…`.
struct Gvfs {
    /// Art: `smb-share`, `sftp`, `ftp`, `dav`, `afp-volume`, `nfs` …
    kind: String,
    /// Schlüssel und Werte, `%xx` schon entschlüsselt.
    keys: Vec<(String, String)>,
}

impl Gvfs {
    /// Erkennt den Einhängeordner selbst (nicht seine Unterordner).
    fn parse(p: &Path) -> Option<Gvfs> {
        if p.parent()?.file_name()? != "gvfs" {
            return None;
        }
        let (kind, rest) = p.file_name()?.to_str()?.split_once(':')?;
        let keys = rest
            .split(',')
            .map(|kv| kv.split_once('=').map(|(k, v)| (k.to_owned(), unescape(v))))
            .collect::<Option<Vec<_>>>()?;
        Some(Gvfs { kind: kind.to_owned(), keys })
    }

    fn get(&self, key: &str) -> Option<&str> {
        self.keys.iter().find(|(k, _)| k == key).map(|(_, v)| v.as_str())
    }

    /// Rechnername ohne lokale Endung („diskstation.local“ → „diskstation“), IP-Adressen bleiben ganz.
    fn host(&self) -> Option<&str> {
        let h = self.get("server").or_else(|| self.get("host"))?;
        if h.parse::<std::net::IpAddr>().is_ok() {
            return Some(h);
        }
        Some(h.split('.').next().unwrap_or(h))
    }

    /// Kurzer Name für Baum und Titel: Freigabe auf Rechner.
    fn name(&self) -> String {
        let share = self.get("share").or_else(|| self.get("volume")).map(str::to_owned).or_else(|| {
            self.get("prefix").and_then(|p| p.trim_matches('/').rsplit('/').next().filter(|s| !s.is_empty()).map(str::to_owned))
        });
        match (share, self.host()) {
            (Some(share), Some(host)) => trf("{} auf {}", &[&share, &host]),
            (None, Some(host)) => host.to_owned(),
            (_, None) => self.kind.clone(),
        }
    }

    /// Adresse wie im Dateimanager, z. B. `smb://diskstation.local/music`.
    fn url(&self) -> String {
        let scheme = match self.kind.as_str() {
            "smb-share" | "smb-server" => "smb",
            "afp-volume" | "afp-server" => "afp",
            "dav" if self.get("ssl") == Some("true") => "davs",
            other => other,
        };
        let host = self.get("server").or_else(|| self.get("host")).unwrap_or_default();
        let user = self.get("user").map(|u| format!("{u}@")).unwrap_or_default();
        let path = self.get("share").or_else(|| self.get("volume")).or_else(|| self.get("prefix")).unwrap_or_default();
        format!("{scheme}://{user}{host}/{}", path.trim_start_matches('/'))
    }
}

/// `%xx` in GVFS-Namen zurückverwandeln (Leerzeichen, Komma, Sonderzeichen in Freigabenamen).
fn unescape(v: &str) -> String {
    let b = v.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        let hex = b.get(i + 1..i + 3).and_then(|h| std::str::from_utf8(h).ok()).and_then(|h| u8::from_str_radix(h, 16).ok());
        if let (b'%', Some(x)) = (b[i], hex) {
            out.push(x);
            i += 3;
            continue;
        }
        out.push(b[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// Pfad für die Kopfzeile: im Home-Ordner als „~/…“, auf einer GVFS-Freigabe als `smb://…/Unterordner`.
fn shown_path(p: &Path) -> String {
    if let Some((mount, rest)) = p.ancestors().find_map(|a| Gvfs::parse(a).map(|m| (m, p.strip_prefix(a).unwrap_or(Path::new(""))))) {
        let url = mount.url();
        return if rest.as_os_str().is_empty() { url } else { format!("{}/{}", url.trim_end_matches('/'), rest.display()) };
    }
    dirs::home_dir()
        .and_then(|h| p.strip_prefix(h).ok().map(|r| format!("~/{}", r.display())))
        .unwrap_or_else(|| p.display().to_string())
}

/// Unterordner eines Titels relativ zum ausgewählten Ordner, in dem er liegt. Bei mehreren
/// ausgewählten Ordnern mit dessen Namen davor, damit klar ist, woher der Titel stammt.
fn subfolder(dirs: &[PathBuf], path: &Path) -> String {
    let Some(parent) = path.parent() else { return String::new() };
    let Some(base) = dirs.iter().filter(|d| parent.starts_with(d)).max_by_key(|d| d.as_os_str().len()) else {
        return String::new();
    };
    let rel = parent.strip_prefix(base).unwrap_or(parent);
    if dirs.len() > 1 {
        Path::new(&dir_name(base)).join(rel).display().to_string()
    } else {
        rel.display().to_string()
    }
}

/// Höhe der Vorhör-Leiste unter der Titelliste.
const PREVIEW_BAR_H: f32 = 40.0;

fn preview_bar(ui: &mut egui::Ui, rect: egui::Rect, path: &Path, ctx: &BrowserCtx<'_>, out: &mut Vec<BrowserAction>) {
    // Rot umrandet, damit sofort auffällt, dass gerade etwas im Kopfhörer läuft
    let red = theme::cue();
    ui.painter().rect(rect, 5.0, theme::mix(theme::panel2(), red, 0.14), egui::Stroke::new(1.0, red.gamma_multiply(0.7)), egui::StrokeKind::Inside);
    let inner = rect.shrink2(vec2(8.0, 4.0));
    ui.scope_builder(egui::UiBuilder::new().max_rect(inner).layout(egui::Layout::left_to_right(egui::Align::Center)), |ui| {
        if crate::hw::preview_button(ui, vec2(34.0, 26.0), true).clicked() {
            out.push(BrowserAction::StopPreview);
        }
        let label = if theme::skin().dark { crate::hw::lighten(red, 0.45) } else { crate::hw::darken(red, 0.2) };
        ui.label(RichText::new(tr("IM KOPFHÖRER")).font(fonts::bold(11.0)).color(label));
        // Rechts Zeit und Positionsregler, der Titel nimmt den Platz dazwischen und wird notfalls gekürzt
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.label(RichText::new(format!("{} / {}", fmt_time(ctx.preview_pos), fmt_time(ctx.preview_dur))).monospace().size(12.0).color(theme::dim()));
            let mut pos = ctx.preview_pos;
            ui.spacing_mut().slider_width = (ui.available_width() * 0.45).clamp(80.0, 500.0);
            if ui.add(egui::Slider::new(&mut pos, 0.0..=ctx.preview_dur.max(0.1)).show_value(false)).changed() {
                out.push(BrowserAction::PreviewSeek(pos));
            }
            ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                let title = ctx.metas.get(path).map(|m| format!("{} · {}", m.title, m.artist)).unwrap_or_else(|| TrackMeta::from_filename(path).title);
                ui.add(egui::Label::new(RichText::new(title).strong()).truncate());
            });
        });
    });
}


/// Taste für das Vollbild: vier Ecken, die nach außen (Vollbild an) oder innen (Vollbild aus) zeigen.
/// Selbst gezeichnet, weil die Schriften kein passendes Zeichen haben.
/// Breiten der Spalten, die in `space` passen. Ohne gezogene Breite füllt der Titel den Rest.
/// Reicht der Platz nicht, gibt erst der Titel nach, dann alle übrigen gleichmäßig bis zur Mindestbreite.
/// So bleiben die A/B-Tasten am rechten Rand sichtbar; gespeichert bleiben die gewünschten Breiten.
fn fit_widths(cols: &[TrackColumn], saved: impl Fn(TrackColumn) -> Option<f32>, width: impl Fn(TrackColumn) -> f32, space: f32) -> Vec<f32> {
    let others: f32 = cols.iter().filter(|c| **c != TrackColumn::Title).map(|c| width(*c)).sum();
    let title_min = TrackColumn::Title.min_width();
    let title = saved(TrackColumn::Title).map_or(space - others, |w| w.min(space - others)).max(title_min);
    let mut out: Vec<f32> = cols.iter().map(|c| if *c == TrackColumn::Title { title } else { width(*c) }).collect();
    let excess = out.iter().sum::<f32>() - space;
    if excess > 0.0 {
        let slack: f32 = cols.iter().zip(&out).filter(|(c, _)| **c != TrackColumn::Title).map(|(c, w)| w - c.min_width()).sum();
        if slack > 0.0 {
            let k = (1.0 - excess / slack).max(0.0);
            for (c, w) in cols.iter().zip(out.iter_mut()).filter(|(c, _)| **c != TrackColumn::Title) {
                *w = c.min_width() + (*w - c.min_width()) * k;
            }
        }
    }
    out
}

/// Lupe für die erweiterte Suche, selbst gezeichnet (das Zeichen fehlt in den Schriften).
/// Leuchtet in der Auswahlfarbe, solange Filter aktiv sind oder das Fenster offen ist.
/// Stand von „Tags online ergänzen“ im Hintergrund (Layout von rechts nach links): Stopp, Text, Drehrad;
/// ist es fertig, eine hervorgehobene Taste zum Ansehen. Klick auf den Text holt das Fenster zurück.
fn tag_batch_status(ui: &mut egui::Ui, st: crate::tag_batch::BatchStatus, out: &mut Vec<BrowserAction>) {
    use crate::tag_batch::BatchPhase;
    if st.phase == BatchPhase::Done {
        let accent = theme::select_accent();
        let button = Button::new(RichText::new(tr("Tags online: fertig – ansehen")).size(12.0).color(accent)).fill(accent.gamma_multiply(0.14));
        if ui.add(button).on_hover_text(tr("Ergebnisse ansehen")).clicked() {
            out.push(BrowserAction::ShowTagBatch);
        }
        return;
    }
    // Schreiben läuft bis zum Ende (das Journal hält jeden Schritt fest), nur die Erkennung lässt sich stoppen
    if st.phase == BatchPhase::Recognize && ui.small_button(tr("Stopp")).on_hover_text(tr("Erkennung stoppen; Erkanntes bleibt zum Schreiben")).clicked() {
        out.push(BrowserAction::StopTagBatch);
    }
    let what = match st.phase {
        BatchPhase::Write => tr("Tags schreiben {} von {}"),
        BatchPhase::Undo => tr("Tags zurücksetzen {} von {}"),
        _ => tr("Tags online {} von {}"),
    };
    let mut text = trf(what, &[&st.done, &st.total]);
    if let Some(rest) = st.rest_secs {
        text += &format!(" · {}", crate::tag_batch::rest_text(rest));
    }
    let label = egui::Label::new(RichText::new(text).size(12.0).color(theme::dim())).sense(Sense::click());
    if ui.add(label).on_hover_cursor(CursorIcon::PointingHand).on_hover_text(tr("Fenster wieder öffnen")).clicked() {
        out.push(BrowserAction::ShowTagBatch);
    }
    ui.add(egui::Spinner::new().size(14.0));
}

fn search_button(ui: &mut egui::Ui, active: bool) -> egui::Response {
    let h = ui.spacing().interact_size.y;
    let tip = if cfg!(target_os = "macos") { tr("Erweiterte Suche (⇧⌘F)") } else { tr("Erweiterte Suche (Strg+Umschalt+F)") };
    let resp = ui.add(egui::Button::new("").min_size(egui::vec2(theme::ICON_BTN_W, h))).on_hover_text(tip);
    let color = if active { theme::select_accent() } else { ui.style().interact(&resp).fg_stroke.color };
    paint_lupe(ui.painter(), resp.rect.center(), color);
    resp
}

/// Selbst gezeichnete Lupe (Suche im Browser und in den Playlists).
pub fn paint_lupe(p: &egui::Painter, center: egui::Pos2, color: egui::Color32) {
    let c = center + egui::vec2(-1.5, -1.5);
    let r = 4.5;
    p.circle_stroke(c, r, egui::Stroke::new(1.7, color));
    let d = egui::vec2(1.0, 1.0).normalized();
    p.line_segment([c + d * (r + 0.5), c + d * (r + 5.0)], egui::Stroke::new(2.2, color));
}

impl Browser {
    /// Taste mit Stern neben der Lupe: zeigt nur Titel ab einer Bewertung (Feld „Sterne“ der erweiterten Suche).
    fn star_filter(&mut self, ui: &mut egui::Ui) {
        let min: u8 = self.adv.rating.0.trim().parse().unwrap_or(0);
        let active = self.adv.is_set(Field::Rating);
        let h = ui.spacing().interact_size.y;
        let tip = if active { tr("Gefiltert nach Bewertung") } else { tr("Nur gut bewertete Titel zeigen") };
        let resp = ui.add(egui::Button::new("").min_size(egui::vec2(theme::ICON_BTN_W, h))).on_hover_text(tip);
        let color = if active { theme::select_accent() } else { ui.style().interact(&resp).fg_stroke.color };
        crate::hw::paint_star(ui.painter(), resp.rect.center(), 6.5, active.then_some(color), egui::Stroke::new(if active { 0.0 } else { 1.4 }, color));
        egui::Popup::menu(&resp).show(|ui| {
            for n in (1..=crate::ratings::MAX_STARS).rev() {
                let (rect, r) = ui.allocate_exact_size(vec2(170.0, 22.0), Sense::click());
                if r.hovered() {
                    ui.painter().rect_filled(rect, 3.0, ui.visuals().widgets.hovered.weak_bg_fill);
                }
                if active && min == n && self.adv.rating.1.trim().is_empty() {
                    ui.painter().rect_stroke(rect.shrink(1.0), 3.0, egui::Stroke::new(1.0, theme::select_accent()), egui::StrokeKind::Inside);
                }
                crate::hw::star_rating(ui, ui.id().with(("filter_stars", n)), Rect::from_min_size(rect.left_top() + vec2(6.0, 4.0), vec2(80.0, 14.0)), n, false, true);
                let label = if n == crate::ratings::MAX_STARS { tr("nur diese") } else { tr("und mehr") };
                ui.painter().text(rect.left_center() + vec2(94.0, 0.0), egui::Align2::LEFT_CENTER, label, fonts::list(12.0), theme::dim());
                if r.clicked() {
                    self.adv.rating = (n.to_string(), String::new());
                    ui.close();
                }
            }
            ui.separator();
            if ui.add_enabled(active, Button::new(tr("Alle Titel zeigen"))).clicked() {
                self.adv.clear(Field::Rating);
                ui.close();
            }
        });
    }

    /// Schnellsuche, erweiterte Suche, BPM-Fortschritt und (in der langen Kopfzeile) Hinweis und Pfad,
    /// in einem Layout von rechts nach links.
    fn header_tools(&mut self, ui: &mut egui::Ui, ctx: &BrowserCtx<'_>, out: &mut Vec<BrowserAction>, compact: bool) {
        // Rechts neben der Schnellsuche (das Layout läuft hier von rechts nach links)
        if search_button(ui, self.adv_open || !self.adv.is_empty()).clicked() {
            self.toggle_search();
        }
        self.star_filter(ui);
        let search_w = if compact { (ui.available_width() * 0.5).clamp(140.0, 260.0) } else { 200.0 };
        ui.add(
            egui::TextEdit::singleline(&mut self.filter)
                .hint_text(tr("Suchen"))
                .desired_width(search_w)
                .min_size(vec2(search_w, theme::CTRL_H))
                .vertical_align(egui::Align::Center),
        );
        if let Some((done, total)) = ctx.bpm_progress {
            if ui.small_button(tr("Stopp")).on_hover_text(tr("Wartende Analysen verwerfen")).clicked() {
                out.push(BrowserAction::StopBpm);
            }
            ui.label(RichText::new(trf("Analyse {} von {}", &[&done, &total])).size(12.0).color(theme::dim()));
            ui.add(egui::Spinner::new().size(14.0));
        }
        if let Some((done, total)) = ctx.popularity.progress() {
            if ui.small_button(tr("Stopp")).on_hover_text(tr("Abfrage der Beliebtheit abbrechen")).clicked() {
                out.push(BrowserAction::StopPopularity);
            }
            ui.label(RichText::new(trf("Beliebtheit {} von {} Titeln", &[&done, &total])).size(12.0).color(theme::dim()));
            ui.add(egui::Spinner::new().size(14.0));
        }
        if let Some(st) = ctx.tag_batch {
            tag_batch_status(ui, st, out);
        }
        if !compact {
            self.header_path(ui);
        }
    }

    /// Umschalter Baum/Spalten.
    fn view_switch(&mut self, ui: &mut egui::Ui, out: &mut Vec<BrowserAction>) {
        let gap = ui.spacing().item_spacing.x;
        ui.spacing_mut().item_spacing.x = 2.0;
        for columns in [false, true] {
            if view_button(ui, columns, self.folder_columns == columns).clicked() && self.folder_columns != columns {
                self.folder_columns = columns;
                self.col_seen = None;
                out.push(BrowserAction::FolderColumns(columns));
            }
        }
        ui.spacing_mut().item_spacing.x = gap;
    }

    /// Gewählte Ordner, gekürzt auf den restlichen Platz links.
    fn header_path(&self, ui: &mut egui::Ui) {
        if self.selected.is_empty() || self.hist.is_some() {
            return;
        }
        ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
            // Pfade im Home-Ordner kurz als „~/…“; mehrere Ordner nur mit Namen
            let shown = match self.selected.as_slice() {
                [one] => shown_path(one),
                many => many.iter().map(|p| dir_name(p)).collect::<Vec<_>>().join(" · "),
            };
            ui.add(egui::Label::new(RichText::new(shown).monospace().size(12.0).color(theme::dim())).truncate());
        });
    }
}

/// Zeigt, wohin der Browser wandert: ein Fensterchen mit Player-Fläche und hervorgehobenem Browser
/// unten bzw. rechts (das Ziel des Klicks).
fn layout_button(ui: &mut egui::Ui, side: bool, possible: bool) -> egui::Response {
    let tip = if side {
        tr("Ordner unter die Player setzen")
    } else if possible {
        tr("Ordner rechts neben die Player setzen (für breite Monitore)")
    } else {
        tr("Ordner rechts neben die Player setzen – dafür ist das Fenster zu schmal")
    };
    let h = ui.spacing().interact_size.y;
    let resp = ui
        .add_enabled(side || possible, egui::Button::new("").min_size(egui::vec2(theme::ICON_BTN_W, h)))
        .on_hover_text(tip)
        .on_disabled_hover_text(tip);
    let color = ui.style().interact(&resp).fg_stroke.color;
    let color = if resp.enabled() { color } else { color.gamma_multiply(0.4) };
    let frame = egui::Rect::from_center_size(resp.rect.center(), egui::vec2(16.0, 11.0));
    let p = ui.painter();
    p.rect_stroke(frame, 1.5, egui::Stroke::new(1.4, color), egui::StrokeKind::Middle);
    let target = if side {
        egui::Rect::from_min_max(egui::pos2(frame.left(), frame.bottom() - 4.0), frame.max)
    } else {
        egui::Rect::from_min_max(egui::pos2(frame.right() - 5.0, frame.top()), frame.max)
    };
    p.rect_filled(target, 1.0, color);
    resp
}

/// Im eigenen Fenster: zeigt, wohin die Ordner wandern (das Ziel des Klicks), als hervorgehobene Spalte
/// links bzw. Zeile oben in einem Fensterchen.
fn tree_layout_button(ui: &mut egui::Ui, tree_left: bool) -> egui::Response {
    let tip = if tree_left { tr("Ordner über die Titel setzen") } else { tr("Ordner links neben die Titel setzen") };
    let h = ui.spacing().interact_size.y;
    let resp = ui.add(egui::Button::new("").min_size(egui::vec2(theme::ICON_BTN_W, h))).on_hover_text(tip);
    let color = ui.style().interact(&resp).fg_stroke.color;
    let frame = egui::Rect::from_center_size(resp.rect.center(), egui::vec2(16.0, 11.0));
    let p = ui.painter();
    p.rect_stroke(frame, 1.5, egui::Stroke::new(1.4, color), egui::StrokeKind::Middle);
    let target = if tree_left {
        egui::Rect::from_min_max(frame.min, egui::pos2(frame.right(), frame.top() + 4.0))
    } else {
        egui::Rect::from_min_max(frame.min, egui::pos2(frame.left() + 5.0, frame.bottom()))
    };
    p.rect_filled(target, 1.0, color);
    resp
}

/// Ausklinken: Fensterchen mit Pfeil nach oben rechts hinaus; im eigenen Fenster Pfeil hinein (zurückholen).
fn detach_button(ui: &mut egui::Ui, detached: bool) -> egui::Response {
    let tip = if detached {
        tr("Ordner zurück ins Hauptfenster holen")
    } else {
        tr("Ordner in ein eigenes Fenster ausklinken (etwa für einen zweiten Monitor)")
    };
    let h = ui.spacing().interact_size.y;
    let resp = ui.add(egui::Button::new("").min_size(egui::vec2(theme::ICON_BTN_W, h))).on_hover_text(tip);
    let color = ui.style().interact(&resp).fg_stroke.color;
    let stroke = egui::Stroke::new(1.4, color);
    let c = resp.rect.center();
    let p = ui.painter();
    // Fenster links unten, Pfeil diagonal über seine rechte obere Ecke
    let frame = egui::Rect::from_min_size(c + egui::vec2(-8.0, -4.0), egui::vec2(11.0, 9.0));
    p.rect_stroke(frame, 1.5, stroke, egui::StrokeKind::Middle);
    let (inner, outer) = (c + egui::vec2(-1.0, 1.0), c + egui::vec2(7.0, -7.0));
    let (from, to) = if detached { (outer, inner) } else { (inner, outer) };
    p.line_segment([from, to], stroke);
    let back = (from - to).normalized() * 4.0;
    p.line_segment([to, to + egui::vec2(back.x, 0.0)], stroke);
    p.line_segment([to, to + egui::vec2(0.0, back.y)], stroke);
    resp
}

/// Vollbild-Taste in fester Größe (Statuszeile).
pub fn fullscreen_button_sized(ui: &mut egui::Ui, size: egui::Vec2, fullscreen: bool) -> egui::Response {
    let tip = match (fullscreen, cfg!(target_os = "macos")) {
        (false, true) => tr("Vollbild (⌃⌘F)"),
        (false, false) => tr("Vollbild (F11)"),
        (true, true) => tr("Vollbild beenden (⌃⌘F)"),
        (true, false) => tr("Vollbild beenden (F11)"),
    };
    let resp = ui.add_sized(size, egui::Button::new("")).on_hover_text(tip);
    let color = ui.style().interact(&resp).fg_stroke.color;
    let stroke = egui::Stroke::new(1.6, color);
    let c = resp.rect.center();
    let (r, l) = (5.5, 3.5);
    for (sx, sy) in [(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)] {
        let corner = c + egui::vec2(sx * r, sy * r);
        // Vollbild an: Ecken zeigen nach außen; aus: der Winkel sitzt innen und zeigt zur Mitte
        let (dx, dy) = if fullscreen { (sx * l, sy * l) } else { (-sx * l, -sy * l) };
        let vertex = if fullscreen { corner - egui::vec2(sx * l, sy * l) } else { corner };
        let p = ui.painter();
        p.line_segment([vertex, vertex + egui::vec2(dx, 0.0)], stroke);
        p.line_segment([vertex, vertex + egui::vec2(0.0, dy)], stroke);
    }
    resp
}


/// Schmaler Fortschrittsbalken der Ordnersuche, eingelassen wie ein Display.
fn scan_bar(ui: &mut egui::Ui, frac: f32) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(vec2(90.0, 8.0), Sense::hover());
    let p = ui.painter();
    crate::hw::well(p, rect, 3.0);
    let inner = rect.shrink(1.5);
    let fill = egui::Rect::from_min_size(inner.min, vec2(inner.width() * frac.clamp(0.0, 1.0), inner.height()));
    if fill.width() >= 1.0 {
        let c = theme::play();
        crate::hw::gradient_rrect(p, fill, 2.0, crate::hw::lighten(c, 0.2), crate::hw::darken(c, 0.15));
    }
    resp
}

/// Restzeit grob gerundet: unter einer Minute in 5-s-Schritten, sonst in Minuten.
fn fmt_rest(secs: f32) -> String {
    if secs < 55.0 {
        trf("noch ca. {} s", &[&(((secs / 5.0).ceil().max(1.0) as u32) * 5)])
    } else {
        trf("noch ca. {} Min.", &[&((secs / 60.0).round().max(1.0) as u32)])
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Rechtsklick „verteilen“ auf einen anderen Ordner, während die Suche im alten noch läuft: Titel des alten
    /// Ordners, die bis zum Start der neuen Suche ankommen, dürfen weder in die Liste noch in die Aktion.
    #[test]
    fn late_results_of_the_old_folder_are_dropped() {
        let base = std::env::temp_dir().join(format!("fw-spaet-{}", std::process::id()));
        let (pop, rock) = (base.join("Pop"), base.join("Rock"));
        std::fs::create_dir_all(&pop).unwrap();
        std::fs::create_dir_all(&rock).unwrap();
        let mut b = Browser::new(None, std::slice::from_ref(&base), 200.0, &[]);
        b.open(pop.clone());
        b.take_pending_scan();
        b.begin_scan(5);
        // Rechtsklick auf Rock → „verteilen“: Ordner öffnen, Aktion vormerken
        b.open(rock.clone());
        b.queued = Some(FolderOp::Distribute);
        // Noch vor dem Start der neuen Suche: letztes Ergebnis der alten
        b.receive_scan(5, vec![pop.join("Britney.mp3")], 1.0, true, false);
        assert!(b.tracks.is_empty(), "Titel des alten Ordners bleiben draußen");
        assert!(b.scanning, "die neue Suche gilt als laufend");
        b.take_pending_scan();
        b.begin_scan(6);
        b.receive_scan(6, vec![rock.join("Metallica.mp3")], 1.0, true, false);
        assert_eq!(b.tracks, vec![rock.join("Metallica.mp3")]);
        std::fs::remove_dir_all(&base).ok();
    }

    #[test]
    fn folders_saved_twice_show_once() {
        let dir = std::env::temp_dir().join(format!("fw-doppelt-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let b = Browser::new(None, &[dir.clone(), dir.clone()], 200.0, &[]);
        assert_eq!(b.roots.iter().filter(|r| r.user && r.path == dir).count(), 1);
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn missing_folder_stays_greyed_and_comes_back() {
        let dir = std::env::temp_dir().join(format!("fw-freigabe-{}", std::process::id()));
        std::fs::remove_dir_all(&dir).ok();
        let mut b = Browser::new(None, std::slice::from_ref(&dir), 200.0, &[]);
        let root = |b: &Browser| b.roots.iter().find(|r| r.path == dir).map(|r| r.offline);
        assert_eq!(root(&b), Some(true), "fehlender Ordner bleibt im Baum, ausgegraut");
        std::fs::create_dir_all(dir.join("Alben")).unwrap();
        let until = std::time::Instant::now() + std::time::Duration::from_secs(ROOT_CHECK_SECS * 3);
        while root(&b) == Some(true) && std::time::Instant::now() < until {
            std::thread::sleep(std::time::Duration::from_millis(100));
            b.update_offline();
        }
        assert_eq!(root(&b), Some(false), "erscheint, sobald er da ist");
        assert_eq!(b.children(&dir), vec![dir.join("Alben")]);
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn network_shares_get_short_names() {
        let smb = Path::new("/run/user/1000/gvfs/smb-share:server=diskstation.local,share=music");
        assert_eq!(dir_name(smb), "music auf diskstation");
        assert_eq!(shown_path(smb), "smb://diskstation.local/music");
        assert_eq!(shown_path(&smb.join("Alben/ABBA")), "smb://diskstation.local/music/Alben/ABBA");
        // Unterordner behalten ihren Namen, nur der Einhängeordner wird umbenannt
        assert_eq!(dir_name(&smb.join("Alben")), "Alben");
        // Mit Benutzer, IP-Adresse und verschlüsseltem Leerzeichen
        let ip = Path::new("/run/user/1000/gvfs/smb-share:server=192.168.178.90,share=dj%20musik,user=markus");
        assert_eq!(dir_name(ip), "dj musik auf 192.168.178.90");
        assert_eq!(shown_path(ip), "smb://markus@192.168.178.90/dj musik");
        let sftp = Path::new("/run/user/1000/gvfs/sftp:host=nas.fritz.box,user=dj");
        assert_eq!(dir_name(sftp), "nas");
        assert_eq!(shown_path(sftp), "sftp://dj@nas.fritz.box/");
        // Kaputte Escapes und Doppelpunkte in gewöhnlichen Ordnern bleiben unangetastet
        assert_eq!(unescape("a%2"), "a%2");
        assert_eq!(unescape("%C3%A4%zz"), "ä%zz");
        assert_eq!(dir_name(Path::new("/home/dj/Mix: 2024")), "Mix: 2024");
    }

    #[test]
    fn duplicates_keep_the_first_copy_only() {
        let meta = |artist: &str, title: &str, secs: f64| TrackMeta { artist: artist.into(), title: title.into(), duration_secs: secs, ..Default::default() };
        let metas: HashMap<PathBuf, TrackMeta> = [
            ("/a/1.mp3", meta("Die Ärzte", "Westerland", 220.0)),
            ("/b/1.mp3", meta("die aerzte", "Westerland", 221.0)),
            ("/c/1.mp3", meta("DIE ÄRZTE", "Westerland!", 219.0)),
            ("/c/2.mp3", meta("Die Ärzte", "Westerland", 300.0)),
            ("/c/3.mp3", meta("Die Ärzte", "Schrei nach Liebe", 220.0)),
        ]
        .into_iter()
        .map(|(p, m)| (PathBuf::from(p), m))
        .collect();
        let rows: Vec<Row> = ["/a/1.mp3", "/b/1.mp3", "/c/1.mp3", "/c/2.mp3", "/c/3.mp3", "/x/Song.wav", "/y/song.wav"]
            .iter()
            .map(|p| Row { path: PathBuf::from(p), slot: 0 })
            .collect();
        let kept: Vec<String> = without_duplicates(rows, |p| metas.get(p)).into_iter().map(|r| r.path.to_string_lossy().into_owned()).collect();
        // „aerzte“ ist anders geschrieben und bleibt; die längere Fassung bleibt; ohne Tags zählt der Dateiname
        assert_eq!(kept, ["/a/1.mp3", "/b/1.mp3", "/c/2.mp3", "/c/3.mp3", "/x/Song.wav"]);
    }

    #[test]
    fn widths_fit_so_the_deck_buttons_stay_visible() {
        use TrackColumn::*;
        let cols = [Title, Artist, Time];
        let width = |c: TrackColumn| match c {
            Title => 300.0,
            Artist => 200.0,
            _ => 50.0,
        };
        // Titel ohne gezogene Breite füllt den Rest
        assert_eq!(fit_widths(&cols, |_| None, width, 600.0), vec![350.0, 200.0, 50.0]);
        // Gezogene Breite bleibt, solange sie passt
        assert_eq!(fit_widths(&cols, |c| (c == Title).then_some(300.0), width, 600.0), vec![300.0, 200.0, 50.0]);
        // Zu eng: erst der Titel bis zur Mindestbreite, dann die übrigen gleichmäßig
        let w = fit_widths(&cols, |c| (c == Title).then_some(300.0), width, 300.0);
        assert_eq!(w[0], Title.min_width());
        assert!((w.iter().sum::<f32>() - 300.0).abs() < 0.01, "{w:?}");
        assert!(w[1] >= Artist.min_width() && w[2] >= Time.min_width());
    }

    #[test]
    fn sorting_is_natural_and_keeps_empty_values_last() {
        let k = |t: &str| (!t.is_empty()).then(|| SortKey::Text(fold(t)));
        let keys = [k("Track 10"), k(""), k("track 2"), k("Ärzte"), k("Zebra")];
        assert_eq!(sort_order(&keys, false), vec![3, 2, 0, 4, 1]);
        assert_eq!(sort_order(&keys, true), vec![4, 0, 2, 3, 1]);
        let n = [Some(SortKey::Number(128.0)), None, Some(SortKey::Number(90.5))];
        assert_eq!(sort_order(&n, false), vec![2, 0, 1]);
    }

    #[test]
    fn subfolders_off_for_drives_and_home() {
        let root = if cfg!(windows) { PathBuf::from("C:\\") } else { PathBuf::from("/") };
        assert!(!default_recursive(&root));
        if let Some(home) = dirs::home_dir() {
            assert!(!default_recursive(&home));
            assert!(default_recursive(&home.join("Music")));
            assert!(!default_recursive(&home.join("Library")));
        }
        if !cfg!(windows) {
            assert!(!default_recursive(Path::new("/Volumes")));
            assert!(!default_recursive(Path::new("/Volumes/USB-Stick")));
            assert!(default_recursive(Path::new("/Volumes/USB-Stick/Musik")));
            assert!(!default_recursive(Path::new("/media/dj/STICK")));
            assert!(default_recursive(Path::new("/media/dj/STICK/Musik")));
        }
    }
}
