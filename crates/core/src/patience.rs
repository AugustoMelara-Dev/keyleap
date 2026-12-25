//! After a click, a menu of its own gets labels without asking. One that the
//! person opened by hand meanwhile must not: the next keys are for it.

/// Letting go of the last letter and its modifiers takes this long at most.
const HANDS_OFF_MS: u64 = 400;
/// The letter and two modifiers coming up.
const RELEASES: u32 = 3;

/// Watches when the last input happened. Never which.
pub struct Patience {
    since: u64,
    last: Option<u32>,
    changes: u32,
}

impl Patience {
    pub fn new(now: u64) -> Self {
        Patience {
            since: now,
            last: None,
            changes: 0,
        }
    }

    /// `last_input` is the time that Windows gives for it. False as soon as the
    /// person is doing something else.
    pub fn still_waits(&mut self, now: u64, last_input: u32) -> bool {
        let changed = self.last.is_some_and(|last| last != last_input);
        self.last = Some(last_input);
        if changed {
            let early = now.saturating_sub(self.since) <= HANDS_OFF_MS;
            self.changes += if early { 1 } else { RELEASES + 1 };
        }
        self.changes <= RELEASES
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn letting_go_of_the_keys_of_the_click_is_not_doing_something_else() {
        let mut patience = Patience::new(1000);
        for (now, input) in [
            (1025, 7),
            (1050, 7),
            (1100, 9),
            (1200, 12),
            (1300, 15),
            (2900, 15),
        ] {
            assert!(patience.still_waits(now, input), "at {now}");
        }
    }

    #[test]
    fn a_key_or_the_mouse_later_ends_the_wait_for_good() {
        let mut patience = Patience::new(1000);
        assert!(patience.still_waits(1025, 7));
        assert!(!patience.still_waits(1600, 8));
        assert!(!patience.still_waits(1625, 8));
    }

    #[test]
    fn typing_right_after_the_click_ends_it_too() {
        let mut patience = Patience::new(0);
        let waits: Vec<bool> = (0..6)
            .map(|i| patience.still_waits(25 * u64::from(i), i))
            .collect();
        assert_eq!(waits, [true, true, true, true, false, false]);
    }
}
