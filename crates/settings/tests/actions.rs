//! What each action does to the settings and what it asks of the resident.

mod common;

use common::{shortcut, state, system};
use keyleap_core::config::{Config, Shortcut};
use keyleap_core::geometry::Rect;
use keyleap_settings::pages;
use keyleap_settings::state::{Effect, Note, Resident, State, Trouble};
use keyleap_settings::view::{Control, Id, PRACTICES};

fn key(key: u32) -> Shortcut {
    Shortcut {
        ctrl: false,
        alt: false,
        shift: false,
        win: false,
        key,
    }
}

fn first_run() -> State {
    let mut state = State::new(Config::default(), system("en-US"), true);
    state.set_resident(Resident::Running { taken: 0 });
    state
}

#[test]
fn a_new_shortcut_is_recorded_and_saved() {
    let mut s = state("en-US");
    assert!(s.clicked(Id::Shortcut(0), true).contains(&Effect::LendShortcuts));
    // Holding the modifiers is not an answer yet.
    assert!(
        s.key(Shortcut {
            alt: true,
            ..key(0x12)
        })
        .is_empty()
    );
    let effects = s.key(Shortcut {
        alt: true,
        ..key(0x4A)
    });
    assert_eq!(effects[0], Effect::Save);
    assert_eq!(s.config.shortcuts[0], shortcut("Alt+J"));
    assert_eq!(s.recording, None);
}

#[test]
fn a_bad_shortcut_says_why_and_keeps_listening() {
    let mut s = state("en-US");
    s.clicked(Id::Shortcut(0), true);
    for (text, note) in [
        (key(0x4A), Note::NeedsModifier),
        (key(0x7B), Note::Reserved),
        (
            Shortcut {
                alt: true,
                ..key(0x73)
            },
            Note::Reserved,
        ),
        (
            Shortcut {
                ctrl: true,
                ..key(0x43)
            },
            Note::Reserved,
        ),
        (
            Shortcut {
                alt: true,
                ..key(0xBC)
            },
            Note::UsedHere(3),
        ),
    ] {
        let effects = s.key(text);
        assert_eq!(s.note, Some((0, note)));
        assert!(!effects.contains(&Effect::Save));
        assert_eq!(s.recording, Some(0));
    }
    assert_eq!(s.config, Config::default());
}

/// AltGr is Ctrl plus Alt: the shortcut would take that sign away everywhere.
#[test]
fn a_shortcut_that_types_a_sign_is_refused() {
    let with = |code: char| Shortcut {
        ctrl: true,
        alt: true,
        ..key(u32::from(code))
    };
    let mut s = state("es-HN");
    s.clicked(Id::Shortcut(0), true);
    s.key(with('Q'));
    assert_eq!(s.note, Some((0, Note::Reserved)));
    assert!(s.key(with('J')).contains(&Effect::Save));
}

#[test]
fn another_shortcut_starts_waiting_with_one_click() {
    let mut s = state("en-US");
    s.clicked(Id::Shortcut(0), true);
    let effects = s.clicked(Id::Shortcut(3), true);
    assert_eq!(s.recording, Some(3));
    let lends = effects.iter().position(|e| *e == Effect::LendShortcuts);
    let saves = effects.iter().position(|e| *e == Effect::Save);
    assert!(saves < lends, "saving takes the shortcuts back: {effects:?}");
}

#[test]
fn screen_readers_hear_the_sign_of_a_key_and_not_its_code() {
    let mut s = state("es-HN");
    s.config.shortcuts[0] = shortcut("Alt+#BA");
    s.config.shortcuts[1] = shortcut("Shift+Alt+Period");
    let names: Vec<String> = pages::controls(&s).into_iter().map(|c| c.name).collect();
    assert!(names.iter().any(|name| name.contains("Alt + Ñ")), "{names:?}");
    // They may say nothing at all for a lone dot.
    assert!(
        names.iter().any(|name| name.contains("Alt + Mayús + punto")),
        "{names:?}"
    );
}

#[test]
fn whatever_ends_a_recording_gives_the_shortcuts_back() {
    let ends: [fn(&mut State) -> Vec<Effect>; 6] = [
        |s| s.key(key(0x1B)),
        |s| s.key(key(0x09)),
        |s| s.clicked(Id::Shortcut(0), true),
        |s| s.clicked(Id::Shortcut(2), true),
        |s| s.clicked(Id::Section(keyleap_settings::view::Section::Labels), true),
        State::stop_recording,
    ];
    for end in ends {
        let mut s = state("en-US");
        s.clicked(Id::Shortcut(0), true);
        assert_eq!(end(&mut s)[0], Effect::Save);
        assert_ne!(s.recording, Some(0));
        assert_eq!(s.config, Config::default());
    }
}

#[test]
fn a_shortcut_goes_off_and_comes_back() {
    let mut s = state("en-US");
    s.clicked(Id::Switch(0), true);
    assert_eq!(s.config.shortcuts[0], None);
    s.clicked(Id::Switch(0), true);
    assert_eq!(s.config, Config::default());
    // Without a usual one, it asks for it.
    s.clicked(Id::Switch(2), true);
    assert_eq!(s.recording, Some(2));
}

#[test]
fn another_program_with_the_shortcut_is_said_next_to_it() {
    let mut s = state("en-US");
    s.set_resident(Resident::Running { taken: 0b1000 });
    assert_eq!(s.note_of(3), Some(Note::Taken));
    assert_eq!(s.note_of(0), None);
}

#[test]
fn letters_come_and_go_and_three_stay() {
    let mut s = state("en-US");
    s.clicked(Id::Letter('s'), true);
    assert!(!s.config.alphabet.contains('s'));
    s.clicked(Id::Letter('s'), true);
    assert_eq!(s.config, Config::default(), "it takes its old place");
    for letter in 'a'..='z' {
        if s.config.alphabet.contains(letter) {
            s.clicked(Id::Letter(letter), true);
        }
    }
    assert_eq!(s.config.alphabet.len(), 3);
    assert!(s.too_few);
}

fn open(files: &[&str]) -> Vec<(String, String)> {
    files
        .iter()
        .map(|file| (file.to_string(), String::new()))
        .collect()
}

#[test]
fn programs_go_by_the_name_people_know() {
    let mut s = state("en-US");
    let named = |file: &str, title: &str| (file.to_owned(), title.to_owned());
    s.set_programs(vec![
        named("code.exe", "Visual Studio Code"),
        named("a.exe", "Tool"),
        named("b.exe", "Tool"),
        named("c.exe", "電卓"),
        named("d.exe", ""),
        named("e.exe", "Über Größe™"),
    ]);
    let titles: Vec<String> = s.programs.iter().map(|file| s.title_of(file)).collect();
    assert_eq!(
        titles,
        [
            "Visual Studio Code",
            "a.exe",
            "b.exe",
            "c.exe",
            "d.exe",
            "Über Größe™"
        ]
    );
    s.clicked(Id::Program(0), true);
    assert_eq!(s.config.excluded, ["code.exe"]);
}

#[test]
fn a_program_that_is_not_open_goes_by_its_file_if_that_says_who_it_is() {
    let mut s = state("en-US");
    s.config.excluded = vec!["blender.exe".into(), "tool.exe".into(), ".exe".into()];
    s.set_programs(vec![("a.exe".into(), "Tool".into())]);
    assert_eq!(s.title_of("blender.exe"), "Blender");
    assert_eq!(s.title_of("tool.exe"), "tool.exe", "another one is called that");
    assert_eq!(s.title_of(".exe"), ".exe");
}

/// Clicking this window brings it to the front, and only then the click comes.
#[test]
fn programs_stay_in_their_place_until_the_section_opens_again() {
    use keyleap_settings::view::Section;
    let mut s = state("en-US");
    s.clicked(Id::Section(Section::Programs), true);
    s.set_programs(open(&["chrome.exe", "discord.exe"]));
    s.set_programs(open(&["discord.exe", "new.exe", "chrome.exe"]));
    assert_eq!(s.programs, ["chrome.exe", "discord.exe", "new.exe"]);
    s.clicked(Id::Program(1), true);
    s.set_programs(open(&["new.exe"]));
    assert_eq!(s.programs, ["chrome.exe", "discord.exe", "new.exe"]);
    s.clicked(Id::Section(Section::Programs), true);
    s.set_programs(open(&["new.exe"]));
    assert_eq!(s.programs, ["discord.exe", "new.exe"]);
}

#[test]
fn our_own_window_cannot_be_left_out() {
    let mut s = state("en-US");
    s.set_programs(open(&["keyleap-settings.exe", "code.exe"]));
    assert_eq!(s.programs, ["code.exe"]);
    s.clicked(Id::Program(0), true);
    assert_eq!(s.config.excluded, ["code.exe"]);
    // It does not jump while the person is choosing, nor when it closes.
    assert_eq!(s.programs, ["code.exe"]);
    s.set_programs(Vec::new());
    assert_eq!(s.programs, ["code.exe"]);
    s.clicked(Id::Program(0), true);
    assert!(s.config.excluded.is_empty());
}

#[test]
fn three_clicks_with_labels_finish_the_first_run() {
    let mut s = first_run();
    assert!(s.config.welcomed, "closing early counts too");
    s.clicked(Id::Practice(0), true);
    assert!(s.welcome.as_ref().unwrap().by_hand);
    for i in 0..PRACTICES {
        assert_eq!(s.welcome.as_ref().unwrap().count(), i);
        s.clicked(Id::Practice(i), false);
    }
    assert!(pages::controls(&s).iter().any(|c| c.id == Id::Finish));
    assert_eq!(s.clicked(Id::Finish, true), [Effect::Close]);
}

#[test]
fn a_taken_shortcut_gets_another_until_one_works() {
    let mut s = first_run();
    let mut seen = Vec::new();
    for _ in 0..4 {
        s.set_resident(Resident::Running { taken: 1 });
        assert_eq!(s.trouble(), Some(Trouble::Taken));
        assert_eq!(s.clicked(Id::Fix, true), [Effect::Save]);
        assert!(!seen.contains(&s.config.shortcuts[0]));
        seen.push(s.config.shortcuts[0]);
    }
}

#[test]
fn an_app_that_does_not_start_is_said_and_can_be_started() {
    let mut s = State::new(Config::default(), system("en-US"), true);
    assert_eq!(s.trouble(), Some(Trouble::Starting));
    for _ in 0..10 {
        s.set_resident(Resident::NotRunning);
    }
    assert_eq!(s.trouble(), Some(Trouble::NotRunning));
    assert_eq!(s.clicked(Id::Fix, true), [Effect::StartResident]);
    assert_eq!(s.trouble(), Some(Trouble::Starting));
}

#[test]
fn there_is_always_a_way_out_of_the_first_run() {
    for language in common::TONGUES {
        for (name, s) in common::all(language) {
            if s.welcome.is_some() {
                let out = |c: &Control| matches!(c.id, Id::Skip | Id::Finish) && c.enabled && c.stop;
                assert!(pages::controls(&s).iter().any(out), "{name}");
            }
        }
    }
}

#[test]
fn labels_have_room_beside_the_practice_buttons() {
    let places: Vec<Rect> = pages::controls(&first_run())
        .iter()
        .filter(|c| matches!(c.id, Id::Practice(_)))
        .map(|c| c.pixels(100))
        .collect();
    assert!(places.windows(2).all(|p| p[1].left - p[0].right >= 40));
}
