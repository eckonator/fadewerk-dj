<p align="center"><img src="docs/banner.png" alt="FadeWerk DJ: two decks, two playlists, auto-fade"></p>

**Two decks, two playlists, auto-fade.** A DJ player for macOS, Windows and Linux,
written in Rust. Click a folder and start playing: no database, no library import.

![The live view with the “Anthracite” skin: turntables, mixer, transition bar and both playlists](docs/screenshot.png)

![The automatic view: now playing, the transition with level meters and up next on top, both playlists below](docs/screenshot-auto.png)

![“Anthracite” with brushed steel in FadeWerk mode: waveforms behind the playlist tracks and the fade editor open below a track](docs/screenshot-fadewerk.png)

*The screenshots show self-generated demo tracks (`scripts/make-demo-tracks.py`).*

## Two ways to work

The switch at the top of the window chooses how FadeWerk DJ looks:

- **Live** – for mixing by hand: two decks with turntable, waveform, pitch and filter, the mixer with
  EQ, level meters and crossfader in the middle, effect pads, headphones and loops.
- **Automatic** – for a night that runs by itself: one bar across the top shows what is playing now
  and what comes up next (each with play/pause and stop for its deck), the level meters, the coming
  transition and the auto-fade controls with master fader and REC. Below, both playlists get the full width, each with an
  overview waveform to jump within its track. The folder browser slides in from the left (click “FOLDERS”
  or ⌘/Ctrl+B).

On small screens (lower than 720 points, e.g. 1024×600 netbooks) FadeWerk DJ starts in the automatic
view; otherwise in the live view. The choice is remembered.

## Features

### Auto-fade and the transition bar

- **Two decks, each with its own playlist**, and **auto-fade**: when the playing track reaches the fade
  time, the other deck starts and the crossfader blends over. The finished deck then loads its next track.
  Fade curve smooth, linear, sharp or drawn by hand. Optional **bass swap**: the incoming track starts
  without bass and the basses glide over around the middle of the fade (on beat-matched transitions within the
  beat before a downbeat); the bass knobs turn along so you can see it. Starting a deck while the other one is
  stopped glides the crossfader over to it. When one playlist runs out, the other deck plays on alone.
- **AUTO SYNC**: a deck that starts while the other one is audible takes over its tempo (also at double
  or half speed) and follows it; once it plays alone, its pitch drifts slowly back to 0 %.
- **Mixing on the beat**: FadeWerk DJ finds a beat grid for each track (tempo, beat positions and the
  downbeat), shown as beat lines in the waveform. With AUTO SYNC on, both tracks gridded and at most 6 %
  apart in tempo, auto-fade starts the transition at a phrase boundary of the outgoing track, brings the
  new one in on the downbeat without turntable spin-up, rounds the fade to whole bars and keeps the beats
  locked while both play. Tracks with a drifting live tempo get separate grids for their start and end;
  where no reliable grid is found, the fade works as before.
- **The transition bar** shows the next transition at a glance: which track comes in, a countdown, two
  lanes with the volume of the outgoing and the incoming track over time, the fade range, a line for
  “now”, the fade time, curve and bass swap, and what follows afterwards. While fading it turns yellow and
  counts down the rest. In the automatic view the fade time sits in the bar as a small display: click it to
  type a value, or use the mouse wheel or arrow keys over it.
- **FadeWerk mode**: the FADEWERK button in the playlist headers shows the waveform behind every track.
  Click a track to mark where it fades in (first 30 s) and out (last 30 s), or set a hard cut. The track
  then starts at its fade-in range and ends at the end of its fade-out range, so intros and outros can be
  skipped. **Suggest** (in the editor, or for all tracks in the ⋯ menu) sets both ranges from the beat
  grid and loudness: in on the first bar after the silence, out before the track winds down, as long as the
  fade time in whole bars. Range edges snap to beats (hold ⌥/Alt to drag freely). Auto-fade runs in two phases: the new track fades in while the old one stays at full level,
  then the old one fades out – the transition bar shows both phases. A side without a range uses half the
  fade time. The ranges belong to the playlist entry, move with it and are saved with the playlists; two
  small triangles mark tracks with custom fades. In the editor, each range can be previewed on the
  headphones, alone or as the finished transition with the neighbouring track from the other playlist.

### Status line and command search

- **Status line** across the top: the version (click for “About”), the track on air with deck, title and
  time left (flashing red in the last seconds), what comes next and when – or the latest notice of the app –,
  the live/automatic switch, the command search, a running recording, full screen and the settings.
- **Command search** (⌘K / Ctrl+K, or click the search field in the status line): find commands and
  settings by typing a few letters – switch the view, fade now, toggle bass swap or auto-sync, sort or
  clear a playlist, start recording, open a settings page, change skin, language or any performance option.
  Umlauts and case don't matter.

### Decks

- **A turntable per deck**: drag the platter or the waveform to scratch forwards and backwards (or use the
  mouse wheel / trackpad over the platter); let go with momentum and the record coasts on. Hold it to stop
  the record; click the platter to play or pause, right-click to stop; tap the waveform to play or pause.
  Eject slides the record off the deck (A to the left, B to the right); a newly loaded one slides in.
  Embedded cover art turns the record into a spinning picture disc. A tonearm swings onto the record on
  play, follows the track from the outer groove inwards, lifts on pause and returns to its rest on stop;
  drag it to drop the needle anywhere in the track.
- **Motor**: start, pause and stop spin up and down like a real turntable (start and stop time adjustable
  in the Motor tab). CUE jumps instantly.
- **Controls in three levels**: big CUE and play/pause; previous, stop, next and loops of 4, 8 or 16 beats;
  a slim row with repeat (off, track, list; track repeat fades the end into the start), pre-listen, sync and
  reverse (the record spins down and starts up the other way). Pitch ±8 % and a **filter knob** (left
  low-pass, right high-pass, centre off) sit next to the controls.
- **Colour means state**: buttons are grey at rest and light up in their colour only while active; amber
  and ice blue always mean deck A and deck B. The deck that is on air carries ON AIR, the other one steps
  back slightly (fully visible again when you point at it). The frame of a playing deck flashes red in the
  last 15 seconds of its track.
- **Musical key in Camelot notation** (8A, 9B …): taken from the tag (any common notation, e.g. “Am”,
  “F#m”, “8A”, Open Key) or detected by FadeWerk DJ itself, never written into your files. Each deck shows
  it next to the BPM, coloured like the Camelot wheel, with **MATCH** when it fits the track on air.
  Without keylock, pitch shifts the key; the deck then shows the key you actually hear (a small arrow marks
  it). Uncertain results (rap, drums only) show “–” rather than a guess.
- Prefer a flat deck? Hide the turntables under Settings → Display → Performance (also hides the records in the automatic view).

### Mixer

- **LED meters** (A, main, B; on wider windows the main meter adds a spectrum of up to ten octave bands),
  channel faders, master, crossfader and a **3-band EQ per deck** (isolator, −26 to +6 dB) with kill buttons.
- **Sound EQ for the room** (Settings → Audio): six bands from 60 Hz to 15 kHz for the speakers only, to tame a
  booming hall or help small speakers; presets for rooms (booming hall, small speakers, outdoors, speech, quiet
  background) and styles (dance, rock, pop, schlager, classical), plus your own saved under a name. Headphones
  and recording stay untouched; overall loudness stays about the same, and a limiter after the EQ catches peaks. The EQ lamp next to the
  master fader switches it off and on to compare.
- Below the crossfader, tabs for **pads**, **headphones**, **curve** (crossfade curve and fade time) and
  **motor**; at most one is open, click it again to close it.
- Right-click or double-click resets any fader to its default; with the mouse over a fader or knob, the
  arrow keys or the mouse wheel move it step by step. Click the fade-time display to type in a value.
- **Effect pads**: eight DJ effects (air horn, siren, laser, boom, riser, drop, rewind, brake), synthesised
  by FadeWerk DJ itself. Trigger them with a click or the keys 1–8, right-click to pre-listen in the
  headphones; a separate FX fader sets their volume. Replace any of them with your own audio file, name and
  one of 16 drawn symbols under Settings → Effects.
- **Record the mix**: REC next to the master fader records what plays on master (before the master volume)
  as WAV (24 bit) or MP3 (320 kbit/s, LAME), by default into `Music/FadeWerk DJ Recordings`, file name with
  date and time. Format and folder under Settings → Audio.
- **Lock the interface** while you step away: the lock in the status bar, ⌘L / Ctrl+L or the command
  search ignores mouse, keyboard, controller and closing, while music keeps running (auto-fade is switched on
  for the time of the lock). The lock screen shows the clock, the level meters and the track on air – but not
  how to unlock. Without a PIN you pick one of four screen areas when locking and unlock by holding it for
  3 seconds; with an optional 4-digit PIN (Settings → General) a keypad appears. Forgot it? Force-quit and
  restart; the lock does not survive a restart.
- **Pre-listening** per deck, in the playlists and right in the folder browser. Headphones via split output
  (left master, right headphones), on outputs 3/4 of a multichannel interface, or on a separate second audio
  device. A **test tone** next to each device under Settings → Audio checks that the right output is chosen.

### Playlists

- Fill and reorder by drag & drop, also between A and B (or via the right-click menu); drop tracks straight
  onto a deck. The loaded track always moves to the top of its playlist, the played ones stay above it.
  Playlists and settings are kept when you quit.
- Rows stay calm: the pre-listen button only shows for the loaded or marked track and under the mouse.
  Playlist rows carry a key badge; tracks that mix harmonically with the track on air are framed in green.
- After clicking into a playlist, ↑/↓ move through the tracks and Enter loads the marked one. Each playlist
  has a quick search that jumps to the matching track (Enter: next match).
- The **⋯ menu** in the playlist header sorts the upcoming tracks – *harmonically*, planning both playlists
  in the A – B – A order auto-fade plays them so that every transition fits by key first and tempo second
  (missing keys are detected first), or *shuffled* – undoes the last sorting, and clears the playlist.
  **Clear everything (A and B)** in the same menu or the command search empties both playlists and both decks
  for a new night (asks first; a playing deck stops at once).

### Folders and library

- **No import**: click a folder and all its tracks are there instantly, including subfolders (switchable per
  folder; off by default for drives and the home folder). Refresh with 🔄, ⌘R or F5. Folders show as a tree
  or as columns side by side.
- Tags, BPM, key and waveforms are analysed in the background. BPM and key found by the analysis are
  remembered; “Analyze” (above the track list and in the track menu) and “Detect missing BPM and keys”
  (folders) run it for many tracks at once.
- **Search**: the quick search covers title, artist, album and path; the advanced search (magnifier, ⇧⌘F)
  filters by title, artist, album, file name, folder, genre, year range and BPM range, shown as removable
  filter chips. “Whole words only” makes “Cro” find “Cro & Bausa” but not “Crosby”; duplicate copies of a
  track are hidden while searching (can be turned off).
- Select several tracks or folders (⌘/Ctrl-click, Shift-click, or ⌘/Ctrl-drag a frame across tracks – also
  without a key from the empty space below them; the list scrolls along at its edge) and drag them into a
  playlist, or use the right-click menu: append, play next, shuffle in, spread across A and B, show in Finder. The pre-listen and
  A/B buttons of a row show up under the mouse.
- Choose the track list columns (artist, album, genre, year, comment, subfolder, file name, format,
  rating, popularity, times played, BPM, key, time), drag their widths and click a header to sort. All of
  this is remembered.
- **Ratings**: give tracks 1 to 5 stars in the track list, in the playlist rows or with ⌥/Alt+1–5, sort by
  them and show only well-rated tracks with the star button next to the search. Ratings written by other
  players (ID3 POPM, Vorbis RATING, MP4 rate) are read; your own are kept by FadeWerk DJ and, if you like,
  written into the files.
- **Popularity**: on request, FadeWerk DJ looks up how often each track is played on ListenBrainz (open data)
  and shows a bar compared with the biggest hit of the album or folder – the hits of a compilation stand out
  at once.
- **Track info & tags**: right-click a track to view and edit its tags. **Find tags online** (AcoustID and
  MusicBrainz, only when you ask for it) fills in missing title, artist, album, year, genre and cover, for one
  track or a whole folder, with an undo log.
- **History**: below the crates, “History” lists every day with the tracks that were played, in order, with
  time and deck. A track counts once it has been audible on master for 30 seconds; tracks until 6 am belong
  to the day before. Name a day, remove entries, export it as M3U8, CSV or FadeWerk DJ history file, import
  such files or any M3U playlist, and “Restore” fills playlists A and B again the way the day was played.
- **Crates**: below the folders, “Crates” holds your own track lists for an evening, sorted into folders as
  deep as you like. Drag tracks from the track list, the history or playlist A/B onto a crate – folders spring
  open when you pause over them, and the tree scrolls at its edge – (or into its
  open track list, also to reorder), or right-click tracks → “Add to crate”. Fade ranges travel along. Save
  playlist A or B as a crate, or both as a **set** that remembers which track belongs to A and which to B.
  Append a crate to A or B, spread it across both, replace a playlist with it (a playing track stays), or
  drag it straight onto a playlist or a deck. Each crate can carry a **note** (occasion, schedule, requests).
  **Bookmarks** sit at the top: press **M** to bookmark the track you are pre-listening to or the selected
  tracks (also assignable to a MIDI button). Crates show up in the command search, too.
  Export a crate as M3U8, CSV or FadeWerk DJ crate file (with fades, note and sides), or **with its music
  files** into a folder, e.g. on a USB stick: the tracks are numbered in order and come with a playlist and a
  crate file, so the whole folder can be imported again elsewhere. Import crates, history files or M3U/M3U8
  playlists; missing tracks are looked for in your music folders.
  **Smart crates** remember folders, filters and sorting (e.g. “Rock, 1980–1989, 4 stars and up”): opening one
  shows what matches right now, so new tracks join by themselves. Load it onto A/B or freeze it as a fixed crate.
- **Fast with large collections and network drives**: tags that were read once and the track lists of slow
  folders are remembered (no database: the folder is still read live in the background and its result wins).
- On wide monitors the folder browser can sit to the right of the decks; for two monitors, **detach it into
  a window of its own** and drag tracks from there onto the playlists and decks in the main window (not on
  Wayland).

### Settings, look and resources

- **Settings** (⚙ in the status line or ⌘/Ctrl+,) with a sidebar: General, Audio (devices, buffer, other
  sounds, recording, history), Music (online recognition, caches), Effects, Display (appearance and
  performance) and About. Settings → General can also reset FadeWerk DJ completely.
- **Skins** Anthracite (default), Silver, Night, Classic, Day and Neon; Anthracite and Silver look like
  anodised aluminium hi-fi gear, all optionally with a brushed steel look.
- The layout adapts to the window size, including 4K monitors; drag the handle between decks and playlists
  to share the height, and zoom with ⌘/Ctrl +, − and 0 (70 to 150 %). **Full screen** via the button in the
  status line, F11 or ⌃⌘F on macOS.
- On **small screens** the **compact view** (Settings → Display → Appearance, automatic on screens lower
  than 720 points) uses flat decks and single-line playlist rows, and the folder browser slides in from the
  left edge.
- **Light on resources**: when nothing is playing, the interface only redraws on input. Under Settings →
  Display → Performance, older or slower computers can switch off what costs drawing time – rounded shapes,
  edge smoothing, shadows and glow, fine waveforms, pad icons, the spectrum, a high frame rate – each on its
  own or all at once (“Lightweight”). On very slow graphics (such as an Intel GMA 950 netbook) the interface
  never takes more than about half the CPU from the audio.
- **Keeps playing in the background**: auto-fade and the next track also work while the window is minimised
  or covered by another app.
- **No sleep while playing**: display and computer stay awake as long as a deck or pre-listen is playing
  (can be switched off).
- **Quiet while you play** (optional, Settings → Audio): mutes system alert sounds while FadeWerk DJ is
  running, and on Windows and Linux other programs too (as in the volume mixer). On macOS, the master device
  can instead be used exclusively. Everything comes back when you quit, even after a crash (on the next start).
- **DJ controllers (MIDI)**: connect a controller and assign its buttons, faders and knobs under Settings →
  Controller, or click a control on screen and move it on the controller. Faders only take over once they
  pass the current value (soft takeover); moving the controller's crossfader cancels a running auto-fade.
- User interface in **English and German**.
- **No telemetry, no account.** The only network requests are an optional check for new versions on GitHub
  (FadeWerk DJ asks once before enabling it, Settings → General) and, only when you ask for it, track
  recognition and popularity online (Settings → Music). Nothing about your music or folders is sent otherwise.

## Download

Ready-to-run builds are on the [Releases](../../releases) page, one release per version.

| System | File | Notes |
|---|---|---|
| macOS 11 or later (Apple Silicon and Intel) | `…-macOS.dmg` or `…-macOS.zip` | Easiest: the [one-line Terminal install](#macos-cannot-be-verified) below. Or open the DMG and drag FadeWerk DJ to Applications (or unzip and move it there). The app is not notarized by Apple, so see below for the first launch. |
| Windows 10/11 (64-bit) | `…-Windows-Setup.exe` or `…-Windows.zip` | Run the setup: it installs FadeWerk DJ to Program Files, adds it to the Start menu and (optionally) puts a shortcut on the desktop; uninstall under Settings → Apps. Or unzip the portable version and run `FadeWerk DJ.exe`. SmartScreen warns about unknown apps: **More info → Run anyway**. |
| Linux (x86_64) | `…-Linux-x86_64.tar.gz` | Unpack and run `./fadewerk-dj`, or run `./install.sh` to add it with its icon to the application menu (per user, `./install.sh --uninstall` removes it). Plays through PulseAudio/PipeWire when available, otherwise ALSA. |
| Linux (arm64) | `…-Linux-arm64.tar.gz` | The same for 64-bit ARM, e.g. Raspberry Pi 4 or 5 with 64-bit Raspberry Pi OS (not yet tested on a real Pi). On a Pi 4, the lightweight display (Settings → Display → Performance) is recommended. |
| Linux (i386, 32-bit) | `…-Linux-i386.tar.gz` | The same for old 32-bit PCs and netbooks (built for Debian 12 and newer). The CPU needs SSE2. The lightweight display (Settings → Display → Performance) is recommended; on old Intel graphics FadeWerk DJ switches to OpenGL by itself. |

### macOS: "cannot be verified"

The app is signed with the project's own (self-signed) certificate but not notarized (that needs a
paid Apple Developer account).
Files downloaded in the browser get a quarantine flag, and Gatekeeper then refuses to
open the app.

**Easiest: install from Terminal.** This downloads the latest release, copies it to Applications
and starts it. Downloads made this way carry no quarantine flag, so there is no security prompt.
Running the same command again updates to the newest version.

```sh
curl -fsSL https://raw.githubusercontent.com/eckonator/fadewerk-dj/main/scripts/install-macos.sh | bash
```

**Installed from the DMG or ZIP?** On recent macOS versions (Sequoia and later) *System Settings →
Privacy & Security → Open Anyway* often does not help. Remove the flag in Terminal instead:

```sh
xattr -dr com.apple.quarantine "/Applications/FadeWerk DJ.app"
```

Then open the app as usual. You need to do this once per downloaded version. The app is
open source; you can also build it yourself (see below), which needs no workaround.

### Updates

With the update check switched on (asked on first start, Settings → General), FadeWerk DJ shows
a bar when a new version is out. **Update now** downloads and installs it and restarts the app
(only while no deck is playing):

- **macOS:** the new app replaces the installed one, but only if it is signed with the same
  certificate as the installed app. If the Applications folder is not writable for you, macOS asks
  for an administrator password. No quarantine flag, so no security prompt.
- **Windows:** installed with the setup, the new setup is downloaded and run (Windows asks for
  administrator rights) and starts the new version. The portable `FadeWerk DJ.exe` from the zip is
  replaced in its folder (the folder must be writable).
- **Linux:** when installed with `./install.sh`, the new archive is unpacked and its `install.sh` run.

Otherwise the bar links to the download page.

## Building

You need a current Rust toolchain ([rustup.rs](https://rustup.rs)).
On Linux you also need the ALSA and X11/Wayland development packages, e.g. on Debian/Ubuntu:

```sh
sudo apt install libasound2-dev libxkbcommon-dev libwayland-dev libx11-dev libdbus-1-dev pkg-config
```

```sh
cargo run --release                     # starts with your music folder
cargo run --release -- ~/Music/Sets     # starts with a specific folder
cargo test --workspace                  # tests for engine, library and playlist logic
scripts/bundle-macos.sh                 # builds "dist/FadeWerk DJ.app" (macOS)
scripts/make-dmg.sh                     # packs it into a DMG with install window (needs `pip install dmgbuild`)
scripts/make-icon.sh                    # regenerates the icons from assets/icon.svg
scripts/make-demo-tracks.py ~/Demo      # generates royalty-free demo tracks
```

GitHub Actions builds all three systems on every push to `main` (`.github/workflows/release.yml`)
and publishes them as release `v<version>`, with the version taken from `Cargo.toml`.
A push without a version change replaces that release; raise `version` for a new one.

## Architecture

| Part | Purpose |
|---|---|
| `crates/engine` | Real-time audio: decks with motor, scratch, cue, loop and reverse, mixer, crossfader, EQ, filter, recording tap, headphone path, sampler for the effect pads, spectrum bands for the main meter, auto-fade logic. No GUI or system dependencies, tested. |
| `crates/library` | Live folder reading, tags (lofty), decoding (Symphonia), waveform, BPM and key detection, acoustic fingerprints, synthesis of the built-in effects, background threads. |
| `app` | User interface with egui, audio output with cpal, settings, skins; ties everything together. |

The engine runs in the audio thread and receives commands through a lock-free ring buffer.
It never locks, allocates or frees memory there: ejected tracks are handed back to the UI
thread to be dropped.

Code comments are in German; issues and contributions in English are welcome.

### Developer switches (debug builds only)

| Variable | Effect |
|---|---|
| `FW_DEMO=1` | Spreads the tracks of the start folder across both playlists and starts deck A. |
| `FW_SCREENSHOT=/path/image.bmp` | Saves a screenshot of the window shortly after start, then quits. |
| `FW_SIZE=1600x1000` | Window size. |
| `FW_SCREEN=1024x600` | Pretends the screen has this size (logical pixels), e.g. to check the compact view on small screens. |
| `FW_VIEW=live\|auto` | Starts in the live or the automatic view. |
| `FW_SLIDE=1` | Starts with the sliding folder browser slid in. |
| `FW_PALETTE=text` | Opens the command search with this text. |
| `FW_CLEAR_ALL=1` | Opens the “Clear everything” question. |
| `FW_SKIN=anthrazit\|silber\|nacht\|classic\|tag\|neon`, `FW_STEEL=1`, `FW_LITE=1`, `FW_LANG=de\|en` | Look (`FW_LITE` = all performance options on) and language. |
| `FW_PREVIEW=1` | Pre-listens to the second track in the demo. |
| `FW_SELECT=1` | Selects tracks 2 to 4 in the folder browser. |
| `FW_HISTORY=1` | Creates two example days in the history (one with a missing file) and opens the newer one. |
| `FW_SAVED=1` | Creates example crates in folders and opens one (`FW_SAVED=ordner`: a folder, `FW_SAVED=set`: the example set). |
| `FW_TAGS=1` | Opens “Track info & tags” for the first track. |
| `FW_BPM=1` | Analyzes the missing BPM and keys of the start folder. |
| `FW_RATINGS=1` | Gives the demo tracks sample star ratings (not saved). |
| `FW_POPULARITY=1` | Looks up the popularity of the demo tracks online (real requests). |
| `FW_MIDI_LEARN=1` | Starts assigning a controller in the interface. |
| `FW_FADE_AT=<s>` | Presses FADE after that many seconds (with `FW_AUTOSYNC=1` to test mixing on the beat). |
| `FW_SEARCH="genre=rock,year=1980-1989"` | Opens the advanced search with these fields. |
| `FW_COLUMNS=artist,album,genre,…` | Shows these columns in the track list. |
| `FW_SORT=artist` / `FW_SORT=bpm:desc` | Sorts the track list by this column. |
| `FW_BROWSER=rechts\|fenster`, `FW_FOLDERS=spalten` | Folder browser to the right of the decks or in its own window; folders as columns. |
| `FW_FADEWERK=1\|edit\|auto` | FadeWerk mode; `edit` opens the fade editor with example ranges, `auto` plans a two-phase transition. |
| `FW_QUIET=1` | Lets a debug build mute other sounds (normally only installed builds touch the system). |
| `FW_POINTER=x,y` | Moves the mouse there (points); `x,y,1` clicks, `x,y,2` right-clicks, `x1,y1,x2,y2` drags. |
| `FW_SETTINGS=allgemein\|audio\|musik\|effekte\|aussehen\|leistung\|ueber` | Opens the settings window on this page. |
| `FW_TAB=pads\|kopfhoerer\|fade\|motor\|zu` | Opens this tab below the crossfader (`zu` = all closed). |
| `FW_UPDATE_ASK=1` | Shows the question whether to check for updates. |
| `FW_UPDATE_URL=file:///path/release.json` | Checks for updates against your own release JSON (`tag_name`, `html_url`, optionally `assets[].browser_download_url`). |

With these switches FadeWerk DJ saves nothing (`FW_PERSIST=1` forces saving, best with a separate `HOME`).

## Roadmap

- Cache for the deck waveform, so it shows up right away (the small playlist waveforms are cached already)
- Keylock (tempo changes without changing the key; next step)
- Beat grid with phase, hot cues
- Suggesting the next track by key and BPM
- MIDI controllers: LED feedback, jog wheels as turntables, ready-made mappings
- Importing playlists from other DJ software

## Legal

FadeWerk DJ is an independent development; code, graphics, icon, effect sounds and demo tracks are original work.

Bundled third-party components:

- Fonts [Chakra Petch](https://github.com/cadsondemak/Chakra-Petch) and
  [DSEG](https://github.com/keshikan/DSEG) under the SIL Open Font License 1.1
  (`assets/fonts/OFL-*.txt`)
- Rust libraries mostly under MIT/Apache-2.0; the audio decoders of
  [Symphonia](https://github.com/pdeljanov/Symphonia) under MPL-2.0; LAME for MP3 recording under
  LGPL. The full list ships with every release as `THIRD-PARTY-LICENSES.yml`.

## License

Copyright © 2026 Markus Eckert

FadeWerk DJ is free software: you can redistribute it and/or modify it under the terms of the
[GNU General Public License](LICENSE) as published by the Free Software Foundation, either
version 3 of the License, or (at your option) any later version.

FadeWerk DJ is distributed in the hope that it will be useful, but **without any warranty**;
without even the implied warranty of merchantability or fitness for a particular purpose.
See the [LICENSE](LICENSE) file for details.
