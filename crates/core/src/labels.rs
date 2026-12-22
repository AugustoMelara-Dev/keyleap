//! Label texts: unique, prefix-free, as short as possible.

/// Letters under the resting fingers first, then the rest by reach.
pub const DEFAULT_ALPHABET: &str = "sadfjklewcmpgh";

/// Why an alphabet cannot be used.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AlphabetError {
    /// Fewer than three letters: labels would be too long to be of any use.
    TooShort,
    /// The same letter appears twice.
    Repeated(char),
    /// Only plain letters: other keys have other jobs or move between layouts.
    NotALetter(char),
}

/// Hands out labels that never change once they have been shown.
///
/// Elements can arrive in several batches: a browser answers with its toolbar
/// first and the page later. Renaming what is already on screen could turn the
/// key being pressed into another element's label, so each batch that is not
/// the last one leaves one branch of the tree unused and the next batch grows
/// from there.
#[derive(Debug, Clone)]
pub struct Labeler {
    alphabet: Vec<char>,
    branch: Option<String>,
}

impl Labeler {
    pub fn new(alphabet: &str) -> Result<Self, AlphabetError> {
        let letters: Vec<char> = alphabet.chars().collect();
        for (i, &letter) in letters.iter().enumerate() {
            if !letter.is_ascii_lowercase() {
                return Err(AlphabetError::NotALetter(letter));
            }
            if letters[..i].contains(&letter) {
                return Err(AlphabetError::Repeated(letter));
            }
        }
        if letters.len() < 3 {
            return Err(AlphabetError::TooShort);
        }
        Ok(Labeler {
            alphabet: letters,
            branch: Some(String::new()),
        })
    }

    /// Returns `count` new labels, easiest first. After a call with `last` set
    /// there is no room left and further calls return nothing.
    pub fn take(&mut self, count: usize, last: bool) -> Vec<String> {
        let Some(branch) = self.branch.take() else {
            return Vec::new();
        };
        let usable = if last {
            self.alphabet.len()
        } else {
            let hardest = self.alphabet[self.alphabet.len() - 1];
            self.branch = Some(format!("{branch}{hardest}"));
            self.alphabet.len() - 1
        };
        self.grow(&branch, usable, count)
    }

    /// Walks a tree breadth first. Expanding a leaf trades one short label for
    /// several longer ones, so it starts with the hardest letter and keeps the
    /// easy single letters for as long as possible.
    fn grow(&self, branch: &str, usable: usize, count: usize) -> Vec<String> {
        let mut done: Vec<String> = Vec::new();
        let mut level: Vec<String> = self.alphabet[..usable]
            .iter()
            .map(|letter| format!("{branch}{letter}"))
            .collect();
        loop {
            let missing = count.saturating_sub(done.len() + level.len());
            let gain = self.alphabet.len() - 1;
            let expand = missing.div_ceil(gain).min(level.len());
            let parents = level.split_off(level.len() - expand);
            done.append(&mut level);
            if parents.is_empty() {
                break;
            }
            // Spread the first letters: "sa, da, fa" before "ss, sa, sd".
            for letter in &self.alphabet {
                level.extend(parents.iter().map(|parent| format!("{parent}{letter}")));
            }
        }
        done.truncate(count);
        done
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    fn all(count: usize) -> Vec<String> {
        Labeler::new(DEFAULT_ALPHABET).unwrap().take(count, true)
    }

    #[test]
    fn few_targets_get_single_letters() {
        assert_eq!(all(5), ["s", "a", "d", "f", "j"]);
    }

    #[test]
    fn two_letters_cover_a_busy_screen() {
        let n = DEFAULT_ALPHABET.len();
        assert!(all(n * n).iter().all(|label| label.len() == 2));
        assert_eq!(all(n * n + 1).iter().map(String::len).max(), Some(3));
    }

    #[test]
    fn one_extra_target_costs_one_letter() {
        let labels = all(DEFAULT_ALPHABET.len() + 1);
        assert_eq!(
            labels.iter().filter(|label| label.len() == 1).count(),
            DEFAULT_ALPHABET.len() - 1
        );
    }

    #[test]
    fn rejects_unusable_alphabets() {
        assert_eq!(Labeler::new("ab").err(), Some(AlphabetError::TooShort));
        assert_eq!(Labeler::new("abca").err(), Some(AlphabetError::Repeated('a')));
        assert_eq!(Labeler::new("ab1").err(), Some(AlphabetError::NotALetter('1')));
    }

    #[test]
    fn nothing_left_after_the_last_batch() {
        let mut labeler = Labeler::new("abc").unwrap();
        labeler.take(2, true);
        assert!(labeler.take(1, true).is_empty());
    }

    proptest! {
        /// Property 2: no duplicates and no label that starts another, also
        /// between batches.
        #[test]
        fn labels_are_unique_and_prefix_free(
            size in 3usize..=26,
            batches in prop::collection::vec(0usize..250, 1..5),
        ) {
            let alphabet: String = ('a'..='z').take(size).collect();
            let mut labeler = Labeler::new(&alphabet).unwrap();
            let mut labels = Vec::new();
            for (i, &count) in batches.iter().enumerate() {
                let batch = labeler.take(count, i + 1 == batches.len());
                prop_assert_eq!(batch.len(), count);
                labels.extend(batch);
            }
            labels.sort();
            for pair in labels.windows(2) {
                prop_assert!(!pair[1].starts_with(&pair[0]), "{:?}", pair);
            }
        }
    }
}
