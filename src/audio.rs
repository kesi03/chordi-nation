//! WebAudio output: chord playback, MIDI-file playback and a metronome.
//! Uses a single shared AudioContext kept in thread-local storage.

use crate::model::{
    fingering_for, fingering_midi_notes, instrument_by_id, parse_chord, ParsedMidi, SongSchedule,
};
use std::cell::RefCell;
use wasm_bindgen::closure::Closure;
use wasm_bindgen::JsCast;
use web_sys::{AudioContext, GainNode, OscillatorNode, OscillatorType};

struct SongPlayback {
    schedule: SongSchedule,
    loop_all: bool,
    loop_one: bool,
    timer_id: Option<i32>,
    start_time: f64,
    current_bar: Option<usize>,
}

struct AudioState {
    ctx: Option<AudioContext>,
    master: Option<GainNode>,
    /// Scheduled (oscillator, gain) pairs for timed playback so they can be stopped.
    nodes: Vec<(OscillatorNode, GainNode)>,
    metro_id: Option<i32>,
    metro_beat: usize,
    song: Option<SongPlayback>,
}

impl AudioState {
    fn new() -> Self {
        Self { ctx: None, master: None, nodes: Vec::new(), metro_id: None, metro_beat: 0, song: None }
    }
}

thread_local! {
    static STATE: RefCell<AudioState> = RefCell::new(AudioState::new());
}

fn ensure_ctx() -> Option<AudioContext> {
    STATE.with(|s| {
        let mut st = s.borrow_mut();
        if st.ctx.is_none() {
            let ctx = AudioContext::new().ok()?;
            let master = ctx.create_gain().ok()?;
            let _ = master.gain().set_value(0.9);
            let _ = master.connect_with_audio_node(&ctx.destination());
            st.master = Some(master);
            st.ctx = Some(ctx);
        }
        if let Some(ctx) = &st.ctx {
            let _ = ctx.resume();
        }
        st.ctx.clone()
    })
}

fn freq_of(midi: u8) -> f32 {
    440.0 * 2f32.powf((midi as f32 - 69.0) / 12.0)
}

fn schedule_tone(
    ctx: &AudioContext,
    midi: u8,
    start: f64,
    dur: f64,
    velocity: f32,
    wave: OscillatorType,
    track: bool,
) {
    let osc = match ctx.create_oscillator() {
        Ok(o) => o,
        Err(_) => return,
    };
    let gain = match ctx.create_gain() {
        Ok(g) => g,
        Err(_) => return,
    };
    let _ = osc.frequency().set_value_at_time(freq_of(midi), start);
    let _ = osc.set_type(wave);
    let peak = velocity.clamp(0.01, 1.0);
    let _ = gain.gain().set_value_at_time(0.0001, start);
    let _ = gain.gain().linear_ramp_to_value_at_time(peak, start + 0.015);
    let _ = gain
        .gain()
        .exponential_ramp_to_value_at_time(0.001, (start + dur).max(start + 0.02));
    let _ = osc.connect_with_audio_node(&gain);
    STATE.with(|s| {
        let st = s.borrow();
        if let Some(master) = &st.master {
            let _ = gain.connect_with_audio_node(master);
        } else {
            let _ = gain.connect_with_audio_node(&ctx.destination());
        }
    });
    let _ = osc.start_with_when(start);
    let _ = osc.stop_with_when(start + dur + 0.05);
    if track {
        STATE.with(|s| s.borrow_mut().nodes.push((osc, gain)));
    }
}

/// Play a single note immediately (e.g. piano-key / MIDI-keyboard feedback).
pub fn play_tone_immediate(midi: u8) {
    let Some(ctx) = ensure_ctx() else { return };
    let start = ctx.current_time() + 0.001;
    schedule_tone(&ctx, midi, start, 0.7, 0.35, OscillatorType::Triangle, false);
}

/// Play the midi notes of a chord name on an instrument, strummed low -> high.
pub fn play_chord_on(instrument_id: &str, chord_name: &str, capo: i32) {
    let Some(ctx) = ensure_ctx() else { return };
    let inst = instrument_by_id(instrument_id);
    let mut notes: Vec<u8> = Vec::new();
    if let Some(f) = fingering_for(inst, chord_name) {
        notes = fingering_midi_notes(inst, &f.frets, capo);
    }
    if notes.is_empty() {
        if let Some(p) = parse_chord(chord_name) {
            for iv in &p.intervals {
                notes.push((48 + p.root_pc + iv) as u8);
            }
        }
    }
    let now = ctx.current_time() + 0.02;
    for (i, m) in notes.iter().enumerate() {
        schedule_tone(
            &ctx,
            *m,
            now + i as f64 * 0.045,
            1.4,
            0.32,
            OscillatorType::Triangle,
            false,
        );
    }
}

/// Schedule a parsed MIDI file for playback. `target_bpm` rescales the file's
/// tempo uniformly so it matches the song's BPM (pass 0 to keep file tempo).
pub fn play_midi_file(parsed: &ParsedMidi, target_bpm: f32) {
    stop_midi_file();
    let Some(ctx) = ensure_ctx() else { return };
    let scale = if target_bpm > 0.0 { parsed.tempo_scale_for_bpm(target_bpm) } else { 1.0 };
    let now = ctx.current_time() + 0.08;
    for note in &parsed.notes {
        let start = now + (parsed.tick_to_secs(note.start_tick) * scale) as f64;
        let dur = ((parsed.tick_to_secs(note.start_tick + note.dur_tick)
            - parsed.tick_to_secs(note.start_tick))
            * scale)
            .max(0.05) as f64;
        let vel = 0.05 + (note.velocity as f32 / 127.0) * 0.3;
        let wave = if note.channel == 9 {
            OscillatorType::Square
        } else {
            OscillatorType::Triangle
        };
        schedule_tone(&ctx, note.midi, start, dur, vel, wave, true);
    }
}

fn stop_all_nodes() {
    STATE.with(|s| {
        let mut st = s.borrow_mut();
        for (osc, _gain) in st.nodes.drain(..) {
            let _ = osc.stop();
        }
    });
}

pub fn stop_midi_file() {
    stop_song();
    stop_all_nodes();
}

/* ---------------- metronome ---------------- */

fn metro_click(accent: bool) {
    let Some(ctx) = ensure_ctx() else { return };
    schedule_click_at(&ctx, ctx.current_time() + 0.001, accent);
}

fn schedule_click_at(ctx: &AudioContext, start: f64, accent: bool) {
    let osc = match ctx.create_oscillator() {
        Ok(o) => o,
        Err(_) => return,
    };
    let gain = match ctx.create_gain() {
        Ok(g) => g,
        Err(_) => return,
    };
    let freq = if accent { 1568.0 } else { 880.0 };
    let _ = osc.frequency().set_value_at_time(freq, start);
    let _ = osc.set_type(OscillatorType::Sine);
    let peak = if accent { 0.35 } else { 0.16 };
    let _ = gain.gain().set_value_at_time(peak, start);
    let _ = gain.gain().exponential_ramp_to_value_at_time(0.001, start + 0.06);
    let _ = osc.connect_with_audio_node(&gain);
    STATE.with(|s| {
        let st = s.borrow();
        if let Some(master) = &st.master {
            let _ = gain.connect_with_audio_node(master);
        } else {
            let _ = gain.connect_with_audio_node(&ctx.destination());
        }
    });
    let _ = osc.start_with_when(start);
    let _ = osc.stop_with_when(start + 0.08);
}

fn paint_beats(current: usize, beats: usize) {
    let Some(window) = web_sys::window() else { return };
    let Some(doc) = window.document() else { return };
    for i in 0..beats {
        if let Some(el) = doc.get_element_by_id(&format!("beat-{}", i)) {
            let cls = if i == current {
                if i == 0 { "beat-dot first active" } else { "beat-dot active" }
            } else if i == 0 {
                "beat-dot first"
            } else {
                "beat-dot"
            };
            let _ = el.set_attribute("class", cls);
        }
    }
}

/// Start (or restart) the metronome, or stop it when `on` is false.
pub fn set_metronome(on: bool, bpm: f64, beats: usize) {
    // stop any existing timer first
    STATE.with(|s| {
        let mut st = s.borrow_mut();
        if let Some(id) = st.metro_id.take() {
            if let Some(window) = web_sys::window() {
                window.clear_interval_with_handle(id);
            }
        }
        st.metro_beat = 0;
    });
    if !on {
        paint_beats(usize::MAX, beats.max(1));
        return;
    }
    let _ = ensure_ctx();
    let beats = beats.max(1);
    let interval_ms = (60_000.0 / bpm.max(20.0)).max(60.0);
    let closure: Closure<dyn FnMut()> = Closure::new(move || {
        let beat = STATE.with(|s| {
            let mut st = s.borrow_mut();
            let b = st.metro_beat;
            st.metro_beat = (b + 1) % beats;
            b
        });
        metro_click(beat == 0);
        paint_beats(beat, beats);
    });
    let Some(window) = web_sys::window() else { return };
    if let Ok(id) = window.set_interval_with_callback_and_timeout_and_arguments_0(
        closure.as_ref().unchecked_ref(),
        interval_ms as i32,
    ) {
        closure.forget();
        STATE.with(|s| s.borrow_mut().metro_id = Some(id));
    }
    paint_beats(0, beats);
}

/* ---------------- song practice playback ---------------- */

fn paint_bar(current: Option<usize>, bar_count: usize) {
    let Some(window) = web_sys::window() else { return };
    let Some(doc) = window.document() else { return };
    for i in 0..bar_count {
        if let Some(el) = doc.get_element_by_id(&format!("bar-{}", i)) {
            let mut tokens: Vec<String> = el
                .get_attribute("class")
                .unwrap_or_default()
                .split_whitespace()
                .filter(|t| *t != "playing")
                .map(|t| t.to_string())
                .collect();
            if current == Some(i) {
                tokens.push("playing".to_string());
            }
            let _ = el.set_attribute("class", &tokens.join(" "));
        }
    }
}

fn scroll_to_bar(bar: usize) {
    if let Some(el) = web_sys::window()
        .and_then(|w| w.document())
        .and_then(|d| d.get_element_by_id(&format!("bar-{}", bar)))
    {
        el.scroll_into_view();
    }
}

fn clear_song_timer(pb: &SongPlayback) {
    if let Some(id) = pb.timer_id {
        if let Some(window) = web_sys::window() {
            window.clear_interval_with_handle(id);
        }
    }
}

fn bar_at(pb: &SongPlayback, elapsed: f32) -> usize {
    let t = (elapsed - pb.schedule.count_in_secs).max(0.0);
    let mut cur = pb.schedule.start_bar;
    for (idx, start) in &pb.schedule.bar_starts {
        if t >= *start {
            cur = *idx;
        }
    }
    cur
}

fn tick_song_playback() {
    let Some(ctx) = ensure_ctx() else { return };
    let now = ctx.current_time();
    enum Act {
        None,
        CountIn(usize, usize),
        Paint(Option<usize>, bool, usize),
        Finish,
    }
    let act = STATE.with(|s| {
        let mut st = s.borrow_mut();
        let Some(pb) = st.song.as_mut() else { return Act::None };
        let elapsed = (now - pb.start_time) as f32;
        if elapsed < 0.0 {
            return Act::None;
        }
        if elapsed >= pb.schedule.total_secs {
            return Act::Finish;
        }
        if elapsed < pb.schedule.count_in_secs {
            let beats = pb.schedule.beats_per_bar.max(1) as usize;
            let beat = if pb.schedule.sec_per_beat > 0.0 {
                ((elapsed / pb.schedule.sec_per_beat).floor() as usize).min(beats - 1)
            } else {
                0
            };
            return Act::CountIn(beat, beats);
        }
        let cur = bar_at(pb, elapsed);
        let changed = pb.current_bar != Some(cur);
        if changed {
            pb.current_bar = Some(cur);
        }
        Act::Paint(Some(cur), changed, pb.schedule.bar_count)
    });
    match act {
        Act::None => {}
        Act::CountIn(beat, beats) => paint_beats(beat, beats),
        Act::Paint(bar, changed, count) => {
            if changed {
                paint_bar(bar, count);
                if let Some(b) = bar {
                    scroll_to_bar(b);
                }
            }
        }
        Act::Finish => {
            let taken = STATE.with(|s| s.borrow_mut().song.take());
            if let Some(pb) = taken {
                clear_song_timer(&pb);
                stop_all_nodes();
                paint_bar(None, pb.schedule.bar_count);
                if pb.loop_all || pb.loop_one {
                    start_schedule_internal(pb.schedule, pb.loop_all, pb.loop_one);
                }
            }
        }
    }
}

fn start_schedule_internal(schedule: SongSchedule, loop_all: bool, loop_one: bool) {
    stop_all_nodes();
    let Some(ctx) = ensure_ctx() else { return };
    let start = ctx.current_time() + 0.08;
    for (t, accent) in &schedule.clicks {
        schedule_click_at(&ctx, start + *t as f64, *accent);
    }
    for ev in &schedule.events {
        schedule_tone(
            &ctx,
            ev.midi,
            start + ev.time as f64,
            ev.dur.max(0.05) as f64,
            ev.velocity,
            OscillatorType::Triangle,
            true,
        );
    }
    let closure: Closure<dyn FnMut()> = Closure::new(tick_song_playback);
    let Some(window) = web_sys::window() else { return };
    if let Ok(id) = window.set_interval_with_callback_and_timeout_and_arguments_0(
        closure.as_ref().unchecked_ref(),
        90,
    ) {
        closure.forget();
        STATE.with(|s| {
            s.borrow_mut().song = Some(SongPlayback {
                schedule,
                loop_all,
                loop_one,
                timer_id: Some(id),
                start_time: start,
                current_bar: None,
            });
        });
    }
}

/// Play a practice schedule (see `model::build_song_schedule`).
pub fn play_song(schedule: SongSchedule, loop_all: bool, loop_one: bool) {
    stop_song();
    start_schedule_internal(schedule, loop_all, loop_one);
}

pub fn stop_song() {
    let taken = STATE.with(|s| s.borrow_mut().song.take());
    if let Some(pb) = taken {
        clear_song_timer(&pb);
        stop_all_nodes();
        paint_bar(None, pb.schedule.bar_count);
    }
}

pub fn is_song_playing() -> bool {
    STATE.with(|s| s.borrow().song.is_some())
}

/// Absolute bar index currently sounding (or about to sound during count-in).
pub fn current_bar() -> Option<usize> {
    let ctx = ensure_ctx()?;
    let now = ctx.current_time();
    STATE.with(|s| {
        let st = s.borrow();
        let pb = st.song.as_ref()?;
        let elapsed = (now - pb.start_time) as f32;
        if elapsed < pb.schedule.count_in_secs {
            Some(pb.schedule.start_bar)
        } else {
            Some(bar_at(pb, elapsed))
        }
    })
}

/// The chord sounding right now during practice playback, and the next one.
#[derive(Debug, Clone)]
pub struct NowChord {
    pub chord: String,
    pub bar: usize,
    pub note_index: usize,
    pub next: Option<(String, usize, usize)>, // (chord, bar, note_index)
    pub counting_in: bool,
    /// Fraction of the current bar already played (0..1).
    pub bar_fraction: f32,
}

pub fn now_chord() -> Option<NowChord> {
    let ctx = ensure_ctx()?;
    let now = ctx.current_time();
    STATE.with(|s| {
        let st = s.borrow();
        let pb = st.song.as_ref()?;
        let elapsed = ((now - pb.start_time) as f32).max(0.0);
        let evs = &pb.schedule.chord_events;
        if evs.is_empty() {
            return None;
        }
        if elapsed < pb.schedule.count_in_secs {
            let (t, chord, bar, note_index) = &evs[0];
            let _ = t;
            return Some(NowChord {
                chord: chord.clone(),
                bar: *bar,
                note_index: *note_index,
                next: evs.get(1).map(|e| (e.1.clone(), e.2, e.3)),
                counting_in: true,
                bar_fraction: 0.0,
            });
        }
        let t = elapsed;
        let mut idx = 0usize;
        for (i, e) in evs.iter().enumerate() {
            if t >= e.0 {
                idx = i;
            }
        }
        let (_, chord, bar, note_index) = &evs[idx];
        // fraction through this bar (from its bar_start up to the next bar/chord span end)
        let bar = *bar;
        let bar_start_abs = pb
            .schedule
            .bar_starts
            .iter()
            .find(|(b, _)| *b == bar)
            .map(|(_, s)| *s + pb.schedule.count_in_secs)
            .unwrap_or(0.0);
        let bar_fraction = if pb.schedule.bar_dur > 0.0 {
            ((elapsed - bar_start_abs) / pb.schedule.bar_dur).clamp(0.0, 1.0)
        } else {
            0.0
        };
        Some(NowChord {
            chord: chord.clone(),
            bar,
            note_index: *note_index,
            next: evs.get(idx + 1).map(|e| (e.1.clone(), e.2, e.3)),
            counting_in: false,
            bar_fraction,
        })
    })
}

/// (count-in aware) playback progress: (absolute bar, fraction 0..1 of the whole schedule).
pub fn playback_progress() -> Option<(usize, f32)> {
    let ctx = ensure_ctx()?;
    let now = ctx.current_time();
    STATE.with(|s| {
        let st = s.borrow();
        let pb = st.song.as_ref()?;
        let elapsed = ((now - pb.start_time) as f32).max(0.0);
        let frac = if pb.schedule.total_secs > 0.0 {
            (elapsed / pb.schedule.total_secs).clamp(0.0, 1.0)
        } else {
            0.0
        };
        let bar = if elapsed < pb.schedule.count_in_secs {
            pb.schedule.start_bar
        } else {
            bar_at(pb, elapsed)
        };
        Some((bar, frac))
    })
}
