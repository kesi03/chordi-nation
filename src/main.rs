//! ChordiNation — a music notation document manager for the browser (Rust/WASM).
//! Create songs and songbooks, view them as notation / lyrics+chords / tablature,
//! see chord diagrams for guitar, ukulele, mandolin, 5-string banjo, bass and violin,
//! play along with audio or MIDI files to a metronome, save/load documents as JSON,
//! and play a MIDI keyboard (or the on-screen piano) to have chords detected.

mod audio;
mod midi_input;
mod model;
mod views;

use model::*;
use std::rc::Rc;
use wasm_bindgen::closure::Closure;
use wasm_bindgen::{JsCast, JsValue};
use web_sys::Event as WebEvent;
use yew::prelude::*;

const STORAGE_KEY: &str = "chordin-ation:v1";

#[derive(Clone, Copy, PartialEq, Eq)]
enum View {
    Notation,
    Lyrics,
    Tabs,
    Chords,
    PlayAlong,
    Editor,
}

enum Msg {
    SelectBook(usize),
    SelectSong(usize),
    SetView(View),
    SetInstrument(usize),
    NewBookTitle(String),
    CreateBook,
    DeleteBook,
    CreateSong,
    DeleteSong,
    DuplicateSong,
    SongTitle(String),
    SongArtist(String),
    SongKey(String),
    SongBpm(String),
    TimeSigNum(String),
    TimeSigDen(String),
    SongCapo(String),
    BarChord(usize, String),
    BarLyrics(usize, String),
    BarMelody(usize, String),
    AddBar,
    DeleteBar(usize),
    MoveBar(usize, bool), // true = move up
    LoadBookFile(WebEvent),
    LoadBookText(String),
    ExportBook,
    ExportSong,
    Print,
    AudioBackingFile(WebEvent),
    ClearAudio,
    MidiBackingFile(WebEvent),
    MidiFileBytes(String, Vec<u8>),
    PlayMidi,
    StopMidi,
    ToggleMetronome,
    SyncMetronome(bool),
    AudioStarted,
    AudioPaused,
    EnableMidi,
    MidiStatus(String),
    MidiNote(u8, u8, u8),
    PianoToggle(u8),
    ClearNotes,
    InsertDetected,
    PlayDetected,
    PlayChord(String),
    Transpose(i32),
    // practice-playback transport
    PlayPauseSong,
    StopSongPlayback,
    PrevBar,
    NextBar,
    SelectBar(usize),
    SetPlayMode(String),
    SetPracticeTempo(String),
    SetCountIn(bool),
    SetLoopAll(bool),
    SetLoopBar(bool),
    PlaybackTick,
    // chord placement on notes
    SelectNote(usize, usize), // (bar, pitched note index)
    SelectPlacement(usize, usize),
    SetPlaceChordText(String),
    PlaceChordAtSelected,
    RemoveChordAtSelected,
    AddPlacement(usize),
    PlacementChord(usize, usize, String),
    PlacementNote(usize, usize, String),
    DeletePlacement(usize, usize),
}

struct App {
    books: Vec<Songbook>,
    book_idx: usize,
    song_idx: usize,
    view: View,
    instrument_idx: usize,
    new_book_title: String,
    audio_url: Option<String>,
    audio_name: Option<String>,
    midi_song: Option<Rc<ParsedMidi>>,
    midi_name: Option<String>,
    midi_playing: bool,
    metronome_on: bool,
    sync_metronome: bool,
    active_notes: Vec<u8>,
    notice: String,
    midi_status: String,
    studio_mode: bool,
    // practice playback transport
    selected_bar: usize,
    song_playing: bool,
    paused_bar: Option<usize>,
    play_mode_idx: usize, // 0 chords+melody, 1 chords only, 2 melody only
    practice_tempo_pct: u32,
    count_in: bool,
    loop_all: bool,
    loop_bar: bool,
    song_poll_id: Option<i32>,
    selected_note: usize,
    place_chord_text: String,
}

/* ---------- small DOM helpers ---------- */

fn target_input(e: &WebEvent) -> Option<web_sys::HtmlInputElement> {
    e.target()?.dyn_into::<web_sys::HtmlInputElement>().ok()
}

/// Both Yew's InputEvent (oninput) and web_sys::Event (onchange) expose a target.
trait EventTarget {
    fn event_target(&self) -> Option<web_sys::EventTarget>;
}
impl EventTarget for WebEvent {
    fn event_target(&self) -> Option<web_sys::EventTarget> {
        self.target()
    }
}
impl EventTarget for InputEvent {
    fn event_target(&self) -> Option<web_sys::EventTarget> {
        self.target()
    }
}
fn input_value<T: EventTarget>(e: &T) -> String {
    let Some(t) = e.event_target() else { return String::new() };
    if let Ok(i) = t.clone().dyn_into::<web_sys::HtmlInputElement>() {
        return i.value();
    }
    if let Ok(s) = t.dyn_into::<web_sys::HtmlSelectElement>() {
        return s.value();
    }
    String::new()
}
fn input_checked<T: EventTarget>(e: &T) -> bool {
    e.event_target()
        .and_then(|t| t.dyn_into::<web_sys::HtmlInputElement>().ok())
        .map(|i| i.checked())
        .unwrap_or(false)
}
fn file_from_event(e: &WebEvent) -> Option<web_sys::File> {
    let input = target_input(e)?;
    input.files()?.get(0)
}

fn read_text_file(file: &web_sys::File, cb: Callback<String>) {
    let Ok(reader) = web_sys::FileReader::new() else { return };
    let reader2 = reader.clone();
    let closure: Closure<dyn FnMut(WebEvent)> = Closure::new(move |_: WebEvent| {
        let text = reader2
            .result()
            .ok()
            .and_then(|v| v.as_string())
            .unwrap_or_default();
        cb.emit(text);
    });
    reader.set_onload(Some(closure.as_ref().unchecked_ref()));
    let _ = reader.read_as_text(file);
    closure.forget();
}

fn read_array_buffer(file: &web_sys::File, name: String, cb: Callback<(String, Vec<u8>)>) {
    let Ok(reader) = web_sys::FileReader::new() else { return };
    let reader2 = reader.clone();
    let closure: Closure<dyn FnMut(WebEvent)> = Closure::new(move |_: WebEvent| {
        let bytes = reader2
            .result()
            .map(|v| js_sys::Uint8Array::new(&v).to_vec())
            .unwrap_or_default();
        cb.emit((name.clone(), bytes));
    });
    reader.set_onload(Some(closure.as_ref().unchecked_ref()));
    let _ = reader.read_as_array_buffer(file);
    closure.forget();
}

fn download_file(filename: &str, content: &str, mime: &str) {
    let arr = js_sys::Array::new();
    arr.push(&JsValue::from_str(content));
    let props = web_sys::BlobPropertyBag::new();
    props.set_type(mime);
    let Ok(blob) = web_sys::Blob::new_with_str_sequence_and_options(&arr, &props) else { return };
    let Ok(url) = web_sys::Url::create_object_url_with_blob(&blob) else { return };
    let Some(window) = web_sys::window() else { return };
    let Some(doc) = window.document() else { return };
    if let Ok(el) = doc.create_element("a") {
        if let Ok(anchor) = el.dyn_into::<web_sys::HtmlAnchorElement>() {
            anchor.set_href(&url);
            anchor.set_download(filename);
            if let Some(body) = doc.body() {
                let node: &web_sys::Node = anchor.unchecked_ref();
                let _ = body.append_child(node);
                anchor.click();
                let _ = body.remove_child(node);
            } else {
                anchor.click();
            }
        }
    }
    let _ = web_sys::Url::revoke_object_url(&url);
}

fn sanitize_filename(s: &str) -> String {
    let cleaned: String = s
        .chars()
        .map(|c| if c.is_alphanumeric() || c == '-' || c == '_' { c } else { '_' })
        .collect();
    let trimmed = cleaned.trim_matches('_');
    if trimmed.is_empty() { "songbook".to_string() } else { trimmed.to_string() }
}

fn confirm(message: &str) -> bool {
    web_sys::window()
        .and_then(|w| w.confirm_with_message(message).ok())
        .unwrap_or(false)
}

fn load_books() -> Vec<Songbook> {
    if let Some(window) = web_sys::window() {
        if let Ok(Some(storage)) = window.local_storage() {
            if let Ok(Some(json)) = storage.get_item(STORAGE_KEY) {
                if let Ok(books) = serde_json::from_str::<Vec<Songbook>>(&json) {
                    if !books.is_empty() {
                        return books;
                    }
                }
            }
        }
    }
    demo_books()
}

fn detect_studio_mode() -> bool {
    let Some(window) = web_sys::window() else { return false };
    match js_sys::Reflect::get(window.as_ref(), &JsValue::from_str("chordiStudio")) {
        Ok(v) => !v.is_undefined() && !v.is_null(),
        Err(_) => false,
    }
}

/* ---------- component ---------- */

impl App {
    fn book(&self) -> &Songbook {
        &self.books[self.book_idx.min(self.books.len().saturating_sub(1))]
    }
    fn song(&self) -> &Song {
        let book = self.book();
        &book.songs[self.song_idx.min(book.songs.len().saturating_sub(1))]
    }
    fn clamp(&mut self) {
        if self.books.is_empty() {
            self.books = demo_books();
        }
        self.book_idx = self.book_idx.min(self.books.len() - 1);
        if self.book().songs.is_empty() {
            self.books[self.book_idx].songs.push(template_song("Untitled Song", "C"));
        }
        self.song_idx = self.song_idx.min(self.book().songs.len() - 1);
        let bar_len = self.song().bars.len();
        self.selected_bar = if bar_len == 0 { 0 } else { self.selected_bar.min(bar_len - 1) };
        let pitched_len = self.song().bars.get(self.selected_bar).map(|b| b.pitched_count()).unwrap_or(0);
        self.selected_note = if pitched_len == 0 { 0 } else { self.selected_note.min(pitched_len - 1) };
        if self.instrument_idx >= INSTRUMENTS.len() {
            self.instrument_idx = 0;
        }
    }
    fn persist(&self) {
        if let Some(window) = web_sys::window() {
            if let Ok(Some(storage)) = window.local_storage() {
                if let Ok(json) = serde_json::to_string(&self.books) {
                    let _ = storage.set_item(STORAGE_KEY, &json);
                }
            }
        }
    }
    fn play_along_info(&self) -> views::PlayAlongInfo {
        let song = self.song();
        if self.song_playing {
            if let Some(now) = audio::now_chord() {
                let info = views::PlayAlongInfo {
                    current_chord: now.chord,
                    current_bar: now.bar,
                    current_note: now.note_index,
                    next: now.next,
                    playing: true,
                    counting_in: now.counting_in,
                    bar_fraction: now.bar_fraction,
                };
                return info;
            }
        }
        // Stopped: show the chord sounding at the selected bar/note.
        let bar_idx = self.selected_bar;
        let Some(bar) = song.bars.get(bar_idx) else {
            return views::PlayAlongInfo {
                current_chord: String::new(),
                current_bar: 0,
                current_note: 0,
                next: None,
                playing: false,
                counting_in: false,
                bar_fraction: 0.0,
            };
        };
        let cur = bar.chord_at_note(self.selected_note);
        let all = song.all_placements();
        let pos = cur.as_ref().and_then(|c| {
            all.iter().position(|(b, p)| *b == bar_idx && p.note_index == c.note_index && p.chord == c.chord)
        });
        let next = pos.and_then(|i| all.get(i + 1)).map(|(b, p)| (p.chord.clone(), *b, p.note_index));
        views::PlayAlongInfo {
            current_chord: cur.map(|c| c.chord).unwrap_or_default(),
            current_bar: bar_idx,
            current_note: self.selected_note,
            next,
            playing: false,
            counting_in: false,
            bar_fraction: 0.0,
        }
    }

    fn place_bar(&self, ctx: &Context<Self>) -> Html {
        let link = ctx.link();
        let cur = self
            .song()
            .bars
            .get(self.selected_bar)
            .and_then(|b| b.chord_at_note(self.selected_note));
        let cur_text = cur.map(|c| c.chord).unwrap_or_else(|| "\u{2014}".to_string());
        html! {
            <div class="place-bar no-print">
                <b>{"Place chord:"}</b>
                <input placeholder="e.g. G7" value={self.place_chord_text.clone()}
                       oninput={link.callback(|e: InputEvent| Msg::SetPlaceChordText(input_value(&e)))} />
                <span class="sel">{format!("on bar {}, note {} (now: {})", self.selected_bar + 1, self.selected_note + 1, cur_text)}</span>
                <button type="button" class="btn primary small" onclick={link.callback(|_| Msg::PlaceChordAtSelected)}>{"Place chord on selected note"}</button>
                <button type="button" class="btn small danger" onclick={link.callback(|_| Msg::RemoveChordAtSelected)}>{"Remove chord at note"}</button>
                <span style="font-size:12px;color:#7a6a52">{"Click a note on the staff to select it \u{2014} the chord then sounds from that note onward, in time."}</span>
            </div>
        }
    }

    fn detected_chord(&self) -> Option<String> {
        detect_chord(&self.active_notes)
    }
    fn restart_metronome(&self) {
        if self.metronome_on {
            let s = self.song();
            audio::set_metronome(true, s.bpm.max(20) as f64, s.time_sig_num.max(1) as usize);
        }
    }
    fn set_metronome(&mut self, on: bool) {
        self.metronome_on = on;
        let s = self.song();
        audio::set_metronome(on, s.bpm.max(20) as f64, s.time_sig_num.max(1) as usize);
    }

    fn clear_poll(&mut self) {
        if let Some(id) = self.song_poll_id.take() {
            if let Some(w) = web_sys::window() {
                w.clear_interval_with_handle(id);
            }
        }
    }

    fn stop_playback(&mut self) {
        audio::stop_song();
        self.song_playing = false;
        self.paused_bar = None;
        self.clear_poll();
    }

    fn start_poll(&mut self, ctx: &Context<Self>) {
        if self.song_poll_id.is_some() {
            return;
        }
        let cb: Callback<()> = ctx.link().callback(|_| Msg::PlaybackTick);
        let closure: Closure<dyn FnMut()> = Closure::new(move || cb.emit(()));
        if let Some(w) = web_sys::window() {
            if let Ok(id) = w.set_interval_with_callback_and_timeout_and_arguments_0(
                closure.as_ref().unchecked_ref(),
                150,
            ) {
                closure.forget();
                self.song_poll_id = Some(id);
            }
        }
    }

    fn start_song_playback(&mut self, ctx: &Context<Self>, use_count_in: bool) {
        self.stop_playback();
        let song = self.song().clone();
        if song.bars.is_empty() {
            self.notice = "This song has no bars to play yet \u{2014} add some in the Editor.".into();
            return;
        }
        let inst = INSTRUMENTS[self.instrument_idx].id;
        let mode = match self.play_mode_idx {
            1 => PlayMode::ChordsOnly,
            2 => PlayMode::MelodyOnly,
            _ => PlayMode::Both,
        };
        let only = self.loop_bar;
        let schedule = build_song_schedule(
            &song,
            inst,
            song.capo as i32,
            mode,
            self.practice_tempo_pct as f32 / 100.0,
            use_count_in && self.count_in,
            self.selected_bar.min(song.bars.len() - 1),
            only,
        );
        if schedule.events.is_empty() {
            self.notice = "Nothing to play in this bar/range for the chosen mode \u{2014} add chords or melody notes.".into();
            return;
        }
        audio::play_song(schedule, self.loop_all && !only, only);
        if !audio::is_song_playing() {
            self.notice = "Audio playback is unavailable in this browser.".into();
            return;
        }
        self.song_playing = true;
        self.paused_bar = None;
        self.start_poll(ctx);
        self.notice = format!(
            "Playing from bar {} at {}% tempo{}{}.",
            self.selected_bar + 1,
            self.practice_tempo_pct,
            if only { " (looping this bar)" } else if self.loop_all { " (looping song)" } else { "" },
            if use_count_in && self.count_in { " \u{2014} count-in first" } else { "" }
        );
    }
}

impl Component for App {
    type Message = Msg;
    type Properties = ();

    fn create(_ctx: &Context<Self>) -> Self {
        let studio = detect_studio_mode();
        let mut app = Self {
            books: load_books(),
            book_idx: 0,
            song_idx: 0,
            view: View::Notation,
            instrument_idx: 0,
            new_book_title: String::new(),
            audio_url: None,
            audio_name: None,
            midi_song: None,
            midi_name: None,
            midi_playing: false,
            metronome_on: false,
            sync_metronome: true,
            active_notes: Vec::new(),
            notice: if studio {
                "ChordiNation Studio (desktop app) \u{2014} your songbooks are stored locally in the app.".into()
            } else {
                "Welcome! Pick a song on the left, or create a new songbook.".into()
            },
            midi_status: "MIDI keyboard not connected yet.".into(),
            studio_mode: studio,
            selected_bar: 0,
            song_playing: false,
            paused_bar: None,
            play_mode_idx: 0,
            practice_tempo_pct: 100,
            count_in: true,
            loop_all: false,
            loop_bar: false,
            song_poll_id: None,
            selected_note: 0,
            place_chord_text: String::new(),
        };
        app.clamp();
        app
    }

    fn update(&mut self, ctx: &Context<Self>, msg: Msg) -> bool {
        match msg {
            Msg::SelectBook(i) => {
                if self.song_playing {
                    self.stop_playback();
                }
                self.book_idx = i;
                self.song_idx = 0;
                self.selected_bar = 0;
                self.clamp();
                self.restart_metronome();
            }
            Msg::SelectSong(i) => {
                if self.song_playing {
                    self.stop_playback();
                }
                self.song_idx = i;
                self.selected_bar = 0;
                self.clamp();
                self.restart_metronome();
            }
            Msg::SetView(v) => self.view = v,
            Msg::SetInstrument(i) => {
                if self.song_playing {
                    self.stop_playback();
                }
                self.instrument_idx = i.min(INSTRUMENTS.len() - 1);
            }
            Msg::NewBookTitle(s) => self.new_book_title = s,
            Msg::CreateBook => {
                let title = {
                    let t = self.new_book_title.trim();
                    if t.is_empty() {
                        format!("Untitled Book {}", self.books.len() + 1)
                    } else {
                        t.to_string()
                    }
                };
                let mut book = Songbook::new(&title);
                book.songs.push(template_song("Untitled Song", "C"));
                self.books.push(book);
                self.book_idx = self.books.len() - 1;
                self.song_idx = 0;
                self.new_book_title.clear();
                self.notice = format!("\u{201c}{}\u{201d} created. Add songs with \u{201c}+ New Song\u{201d}.", title);
                self.restart_metronome();
            }
            Msg::DeleteBook => {
                if confirm("Delete this songbook? This cannot be undone.") {
                    let title = self.book().title.clone();
                    self.books.remove(self.book_idx);
                    self.clamp();
                    self.notice = format!("Deleted \u{201c}{}\u{201d}.", title);
                    self.restart_metronome();
                }
            }
            Msg::CreateSong => {
                if self.song_playing {
                    self.stop_playback();
                }
                let key = self.song().key.clone();
                let n = self.book().songs.len() + 1;
                let song = template_song(&format!("New Song {}", n), &key);
                self.books[self.book_idx].songs.push(song);
                self.song_idx = self.book().songs.len() - 1;
                self.view = View::Editor;
                self.notice = "New song created in the key of the previous song. Edit its bars below.".into();
                self.restart_metronome();
            }
            Msg::DuplicateSong => {
                let mut copy = self.song().clone();
                copy.title = format!("{} copy", copy.title);
                let at = self.song_idx + 1;
                self.books[self.book_idx].songs.insert(at, copy);
                self.song_idx = at;
                self.notice = "Song duplicated.".into();
            }
            Msg::DeleteSong => {
                if self.song_playing {
                    self.stop_playback();
                }
                if confirm("Delete this song? This cannot be undone.") {
                    self.books[self.book_idx].songs.remove(self.song_idx);
                    self.clamp();
                    self.notice = "Song deleted.".into();
                    self.restart_metronome();
                }
            }
            Msg::SongTitle(s) => {
                self.books[self.book_idx].songs[self.song_idx].title = s;
            }
            Msg::SongArtist(s) => {
                self.books[self.book_idx].songs[self.song_idx].artist = s;
            }
            Msg::SongKey(s) => {
                self.books[self.book_idx].songs[self.song_idx].key = s;
            }
            Msg::SongBpm(s) => {
                if let Ok(v) = s.trim().parse::<u32>() {
                    self.books[self.book_idx].songs[self.song_idx].bpm = v.clamp(20, 320);
                    self.restart_metronome();
                }
            }
            Msg::TimeSigNum(s) => {
                if let Ok(v) = s.trim().parse::<u32>() {
                    self.books[self.book_idx].songs[self.song_idx].time_sig_num = v.clamp(1, 12);
                    self.restart_metronome();
                }
            }
            Msg::TimeSigDen(s) => {
                if let Ok(v) = s.trim().parse::<u32>() {
                    self.books[self.book_idx].songs[self.song_idx].time_sig_den = v;
                }
            }
            Msg::SongCapo(s) => {
                if self.song_playing {
                    self.stop_playback();
                }
                if let Ok(v) = s.trim().parse::<u32>() {
                    self.books[self.book_idx].songs[self.song_idx].capo = v.min(12);
                }
            }
            Msg::BarChord(i, s) => {
                if self.song_playing {
                    self.stop_playback();
                }
                if let Some(b) = self.books[self.book_idx].songs[self.song_idx].bars.get_mut(i) {
                    // keep a note-0 placement (if any) in sync with the bar chord field
                    if let Some(p0) = b.chord_changes.iter_mut().find(|p| p.note_index == 0) {
                        p0.chord = s.clone();
                    }
                    b.chord = s;
                }
            }
            Msg::BarLyrics(i, s) => {
                if self.song_playing {
                    self.stop_playback();
                }
                if let Some(b) = self.books[self.book_idx].songs[self.song_idx].bars.get_mut(i) {
                    b.lyrics = s;
                }
            }
            Msg::BarMelody(i, s) => {
                if self.song_playing {
                    self.stop_playback();
                }
                if let Some(b) = self.books[self.book_idx].songs[self.song_idx].bars.get_mut(i) {
                    b.melody = s;
                }
            }
            Msg::AddBar => {
                if self.song_playing {
                    self.stop_playback();
                }
                let last_chord = self
                    .song()
                    .bars
                    .last()
                    .map(|b| b.chord.clone())
                    .filter(|c| !c.trim().is_empty())
                    .unwrap_or_else(|| "C".to_string());
                self.books[self.book_idx].songs[self.song_idx].bars.push(Bar::new(&last_chord, "", ""));
            }
            Msg::DeleteBar(i) => {
                if self.song_playing {
                    self.stop_playback();
                }
                let song = &mut self.books[self.book_idx].songs[self.song_idx];
                if song.bars.len() > 1 && i < song.bars.len() {
                    song.bars.remove(i);
                }
            }
            Msg::MoveBar(i, up) => {
                if self.song_playing {
                    self.stop_playback();
                }
                let song = &mut self.books[self.book_idx].songs[self.song_idx];
                if up && i > 0 && i < song.bars.len() {
                    song.bars.swap(i, i - 1);
                } else if !up && i + 1 < song.bars.len() {
                    song.bars.swap(i, i + 1);
                }
            }
            Msg::Transpose(delta) => {
                if self.song_playing {
                    self.stop_playback();
                }
                self.books[self.book_idx].songs[self.song_idx].transpose(delta);
                self.notice = format!("Song transposed by {} semitone(s).", delta);
            }
            Msg::LoadBookFile(e) => {
                if let Some(file) = file_from_event(&e) {
                    read_text_file(&file, ctx.link().callback(Msg::LoadBookText));
                    self.notice = "Reading songbook file\u{2026}".into();
                }
            }
            Msg::LoadBookText(text) => {
                if let Ok(book) = serde_json::from_str::<Songbook>(&text) {
                    let title = book.title.clone();
                    self.books.push(book);
                    self.book_idx = self.books.len() - 1;
                    self.song_idx = 0;
                    self.clamp();
                    self.notice = format!("Imported songbook \u{201c}{}\u{201d}.", title);
                    self.restart_metronome();
                } else if let Ok(mut song) = serde_json::from_str::<Song>(&text) {
                    let title = song.title.clone();
                    if song.bars.is_empty() && song.title.is_empty() {
                        self.notice = "That file is not a ChordiNation songbook or song.".into();
                    } else {
                        let mut book = Songbook::new(&title);
                        book.songs.push(std::mem::replace(&mut song, Song::new("")));
                        self.books.push(book);
                        self.book_idx = self.books.len() - 1;
                        self.song_idx = 0;
                        self.clamp();
                        self.notice = format!("Imported song \u{201c}{}\u{201d} as a new songbook.", title);
                        self.restart_metronome();
                    }
                } else {
                    self.notice = "Could not import that file \u{2014} expected a ChordiNation songbook (.json).".into();
                }
            }
            Msg::ExportBook => {
                let book = self.book().clone();
                let name = format!("{}.songbook.json", sanitize_filename(&book.title));
                if let Ok(json) = serde_json::to_string_pretty(&book) {
                    download_file(&name, &json, "application/json");
                    self.notice = format!("Saved {} \u{2014} load it again any time with \u{201c}Import songbook\u{201d}.", name);
                }
            }
            Msg::ExportSong => {
                let song = self.song().clone();
                let name = format!("{}.song.json", sanitize_filename(&song.title));
                let mut book = Songbook::new(&song.title);
                book.songs.push(song);
                if let Ok(json) = serde_json::to_string_pretty(&book) {
                    download_file(&name, &json, "application/json");
                    self.notice = format!("Saved {}.", name);
                }
            }
            Msg::Print => {
                if let Some(w) = web_sys::window() {
                    let _ = w.print();
                }
            }
            Msg::AudioBackingFile(e) => {
                if let Some(file) = file_from_event(&e) {
                    let name = file.name();
                    let lower = name.to_lowercase();
                    if lower.ends_with(".mid") || lower.ends_with(".midi") {
                        let cb = ctx.link().callback(|(n, b): (String, Vec<u8>)| Msg::MidiFileBytes(n, b));
                        read_array_buffer(&file, name, cb);
                        self.notice = "Reading MIDI file\u{2026}".into();
                    } else if let Ok(url) = web_sys::Url::create_object_url_with_blob(&file) {
                        self.audio_url = Some(url);
                        self.audio_name = Some(name.clone());
                        self.notice = format!("Backing track \u{201c}{}\u{201d} loaded \u{2014} press play to play along.", name);
                    } else {
                        self.notice = "Could not load that audio file.".into();
                    }
                }
            }
            Msg::ClearAudio => {
                if let Some(u) = &self.audio_url {
                    let _ = web_sys::Url::revoke_object_url(u);
                }
                self.audio_url = None;
                self.audio_name = None;
            }
            Msg::MidiBackingFile(e) => {
                if let Some(file) = file_from_event(&e) {
                    let name = file.name();
                    let cb = ctx.link().callback(|(n, b): (String, Vec<u8>)| Msg::MidiFileBytes(n, b));
                    read_array_buffer(&file, name, cb);
                    self.notice = "Reading MIDI file\u{2026}".into();
                }
            }
            Msg::MidiFileBytes(name, bytes) => {
                audio::stop_midi_file();
                self.midi_playing = false;
                match parse_midi_file(&bytes) {
                    Ok(parsed) => {
                        self.notice = format!(
                            "MIDI file \u{201c}{}\u{201d}: {} notes, {:.1}s at file tempo. Press Play in the audio panel.",
                            name,
                            parsed.notes.len(),
                            parsed.duration_secs
                        );
                        self.midi_name = Some(name);
                        self.midi_song = Some(Rc::new(parsed));
                    }
                    Err(err) => {
                        self.midi_song = None;
                        self.midi_name = None;
                        self.notice = format!("Could not parse MIDI file: {}", err);
                    }
                }
            }
            Msg::PlayMidi => {
                if let Some(parsed) = &self.midi_song {
                    let bpm = self.song().bpm as f32;
                    audio::play_midi_file(parsed, bpm);
                    self.midi_playing = true;
                    self.notice = "Playing MIDI file (scaled to the song BPM).".into();
                }
            }
            Msg::StopMidi => {
                audio::stop_midi_file();
                self.midi_playing = false;
                self.notice = "MIDI playback stopped.".into();
            }
            Msg::ToggleMetronome => {
                let on = !self.metronome_on;
                self.set_metronome(on);
                self.notice = if on {
                    format!("Metronome on: {} bpm in {}/{}", self.song().bpm, self.song().time_sig_num, self.song().time_sig_den)
                } else {
                    "Metronome off.".into()
                };
            }
            Msg::SyncMetronome(v) => self.sync_metronome = v,
            Msg::AudioStarted => {
                if self.sync_metronome && !self.metronome_on {
                    self.set_metronome(true);
                }
            }
            Msg::AudioPaused => {
                if self.sync_metronome && self.metronome_on {
                    self.set_metronome(false);
                }
            }
            Msg::EnableMidi => {
                self.midi_status = "Requesting MIDI access\u{2026} (your browser may ask for permission)".into();
                let note_cb = ctx.link().callback(|(s, d1, d2): (u8, u8, u8)| Msg::MidiNote(s, d1, d2));
                let status_cb = ctx.link().callback(|s: String| Msg::MidiStatus(s));
                midi_input::enable_midi(
                    move |s, d1, d2| note_cb.emit((s, d1, d2)),
                    move |s| status_cb.emit(s),
                );
            }
            Msg::MidiStatus(s) => self.midi_status = s,
            Msg::MidiNote(status, data1, data2) => {
                let hi = status & 0xF0;
                if hi == 0x90 && data2 > 0 {
                    if !self.active_notes.contains(&data1) {
                        self.active_notes.push(data1);
                        self.active_notes.sort_unstable();
                    }
                    audio::play_tone_immediate(data1);
                } else if hi == 0x80 || (hi == 0x90 && data2 == 0) {
                    self.active_notes.retain(|&n| n != data1);
                }
            }
            Msg::PianoToggle(midi) => {
                if self.active_notes.contains(&midi) {
                    self.active_notes.retain(|&n| n != midi);
                } else {
                    self.active_notes.push(midi);
                    self.active_notes.sort_unstable();
                    audio::play_tone_immediate(midi);
                }
            }
            Msg::ClearNotes => self.active_notes.clear(),
            Msg::PlayDetected => {
                if let Some(name) = self.detected_chord() {
                    let inst = INSTRUMENTS[self.instrument_idx].id;
                    let capo = self.song().capo as i32;
                    audio::play_chord_on(inst, &name, capo);
                    self.notice = format!("Playing chord {}.", name);
                }
            }
            Msg::SelectNote(bar_idx, note_idx) => {
                self.selected_bar = bar_idx;
                self.selected_note = note_idx;
                self.paused_bar = None;
                self.clamp();
                if !self.song_playing {
                    self.notice = format!(
                        "Note {} of bar {} selected. Type a chord above and press \u{201c}Place chord\u{201d}.",
                        self.selected_note + 1,
                        self.selected_bar + 1
                    );
                }
            }
            Msg::SelectPlacement(bar_idx, note_idx) => {
                self.selected_bar = bar_idx;
                self.selected_note = note_idx;
                self.paused_bar = None;
                self.clamp();
                if let Some(p) = self.song().bars.get(self.selected_bar).and_then(|b| b.chord_at_note(self.selected_note)) {
                    if !self.song_playing {
                        let inst = INSTRUMENTS[self.instrument_idx].id;
                        let capo = self.song().capo as i32;
                        audio::play_chord_on(inst, &p.chord, capo);
                    }
                    self.notice = format!("{} \u{2014} bar {}, note {}.", p.chord, self.selected_bar + 1, self.selected_note + 1);
                }
            }
            Msg::SetPlaceChordText(s) => self.place_chord_text = s,
            Msg::PlaceChordAtSelected => {
                let text = self.place_chord_text.trim().to_string();
                if parse_chord(&text).is_none() {
                    self.notice = format!("\u{201c}{}\u{201d} isn't a recognised chord \u{2014} try e.g. G, Am, Cmaj7, F#m7b5.", text);
                } else if self.song().bars.get(self.selected_bar).map(|b| b.pitched_count()).unwrap_or(0) == 0 {
                    self.notice = "This bar has no melody notes yet \u{2014} add notes in the Editor first, then place the chord.".into();
                } else {
                    if self.song_playing {
                        self.stop_playback();
                    }
                    let note = self.selected_note;
                    let bar_idx = self.selected_bar;
                    let offset = {
                        let bar = &mut self.books[self.book_idx].songs[self.song_idx].bars[bar_idx];
                        if note == 0 {
                            bar.chord = text.clone();
                            bar.chord_changes.retain(|p| p.note_index != 0);
                        } else if let Some(p) = bar.chord_changes.iter_mut().find(|p| p.note_index == note) {
                            p.chord = text.clone();
                        } else {
                            bar.chord_changes.push(ChordPlacement { chord: text.clone(), note_index: note });
                            bar.chord_changes.sort_by_key(|p| p.note_index);
                        }
                        bar.pitched_note_offset(note)
                    };
                    self.notice = match offset {
                        Some(q) => format!("Placed {} on note {} of bar {} \u{2014} it sounds beat {} into the bar.", text, note + 1, bar_idx + 1, q + 1.0),
                        None => format!("Placed {} on note {} of bar {}.", text, note + 1, bar_idx + 1),
                    };
                }
            }
            Msg::RemoveChordAtSelected => {
                if self.song_playing {
                    self.stop_playback();
                }
                let note = self.selected_note;
                let bar_idx = self.selected_bar;
                if let Some(bar) = self.books[self.book_idx].songs[self.song_idx].bars.get_mut(bar_idx) {
                    if note == 0 {
                        bar.chord = String::new();
                    }
                    bar.chord_changes.retain(|p| p.note_index != note);
                }
                self.notice = format!("Removed the chord placed on note {} of bar {}.", note + 1, bar_idx + 1);
            }
            Msg::AddPlacement(bar_idx) => {
                if self.song_playing {
                    self.stop_playback();
                }
                let song = &mut self.books[self.book_idx].songs[self.song_idx];
                if let Some(bar) = song.bars.get_mut(bar_idx) {
                    let note = if bar.pitched_count() > 1 { 1 } else { 0 };
                    if bar.chord_changes.iter().any(|p| p.note_index == note) {
                        self.notice = format!("Bar {} already has a chord change on note {}.", bar_idx + 1, note + 1);
                    } else {
                        let chord = bar
                            .chord_at_note(note)
                            .map(|p| p.chord)
                            .filter(|c| !c.trim().is_empty())
                            .unwrap_or_else(|| "C".to_string());
                        bar.chord_changes.push(ChordPlacement { chord, note_index: note });
                        bar.chord_changes.sort_by_key(|p| p.note_index);
                        self.notice = format!("Added a chord change on note {} of bar {}. Set its chord and note below.", note + 1, bar_idx + 1);
                    }
                }
            }
            Msg::PlacementChord(bar_idx, pos, s) => {
                if self.song_playing {
                    self.stop_playback();
                }
                if let Some(bar) = self.books[self.book_idx].songs[self.song_idx].bars.get_mut(bar_idx) {
                    if let Some(p) = bar.chord_changes.get_mut(pos) {
                        p.chord = s.clone();
                        if p.note_index == 0 {
                            bar.chord = s;
                        }
                    }
                }
            }
            Msg::PlacementNote(bar_idx, pos, s) => {
                if self.song_playing {
                    self.stop_playback();
                }
                // editor shows 1-based note numbers
                let note = s.trim().parse::<usize>().map(|v| v.saturating_sub(1)).unwrap_or(0);
                if let Some(bar) = self.books[self.book_idx].songs[self.song_idx].bars.get_mut(bar_idx) {
                    if let Some(p) = bar.chord_changes.get_mut(pos) {
                        p.note_index = note;
                    }
                    bar.chord_changes.sort_by_key(|p| p.note_index);
                }
                self.clamp();
            }
            Msg::DeletePlacement(bar_idx, pos) => {
                if self.song_playing {
                    self.stop_playback();
                }
                if let Some(bar) = self.books[self.book_idx].songs[self.song_idx].bars.get_mut(bar_idx) {
                    if pos < bar.chord_changes.len() {
                        bar.chord_changes.remove(pos);
                    }
                }
            }
            Msg::PlayPauseSong => {
                if self.song_playing {
                    // pause: remember the bar that is sounding, resume there
                    let cur = audio::current_bar().unwrap_or(self.selected_bar);
                    let bar_len = self.song().bars.len();
                    let cur = if bar_len == 0 { 0 } else { cur.min(bar_len - 1) };
                    self.stop_playback();
                    self.selected_bar = cur;
                    self.paused_bar = Some(cur);
                    self.notice = format!("Paused at bar {}. Press play to resume from there.", cur + 1);
                } else {
                    let resume = self.paused_bar.is_some();
                    self.start_song_playback(ctx, !resume);
                    if resume {
                        self.notice = format!(
                            "Resumed from bar {} at {}% tempo.",
                            self.selected_bar + 1,
                            self.practice_tempo_pct
                        );
                    }
                }
            }
            Msg::StopSongPlayback => {
                self.stop_playback();
                self.notice = "Playback stopped.".into();
            }
            Msg::SelectBar(i) => {
                let bar_len = self.song().bars.len();
                self.selected_bar = if bar_len == 0 { 0 } else { i.min(bar_len - 1) };
                self.selected_note = 0;
                self.paused_bar = None;
                if !self.song_playing {
                    self.notice = format!("Bar {} selected \u{2014} press play in the transport bar to practise from there.", self.selected_bar + 1);
                }
            }
            Msg::PrevBar => {
                if self.selected_bar > 0 {
                    self.selected_bar -= 1;
                }
                self.paused_bar = None;
                if self.song_playing {
                    self.start_song_playback(ctx, false);
                }
            }
            Msg::NextBar => {
                let bar_len = self.song().bars.len();
                if bar_len > 0 && self.selected_bar + 1 < bar_len {
                    self.selected_bar += 1;
                }
                self.paused_bar = None;
                if self.song_playing {
                    self.start_song_playback(ctx, false);
                }
            }
            Msg::SetPlayMode(s) => {
                if let Ok(v) = s.trim().parse::<usize>() {
                    self.play_mode_idx = v.min(2);
                    if self.song_playing {
                        let cur = audio::current_bar().unwrap_or(self.selected_bar);
                        self.selected_bar = cur;
                        self.start_song_playback(ctx, false);
                    }
                }
            }
            Msg::SetPracticeTempo(s) => {
                if let Ok(v) = s.trim().parse::<u32>() {
                    self.practice_tempo_pct = v.clamp(25, 150);
                    if self.song_playing {
                        let cur = audio::current_bar().unwrap_or(self.selected_bar);
                        self.selected_bar = cur;
                        self.start_song_playback(ctx, false);
                    }
                }
            }
            Msg::SetCountIn(v) => self.count_in = v,
            Msg::SetLoopAll(v) => self.loop_all = v,
            Msg::SetLoopBar(v) => self.loop_bar = v,
            Msg::PlaybackTick => {
                if self.song_playing && !audio::is_song_playing() {
                    self.stop_playback();
                    self.notice = "Playback finished. Press play in the transport bar to go again.".into();
                }
            }
            Msg::PlayChord(name) => {
                let inst = INSTRUMENTS[self.instrument_idx].id;
                let capo = self.song().capo as i32;
                audio::play_chord_on(inst, &name, capo);
            }
            Msg::InsertDetected => {
                match self.detected_chord() {
                    Some(name) => {
                        let melody = self
                            .active_notes
                            .iter()
                            .map(|&m| midi_to_name(m))
                            .collect::<Vec<_>>()
                            .join(" ");
                        self.books[self.book_idx].songs[self.song_idx]
                            .bars
                            .push(Bar::new(&name, "", &melody));
                        self.notice = format!("Added a {} bar from the played notes. Edit it in the Editor tab.", name);
                    }
                    None => {
                        self.notice = "Play a recognisable chord first (e.g. C\u{2013}E\u{2013}G), then insert it.".into();
                    }
                }
            }
        }
        self.persist();
        true
    }

    fn view(&self, ctx: &Context<Self>) -> Html {
        let link = ctx.link();
        let book = self.book();
        let song = self.song();
        let inst = &INSTRUMENTS[self.instrument_idx];
        let capo = song.capo as i32;
        let detected = self.detected_chord();
        let play_cb: Callback<String> = link.callback(|name: String| Msg::PlayChord(name));
        let piano_cb: Callback<u8> = link.callback(|m: u8| Msg::PianoToggle(m));
        let select_bar_cb: Callback<usize> = link.callback(|i: usize| Msg::SelectBar(i));
        let select_note_cb: Callback<(usize, usize)> =
            link.callback(|(b, n): (usize, usize)| Msg::SelectNote(b, n));
        let select_placement_cb: Callback<(usize, usize)> =
            link.callback(|(b, n): (usize, usize)| Msg::SelectPlacement(b, n));
        let pa_info = self.play_along_info();
        let progress = if self.song_playing { audio::playback_progress() } else { None };
        let pos_bar = progress.map(|(b, _)| b).unwrap_or(self.selected_bar);
        let pos_frac = progress.map(|(_, f)| f).unwrap_or(0.0);
        let effective_bpm = (song.bpm as f32 * self.practice_tempo_pct as f32 / 100.0).round() as u32;

        let tabs = [
            (View::Notation, "Notation"),
            (View::Lyrics, "Lyrics & Chords"),
            (View::Tabs, "Tablature"),
            (View::Chords, "Chord Diagrams"),
            (View::PlayAlong, "Play Along"),
            (View::Editor, "Editor"),
        ];

        let body = match self.view {
            View::Notation => views::notation_view(song, &play_cb, self.selected_bar, self.selected_note, &select_bar_cb, &select_note_cb),
            View::Lyrics => views::lyrics_view(song, &play_cb, self.selected_bar, &select_bar_cb),
            View::Tabs => views::tab_view(song, inst, capo, &play_cb, self.selected_bar, &select_bar_cb),
            View::Chords => views::chord_diagrams_view(song, inst, capo, &play_cb),
            View::PlayAlong => views::play_along_view(song, inst, capo, &pa_info, &play_cb, &select_note_cb, &select_placement_cb),
            View::Editor => self.editor_view(ctx),
        };

        html! {
            <>
                <header class="topbar">
                    <div class="brand">
                        <span class="note">{"\u{266a}"}</span>{" ChordiNation"}
                        <small>{if self.studio_mode {"Studio \u{2014} desktop app for Windows, macOS and Linux"} else {"Songbook & notation manager for the browser"}}</small>
                    </div>
                    <div class="spacer"></div>
                    <span class="status">{self.notice.clone()}</span>
                    <button class="btn" onclick={link.callback(|_| Msg::ExportSong)}>{"Export song"}</button>
                    <button class="btn primary" onclick={link.callback(|_| Msg::ExportBook)}>{"Save songbook"}</button>
                    <label class="filelabel">
                        {"Import songbook"}
                        <input type="file" accept=".json,application/json"
                               onchange={link.callback(|e: WebEvent| Msg::LoadBookFile(e))} />
                    </label>
                    <button class="btn" onclick={link.callback(|_| Msg::Print)}>{"Print"}</button>
                </header>

                <div class="transport">
                    <div class="tgroup">
                        <button type="button" class="tbtn" title="Previous bar" disabled={self.selected_bar == 0}
                                onclick={link.callback(|_| Msg::PrevBar)}>{"\u{23ee}"}</button>
                        <button type="button" class="tbtn main" title={if self.song_playing {"Pause"} else {"Play song (practice)"}}
                                onclick={link.callback(|_| Msg::PlayPauseSong)}>{if self.song_playing {"\u{23f8}"} else {"\u{25b6}"}}</button>
                        <button type="button" class="tbtn" title="Stop" disabled={!self.song_playing && self.paused_bar.is_none()}
                                onclick={link.callback(|_| Msg::StopSongPlayback)}>{"\u{23f9}"}</button>
                        <button type="button" class="tbtn" title="Next bar" disabled={self.selected_bar + 1 >= song.bars.len()}
                                onclick={link.callback(|_| Msg::NextBar)}>{"\u{23ed}"}</button>
                    </div>
                    <div class="pos">{format!("Bar ")}<b>{pos_bar + 1}</b>{format!(" / {} \u{00b7} {} \u{00b7} {} bpm", song.bars.len(), if song.key.is_empty() {"C".to_string()} else {song.key.clone()}, effective_bpm)}</div>
                    <div class="progress"><div class="fill" style={format!("width:{:.1}%", (pos_frac * 100.0).clamp(0.0, 100.0))}></div></div>
                    <div class="tsep"></div>
                    <div class="tgroup">
                        <span>{"Play:"}</span>
                        <select onchange={link.callback(|e: WebEvent| Msg::SetPlayMode(input_value(&e)))}>
                            <option value="0" selected={self.play_mode_idx == 0}>{"Chords + melody"}</option>
                            <option value="1" selected={self.play_mode_idx == 1}>{"Chords only"}</option>
                            <option value="2" selected={self.play_mode_idx == 2}>{"Melody only"}</option>
                        </select>
                    </div>
                    <div class="tgroup">
                        <span>{"Practice tempo:"}</span>
                        <select onchange={link.callback(|e: WebEvent| Msg::SetPracticeTempo(input_value(&e)))}>
                            {[50u32, 60, 75, 90, 100].iter().map(|&p| html! {
                                <option value={p.to_string()} selected={p == self.practice_tempo_pct}>{format!("{}%", p)}</option>
                            }).collect::<Html>()}
                        </select>
                    </div>
                    <label class="ck">
                        <input type="checkbox" checked={self.count_in}
                               onchange={link.callback(|e: WebEvent| Msg::SetCountIn(input_checked(&e)))} />{"Count-in"}
                    </label>
                    <label class="ck">
                        <input type="checkbox" checked={self.loop_all}
                               onchange={link.callback(|e: WebEvent| Msg::SetLoopAll(input_checked(&e)))} />{"Loop song"}
                    </label>
                    <label class="ck">
                        <input type="checkbox" checked={self.loop_bar}
                               onchange={link.callback(|e: WebEvent| Msg::SetLoopBar(input_checked(&e)))} />{"Loop bar"}
                    </label>
                </div>

                <div class="layout">
                    <aside class="sidebar">
                        <div class="panel">
                            <h3>{"Songbooks"}</h3>
                            <label class="lbl">{"Current songbook"}</label>
                            <select class="inp" style="width:100%"
                                    onchange={link.callback(|e: WebEvent| Msg::SelectBook(input_value(&e).parse::<usize>().unwrap_or(0)))}>
                                {self.books.iter().enumerate().map(|(i, b)| html! {
                                    <option value={i.to_string()} selected={i == self.book_idx}>{b.title.clone()}</option>
                                }).collect::<Html>()}
                            </select>
                            <label class="lbl">{"New songbook title"}</label>
                            <div class="row">
                                <input class="inp" style="flex:1" placeholder="e.g. Christmas Carols"
                                       value={self.new_book_title.clone()}
                                       oninput={link.callback(|e: InputEvent| Msg::NewBookTitle(input_value(&e)))} />
                                <button class="btn primary" onclick={link.callback(|_| Msg::CreateBook)}>{"Create"}</button>
                            </div>
                            <div class="row" style="margin-top:8px">
                                <button class="btn small danger" onclick={link.callback(|_| Msg::DeleteBook)}>{"Delete book"}</button>
                            </div>

                            <label class="lbl">{"Songs"}</label>
                            <div class="songlist">
                                {book.songs.iter().enumerate().map(|(i, s)| html! {
                                    <button class={if i == self.song_idx {"song-item active"} else {"song-item"}}
                                            onclick={link.callback(move |_| Msg::SelectSong(i))}>
                                        {s.title.clone()}
                                        <small>{format!("{} \u{00b7} {} \u{00b7} {} bars \u{00b7} {} bpm", if s.artist.is_empty() {"(no artist)".to_string()} else {s.artist.clone()}, if s.key.is_empty() {"C".to_string()} else {s.key.clone()}, s.bars.len(), s.bpm)}</small>
                                    </button>
                                }).collect::<Html>()}
                            </div>
                            <div class="row" style="margin-top:10px">
                                <button class="btn primary" onclick={link.callback(|_| Msg::CreateSong)}>{"+ New Song"}</button>
                                <button class="btn small" onclick={link.callback(|_| Msg::DuplicateSong)}>{"Duplicate"}</button>
                                <button class="btn small danger" onclick={link.callback(|_| Msg::DeleteSong)}>{"Delete"}</button>
                            </div>
                        </div>

                        <div class="panel">
                            <h3>{"Instrument & Chords"}</h3>
                            <label class="lbl">{"Instrument"}</label>
                            <select class="inp" style="width:100%"
                                    onchange={link.callback(|e: WebEvent| Msg::SetInstrument(input_value(&e).parse::<usize>().unwrap_or(0)))}>
                                {INSTRUMENTS.iter().enumerate().map(|(i, ins)| html! {
                                    <option value={i.to_string()} selected={i == self.instrument_idx}>{ins.name}</option>
                                }).collect::<Html>()}
                            </select>
                            <p class="hint">{format!("Tuning: {}. Chord diagrams and tabs update instantly. Click any chord to hear it.", inst.tuning_label)}</p>
                            <label class="lbl">{"Capo (this song)"}</label>
                            <select class="inp"
                                    onchange={link.callback(|e: WebEvent| Msg::SongCapo(input_value(&e)))}>
                                {(0..=12).map(|c| html! {
                                    <option value={c.to_string()} selected={(c as u32) == song.capo}>{c.to_string()}</option>
                                }).collect::<Html>()}
                            </select>
                        </div>

                        <div class="panel">
                            <h3>{"Audio & Play-Along"}</h3>
                            <label class="filelabel">
                                {"Add backing track (WAV / MP3 / FLAC / OGG)"}
                                <input type="file" accept="audio/*,.wav,.mp3,.flac,.ogg,.m4a,.mid,.midi"
                                       onchange={link.callback(|e: WebEvent| Msg::AudioBackingFile(e))} />
                            </label>
                            {if let Some(url) = &self.audio_url {
                                html! {
                                    <div>
                                        <p class="hint">{format!("Now loaded: {}", self.audio_name.clone().unwrap_or_default())}</p>
                                        <audio controls=true src={url.clone()}
                                               onplay={link.callback(|_| Msg::AudioStarted)}
                                               onpause={link.callback(|_| Msg::AudioPaused)}></audio>
                                        <button class="btn small danger" onclick={link.callback(|_| Msg::ClearAudio)}>{"Remove track"}</button>
                                    </div>
                                }
                            } else { Html::default() }}
                            <label class="filelabel" style="margin-top:8px">
                                {"Add MIDI file to play along (.mid)"}
                                <input type="file" accept=".mid,.midi,audio/midi,audio/x-midi"
                                       onchange={link.callback(|e: WebEvent| Msg::MidiBackingFile(e))} />
                            </label>
                            {match &self.midi_song {
                                Some(parsed) => html! {
                                    <div>
                                        <p class="hint">{format!("{} \u{2014} {} notes, {:.1} sec at file tempo", self.midi_name.clone().unwrap_or_default(), parsed.notes.len(), parsed.duration_secs)}</p>
                                        <div class="row">
                                            <button class="btn primary" disabled={self.midi_playing} onclick={link.callback(|_| Msg::PlayMidi)}>{"\u{25b6} Play MIDI"}</button>
                                            <button class="btn" disabled={!self.midi_playing} onclick={link.callback(|_| Msg::StopMidi)}>{"Stop"}</button>
                                        </div>
                                    </div>
                                },
                                None => Html::default(),
                            }}
                            <label class="lbl">{"Tempo (BPM)"}</label>
                            <input class="inp" type="number" min="20" max="320" style="width:110px"
                                   value={song.bpm.to_string()}
                                   oninput={link.callback(|e: InputEvent| Msg::SongBpm(input_value(&e)))} />
                            <label class="lbl">{"Time signature"}</label>
                            <div class="row">
                                <select class="inp" onchange={link.callback(|e: WebEvent| Msg::TimeSigNum(input_value(&e)))}>
                                    {(2..=9).map(|n| html! {
                                        <option value={n.to_string()} selected={n == song.time_sig_num}>{n.to_string()}</option>
                                    }).collect::<Html>()}
                                </select>
                                <span>{"/"}</span>
                                <select class="inp" onchange={link.callback(|e: WebEvent| Msg::TimeSigDen(input_value(&e)))}>
                                    {[2u32, 4, 8, 16].iter().map(|&d| html! {
                                        <option value={d.to_string()} selected={d == song.time_sig_den}>{d.to_string()}</option>
                                    }).collect::<Html>()}
                                </select>
                            </div>
                            {views::beat_dots(song.time_sig_num)}
                            <div class="row">
                                <button class={if self.metronome_on {"btn primary"} else {"btn"}}
                                        onclick={link.callback(|_| Msg::ToggleMetronome)}>
                                    {if self.metronome_on {"\u{25a0} Stop metronome"} else {"\u{25b6} Metronome"}}
                                </button>
                                <label class="row" style="font-size:13px">
                                    <input type="checkbox" checked={self.sync_metronome}
                                           onchange={link.callback(|e: WebEvent| Msg::SyncMetronome(input_checked(&e)))} />
                                    {"sync with backing track"}
                                </label>
                            </div>
                            <p class="hint">{"Audio (WAV/MP3/FLAC/OGG) plays in the player above; the metronome starts with it when \u{201c}sync\u{201d} is on. MIDI files are played back with computer instruments, scaled to this song\u{2019}s BPM. To practise the song itself, use the transport bar at the top: press play and Chords/Melody follow along bar by bar."}</p>
                        </div>

                        <div class="panel">
                            <h3>{"MIDI Keyboard \u{2192} Chord"}</h3>
                            <button class="btn primary" onclick={link.callback(|_| Msg::EnableMidi)}>{"Enable MIDI keyboard"}</button>
                            <p class="midi-status">{self.midi_status.clone()}</p>
                            <div class="detected">{detected.clone().unwrap_or_else(|| "\u{2014}".to_string())}</div>
                            <div class="detected-notes">
                                {if self.active_notes.is_empty() {
                                    "Play some notes\u{2026}".to_string()
                                } else {
                                    format!("Notes: {}", self.active_notes.iter().map(|&m| midi_to_name(m)).collect::<Vec<_>>().join(" "))
                                }}
                            </div>
                            {views::piano_keyboard(&self.active_notes, &piano_cb)}
                            <div class="row">
                                <button class="btn" disabled={detected.is_none()} onclick={link.callback(|_| Msg::PlayDetected)}>{"Play chord"}</button>
                                <button class="btn" disabled={detected.is_none()} onclick={link.callback(|_| Msg::InsertDetected)}>{"Insert as new bar"}</button>
                                <button class="btn small" onclick={link.callback(|_| Msg::ClearNotes)}>{"Clear"}</button>
                            </div>
                            <p class="hint">{"Play a chord on your MIDI keyboard (or tap the piano above) and ChordiNation names it, shows the fingering and can insert it into this song. Web MIDI needs Chrome/Edge over HTTPS or localhost \u{2014} in the Studio desktop app just plug in and play."}</p>
                            {match &detected {
                                Some(name) => views::chord_box(inst, name, capo, &play_cb),
                                None => Html::default(),
                            }}
                        </div>
                    </aside>

                    <main>
                        <div class="tabs no-print">
                            {tabs.iter().copied().map(|(v, label)| html! {
                                <button class={if self.view == v {"tab active"} else {"tab"}}
                                        onclick={link.callback(move |_| Msg::SetView(v))}>{label}</button>
                            }).collect::<Html>()}
                        </div>
                        {match self.view {
                            View::Editor => body,
                            _ => html! {
                                <div class="paper">
                                    <h2>{song.title.clone()}</h2>
                                    <div class="sub">
                                        {format!("{} \u{00b7} key {} \u{00b7} {} bpm \u{00b7} {}/{} \u{00b7} {} \u{00b7} {} bars{}",
                                            if song.artist.is_empty() {"Unknown artist".to_string()} else {song.artist.clone()},
                                            if song.key.is_empty() {"C".to_string()} else {song.key.clone()},
                                            song.bpm, song.time_sig_num, song.time_sig_den,
                                            inst.name, song.bars.len(),
                                            if song.capo > 0 { format!(" \u{00b7} capo {}", song.capo) } else { String::new() })}
                                    </div>
                                    {if matches!(self.view, View::Notation | View::PlayAlong) { self.place_bar(ctx) } else { Html::default() }}
                                    {body}
                                </div>
                            },
                        }}
                    </main>
                </div>
            </>
        }
    }
}

impl App {
    fn placements_editor(&self, ctx: &Context<Self>, bar_idx: usize, bar: &Bar) -> Html {
        let link = ctx.link();
        let mut rows: Vec<Html> = Vec::new();
        for (pos, p) in bar.chord_changes.iter().enumerate() {
            let beat_note = bar
                .pitched_note_offset(p.note_index)
                .map(|q| format!("(beat {:.1})", q + 1.0))
                .unwrap_or_default();
            let ch = p.chord.clone();
            rows.push(html! {
                <div class="row" style="font-size:13px;margin-bottom:5px">
                    <span>{"changes to"}</span>
                    <input class="inp" style="width:92px" value={p.chord.clone()}
                           oninput={link.callback(move |e: InputEvent| Msg::PlacementChord(bar_idx, pos, input_value(&e)))} />
                    <button type="button" class="btn small" title="Play this chord" onclick={link.callback(move |_| Msg::PlayChord(ch.clone()))}>{"\u{25b6}"}</button>
                    <span>{"at note"}</span>
                    <input class="inp" type="number" min="1" style="width:64px" value={(p.note_index + 1).to_string()}
                           oninput={link.callback(move |e: InputEvent| Msg::PlacementNote(bar_idx, pos, input_value(&e)))} />
                    <span style="color:var(--muted)">{beat_note}</span>
                    <button type="button" class="btn small danger" title="Remove this chord change"
                            onclick={link.callback(move |_| Msg::DeletePlacement(bar_idx, pos))}>{"\u{2715}"}</button>
                </div>
            });
        }
        rows.push(html! {
            <button type="button" class="btn small" onclick={link.callback(move |_| Msg::AddPlacement(bar_idx))}>{"+ Chord change on a note"}</button>
        });
        html! { <div style="margin:2px 0 10px 44px">{rows}</div> }
    }

    fn editor_view(&self, ctx: &Context<Self>) -> Html {
        let link = ctx.link();
        let song = self.song();
        html! {
            <div>
                <div class="help">
                    {"Each row is one bar. "}
                    <b>{"Chord"}</b>{" e.g. "}
                    <code>{"G"}</code><code>{"Am"}</code><code>{"Cmaj7"}</code><code>{"F#m7b5"}</code><code>{"C/E"}</code>
                    {". Each bar\u{2019}s lyrics are matched to that same bar \u{2014} shown under its chord, and under its melody notes in Notation view. Separate lyric syllables with \"|\" (e.g. "}
                    <code>{"Morn-|ing light|is|break-ing"}</code>
                    {") to pin one syllable to each melody note. "}
                    {"To change chord mid-bar, use \u{201c}+ Chord change on a note\u{201d} under the bar (or click a note in Notation view and use \u{201c}Place chord\u{201d}) \u{2014} the new chord then sounds exactly on that note during playback and in the Play Along view. "}
                    <b>{"Melody"}</b>{" is note names with optional durations: "}
                    <code>{"G4 B4 D5:8 A4:q."}</code>
                    {" (\u{201c}:q\u{201d}=quarter, \u{201c}:8\u{201d}=eighth, \u{201c}:h\u{201d}=half, \u{201c}R\u{201d}=rest; a trailing dot = dotted). Lyrics appear under the chord in every view."}
                </div>
                <div class="paper" style="margin-bottom:16px">
                    <div class="meta-grid">
                        <div>
                            <label class="lbl">{"Title"}</label>
                            <input class="inp" style="width:100%" value={song.title.clone()}
                                   oninput={link.callback(|e: InputEvent| Msg::SongTitle(input_value(&e)))} />
                        </div>
                        <div>
                            <label class="lbl">{"Artist"}</label>
                            <input class="inp" style="width:100%" value={song.artist.clone()}
                                   oninput={link.callback(|e: InputEvent| Msg::SongArtist(input_value(&e)))} />
                        </div>
                        <div>
                            <label class="lbl">{"Key (e.g. G, Am)"}</label>
                            <input class="inp" style="width:100%" value={song.key.clone()}
                                   oninput={link.callback(|e: InputEvent| Msg::SongKey(input_value(&e)))} />
                        </div>
                        <div>
                            <label class="lbl">{"Transpose whole song"}</label>
                            <div class="row">
                                <button class="btn" onclick={link.callback(|_| Msg::Transpose(-1))}>{"\u{2212} semitone"}</button>
                                <button class="btn" onclick={link.callback(|_| Msg::Transpose(1))}>{"+ semitone"}</button>
                            </div>
                        </div>
                    </div>
                </div>
                {song.bars.iter().enumerate().map(|(i, bar)| html! {
                    <div>
                    <div class={if i == self.selected_bar {"bar-edit selected"} else {"bar-edit"}}>
                        <div class="idx"><button type="button" class={if i == self.selected_bar {"selected"} else {""}} title="Practice from this bar"
                            onclick={link.callback(move |_| Msg::SelectBar(i))}>{format!("{}", i + 1)}</button></div>
                        <input class="inp" placeholder="Chord" value={bar.chord.clone()}
                               oninput={link.callback(move |e: InputEvent| Msg::BarChord(i, input_value(&e)))} />
                        <input class="inp" placeholder="Lyrics for this bar\u{2026}" value={bar.lyrics.clone()}
                               oninput={link.callback(move |e: InputEvent| Msg::BarLyrics(i, input_value(&e)))} />
                        <input class="inp" placeholder="Melody: G4 B4 D5\u{2026}" value={bar.melody.clone()}
                               oninput={link.callback(move |e: InputEvent| Msg::BarMelody(i, input_value(&e)))} />
                        <div class="row" style="flex-wrap:nowrap">
                            {if bar.chord.trim().is_empty() { Html::default() } else {
                                let ch = bar.chord.clone();
                                html! { <button class="btn small" title="Play chord" onclick={link.callback(move |_| Msg::PlayChord(ch.clone()))}>{"\u{25b6}"}</button> }
                            }}
                            <button class="btn small" disabled={i == 0} onclick={link.callback(move |_| Msg::MoveBar(i, true))}>{"\u{2191}"}</button>
                            <button class="btn small" disabled={i + 1 >= song.bars.len()} onclick={link.callback(move |_| Msg::MoveBar(i, false))}>{"\u{2193}"}</button>
                            <button class="btn small danger" disabled={song.bars.len() <= 1} onclick={link.callback(move |_| Msg::DeleteBar(i))}>{"\u{2715}"}</button>
                        </div>
                    </div>
                    {self.placements_editor(ctx, i, bar)}
                    </div>
                }).collect::<Html>()}
                <button class="btn primary" onclick={link.callback(|_| Msg::AddBar)}>{"+ Add bar"}</button>
            </div>
        }
    }
}

fn main() {
    yew::Renderer::<App>::new().render();
}
