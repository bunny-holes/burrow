use crate::shared::callback::Callback;
use burrow_domain::Os;
use saseon::Disableable as _;
use saseon::IconName;
use saseon::button::{Button, ButtonVariants as _};
use saseon::draw::{Corner, Cut, marks_inside_plate, plate};
use saseon::text::NO_VALUE;
use saseon::theme::{DISPLAY, MONO, Theme};
use saseon::{
    AnyElement, App, ClickEvent, FontWeight, InteractiveElement, IntoElement, ParentElement,
    RenderOnce, Role, SharedString, StatefulInteractiveElement, Styled, Window, div,
    prelude::FluentBuilder, px, svg,
};

use crate::entities::computer::os_icon;
use crate::pages::desk::lib::os_name;

#[derive(Clone, PartialEq, Debug)]
pub(crate) struct InspectorState {
    pub(crate) name: SharedString,
    pub(crate) os: Os,
    /// Where it answers; none when the core does not know it.
    pub(crate) address: Option<SharedString>,
    /// How the link to it is protected; none when there is no secured link.
    pub(crate) encryption: Option<SharedString>,
    /// What stands in the way of moving its card here: the computer that arranges the two, or that its card is on other
    /// desks. Then Remove ends the pairing instead.
    pub(crate) note: Option<SharedString>,
    /// Whether other computers can use its lock screen; none for another computer, and where nobody chose.
    pub(crate) lock_screen: Option<LockScreen>,
    /// Whether it can be taken off the desk. The draft dims Remove for this computer.
    pub(crate) removable: bool,
    /// Its key, as four lines of four groups of four hex digits: the same lines the other computer shows for itself,
    /// so the person can see that the two desks trust the same key.
    pub(crate) key: [SharedString; 4],
    /// Pairing it over SSH, for a computer not paired now; none for this computer and for one paired.
    pub(crate) ssh: Option<SshOffer>,
}

/// Whether other computers can use the lock screen of this one: a few words, and the whole sentence for assistive
/// technology.
#[derive(Clone, PartialEq, Debug)]
pub(crate) struct LockScreen {
    pub(crate) short: SharedString,
    pub(crate) whole: SharedString,
}

/// What the inspector's Pair over SSH can do for the chosen computer.
#[derive(Clone, PartialEq, Debug)]
pub(crate) enum SshOffer {
    /// A host of the user's SSH config has its name.
    Ready { host: SharedString },
    /// A pairing over SSH runs, with this host.
    Running { host: SharedString },
    /// No host of the SSH config has its name: the terminal's `burrow pair --ssh <host>` can still pair it.
    NoHost,
}

pub(super) const WIDTH: f32 = 260.;
/// The border's 1px and the draft's 20px of padding.
const PADDING: f32 = 21.;
const LINE_ICON: f32 = 15.;
const LINE_SIZE: f32 = 12.;
/// The draft's Remove is 44px square with a cut corner; saseon's square button is 36px, so its row keeps the draft's
/// height and the inspector its size.
const REMOVE_ROW: f32 = 44.;
/// The gap between the buttons of that row, as between the draft's.
const BUTTON_GAP: f32 = 8.;

/// The computer chosen on the board, in words: its name, system and address, how the link to it is protected and its
/// key; the buttons that pair it without the code (#73), and the one that takes it off the desk, which asks first.
#[derive(IntoElement)]
pub(crate) struct InspectorView {
    state: InspectorState,
    on_remove: Option<Callback<ClickEvent>>,
    on_pair_over_ssh: Option<Callback<ClickEvent>>,
    on_copy_key: Option<Callback<ClickEvent>>,
    on_paste_key: Option<Callback<ClickEvent>>,
}

impl InspectorView {
    pub(crate) fn new(state: InspectorState) -> Self {
        Self {
            state,
            on_remove: None,
            on_pair_over_ssh: None,
            on_copy_key: None,
            on_paste_key: None,
        }
    }

    /// What Pair over SSH does; it asks first.
    pub(crate) fn on_pair_over_ssh(
        mut self,
        on_pair: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_pair_over_ssh = Some(Box::new(on_pair));
        self
    }

    /// What Copy this computer's key does.
    pub(crate) fn on_copy_key(
        mut self,
        on_copy: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_copy_key = Some(Box::new(on_copy));
        self
    }

    /// What Paste a key does: the key on the clipboard is asked about before it is trusted.
    pub(crate) fn on_paste_key(
        mut self,
        on_paste: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_paste_key = Some(Box::new(on_paste));
        self
    }

    /// What Remove does; without it the button is drawn only.
    pub(crate) fn on_remove(
        mut self,
        on_remove: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_remove = Some(Box::new(on_remove));
        self
    }
}

impl RenderOnce for InspectorView {
    fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = *cx.global::<Theme>();
        let InspectorState {
            name,
            os,
            address,
            encryption,
            note,
            lock_screen,
            removable,
            key,
            ssh,
        } = self.state;
        let ends_pairing = note.is_some();
        div()
            .debug_selector(|| "inspector".into())
            .relative()
            .flex()
            .flex_col()
            .flex_none()
            .self_start()
            .gap(px(20.))
            .w(px(WIDTH))
            .p(px(PADDING))
            .child(plate(
                Cut::bottom_right(18.),
                Some(theme.panel()),
                Some(theme.ink()),
            ))
            .child(marks_inside_plate(
                &[Corner::TopLeft, Corner::TopRight, Corner::BottomLeft],
                theme.hair(),
            ))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .child(heading(name, &theme))
                    .child(address_line(os, address, &theme))
                    .child(encryption_line(encryption, &theme))
                    .child(key_lines(key, &theme))
                    .child(last_line(note, lock_screen, &theme)),
            )
            .child(
                div()
                    .flex()
                    .h(px(REMOVE_ROW))
                    .items_center()
                    .justify_between()
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(BUTTON_GAP))
                            .children(ssh.map(|offer| ssh_button(&offer, self.on_pair_over_ssh)))
                            .child(with_action(
                                Button::icon_only("inspector-copy-key", IconName::Copy, COPY_KEY),
                                self.on_copy_key,
                            ))
                            .child(with_action(
                                Button::icon_only(
                                    "inspector-paste-key",
                                    IconName::Clipboard,
                                    PASTE_KEY,
                                ),
                                self.on_paste_key,
                            )),
                    )
                    .child(remove_button(removable, ends_pairing, self.on_remove)),
            )
    }
}

fn heading(name: SharedString, theme: &Theme) -> impl IntoElement {
    div()
        .id("inspector-name")
        .role(Role::Heading)
        .aria_level(3)
        .aria_label(name.clone())
        .truncate()
        .font_family(DISPLAY)
        .text_size(px(26.))
        .font_weight(FontWeight::SEMIBOLD)
        .line_height(px(32.5))
        .text_color(theme.ink())
        .child(name)
}

/// A line under the name: an icon and a value in the mono font.
fn line(icon: IconName, text: SharedString, color: saseon::Hsla) -> saseon::Div {
    div()
        .mt(px(4.))
        .flex()
        .items_center()
        .gap(px(8.))
        .font_family(MONO)
        .text_size(px(LINE_SIZE))
        .font_weight(FontWeight::NORMAL)
        .line_height(px(LINE_SIZE * 1.5))
        .text_color(color)
        .child(
            svg()
                .path(icon.path())
                .size(px(LINE_ICON))
                .flex_none()
                .text_color(color),
        )
        .child(div().truncate().child(text))
}

fn address_line(os: Os, address: Option<SharedString>, theme: &Theme) -> impl IntoElement {
    let address = address.unwrap_or_else(|| NO_VALUE.into());
    line(os_icon(os), address.clone(), theme.muted())
        .id("inspector-address")
        .role(Role::Label)
        .aria_label(SharedString::from(format!("{}, {address}", os_name(os))))
}

/// Ink when a link is secured, muted when none is.
fn encryption_line(encryption: Option<SharedString>, theme: &Theme) -> impl IntoElement {
    let color = if encryption.is_some() {
        theme.ink()
    } else {
        theme.muted()
    };
    let how = encryption.unwrap_or_else(|| NO_VALUE.into());
    line(IconName::Lock, how.clone(), color)
        .id("inspector-encryption")
        .role(Role::Label)
        .aria_label(SharedString::from(format!("Encryption: {how}")))
}

/// The key: its icon, then the fingerprint in four lines, read out whole.
fn key_lines(key: [SharedString; 4], theme: &Theme) -> impl IntoElement {
    let said = SharedString::from(format!("Key: {}", key.join(" ")));
    div()
        .id("inspector-key")
        .debug_selector(|| "inspector-key".into())
        .role(Role::Label)
        .aria_label(said)
        .mt(px(4.))
        .flex()
        .items_start()
        .gap(px(8.))
        .font_family(MONO)
        .text_size(px(LINE_SIZE))
        .font_weight(FontWeight::NORMAL)
        .line_height(px(LINE_SIZE * 1.5))
        .text_color(theme.ink())
        .child(
            // The icon sits on the first line's middle, as on the lines above.
            div().flex().items_center().h(px(LINE_SIZE * 1.5)).child(
                svg()
                    .path(IconName::Keycap.path())
                    .size(px(LINE_ICON))
                    .flex_none()
                    .text_color(theme.ink()),
            ),
        )
        .child(div().flex().flex_col().children(key))
}

/// Why the card does not move here, or whether other computers can use the lock screen here. The line is kept for every
/// computer, hidden when there is nothing to say, so choosing another moves nothing.
fn last_line(
    note: Option<SharedString>,
    lock_screen: Option<LockScreen>,
    theme: &Theme,
) -> AnyElement {
    if let Some(LockScreen { short, whole }) = lock_screen {
        return line(IconName::Cursor, short, theme.muted())
            .id("inspector-lock-screen")
            .debug_selector(|| "inspector-lock-screen".into())
            .role(Role::Label)
            .aria_label(whole)
            .into_any_element();
    }
    let shown = note.is_some();
    let note = note.unwrap_or_default();
    line(IconName::Layout, note.clone(), theme.muted())
        .id("inspector-arranged")
        .debug_selector(|| "inspector-arranged".into())
        .map(|line| {
            if shown {
                line.role(Role::Label).aria_label(note)
            } else {
                line.invisible()
            }
        })
        .into_any_element()
}

const COPY_KEY: &str = "Copy this computer's key";
const PASTE_KEY: &str = "Paste a key\u{2026}";

/// What Pair over SSH is called, in its tip: what it does, or why it cannot now.
fn ssh_name(offer: &SshOffer) -> SharedString {
    match offer {
        SshOffer::Ready { host } => format!("Pair over SSH\u{2026} ({host})").into(),
        SshOffer::Running { host } => format!("Pairing over SSH with {host}\u{2026}").into(),
        SshOffer::NoHost => {
            "Pair over SSH: no Host in ~/.ssh/config has its name; run burrow pair --ssh <host>"
                .into()
        }
    }
}

fn ssh_button(offer: &SshOffer, on_pair: Option<Callback<ClickEvent>>) -> Button {
    let button = Button::icon_only("inspector-pair-ssh", IconName::Link, ssh_name(offer))
        .disabled(!matches!(offer, SshOffer::Ready { .. }));
    with_action(button, on_pair)
}

fn with_action(button: Button, action: Option<Callback<ClickEvent>>) -> Button {
    match action {
        Some(action) => button.on_click(move |event, window, cx| action(event, window, cx)),
        None => button.disabled(true),
    }
}

/// What Remove is called: the computer that arranges the two takes the other off, so for one arranged on the other
/// computer it ends the pairing.
fn remove_name(ends_pairing: bool) -> &'static str {
    if ends_pairing {
        "End pairing"
    } else {
        "Remove from layout"
    }
}

/// Taking the computer off the desk, or for one arranged on the other computer, ending the pairing: saseon's square
/// button with the trash glyph in the danger look, its name in its tip. Dimmed for this computer, which never comes
/// off its desk, and drawn only without an action.
fn remove_button(
    removable: bool,
    ends_pairing: bool,
    on_remove: Option<Callback<ClickEvent>>,
) -> Button {
    let button = Button::icon_only(
        "inspector-remove",
        IconName::Trash,
        remove_name(ends_pairing),
    )
    .danger()
    .outline()
    .disabled(!removable);
    match on_remove {
        Some(on_remove) => button.on_click(move |event, window, cx| on_remove(event, window, cx)),
        None => button.disabled(true),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn remove_ends_the_pairing_of_a_computer_arranged_on_the_other() {
        assert_eq!(
            remove_name(true),
            "End pairing",
            "the other computer arranges the two"
        );
        assert_eq!(remove_name(false), "Remove from layout");
    }
}
