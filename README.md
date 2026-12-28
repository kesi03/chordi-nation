# ChordiNation

A music notation **document manager** written in Rust and compiled to WebAssembly.
Create **songbooks** containing **songs**; every song is a sequence of **bars**, and each
bar carries its own guitar-family **chord**, its **lyrics** and its **melody** — so lyrics
are matched to bars exactly as the chords are.

**Deployed:** web app at <https://kesi03.github.io/chordi-nation/> ·
Windows Studio installer from the [v1.0.0 release](https://github.com/kesi03/chordi-nation/releases/tag/v1.0.0)
(source: <https://github.com/kesi03/chordi-nation>)

The same app runs in two ways:

| Edition | How |
|---|---|
| **Browser** | Rust → `.wasm`, served by [Trunk](https://trunkrs.dev/) on `http://localhost:8080` |
| **ChordiNation Studio** | The same build inside an [Electron](https://www.electronjs.org/) desktop shell (Windows/macOS/Linux) for local use |

## Features

- **Songbooks & songs** — create, name, duplicate and delete songbooks and songs; a starter progression (I–vi–IV–V) is generated in your key.
- **Five views of every song**
  - *Notation* — treble staff per bar (SVG), with the bar's lyric syllables printed **under the melody notes they belong to** (separate syllables with `|`, e.g. `Morn-|ing light|is|break-ing`). Notes are clickable to select them for chord placement; placed chord changes are labelled above their note.
  - *Lyrics & Chords* — chord highlighted above the lyric of the same bar, line by line.
  - *Tablature* — tab for the selected instrument, generated from the melody assigned to strings/freets, headed by the bar's chord fingering, with the bar's lyric underneath.
  - *Chord Diagrams* — fingering boxes for every chord used in the song; click a chord anywhere to hear it strummed.
  - *Play Along* — a big "now playing" chord diagram that changes exactly when its chord sounds during practice playback, with the next chord previewed beside it, the current bar's staff/lyrics, and a clickable progression timeline (click any chord to jump to it).
- **Instruments** — 6-string guitar, ukulele, mandolin, **5-string banjo** (open-G), bass guitar and violin. Well-known open shapes are used where they exist; any other chord (Fmaj7, D#m7b5, C/E…) gets a searched, playable fingering. A per-song **capo** transposes diagram shapes correctly.
- **Play along**
  - Load a **WAV / MP3 / FLAC / OGG** backing track and play it in the built-in player.
  - Load a **MIDI file** — its notes are played back with computer instruments, scaled to the song's BPM.
  - **Metronome** with the song's BPM and time signature (e.g. 3/4, 6/8), visual beat dots, accented downbeat, and optional sync to the backing track.
  - **Chords on the correct note** — a bar can carry extra chord changes anchored to individual melody notes: click a note in Notation/Play Along view and use "Place chord", or add a chord change under the bar in the Editor. Placed chords sound exactly on their note (e.g. beat 3 of the bar) and show as markers above the staff note, in the tab header, and under the lyric in Lyrics & Chords. Old songbook files without placements still load.
  - **Transport bar & practice playback** — press play and the song itself plays: chord strums per bar plus the melody (or chords-only / melody-only), preceded by an optional one-bar count-in. The current bar is highlighted and scrolled into view as it plays. Prev/next-bar buttons jump around (restarting playback there), pause resumes from the bar it stopped on, practice tempo scales 50–100%, and you can loop the whole song or a single selected bar (click any bar number to select it).
- **MIDI keyboard → chord** — plug in a keyboard (Web MIDI), play a chord, and the app names it (e.g. `Am`, `G/B`), shows its fingering for the selected instrument, lets you hear it, and can **insert it as a new bar**. An on-screen piano does the same job without hardware.
- **Save / load documents** — export a songbook (or a single song) as a `.songbook.json` file and import it again later; everything also autosaves to browser/app storage.
- **Editing** — per-bar chord, lyric and melody fields; key, BPM, time signature, capo; whole-song transpose by semitone; print the current view.

### Melody syntax

Note names with optional durations, separated by spaces:

```
G4 B4 D5:8 A4:q. R:h
```

`:q` quarter, `:8`/`e` eighth, `:h` half, `:w` whole, `:16` sixteenth, a trailing `.` makes it dotted, `R` is a rest.

### Chord syntax

`C`, `Am`, `G7`, `Cmaj7`, `F#m7b5`, `Dsus4`, `Bb`, `C/E` (slash bass), …

## Browser edition

Prerequisites: Rust (`rustup target add wasm32-unknown-unknown`) and Trunk.

```sh
cargo install trunk
rustup target add wasm32-unknown-unknown
trunk serve          # develop at http://localhost:8080
trunk build --release  # static site in dist/
```

> Web MIDI in a browser requires a secure context **and** a Chromium-based browser
> (Chrome/Edge). `localhost` counts as secure; other sites must be HTTPS.

## ChordiNation Studio (Electron desktop app)

The Studio is the same Rust/WASM app wrapped in Electron. Electron serves the
Trunk-built files from a privileged `app://` protocol, so the app runs locally
with full WebAudio **and** Web MIDI (just plug in your keyboard — no browser
restrictions), works offline, and can be packaged as a real installer.

Prerequisites: Node.js 18+ (for Electron) plus the Rust/Trunk setup above.

```sh
npm install            # install Electron + electron-builder (dev only)
# If your npm version blocks Electron's postinstall script, approve it once:
#   npm install-scripts approve electron && npm install
npm run build:web      # trunk build --release  ->  dist/
npm run studio         # launch ChordiNation Studio locally
```

Development loop (hot reload of the web app inside the desktop shell):

```sh
trunk serve            # terminal 1: http://localhost:8080
npm run studio:dev     # terminal 2: Electron window pointing at the dev server
```

### Packaging installers

```sh
npm run build:studio        # installer for the current OS -> release/
npm run build:studio:win    # Windows NSIS + portable
npm run build:studio:mac    # macOS DMG
npm run build:studio:linux  # Linux AppImage + .deb
```

The finished app contains the whole WASM build under `resources/dist/` and
needs no browser, server or internet connection.

## Project layout

```
index.html          Trunk entry page
style.css           UI styling (dark studio theme, print stylesheet)
src/
  main.rs           Yew app: state, toolbar/sidebar, editor, file & storage I/O
  model.rs          Pure music model: chords, fingerings, tabs, songs/songbooks,
                    MIDI-file parser (unit-tested, no browser APIs)
  views.rs          Notation staff, lyrics+chords, tablature and chord-box SVG
  audio.rs          WebAudio: chord strumming, MIDI-file playback, metronome
  midi_input.rs     Web MIDI keyboard input (navigator.requestMIDIAccess)
electron/
  main.cjs          Studio shell: app:// serving of dist/, menu, permissions
  preload.cjs       Sandboxed bridge that tells the UI it is in desktop mode
  icon.png          App icon
package.json        npm scripts + electron-builder configuration
```

## Tests

```sh
cargo test            # chord theory, fingerings, tab assignment, MIDI parsing…
cargo check --target wasm32-unknown-unknown
```
