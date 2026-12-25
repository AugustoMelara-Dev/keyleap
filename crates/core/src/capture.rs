//! Decides, key by key, whether the app below gets to see it.
//!
//! This runs inside the keyboard hook, so it only compares and stores. The hook
//! exists from `start` until `is_idle` says so.

use std::collections::BTreeSet;

/// Longest time the tail of a capture may last once labels are gone.
pub const TAIL_LIMIT_MS: u64 = 1500;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Verdict {
    /// The app below receives the key.
    Pass,
    /// Nobody else sees it. `fresh` is false for auto-repeat and releases.
    Swallow { fresh: bool },
}

/// Which keys are held, and who saw them go down.
///
/// A key belongs to whoever saw it pressed. The app that saw Ctrl go down must
/// see it come up, or it stays stuck there; the app that never saw `s` go down
/// must not receive its repeats once the labels disappear.
#[derive(Debug, Default)]
pub struct Capture {
    active: bool,
    ours: BTreeSet<u32>,
    held_before: BTreeSet<u32>,
    tail_ends: u64,
}

impl Capture {
    /// Labels are about to appear. `held` are the keys down right now.
    pub fn start(&mut self, held: impl IntoIterator<Item = u32>) {
        self.active = true;
        self.held_before = held.into_iter().collect();
    }

    /// Labels are gone. New presses pass from this instant on.
    pub fn stop(&mut self, now: u64) {
        self.active = false;
        self.tail_ends = now + TAIL_LIMIT_MS;
    }

    /// The hook is gone: from here on the app below sees every key, also the
    /// repeats of one it did not see go down.
    pub fn forget(&mut self) {
        self.ours.clear();
    }

    /// The hook can be removed.
    pub fn is_idle(&self, now: u64) -> bool {
        !self.active && (self.ours.is_empty() || now >= self.tail_ends)
    }

    /// A key that just went down is for us, though labels are gone. Not one
    /// that the app below saw go down before.
    pub fn take(&mut self, key: u32) -> bool {
        !self.held_before.contains(&key) && self.ours.insert(key)
    }

    /// Down right now, whoever saw it go down.
    pub fn holds(&self, key: u32) -> bool {
        self.ours.contains(&key) || self.held_before.contains(&key)
    }

    pub fn is_active(&self) -> bool {
        self.active
    }

    pub fn key_down(&mut self, key: u32, now: u64) -> Verdict {
        if self.active {
            if self.held_before.contains(&key) {
                return Verdict::Swallow { fresh: false };
            }
            return Verdict::Swallow {
                fresh: self.ours.insert(key),
            };
        }
        if self.ours.contains(&key) && now < self.tail_ends {
            return Verdict::Swallow { fresh: false };
        }
        self.ours.remove(&key);
        Verdict::Pass
    }

    pub fn key_up(&mut self, key: u32) -> Verdict {
        self.held_before.remove(&key);
        if self.ours.remove(&key) {
            Verdict::Swallow { fresh: false }
        } else {
            Verdict::Pass
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    const CTRL: u32 = 0x11;
    const S: u32 = 0x53;

    #[test]
    fn the_app_that_saw_ctrl_down_sees_it_up() {
        let mut capture = Capture::default();
        capture.start([CTRL]);
        assert_eq!(capture.key_down(CTRL, 0), Verdict::Swallow { fresh: false });
        assert_eq!(capture.key_up(CTRL), Verdict::Pass);
    }

    #[test]
    fn holding_the_last_letter_does_not_type_it_below() {
        let mut capture = Capture::default();
        capture.start([]);
        assert_eq!(capture.key_down(S, 0), Verdict::Swallow { fresh: true });
        capture.stop(10);
        assert_eq!(capture.key_down(S, 500), Verdict::Swallow { fresh: false });
        assert!(!capture.is_idle(500));
        assert_eq!(capture.key_up(S), Verdict::Swallow { fresh: false });
        assert!(capture.is_idle(500));
        assert_eq!(capture.key_down(S, 600), Verdict::Pass);
    }

    #[test]
    fn a_lost_release_cannot_keep_the_hook_alive() {
        let mut capture = Capture::default();
        capture.start([]);
        capture.key_down(S, 0);
        capture.stop(0);
        assert!(capture.is_idle(TAIL_LIMIT_MS));
        assert_eq!(capture.key_down(S, TAIL_LIMIT_MS), Verdict::Pass);
    }

    proptest! {
        /// Properties 3, 4, 5 and 7 against a keyboard that behaves like one:
        /// no press goes through while active, no fresh press is captured while
        /// inactive, every key the app saw go down it also sees come up.
        #[test]
        fn keys_belong_to_whoever_saw_them_pressed(
            steps in prop::collection::vec((0u32..8, 0u64..400), 1..120)
        ) {
            let mut capture = Capture::default();
            let mut held = BTreeSet::new();
            let mut app_sees_held = BTreeSet::new();
            let mut now = 0;
            for (step, wait) in steps {
                now += wait;
                match step {
                    6 => capture.start(held.iter().copied()),
                    7 => capture.stop(now),
                    key => {
                        let release = held.contains(&key) && !wait.is_multiple_of(3);
                        if release {
                            held.remove(&key);
                            let passed = capture.key_up(key) == Verdict::Pass;
                            prop_assert!(passed || !app_sees_held.contains(&key), "stuck key");
                            app_sees_held.remove(&key);
                        } else {
                            let new = held.insert(key);
                            match capture.key_down(key, now) {
                                Verdict::Pass => {
                                    prop_assert!(!capture.is_active(), "leaked");
                                    app_sees_held.insert(key);
                                }
                                Verdict::Swallow { fresh } => {
                                    prop_assert!(capture.is_active() || !new, "stolen");
                                    prop_assert!(!fresh || new);
                                }
                            }
                        }
                    }
                }
                if !capture.is_active() && held.is_empty() {
                    prop_assert!(capture.is_idle(now), "hook outlived its reason");
                }
            }
            capture.stop(now);
            prop_assert!(capture.is_idle(now + TAIL_LIMIT_MS));
        }
    }
}
