//! Which key moves the chosen panel, where to and how much.

use super::{Amount::*, Direction::*, Effect};
use crate::keys::{Code, Key};
use crate::target::TargetId;

pub(super) fn scroll_key(target: TargetId, key: Key) -> Option<Effect> {
    let (direction, amount) = match key.code {
        Code::Letter('j') | Code::Down => (Down, Line),
        Code::Letter('k') | Code::Up => (Up, Line),
        Code::Letter('h') | Code::Left => (Left, Line),
        Code::Letter('l') | Code::Right => (Right, Line),
        Code::Letter('d') | Code::PageDown | Code::Space => (Down, HalfPage),
        Code::Letter('u') | Code::PageUp => (Up, HalfPage),
        Code::Letter('g') if key.modifiers.shift => (Down, ToEnd),
        Code::Letter('g') | Code::Home => (Up, ToEnd),
        Code::End => (Down, ToEnd),
        _ => return None,
    };
    Some(Effect::Scroll {
        target,
        direction,
        amount,
    })
}
