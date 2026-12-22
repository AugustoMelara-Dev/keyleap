//! Label texts: unique, prefix-free, as short as possible.

/// Letters under the resting fingers first, then the rest by reach.
pub const DEFAULT_ALPHABET: &str = "sadfjklewcmpgh";

/// Why an alphabet cannot be used.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AlphabetError {
    /// Fewer than two letters: labels would never end.
    TooShort,
    /// The same letter appears twice.
    Repeated(char),
}

/// Returns `count` labels in order of ease: the first ones are the shortest.
///
/// No label is equal to another or the beginning of another, so the moment the
/// typed text matches a label there is nothing left to disambiguate.
pub fn generate(alphabet: &[char], count: usize) -> Result<Vec<String>, AlphabetError> {
    if alphabet.len() < 2 {
        return Err(AlphabetError::TooShort);
    }
    for (i, letter) in alphabet.iter().enumerate() {
        if alphabet[..i].contains(letter) {
            return Err(AlphabetError::Repeated(*letter));
        }
    }

    // Walk a tree breadth first. Expanding a leaf trades one short label for
    // `alphabet.len()` longer ones, so expand from the hardest letter backwards
    // and keep the easy single letters for as long as possible.
    let mut leaves: Vec<String> = alphabet.iter().map(char::to_string).collect();
    while leaves.len() < count {
        let shortest = leaves.iter().map(|l| l.chars().count()).min().unwrap_or(1);
        let at = leaves
            .iter()
            .rposition(|l| l.chars().count() == shortest)
            .unwrap_or(0);
        let prefix = leaves.remove(at);
        leaves.extend(alphabet.iter().map(|letter| format!("{prefix}{letter}")));
    }
    leaves.sort_by_key(|l| l.chars().count());
    leaves.truncate(count);
    Ok(leaves)
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    fn letters(s: &str) -> Vec<char> {
        s.chars().collect()
    }

    #[test]
    fn few_targets_get_single_letters() {
        let labels = generate(&letters(DEFAULT_ALPHABET), 5).unwrap();
        assert_eq!(labels, ["s", "a", "d", "f", "j"]);
    }

    #[test]
    fn two_letters_cover_a_busy_screen() {
        let n = DEFAULT_ALPHABET.len();
        let labels = generate(&letters(DEFAULT_ALPHABET), n * n).unwrap();
        assert!(labels.iter().all(|l| l.len() == 2));
    }

    #[test]
    fn rejects_unusable_alphabets() {
        assert_eq!(generate(&['a'], 3), Err(AlphabetError::TooShort));
        assert_eq!(generate(&['a', 'b', 'a'], 3), Err(AlphabetError::Repeated('a')));
    }

    proptest! {
        /// Property 2: no duplicates, no label that starts another.
        #[test]
        fn labels_are_unique_and_prefix_free(size in 2usize..26, count in 0usize..700) {
            let alphabet: Vec<char> = ('a'..='z').take(size).collect();
            let mut labels = generate(&alphabet, count).unwrap();
            prop_assert_eq!(labels.len(), count);
            labels.sort();
            for pair in labels.windows(2) {
                prop_assert!(!pair[1].starts_with(&pair[0]), "{:?}", pair);
            }
        }
    }
}
