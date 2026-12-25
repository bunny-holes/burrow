use std::time::Duration;

use burrow_app::port::remote_screen::{Password, ScreenInput, SignIn};
use burrow_app::remote_screen::{Msg, Snapshot, Stage};
use burrow_domain::{Button, Press, ScreenSize};
use saseon::WindowExt as _;
use saseon::button::Button as ActionButton;
use saseon::input::{InputEvent, InputState};
use saseon::keys::pressed_key;
use saseon::live_picture::{LivePicture, LivePictureState};
use saseon::prelude::FluentBuilder as _;
use saseon::scroll::ScrollableElement as _;
use saseon::theme::Theme;
use saseon::{
    Anchor, AnyElement, App, AppContext as _, ClickEvent, Context, Entity, FocusHandle,
    InteractiveElement, IntoElement, KeyUpEvent, KeystrokeEvent, ModifiersChangedEvent,
    MouseDownEvent, MouseMoveEvent, MouseUpEvent, ParentElement, Pixels, Point, Render, Role,
    ScrollEvent, StatefulInteractiveElement as _, Styled, Subscription, Task, WeakEntity, Window,
    canvas, div, px,
};

use super::sign_in_view::{SignInActions, SignInView};
use super::strip_view::{StripActions, StripView};
use super::told::told;
use crate::pages::remote_screen::api;
use crate::pages::remote_screen::lib::{ModifiersDown, Wheel, button_of, key_of};
use crate::pages::remote_screen::model::Shown;

#[cfg(test)]
mod tests;

/// How long the button says that Ctrl+Alt+Del was sent.
const SENT_FOR: Duration = Duration::from_millis(1400);

/// The four left modifiers, as the keyboard here names them.
const GIVE_BACK: [&str; 4] = if cfg!(target_os = "macos") {
    ["Control", "Shift", "Option", "Command"]
} else {
    ["Ctrl", "Shift", "Alt", "Windows"]
};

/// The window with the screen of another computer. It draws the last snapshot of its core and tells it what the user does;
/// whether a screen opens, and what goes there, the core decides. The password is in its field until it is sent, and
/// nowhere else.
pub(crate) struct RemoteScreen {
    snapshot: Snapshot,
    picture: Entity<LivePictureState>,
    shown: Shown,
    user: Entity<InputState>,
    password: Entity<InputState>,
    /// The screen itself: the keyboard types there while it has the focus.
    screen_focus: FocusHandle,
    /// The strip's button, where the keyboard goes when it leaves the screen.
    strip_focus: FocusHandle,
    fit: bool,
    /// How to get the keyboard back is said over the screen, and the user has not answered it yet.
    telling: bool,
    /// Ends what the button says of Ctrl+Alt+Del.
    sent: Option<Task<()>>,
    /// Whether the keyboard types on the screen, as the core was told last.
    typing: bool,
    /// The room for the screen that the core was told last.
    room: Option<ScreenSize>,
    modifiers: ModifiersDown,
    wheel: Wheel,
    /// The buttons that went down on the screen: they are followed until they come up, wherever the pointer goes.
    pressed: Vec<Button>,
    to_core: Box<dyn Fn(Msg)>,
    _subscriptions: Vec<Subscription>,
}

/// Set once the app has said how to get the keyboard back.
struct Told;

impl saseon::Global for Told {}

impl RemoteScreen {
    /// A window that shows `snapshot`, the first its core gave.
    pub(crate) fn new(
        snapshot: Snapshot,
        to_core: impl Fn(Msg) + 'static,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let user = cx.new(|cx| InputState::new(window, cx).placeholder("name or e-mail address"));
        let password = cx.new(|cx| InputState::new(window, cx).masked(true));
        user.update(cx, |user, cx| user.focus(window, cx));
        let screen_focus = cx.focus_handle();
        let subscriptions = vec![
            cx.subscribe_in(
                &user,
                window,
                |screen, _, event: &InputEvent, window, cx| {
                    if matches!(event, InputEvent::PressEnter { .. }) {
                        screen
                            .password
                            .update(cx, |password, cx| password.focus(window, cx));
                    }
                },
            ),
            cx.subscribe_in(
                &password,
                window,
                |screen, _, event: &InputEvent, window, cx| {
                    if matches!(event, InputEvent::PressEnter { .. }) {
                        screen.sign_in(window, cx);
                    }
                },
            ),
            cx.on_focus(&screen_focus, window, |screen, window, cx| {
                screen.set_typing(window.is_window_active(), cx);
            }),
            cx.on_blur(&screen_focus, window, |screen, _, cx| {
                screen.set_typing(false, cx);
            }),
            cx.observe_window_activation(window, |screen, window, cx| {
                let is_there = screen.screen_focus.is_focused(window);
                screen.set_typing(is_there && window.is_window_active(), cx);
            }),
            // Before the app's own keys: while the keyboard types there, a shortcut is one there too.
            Self::take_keys(window, cx),
            cx.on_release(|screen, _| (screen.to_core)(Msg::Close)),
        ];
        Self {
            snapshot,
            picture: cx.new(|cx| LivePictureState::new(window, cx)),
            shown: Shown::default(),
            user,
            password,
            screen_focus,
            strip_focus: cx.focus_handle(),
            fit: true,
            telling: false,
            sent: None,
            typing: false,
            room: None,
            modifiers: ModifiersDown::default(),
            wheel: Wheel::default(),
            pressed: Vec::new(),
            to_core: Box::new(to_core),
            _subscriptions: subscriptions,
        }
    }

    fn take_keys(window: &Window, cx: &mut Context<Self>) -> Subscription {
        let this = cx.weak_entity();
        let own = window.window_handle();
        cx.intercept_keystrokes(move |event: &KeystrokeEvent, window, cx| {
            if window.window_handle() != own {
                return;
            }
            let taken = this.update(cx, |screen, _| {
                let is_there = screen.screen_focus.is_focused(window);
                if is_there && let Some(key) = key_of(&event.keystroke, pressed_key()) {
                    screen.put_in(ScreenInput::Key {
                        key,
                        press: Press::Down,
                    });
                }
                is_there
            });
            if taken.unwrap_or(false) {
                cx.stop_propagation();
            }
        })
    }

    pub(crate) fn show(&mut self, snapshot: Snapshot, window: &mut Window, cx: &mut Context<Self>) {
        let was = std::mem::replace(&mut self.snapshot, snapshot);
        let had_screen = matches!(was.stage, Stage::Shown { .. });
        if let Stage::Shown { picture, pointer } = &self.snapshot.stage {
            let drawn = self.shown.picture(picture);
            let pointer = self.shown.pointer(pointer);
            self.picture.update(cx, |state, cx| {
                state.show(drawn, cx);
                state.set_pointer(pointer, cx);
            });
            if !had_screen {
                self.screen_focus.focus(window, cx);
                self.tell(window, cx);
            }
        } else if had_screen {
            self.shown = Shown::default();
            self.picture.update(cx, LivePictureState::clear);
            self.stop_telling(window, cx);
            self.pressed.clear();
        }
        // The user pressed the keys that give the keyboard back.
        if was.typing && !self.snapshot.typing && self.screen_focus.is_focused(window) {
            self.stop_telling(window, cx);
            self.strip_focus.focus(window, cx);
        }
        let asks = |stage: &Stage| matches!(stage, Stage::SignIn { .. });
        if asks(&self.snapshot.stage) && !asks(&was.stage) {
            // What was wrong is more often the password, which is typed anew.
            self.password
                .update(cx, |password, cx| password.focus(window, cx));
        }
        cx.notify();
    }

    /// Says over the screen how to get the keyboard back, once for each run of the app. It stays until the user closes it,
    /// and the keyboard is on the screen again.
    fn tell(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if cx.has_global::<Told>() {
            return;
        }
        cx.set_global(Told);
        self.telling = true;
        let (pressed, closed) = (cx.weak_entity(), cx.weak_entity());
        window.push_notification(
            told(&api::name(&self.snapshot), GIVE_BACK)
                .id::<Told>()
                .placement(Anchor::BottomCenter)
                .autohide(false)
                .action(move |_, _, cx| {
                    let screen = pressed.clone();
                    ActionButton::new("remote-got-it")
                        .label("Got it")
                        .on_click(cx.listener(move |note, _, window, cx| {
                            note.dismiss(window, cx);
                            Self::answered(&screen, window, cx);
                        }))
                })
                .on_close(move |window, cx| Self::answered(&closed, window, cx)),
            cx,
        );
    }

    /// The user closed what [`Self::tell`] said, unless it went by itself.
    fn answered(screen: &WeakEntity<Self>, window: &mut Window, cx: &mut App) {
        screen
            .update(cx, |screen, cx| {
                if std::mem::take(&mut screen.telling) {
                    screen.screen_focus.focus(window, cx);
                }
            })
            .ok();
    }

    /// Takes away what [`Self::tell`] said, with the keyboard left where it is.
    fn stop_telling(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.telling = false;
        window.remove_notification::<Told>(cx);
    }

    /// Sends who signs in to the core. The password leaves its field at once.
    fn sign_in(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let user = self.user.read(cx).value().trim().to_owned();
        if user.is_empty() {
            self.user.update(cx, |user, cx| user.focus(window, cx));
            return;
        }
        let password = Password::new(self.password.read(cx).value().to_string());
        self.password
            .update(cx, |password, cx| password.set_value("", window, cx));
        (self.to_core)(Msg::SignIn(SignIn { user, password }));
    }

    fn set_typing(&mut self, typing: bool, cx: &mut Context<Self>) {
        if std::mem::replace(&mut self.typing, typing) == typing {
            return;
        }
        // The core lifts everything there when the keyboard leaves.
        self.modifiers.clear();
        self.pressed.clear();
        (self.to_core)(Msg::Typing(typing));
        cx.notify();
    }

    fn put_in(&self, input: ScreenInput) {
        (self.to_core)(Msg::PutIn(input));
    }

    /// The pointer is at `position` in the window: the nearest pixel of the screen, for a drag that went past it.
    fn point(&self, position: Point<Pixels>, cx: &App) {
        if let Some(pixel) = self.picture.read(cx).pixel_at(position) {
            // A screen has no more pixels to a side than fit.
            self.put_in(ScreenInput::Point {
                x: u16::try_from(pixel.x).unwrap_or(u16::MAX),
                y: u16::try_from(pixel.y).unwrap_or(u16::MAX),
            });
        }
    }

    fn mouse_down(&mut self, event: &MouseDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        self.screen_focus.focus(window, cx);
        self.set_typing(true, cx);
        self.point(event.position, cx);
        let button = button_of(event.button);
        self.pressed.push(button);
        self.put_in(ScreenInput::Button {
            button,
            press: Press::Down,
        });
    }

    fn mouse_up(&mut self, event: &MouseUpEvent, cx: &mut Context<Self>) {
        let button = button_of(event.button);
        let Some(at) = self.pressed.iter().position(|down| *down == button) else {
            return;
        };
        self.pressed.remove(at);
        self.point(event.position, cx);
        self.put_in(ScreenInput::Button {
            button,
            press: Press::Up,
        });
    }

    fn scroll(&mut self, event: &ScrollEvent, cx: &mut Context<Self>) {
        cx.stop_propagation();
        let (dx, dy) = self.wheel.turn(event.delta);
        if (dx, dy) != (0, 0) {
            self.put_in(ScreenInput::Wheel { dx, dy });
        }
    }

    fn modifiers_changed(&mut self, event: &ModifiersChangedEvent) {
        for (key, press) in self
            .modifiers
            .changed(event.modifiers, event.capslock, pressed_key())
        {
            self.put_in(ScreenInput::Key { key, press });
        }
    }

    fn send_ctrl_alt_del(&mut self, cx: &mut Context<Self>) {
        (self.to_core)(Msg::CtrlAltDel);
        self.sent = Some(cx.spawn(async move |screen, cx| {
            cx.background_executor().timer(SENT_FOR).await;
            screen
                .update(cx, |screen, cx| {
                    screen.sent = None;
                    cx.notify();
                })
                .ok();
        }));
        cx.notify();
    }

    fn set_fit(&mut self, fit: bool, cx: &mut Context<Self>) {
        self.fit = fit;
        cx.notify();
    }

    /// The window has this much room for the screen now. The other computer is asked for that size only while its whole
    /// screen is fitted: at its actual size it keeps the one it has.
    fn set_room(&mut self, room: ScreenSize) {
        if self.fit && self.room != Some(room) {
            self.room = Some(room);
            (self.to_core)(Msg::Room(room));
        }
    }

    fn screen(&self, window: &Window, cx: &mut Context<Self>) -> AnyElement {
        let Stage::Shown { picture, .. } = &self.snapshot.stage else {
            return div().into_any_element();
        };
        let drawn = LivePicture::new("remote-picture", &self.picture);
        let drawn = if self.fit {
            drawn.size_full()
        } else {
            let device = window.scale_factor();
            drawn
                .flex_none()
                .w(px(f32::from(picture.width) / device))
                .h(px(f32::from(picture.height) / device))
        };
        let screen = div()
            .id("remote-screen")
            .debug_selector(|| "remote-screen".to_owned())
            .role(Role::Group)
            .aria_label(format!("Screen of {}", api::name(&self.snapshot)))
            .track_focus(&self.screen_focus)
            .size_full()
            .on_any_mouse_down(cx.listener(Self::mouse_down))
            .on_mouse_move(cx.listener(|screen, event: &MouseMoveEvent, _, cx| {
                screen.point(event.position, cx);
            }))
            .on_scroll(cx.listener(|screen, event, _, cx| screen.scroll(event, cx)))
            .on_key_up(cx.listener(|screen, event: &KeyUpEvent, _, _| {
                if let Some(key) = key_of(&event.keystroke, pressed_key()) {
                    screen.put_in(ScreenInput::Key {
                        key,
                        press: Press::Up,
                    });
                }
            }))
            .on_modifiers_changed(
                cx.listener(|screen, event, _, _| screen.modifiers_changed(event)),
            )
            .when(!self.snapshot.is_reachable, |screen| screen.opacity(0.4));
        if self.fit {
            screen.child(drawn).into_any_element()
        } else {
            screen
                .child(div().size_full().overflow_scrollbar().child(drawn))
                .into_any_element()
        }
    }

    /// Follows a button that went down on the screen past its edge and past the window's, and hears it come up there.
    fn follow_drags(cx: &mut Context<Self>) -> impl IntoElement {
        let this = cx.weak_entity();
        canvas(
            |_, _, _| (),
            move |bounds, (), window, _| {
                let moved = this.clone();
                window.on_mouse_event(move |event: &MouseMoveEvent, phase, _, cx| {
                    if phase.bubble() && !bounds.contains(&event.position) {
                        moved
                            .update(cx, |screen, cx| {
                                if !screen.pressed.is_empty() {
                                    screen.point(event.position, cx);
                                }
                            })
                            .ok();
                    }
                });
                window.on_mouse_event(move |event: &MouseUpEvent, phase, _, cx| {
                    if phase.capture() {
                        this.update(cx, |screen, cx| screen.mouse_up(event, cx))
                            .ok();
                    }
                });
            },
        )
        .absolute()
        .size_full()
    }

    /// Tells the core how much room the window has, once it is laid out.
    fn measure(cx: &mut Context<Self>) -> impl IntoElement {
        let this = cx.weak_entity();
        canvas(
            move |bounds, window, cx| {
                let room = room_of(bounds.size.width, bounds.size.height, window);
                this.update(cx, |screen, _| screen.set_room(room)).ok();
            },
            |_, (), _, _| {},
        )
        .absolute()
        .size_full()
    }
}

/// The pixels of a box in the window, and how large the window draws.
fn room_of(width: Pixels, height: Pixels, window: &Window) -> ScreenSize {
    let device = window.scale_factor();
    let pixels = |points: Pixels| (f32::from(points) * device).round().max(0.) as u32;
    ScreenSize::nearest(
        pixels(width),
        pixels(height),
        (device * 100.).round() as u32,
    )
}

impl Render for RemoteScreen {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = *cx.global::<Theme>();
        let strip = StripView {
            state: api::strip_state(&self.snapshot),
            fit: self.fit,
            sent: self.sent.is_some(),
            focus: Some(self.strip_focus.clone()),
            actions: StripActions {
                close: Box::new(|_: &ClickEvent, window, _| window.remove_window()),
                set_fit: Box::new(
                    cx.listener(|screen, fit: &bool, _, cx| screen.set_fit(*fit, cx)),
                ),
                send_ctrl_alt_del: Box::new(
                    cx.listener(|screen, _: &ClickEvent, _, cx| screen.send_ctrl_alt_del(cx)),
                ),
            },
        };
        let body = match api::sign_in_state(&self.snapshot) {
            Some(state) => SignInView {
                state,
                user: self.user.clone(),
                password: self.password.clone(),
                actions: SignInActions {
                    on_sign_in: Box::new(cx.listener(|screen, _: &ClickEvent, window, cx| {
                        screen.sign_in(window, cx);
                    })),
                },
            }
            .into_any_element(),
            None => self.screen(window, cx),
        };
        div()
            .size_full()
            .flex()
            .flex_col()
            .bg(theme.ground())
            .child(strip)
            .child(
                div()
                    .debug_selector(|| "remote-body".to_owned())
                    .relative()
                    .flex_1()
                    .min_h_0()
                    .child(Self::measure(cx))
                    .child(body)
                    .child(Self::follow_drags(cx)),
            )
    }
}
