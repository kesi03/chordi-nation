//! Pure music-theory / document model. No browser APIs here, so it is unit-testable.

use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

/* ================= notes ================= */

pub const SHARP_NAMES: [&str; 12] = [
    "C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B",
];
pub const FLAT_NAMES: [&str; 12] = [
    "C", "Db", "D", "Eb", "E", "F", "Gb", "G", "Ab", "A", "Bb", "B",
];

pub fn pc_of(midi: u8) -> i32 {
    (midi as i32).rem_euclid(12)
}

pub fn midi_to_name(midi: u8) -> String {
    format!("{}{}", SHARP_NAMES[pc_of(midi) as usize], midi as i32 / 12 - 1)
}

/// Parse e.g. "C#4", "Eb5", "F3" -> midi number. Octave defaults to 4.
pub fn note_name_to_midi(name: &str) -> Option<u8> {
    let s = name.trim();
    let mut chars = s.chars();
    let letter = chars.next()?.to_ascii_uppercase();
    let base = match letter {
        'C' => 0,
        'D' => 2,
        'E' => 4,
        'F' => 5,
        'G' => 7,
        'A' => 9,
        'B' => 11,
        _ => return None,
    };
    let rest: String = chars.collect();
    let (acc, oct_str) = if let Some(r) = rest.strip_prefix('#') {
        (1, r)
    } else if let Some(r) = rest.strip_prefix('b') {
        (-1, r)
    } else {
        (0, rest.as_str())
    };
    let octave: i32 = if oct_str.is_empty() {
        4
    } else {
        oct_str.parse().ok()?
    };
    let midi = (octave + 1) * 12 + base + acc;
    if (0..=127).contains(&midi) {
        Some(midi as u8)
    } else {
        None
    }
}

/// Diatonic staff step for a note name (C4 = 28, E4 = 30, F5 = 38 ...).
pub fn note_name_to_step(name: &str) -> Option<i32> {
    let s = name.trim();
    let letter = s.chars().next()?.to_ascii_uppercase();
    let letter_idx = match letter {
        'C' => 0,
        'D' => 1,
        'E' => 2,
        'F' => 3,
        'G' => 4,
        'A' => 5,
        'B' => 6,
        _ => return None,
    };
    let rest = &s[letter.len_utf8()..];
    let rest = rest.strip_prefix('#').or_else(|| rest.strip_prefix('b')).unwrap_or(rest);
    let octave: i32 = if rest.is_empty() { 4 } else { rest.parse().ok()? };
    Some(octave * 7 + letter_idx)
}

/* ================= instruments ================= */

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Instrument {
    pub id: &'static str,
    pub name: &'static str,
    /// String labels and open-string midi notes, in chord-diagram order (left -> right).
    pub strings: &'static [&'static str],
    pub open_midi: &'static [u8],
    pub tuning_label: &'static str,
    pub tab_max_fret: u8,
}

pub const INSTRUMENTS: &[Instrument] = &[
    Instrument {
        id: "guitar",
        name: "Guitar (6-string)",
        strings: &["E", "A", "D", "G", "B", "e"],
        open_midi: &[40, 45, 50, 55, 59, 64],
        tuning_label: "E A D G B e",
        tab_max_fret: 15,
    },
    Instrument {
        id: "ukulele",
        name: "Ukulele",
        strings: &["G", "C", "E", "A"],
        open_midi: &[67, 60, 64, 69],
        tuning_label: "g\u{2013}C E A (re-entrant)",
        tab_max_fret: 12,
    },
    Instrument {
        id: "mandolin",
        name: "Mandolin",
        strings: &["G", "D", "A", "E"],
        open_midi: &[55, 62, 69, 76],
        tuning_label: "G D A E",
        tab_max_fret: 15,
    },
    Instrument {
        id: "banjo5",
        name: "5-String Banjo",
        strings: &["g", "D", "G", "B", "D"],
        open_midi: &[67, 50, 55, 59, 62],
        tuning_label: "g D G B D (open G)",
        tab_max_fret: 15,
    },
    Instrument {
        id: "bass",
        name: "Bass Guitar",
        strings: &["E", "A", "D", "G"],
        open_midi: &[28, 33, 38, 43],
        tuning_label: "E A D G",
        tab_max_fret: 15,
    },
    Instrument {
        id: "violin",
        name: "Violin",
        strings: &["G", "D", "A", "E"],
        open_midi: &[55, 62, 69, 76],
        tuning_label: "G D A E",
        tab_max_fret: 15,
    },
];

pub fn instrument_by_id(id: &str) -> &'static Instrument {
    INSTRUMENTS.iter().find(|i| i.id == id).unwrap_or(&INSTRUMENTS[0])
}

/* ================= chords ================= */

#[derive(Debug, Clone, PartialEq)]
pub struct ParsedChord {
    pub root_pc: i32,
    /// Canonical display suffix, e.g. "" , "m", "maj7", "7", "m7b5".
    pub suffix: String,
    pub intervals: Vec<i32>,
    pub bass_pc: Option<i32>,
    pub display_name: String,
}

pub fn quality_intervals(suffix: &str) -> Option<(String, Vec<i32>)> {
    let s = suffix
        .trim()
        .replace('\u{394}', "maj")
        .replace('\u{2206}', "maj")
        .replace('\u{00f8}', "m7b5")
        .replace('\u{00b0}', "dim");
    let v = |a: &[i32]| Some(a.to_vec());
    match s.as_str() {
        "" | "maj" | "M" | "major" | "\u{0394}" => v(&[0, 4, 7]).map(|x| ("".to_string(), x)),
        "m" | "min" | "-" | "mi" => Some(("m".into(), vec![0, 3, 7])),
        "7" => Some(("7".into(), vec![0, 4, 7, 10])),
        "maj7" | "M7" | "major7" | "\u{0394}7" => Some(("maj7".into(), vec![0, 4, 7, 11])),
        "m7" | "min7" | "-7" => Some(("m7".into(), vec![0, 3, 7, 10])),
        "m7b5" | "halfdim" | "ø7" | "m7-5" => Some(("m7b5".into(), vec![0, 3, 6, 10])),
        "dim" | "dim7" | "°7" | "o7" => Some(("dim".into(), vec![0, 3, 6, 9])),
        "aug" | "+" | "aug7" => Some((if s == "aug7" { "aug7".into() } else { "aug".into() },
            if s == "aug7" { vec![0, 4, 8, 10] } else { vec![0, 4, 8] })),
        "sus2" | "s2" => Some(("sus2".into(), vec![0, 2, 7])),
        "sus4" | "sus" | "s4" => Some(("sus4".into(), vec![0, 5, 7])),
        "6" | "M6" | "maj6" => Some(("6".into(), vec![0, 4, 7, 9])),
        "m6" | "min6" => Some(("m6".into(), vec![0, 3, 7, 9])),
        "9" => Some(("9".into(), vec![0, 2, 4, 7, 10])),
        "add9" => Some(("add9".into(), vec![0, 2, 4, 7])),
        "5" => Some(("5".into(), vec![0, 7])),
        "mMaj7" | "mmaj7" => Some(("mMaj7".into(), vec![0, 3, 7, 11])),
        _ => None,
    }
}

/// Split "Bb", "C#", "F" prefix -> (pitch class, bytes consumed, was_flat).
fn parse_root_prefix(s: &str) -> Option<(i32, usize, bool)> {
    let first = s.chars().next()?;
    let base = match first.to_ascii_uppercase() {
        'C' => 0,
        'D' => 2,
        'E' => 4,
        'F' => 5,
        'G' => 7,
        'A' => 9,
        'B' => 11,
        _ => return None,
    };
    let mut pc: i32 = base;
    let mut consumed = first.len_utf8();
    let second = s[consumed..].chars().next();
    match second {
        Some('#') => {
            pc += 1;
            consumed += 1;
        }
        Some('b') => {
            pc -= 1;
            consumed += 1;
        }
        _ => {}
    }
    Some((pc.rem_euclid(12), consumed, second == Some('b')))
}

pub fn parse_chord(name: &str) -> Option<ParsedChord> {
    let s = name.trim();
    if s.is_empty() {
        return None;
    }
    // Split slash bass: "C/E", "Am/G"
    let (main, bass_part) = match s.split_once('/') {
        Some((m, b)) => (m.trim(), Some(b.trim())),
        None => (s, None),
    };
    let (root_pc, consumed, _was_flat) = parse_root_prefix(main)?;
    let suffix_raw = &main[consumed..];
    let (suffix, intervals) = quality_intervals(suffix_raw)?;
    let bass_pc = match bass_part {
        Some(b) if !b.is_empty() => {
            let (pc, _, _) = parse_root_prefix(b)?;
            Some(pc)
        }
        _ => None,
    };
    let mut display = format!("{}{}", SHARP_NAMES[root_pc as usize], suffix);
    if let Some(b) = bass_pc {
        display = format!("{}/{}", display, SHARP_NAMES[b as usize]);
    }
    Some(ParsedChord { root_pc, suffix, intervals, bass_pc, display_name: display })
}

pub fn chord_pitch_classes(parsed: &ParsedChord) -> Vec<i32> {
    parsed.intervals.iter().map(|i| (parsed.root_pc + i).rem_euclid(12)).collect()
}

/// Transpose a chord name by semitones, preserving the quality suffix spelling
/// and flat roots when the original used a flat.
pub fn transpose_chord(name: &str, semitones: i32) -> String {
    let s = name.trim();
    if s.is_empty() {
        return s.to_string();
    }
    let (main, bass) = match s.split_once('/') {
        Some((m, b)) => (m.trim(), Some(b.trim())),
        None => (s, None),
    };
    let Some((root_pc, consumed, was_flat)) = parse_root_prefix(main) else {
        return s.to_string();
    };
    let suffix = &main[consumed..];
    let names: &[&str; 12] = if was_flat { &FLAT_NAMES } else { &SHARP_NAMES };
    let new_root = (root_pc + semitones).rem_euclid(12);
    let mut out = format!("{}{}", names[new_root as usize], suffix);
    if let Some(b) = bass {
        if let Some((bpc, _, _)) = parse_root_prefix(b) {
            let nb = (bpc + semitones).rem_euclid(12);
            out = format!("{}/{}", out, names[nb as usize]);
        } else {
            out = format!("{}/{}", out, b);
        }
    }
    out
}

/// Detect a chord name from a set of midi notes (e.g. from a MIDI keyboard).
/// Returns e.g. "Am", "G/B", "C5", or None if no known quality fits.
pub fn detect_chord(midi_notes: &[u8]) -> Option<String> {
    if midi_notes.is_empty() {
        return None;
    }
    let mut sorted: Vec<u8> = midi_notes.to_vec();
    sorted.sort_unstable();
    sorted.dedup();
    let pcs: BTreeSet<i32> = sorted.iter().map(|&m| pc_of(m)).collect();
    let bass_pc = pc_of(sorted[0]);

    if pcs.len() == 1 {
        return Some(SHARP_NAMES[*pcs.iter().next().unwrap() as usize].to_string());
    }
    if pcs.len() == 2 {
        // root + fifth = power chord; anything else is a dyad named from the bass
        let other = *pcs.iter().find(|&&p| p != bass_pc).unwrap();
        if (other - bass_pc).rem_euclid(12) == 7 {
            return Some(format!("{}5", SHARP_NAMES[bass_pc as usize]));
        }
        return None;
    }

    // Candidate qualities in preference order.
    let candidates: [(&str, &[i32]); 14] = [
        ("", &[0, 4, 7]),
        ("m", &[0, 3, 7]),
        ("7", &[0, 4, 7, 10]),
        ("maj7", &[0, 4, 7, 11]),
        ("m7", &[0, 3, 7, 10]),
        ("sus4", &[0, 5, 7]),
        ("sus2", &[0, 2, 7]),
        ("6", &[0, 4, 7, 9]),
        ("m6", &[0, 3, 7, 9]),
        ("dim", &[0, 3, 6, 9]),
        ("aug", &[0, 4, 8]),
        ("m7b5", &[0, 3, 6, 10]),
        ("add9", &[0, 2, 4, 7]),
        ("9", &[0, 2, 4, 7, 10]),
    ];

    let mut best: Option<(i32, usize, String)> = None; // (score, order, name)
    for &root in pcs.iter() {
        let mut rel: Vec<i32> = pcs.iter().map(|p| (p - root).rem_euclid(12)).collect();
        rel.sort_unstable();
        for (order, (suffix, intervals)) in candidates.iter().enumerate() {
            if rel == intervals.to_vec() {
                let mut score: i32 = order as i32;
                if root == bass_pc {
                    score -= 1000;
                }
                let mut name = format!("{}{}", SHARP_NAMES[root as usize], suffix);
                if root != bass_pc {
                    name = format!("{}/{}", name, SHARP_NAMES[bass_pc as usize]);
                }
                let better = match &best {
                    None => true,
                    Some((bs, bo, _)) => score < *bs || (score == *bs && (order as i32) < *bo as i32),
                };
                if better {
                    best = Some((score, order, name));
                }
            }
        }
    }
    best.map(|(_, _, n)| n)
}

/* ================= fingerings ================= */

#[derive(Debug, Clone, PartialEq)]
pub struct Fingering {
    /// One entry per string (diagram order): Some(fret) or None = muted (x).
    pub frets: Vec<Option<i16>>,
}

fn known_shape(inst_id: &str, chord_key: &str) -> Option<Vec<Option<i16>>> {
    // chord_key is canonical: sharp root + canonical suffix, e.g. "Am", "C", "F#m7"
    let table: &[(&str, &str, &[i8])] = &[
        // guitar, strings E A D G B e  (-1 = muted)
        ("guitar", "C", &[-1, 3, 2, 0, 1, 0]),
        ("guitar", "G", &[3, 2, 0, 0, 0, 3]),
        ("guitar", "D", &[-1, -1, 0, 2, 3, 2]),
        ("guitar", "A", &[-1, 0, 2, 2, 2, 0]),
        ("guitar", "E", &[0, 2, 2, 1, 0, 0]),
        ("guitar", "Am", &[-1, 0, 2, 2, 1, 0]),
        ("guitar", "Em", &[0, 2, 2, 0, 0, 0]),
        ("guitar", "Dm", &[-1, -1, 0, 2, 3, 1]),
        ("guitar", "F", &[1, 3, 3, 2, 1, 1]),
        ("guitar", "Bm", &[-1, 2, 4, 4, 3, 2]),
        ("guitar", "Cm", &[-1, 3, 5, 5, 4, 3]),
        ("guitar", "Fm", &[1, 3, 3, 1, 1, 1]),
        ("guitar", "G7", &[3, 2, 0, 0, 0, 1]),
        ("guitar", "C7", &[-1, 3, 2, 3, 1, 0]),
        ("guitar", "D7", &[-1, -1, 0, 2, 1, 2]),
        ("guitar", "A7", &[-1, 0, 2, 0, 2, 0]),
        ("guitar", "E7", &[0, 2, 0, 1, 0, 0]),
        ("guitar", "B7", &[-1, 2, 1, 2, 0, 2]),
        ("guitar", "F7", &[1, 3, 1, 2, 1, 1]),
        ("guitar", "Cmaj7", &[-1, 3, 2, 0, 0, 0]),
        ("guitar", "Gmaj7", &[3, 2, 0, 0, 0, 2]),
        ("guitar", "Am7", &[-1, 0, 2, 0, 1, 0]),
        ("guitar", "Em7", &[0, 2, 0, 0, 0, 0]),
        ("guitar", "Dm7", &[-1, -1, 0, 2, 1, 1]),
        ("guitar", "Dsus4", &[-1, -1, 0, 2, 3, 3]),
        ("guitar", "Asus4", &[-1, 0, 2, 2, 3, 0]),
        ("guitar", "Esus4", &[0, 2, 2, 2, 0, 0]),
        ("guitar", "Csus4", &[-1, 3, 3, 0, 1, 1]),
        ("guitar", "Ddim", &[-1, -1, 0, 1, 3, 1]),
        // ukulele, strings G C E A
        ("ukulele", "C", &[0, 0, 0, 3]),
        ("ukulele", "Am", &[2, 0, 0, 0]),
        ("ukulele", "F", &[2, 0, 1, 0]),
        ("ukulele", "G", &[0, 2, 3, 2]),
        ("ukulele", "Dm", &[2, 2, 1, 0]),
        ("ukulele", "Em", &[0, 4, 3, 2]),
        ("ukulele", "A", &[2, 1, 0, 0]),
        ("ukulele", "E", &[1, 4, 0, 2]),
        ("ukulele", "D", &[2, 2, 2, 0]),
        ("ukulele", "Bm", &[4, 2, 2, 2]),
        ("ukulele", "Cm", &[0, 3, 3, 3]),
        ("ukulele", "G7", &[0, 2, 1, 2]),
        ("ukulele", "C7", &[0, 0, 0, 1]),
        ("ukulele", "F7", &[2, 3, 1, 0]),
        ("ukulele", "Am7", &[0, 0, 0, 0]),
        ("ukulele", "Dm7", &[2, 2, 1, 3]),
        ("ukulele", "A#", &[3, 2, 1, 1]),
        // 5-string banjo, strings g D G B D (open G tuning)
        ("banjo5", "G", &[0, 0, 0, 0, 0]),
        // Mandolin/violin/bass and less-common shapes fall through to the
        // generator, which only ever selects true chord tones.
    ];
    for (inst, chord, frets) in table {
        if *inst == inst_id && *chord == chord_key {
            return Some(frets.iter().map(|&f| if f < 0 { None } else { Some(f as i16) }).collect());
        }
    }
    None
}

/// Find a playable fingering for a chord on an instrument.
/// Uses well-known open shapes where available, otherwise searches for the
/// best-scoring position (root in the bass, small span, few mutes).
pub fn fingering_for(inst: &Instrument, chord_name: &str) -> Option<Fingering> {
    let parsed = parse_chord(chord_name)?;
    let key = format!("{}{}", SHARP_NAMES[parsed.root_pc as usize], parsed.suffix);
    if parsed.bass_pc.is_none() {
        if let Some(frets) = known_shape(inst.id, &key) {
            if frets.len() == inst.open_midi.len() {
                return Some(Fingering { frets });
            }
        }
    }
    let pcs = chord_pitch_classes(&parsed);
    let target_bass = parsed.bass_pc.unwrap_or(parsed.root_pc);
    let n = inst.open_midi.len();

    // Candidate frets per string within the first position window.
    let max_fret: i16 = 7;
    let mut options: Vec<Vec<Option<i16>>> = Vec::with_capacity(n);
    for &open in inst.open_midi.iter() {
        let mut opts = vec![None];
        for f in 0..=max_fret {
            if pcs.contains(&((open as i32 + f as i32).rem_euclid(12))) {
                opts.push(Some(f));
            }
        }
        options.push(opts);
    }

    let min_sounding = if n >= 5 { 3 } else { 2 };
    let mut best: Option<(i32, Vec<Option<i16>>)> = None;
    let mut current: Vec<Option<i16>> = vec![None; n];

    fn search(
        idx: usize,
        options: &[Vec<Option<i16>>],
        current: &mut Vec<Option<i16>>,
        best: &mut Option<(i32, Vec<Option<i16>>)>,
        inst: &Instrument,
        pcs: &[i32],
        root_pc: i32,
        target_bass: i32,
        min_sounding: usize,
    ) {
        if idx == options.len() {
            // score this combination
            let sounding: Vec<(usize, i16)> = current
                .iter()
                .enumerate()
                .filter_map(|(i, f)| f.map(|fret| (i, fret)))
                .collect();
            if sounding.len() < min_sounding {
                return;
            }
            let mut score: i32 = 0;
            let muted = current.len() - sounding.len();
            score += muted as i32 * 14;
            // internal mutes (between first and last sounding string)
            let first = sounding.first().unwrap().0;
            let last = sounding.last().unwrap().0;
            for i in first..=last {
                if current[i].is_none() {
                    score += 30;
                }
            }
            // bass note
            let bass_open = inst.open_midi[first] as i32;
            let bass_pc_actual = (bass_open + sounding[0].1 as i32).rem_euclid(12);
            if bass_pc_actual != target_bass {
                score += 60;
            }
            if bass_pc_actual != root_pc {
                score += 15;
            }
            // chord tones present
            let present: BTreeSet<i32> = sounding
                .iter()
                .map(|&(i, f)| (inst.open_midi[i] as i32 + f as i32).rem_euclid(12))
                .collect();
            for pc in pcs {
                if !present.contains(pc) {
                    score += 22;
                }
            }
            // span of fretted notes (>0)
            let fretted: Vec<i16> = sounding.iter().map(|&(_, f)| f).filter(|&f| f > 0).collect();
            if !fretted.is_empty() {
                let span = fretted.iter().max().unwrap() - fretted.iter().min().unwrap();
                if span > 3 {
                    score += (span - 3) as i32 * 18;
                }
                score += fretted.iter().sum::<i16>() as i32;
            }
            // slight preference for open strings
            let opens = sounding.iter().filter(|&&(_, f)| f == 0).count();
            score -= opens as i32 * 2;
            let better = match best {
                None => true,
                Some((bs, _)) => score < *bs,
            };
            if better {
                *best = Some((score, current.clone()));
            }
            return;
        }
        for opt in &options[idx] {
            current[idx] = *opt;
            search(idx + 1, options, current, best, inst, pcs, root_pc, target_bass, min_sounding);
        }
        current[idx] = None;
    }

    search(
        0,
        &options,
        &mut current,
        &mut best,
        inst,
        &pcs,
        parsed.root_pc,
        target_bass,
        min_sounding,
    );
    best.map(|(_, frets)| Fingering { frets })
}

/// Fingering taking capo into account: returns (fingering, shape_chord_name).
/// With a capo the player forms `shape_chord` and it sounds `chord_name`.
pub fn fingering_with_capo(inst: &Instrument, chord_name: &str, capo: i32) -> Option<(Fingering, String)> {
    if capo <= 0 {
        return fingering_for(inst, chord_name).map(|f| (f, chord_name.to_string()));
    }
    let shape = transpose_chord(chord_name, -capo);
    fingering_for(inst, &shape).map(|f| (f, shape))
}

/// Midi notes actually sounded by a fingering (open string pitch + fret + capo offset
/// for relative/shape frets).
pub fn fingering_midi_notes(inst: &Instrument, frets: &[Option<i16>], capo: i32) -> Vec<u8> {
    frets
        .iter()
        .zip(inst.open_midi.iter())
        .filter_map(|(f, open)| f.map(|fret| (*open as i32 + fret as i32 + capo) as u8))
        .collect()
}

/// Assign a melody note to a string/fret for tablature.
pub fn assign_tab_note(inst: &Instrument, midi: u8) -> Option<(usize, i16)> {
    let mut best: Option<(i32, usize, i16)> = None;
    for (idx, &open) in inst.open_midi.iter().enumerate() {
        let fret = midi as i32 - open as i32;
        if fret < 0 || fret > inst.tab_max_fret as i32 {
            continue;
        }
        let mut score = fret * 2;
        if fret > 7 {
            score += (fret - 7) * 12;
        }
        if fret == 0 {
            score -= 1; // prefer open strings slightly
        }
        // mild preference for middle strings
        let mid = (inst.open_midi.len() as i32 - 1) as f32 / 2.0;
        score += (((idx as i32) as f32 - mid).abs() * 0.6) as i32;
        if best.as_ref().map_or(true, |(bs, _, _)| score < *bs) {
            best = Some((score, idx, fret as i16));
        }
    }
    best.map(|(_, idx, fret)| (idx, fret))
}

/* ================= melody ================= */

#[derive(Debug, Clone, PartialEq)]
pub struct MelodyNote {
    /// None = rest.
    pub midi: Option<u8>,
    /// Display name as written, e.g. "F#4" ("" for rests).
    pub name: String,
    pub beats: f32,
}

pub fn duration_beats(suffix: &str) -> f32 {
    let s = suffix.trim();
    let dotted = s.ends_with('.');
    let core = s.trim_end_matches('.');
    let mut b = match core {
        "" | "q" | "quarter" | "4" => 1.0,
        "e" | "eighth" | "8" => 0.5,
        "h" | "half" | "2" => 2.0,
        "w" | "whole" | "1" => 4.0,
        "s" | "16th" | "16" => 0.25,
        "32" => 0.125,
        _ => 1.0,
    };
    if dotted {
        b *= 1.5;
    }
    b
}

/// Parse melody text: whitespace separated tokens "A4", "C#5:eighth", "G4:q.", "R:q".
pub fn parse_melody(text: &str) -> Vec<MelodyNote> {
    let mut out = Vec::new();
    for token in text.split(|c: char| c.is_whitespace() || c == ',') {
        if token.is_empty() {
            continue;
        }
        let (name, dur) = match token.split_once(':') {
            Some((n, d)) => (n, d),
            None => (token, ""),
        };
        let beats = duration_beats(dur);
        if name.eq_ignore_ascii_case("r") || name == "-" || name == "rest" {
            out.push(MelodyNote { midi: None, name: String::new(), beats });
        } else if let Some(midi) = note_name_to_midi(name) {
            // normalise the spelling to upper-case letter
            let mut canon = name.to_string();
            if let Some(c) = canon.chars().next() {
                canon.replace_range(0..c.len_utf8(), &c.to_uppercase().to_string());
            }
            out.push(MelodyNote { midi: Some(midi), name: canon, beats });
        }
        // unparseable tokens are skipped silently (editor shows raw text anyway)
    }
    out
}

pub fn transpose_melody(text: &str, semitones: i32) -> String {
    parse_melody(text)
        .iter()
        .map(|n| match n.midi {
            Some(m) => {
                let nm = midi_to_name(((m as i32 + semitones).rem_euclid(128) as u8).min(127));
                if (n.beats - 1.0).abs() < 0.001 {
                    nm
                } else {
                    format!("{}:{}", nm, n.beats)
                }
            }
            None => "R".to_string(),
        })
        .collect::<Vec<_>>()
        .join(" ")
}

/* ================= documents ================= */

/// A chord anchored to a specific melody note inside a bar.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct ChordPlacement {
    pub chord: String,
    /// 0-based index over the bar's *pitched* melody notes (rests don't count).
    pub note_index: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Bar {
    #[serde(default)]
    pub chord: String,
    #[serde(default)]
    pub lyrics: String,
    #[serde(default)]
    pub melody: String,
    /// Extra chord changes inside the bar (the bar chord itself sounds from note 0).
    #[serde(default)]
    pub chord_changes: Vec<ChordPlacement>,
}

impl Bar {
    pub fn new(chord: &str, lyrics: &str, melody: &str) -> Self {
        Self { chord: chord.into(), lyrics: lyrics.into(), melody: melody.into(), chord_changes: Vec::new() }
    }
    pub fn notes(&self) -> Vec<MelodyNote> {
        parse_melody(&self.melody)
    }
    pub fn pitched_count(&self) -> usize {
        self.notes().iter().filter(|n| n.midi.is_some()).count()
    }
    /// All chords that sound in this bar, in order: the bar chord at note 0 plus
    /// any placed chord changes. A placement on note 0 overrides the bar chord.
    pub fn effective_placements(&self) -> Vec<ChordPlacement> {
        let mut out: Vec<ChordPlacement> = Vec::new();
        let push = |out: &mut Vec<ChordPlacement>, p: ChordPlacement| {
            if p.chord.trim().is_empty() {
                return;
            }
            if let Some(existing) = out.iter_mut().find(|x| x.note_index == p.note_index) {
                *existing = p;
            } else {
                out.push(p);
            }
        };
        if !self.chord.trim().is_empty() {
            push(&mut out, ChordPlacement { chord: self.chord.clone(), note_index: 0 });
        }
        for p in &self.chord_changes {
            push(&mut out, p.clone());
        }
        out.sort_by_key(|p| p.note_index);
        out
    }
    /// Quarter-note offset (from bar start) at which the k-th pitched note sounds.
    pub fn pitched_note_offset(&self, pitched_index: usize) -> Option<f32> {
        let mut pitched_seen = 0usize;
        let mut cum: f32 = 0.0;
        for note in self.notes() {
            if note.midi.is_some() {
                if pitched_seen == pitched_index {
                    return Some(cum);
                }
                pitched_seen += 1;
            }
            cum += note.beats;
        }
        None
    }
    /// The chord sounding at a given pitched-note position (last placement at or before it).
    pub fn chord_at_note(&self, pitched_index: usize) -> Option<ChordPlacement> {
        self.effective_placements()
            .into_iter()
            .filter(|p| p.note_index <= pitched_index)
            .last()
            .or_else(|| self.effective_placements().into_iter().next())
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Song {
    pub title: String,
    #[serde(default)]
    pub artist: String,
    #[serde(default = "default_key")]
    pub key: String,
    #[serde(default = "default_bpm")]
    pub bpm: u32,
    #[serde(default = "default_num")]
    pub time_sig_num: u32,
    #[serde(default = "default_den")]
    pub time_sig_den: u32,
    #[serde(default)]
    pub capo: u32,
    #[serde(default)]
    pub bars: Vec<Bar>,
}

fn default_key() -> String {
    "C".into()
}
fn default_bpm() -> u32 {
    100
}
fn default_num() -> u32 {
    4
}
fn default_den() -> u32 {
    4
}

impl Song {
    pub fn new(title: &str) -> Self {
        Self {
            title: title.into(),
            artist: String::new(),
            key: "C".into(),
            bpm: 100,
            time_sig_num: 4,
            time_sig_den: 4,
            capo: 0,
            bars: Vec::new(),
        }
    }

    /// Unique chord names used in the song, in order of first appearance.
    pub fn used_chords(&self) -> Vec<String> {
        let mut out: Vec<String> = Vec::new();
        for bar in &self.bars {
            for p in bar.effective_placements() {
                let c = p.chord.trim();
                if !c.is_empty() && !out.iter().any(|x| x == c) {
                    out.push(c.to_string());
                }
            }
        }
        out
    }

    /// Every chord placement in the song: (bar index, placement), in playing order.
    pub fn all_placements(&self) -> Vec<(usize, ChordPlacement)> {
        let mut out = Vec::new();
        for (i, bar) in self.bars.iter().enumerate() {
            for p in bar.effective_placements() {
                out.push((i, p));
            }
        }
        out
    }

    pub fn transpose(&mut self, semitones: i32) {
        if !self.key.trim().is_empty() {
            self.key = transpose_chord(&self.key, semitones);
        }
        for bar in &mut self.bars {
            if !bar.chord.trim().is_empty() {
                bar.chord = transpose_chord(&bar.chord, semitones);
            }
            if !bar.melody.trim().is_empty() {
                bar.melody = transpose_melody(&bar.melody, semitones);
            }
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Songbook {
    pub title: String,
    #[serde(default)]
    pub songs: Vec<Song>,
}

impl Songbook {
    pub fn new(title: &str) -> Self {
        Self { title: title.into(), songs: Vec::new() }
    }
}

/// A starter progression (I-vi-IV-V or i-VI-III-VII) in the given key.
pub fn template_song(title: &str, key: &str) -> Song {
    let mut song = Song::new(title);
    song.key = if key.trim().is_empty() { "C".into() } else { key.trim().to_string() };
    let root_name = {
        let resolved = parse_chord(&song.key)
            .or_else(|| parse_chord(&format!("{}{}", song.key, "")))
            .map(|p| p.root_pc)
            .unwrap_or(0);
        SHARP_NAMES[resolved as usize].to_string()
    };
    let root_pc = parse_root_prefix(&song.key).map(|(pc, _, _)| pc).unwrap_or(0);
    let _ = root_name;
    let is_minor = song.key.ends_with('m') && !song.key.ends_with("maj");
    let chords: Vec<String> = if is_minor {
        vec![
            format!("{}m", SHARP_NAMES[root_pc as usize]),
            transpose_chord("C", root_pc - 4 + 12), // VI below tonic-up
            transpose_chord("C", root_pc + 3),
            transpose_chord("C", root_pc + 10),
        ]
    } else {
        vec![
            SHARP_NAMES[root_pc as usize].to_string(),
            transpose_chord("Am", root_pc - 9),
            transpose_chord("F", root_pc - 5),
            transpose_chord("G", root_pc - 7),
        ]
    };
    let beats = song.time_sig_num.max(1);
    for ch in &chords {
        let root_note = format!(
            "{}4",
            SHARP_NAMES[root_pc as usize]
        );
        let melody = vec![root_note; beats as usize].join(" ");
        song.bars.push(Bar::new(ch, "", &melody));
    }
    song
}

pub fn demo_books() -> Vec<Songbook> {
    let mut morning = Song::new("Morning Light");
    morning.artist = "The Chordi-Nation Band".to_string();
    morning.key = "G".into();
    morning.bpm = 96;
    morning.bars = vec![
        Bar::new("G", "Morning light is breaking", "G4 B4 D5 B4"),
        Bar::new("Em", "shadows fade and night is gone", "E4 G4 B4 G4"),
        Bar::new("C", "Birds are singing soft and low", "C5 B4 A4 G4"),
        Bar::new("D", "as the river starts to flow", "D5 A4 F#4 A4"),
        Bar::new("G", "We will walk the winding lane", "G4 B4 D5 B4"),
        Bar::new("Am", "singing in the warm spring rain", "A4 C5 E5 C5"),
        Bar::new("C", "Every heart is full of song", "E5 D5 C5 B4"),
        Bar::new("D", "all the whole day long", "D5 B4 A4 G4"),
    ];

    let mut waltz = Song::new("Rainy Day Waltz");
    waltz.artist = "Original demo".to_string();
    waltz.key = "C".into();
    waltz.bpm = 132;
    waltz.time_sig_num = 3;
    waltz.bars = vec![
        Bar::new("C", "Puddles on the avenue,", "E4 G4 C5"),
        Bar::new("Am", "soft grey skies and tea for two", "A4 C5 E5"),
        Bar::new("F", "Rain against the window pane,", "F4 A4 C5"),
        Bar::new("G7", "counting drops like a refrain", "G4 B4 D5"),
        Bar::new("C", "Dancing shoes will splash and spring", "E4 G4 C5"),
        Bar::new("Am", "while the church bells softly ring", "E5 C5 A4"),
        Bar::new("Dm", "Home again by candlelight,", "D5 F5 A5"),
        Bar::new("G", "warm and dry for the night", "G4 B4 D5"),
    ];

    vec![Songbook { title: "Folk Favorites".into(), songs: vec![morning, waltz] }]
}

/* ================= practice playback scheduling ================= */

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PlayMode {
    Both,
    ChordsOnly,
    MelodyOnly,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SongEvent {
    /// Seconds from playback start (count-in included).
    pub time: f32,
    pub midi: u8,
    pub dur: f32,
    pub velocity: f32,
    pub is_melody: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SongSchedule {
    pub events: Vec<SongEvent>,
    /// (time secs, accent) metronome clicks for the count-in bar.
    pub clicks: Vec<(f32, bool)>,
    /// (time secs, chord name, bar index, pitched-note index) — when each chord
    /// starts sounding, for the follow-along chord view. Recorded in every mode.
    pub chord_events: Vec<(f32, String, usize, usize)>,
    /// (absolute bar index, start secs excluding count-in) for follow-along highlight.
    pub bar_starts: Vec<(usize, f32)>,
    pub bar_count: usize,
    pub bar_dur: f32,
    pub sec_per_beat: f32,
    pub beats_per_bar: u32,
    pub count_in_secs: f32,
    pub total_secs: f32,
    pub start_bar: usize,
}

/// Build a playable schedule for practising a song: chord strums on each bar
/// (plus a softer repeat mid-bar) and the bar melodies, at a scaled tempo,
/// optionally preceded by one bar of count-in clicks.
pub fn build_song_schedule(
    song: &Song,
    instrument_id: &str,
    capo: i32,
    mode: PlayMode,
    tempo_scale: f32,
    count_in: bool,
    start_bar: usize,
    only_selected: bool,
) -> SongSchedule {
    let inst = instrument_by_id(instrument_id);
    let effective_bpm = ((song.bpm as f32) * tempo_scale.max(0.05)).max(10.0);
    let sec_per_quarter = 60.0 / effective_bpm;
    let num = song.time_sig_num.max(1);
    let den = song.time_sig_den.max(1) as f32;
    // Bar length in quarter-note beats (6/8 = 3 quarters, 2/2 = 4 quarters...).
    let bar_dur = num as f32 * sec_per_quarter * (4.0 / den);
    let sec_per_beat = bar_dur / num as f32;
    let count_in_secs = if count_in { bar_dur } else { 0.0 };

    let mut clicks = Vec::new();
    if count_in {
        for i in 0..num {
            clicks.push((i as f32 * sec_per_beat, i == 0));
        }
    }

    let bar_count = song.bars.len();
    let start = start_bar.min(bar_count.saturating_sub(1));
    let end = if only_selected || bar_count == 0 {
        start
    } else {
        bar_count - 1
    };

    let mut events = Vec::new();
    let mut chord_events: Vec<(f32, String, usize, usize)> = Vec::new();
    let mut bar_starts = Vec::new();
    if bar_count > 0 {
        for idx in start..=end {
            let bar = &song.bars[idx];
            let rel = (idx - start) as f32 * bar_dur;
            bar_starts.push((idx, rel));
            let base = count_in_secs + rel;

            // Chords sounding in this bar, each anchored to its note.
            let placements = bar.effective_placements();
            let bar_quarters = bar_dur / sec_per_quarter;
            for (pi, p) in placements.iter().enumerate() {
                let Some(off_q) = bar.pitched_note_offset(p.note_index) else { continue };
                let t = base + off_q * sec_per_quarter;
                let mut notes: Vec<u8> = Vec::new();
                if let Some((f, _shape)) = fingering_with_capo(inst, &p.chord, capo) {
                    notes = fingering_midi_notes(inst, &f.frets, capo);
                }
                if notes.is_empty() {
                    if let Some(parsed) = parse_chord(&p.chord) {
                        for iv in &parsed.intervals {
                            notes.push((48 + parsed.root_pc + iv) as u8);
                        }
                    }
                }
                if notes.is_empty() {
                    continue;
                }
                chord_events.push((t, p.chord.clone(), idx, p.note_index));
                if mode == PlayMode::MelodyOnly {
                    continue;
                }
                let next_off = placements
                    .get(pi + 1)
                    .and_then(|np| bar.pitched_note_offset(np.note_index))
                    .unwrap_or(bar_quarters);
                let span_secs = ((next_off - off_q) * sec_per_quarter).max(0.1);
                let chord_dur = (span_secs * 0.9).min(1.8).max(0.12);
                for (i, m) in notes.iter().enumerate() {
                    events.push(SongEvent {
                        time: t + i as f32 * 0.045,
                        midi: *m,
                        dur: chord_dur,
                        velocity: 0.30,
                        is_melody: false,
                    });
                }
                // Single-chord bars get a softer repeat halfway through as before.
                if placements.len() == 1 && p.note_index == 0 && bar_dur > 0.8 {
                    for (i, m) in notes.iter().enumerate() {
                        events.push(SongEvent {
                            time: base + bar_dur / 2.0 + i as f32 * 0.045,
                            midi: *m,
                            dur: chord_dur,
                            velocity: 0.18,
                            is_melody: false,
                        });
                    }
                }
            }

            if mode != PlayMode::ChordsOnly {
                let mut cum: f32 = 0.0;
                for note in bar.notes() {
                    if let Some(midi) = note.midi {
                        events.push(SongEvent {
                            time: base + cum * sec_per_quarter,
                            midi,
                            dur: (note.beats * sec_per_quarter * 0.95).max(0.06),
                            velocity: 0.38,
                            is_melody: true,
                        });
                    }
                    cum += note.beats;
                }
            }
        }
    }
    events.sort_by(|a, b| a.time.partial_cmp(&b.time).unwrap_or(std::cmp::Ordering::Equal));

    let played_bars = if bar_count == 0 { 0 } else { end + 1 - start } as f32;
    SongSchedule {
        events,
        clicks,
        chord_events,
        bar_starts,
        bar_count,
        bar_dur,
        sec_per_beat,
        beats_per_bar: num,
        count_in_secs,
        total_secs: count_in_secs + played_bars * bar_dur,
        start_bar: start,
    }
}

/* ================= MIDI file parsing ================= */

#[derive(Debug, Clone, PartialEq)]
pub struct MidiNoteEvent {
    pub start_tick: u64,
    pub midi: u8,
    pub dur_tick: u64,
    pub channel: u8,
    pub velocity: u8,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ParsedMidi {
    pub format: u16,
    pub division: u16,
    pub notes: Vec<MidiNoteEvent>,
    /// (tick, microseconds per quarter note), sorted by tick.
    pub tempos: Vec<(u64, u32)>,
    pub end_tick: u64,
    pub duration_secs: f32,
}

impl ParsedMidi {
    pub fn tick_to_secs(&self, tick: u64) -> f32 {
        if self.division & 0x8000 != 0 {
            // SMPTE: high byte = negative frames/sec, low byte = ticks per frame
            let fps = (256u32).wrapping_sub((self.division >> 8) as u32) as f32;
            let tpf = (self.division & 0xFF) as f32;
            let denom = (fps * tpf).max(1.0);
            return tick as f32 / denom;
        }
        let mut secs: f32 = 0.0;
        let mut last_tick: u64 = 0;
        let mut uspq: f32 = 500_000.0;
        let ppq = (self.division & 0x7FFF).max(1) as f32;
        for (t, tempo) in &self.tempos {
            if *t >= tick {
                break;
            }
            secs += (*t - last_tick) as f32 * (uspq / 1_000_000.0) / ppq;
            last_tick = *t;
            uspq = *tempo as f32;
        }
        secs += (tick - last_tick) as f32 * (uspq / 1_000_000.0) / ppq;
        secs
    }

    /// Uniform tempo scale so the file plays at `target_bpm` quarters per minute
    /// relative to its first tempo marking (500000 µs/qn = 120 bpm if none).
    pub fn tempo_scale_for_bpm(&self, target_bpm: f32) -> f32 {
        if target_bpm <= 0.0 {
            return 1.0;
        }
        let first_us = self.tempos.first().map(|(_, u)| *u as f32).unwrap_or(500_000.0);
        let source_bpm = 60_000_000.0 / first_us.max(1.0);
        source_bpm / target_bpm
    }
}

struct Cursor<'a> {
    data: &'a [u8],
    pos: usize,
}

impl<'a> Cursor<'a> {
    fn u8(&mut self) -> Option<u8> {
        let v = *self.data.get(self.pos)?;
        self.pos += 1;
        Some(v)
    }
    fn u16(&mut self) -> Option<u16> {
        let hi = self.u8()? as u16;
        let lo = self.u8()? as u16;
        Some((hi << 8) | lo)
    }
    fn u32(&mut self) -> Option<u32> {
        let mut v: u32 = 0;
        for _ in 0..4 {
            v = (v << 8) | self.u8()? as u32;
        }
        Some(v)
    }
    fn bytes(&mut self, n: usize) -> Option<&'a [u8]> {
        let end = self.pos.checked_add(n)?;
        let slice = self.data.get(self.pos..end)?;
        self.pos = end;
        Some(slice)
    }
    fn vlq(&mut self) -> Option<u32> {
        let mut v: u32 = 0;
        for _ in 0..4 {
            let b = self.u8()?;
            v = (v << 7) | (b & 0x7F) as u32;
            if b & 0x80 == 0 {
                return Some(v);
            }
        }
        Some(v)
    }
    fn remaining(&self) -> usize {
        self.data.len().saturating_sub(self.pos)
    }
}

/// Parse a Standard MIDI File. Supports formats 0 and 1, running status,
/// tempo meta events, and note on/off pairing.
pub fn parse_midi_file(data: &[u8]) -> Result<ParsedMidi, String> {
    let mut cur = Cursor { data, pos: 0 };
    let magic = cur.bytes(4).ok_or("file too short")?;
    if magic != b"MThd" {
        return Err("not a MIDI file (missing MThd header)".into());
    }
    let header_len = cur.u32().ok_or("truncated header")? as usize;
    let format = cur.u16().ok_or("truncated header")?;
    let ntrk = cur.u16().ok_or("truncated header")?;
    let division = cur.u16().ok_or("truncated header")?;
    if header_len > 6 {
        cur.bytes(header_len - 6).ok_or("truncated header")?;
    }

    let mut notes: Vec<MidiNoteEvent> = Vec::new();
    let mut tempos: Vec<(u64, u32)> = Vec::new();
    let mut end_tick: u64 = 0;
    let mut open: Vec<(u8, u8, u64, u8)> = Vec::new(); // (channel, key, start, velocity)

    for _ in 0..ntrk {
        if cur.remaining() < 8 {
            break;
        }
        let tmagic = cur.bytes(4).unwrap_or(&[]);
        if tmagic != b"MTrk" {
            // resync: skip unknown chunk
            let len = cur.u32().ok_or("bad track chunk")? as usize;
            cur.bytes(len).ok_or("truncated chunk")?;
            continue;
        }
        let track_len = cur.u32().ok_or("bad track length")? as usize;
        let track_end = (cur.pos + track_len).min(data.len());
        let mut tick: u64 = 0;
        let mut running: u8 = 0;
        while cur.pos < track_end {
            let Some(delta) = cur.vlq() else { break };
            tick += delta as u64;
            end_tick = end_tick.max(tick);
            let Some(first) = cur.u8() else { break };
            let (status, first_data) = if first & 0x80 != 0 {
                running = first;
                (first, None)
            } else {
                if running == 0 {
                    break;
                }
                (running, Some(first))
            };
            match status {
                0xFF => {
                    // meta event
                    running = 0;
                    let Some(_meta_type) = cur.u8() else { break };
                    let meta_type = _meta_type;
                    let Some(len) = cur.vlq() else { break };
                    let payload_start = cur.pos;
                    if meta_type == 0x51 && len == 3 {
                        if let Some(p) = cur.bytes(3) {
                            let us = ((p[0] as u32) << 16) | ((p[1] as u32) << 8) | p[2] as u32;
                            tempos.push((tick, us));
                        }
                    } else {
                        cur.bytes(len as usize).ok_or("truncated meta event")?;
                    }
                    let _ = payload_start;
                }
                0xF0 | 0xF7 => {
                    running = 0;
                    let Some(len) = cur.vlq() else { break };
                    if cur.bytes(len as usize).is_none() {
                        break;
                    }
                }
                0x80..=0xEF => {
                    let hi = status & 0xF0;
                    let channel = status & 0x0F;
                    let need = if hi == 0xC0 || hi == 0xD0 { 1 } else { 2 };
                    let mut d: Vec<u8> = Vec::with_capacity(2);
                    if let Some(fd) = first_data {
                        d.push(fd & 0x7F);
                    }
                    while d.len() < need {
                        match cur.u8() {
                            Some(b) => d.push(b & 0x7F),
                            None => break,
                        }
                    }
                    if d.len() < need {
                        break;
                    }
                    match hi {
                        0x90 if d[1] > 0 => {
                            open.push((channel, d[0], tick, d[1]));
                        }
                        0x80 | 0x90 => {
                            if let Some(pos) = open.iter().position(|&(c, k, _, _)| c == channel && k == d[0]) {
                                let (_, _, start, vel) = open.remove(pos);
                                let dur = tick.saturating_sub(start).max(1);
                                notes.push(MidiNoteEvent {
                                    start_tick: start,
                                    midi: d[0],
                                    dur_tick: dur,
                                    channel,
                                    velocity: vel,
                                });
                                end_tick = end_tick.max(tick);
                            }
                        }
                        _ => {}
                    }
                }
                _ => break,
            }
        }
        cur.pos = track_end;
    }
    // close any hanging notes at the end
    for (channel, key, start, vel) in open {
        let dur = end_tick.saturating_sub(start).max(1);
        notes.push(MidiNoteEvent { start_tick: start, midi: key, dur_tick: dur, channel, velocity: vel });
    }
    notes.sort_by_key(|n| n.start_tick);
    tempos.sort();
    tempos.dedup();

    let mut parsed = ParsedMidi {
        format,
        division,
        notes,
        tempos,
        end_tick,
        duration_secs: 0.0,
    };
    parsed.duration_secs = parsed.tick_to_secs(end_tick);
    Ok(parsed)
}

/* ================= tests ================= */

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chord_parsing() {
        let c = parse_chord("Am").unwrap();
        assert_eq!(c.root_pc, 9);
        assert_eq!(c.suffix, "m");
        assert_eq!(parse_chord("Bb7").unwrap().root_pc, 10);
        assert_eq!(parse_chord("F#m7b5").unwrap().suffix, "m7b5");
        assert_eq!(parse_chord("C/E").unwrap().bass_pc, Some(4));
        assert!(parse_chord("").is_none());
        assert!(parse_chord("H7").is_none());
    }

    #[test]
    fn chord_transpose() {
        assert_eq!(transpose_chord("Bb", 2), "C");
        assert_eq!(transpose_chord("Am", 3), "Cm");
        assert_eq!(transpose_chord("C/E", -2), "A#/D");
        assert_eq!(transpose_chord("G7", 2), "A7");
    }

    #[test]
    fn detect_basic_chords() {
        assert_eq!(detect_chord(&[60, 64, 67]).as_deref(), Some("C"));
        assert_eq!(detect_chord(&[57, 60, 64]).as_deref(), Some("Am"));
        assert_eq!(detect_chord(&[55, 59, 62, 65]).as_deref(), Some("G7"));
        // first inversion C/E: bass E
        assert_eq!(detect_chord(&[52, 55, 60]).as_deref(), Some("C/E"));
        assert_eq!(detect_chord(&[60]).as_deref(), Some("C"));
        assert_eq!(detect_chord(&[48, 55]).as_deref(), Some("C5"));
        assert!(detect_chord(&[]).is_none());
    }

    #[test]
    fn guitar_open_shapes() {
        let g = instrument_by_id("guitar");
        let c = fingering_for(g, "C").unwrap();
        assert_eq!(c.frets, vec![None, Some(3), Some(2), Some(0), Some(1), Some(0)]);
        let am = fingering_for(g, "Am").unwrap();
        assert_eq!(am.frets, vec![None, Some(0), Some(2), Some(2), Some(1), Some(0)]);
        let uke = instrument_by_id("ukulele");
        let f = fingering_for(uke, "F").unwrap();
        assert_eq!(f.frets, vec![Some(2), Some(0), Some(1), Some(0)]);
    }

    #[test]
    fn generated_fingering_covers_chord_tones() {
        let g = instrument_by_id("guitar");
        let f = fingering_for(g, "D#m7").unwrap();
        let pcs = chord_pitch_classes(&parse_chord("D#m7").unwrap());
        let sounding: Vec<i32> = f
            .frets
            .iter()
            .zip(g.open_midi.iter())
            .filter_map(|(fr, open)| fr.map(|x| (*open as i32 + x as i32).rem_euclid(12)))
            .collect();
        assert!(sounding.len() >= 3);
        for pc in sounding {
            assert!(pcs.contains(&pc), "pitch class {} not in chord", pc);
        }
    }

    #[test]
    fn all_fingerings_use_only_chord_tones() {
        let chords = [
            "C", "G", "D", "A", "E", "Am", "Em", "Dm", "F", "Bm", "G7", "C7", "Am7", "Cmaj7",
            "Dsus4", "Fmaj7", "D#m7", "C/E", "Gsus4", "Bdim",
        ];
        for inst in INSTRUMENTS {
            for chord in chords {
                let Some(f) = fingering_for(inst, chord) else { continue };
                let pcs = chord_pitch_classes(&parse_chord(chord).unwrap());
                for (fr, open) in f.frets.iter().zip(inst.open_midi.iter()) {
                    if let Some(fret) = fr {
                        let pc = (*open as i32 + *fret as i32).rem_euclid(12);
                        assert!(
                            pcs.contains(&pc),
                            "{} on {} plays non-chord pitch class {}",
                            chord, inst.id, pc
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn melody_parsing() {
        let notes = parse_melody("A4 C#5:eighth Eb4:q. R:4 G3:half");
        assert_eq!(notes.len(), 5);
        assert_eq!(notes[0].midi, Some(69));
        assert_eq!(notes[1].midi, Some(73));
        assert_eq!(notes[1].beats, 0.5);
        assert_eq!(notes[2].midi, Some(63));
        assert_eq!(notes[2].beats, 1.5);
        assert_eq!(notes[3].midi, None);
    }

    #[test]
    fn tab_assignment() {
        let g = instrument_by_id("guitar");
        // E4 = open top string (index 5 in diagram order)
        assert_eq!(assign_tab_note(g, 64), Some((5, 0)));
        // dir 40 = low E open
        assert_eq!(assign_tab_note(g, 40), Some((0, 0)));
    }

    #[test]
    fn transpose_song() {
        let mut s = demo_books()[0].songs[0].clone();
        s.transpose(2);
        assert_eq!(s.key, "A");
        assert_eq!(s.bars[0].chord, "A");
        assert_eq!(s.bars[2].chord, "D");
    }

    fn minimal_midi() -> Vec<u8> {
        let mut v = Vec::new();
        v.extend_from_slice(b"MThd");
        v.extend_from_slice(&6u32.to_be_bytes());
        v.extend_from_slice(&0u16.to_be_bytes()); // format 0
        v.extend_from_slice(&1u16.to_be_bytes()); // 1 track
        v.extend_from_slice(&480u16.to_be_bytes()); // division
        v.extend_from_slice(b"MTrk");
        let mut track: Vec<u8> = Vec::new();
        // delta 0, meta tempo 500000
        track.push(0x00);
        track.push(0xFF);
        track.push(0x51);
        track.push(0x03);
        track.extend_from_slice(&500_000u32.to_be_bytes()[1..]);
        // delta 0, note on C4 vel 100
        track.push(0x00);
        track.push(0x90);
        track.push(60);
        track.push(100);
        // delta 480 (VLQ 0x83 0x60), note on E4 (running status)
        track.push(0x83);
        track.push(0x60);
        track.push(64);
        track.push(100);
        // delta 480, note off C4 (running status, vel 0)
        track.push(0x83);
        track.push(0x60);
        track.push(60);
        track.push(0);
        // delta 480, note off E4
        track.push(0x83);
        track.push(0x60);
        track.push(64);
        track.push(0);
        // end of track
        track.push(0x00);
        track.push(0xFF);
        track.push(0x2F);
        track.push(0x00);
        v.extend_from_slice(&(track.len() as u32).to_be_bytes());
        v.extend_from_slice(&track);
        v
    }

    #[test]
    fn midi_file_parsing() {
        let parsed = parse_midi_file(&minimal_midi()).unwrap();
        assert_eq!(parsed.notes.len(), 2);
        assert_eq!(parsed.notes[0].midi, 60);
        assert_eq!(parsed.notes[0].dur_tick, 960);
        assert_eq!(parsed.notes[1].midi, 64);
        assert_eq!(parsed.notes[1].start_tick, 480);
        assert_eq!(parsed.tempos, vec![(0, 500_000)]);
        // 480 ticks @ 500000us/qn, 480 ppq = 0.5s per quarter
        assert!((parsed.tick_to_secs(480) - 0.5).abs() < 0.001);
        assert!((parsed.duration_secs - 1.5).abs() < 0.001);
        assert!(parse_midi_file(b"hello world").is_err());
    }

    #[test]
    fn practice_schedule_timing() {
        let song = demo_books()[0].songs[0].clone(); // Morning Light, G, 96bpm 4/4
        let spq = 60.0 / 96.0;
        let bar_dur = 4.0 * spq;
        let sched = build_song_schedule(&song, "guitar", 0, PlayMode::Both, 1.0, true, 0, false);
        assert_eq!(sched.bar_count, 8);
        assert!((sched.bar_dur - bar_dur).abs() < 0.001);
        assert!((sched.count_in_secs - bar_dur).abs() < 0.001);
        assert!((sched.total_secs - bar_dur * 9.0).abs() < 0.001); // count-in + 8 bars
        assert_eq!(sched.clicks.len(), 4);
        assert_eq!(sched.bar_starts[0], (0, 0.0));
        assert!((sched.bar_starts[1].1 - bar_dur).abs() < 0.001);
        // first melody note (G4) lands right after the count-in
        let first_melody = sched.events.iter().find(|e| e.is_melody).unwrap();
        assert_eq!(first_melody.midi, 67); // G4
        assert!((first_melody.time - bar_dur).abs() < 0.001);
        // second melody note one quarter later
        let second_melody = sched.events.iter().filter(|e| e.is_melody).nth(1).unwrap();
        assert!((second_melody.time - (bar_dur + spq)).abs() < 0.001);

        // half-speed practice doubles durations
        let slow = build_song_schedule(&song, "guitar", 0, PlayMode::Both, 0.5, false, 0, false);
        assert!((slow.bar_dur - bar_dur * 2.0).abs() < 0.001);
        assert_eq!(slow.clicks.len(), 0);

        // modes filter event kinds
        let chords = build_song_schedule(&song, "guitar", 0, PlayMode::ChordsOnly, 1.0, false, 0, false);
        assert!(chords.events.iter().all(|e| !e.is_melody));
        let melody = build_song_schedule(&song, "guitar", 0, PlayMode::MelodyOnly, 1.0, false, 0, false);
        assert!(melody.events.iter().all(|e| e.is_melody));

        // loop-one-bar schedule contains only the selected bar
        let one = build_song_schedule(&song, "guitar", 0, PlayMode::Both, 1.0, false, 3, true);
        assert_eq!(one.bar_starts, vec![(3, 0.0)]);
        assert!((one.total_secs - bar_dur).abs() < 0.001);
    }

    #[test]
    fn chord_placements_on_notes() {
        // Bar with a mid-bar chord change anchored to the 3rd pitched note.
        let mut bar = Bar::new("C", "la la la la", "C4 E4 G4 A4");
        bar.chord_changes.push(ChordPlacement { chord: "G".into(), note_index: 2 });
        let placements = bar.effective_placements();
        assert_eq!(placements.len(), 2);
        assert_eq!(placements[0].chord, "C");
        assert_eq!(placements[1].chord, "G");
        assert_eq!(placements[1].note_index, 2);
        // sounding chord at each note
        assert_eq!(bar.chord_at_note(0).unwrap().chord, "C");
        assert_eq!(bar.chord_at_note(1).unwrap().chord, "C");
        assert_eq!(bar.chord_at_note(2).unwrap().chord, "G");
        assert_eq!(bar.chord_at_note(3).unwrap().chord, "G");
        // a placement on note 0 overrides the bar chord
        bar.chord_changes.push(ChordPlacement { chord: "Am".into(), note_index: 0 });
        assert_eq!(bar.effective_placements()[0].chord, "Am");

        // Schedule: G chord event lands exactly on the 3rd note (2 quarters in)
        // at 120 bpm (0.5s per quarter), no count-in.
        let mut song = Song::new("Placed");
        song.bpm = 120;
        let mut b = Bar::new("C", "", "C4 E4 G4 A4");
        b.chord_changes.push(ChordPlacement { chord: "G".into(), note_index: 2 });
        song.bars.push(b);
        let sched = build_song_schedule(&song, "guitar", 0, PlayMode::Both, 1.0, false, 0, false);
        assert_eq!(sched.chord_events.len(), 2);
        assert_eq!(sched.chord_events[0].1, "C");
        assert_eq!(sched.chord_events[1].1, "G");
        assert!((sched.chord_events[1].0 - 1.0).abs() < 0.001, "G at {}", sched.chord_events[1].0);
        assert_eq!(sched.chord_events[1].3, 2);
        // used_chords includes placed chords
        assert_eq!(song.used_chords(), vec!["C".to_string(), "G".to_string()]);
        assert_eq!(song.all_placements().len(), 2);
    }

    #[test]
    fn old_json_without_chord_changes_loads() {
        let json = r#"{"title":"Old Song","artist":"","key":"C","bpm":100,"time_sig_num":4,"time_sig_den":4,"capo":0,"bars":[{"chord":"Am","lyrics":"hi","melody":"A4"}]}"#;
        let song: Song = serde_json::from_str(json).unwrap();
        assert_eq!(song.bars[0].effective_placements().len(), 1);
        assert!(song.bars[0].chord_changes.is_empty());
    }

    #[test]
    fn demo_books_are_valid() {
        for book in demo_books() {
            for song in &book.songs {
                for bar in &song.bars {
                    if !bar.chord.is_empty() {
                        assert!(parse_chord(&bar.chord).is_some(), "bad chord {}", bar.chord);
                    }
                    for n in bar.notes() {
                        let _ = n.midi;
                    }
                }
            }
        }
    }
}
