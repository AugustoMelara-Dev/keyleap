//! Finds elements by name, ignoring accents and capitals.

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

/// Lowercase and without accents.
pub fn fold(text: &str) -> String {
    let mut folded = String::with_capacity(text.len());
    for c in text.chars().flat_map(char::to_lowercase) {
        match c {
            '\u{300}'..='\u{36f}' => {}
            '&' if folded.is_empty() => {}
            'à'..='å' | 'ā' | 'ă' | 'ą' | 'ǎ' => folded.push('a'),
            'æ' => folded.push_str("ae"),
            'ç' | 'ć' | 'ĉ' | 'ċ' | 'č' => folded.push('c'),
            'ď' | 'đ' | 'ð' => folded.push('d'),
            'è'..='ë' | 'ē' | 'ĕ' | 'ė' | 'ę' | 'ě' => folded.push('e'),
            'ĝ' | 'ğ' | 'ġ' | 'ģ' => folded.push('g'),
            'ĥ' | 'ħ' => folded.push('h'),
            'ì'..='ï' | 'ĩ' | 'ī' | 'ĭ' | 'į' | 'ı' => folded.push('i'),
            'ĵ' => folded.push('j'),
            'ķ' => folded.push('k'),
            'ĺ' | 'ļ' | 'ľ' | 'ł' => folded.push('l'),
            'ñ' | 'ń' | 'ņ' | 'ň' => folded.push('n'),
            'ò'..='ö' | 'ø' | 'ō' | 'ŏ' | 'ő' => folded.push('o'),
            'œ' => folded.push_str("oe"),
            'ŕ' | 'ŗ' | 'ř' => folded.push('r'),
            'ś' | 'ŝ' | 'ş' | 'š' | 'ș' => folded.push('s'),
            'ß' => folded.push_str("ss"),
            'ţ' | 'ť' | 'ŧ' | 'ț' => folded.push('t'),
            'ù'..='ü' | 'ũ' | 'ū' | 'ŭ' | 'ů' | 'ű' | 'ų' => folded.push('u'),
            'ŵ' => folded.push('w'),
            'ý' | 'ÿ' | 'ŷ' => folded.push('y'),
            'ź' | 'ż' | 'ž' => folded.push('z'),
            c => folded.push(c),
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
            prop_assume!(!piece.starts_with('&') && !name.starts_with('&'));
            // A capital sigma lowers differently at the end of a word.
            prop_assume!(!name.contains('Σ'));
            prop_assert_eq!(matches(&piece, [name.as_str()]), [0]);
        }
    }
}
