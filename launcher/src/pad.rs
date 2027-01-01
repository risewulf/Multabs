//! What is asked with a gamepad.

use gilrs::{Axis, Button, EventType, Gilrs};
use std::time::{Duration, Instant};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Press { Up, Down, Left, Right, Accept, Back, Options, Search, Before, After, Menu }

/// What the buttons look like.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Hand { Keyboard, Xbox, PlayStation }

/// How far a stick goes before it counts.
const FAR: f32 = 0.55;
const BEFORE_REPEAT: Duration = Duration::from_millis(380);
const REPEAT: Duration = Duration::from_millis(105);

/// Listens to every gamepad until `tell` returns false. Sleeps while nobody touches them.
pub fn listen(mut tell: impl FnMut(Press, Hand) -> bool) {
    let Ok(mut pads) = Gilrs::new() else { return };
    // The direction that is held, and when it counts again.
    let mut held: Option<(Press, Hand, Instant)> = None;
    let mut stick = (0.0f32, 0.0f32);
    loop {
        let wait = held.map(|(.., next)| next.saturating_duration_since(Instant::now()).max(Duration::from_millis(1)));
        let Some(event) = pads.next_event_blocking(wait) else {
            if let Some((press, hand, next)) = &mut held
                && *next <= Instant::now()
            {
                *next = Instant::now() + REPEAT;
                if !tell(*press, *hand) {
                    return;
                }
            }
            continue;
        };
        let sony = pads.connected_gamepad(event.id).is_some_and(|pad| pad.vendor_id() == Some(0x054c));
        let hand = if sony { Hand::PlayStation } else { Hand::Xbox };
        let press = match event.event {
            EventType::ButtonPressed(button, _) => press(button),
            EventType::ButtonReleased(button, _) => {
                if held.is_some_and(|(direction, ..)| press(button) == Some(direction)) {
                    held = None;
                }
                None
            }
            EventType::AxisChanged(axis @ (Axis::LeftStickX | Axis::LeftStickY), value, _) => {
                let before = direction(stick);
                if axis == Axis::LeftStickX { stick.0 = value } else { stick.1 = value }
                let now = direction(stick);
                if now == before {
                    continue;
                }
                held = None;
                now
            }
            EventType::Disconnected => {
                (held, stick) = (None, (0.0, 0.0));
                None
            }
            _ => None,
        };
        if let Some(press) = press {
            if matches!(press, Press::Up | Press::Down | Press::Left | Press::Right) {
                held = Some((press, hand, Instant::now() + BEFORE_REPEAT));
            }
            if !tell(press, hand) {
                return;
            }
        }
    }
}

fn press(button: Button) -> Option<Press> {
    Some(match button {
        Button::DPadUp => Press::Up,
        Button::DPadDown => Press::Down,
        Button::DPadLeft => Press::Left,
        Button::DPadRight => Press::Right,
        Button::South => Press::Accept,
        Button::East => Press::Back,
        Button::West => Press::Options,
        Button::North => Press::Search,
        Button::LeftTrigger => Press::Before,
        Button::RightTrigger => Press::After,
        Button::Start => Press::Menu,
        _ => return None,
    })
}

/// Where a stick points to, if far enough.
fn direction((x, y): (f32, f32)) -> Option<Press> {
    if x.abs().max(y.abs()) < FAR {
        None
    } else if x.abs() > y.abs() {
        Some(if x > 0.0 { Press::Right } else { Press::Left })
    } else {
        Some(if y > 0.0 { Press::Up } else { Press::Down })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_stick_points_one_way() {
        assert_eq!(direction((0.2, -0.3)), None);
        assert_eq!(direction((0.9, 0.5)), Some(Press::Right));
        assert_eq!(direction((-0.7, 0.1)), Some(Press::Left));
        assert_eq!(direction((0.3, 0.8)), Some(Press::Up));
        assert_eq!(direction((0.0, -1.0)), Some(Press::Down));
    }
}
