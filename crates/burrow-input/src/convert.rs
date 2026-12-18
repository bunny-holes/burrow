//! The domain's input, edges and errors, and jeopseon's. Both name a key by its USB HID usage, so a key passes through
//! as it is; what is left is the shape of the events.

use burrow_app::port::{input_capture, input_emulation};
use burrow_domain::{
    Along, Button, Edge, Gesture, GesturePhase, Input, KeyCode, Press, SystemMotion,
};
use jeopseon::input::{self as jeop, Permission};

/// What the capture told, as the port's event. `None` for what the port has no word for.
pub(crate) fn told(event: jeop::Event) -> Option<input_capture::Event> {
    Some(match event {
        jeop::Event::Crossed { edge, along } => input_capture::Event::Crossed {
            edge: edge_of(edge),
            along: along_of(along),
        },
        jeop::Event::Reached { edge, along } => input_capture::Event::Reached {
            edge: edge_of(edge),
            along: along_of(along),
        },
        jeop::Event::Input(input) => input_capture::Event::Input(captured(input)?),
        jeop::Event::Released => input_capture::Event::Released,
        jeop::Event::OwnInput => input_capture::Event::OwnInput,
        _ => return None,
    })
}

/// What the user did, as the domain has it. `None` for what the domain has no word for.
fn captured(input: jeop::Input) -> Option<Input> {
    Some(match input {
        jeop::Input::Gesture(step) => Input::Gesture(gesture_of(step)?),
        jeop::Input::Motion { dx, dy } => Input::Motion { dx, dy },
        jeop::Input::ButtonDown(button) => Input::Button {
            button: button_of(button)?,
            press: Press::Down,
        },
        jeop::Input::ButtonUp(button) => Input::Button {
            button: button_of(button)?,
            press: Press::Up,
        },
        jeop::Input::KeyDown { key, repeat: false } => Input::Key {
            key: key_of(key)?,
            press: Press::Down,
        },
        jeop::Input::KeyDown { key, repeat: true } => Input::KeyRepeat { key: key_of(key)? },
        jeop::Input::KeyUp(key) => Input::Key {
            key: key_of(key)?,
            press: Press::Up,
        },
        jeop::Input::Wheel { dx, dy } => Input::Wheel { dx, dy },
        jeop::Input::Scroll { dx, dy } => Input::Scroll { dx, dy },
    })
}

/// `input` as jeopseon's emulator takes it. `None` for a key jeopseon has no usage for, which the domain never makes.
pub(crate) fn to_put_in(input: Input) -> Option<jeop::Input> {
    Some(match input {
        Input::Gesture(step) => jeop::Input::Gesture(gesture_to(step)),
        Input::Motion { dx, dy } => jeop::Input::Motion { dx, dy },
        Input::Button {
            button,
            press: Press::Down,
        } => jeop::Input::ButtonDown(button_to(button)),
        Input::Button {
            button,
            press: Press::Up,
        } => jeop::Input::ButtonUp(button_to(button)),
        Input::Key {
            key,
            press: Press::Down,
        } => jeop::Input::KeyDown {
            key: key_to(key)?,
            repeat: false,
        },
        Input::KeyRepeat { key } => jeop::Input::KeyDown {
            key: key_to(key)?,
            repeat: true,
        },
        Input::Key {
            key,
            press: Press::Up,
        } => jeop::Input::KeyUp(key_to(key)?),
        Input::Wheel { dx, dy } => jeop::Input::Wheel { dx, dy },
        Input::Scroll { dx, dy } => jeop::Input::Scroll { dx, dy },
    })
}

fn phase_of(phase: jeop::Phase) -> Option<GesturePhase> {
    Some(match phase {
        jeop::Phase::Began => GesturePhase::Began,
        jeop::Phase::Changed => GesturePhase::Changed,
        jeop::Phase::Ended => GesturePhase::Ended,
        jeop::Phase::Cancelled => GesturePhase::Cancelled,
        _ => return None,
    })
}

fn phase_to(phase: GesturePhase) -> jeop::Phase {
    match phase {
        GesturePhase::Began => jeop::Phase::Began,
        GesturePhase::Changed => jeop::Phase::Changed,
        GesturePhase::Ended => jeop::Phase::Ended,
        GesturePhase::Cancelled => jeop::Phase::Cancelled,
    }
}

fn gesture_of(step: jeop::Gesture) -> Option<Gesture> {
    Some(match step {
        jeop::Gesture::System {
            motion,
            phase,
            progress,
            velocity,
        } => Gesture::System {
            motion: match motion {
                jeop::SystemMotion::Horizontal => SystemMotion::Horizontal,
                jeop::SystemMotion::Vertical => SystemMotion::Vertical,
                jeop::SystemMotion::Pinch => SystemMotion::Pinch,
                _ => return None,
            },
            phase: phase_of(phase)?,
            progress,
            velocity,
        },
        jeop::Gesture::Magnify { phase, delta } => Gesture::Magnify {
            phase: phase_of(phase)?,
            delta,
        },
        jeop::Gesture::Rotate { phase, degrees } => Gesture::Rotate {
            phase: phase_of(phase)?,
            degrees,
        },
        jeop::Gesture::SmartZoom => Gesture::SmartZoom,
        _ => return None,
    })
}

fn gesture_to(step: Gesture) -> jeop::Gesture {
    match step {
        Gesture::System {
            motion,
            phase,
            progress,
            velocity,
        } => jeop::Gesture::System {
            motion: match motion {
                SystemMotion::Horizontal => jeop::SystemMotion::Horizontal,
                SystemMotion::Vertical => jeop::SystemMotion::Vertical,
                SystemMotion::Pinch => jeop::SystemMotion::Pinch,
            },
            phase: phase_to(phase),
            progress,
            velocity,
        },
        Gesture::Magnify { phase, delta } => jeop::Gesture::Magnify {
            phase: phase_to(phase),
            delta,
        },
        Gesture::Rotate { phase, degrees } => jeop::Gesture::Rotate {
            phase: phase_to(phase),
            degrees,
        },
        Gesture::SmartZoom => jeop::Gesture::SmartZoom,
    }
}

fn key_of(key: jeop::Key) -> Option<KeyCode> {
    KeyCode::from_usage(key.usage())
}

fn key_to(key: KeyCode) -> Option<jeop::Key> {
    jeop::Key::from_usage(key.usage())
}

fn button_of(button: jeop::Button) -> Option<Button> {
    Some(match button {
        jeop::Button::Left => Button::Left,
        jeop::Button::Right => Button::Right,
        jeop::Button::Middle => Button::Middle,
        jeop::Button::Back => Button::Back,
        jeop::Button::Forward => Button::Forward,
        _ => return None,
    })
}

fn button_to(button: Button) -> jeop::Button {
    match button {
        Button::Left => jeop::Button::Left,
        Button::Right => jeop::Button::Right,
        Button::Middle => jeop::Button::Middle,
        Button::Back => jeop::Button::Back,
        Button::Forward => jeop::Button::Forward,
    }
}

pub(crate) fn edges_to_watch(edges: &[Edge]) -> Vec<jeop::Edge> {
    edges.iter().copied().map(edge_to).collect()
}

/// jeopseon measures along an edge as the domain does, from 0 to 1, and never says a number that is not finite; were
/// it to, the middle is as good a place as any.
fn along_of(along: f64) -> Along {
    Along::new(along).unwrap_or(Along::MIDDLE)
}

pub(crate) fn edge_to(edge: Edge) -> jeop::Edge {
    match edge {
        Edge::Left => jeop::Edge::Left,
        Edge::Right => jeop::Edge::Right,
        Edge::Top => jeop::Edge::Top,
        Edge::Bottom => jeop::Edge::Bottom,
    }
}

fn edge_of(edge: jeop::Edge) -> Edge {
    match edge {
        jeop::Edge::Left => Edge::Left,
        jeop::Edge::Right => Edge::Right,
        jeop::Edge::Top => Edge::Top,
        jeop::Edge::Bottom => Edge::Bottom,
    }
}

pub(crate) fn capture_error(error: &jeop::Error) -> input_capture::Error {
    match error {
        jeop::Error::Permission(permission) => {
            input_capture::Error::PermissionNeeded(where_to_allow(*permission))
        }
        other => input_capture::Error::Failed(other.to_string()),
    }
}

pub(crate) fn emulation_error(error: &jeop::Error) -> input_emulation::Error {
    match error {
        jeop::Error::Permission(permission) => {
            input_emulation::Error::PermissionNeeded(where_to_allow(*permission))
        }
        other => input_emulation::Error::Failed(other.to_string()),
    }
}

pub(crate) fn where_to_allow(permission: Permission) -> String {
    match setting(permission) {
        Some(setting) => {
            format!("allow Burrow in System Settings › Privacy & Security › {setting}")
        }
        None => "allow Burrow in System Settings › Privacy & Security".to_owned(),
    }
}

/// The name System Settings › Privacy & Security gives `permission`.
pub(crate) fn setting(permission: Permission) -> Option<&'static str> {
    match permission {
        Permission::Accessibility => Some("Accessibility"),
        Permission::InputMonitoring => Some("Input Monitoring"),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const EDGES: [(Edge, jeop::Edge); 4] = [
        (Edge::Left, jeop::Edge::Left),
        (Edge::Right, jeop::Edge::Right),
        (Edge::Top, jeop::Edge::Top),
        (Edge::Bottom, jeop::Edge::Bottom),
    ];

    fn key(usage: u16) -> KeyCode {
        KeyCode::from_usage(usage).expect("a test key is on the keyboard page")
    }

    /// Each kind of input, each button, both presses, and a key from each end of the keyboard page.
    fn every_input() -> Vec<Input> {
        let mut inputs = vec![
            Input::Motion { dx: 3.5, dy: -1.0 },
            Input::Wheel { dx: 0, dy: -120 },
            Input::Scroll { dx: 4.0, dy: -12.5 },
        ];
        inputs.push(Input::Gesture(Gesture::SmartZoom));
        for phase in [
            GesturePhase::Began,
            GesturePhase::Changed,
            GesturePhase::Ended,
            GesturePhase::Cancelled,
        ] {
            for motion in [
                SystemMotion::Horizontal,
                SystemMotion::Vertical,
                SystemMotion::Pinch,
            ] {
                inputs.push(Input::Gesture(Gesture::System {
                    motion,
                    phase,
                    progress: -0.75,
                    velocity: 2.25,
                }));
            }
            inputs.push(Input::Gesture(Gesture::Magnify {
                phase,
                delta: -0.125,
            }));
            inputs.push(Input::Gesture(Gesture::Rotate {
                phase,
                degrees: 12.5,
            }));
        }
        for button in [
            Button::Left,
            Button::Right,
            Button::Middle,
            Button::Back,
            Button::Forward,
        ] {
            for press in [Press::Down, Press::Up] {
                inputs.push(Input::Button { button, press });
            }
        }
        for key in [key(0x04), key(0xA4), key(0xB0), key(0xE7)] {
            inputs.push(Input::Key {
                key,
                press: Press::Down,
            });
            inputs.push(Input::KeyRepeat { key });
            inputs.push(Input::Key {
                key,
                press: Press::Up,
            });
        }
        inputs
    }

    #[test]
    fn every_input_goes_to_jeopseon_and_comes_back_as_it_was() {
        for input in every_input() {
            let put_in = to_put_in(input).expect("every key the domain has, jeopseon has");

            assert_eq!(captured(put_in), Some(input), "{input:?}");
        }
    }

    #[test]
    fn a_swipe_keeps_its_direction_progress_and_release_speed() {
        let swipe = jeop::Input::Gesture(jeop::Gesture::System {
            motion: jeop::SystemMotion::Vertical,
            phase: jeop::Phase::Ended,
            progress: -0.5,
            velocity: -2.75,
        });
        let input = Input::Gesture(Gesture::System {
            motion: SystemMotion::Vertical,
            phase: GesturePhase::Ended,
            progress: -0.5,
            velocity: -2.75,
        });
        assert_eq!(
            told(jeop::Event::Input(swipe)),
            Some(input_capture::Event::Input(input))
        );
        assert_eq!(to_put_in(input), Some(swipe));
    }

    #[test]
    fn a_key_keeps_its_usage_and_a_repeat_is_a_down_marked_so() {
        assert_eq!(
            to_put_in(Input::KeyRepeat { key: key(0x17) }),
            Some(jeop::Input::KeyDown {
                key: jeop::Key::from_usage(0x17).expect("0x17 is a key"),
                repeat: true,
            })
        );
        assert_eq!(
            to_put_in(Input::Key {
                key: KeyCode::LEFT_META,
                press: Press::Up,
            }),
            Some(jeop::Input::KeyUp(
                jeop::Key::from_usage(0xE3).expect("0xE3 is a key")
            ))
        );
    }

    #[test]
    fn each_edge_is_jeopseons_edge_of_that_side() {
        for (ours, theirs) in EDGES {
            assert_eq!(edge_to(ours), theirs);
            assert_eq!(edge_of(theirs), ours);
        }
        assert_eq!(
            edges_to_watch(&[Edge::Top, Edge::Left]),
            [jeop::Edge::Top, jeop::Edge::Left]
        );
    }

    #[test]
    fn each_thing_the_capture_tells_is_the_ports_event() {
        let a = jeop::Key::from_usage(0x04).expect("0x04 is a key");

        assert_eq!(
            told(jeop::Event::Crossed {
                edge: jeop::Edge::Right,
                along: 0.25
            }),
            Some(input_capture::Event::Crossed {
                edge: Edge::Right,
                along: Along::new(0.25).expect("a fraction")
            })
        );
        assert_eq!(
            told(jeop::Event::Reached {
                edge: jeop::Edge::Top,
                along: f64::NAN
            }),
            Some(input_capture::Event::Reached {
                edge: Edge::Top,
                along: Along::MIDDLE
            })
        );
        assert_eq!(
            told(jeop::Event::Input(jeop::Input::KeyUp(a))),
            Some(input_capture::Event::Input(Input::Key {
                key: key(0x04),
                press: Press::Up,
            }))
        );
        assert_eq!(
            told(jeop::Event::Released),
            Some(input_capture::Event::Released)
        );
        assert_eq!(
            told(jeop::Event::OwnInput),
            Some(input_capture::Event::OwnInput)
        );
    }

    #[test]
    fn a_missing_permission_says_where_to_allow_it_and_the_rest_failed() {
        assert_eq!(
            capture_error(&jeop::Error::Permission(Permission::InputMonitoring)),
            input_capture::Error::PermissionNeeded(
                "allow Burrow in System Settings › Privacy & Security › Input Monitoring"
                    .to_owned()
            )
        );
        assert_eq!(
            emulation_error(&jeop::Error::Permission(Permission::Accessibility)),
            input_emulation::Error::PermissionNeeded(
                "allow Burrow in System Settings › Privacy & Security › Accessibility".to_owned()
            )
        );
        assert!(matches!(
            capture_error(&jeop::Error::Unsupported("only on macOS and Windows")),
            input_capture::Error::Failed(_)
        ));
        assert!(matches!(
            emulation_error(&jeop::Error::Failed("no thread".to_owned())),
            input_emulation::Error::Failed(_)
        ));
    }
}
