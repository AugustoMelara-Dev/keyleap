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
/// key being pressed into another element's label. So a first batch that is not
/// the last one gets two letters from the start, and the next ones get what it
/// left. One is always kept, to grow from it when they are over.
#[derive(Debug, Clone)]
pub struct Labeler {
    alphabet: Vec<char>,
    /// Texts that no label uses or starts with, easiest first. `None` before
    /// the first batch.
    free: Option<Vec<String>>,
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
            free: None,
        })
    }

    /// Returns `count` new labels, easiest first. After a call with `last` set
    /// there is no room left and further calls return nothing.
    pub fn take(&mut self, count: usize, last: bool) -> Vec<String> {
        let letters = || self.alphabet.iter().map(char::to_string).collect();
        let mut free: Vec<String> = match self.free.take() {
            Some(free) => free,
            None if last => letters(),
            None => self.expand(&letters()),
        };
        let mut kept = None;
        if !last {
            if free.len() == 1 {
                free = self.expand(&free);
            }
            kept = free.pop();
        }
        let mut labels = self.grow(free, count);
        let mut rest = labels.split_off(count.min(labels.len()));
        rest.extend(kept);
        self.free = Some(if last { Vec::new() } else { rest });
        labels
    }

    /// Spreads the first letters: "sa, da, fa" before "ss, sa, sd".
    fn expand(&self, parents: &[String]) -> Vec<String> {
        let under = |letter: &char| {
            let letter = *letter;
            parents.iter().map(move |parent| format!("{parent}{letter}"))
        };
        self.alphabet.iter().flat_map(under).collect()
    }

    /// Walks a tree breadth first until it has at least `count` leaves.
    /// Expanding one trades a short label for several longer ones, so it
    /// starts with the hardest and keeps the easy ones for as long as possible.
    fn grow(&self, mut level: Vec<String>, count: usize) -> Vec<String> {
        let mut done: Vec<String> = Vec::new();
        loop {
            let missing = count.saturating_sub(done.len() + level.len());
            let gain = self.alphabet.len() - 1;
            let expand = missing.div_ceil(gain).min(level.len());
            let parents = level.split_off(level.len() - expand);
            done.append(&mut level);
            if parents.is_empty() {
                return done;
            }
            level = self.expand(&parents);
        }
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
    fn what_arrives_late_gets_two_letters_too() {
        let mut labeler = Labeler::new(DEFAULT_ALPHABET).unwrap();
        for (count, last) in [(20, false), (65, false), (13, false), (60, true)] {
            assert!(labeler.take(count, last).iter().all(|label| label.len() == 2));
        }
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
