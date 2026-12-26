use std::rc::Rc;

use burrow_app::remote_screen::There;
use burrow_app::{Msg, Snapshot};
use burrow_domain::{Cell, Computer, ComputerId, ComputerKey, InputPermission};
use saseon::IconName;
use saseon::WindowExt as _;
use saseon::button::ButtonVariant;
use saseon::dialog::DialogId;
use saseon::space::Space;
use saseon::{
    ClickEvent, Context, EventEmitter, FocusHandle, IntoElement, Render, SharedString,
    StyledExt as _, Subscription, ThemeStyled as _, Window, div, prelude::*, px,
};

use super::access_view::AccessView;
use super::airdrop_notice_view::AirDropNoticeView;
use super::board_card_view::BoardCardState;
use super::board_view::{BoardInput, BoardPicking, BoardState, BoardView};
use super::elsewhere_view::{ElsewhereActions, ElsewhereView};
use super::inspector_view::{InspectorState, InspectorView};
use super::outside_view::OutsideView;
use super::pairing_hint_view::{PairingHintState, PairingHintView};
use super::permissions_view::PermissionsView;
use super::remote_desktop_view::{RemoteDesktopOffersView, RemoteDesktopView};
use super::shelf_card_view::ShelfCardLook;
use super::shelf_view::{ShelfActions, ShelfState, ShelfView};
use super::toasts::{ToastNews, Toasts};
use crate::pages::desk::api;

#[cfg(test)]
mod tests;

enum Drag {
    Board {
        computer: ComputerId,
        from: Cell,
        at: Cell,
    },
    Shelf {
        computer: ComputerId,
        over: Option<Cell>,
    },
}

/// What the user is asked before a computer comes off the desk.
#[derive(Clone, PartialEq, Debug)]
pub(crate) struct RemoveAsk {
    pub(crate) computer: ComputerId,
    pub(crate) title: SharedString,
    pub(crate) detail: SharedString,
    pub(crate) yes: SharedString,
    /// Yes ends the pairing at every place, for a computer that is not on the desk in sight.
    pub(crate) everywhere: bool,
}

/// What the user is asked before Burrow pairs a computer over SSH.
#[derive(Clone, PartialEq, Debug)]
pub(crate) struct SshAsk {
    pub(crate) computer: ComputerId,
    pub(crate) title: SharedString,
    pub(crate) detail: SharedString,
    pub(crate) yes: SharedString,
    /// The computer of the same name on the desk is this one under an old key, as the detail says.
    pub(crate) replace: bool,
}

/// What the user is asked before Remote Desktop to a computer is turned on.
#[derive(Clone, PartialEq, Debug)]
pub(crate) struct RemoteDesktopAsk {
    pub(crate) computer: ComputerId,
    pub(crate) title: SharedString,
    pub(crate) detail: SharedString,
    pub(crate) yes: SharedString,
}

/// The user opens the screen of a computer, which gets a window of its own: the window's root opens it.
#[derive(Clone, PartialEq, Debug)]
pub(crate) struct OpenRemoteDesktop {
    pub(crate) computer: Computer,
    pub(crate) there: There,
}

impl EventEmitter<OpenRemoteDesktop> for DeskScreen {}

/// The user says the network this computer is on is a place: the window asks which.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) struct MakeThisAPlace;

impl EventEmitter<MakeThisAPlace> for DeskScreen {}

/// What the user is asked about a pasted key before it is trusted. The core holds the key, so the question stands as
/// long as the snapshot has it.
#[derive(Clone, PartialEq, Debug)]
pub(crate) struct TrustAsk {
    pub(crate) title: SharedString,
    pub(crate) detail: SharedString,
    pub(crate) yes: SharedString,
}

/// The question the desk asks over the window, before it does what the user pressed.
#[derive(Clone, PartialEq, Debug)]
enum Asking {
    Remove(RemoveAsk),
    PairOverSsh(SshAsk),
    TurnOnRemoteDesktop(RemoteDesktopAsk),
}

/// A question as saseon's ask dialog puts it, and whose answer it is: the core's, for a pasted key, or the desk's.
#[derive(Clone, PartialEq, Debug)]
struct Question {
    icon: IconName,
    title: SharedString,
    detail: SharedString,
    yes: SharedString,
    trust: bool,
    /// Whether yes cannot be undone, so the question is asked in saseon's danger look.
    destroys: bool,
}

impl Asking {
    /// Whether yes cannot be undone: removing a computer, or ending its pairing.
    fn destroys(&self) -> bool {
        matches!(self, Self::Remove(_))
    }
}

#[cfg(test)]
impl Asking {
    fn title(&self) -> &SharedString {
        match self {
            Self::Remove(ask) => &ask.title,
            Self::PairOverSsh(ask) => &ask.title,
            Self::TurnOnRemoteDesktop(ask) => &ask.title,
        }
    }
}

/// The desk page's content. It draws the last snapshot's board, shelf and chosen computer and holds no rule: that a
/// computer is on the shelf or in a cell was decided by the core.
pub(crate) struct DeskScreen {
    /// The last snapshot, so choosing another card redraws the board and the inspector without the core.
    snapshot: Option<Snapshot>,
    /// The card the user chose last; the board and the inspector fall back to this computer while it is not on the
    /// desk. How the desk looks, so never sent to the core.
    chosen: Option<ComputerId>,
    /// The question Remove, Pair over SSH or Turn on Remote Desktop asks, while it stands over the window.
    asking: Option<Asking>,
    /// The question saseon's dialog over the window puts, and the dialog while it is open: answered, it closes itself,
    /// and the question is kept until it goes, so a pasted key the core has not yet forgotten is not asked again.
    put: Option<(Question, Option<DialogId>)>,
    board: BoardState,
    shelf: ShelfState,
    /// None until the first snapshot, so that no name is made up.
    inspector: Option<InspectorState>,
    /// A computer placed here that waits for its code, said under the board.
    pairing_hint: Option<PairingHintState>,
    /// The answers to what the user did here.
    toasts: Toasts,
    /// The draft's `picking`: the computer whose cell the user is choosing, so the board shows where it can go. How the
    /// desk looks right now, so it is never sent to the core; the core decides whether the cell takes it.
    picking: Option<ComputerId>,
    drag: Option<Drag>,
    to_core: Box<dyn Fn(Msg)>,
    /// What the keyboard focus is on when the shelf has it, as when a notice about a computer is pressed.
    shelf_focus: FocusHandle,
    _focus_watch: [Subscription; 3],
}

impl DeskScreen {
    pub(crate) fn new(
        to_core: impl Fn(Msg) + 'static,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        // Not a stop of the Tab key, like the draft's `tabindex="-1"`: Tab goes to the buttons on the shelf, and a
        // pressed notice brings the focus here. The ring shows only when the keyboard brought it.
        let shelf_focus = cx.focus_handle();
        let focus_watch = [
            cx.on_focus_in(&shelf_focus, window, |_, _, cx| cx.notify()),
            cx.on_focus_out(&shelf_focus, window, |_, _, _, cx| cx.notify()),
            cx.observe_window_activation(window, |screen, window, cx| {
                if !window.is_window_active() {
                    screen.cancel_drag(cx);
                }
            }),
        ];
        Self {
            to_core: Box::new(to_core),
            shelf_focus,
            _focus_watch: focus_watch,
            snapshot: None,
            chosen: None,
            asking: None,
            put: None,
            board: BoardState::default(),
            shelf: ShelfState::default(),
            inspector: None,
            pairing_hint: None,
            toasts: Toasts::default(),
            picking: None,
            drag: None,
        }
    }

    pub(crate) fn show(&mut self, snapshot: &Snapshot, cx: &mut Context<Self>) {
        self.snapshot = Some(snapshot.clone());
        self.draw_chosen();
        self.shelf = api::shelf_state(snapshot);
        self.pairing_hint = api::pairing_hint_state(snapshot);
        // The question goes with the computer it is about, and says what is true now: connected or not, heard or not.
        self.asking = self.asking.take().and_then(|asking| match asking {
            Asking::Remove(ask) => api::remove_ask(snapshot, &ask.computer).map(Asking::Remove),
            Asking::PairOverSsh(ask) => {
                api::ssh_ask(snapshot, &ask.computer).map(Asking::PairOverSsh)
            }
            Asking::TurnOnRemoteDesktop(ask) => {
                api::remote_desktop_ask(snapshot, &ask.computer).map(Asking::TurnOnRemoteDesktop)
            }
        });
        self.toasts.show(api::toast_state(snapshot));
        // A computer that is no longer new on the shelf (gone, ignored or placed) is not being placed any more.
        if self
            .picking
            .as_ref()
            .is_some_and(|picked| !self.new_on_shelf(picked))
        {
            self.picking = None;
        }
        if self.drag.as_ref().is_some_and(|drag| match drag {
            Drag::Shelf { computer, .. } => !self.new_on_shelf(computer),
            Drag::Board { computer, from, .. } => self.board_cell(computer) != Some(*from),
        }) {
            self.drag = None;
        }
        cx.notify();
    }

    /// The board and the inspector, with the chosen computer in brackets and described.
    fn draw_chosen(&mut self) {
        let Some(snapshot) = &self.snapshot else {
            return;
        };
        self.board = api::board_state(snapshot, self.chosen.as_ref());
        self.inspector = Some(api::inspector_state(snapshot, self.chosen.as_ref()));
    }

    /// A card pressed or moved by the keyboard is the one the inspector describes.
    fn choose(&mut self, computer: &ComputerId, cx: &mut Context<Self>) {
        if self.chosen.as_ref() == Some(computer) {
            return;
        }
        self.chosen = Some(computer.clone());
        self.draw_chosen();
        cx.notify();
    }

    /// The computer the inspector describes, when it is a card on the board or a computer elsewhere.
    fn shown(&self) -> Option<ComputerId> {
        let is_elsewhere = |id: &&ComputerId| {
            let elsewhere = self
                .snapshot
                .iter()
                .flat_map(|snapshot| &snapshot.elsewhere);
            elsewhere.into_iter().any(|far| &&far.computer.id == id)
        };
        if let Some(far) = self.chosen.as_ref().filter(is_elsewhere) {
            return Some(far.clone());
        }
        self.board
            .cards
            .iter()
            .find(|card| card.selected)
            .map(|card| card.id.clone())
    }

    /// The inspector's Remove: asks before the chosen computer comes off the desk.
    fn ask_to_remove(&mut self, cx: &mut Context<Self>) {
        let Some(snapshot) = &self.snapshot else {
            return;
        };
        self.asking = self
            .shown()
            .and_then(|computer| api::remove_ask(snapshot, &computer))
            .map(Asking::Remove);
        cx.notify();
    }

    /// The inspector's Pair over SSH: asks before Burrow runs `ssh` to the chosen computer.
    fn ask_to_pair_over_ssh(&mut self, cx: &mut Context<Self>) {
        let Some(snapshot) = &self.snapshot else {
            return;
        };
        self.asking = self
            .shown()
            .and_then(|computer| api::ssh_ask(snapshot, &computer))
            .map(Asking::PairOverSsh);
        cx.notify();
    }

    /// A Remote Desktop button: opens the screen of `computer` in a window of its own, or asks to turn it on there first.
    /// It does nothing while that is under way.
    fn press_remote_desktop(&mut self, computer: &ComputerId, cx: &mut Context<Self>) {
        let Some(snapshot) = &self.snapshot else {
            return;
        };
        match api::open_remote_desktop(snapshot, computer) {
            Some(open) => cx.emit(open),
            None => self.ask_to_turn_on_remote_desktop(computer, cx),
        }
    }

    /// Turn on Remote Desktop: asks first, since it opens that computer to its network.
    fn ask_to_turn_on_remote_desktop(&mut self, computer: &ComputerId, cx: &mut Context<Self>) {
        let Some(snapshot) = &self.snapshot else {
            return;
        };
        self.asking = api::remote_desktop_ask(snapshot, computer).map(Asking::TurnOnRemoteDesktop);
        cx.notify();
    }

    /// The inspector's Paste a key: the key the clipboard holds goes to the core, which asks about it and says when
    /// there is none. Anything else the clipboard holds stays here.
    fn paste_key(&mut self, cx: &mut Context<Self>) {
        let key = cx
            .read_from_clipboard()
            .and_then(|item| item.text())
            .and_then(|text| ComputerKey::parse(&text).ok());
        (self.to_core)(Msg::KeyPasted(key));
    }

    /// The question that stands now: a pasted key first, since the core holds it until it is answered.
    fn question(&self) -> Option<Question> {
        if let Some(trust) = self.trust_ask() {
            return Some(Question {
                icon: IconName::Lock,
                title: trust.title,
                detail: trust.detail,
                yes: trust.yes,
                trust: true,
                destroys: false,
            });
        }
        let asking = self.asking.clone()?;
        let destroys = asking.destroys();
        let (icon, title, detail, yes) = match asking {
            Asking::Remove(ask) => (IconName::Trash, ask.title, ask.detail, ask.yes),
            Asking::PairOverSsh(ask) => (IconName::Link, ask.title, ask.detail, ask.yes),
            Asking::TurnOnRemoteDesktop(ask) => (IconName::Power, ask.title, ask.detail, ask.yes),
        };
        Some(Question {
            icon,
            title,
            detail,
            yes,
            trust: false,
            destroys,
        })
    }

    /// Puts what stands over the window: the question asked now and the answer to what the user did. The window's root
    /// calls it once each frame is drawn, whichever page is open.
    pub(crate) fn put_over_window(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.put_question(window, cx);
        self.toasts.put(window, cx);
    }

    /// Puts the question that stands now in saseon's ask dialog, in place of the one put before, or takes that one away
    /// when none stands.
    fn put_question(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let question = self.question();
        if question.as_ref() == self.put.as_ref().map(|(put, _)| put) {
            return;
        }
        if let Some((_, Some(open))) = self.put.take() {
            window.close_dialog_by_id(open, cx);
        }
        self.put = question.map(|question| {
            let desk = cx.entity().downgrade();
            let asked = question.clone();
            let open = window.open_alert_dialog(cx, move |dialog, _, _| {
                let (yes, no) = (desk.clone(), desk.clone());
                dialog
                    .icon(asked.icon)
                    .title(asked.title.clone())
                    .description(asked.detail.clone())
                    .ok_text(asked.yes.clone())
                    .show_cancel(true)
                    .when(asked.destroys, |dialog| {
                        dialog.ok_variant(ButtonVariant::Danger)
                    })
                    .on_ok(move |_, _, cx| {
                        yes.update(cx, |desk, cx| desk.answered(true, cx)).ok();
                        true
                    })
                    .on_cancel(move |_, _, cx| {
                        no.update(cx, |desk, cx| desk.answered(false, cx)).ok();
                        true
                    })
            });
            (question, Some(open))
        });
    }

    /// The ask dialog was answered, and has closed itself: the answer goes where the question came from.
    fn answered(&mut self, yes: bool, cx: &mut Context<Self>) {
        let Some((question, open)) = &mut self.put else {
            return;
        };
        *open = None;
        if question.trust {
            self.answer_trust(yes);
        } else {
            self.answer(yes, cx);
        }
    }

    /// The answer to the question asked: yes does what was pressed, which the core decides; either way the question
    /// goes.
    fn answer(&mut self, yes: bool, cx: &mut Context<Self>) {
        let Some(asking) = self.asking.take() else {
            return;
        };
        if yes {
            (self.to_core)(match asking {
                Asking::Remove(ask) if ask.everywhere => Msg::EndPairing(ask.computer),
                Asking::Remove(ask) => Msg::UndoPlace(ask.computer),
                Asking::PairOverSsh(ask) => Msg::PairOverSsh {
                    computer: ask.computer,
                    replace: ask.replace,
                },
                Asking::TurnOnRemoteDesktop(ask) => Msg::TurnOnRemoteDesktop(ask.computer),
            });
        }
        cx.notify();
    }

    /// The answer about a pasted key: the core trusts it or forgets it, and the question goes with the next snapshot.
    fn answer_trust(&mut self, yes: bool) {
        (self.to_core)(if yes {
            Msg::TrustPastedKey
        } else {
            Msg::ForgetPastedKey
        });
    }

    fn trust_ask(&self) -> Option<TrustAsk> {
        self.snapshot.as_ref().and_then(api::trust_ask)
    }

    fn new_on_shelf(&self, id: &ComputerId) -> bool {
        self.shelf
            .cards
            .iter()
            .any(|card| &card.id == id && card.look == ShelfCardLook::New)
    }

    fn board_card(&self, id: &ComputerId) -> Option<&BoardCardState> {
        self.board.cards.iter().find(|card| &card.id == id)
    }

    fn board_cell(&self, id: &ComputerId) -> Option<Cell> {
        self.board_card(id).map(|card| card.cell)
    }

    /// The cell of a card the user may move, or none: this computer stays in the middle without a word, and a card the
    /// other computer arranges says so in a toast.
    fn movable_card(&mut self, id: &ComputerId, cx: &mut Context<Self>) -> Option<Cell> {
        let card = self.board_card(id)?;
        if card.movable {
            return Some(card.cell);
        }
        if let Some(on) = card.arranged_on.clone() {
            self.toasts.say(ToastNews::Arranged { on });
            cx.notify();
        }
        None
    }

    /// Escape ends either way of choosing a cell.
    pub(crate) fn stop_picking(&mut self, cx: &mut Context<Self>) {
        self.picking = None;
        self.drag = None;
        cx.notify();
    }

    pub(crate) fn cancel_drag(&mut self, cx: &mut Context<Self>) {
        if self.drag.take().is_some() {
            cx.notify();
        }
    }

    fn board_input(&mut self, input: &BoardInput, _: &mut Window, cx: &mut Context<Self>) {
        match input {
            BoardInput::Chosen(computer) => {
                self.choose(computer, cx);
                self.movable_card(computer, cx);
            }
            BoardInput::Lifted(computer) => {
                self.choose(computer, cx);
                if let Some(from) = self.movable_card(computer, cx) {
                    self.drag = Some(Drag::Board {
                        computer: computer.clone(),
                        from,
                        at: from,
                    });
                    cx.notify();
                }
            }
            BoardInput::Moved(cell) => match (&mut self.drag, *cell) {
                (Some(Drag::Board { at, .. }), Some(to)) if *at != to => {
                    *at = to;
                    cx.notify();
                }
                (Some(Drag::Shelf { over, .. }), to) if *over != to => {
                    *over = to;
                    cx.notify();
                }
                _ => {}
            },
            BoardInput::Released(cell) => self.release_drag(*cell, cx),
            BoardInput::Cancelled => self.cancel_drag(cx),
            BoardInput::Nudged(id, toward) => {
                self.choose(id, cx);
                if self.movable_card(id, cx).is_some() {
                    (self.to_core)(Msg::Nudge {
                        computer: id.clone(),
                        toward: *toward,
                    });
                }
            }
        }
    }

    fn release_drag(&mut self, cell: Option<Cell>, cx: &mut Context<Self>) {
        let Some(drag) = self.drag.take() else { return };
        // A release belongs to the card that was pressed, even over another control.
        cx.stop_propagation();
        match (drag, cell) {
            // As in the draft, a card let go past the board goes to the last cell it was drawn in.
            (Drag::Board { computer, from, at }, cell) => {
                let cell = cell.unwrap_or(at);
                if cell != from {
                    (self.to_core)(Msg::Move { computer, cell });
                }
            }
            (Drag::Shelf { computer, .. }, Some(cell))
                if !self.board.cards.iter().any(|card| card.cell == cell) =>
            {
                (self.to_core)(Msg::Place { computer, cell });
                self.picking = None;
            }
            _ => {}
        }
        cx.notify();
    }

    /// Whether a computer waits on the shelf: the draft's `newcomers`.
    pub(crate) fn shelf_waiting(&self) -> bool {
        self.shelf.waiting() > 0
    }

    /// The shelf's buttons send what the user did to the core, which decides what it means. Place only starts or stops
    /// choosing a cell, which is how this screen looks.
    fn shelf_actions(cx: &Context<Self>) -> ShelfActions {
        ShelfActions {
            on_drag: Box::new(cx.listener(|desk, id: &ComputerId, _, cx| {
                if desk.new_on_shelf(id) {
                    desk.drag = Some(Drag::Shelf {
                        computer: id.clone(),
                        over: None,
                    });
                    cx.notify();
                }
            })),
            on_ignore: Box::new(cx.listener(|desk, id: &ComputerId, _, cx| {
                (desk.to_core)(Msg::Ignore(id.clone()));
                if desk.picking.as_ref() == Some(id) {
                    desk.stop_picking(cx);
                }
            })),
            on_restore: Box::new(
                cx.listener(|desk, id: &ComputerId, _, _| (desk.to_core)(Msg::Restore(id.clone()))),
            ),
            on_place: Box::new(cx.listener(|desk, id: &ComputerId, _, cx| {
                desk.picking = (desk.picking.as_ref() != Some(id)).then(|| id.clone());
                cx.notify();
            })),
            on_undo: Box::new(cx.listener(|desk, id: &ComputerId, _, _| {
                (desk.to_core)(Msg::UndoPlace(id.clone()));
            })),
        }
    }

    /// The same targets answer a shelf drag and the Place button.
    fn board_picking(&self, cx: &Context<Self>) -> Option<BoardPicking> {
        let name_of = |id: &ComputerId| {
            self.shelf
                .cards
                .iter()
                .find(|card| &card.id == id)
                .map(|card| card.name.clone())
        };
        if let Some(Drag::Shelf { computer, over }) = &self.drag {
            return Some(BoardPicking::FromShelf {
                name: name_of(computer)?,
                over: *over,
            });
        }
        let computer = self.picking.clone()?;
        let name = name_of(&computer)?;
        Some(BoardPicking::Choosing {
            name,
            on_put: Box::new(cx.listener(move |desk, &cell, _, cx| {
                (desk.to_core)(Msg::Place {
                    computer: computer.clone(),
                    cell,
                });
                desk.stop_picking(cx);
            })),
        })
    }

    /// Puts the keyboard focus on the shelf.
    pub(crate) fn show_shelf(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.shelf_focus.focus(window, cx);
    }

    #[cfg(test)]
    pub(crate) fn shelf_is_focused(&self, window: &Window) -> bool {
        self.shelf_focus.is_focused(window)
    }

    #[cfg(test)]
    pub(crate) fn card_names(&self) -> Vec<String> {
        self.shelf.card_names()
    }

    #[cfg(test)]
    pub(crate) fn toast_shown(&self) -> Option<ToastNews> {
        self.toasts.said.clone()
    }
}

impl Render for DeskScreen {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let mut board =
            BoardView::new(self.board.clone()).on_input(Rc::new(cx.listener(Self::board_input)));
        let mut shelf_view = ShelfView::new(self.shelf.clone(), Self::shelf_actions(cx))
            .picking(self.picking.clone())
            .focus(&self.shelf_focus);
        match &self.drag {
            Some(Drag::Board { computer, at, .. }) => board = board.dragging(computer.clone(), *at),
            Some(Drag::Shelf { computer, .. }) => {
                shelf_view = shelf_view.dragging(computer.clone());
            }
            None => {}
        }
        let board = match self.board_picking(cx) {
            Some(picking) => board.picking(picking),
            None => board,
        };
        let outside = self
            .snapshot
            .as_ref()
            .and_then(|snapshot| api::outside_state(snapshot, self.chosen.as_ref()));
        let desk = match outside {
            Some(state) => OutsideView {
                state,
                select: Box::new(cx.listener(|desk, id: &ComputerId, _, cx| desk.choose(id, cx))),
                remote: Box::new(
                    cx.listener(|desk, id: &ComputerId, _, cx| desk.press_remote_desktop(id, cx)),
                ),
            }
            .into_any_element(),
            None => div()
                .v_flex()
                .gap_by(Space::Inset)
                .child(board)
                .child(shelf_view)
                .into_any_element(),
        };
        let offers = self
            .snapshot
            .as_ref()
            .map(|snapshot| api::remote_desktop_offers(snapshot, self.chosen.as_ref()));
        let elsewhere = self
            .snapshot
            .as_ref()
            .and_then(|snapshot| api::elsewhere_state(snapshot, self.chosen.as_ref()));
        // The draft's frame: the board and the shelf in the left column, the inspector at the right.
        div()
            .size_full()
            .flex()
            .gap_by(Space::Section)
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .v_flex()
                    .gap_by(Space::Section)
                    .child(desk)
                    // The line under the board: the code a computer placed here waits for. A removed computer is said
                    // here too once taking one off comes (slice 3).
                    .child(PairingHintView::new(self.pairing_hint.clone())),
            )
            .child(
                div()
                    .v_flex()
                    .flex_none()
                    .gap_by(Space::Margin)
                    .children(self.inspector.clone().map(|inspector| {
                        InspectorView::new(inspector)
                            .on_pair_over_ssh(cx.listener(|desk, _: &ClickEvent, _, cx| {
                                desk.ask_to_pair_over_ssh(cx);
                            }))
                            .on_copy_key(cx.listener(|desk, _: &ClickEvent, _, _| {
                                (desk.to_core)(Msg::CopyKey);
                            }))
                            .on_paste_key(
                                cx.listener(|desk, _: &ClickEvent, _, cx| desk.paste_key(cx)),
                            )
                            .on_remove(
                                cx.listener(|desk, _: &ClickEvent, _, cx| desk.ask_to_remove(cx)),
                            )
                    }))
                    .child(
                        div()
                            .id("access-list")
                            .flex_1()
                            .min_h_0()
                            .overflow_y_scroll()
                            .w(px(super::inspector_view::WIDTH))
                            .v_flex()
                            .gap_by(Space::Margin)
                            .children(
                                self.snapshot
                                    .as_ref()
                                    .and_then(|snapshot| {
                                        api::remote_desktop_state(snapshot, self.chosen.as_ref())
                                    })
                                    .map(|state| RemoteDesktopView {
                                        state,
                                        press: cx.listener(|desk, _: &ClickEvent, _, cx| {
                                            if let Some(computer) = desk.shown() {
                                                desk.press_remote_desktop(&computer, cx);
                                            }
                                        }),
                                    }),
                            )
                            .children(offers.filter(|offers| !offers.is_empty()).map(|offers| {
                                RemoteDesktopOffersView {
                                    offers,
                                    press: Box::new(cx.listener(
                                        |desk, computer: &ComputerId, _, cx| {
                                            desk.press_remote_desktop(computer, cx);
                                        },
                                    )),
                                }
                            }))
                            .children(elsewhere.map(|state| ElsewhereView {
                                state,
                                actions: ElsewhereActions {
                                    remote: Box::new(cx.listener(
                                        |desk, id: &ComputerId, _, cx| {
                                            desk.press_remote_desktop(id, cx);
                                        },
                                    )),
                                    select: Box::new(cx.listener(
                                        |desk, computer: &ComputerId, _, cx| {
                                            desk.choose(computer, cx);
                                        },
                                    )),
                                    make_a_place: Box::new(cx.listener(
                                        |_, _: &ClickEvent, _, cx| cx.emit(MakeThisAPlace),
                                    )),
                                },
                            }))
                            .when(
                                self.snapshot
                                    .as_ref()
                                    .is_some_and(|snapshot| snapshot.airdrop_notice),
                                |list| {
                                    list.child(AirDropNoticeView {
                                        open: cx.listener(|desk, _: &ClickEvent, _, _| {
                                            (desk.to_core)(Msg::OpenAirDropSettings);
                                        }),
                                    })
                                },
                            )
                            // Only macOS asks for these permissions, and only it has their panes.
                            .when(cfg!(target_os = "macos"), |list| {
                                list.children(self.snapshot.as_ref().map(|snapshot| {
                                    PermissionsView {
                                        state: api::permissions_state(snapshot),
                                        open: Rc::new(cx.listener(
                                            |desk, permission: &InputPermission, _, _| {
                                                (desk.to_core)(Msg::OpenInputSettings(*permission));
                                            },
                                        )),
                                        start_again: Box::new(cx.listener(
                                            |desk, _: &ClickEvent, _, _| {
                                                (desk.to_core)(Msg::StartAgain);
                                            },
                                        )),
                                    }
                                }))
                            })
                            .children(
                                self.snapshot
                                    .iter()
                                    .flat_map(api::access_state)
                                    .enumerate()
                                    .map(|(index, state)| {
                                        div()
                                            .id(("access", index))
                                            .flex_none()
                                            .child(AccessView { state })
                                    }),
                            ),
                    ),
            )
    }
}
