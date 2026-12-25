//! What a fixture says should get a label, and how that compares with what
//! did. Pure text, so it is tested on any machine.

use tagleap_core::geometry::Rect;

/// The list a fixture keeps next to it, one name per line under headings:
///
/// - `# window`: controls that must have a label.
/// - `# after File`: more that must have one once `File` was clicked.
/// - `# only after Open`: the same, and nothing else may have one.
/// - `# never`: controls nobody could click.
/// - `# known label`: which of those get one today, as `docs/compatibility.md`
///   tells everyone. If one stops getting it, the check asks to update this.
/// - `# known click`: which of those even answer to it.
/// - `# scroll`: the panel to move with the keyboard.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Expected {
    pub window: Vec<String>,
    pub after: Vec<After>,
    pub never: Vec<String>,
    pub known_label: Vec<String>,
    pub known_click: Vec<String>,
    pub scroll: Option<String>,
}

#[derive(Debug, PartialEq, Eq)]
pub struct After {
    pub clicking: String,
    pub names: Vec<String>,
    pub alone: bool,
}

impl Expected {
    pub fn parse(text: &str) -> Result<Self, String> {
        let mut expected = Expected::default();
        let mut heading = "";
        for line in text.lines().map(str::trim).filter(|line| !line.is_empty()) {
            if let Some(title) = line.strip_prefix("# ") {
                heading = title;
                let alone = title.starts_with("only ");
                if let Some(clicking) = title.trim_start_matches("only ").strip_prefix("after ") {
                    expected.after.push(After {
                        clicking: clicking.to_owned(),
                        names: Vec::new(),
                        alone,
                    });
                }
                continue;
            }
            let name = line.to_owned();
            match heading {
                "window" => expected.window.push(name),
                "never" => expected.never.push(name),
                "known label" => expected.known_label.push(name),
                "known click" => expected.known_click.push(name),
                "scroll" => expected.scroll = Some(name),
                title if title.contains("after ") => expected.after.last_mut().unwrap().names.push(name),
                title => return Err(format!("{name:?} is under an unknown heading, {title:?}")),
            }
        }
        if expected.window.is_empty() {
            return Err("the list has no controls".into());
        }
        Ok(expected)
    }
}

#[derive(Debug, PartialEq, Eq)]
pub struct Score {
    pub missing: Vec<String>,
    /// What got a label without being in the list, repeated labels included.
    pub extra: Vec<String>,
}

pub fn compare<'a>(wanted: &[String], labelled: impl IntoIterator<Item = &'a str>) -> Score {
    let mut missing = wanted.to_vec();
    let mut extra = Vec::new();
    for name in labelled {
        match missing.iter().position(|m| m == name) {
            Some(place) => drop(missing.remove(place)),
            None => extra.push(name.to_owned()),
        }
    }
    Score { missing, extra }
}

/// What a fixture says in its title: `<count> <kind> <control>`. Browsers add
/// their own name behind it.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Said {
    pub count: u32,
    pub kind: String,
    pub control: String,
}

impl Said {
    pub fn parse(title: &str) -> Option<Self> {
        let ours = title.split(" - ").next()?.split(" \u{2014} ").next()?;
        let mut words = ours.splitn(3, ' ');
        Some(Said {
            count: words.next()?.parse().ok()?,
            kind: words.next()?.to_owned(),
            control: words.next()?.trim().to_owned(),
        })
    }
}

/// Whether someone who wants to use `element` finds a label for it: one on
/// most of it, or one on a good part, as the text of a row stands for the row.
pub fn is_served(element: &Rect, labelled: &[Rect]) -> bool {
    labelled.iter().any(|label| {
        let shared = label.intersect(element).area();
        shared * 10 >= element.area() * 8 || (shared * 10 >= label.area() * 8 && shared * 4 >= element.area())
    })
}

pub fn percentile(values: &mut [f64], p: f64) -> f64 {
    values.sort_by(f64::total_cmp);
    values
        .get(((values.len().max(1) - 1) as f64 * p).round() as usize)
        .copied()
        .unwrap_or(0.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn names(list: &[&str]) -> Vec<String> {
        list.iter().map(|&name| name.to_owned()).collect()
    }

    #[test]
    fn a_list_is_read_by_its_headings() {
        let text = "# window\nSave\nFull name\n\n# after File\nNew file\n# only after Open dialog\nAccept\n# never\nHidden\n# scroll\nLong panel\n";
        let expected = Expected::parse(text).unwrap();
        assert_eq!(expected.window, names(&["Save", "Full name"]));
        assert_eq!(expected.after.len(), 2);
        assert_eq!(expected.after[0].clicking, "File");
        assert!(!expected.after[0].alone);
        assert_eq!(expected.after[1].clicking, "Open dialog");
        assert_eq!(expected.after[1].names, names(&["Accept"]));
        assert!(expected.after[1].alone);
        assert_eq!(expected.never, names(&["Hidden"]));
        assert_eq!(expected.scroll.as_deref(), Some("Long panel"));
    }

    #[test]
    fn a_typo_in_a_heading_is_an_error_and_not_an_empty_list() {
        assert!(Expected::parse("# windows\nSave").is_err());
        assert!(Expected::parse("").is_err());
    }

    #[test]
    fn a_second_label_for_the_same_control_is_extra() {
        let score = compare(&names(&["Save", "Docs"]), ["Save", "Minimize", "Save"]);
        assert_eq!(score.missing, names(&["Docs"]));
        assert_eq!(score.extra, names(&["Minimize", "Save"]));
    }

    #[test]
    fn the_title_is_read_with_and_without_a_browser_behind_it() {
        let wanted = Some(Said {
            count: 12,
            kind: "left".into(),
            control: "Full name".into(),
        });
        for title in [
            "12 left Full name",
            "12 left Full name - Google Chrome",
            "12 left Full name - Profile 1 - Microsoft\u{200b} Edge",
            "12 left Full name \u{2014} Mozilla Firefox",
        ] {
            assert_eq!(Said::parse(title), wanted, "{title}");
        }
        assert_eq!(Said::parse("New Tab - Google Chrome"), None);
    }

    #[test]
    fn a_row_is_served_by_its_text_but_not_by_a_small_button_in_it() {
        let row = Rect::sized(0, 0, 400, 30);
        assert!(is_served(&row, &[row]));
        assert!(is_served(&row, &[Rect::sized(4, 4, 200, 22)]));
        assert!(!is_served(&row, &[Rect::sized(370, 2, 26, 26)]));
        assert!(!is_served(&row, &[Rect::sized(0, 40, 400, 30)]));
    }

    #[test]
    fn percentiles_come_from_what_was_measured() {
        let mut times: Vec<f64> = (1..=20).rev().map(f64::from).collect();
        assert_eq!(percentile(&mut times, 0.5), 11.0);
        assert_eq!(percentile(&mut times, 0.95), 19.0);
        assert_eq!(percentile(&mut [], 0.5), 0.0);
    }

    /// The lists in the repository, so that a mistake shows up before Windows.
    #[test]
    fn the_lists_of_the_fixtures_are_well_formed() {
        for app in ["winforms", "wpf", "winui", "web"] {
            let path = format!("{}/../{app}/expected.txt", env!("CARGO_MANIFEST_DIR"));
            let expected = Expected::parse(&std::fs::read_to_string(&path).expect(&path)).expect(app);
            assert!(!expected.never.is_empty() && expected.scroll.is_some(), "{app}");
            for after in &expected.after {
                assert!(
                    expected.window.contains(&after.clicking),
                    "{app}: {}",
                    after.clicking
                );
            }
            for name in expected.known_label.iter().chain(&expected.known_click) {
                assert!(
                    expected.never.contains(name),
                    "{app}: {name} is not among the never"
                );
            }
            for name in &expected.never {
                assert!(!expected.window.contains(name), "{app}: {name} is on both sides");
            }
        }
    }
}
