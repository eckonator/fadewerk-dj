// SPDX-License-Identifier: GPL-3.0-or-later
//! Gespeicherte Einstellungen: Sprache, Skin, Audiogerät, Mixer- und Auto-Fade-Werte, eigene Ordner.
//!
//! Liegt als JSON im Konfigurationsordner des Systems
//! (macOS: ~/Library/Application Support/FadeWerk DJ/einstellungen.json).

use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use crate::i18n::Lang;
use crate::theme::SkinId;

/// Grundwerte der Regler: Startwerte und Ziel von Rechts- bzw. Doppelklick auf einen Fader.
pub const DEFAULT_CHANNEL_VOLUME: f32 = 0.85;
pub const DEFAULT_MASTER_VOLUME: f32 = 0.9;
pub const DEFAULT_FX_VOLUME: f32 = 0.8;
pub const DEFAULT_HEAD_VOLUME: f32 = 0.8;
pub const DEFAULT_HEAD_MIX: f32 = 0.0;
pub const DEFAULT_FADE_SECS: f32 = 8.0;
/// Regelbereich des EQ in dB. Ganz zu ist nicht ganz stumm, dafür gibt es die Kill-Tasten.
pub const EQ_MIN_DB: f32 = -26.0;
pub const EQ_MAX_DB: f32 = 6.0;

/// Arbeitsweise der Oberfläche (Umschalter in der Statuszeile).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ViewMode {
    /// Auflegen von Hand: Teller, EQ, Filter, Pads, Loops.
    Live,
    /// Der Abend läuft allein: was läuft, was kommt und der Übergang groß, dazu die Playlists.
    Auto,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub language: Lang,
    pub skin: SkinId,
    /// Flächen als gebürsteter Stahl.
    pub brushed_steel: bool,
    /// Plattenteller samt Tonarm in den Playern zeigen.
    pub platters: bool,
    /// Kompakte Ansicht für kleine Bildschirme: `None` = automatisch nach Bildschirmgröße, sonst fest an/aus.
    pub compact: Option<bool>,
    /// Arbeitsweise: Live (Teller, EQ, Pads) oder Automatik (Playlists und Übergang groß). `None` = nach
    /// Bildschirm: auf kleinen Bildschirmen Automatik, sonst Live.
    pub view: Option<ViewMode>,
    /// Höhe des Ordnerbrowsers in Punkten, 0 = automatisch (ein knappes Drittel des Fensters).
    pub browser_height: f32,
    /// Ordnerbrowser rechts neben Playern und Playlists statt darunter (für breite Monitore).
    pub browser_side: bool,
    /// Breite des Ordnerbrowsers rechts in Punkten, 0 = automatisch.
    pub browser_width: f32,
    /// Ordnerbrowser in einem eigenen Fenster (etwa auf einem zweiten Monitor).
    pub browser_detached: bool,
    /// Lage dieses Fensters: links, oben, Breite, Höhe in Punkten des Systems (ohne App-Zoom), Breite 0 = Standard.
    pub browser_window: [f32; 4],
    /// Im eigenen Fenster: Ordner links neben den Titeln (sonst darüber).
    pub browser_window_tree_left: bool,
    /// Breite des Ordnerbaums im Browser in Punkten, 0 = Standard.
    pub tree_width: f32,
    /// Höhe des Ordnerbaums über der Titelliste (Browser rechts) in Punkten, 0 = automatisch.
    pub tree_height: f32,
    /// Ordner in Spalten statt als Baum zeigen.
    pub folder_columns: bool,
    /// Anteil der Spaltenansicht an der Browserbreite, wenn der Browser unten steht, 0 = Standard (40 %).
    pub columns_share: f32,
    /// Sichtbare Spalten der Titelliste im Browser (Schlüssel aus `browser::TrackColumn`), Titel ist immer da.
    pub track_columns: Vec<String>,
    /// Stand der Spaltenauswahl: 1 = Spalte „Tonart“ ist einmal hinter BPM eingefügt worden, 2 = Spalte „Bewertung“
    /// einmal dazugekommen (für ältere Einstellungen).
    /// Fehlt das Feld (Einstellungen von vorher), gilt 0.
    #[serde(default)]
    pub columns_rev: u32,
    /// Stand der Sparmaßnahmen: 1 = „Wellenform aus“ gibt es (bis dahin hieß „Sparsam“ alle übrigen an).
    /// Fehlt das Feld (Einstellungen von vorher), gilt 0.
    #[serde(default)]
    pub lite_rev: u32,
    /// Vom Nutzer gezogene Spaltenbreiten der Titelliste in Punkten, je Spaltenschlüssel.
    pub column_widths: Vec<(String, f32)>,
    /// Sortierung der Titelliste: (Spaltenschlüssel, absteigend), `None` = Reihenfolge der Ordner.
    pub track_sort: Option<(String, bool)>,
    /// Effekt-Pads: eigene Namen und Dateien (fehlende Einträge = mitgeliefert).
    pub fx_slots: Vec<crate::fx::FxSlot>,
    /// Lautstärke der Effekt-Pads.
    pub fx_volume: f32,
    /// Offener Reiter unter dem Crossfader (`mixer_ui::CenterTab::key`), `None` = alle zugeklappt.
    pub center_tab: Option<String>,
    /// Erweiterte Suche beim Schließen und Beenden behalten.
    pub remember_search: bool,
    /// Beim Suchen Kopien desselben Titels ausblenden.
    pub hide_duplicates: bool,
    /// Erweiterte Suche: Textfelder treffen nur ganze Wörter.
    pub search_whole_words: bool,
    /// Zuletzt benutzte erweiterte Suche (nur mit `remember_search`).
    pub advanced_search: crate::search::AdvancedSearch,
    /// „Mit Unterordnern“ je Ordner, nur wo der Nutzer vom Standard abweicht.
    pub folder_recursion: Vec<(PathBuf, bool)>,
    /// Kennung des Ausgabegeräts (cpal `DeviceId`), `None` = Systemstandard.
    pub output_device: Option<String>,
    /// Eigenes Kopfhörergerät, `None` = Kopfhörer über Split L/R oder Ausgang 3/4 des Master-Geräts.
    pub head_device: Option<String>,
    /// Puffergröße in Samples, `None` = Standard des Geräts.
    pub buffer_frames: Option<u32>,
    pub spin_up_secs: f32,
    pub spin_down_secs: f32,
    pub fade_secs: f32,
    pub auto_fade: bool,
    /// 0 = weich, 1 = linear, 2 = hart, 3 = eigene Kurve aus `curve_points`
    pub curve: u8,
    /// Pegel von A an den Stützstellen der eigenen Blendkurve.
    pub curve_points: [f32; 4],
    pub master_volume: f32,
    pub head_volume: f32,
    pub head_mix: f32,
    /// EQ je Player in dB, Reihenfolge Bässe, Mitten, Höhen.
    pub eq_db: [[f32; 3]; 2],
    /// Beim Auto-Fade die Bässe in der Mitte der Überblendung tauschen.
    pub bass_swap: bool,
    /// Auto-Sync: neuen Titel ans Tempo des laufenden angleichen, danach langsam auf 0 % Pitch.
    pub auto_sync: bool,
    /// Vom Nutzer hinzugefügte Musikordner.
    pub folders: Vec<PathBuf>,
    /// Fenster beim Start im Vollbild öffnen (zuletzt so verlassen).
    pub fullscreen: bool,
    /// Sparmaßnahmen der Darstellung für ältere oder langsame Rechner (Einstellungen → Leistung).
    pub lite: crate::theme::Lite,
    /// Früherer Schalter „Sparsame Darstellung“: nur noch gelesen, `sanitize` macht daraus alle Sparmaßnahmen.
    #[serde(skip_serializing)]
    lite_ui: bool,
    /// Grafik über OpenGL statt wgpu (für Rechner, auf denen wgpu nicht zuverlässig startet).
    pub opengl: bool,
    /// Weil wgpu nur in Software zeichnete, wurde schon einmal von selbst auf OpenGL umgestellt (`FadeWerkDjApp::new`).
    /// Danach nicht noch einmal, auch wenn OpenGL wieder ausgeschaltet wird; startet OpenGL dann nicht oder zeichnet es
    /// ebenfalls nur in Software, geht es zurück zu wgpu (`main.rs`).
    pub opengl_auto: bool,
    /// Zoom der ganzen Oberfläche (⌘/Strg + Plus/Minus), 1 = normal.
    pub ui_zoom: f32,
    /// Auf einem zu kleinen Bildschirm wurde der Zoom schon einmal passend gesetzt (danach nicht mehr ungefragt).
    pub zoom_fitted: bool,
    /// Auf einem kleinen Bildschirm wurde schon einmal auf Vollbild hingewiesen.
    pub fullscreen_hinted: bool,
    /// Höhe der Player-Zeile in Punkten, vom Nutzer gezogen; 0 = automatisch.
    pub deck_height: f32,
    /// Beim Start bei GitHub nach einer neuen Version fragen; `None` = noch nicht gefragt.
    pub update_check: Option<bool>,
    /// Titel online erkennen (AcoustID/MusicBrainz) erlaubt; vorher fragt das Tag-Fenster einmal nach.
    pub online_lookup: bool,
    /// Leistung schon einmal beim Abspielen gemessen (`perf_probe`); danach nur noch auf Knopfdruck.
    pub perf_checked: bool,
    /// PIN zum Entsperren der Oberfläche (`lock::pin_hash`); `None` = Entsperren durch langes Drücken.
    pub lock_pin: Option<String>,
    /// Gespielte Titel in der Historie aufzeichnen.
    pub record_history: bool,
    /// Zuordnungen von DJ-Controllern (MIDI), gelernt oder aus einem Profil.
    pub midi_bindings: Vec<crate::midi::Binding>,
    /// Eigene Bewertungen auch in die Tags der Dateien schreiben (gemerkt werden sie immer in `bewertung.json`).
    pub rating_to_files: bool,
    /// Bildschirm und Rechner nicht in den Ruhezustand gehen lassen, solange Musik spielt.
    pub keep_awake: bool,
    /// Limiter auf dem Master: Spitzen werden abgesenkt statt abgeschnitten.
    pub limiter: bool,
    /// Klangregelung (nur Lautsprecher, siehe `master_eq_ui`): an/aus, Pegel der sechs Bänder in dB, gewählte
    /// Voreinstellung (Schlüssel, „eigen:Name“ oder leer = von Hand) und eigene Voreinstellungen.
    pub master_eq_on: bool,
    pub master_eq: [f32; fw_engine::master_eq::BANDS],
    pub master_eq_preset: String,
    pub master_eq_custom: Vec<crate::master_eq_ui::EqPreset>,
    /// Mikrofon (cpal-Kennung); `None` = Standardeingang.
    pub mic_device: Option<String>,
    /// Mikrofonpegel als Faktor (1 = unverändert).
    pub mic_gain: f32,
    /// Statuszeile: Uhrzeit, Akku, CPU-Last (mit Audio-Aussetzern), Arbeitsspeicher, Temperatur.
    pub status_clock: bool,
    pub status_battery: bool,
    pub status_cpu: bool,
    pub status_ram: bool,
    pub status_temp: bool,
    /// Talkover: Musik senken, solange ins Mikrofon gesprochen wird.
    pub talkover: bool,
    /// Absenkung beim Talkover in dB (negativ).
    pub talkover_db: f32,
    /// Systemtöne und (Windows, Linux) andere Programme stumm, solange FadeWerk DJ läuft.
    pub mute_others: bool,
    /// macOS: Ausgabegerät exklusiv belegen, andere Programme bleiben darauf stumm.
    pub exclusive_output: bool,
    /// Dateiformat für Mix-Aufnahmen.
    pub record_format: crate::recorder::RecordFormat,
    /// Ordner für Mix-Aufnahmen; `None` = Musik/FadeWerk DJ Aufnahmen.
    pub record_dir: Option<PathBuf>,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            language: Lang::De,
            skin: SkinId::Anthrazit,
            brushed_steel: false,
            platters: true,
            compact: None,
            view: None,
            browser_height: 0.0,
            browser_side: false,
            browser_width: 0.0,
            browser_detached: false,
            browser_window: [0.0; 4],
            browser_window_tree_left: false,
            tree_width: 0.0,
            tree_height: 0.0,
            folder_columns: false,
            columns_share: 0.0,
            track_columns: crate::browser::TrackColumn::DEFAULT.iter().map(|c| c.key().to_owned()).collect(),
            columns_rev: 2,
            lite_rev: 1,
            column_widths: Vec::new(),
            track_sort: None,
            center_tab: None,
            fx_slots: Vec::new(),
            fx_volume: DEFAULT_FX_VOLUME,
            remember_search: true,
            hide_duplicates: true,
            search_whole_words: false,
            advanced_search: Default::default(),
            folder_recursion: Vec::new(),
            output_device: None,
            head_device: None,
            buffer_frames: None,
            spin_up_secs: 0.5,
            spin_down_secs: 1.6,
            fade_secs: DEFAULT_FADE_SECS,
            auto_fade: true,
            curve: 0,
            curve_points: fw_engine::Curve::Soft.points(),
            master_volume: DEFAULT_MASTER_VOLUME,
            head_volume: DEFAULT_HEAD_VOLUME,
            head_mix: DEFAULT_HEAD_MIX,
            eq_db: [[0.0; 3]; 2],
            bass_swap: false,
            auto_sync: false,
            folders: Vec::new(),
            fullscreen: false,
            lite: crate::theme::Lite::NONE,
            lite_ui: false,
            opengl: false,
            opengl_auto: false,
            ui_zoom: 1.0,
            zoom_fitted: false,
            fullscreen_hinted: false,
            deck_height: 0.0,
            update_check: None,
            online_lookup: false,
            perf_checked: false,
            lock_pin: None,
            record_history: true,
            rating_to_files: false,
            midi_bindings: Vec::new(),
            keep_awake: true,
            limiter: true,
            master_eq_on: false,
            master_eq: [0.0; fw_engine::master_eq::BANDS],
            master_eq_preset: "natur".into(),
            master_eq_custom: Vec::new(),
            mic_device: None,
            mic_gain: 1.0,
            talkover: true,
            status_clock: true,
            status_battery: true,
            status_cpu: false,
            status_ram: false,
            status_temp: false,
            talkover_db: -12.0,
            mute_others: false,
            exclusive_output: false,
            record_format: Default::default(),
            record_dir: None,
        }
    }
}

/// Schreibt erst in eine Zwischendatei und benennt sie dann um. So bleibt bei einem Absturz
/// mitten im Schreiben die alte Datei heil.
pub fn write_atomic(path: &std::path::Path, contents: &str) -> std::io::Result<()> {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let tmp = path.with_extension("json.tmp");
    std::fs::write(&tmp, contents)?;
    std::fs::rename(&tmp, path)
}

pub fn config_dir() -> Option<PathBuf> {
    dirs::config_dir().map(|d| d.join("FadeWerk DJ"))
}

fn path() -> Option<PathBuf> {
    config_dir().map(|d| d.join("einstellungen.json"))
}

/// Frühere Namen des Programms, der neueste zuerst.
const OLD_DIRS: [&str; 2] = ["FadeWerk", "Zweiklang"];

/// Das Programm hieß früher „Zweiklang“ und kurz „FadeWerk“. Gibt es den neuen Ordner noch nicht,
/// werden Einstellungen und Playlists aus dem neuesten alten Ordner einmalig übernommen
/// (kopiert, der alte Ordner bleibt).
pub fn migrate_old_dir() {
    let (Some(base), Some(new)) = (dirs::config_dir(), config_dir()) else { return };
    let Some(old) = OLD_DIRS.iter().map(|n| base.join(n)).find(|d| d.is_dir()) else { return };
    if new.exists() {
        return;
    }
    if let Err(e) = std::fs::create_dir_all(&new) {
        log::warn!("Ordner {} nicht angelegt: {e}", new.display());
        return;
    }
    for name in ["einstellungen.json", "playlists.json"] {
        let from = old.join(name);
        if from.is_file()
            && let Err(e) = std::fs::copy(&from, new.join(name))
        {
            log::warn!("{} nicht übernommen: {e}", from.display());
        }
    }
    log::info!("Einstellungen aus {} übernommen", old.display());
}

impl Settings {
    /// Einstellung eines Effekt-Pads (Standard, wenn noch nichts eingetragen ist).
    pub fn fx_slot(&self, slot: usize) -> crate::fx::FxSlot {
        self.fx_slots.get(slot).cloned().unwrap_or_default()
    }

    /// Effekt-Pad ändern; die Liste wächst bei Bedarf mit Standard-Einträgen.
    pub fn fx_slot_mut(&mut self, slot: usize) -> &mut crate::fx::FxSlot {
        if self.fx_slots.len() <= slot {
            self.fx_slots.resize(slot + 1, Default::default());
        }
        &mut self.fx_slots[slot]
    }

    pub fn load() -> Self {
        migrate_old_dir();
        let Some(p) = path() else { return Self::default() };
        match std::fs::read_to_string(&p) {
            Ok(s) => Self::from_json(&s).unwrap_or_else(|e| {
                log::warn!("Einstellungen in {} unlesbar, nehme Standardwerte: {e}", p.display());
                Self::default()
            }),
            Err(_) => Self::default(),
        }
    }

    /// Liest Einstellungen nachsichtig: Ein Eintrag, den diese Version nicht versteht (etwa ein Skin aus einer
    /// neueren Version oder ein kaputter Wert), fällt einzeln auf den Standard zurück, statt alle zurückzusetzen.
    /// Danach werden Zahlen auf sinnvolle Bereiche begrenzt.
    pub fn from_json(text: &str) -> Result<Self, String> {
        let file: serde_json::Value = serde_json::from_str(text).map_err(|e| e.to_string())?;
        let serde_json::Value::Object(fields) = file else { return Err("kein JSON-Objekt".into()) };
        let mut base = serde_json::to_value(Self::default()).map_err(|e| e.to_string())?;
        let mut parsed: Self = match serde_json::from_value(serde_json::Value::Object(fields.clone())) {
            Ok(s) => s,
            Err(_) => {
                for (key, value) in fields {
                    let mut candidate = base.clone();
                    candidate[&key] = value.clone();
                    if serde_json::from_value::<Self>(candidate).is_ok() {
                        base[&key] = value;
                    } else {
                        log::warn!("Einstellung „{key}“ unlesbar, nehme den Standardwert");
                    }
                }
                serde_json::from_value(base).map_err(|e| e.to_string())?
            }
        };
        parsed.sanitize();
        Ok(parsed)
    }

    /// Begrenzt Zahlen auf die Bereiche der Regler; Unsinn (negativ, riesig, unendlich) wird zum Standard.
    fn sanitize(&mut self) {
        // Neue Spalte „Tonart“ für Einstellungen aus der Zeit davor: einmal hinter BPM zeigen
        if self.columns_rev < 1 {
            if let Some(i) = self.track_columns.iter().position(|c| c == "bpm")
                && !self.track_columns.iter().any(|c| c == "key")
            {
                self.track_columns.insert(i + 1, "key".into());
            }
            self.columns_rev = 1;
        }
        // Neue Spalte „Bewertung“: einmal zeigen (die Reihenfolge legt die Titelliste selbst fest)
        if self.columns_rev < 2 {
            if !self.track_columns.iter().any(|c| c == "rating") {
                self.track_columns.push("rating".into());
            }
            self.columns_rev = 2;
        }
        if std::mem::take(&mut self.lite_ui) {
            self.lite = crate::theme::Lite::ALL;
        }
        // Wer vorher „Sparsam“ hatte, bekommt die neue Sparmaßnahme „Wellenform aus“ dazu
        if self.lite_rev < 1 {
            if self.lite == (crate::theme::Lite { no_waves: false, ..crate::theme::Lite::ALL }) {
                self.lite.no_waves = true;
            }
            self.lite_rev = 1;
        }
        crate::master_eq_ui::sanitize(&mut self.master_eq);
        for p in &mut self.master_eq_custom {
            crate::master_eq_ui::sanitize(&mut p.gains);
        }
        self.master_eq_custom.retain(|p| !p.name.trim().is_empty());
        // PIN nur in der Form von `lock::pin_hash`; sonst ließe sich die Oberfläche nie mehr entsperren
        if self.lock_pin.as_ref().is_some_and(|h| h.len() != 16 || !h.bytes().all(|b| b.is_ascii_hexdigit())) {
            self.lock_pin = None;
        }
        let d = Self::default();
        let fit = |v: f32, lo: f32, hi: f32, def: f32| if v.is_finite() { v.clamp(lo, hi) } else { def };
        self.browser_height = fit(self.browser_height, 0.0, 10_000.0, 0.0);
        self.browser_width = fit(self.browser_width, 0.0, 10_000.0, 0.0);
        if !self.browser_window.iter().all(|v| v.is_finite() && v.abs() < 100_000.0) || self.browser_window[2] < 0.0 || self.browser_window[3] < 0.0 {
            self.browser_window = [0.0; 4];
        }
        self.tree_width = fit(self.tree_width, 0.0, 5_000.0, 0.0);
        self.tree_height = fit(self.tree_height, 0.0, 5_000.0, 0.0);
        self.columns_share = fit(self.columns_share, 0.0, 0.8, 0.0);
        self.deck_height = fit(self.deck_height, 0.0, 10_000.0, 0.0);
        self.column_widths.retain(|(_, w)| w.is_finite() && *w > 0.0 && *w < 5_000.0);
        self.fx_slots.truncate(fw_engine::FX_SLOTS);
        self.fx_volume = fit(self.fx_volume, 0.0, 1.0, d.fx_volume);
        self.mic_gain = fit(self.mic_gain, 0.0, 4.0, d.mic_gain);
        self.talkover_db = fit(self.talkover_db, -30.0, 0.0, d.talkover_db);
        self.spin_up_secs = fit(self.spin_up_secs, 0.1, 2.0, d.spin_up_secs);
        self.spin_down_secs = fit(self.spin_down_secs, 0.2, 4.0, d.spin_down_secs);
        self.fade_secs = fit(self.fade_secs, 1.0, 20.0, d.fade_secs);
        if self.curve > 3 {
            self.curve = d.curve;
        }
        for p in &mut self.curve_points {
            *p = fit(*p, 0.0, 1.0, 0.5);
        }
        self.master_volume = fit(self.master_volume, 0.0, 1.0, d.master_volume);
        self.head_volume = fit(self.head_volume, 0.0, 1.0, d.head_volume);
        self.head_mix = fit(self.head_mix, 0.0, 1.0, d.head_mix);
        for db in self.eq_db.iter_mut().flatten() {
            *db = fit(*db, EQ_MIN_DB, EQ_MAX_DB, 0.0);
        }
        self.ui_zoom = fit(self.ui_zoom, 0.7, 1.5, 1.0);
        if self.buffer_frames.is_some_and(|b| !(16..=16_384).contains(&b)) {
            self.buffer_frames = None;
        }
    }

    pub fn save(&self) {
        let Some(p) = path() else { return };
        if let Err(e) = write_atomic(&p, &serde_json::to_string_pretty(self).unwrap_or_default()) {
            log::warn!("Einstellungen nicht gespeichert ({}): {e}", p.display());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn garbage_files_give_errors_not_panics() {
        for text in ["", "null", "[]", "{", "\"text\"", "42", "{\"language\":", "\u{0}\u{1}"] {
            assert!(Settings::from_json(text).is_err(), "{text:?} sollte ein Fehler sein");
        }
    }

    #[test]
    fn one_unknown_value_does_not_reset_everything() {
        // Etwa eine ältere Version, die Einstellungen einer neueren liest
        let s = Settings::from_json(r#"{"skin":"Plasma","fx_volume":0.3,"curve_points":"kaputt","folders":["/Musik"]}"#).unwrap();
        assert_eq!(s.skin, Settings::default().skin);
        assert_eq!(s.fx_volume, 0.3);
        assert_eq!(s.curve_points, Settings::default().curve_points);
        assert_eq!(s.folders, [PathBuf::from("/Musik")]);
    }

    #[test]
    fn old_lite_switch_turns_on_every_part() {
        let s = Settings::from_json(r#"{"lite_ui":true}"#).unwrap();
        assert_eq!(s.lite, crate::theme::Lite::ALL);
        let json = serde_json::to_string(&s).unwrap();
        assert!(!json.contains("lite_ui"));
        let s = Settings::from_json(r#"{"lite":{"shapes":true,"frame_limit":true}}"#).unwrap();
        assert!(s.lite.shapes && s.lite.frame_limit && !s.lite.flat);
        // „Sparsam“ von vor „Wellenform aus“ bleibt „Sparsam“, eigene Auswahl bleibt, wie sie ist
        let all_old = r#"{"lite":{"shapes":true,"no_feathering":true,"flat":true,"coarse_waves":true,"simple_pads":true,"no_bands":true,"frame_limit":true}}"#;
        assert_eq!(Settings::from_json(all_old).unwrap().lite, crate::theme::Lite::ALL);
        assert!(!Settings::from_json(r#"{"lite":{"shapes":true}}"#).unwrap().lite.no_waves);
        let s = Settings::from_json(r#"{"lite_rev":1,"lite":{"shapes":true,"no_feathering":true,"flat":true,"coarse_waves":true,"simple_pads":true,"no_bands":true,"frame_limit":true}}"#).unwrap();
        assert!(!s.lite.no_waves);
    }

    #[test]
    fn nonsense_numbers_are_limited() {
        let s = Settings::from_json(
            r#"{"ui_zoom":40,"fade_secs":-3,"master_volume":7,"eq_db":[[1e30,-99,0],[5,5,5]],"curve":9,
                "buffer_frames":0,"tree_width":-20,"column_widths":[["artist",-5],["album",120]],"spin_up_secs":1e39}"#,
        )
        .unwrap();
        assert_eq!(s.ui_zoom, 1.5);
        assert_eq!(s.fade_secs, 1.0);
        assert_eq!(s.master_volume, 1.0);
        assert_eq!(s.eq_db[0], [EQ_MAX_DB, EQ_MIN_DB, 0.0]);
        assert_eq!(s.curve, 0);
        assert_eq!(s.buffer_frames, None);
        assert_eq!(s.tree_width, 0.0);
        assert_eq!(s.column_widths, [("album".to_owned(), 120.0)]);
        assert!(s.spin_up_secs > 0.0 && s.spin_up_secs <= 2.0);
    }

    #[test]
    fn unknown_or_missing_fields_fall_back_to_defaults() {
        let s: Settings = serde_json::from_str(r#"{"language":"En","neu_in_spaeterer_version":1}"#).unwrap();
        assert_eq!(s.language, Lang::En);
        assert_eq!(s.fade_secs, 8.0);
        let round: Settings = serde_json::from_str(&serde_json::to_string(&s).unwrap()).unwrap();
        assert_eq!(round, s);
    }
}
