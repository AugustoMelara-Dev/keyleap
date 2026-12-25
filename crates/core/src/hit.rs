//! Whose click it is: ours, or of something that is now on top.

use std::collections::HashMap;
use std::hash::Hash;

/// What to remember of each of these to know later that it is still the same
/// one: what is around it, level by level, until no other with its name has the
/// same. One with a name of its own needs nothing.
pub fn tell_apart<N: Hash + Eq, T: Hash + Eq>(
    names: &[N],
    levels: usize,
    look: impl Fn(usize, usize) -> T,
) -> Vec<Vec<T>> {
    let mut known: Vec<Vec<T>> = names.iter().map(|_| Vec::new()).collect();
    let mut alike: Vec<usize> = (0..names.len()).collect();
    for level in 0..=levels {
        let mut groups: HashMap<_, Vec<usize>> = HashMap::new();
        for &who in &alike {
            groups.entry((&names[who], &known[who])).or_default().push(who);
        }
        alike = groups.into_values().filter(|g| g.len() > 1).flatten().collect();
        if level < levels {
            for &who in &alike {
                known[who].push(look(who, level));
            }
        }
    }
    known
}

/// One element, from the one under the pointer to the ones around it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Layer {
    /// The element that showed the label.
    pub ours: bool,
    /// Around ours, with the same size: a click on it is a click on ours.
    pub wraps_ours: bool,
    /// Does something of its own when clicked, or has a label.
    pub control: bool,
    /// Takes nearly all of ours.
    pub fills: bool,
    /// It was there when the label showed, or it is called like ours.
    pub expected: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Under {
    Ours,
    Another,
    Unknown,
}

/// A mere part of our element, like the text of a link, takes its clicks for
/// it. A button on a card has a life of its own. One that fills the card is the
/// card with another name, unless it came after the label.
pub fn whose(layers: impl IntoIterator<Item = Layer>) -> Under {
    let mut through_a_control = false;
    for layer in layers {
        if layer.ours || (layer.wraps_ours && !through_a_control) {
            return Under::Ours;
        }
        if layer.control {
            if !layer.fills || !layer.expected {
                return Under::Another;
            }
            through_a_control = true;
        }
    }
    Under::Unknown
}

#[cfg(test)]
mod tests {
    use super::*;

    const TEXT: Layer = Layer {
        ours: false,
        wraps_ours: false,
        control: false,
        fills: false,
        expected: false,
    };
    const OURS: Layer = Layer { ours: true, ..TEXT };
    const WRAPPER: Layer = Layer {
        wraps_ours: true,
        fills: true,
        ..TEXT
    };
    const BUTTON: Layer = Layer {
        control: true,
        ..TEXT
    };

    #[test]
    fn it_looks_around_until_no_other_has_the_same() {
        // Two cards: "Edit" is beside both "Delete", and the person is above.
        let around = [["Edit", "Ana"], ["Edit", "Bob"], ["Edit", "Cid"], ["Name", "Cid"]];
        let found = tell_apart(&["Delete", "Delete", "Save", "Delete"], 2, |who, level| {
            around[who][level]
        });
        assert_eq!(
            found,
            [vec!["Edit", "Ana"], vec!["Edit", "Bob"], vec![], vec!["Name"]]
        );
    }

    #[test]
    fn the_text_of_a_link_is_the_link() {
        assert_eq!(whose([TEXT, OURS]), Under::Ours);
        assert_eq!(whose([TEXT, WRAPPER]), Under::Ours);
        assert_eq!(whose([TEXT, TEXT]), Under::Unknown);
    }

    #[test]
    fn a_small_button_on_a_card_is_not_the_card() {
        assert_eq!(whose([TEXT, BUTTON, OURS]), Under::Another);
    }

    #[test]
    fn a_button_that_fills_the_card_is_the_card_only_if_it_was_there() {
        let new = Layer {
            fills: true,
            ..BUTTON
        };
        let known = Layer {
            expected: true,
            ..new
        };
        assert_eq!(whose([known, OURS]), Under::Ours);
        assert_eq!(whose([new, OURS]), Under::Another);
    }

    /// Two slides, one on top of the other, inside the same box.
    #[test]
    fn what_was_under_ours_and_is_now_on_top_is_not_ours() {
        let slide = Layer {
            fills: true,
            expected: true,
            ..BUTTON
        };
        assert_eq!(whose([TEXT, slide, WRAPPER]), Under::Unknown);
    }
}
