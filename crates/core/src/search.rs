//! Finds elements by name, ignoring accents and capitals.

use crate::folds::{LETTERS, MARKS};

/// How well a name matches. Lower is better.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Fit {
    Start,
    WordStart,
    Inside,
}

/// Indices of the names that match, best first; equal ones keep their order.
/// Every word of the query has to appear. An empty query matches everything.
pub fn matches<'a>(query: &str, names: impl IntoIterator<Item = &'a str>) -> Vec<usize> {
    let words: Vec<String> = fold(query).split_whitespace().map(str::to_owned).collect();
    let mut found: Vec<(Fit, usize)> = names
        .into_iter()
        .enumerate()
        .filter_map(|(i, name)| {
            let name = fold(name);
            words
                .iter()
                .map(|word| fit(word, &name))
                .try_fold(Fit::Start, |worst, f| f.map(|f| worst.max(f)))
                .map(|fit| (fit, i))
        })
        .collect();
    found.sort();
    found.into_iter().map(|(_, i)| i).collect()
}

fn fit(word: &str, name: &str) -> Option<Fit> {
    let mut best = None;
    for (at, _) in name.match_indices(word) {
        let fit = if at == 0 {
            Fit::Start
        } else if name[..at]
            .chars()
            .next_back()
            .is_some_and(|c| !c.is_alphanumeric())
        {
            Fit::WordStart
        } else {
            Fit::Inside
        };
        best = Some(best.map_or(fit, |b: Fit| b.min(fit)));
    }
    best
}

/// Lowercase and without accents, in any alphabet.
pub fn fold(text: &str) -> String {
    let mut folded = String::with_capacity(text.len());
    for c in text.chars().flat_map(char::to_lowercase) {
        let code = c as u32;
        // A soft hyphen or a zero-width space is not something people see.
        let unseen = matches!(c, '\u{ad}' | '\u{200b}'..='\u{200d}' | '\u{2060}' | '\u{feff}');
        if c.is_ascii() {
            folded.push(c);
        } else if unseen || MARKS.iter().any(|&(first, last)| (first..=last).contains(&code)) {
        } else if let Some((bare, _)) = LETTERS.iter().find(|(_, marked)| marked.contains(c)) {
            folded.push_str(bare);
        } else {
            folded.push(c);
        }
    }
    folded
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    #[test]
    fn accents_and_capitals_do_not_matter() {
        assert_eq!(matches("guar", ["Abrir", "GUARDAR", "No guardar"]), [1, 2]);
        assert_eq!(matches("configuracion", ["Configuración"]), [0]);
        assert_eq!(matches("Ñandú", ["nandu"]), [0]);
        assert_eq!(matches("cafe", ["cafe\u{301}"]), [0]);
    }

    #[test]
    fn marks_do_not_matter_in_any_alphabet() {
        assert_eq!(matches("tieng viet", ["Tiếng Việt"]), [0]);
        assert_eq!(matches("κωδικος", ["Κωδικός", "ΚΩΔΙΚΟΣ"]), [0, 1]);
        assert_eq!(matches("ной", ["но\u{438}\u{306}"]), [0]);
        assert_eq!(matches("configuration", ["Con\u{ad}figuration"]), [0]);
    }

    #[test]
    fn the_start_of_the_name_wins_then_the_start_of_a_word() {
        assert_eq!(matches("in", ["Main", "Sign in", "Insert"]), [2, 1, 0]);
    }

    #[test]
    fn every_word_has_to_appear_in_any_order() {
        assert_eq!(matches("as save", ["Save", "Save as", "Alias"]), [1]);
    }

    #[test]
    fn an_empty_query_keeps_everything_in_place() {
        assert_eq!(matches("  ", ["b", "a"]), [0, 1]);
    }

    proptest! {
        #[test]
        fn any_piece_of_a_name_finds_it(name in "\\PC{1,30}", from in 0usize..30, len in 1usize..10) {
            let piece: String = name.chars().skip(from).take(len).collect();
            prop_assert_eq!(matches(&piece, [name.as_str()]), [0]);
        }
    }
}
