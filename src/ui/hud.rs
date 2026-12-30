//! What's shown over the table during a game: the way back to the menu and the
//! score at the top, the panel confirming the player wants to leave, and the
//! result once the game is over.

use bevy::{
    input::keyboard::KeyboardInput,
    input_focus::{AutoFocus, FocusedInput, tab_navigation::TabIndex},
    prelude::*,
    ui_widgets::{Activate, ModalDialog, ModalDialogBarrier, RequestClose},
};
use shuftlib::tressette::SCORE_TO_WIN;

use super::{
    text::{heading, small, strong},
    theme::*,
    widgets::{app_bar, back_arrow, backdrop, dialog_box, link_button, main_button},
};
use crate::{
    game::{
        messages::RestartGame,
        table::{GameOver, ShownScore, team_names},
    },
    state::{AppState, LeaveDialog, is_back},
};

pub struct HudPlugin;

impl Plugin for HudPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(OnEnter(AppState::InGame), top_bar.spawn())
            .add_systems(OnEnter(LeaveDialog::Open), leave_dialog.spawn())
            .add_systems(
                Update,
                show_score
                    .run_if(in_state(AppState::InGame).and_then(resource_changed::<ShownScore>)),
            )
            .add_observer(show_result)
            .add_observer(back.run_if(in_state(AppState::InGame)));
    }
}

/// The top of the table: the arrow back to the menu, and the score in the
/// middle.
fn top_bar() -> impl Scene {
    let scoped = DespawnOnExit(AppState::InGame);
    let target = format!("to {SCORE_TO_WIN}");
    bsn! {
        @app_bar(bsn_list! {
            @back_arrow()
            on(ask_to_leave)
            --
            Node {
                flex_grow: 1.,
                justify_content: JustifyContent::Center,
            }
            Children [
                Node {
                    align_items: AlignItems::Center,
                    column_gap: px(ITEM_GAP),
                    padding: {UiRect::axes(px(PILL_PADDING.x), px(PILL_PADDING.y))},
                    border_radius: {BorderRadius::all(px(PILL_RADIUS))},
                }
                BackgroundColor(PILL)
                Children [
                    @team_score("Us", US_COLOR)
                    Children [
                        UsScore
                        @strong("0", FONT_SCORE, US_COLOR)
                    ]
                    --
                    @small(&target)
                    --
                    @team_score("Them", THEM_COLOR)
                    Children [
                        ThemScore
                        @strong("0", FONT_SCORE, THEM_COLOR)
                    ]
                ]
            ]
            --
            // As wide as the arrow, so the score is in the middle.
            Node { width: px(MIN_TAP) }
        })
        Node { position_type: PositionType::Absolute }
        scoped
    }
}

/// Asks whether to leave the game, in a dialog over the dimmed table, which
/// keeps going behind it and can't be tapped. Esc, or a tap outside the dialog,
/// closes it, and Enter picks the focused button, the one staying at first.
fn leave_dialog() -> impl Scene {
    let scoped = DespawnOnExit(LeaveDialog::Open);
    bsn! {
        @backdrop()
        ModalDialogBarrier
        scoped
        on(close)
        Children [
            @dialog_box()
            ModalDialog
            on(ignore_released_esc)
            Children [
                @heading("Leave the game?")
                --
                @main_button("Keep playing") TabIndex(0) AutoFocus on(stay)
                --
                @link_button("Leave") TabIndex(0) on(leave)
            ]
        ]
    }
}

/// A team's side of the score: its name, over the points added to it. As wide
/// whatever the name, which is cut if it doesn't fit.
fn team_score(name: &str, color: Color) -> impl Scene {
    let no_wrap = TextLayout::no_wrap();
    bsn! {
        Node {
            width: px(SCORE_WIDTH),
            flex_direction: FlexDirection::Column,
            align_items: AlignItems::Center,
        }
        Children [
            Node {
                max_width: FULL,
                overflow: Overflow::clip_x(),
            }
            Children [
                @strong(name, FONT_SMALL, color)
                no_wrap
            ]
        ]
    }
}

/// Writes the score at the top.
fn show_score(
    shown: Res<ShownScore>,
    mut us: Single<&mut Text, (With<UsScore>, Without<ThemScore>)>,
    mut them: Single<&mut Text, With<ThemScore>>,
) {
    us.0 = shown.us.to_string();
    them.0 = shown.them.to_string();
}

/// A team's points and who is in it.
fn team_result(points: u8, names: &str, color: Color) -> impl Scene {
    let points = points.to_string();
    // Long names wrap, each team keeping to its half.
    let centred = TextLayout::justify(Justify::Center);
    bsn! {
        Node {
            flex_grow: 1.,
            flex_basis: px(0),
            min_width: px(0),
            flex_direction: FlexDirection::Column,
            align_items: AlignItems::Center,
            overflow: Overflow::clip_x(),
        }
        Children [
            @strong(&points, FONT_RESULT_SCORE, color)
            --
            @small(names)
            centred
        ]
    }
}

/// Shows who won, once the game is over.
fn show_result(_: On<GameOver>, shown: Res<ShownScore>, mut commands: Commands) {
    let scoped = DespawnOnExit(AppState::InGame);
    let title = if shown.us > shown.them {
        "You win"
    } else {
        "You lose"
    };
    let (us, them) = (shown.us, shown.them);
    let (ours, theirs) = (team_names(true), team_names(false));
    commands.spawn_scene(bsn! {
        @backdrop()
        ResultPanel
        scoped
        Children [
            @dialog_box()
            Children [
                @strong(title, FONT_RESULT, TEXT)
                --
                Node {
                    width: FULL,
                    column_gap: px(ITEM_GAP),
                }
                Children [
                    @team_result(us, &ours, US_COLOR)
                    --
                    @team_result(them, &theirs, THEM_COLOR)
                ]
                --
                @main_button("Play again") on(restart)
                --
                @link_button("Back to home") on(leave)
            ]
        ]
    });
}

/// Called when the player asks to play again: the result goes, and a new game
/// starts.
fn restart(_: On<Activate>, panel: Single<Entity, With<ResultPanel>>, mut commands: Commands) {
    commands.entity(*panel).despawn();
    commands.trigger(RestartGame);
}

/// Called when the back arrow is activated: asks whether to leave the game.
fn ask_to_leave(_: On<Activate>, mut next: ResMut<NextState<LeaveDialog>>) {
    next.set(LeaveDialog::Open);
}

/// Leaves the game for the main menu.
fn leave(_: On<Activate>, mut next: ResMut<NextState<AppState>>) {
    next.set(AppState::Menu);
}

/// Closes the dialog, back to the game.
fn stay(_: On<Activate>, mut next: ResMut<NextState<LeaveDialog>>) {
    next.set(LeaveDialog::Closed);
}

/// Stops a released Esc at the dialog's box, before it reaches the barrier,
/// which closes the dialog on releases too: the release of the Esc that
/// opened it would close it straight away.
// TODO: remove once Bevy's `ModalDialogBarrier` only closes on a pressed Esc.
fn ignore_released_esc(mut key: On<FocusedInput<KeyboardInput>>) {
    let input = &key.input;
    if input.key_code == KeyCode::Escape && !input.state.is_pressed() {
        key.propagate(false);
    }
}

/// Closes the dialog when it asks to be closed.
fn close(_: On<RequestClose>, mut next: ResMut<NextState<LeaveDialog>>) {
    next.set(LeaveDialog::Closed);
}

/// On Esc, or Android's back gesture, once it reaches the window, asks
/// whether to leave the game, or closes the dialog if it's asking already.
fn back(
    key: On<FocusedInput<KeyboardInput>>,
    windows: Query<(), With<Window>>,
    dialog: Res<State<LeaveDialog>>,
    mut next: ResMut<NextState<LeaveDialog>>,
) {
    if is_back(&key, &windows) {
        next.set(match dialog.get() {
            LeaveDialog::Closed => LeaveDialog::Open,
            LeaveDialog::Open => LeaveDialog::Closed,
        });
    }
}

/// The POV player's team's score, and the other team's, at the top.
#[derive(Component, Default, Clone)]
struct UsScore;

#[derive(Component, Default, Clone)]
struct ThemScore;

/// The result shown once the game is over.
#[derive(Component, Default, Clone)]
struct ResultPanel;
