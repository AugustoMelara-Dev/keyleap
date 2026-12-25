//! Draws every state at every scale, in both languages and in every set of
//! colours. Text that does not fit, or is too small, stops the drawing itself.
//!
//! `PICTURES=<folder> cargo test -p tagleap-settings --test looks` also leaves
//! each state there as an image.

mod common;

use std::io::Write;

use common::{SCALES, TONGUES, all, background, contrast_palette, control, state, window};
use tagleap_core::geometry::Rect;
use tagleap_core::raster::Color;
use tagleap_settings::colors::{Colors, DARK, LIGHT, contrast};
use tagleap_settings::pages;
use tagleap_settings::view::{Control, Role, Section, Touch};

const TOUCHES: [Touch; 4] = [
    Touch {
        focus: false,
        hover: false,
        pressed: false,
        mnemonics: false,
    },
    Touch {
        focus: true,
        hover: false,
        pressed: false,
        mnemonics: true,
    },
    Touch {
        focus: false,
        hover: true,
        pressed: false,
        mnemonics: false,
    },
    Touch {
        focus: true,
        hover: true,
        pressed: true,
        mnemonics: true,
    },
];

fn looks() -> [Colors; 4] {
    [
        LIGHT,
        DARK,
        contrast(&contrast_palette(true)),
        contrast(&contrast_palette(false)),
    ]
}

#[test]
fn every_state_draws_and_nothing_is_cut() {
    for language in TONGUES {
        for (name, state) in all(language) {
            for scale in SCALES {
                let picture = window(&state, scale, Some(0));
                assert!(picture.pixels.iter().all(|p| p >> 24 == 255), "{name} has holes");
                for c in pages::controls(&state) {
                    for touch in TOUCHES {
                        let drawn = control(&state, &LIGHT, scale, &c, touch);
                        if touch.focus || c.role == Role::Text {
                            continue;
                        }
                        let (w, h) = (drawn.width, drawn.height);
                        let edge = (0..w)
                            .flat_map(|x| [(x, 0), (x, h - 1)])
                            .chain((0..h).flat_map(|y| [(0, y), (w - 1, y)]));
                        for (x, y) in edge {
                            let clean = drawn.at(x, y) == LIGHT.background.0;
                            assert!(clean, "{name} {language} {scale} % {:?} is cut", c.id);
                        }
                    }
                }
            }
        }
    }
}

/// The ring of the focus goes around what the control says, not over it.
#[test]
fn the_focus_hides_nothing() {
    for language in TONGUES {
        for (name, state) in all(language) {
            for c in pages::controls(&state).iter().filter(|c| c.role != Role::Text) {
                let draw = |focus| {
                    let touch = Touch {
                        focus,
                        ..Touch::default()
                    };
                    control(&state, &LIGHT, 100, c, touch)
                };
                let (without, with) = (draw(false), draw(true));
                let inside = (6..with.height - 6).flat_map(|y| (6..with.width - 6).map(move |x| (x, y)));
                let changed = inside.filter(|&(x, y)| with.at(x, y) != without.at(x, y)).count();
                assert!(changed < 20, "{name} {language} {:?} lost {changed} pixels", c.id);
            }
        }
    }
}

#[test]
fn nothing_hides_behind_a_control_or_leaves_the_window() {
    let inside =
        |r: &Rect| r.left >= 0 && r.top >= 0 && r.right <= pages::SIZE.0 && r.bottom <= pages::SIZE.1;
    for language in TONGUES {
        for (name, state) in all(language) {
            let controls = pages::controls(&state);
            for scale in SCALES {
                let behind = background(&state, &LIGHT, scale);
                for (i, c) in controls.iter().enumerate() {
                    assert!(inside(&c.pixels(100)), "{name} {:?}", c.id);
                    let r = c.pixels(scale);
                    for (y, x) in (r.top..r.bottom).flat_map(|y| (r.left..r.right).map(move |x| (y, x))) {
                        let clean = behind.at(x, y) == LIGHT.background.0;
                        assert!(clean, "{name} {language} {scale} % {:?} covers something", c.id);
                    }
                    for other in &controls[i + 1..] {
                        let shared = r.intersect(&other.pixels(scale));
                        assert!(shared.is_empty(), "{name} {:?} {:?}", c.id, other.id);
                    }
                }
            }
        }
    }
}

#[test]
fn a_screen_reader_can_say_the_version() {
    for language in TONGUES {
        let windows = all(language).into_iter().find(|(name, _)| *name == "windows");
        let controls = pages::controls(&windows.unwrap().1);
        let version = env!("CARGO_PKG_VERSION");
        assert!(controls.iter().any(|c| c.name.contains(version)), "{language}");
    }
}

#[test]
fn every_control_can_be_told_apart_and_reached() {
    for language in TONGUES {
        for (name, state) in all(language) {
            let controls = pages::controls(&state);
            for (i, c) in controls.iter().enumerate() {
                assert!(!c.name.is_empty(), "{name} {:?}", c.id);
                assert!(c.role != Role::Text || !c.stop);
                for other in &controls[i + 1..] {
                    assert_ne!(c.id.code(), other.id.code(), "{name}");
                    assert_ne!(c.name, other.name, "{name}: a screen reader could not tell");
                }
            }
            // Tab enters each group, and only through one of its members.
            let working: Vec<&Control> = controls
                .iter()
                .filter(|c| c.role != Role::Text && c.enabled)
                .collect();
            for group in working.chunk_by(|_, next| !next.first) {
                let stops = group.iter().filter(|c| c.stop).count();
                assert_eq!(stops, 1, "{name} {:?}", group[0].id);
            }
        }
    }
}

fn ratio(a: Color, b: Color) -> f64 {
    let luminance = |color: Color| {
        let channel = |shift: u32| {
            let c = f64::from(color.0 >> shift & 255) / 255.0;
            if c <= 0.04045 {
                c / 12.92
            } else {
                ((c + 0.055) / 1.055).powf(2.4)
            }
        };
        0.2126 * channel(16) + 0.7152 * channel(8) + 0.0722 * channel(0)
    };
    let (a, b) = (luminance(a), luminance(b));
    (a.max(b) + 0.05) / (a.min(b) + 0.05)
}

#[test]
fn every_text_passes_aa_and_every_edge_can_be_seen() {
    for c in looks() {
        for behind in [c.background, c.field, c.pressed] {
            assert!(ratio(c.ink, behind) >= 4.5);
            assert!(ratio(c.second, behind) >= 4.5 || behind == c.pressed);
        }
        // The main button, at rest and while it is pressed.
        assert!(ratio(c.background, c.ink) >= 4.5 && ratio(c.background, c.second) >= 4.5);
        for line in [c.border, c.ink, c.accent] {
            assert!(ratio(line, c.background) >= 3.0, "{line:?} on {:?}", c.background);
        }
    }
}

#[test]
fn pink_is_only_for_the_next_key() {
    let pink = |state| {
        let picture = window(&state, 100, None);
        let content = (0..picture.height).flat_map(|y| (200..picture.width).map(move |x| (x, y)));
        content
            .filter(|&(x, y)| picture.at(x, y) == LIGHT.accent.0)
            .count()
    };
    for section in [Section::Shortcuts, Section::Programs, Section::Windows] {
        let mut quiet = state("en-US");
        quiet.section = section;
        assert_eq!(pink(quiet), 0, "{section:?}");
    }
    let mut waiting = state("en-US");
    waiting.recording = Some(0);
    assert!(pink(waiting) > 0);
}

#[test]
fn pictures_for_people() {
    let Some(folder) = std::env::var_os("PICTURES").map(std::path::PathBuf::from) else {
        return;
    };
    std::fs::create_dir_all(&folder).unwrap();
    for language in TONGUES {
        for (name, mut state) in all(language) {
            for (look, dark, palette) in [
                ("light", false, None),
                ("dark", true, None),
                ("contrast", true, Some(contrast_palette(true))),
            ] {
                state.system.dark = dark;
                state.system.contrast = palette;
                for scale in [100, 200] {
                    let picture = window(&state, scale, None);
                    let file = format!("{name}-{}-{look}-{scale}.ppm", &language[..2]);
                    let mut out = std::fs::File::create(folder.join(file)).unwrap();
                    writeln!(out, "P6 {} {} 255", picture.width, picture.height).unwrap();
                    let bytes: Vec<u8> = picture
                        .pixels
                        .iter()
                        .flat_map(|p| p.to_be_bytes()[1..].to_vec())
                        .collect();
                    out.write_all(&bytes).unwrap();
                }
            }
        }
    }
}
