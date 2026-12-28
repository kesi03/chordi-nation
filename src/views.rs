//! SVG / HTML rendering for notation, lyrics-and-chords, tablature and chord boxes.

use crate::model::{
    assign_tab_note, fingering_with_capo, midi_to_name, note_name_to_step, Bar, Instrument, Song,
};
use yew::prelude::*;

/* ---------------- notation (staff) ---------------- */

/// Split a bar's lyrics into one unit per pitched melody note.
/// Units are separated by "|" in the editor (e.g. "Morn-|ing light|is|break-|ing"),
/// otherwise by whitespace. Extra words are grouped under the last note of the bar,
/// so the lyric always stays matched to its bar and its notes.
fn lyric_units_for(lyrics: &str, notes: &[crate::model::MelodyNote]) -> Vec<String> {
    let pitched = notes.iter().filter(|n| n.midi.is_some()).count();
    if pitched == 0 || lyrics.trim().is_empty() {
        return Vec::new();
    }
    let source: Vec<String> = if lyrics.contains('|') {
        lyrics.split('|').map(|s| s.trim().to_string()).collect()
    } else {
        lyrics.split_whitespace().map(|s| s.to_string()).collect()
    };
    let mut units = vec![String::new(); pitched];
    for (i, u) in source.iter().enumerate() {
        let idx = i.min(pitched - 1);
        if units[idx].is_empty() {
            units[idx] = u.clone();
        } else if !u.is_empty() {
            units[idx] = format!("{} {}", units[idx], u);
        }
    }
    units
}

fn staff_svg(
    bar: &Bar,
    bar_idx: usize,
    selected_bar: usize,
    selected_note: usize,
    on_note: Option<&Callback<(usize, usize)>>,
) -> Html {
    let notes = bar.notes();
    let lyric_units = lyric_units_for(&bar.lyrics, &notes);
    // chord-change labels anchored to specific notes (beyond the bar chord)
    let placement_labels: Vec<(usize, String)> = bar
        .effective_placements()
        .into_iter()
        .filter(|p| p.note_index > 0)
        .map(|p| (p.note_index, p.chord))
        .collect();
    let mut pitched_idx = 0usize;
    let mut elements: Vec<Html> = Vec::new();
    // staff lines: bottom E4 (y=66) to top F5 (y=34), line spacing 8px
    for i in 0..5 {
        let y = 66 - i * 8;
        elements.push(html! {
            <line x1="30" y1={y.to_string()} x2="224" y2={y.to_string()} stroke="#8a7a5c" stroke-width="1" />
        });
    }
    elements.push(html! {
        <text x="2" y="62" font-size="38" fill="#2a2118">{"\u{1d11e}"}</text>
    });

    let mut cum: f32 = 0.0;
    for note in notes.iter() {
        let x = 52.0 + cum * 40.0;
        cum += note.beats.max(0.25);
        match note.midi {
            None => {
                elements.push(html! {
                    <text x={format!("{:.0}", x)} y="54" font-size="20" font-style="italic" fill="#2a2118">{"r"}</text>
                });
            }
            Some(_) => {
                let step = note_name_to_step(&note.name).unwrap_or(30);
                let y = 66.0 - (step - 30) as f32 * 4.0;
                // ledger lines
                let mut ledger: Vec<Html> = Vec::new();
                let mut s = 28;
                while s >= step && s >= 20 {
                    if s % 2 == 0 {
                        ledger.push(html! {
                            <line x1={format!("{:.0}", x - 11.0)} y1={format!("{:.0}", 66.0 - (s - 30) as f32 * 4.0)}
                                  x2={format!("{:.0}", x + 11.0)} y2={format!("{:.0}", 66.0 - (s - 30) as f32 * 4.0)}
                                  stroke="#8a7a5c" stroke-width="1" />
                        });
                    }
                    s -= 1;
                }
                let mut s2 = 40;
                while s2 <= step && s2 <= 48 {
                    if s2 % 2 == 0 {
                        ledger.push(html! {
                            <line x1={format!("{:.0}", x - 11.0)} y1={format!("{:.0}", 66.0 - (s2 - 30) as f32 * 4.0)}
                                  x2={format!("{:.0}", x + 11.0)} y2={format!("{:.0}", 66.0 - (s2 - 30) as f32 * 4.0)}
                                  stroke="#8a7a5c" stroke-width="1" />
                        });
                    }
                    s2 += 1;
                }
                elements.extend(ledger);
                // accidental
                if note.name.contains('#') || note.name.contains('b') {
                    let sym = if note.name.contains('#') { "\u{266f}" } else { "\u{266d}" };
                    elements.push(html! {
                        <text x={format!("{:.0}", x - 16.0)} y={format!("{:.0}", y + 5.0)} font-size="16" fill="#2a2118">{sym}</text>
                    });
                }
                let filled = note.beats < 2.0;
                let is_selected_note = on_note.is_some() && bar_idx == selected_bar && pitched_idx == selected_note;
                let fill = if is_selected_note {
                    "#e8a33d"
                } else if filled {
                    "#2a2118"
                } else {
                    "#fffaf0"
                };
                // placed chord-change label above this note
                if let Some((_, label)) = placement_labels.iter().find(|(n, _)| *n == pitched_idx) {
                    elements.push(html! {
                        <text x={format!("{:.0}", x)} y="16" font-size="12" font-weight="bold" fill="#9a5b00" text-anchor="middle">{label.clone()}</text>
                    });
                    elements.push(html! {
                        <line x1={format!("{:.0}", x)} y1="20" x2={format!("{:.0}", x)} y2="30" stroke="#9a5b00" stroke-width="1.5" />
                    });
                }
                if let Some(cb) = on_note {
                    let cb = cb.clone();
                    let payload = (bar_idx, pitched_idx);
                    elements.push(html! {
                        <ellipse cx={format!("{:.0}", x)} cy={format!("{:.0}", y)} rx="8" ry="6"
                                 fill={fill} stroke="#2a2118" stroke-width="1.5" style="cursor:pointer"
                                 transform={format!("rotate(-18 {:.0} {:.0})", x, y)}
                                 onclick={Callback::from(move |_| cb.emit(payload))} />
                    });
                } else {
                    elements.push(html! {
                        <ellipse cx={format!("{:.0}", x)} cy={format!("{:.0}", y)} rx="7" ry="5"
                                 fill={fill} stroke="#2a2118" stroke-width="1.5"
                                 transform={format!("rotate(-18 {:.0} {:.0})", x, y)} />
                    });
                }
                // lyric syllable/word matched to this note of the bar
                if let Some(unit) = lyric_units.get(pitched_idx) {
                    if !unit.is_empty() {
                        elements.push(html! {
                            <text x={format!("{:.0}", x)} y="82" font-size="10" fill="#5a4632" text-anchor="middle">{unit.clone()}</text>
                        });
                    }
                }
                pitched_idx += 1;
                if note.beats < 4.0 {
                    let (sx, sy2) = if y >= 50.0 {
                        (x + 6.0, y - 30.0)
                    } else {
                        (x - 6.0, y + 30.0)
                    };
                    elements.push(html! {
                        <line x1={format!("{:.0}", sx)} y1={format!("{:.0}", y)} x2={format!("{:.0}", sx)} y2={format!("{:.0}", sy2)}
                              stroke="#2a2118" stroke-width="1.5" />
                    });
                    if note.beats < 1.0 {
                        // eighth-note flag
                        elements.push(html! {
                            <path d={format!("M {:.0} {:.0} q 10 4 8 14", sx, if y >= 50.0 { y - 30.0 } else { y + 30.0 })}
                                  fill="none" stroke="#2a2118" stroke-width="1.5" />
                        });
                    }
                }
            }
        }
    }
    if notes.is_empty() {
        elements.push(html! {
            <text x="100" y="54" font-size="13" font-style="italic" fill="#a08b62">{"(no melody in this bar)"}</text>
        });
    }
    html! {
        <svg class="staff-svg" viewBox="0 0 230 86" preserveAspectRatio="none">{elements}</svg>
    }
}

fn chord_button(chord: &str, on_chord: &Callback<String>) -> Html {
    if chord.trim().is_empty() {
        html! { <span class="bar-chord">{"\u{2014}"}</span> }
    } else {
        let c = chord.trim().to_string();
        let cb = on_chord.clone();
        html! {
            <button class="bar-chord" title="Play this chord" onclick={Callback::from(move |_| cb.emit(c.clone()))}>{chord.trim().to_string()}</button>
        }
    }
}

pub fn bar_select_button(i: usize, selected_bar: usize, on_select: &Callback<usize>) -> Html {
    let cb = on_select.clone();
    html! {
        <button type="button" class={if i == selected_bar {"bar-num-btn selected"} else {"bar-num-btn"}}
                title="Practice from this bar"
                onclick={Callback::from(move |_| cb.emit(i))}>{format!("bar {}", i + 1)}</button>
    }
}

pub fn notation_view(
    song: &Song,
    on_chord: &Callback<String>,
    selected_bar: usize,
    selected_note: usize,
    on_select: &Callback<usize>,
    on_select_note: &Callback<(usize, usize)>,
) -> Html {
    html! {
        <div class="bar-grid">
            {song.bars.iter().enumerate().map(|(i, bar)| {
                // When the bar has a melody, its lyric syllables already sit under
                // the notes on the staff; only show the whole-line lyric when there
                // is no melody to anchor it to.
                let pitched = bar.notes().iter().filter(|n| n.midi.is_some()).count();
                let lyric_under_notes = pitched > 0 && !bar.lyrics.trim().is_empty();
                html! {
                <div class={if i == selected_bar {"bar-card selected"} else {"bar-card"}} id={format!("bar-{}", i)}>
                    <div>{chord_button(&bar.chord, on_chord)}{bar_select_button(i, selected_bar, on_select)}</div>
                    {staff_svg(bar, i, selected_bar, selected_note, Some(on_select_note))}
                    {if lyric_under_notes { Html::default() } else {
                        html! {
                        <div class={if bar.lyrics.is_empty() {"bar-lyric dim"} else {"bar-lyric"}}>
                            {if bar.lyrics.is_empty() { "(no lyrics)".to_string() } else { bar.lyrics.clone() }}
                        </div> }
                    }}
                </div>
                }
            }).collect::<Html>()}
        </div>
    }
}

/* ---------------- lyrics & chords ---------------- */

pub fn lyrics_view(
    song: &Song,
    on_chord: &Callback<String>,
    selected_bar: usize,
    on_select: &Callback<usize>,
) -> Html {
    let mut lines: Vec<Html> = Vec::new();
    for (chunk_idx, chunk) in song.bars.chunks(4).enumerate() {
        let base = chunk_idx * 4;
        lines.push(html! {
            <div class="lyric-line">
                {chunk.iter().enumerate().map(|(j, bar)| {
                    let i = base + j;
                    let fallback = bar.notes().iter()
                        .map(|n| n.name.clone())
                        .filter(|s| !s.is_empty())
                        .collect::<Vec<_>>()
                        .join(" ");
                    let text = if !bar.lyrics.is_empty() { bar.lyrics.clone() } else if !fallback.is_empty() { fallback } else { "\u{00a0}".to_string() };
                    let changes_text = bar
                        .effective_placements()
                        .iter()
                        .filter(|p| p.note_index > 0)
                        .map(|p| format!("{} @note {}", p.chord, p.note_index + 1))
                        .collect::<Vec<_>>()
                        .join("  \u{00b7}  ");
                    html! {
                        <div class={if i == selected_bar {"lyric-bar selected"} else {"lyric-bar"}} id={format!("bar-{}", i)}>
                            {bar_select_button(i, selected_bar, on_select)}
                            {chord_button(&bar.chord, on_chord)}
                            {if changes_text.is_empty() { Html::default() } else {
                                html! { <div class="chord-changes">{changes_text}</div> }
                            }}
                            <div class="ltxt">{text}</div>
                        </div>
                    }
                }).collect::<Html>()}
            </div>
        });
    }
    html! { <div>{lines}</div> }
}

/* ---------------- tablature ---------------- */

fn fret_token(f: Option<i16>) -> String {
    match f {
        None => "x-".to_string(),
        Some(n) => format!("{:<2}", n),
    }
}

pub fn tab_bar_text(bar: &Bar, inst: &Instrument, capo: i32) -> String {
    let notes = bar.notes();
    let fingering = if bar.chord.trim().is_empty() {
        None
    } else {
        fingering_with_capo(inst, &bar.chord, capo).map(|(f, _)| f)
    };
    let mut lines: Vec<String> = Vec::new();
    // display order: 1st string on top = reverse of diagram order
    for string_idx in (0..inst.open_midi.len()).rev() {
        let mut row = format!("{}|", inst.strings[string_idx]);
        let mut wrote_any = false;
        if let Some(f) = &fingering {
            if let Some(fr) = f.frets.get(string_idx) {
                row.push_str(&fret_token(*fr));
                wrote_any = true;
            }
        }
        for note in notes.iter() {
            wrote_any = true;
            match note.midi {
                Some(m) => match assign_tab_note(inst, m) {
                    Some((si, fret)) if si == string_idx => row.push_str(&format!("{:<2}", fret)),
                    _ => row.push_str("--"),
                },
                None => row.push_str("--"),
            }
        }
        if !wrote_any {
            row.push_str("--");
        }
        row.push('|');
        lines.push(row);
    }
    lines.join("\n")
}

pub fn tab_view(
    song: &Song,
    inst: &Instrument,
    capo: i32,
    on_chord: &Callback<String>,
    selected_bar: usize,
    on_select: &Callback<usize>,
) -> Html {
    html! {
        <div>
            {song.bars.iter().enumerate().map(|(i, bar)| {
                let shape_note = if capo > 0 && !bar.chord.trim().is_empty() {
                    match fingering_with_capo(inst, &bar.chord, capo) {
                        Some((_, shape)) => format!("  (capo {}: play shape {})", capo, shape),
                        None => String::new(),
                    }
                } else { String::new() };
                let placements_note = {
                    let ps = bar.effective_placements();
                    if ps.len() > 1 {
                        format!(" \u{00b7} changes: {}", ps.iter().filter(|p| p.note_index > 0)
                            .map(|p| format!("{}@note{}", p.chord, p.note_index + 1))
                            .collect::<Vec<_>>().join(", "))
                    } else { String::new() }
                };
                html! {
                    <div class={if i == selected_bar {"tab-block selected"} else {"tab-block"}} id={format!("bar-{}", i)} style="margin-bottom:18px">
                        <div>{chord_button(&bar.chord, on_chord)}{bar_select_button(i, selected_bar, on_select)}<span class="bar-num">{format!("{}{}", shape_note, placements_note)}</span></div>
                        <pre class="tabview">{tab_bar_text(bar, inst, capo)}</pre>
                        {if bar.lyrics.trim().is_empty() { Html::default() } else {
                            html! { <div class="bar-lyric" style="color:#5a4632">{bar.lyrics.clone()}</div> }
                        }}
                    </div>
                }
            }).collect::<Html>()}
        </div>
    }
}

/* ---------------- play-along (sync chord view) ---------------- */

pub struct PlayAlongInfo {
    pub current_chord: String,
    pub current_bar: usize,
    pub current_note: usize,
    pub next: Option<(String, usize, usize)>, // (chord, bar, note_index)
    pub playing: bool,
    pub counting_in: bool,
    pub bar_fraction: f32,
}

pub fn play_along_view(
    song: &Song,
    inst: &Instrument,
    capo: i32,
    info: &PlayAlongInfo,
    on_chord: &Callback<String>,
    on_select_note: &Callback<(usize, usize)>,
    on_select_placement: &Callback<(usize, usize)>,
) -> Html {
    if song.bars.is_empty() || info.current_chord.trim().is_empty() {
        return html! {
            <div class="empty">{"No chords yet \u{2014} add a chord to a bar in the Editor (or place one on a note in Notation view), then press play."}</div>
        };
    }
    let cur_bar_idx = info.current_bar.min(song.bars.len() - 1);
    let bar = &song.bars[cur_bar_idx];
    let label = if info.counting_in {
        "COUNT-IN \u{2014} FIRST CHORD"
    } else if info.playing {
        "NOW PLAYING"
    } else {
        "SELECTED \u{2014} PRESS PLAY IN THE TRANSPORT BAR"
    };
    let next_html = match &info.next {
        Some((chord, nb, nn)) => html! {
            <div>
                <div class="now-label">{"NEXT CHORD"}</div>
                <div class="next-chord-name">{chord.clone()}</div>
                <div class="now-sub">{format!("bar {} \u{00b7} note {}", nb + 1, nn + 1)}</div>
                <div class="next-chord-box">{chord_box(inst, chord, capo, on_chord)}</div>
            </div>
        },
        None => html! {
            <div>
                <div class="now-label">{"NEXT CHORD"}</div>
                <div class="next-chord-name">{"\u{2014}"}</div>
                <div class="now-sub">{"last chord of the song"}</div>
            </div>
        },
    };
    let lyric_text = if !bar.lyrics.trim().is_empty() {
        bar.lyrics.clone()
    } else {
        bar.notes().iter().map(|n| n.name.clone()).filter(|s| !s.is_empty()).collect::<Vec<_>>().join(" ")
    };
    html! {
        <div class="playalong">
            <div class="now-panel">
                <div class="now-label">{label}</div>
                <div class="now-chord-name">{info.current_chord.clone()}</div>
                <div class="now-sub">{format!("bar {} \u{00b7} note {} \u{00b7} {}", cur_bar_idx + 1, info.current_note + 1, inst.name)}</div>
                <div class="bar-progress"><div class="bar-progress-fill" style={format!("width:{:.1}%", (info.bar_fraction * 100.0).clamp(0.0, 100.0))}></div></div>
                <div class="big-chord">{chord_box(inst, &info.current_chord, capo, on_chord)}</div>
            </div>
            <div class="next-panel">{next_html}</div>
            <div class="pa-context">
                <div class="now-label">{"THIS BAR"}</div>
                {staff_svg(bar, cur_bar_idx, cur_bar_idx, info.current_note, Some(on_select_note))}
                <div class="bar-lyric">{lyric_text}</div>
                <p class="hint-dark">{"The big chord changes exactly when the note it is placed on sounds. Click a note here (or in Notation view) to select it, then use \u{201c}Place chord\u{201d} to anchor a chord to that note."}</p>
                <div class="now-label" style="margin-top:12px">{"CHORD PROGRESSION \u{2014} CLICK TO JUMP"}</div>
                <div class="chord-timeline">
                    {song.all_placements().iter().map(|(b, p)| {
                        let is_cur = *b == info.current_bar && p.note_index == info.current_note;
                        let cb = on_select_placement.clone();
                        let payload = (*b, p.note_index);
                        let text = if p.note_index > 0 {
                            format!("{} \u{00b7} bar {} \u{00b7} note {}", p.chord, b + 1, p.note_index + 1)
                        } else {
                            format!("{} \u{00b7} bar {}", p.chord, b + 1)
                        };
                        html! {
                            <button type="button" class={if is_cur {"tl-chip current"} else {"tl-chip"}}
                                    onclick={Callback::from(move |_| cb.emit(payload))}>{text}</button>
                        }
                    }).collect::<Html>()}
                </div>
            </div>
        </div>
    }
}

/* ---------------- chord diagrams ---------------- */

pub fn chord_box(inst: &Instrument, chord_name: &str, capo: i32, on_chord: &Callback<String>) -> Html {
    let resolved = fingering_with_capo(inst, chord_name, capo);
    let (frets, shape_name) = match &resolved {
        Some((f, shape)) => (f.frets.clone(), shape.clone()),
        None => (vec![None; inst.open_midi.len()], chord_name.to_string()),
    };
    let n = inst.open_midi.len();
    let left = 30.0f32;
    let top = 30.0f32;
    let dx = 28.0f32;
    let dy = 24.0f32;
    let width = left + (n as f32 - 1.0) * dx + 22.0;
    let sounding: Vec<i16> = frets.iter().filter_map(|f| *f).collect();
    let min_fret = sounding.iter().copied().filter(|f| *f > 0).min().unwrap_or(1);
    let max_fret = sounding.iter().copied().max().unwrap_or(1);
    let start_fret: i16 = if sounding.iter().any(|f| *f == 0) { 1 } else { min_fret.max(1) };
    let rows: i16 = ((max_fret - start_fret + 1).max(5)).min(8);
    let height = top + rows as f32 * dy + 18.0;

    let mut els: Vec<Html> = Vec::new();
    // markers above the nut
    for (i, f) in frets.iter().enumerate() {
        let x = left + i as f32 * dx;
        match f {
            None => els.push(html! { <text x={format!("{:.0}", x - 5.0)} y={format!("{:.0}", top - 8.0)} font-size="16" fill="#b03030" font-weight="bold">{"\u{00d7}"}</text> }),
            Some(fret) if *fret == 0 => els.push(html! { <text x={format!("{:.0}", x - 6.0)} y={format!("{:.0}", top - 8.0)} font-size="15" fill="#2a2118">{"\u{25cb}"}</text> }),
            _ => {}
        }
    }
    // nut
    if start_fret == 1 {
        els.push(html! { <rect x={format!("{:.0}", left - 4.0)} y={format!("{:.0}", top - 3.0)} width={format!("{:.0}", (n as f32 - 1.0) * dx + 8.0)} height="5" fill="#2a2118" /> });
    }
    // string + fret lines
    for i in 0..n {
        let x = left + i as f32 * dx;
        els.push(html! { <line x1={format!("{:.0}", x)} y1={format!("{:.0}", top)} x2={format!("{:.0}", x)} y2={format!("{:.0}", top + rows as f32 * dy)} stroke="#2a2118" stroke-width="1" /> });
    }
    for r in 0..=(rows as usize) {
        let y = top + r as f32 * dy;
        els.push(html! { <line x1={format!("{:.0}", left)} y1={format!("{:.0}", y)} x2={format!("{:.0}", left + (n as f32 - 1.0) * dx)} y2={format!("{:.0}", y)} stroke="#2a2118" stroke-width="1" /> });
    }
    if start_fret > 1 {
        for r in 0..rows {
            let y = top + r as f32 * dy + dy / 2.0 + 4.0;
            els.push(html! { <text x="6" y={format!("{:.0}", y)} font-size="12" fill="#7a6a52">{(start_fret + r).to_string()}</text> });
        }
    }
    for (i, f) in frets.iter().enumerate() {
        if let Some(fret) = f {
            if *fret > 0 {
                let x = left + i as f32 * dx;
                let y = top + (*fret - start_fret) as f32 * dy + dy / 2.0;
                els.push(html! { <circle cx={format!("{:.0}", x)} cy={format!("{:.0}", y)} r="9" fill="#2a2118" /> });
            }
        }
    }
    let caption = if capo > 0 && shape_name != chord_name {
        format!("capo {} \u{00b7} shape {}", capo, shape_name)
    } else {
        inst.name.to_string()
    };

    let cb_chord = chord_name.to_string();
    let on_chord2 = on_chord.clone();
    html! {
        <div class="chord-box">
            <button class="bar-chord" title="Play this chord"
                    onclick={Callback::from(move |_| on_chord2.emit(cb_chord.clone()))}>{chord_name.to_string()}</button>
            <svg viewBox={format!("0 0 {:.0} {:.0}", width, height)} width={format!("{:.0}", width)} height={format!("{:.0}", height)}>
                {els}
            </svg>
            <div style="font-size:11px;color:#7a6a52">{caption}</div>
        </div>
    }
}

pub fn chord_diagrams_view(song: &Song, inst: &Instrument, capo: i32, on_chord: &Callback<String>) -> Html {
    let chords = song.used_chords();
    if chords.is_empty() {
        return html! { <div class="empty">{"No chords in this song yet \u{2014} add some in the Editor tab."}</div> };
    }
    html! {
        <div class="chord-diagrams">
            {chords.iter().map(|c| chord_box(inst, c, capo, on_chord)).collect::<Html>()}
        </div>
    }
}

/* ---------------- piano keyboard ---------------- */

pub fn piano_keyboard(active: &[u8], on_note: &Callback<u8>) -> Html {
    // C3 (48) .. C5 (72)
    let whites: Vec<u8> = (48u8..=72).filter(|m| ![1u8, 3, 6, 8, 10].contains(&(m % 12))).collect();
    let white_count = whites.len() as f32;
    let mut els: Vec<Html> = Vec::new();
    for &m in &whites {
        let cb = on_note.clone();
        let on = active.contains(&m);
        els.push(html! {
            <button type="button" class={if on {"wkey on"} else {"wkey"}} title={midi_to_name(m)}
                    onclick={Callback::from(move |_| cb.emit(m))}>{midi_to_name(m)}</button>
        });
    }
    // black keys positioned over the boundary after the preceding white key
    let mut white_idx = 0usize;
    for m in 48u8..=72 {
        let pc = m % 12;
        if [0u8, 2, 4, 5, 7, 9, 11].contains(&pc) {
            white_idx += 1;
            continue;
        }
        let left_pct = (white_idx as f32) * (100.0 / white_count) - (50.0 / white_count);
        let cb = on_note.clone();
        let on = active.contains(&m);
        els.push(html! {
            <button type="button" class={if on {"bkey on"} else {"bkey"}} style={format!("left:{:.2}%;width:{:.2}%", left_pct, 62.0 / white_count)}
                    title={midi_to_name(m)}
                    onclick={Callback::from(move |_| cb.emit(m))}>{midi_to_name(m)}</button>
        });
    }
    html! { <div class="piano">{els}</div> }
}

/* ---------------- metronome beat dots ---------------- */

pub fn beat_dots(beats: u32) -> Html {
    let n = beats.clamp(1, 12);
    html! {
        <div class="beat-dots">
            {(0..n).map(|i| html! {
                <span id={format!("beat-{}", i)} class={if i == 0 {"beat-dot first"} else {"beat-dot"}}></span>
            }).collect::<Html>()}
        </div>
    }
}
