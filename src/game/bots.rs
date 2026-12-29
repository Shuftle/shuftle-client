//! A game against bots, run on this device.

use bevy::prelude::*;
use shuftlib::{
    engine::{Session, Status, UpdateOf},
    tressette::{Action, Event, Tressette},
};

use super::messages::{
    POV, PlayCard, RestartGame, TableEvent, TableNow, TableSystems, TableUpdate,
};
use crate::state::{AppState, GameSession};

#[derive(Resource)]
struct BotGame(Session<Tressette>);

pub struct BotsPlugin;

impl Plugin for BotsPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(OnEnter(AppState::InGame), start_game)
            .add_systems(OnExit(GameSession), end_game)
            .add_systems(
                Update,
                play_card
                    .run_if(on_message::<PlayCard>.and_then(resource_exists::<BotGame>))
                    .in_set(TableSystems::Source),
            )
            .add_observer(restart_game);
    }
}

fn start_game(mut commands: Commands, mut updates: MessageWriter<TableUpdate>) {
    commands.insert_resource(new_game(&mut updates));
}

fn restart_game(
    _: On<RestartGame>,
    mut commands: Commands,
    mut updates: MessageWriter<TableUpdate>,
) {
    commands.insert_resource(new_game(&mut updates));
}

fn end_game(mut commands: Commands) {
    commands.remove_resource::<BotGame>();
}

/// Plays the player's card, then the bots until it's the player's turn again.
fn play_card(
    mut plays: MessageReader<PlayCard>,
    mut game: ResMut<BotGame>,
    mut updates: MessageWriter<TableUpdate>,
) {
    for &PlayCard(card) in plays.read() {
        match game.0.act(POV, Action::Play(card)) {
            Ok(update) => {
                updates.write(table_update(&game.0, &update));
                advance(&mut game.0, &mut updates);
            }
            Err(e) => warn!("Invalid play: {e}"),
        }
    }
}

fn new_game(updates: &mut MessageWriter<TableUpdate>) -> BotGame {
    let mut session = Session::new(Default::default());
    advance(&mut session, updates);
    BotGame(session)
}

/// Deals and plays the bots' cards until the player is to act, or the game is
/// over.
fn advance(session: &mut Session<Tressette>, updates: &mut MessageWriter<TableUpdate>) {
    loop {
        let update = match session.status() {
            Status::Over(_) => return,
            Status::Chance => match session.resolve_chance(&mut rand::rng()) {
                Ok(update) => update,
                Err(e) => {
                    warn!("Couldn't deal: {e}");
                    return;
                }
            },
            status => {
                let Some(&seat) = status.to_act().first() else {
                    return;
                };
                if seat == POV {
                    return;
                }
                // A bot only knows what its seat may see.
                let Some(card) = session.observe(seat).legal_cards().first().copied() else {
                    return;
                };
                match session.act(seat, Action::Play(card)) {
                    Ok(update) => update,
                    Err(e) => {
                        warn!("AI invalid play: {e}");
                        return;
                    }
                }
            }
        };
        updates.write(table_update(session, &update));
    }
}

/// Returns what the player may see of `update`, and of the game after it.
fn table_update(session: &Session<Tressette>, update: &UpdateOf<Tressette>) -> TableUpdate {
    let events = update
        .events()
        .for_seat(POV)
        .filter_map(|event| match event {
            Event::CardsReceived { cards } => Some(TableEvent::Dealt {
                hand: cards.to_vec(),
            }),
            &Event::CardPlayed { seat, card } => Some(TableEvent::Played { seat, card }),
            Event::TrickTaken { trick } => Some(TableEvent::TrickTaken {
                taker: trick.taker(),
            }),
            &Event::HandScored { score, .. } => Some(TableEvent::HandScored { score }),
            Event::GameWon { .. } => Some(TableEvent::GameOver),
            // Nothing on the table shows the rest.
            _ => None,
        })
        .collect();
    let view = session.observe(POV);
    TableUpdate {
        events,
        now: TableNow {
            to_act: session.status().to_act().first().copied(),
            playable: view.legal_cards().to_vec(),
            hand_sizes: view.hand_sizes(),
        },
    }
}
