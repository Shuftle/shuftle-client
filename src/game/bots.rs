//! A game against bots, run on this device.

use bevy::prelude::*;
use rand::{SeedableRng, rngs::StdRng};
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

/// What shuffles the deals.
#[derive(Resource)]
struct Shuffler(StdRng);

impl Default for Shuffler {
    fn default() -> Self {
        Self(StdRng::from_rng(&mut rand::rng()))
    }
}

pub struct BotsPlugin;

impl Plugin for BotsPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Shuffler>()
            .add_systems(OnEnter(AppState::InGame), start_game)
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

fn start_game(
    mut commands: Commands,
    mut shuffler: ResMut<Shuffler>,
    mut updates: MessageWriter<TableUpdate>,
) {
    commands.insert_resource(new_game(&mut shuffler, &mut updates));
}

fn restart_game(
    _: On<RestartGame>,
    mut commands: Commands,
    mut shuffler: ResMut<Shuffler>,
    mut updates: MessageWriter<TableUpdate>,
) {
    commands.insert_resource(new_game(&mut shuffler, &mut updates));
}

fn end_game(mut commands: Commands) {
    commands.remove_resource::<BotGame>();
}

/// Plays the player's card, then the bots until it's the player's turn again.
fn play_card(
    mut plays: MessageReader<PlayCard>,
    mut game: ResMut<BotGame>,
    mut shuffler: ResMut<Shuffler>,
    mut updates: MessageWriter<TableUpdate>,
) {
    for &PlayCard(card) in plays.read() {
        match game.0.act(POV, Action::Play(card)) {
            Ok(update) => {
                updates.write(table_update(&game.0, &update));
                advance(&mut game.0, &mut shuffler, &mut updates);
            }
            Err(e) => warn!("Invalid play: {e}"),
        }
    }
}

fn new_game(shuffler: &mut Shuffler, updates: &mut MessageWriter<TableUpdate>) -> BotGame {
    let mut session = Session::new(Default::default());
    advance(&mut session, shuffler, updates);
    BotGame(session)
}

/// Deals and plays the bots' cards until the player is to act, or the game is
/// over.
fn advance(
    session: &mut Session<Tressette>,
    shuffler: &mut Shuffler,
    updates: &mut MessageWriter<TableUpdate>,
) {
    loop {
        let update = match session.status() {
            Status::Over(_) => return,
            Status::Chance => match session.resolve_chance(&mut shuffler.0) {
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

#[cfg(test)]
mod tests {
    use bevy::{ecs::message::MessageCursor, state::app::StatesPlugin};
    use proptest::prelude::*;
    use shuftlib::tressette::{PerSeat, PerTeam, Team, TressetteCard};

    use super::*;
    use crate::state::StatePlugin;

    /// Cards in a dealt hand.
    const HAND: usize = 10;
    /// More plays than any game takes.
    const MOST_PLAYS: usize = 2_000;
    /// Cases for the properties that play a whole game.
    const GAMES: u32 = 32;

    /// The bots alone, in an app without a window, with the test in the
    /// table's place.
    struct Bots {
        app: App,
        told: MessageCursor<TableUpdate>,
    }

    impl Bots {
        fn new(seed: u64) -> Self {
            let mut app = App::new();
            app.add_plugins((MinimalPlugins, StatesPlugin, StatePlugin, BotsPlugin))
                .add_message::<TableUpdate>()
                .add_message::<PlayCard>()
                .insert_resource(Shuffler(StdRng::seed_from_u64(seed)));
            Self {
                app,
                told: MessageCursor::default(),
            }
        }

        /// Runs a frame, and returns what the table was told in it.
        fn update(&mut self) -> Vec<TableUpdate> {
            self.app.update();
            let messages = self.app.world().resource::<Messages<TableUpdate>>();
            self.told.read(messages).cloned().collect()
        }

        fn go_to(&mut self, state: AppState) -> Vec<TableUpdate> {
            self.app
                .world_mut()
                .resource_mut::<NextState<AppState>>()
                .set(state);
            self.update()
        }

        fn play(&mut self, card: TressetteCard) -> Vec<TableUpdate> {
            self.app.world_mut().write_message(PlayCard(card));
            self.update()
        }

        fn restart(&mut self) -> Vec<TableUpdate> {
            self.app.world_mut().trigger(RestartGame);
            self.update()
        }

        /// Plays the first playable card until the game is over, and returns
        /// everything the table was told.
        fn whole_game(&mut self) -> Vec<TableUpdate> {
            let mut all = self.go_to(AppState::InGame);
            for _ in 0..MOST_PLAYS {
                let Some(&card) = all.last().and_then(|update| update.now.playable.first()) else {
                    break;
                };
                let answer = self.play(card);
                // Without one, the game is stuck.
                if answer.is_empty() {
                    break;
                }
                all.extend(answer);
            }
            all
        }
    }

    fn events(updates: &[TableUpdate]) -> impl Iterator<Item = &TableEvent> {
        updates.iter().flat_map(|update| &update.events)
    }

    fn hands_dealt(updates: &[TableUpdate]) -> usize {
        events(updates)
            .filter(|event| matches!(event, TableEvent::Dealt { .. }))
            .count()
    }

    proptest! {
        #[test]
        fn a_new_game_can_be_asked_for(seed: u64) {
            let mut bots = Bots::new(seed);
            bots.go_to(AppState::InGame);

            let updates = bots.restart();

            prop_assert_eq!(hands_dealt(&updates), 1);
        }

        #[test]
        fn a_game_that_was_left_takes_no_more_cards(seed: u64) {
            let mut bots = Bots::new(seed);
            let updates = bots.go_to(AppState::InGame);
            let card = updates.last().and_then(|update| update.now.playable.first().copied());
            let card = card.ok_or_else(|| TestCaseError::fail("no card to play"))?;
            bots.go_to(AppState::Menu);

            prop_assert!(bots.play(card).is_empty());
        }
    }

    proptest! {
        #![proptest_config(ProptestConfig::with_cases(GAMES))]

        #[test]
        fn every_card_played_is_reported(seed: u64) {
            let mut left = PerSeat::from_fn(|_| 0);
            for update in Bots::new(seed).whole_game() {
                for event in &update.events {
                    match event {
                        TableEvent::Dealt { .. } => left = PerSeat::from_fn(|_| HAND),
                        &TableEvent::Played { seat, .. } => left[seat] -= 1,
                        _ => {}
                    }
                }
                prop_assert_eq!(update.now.hand_sizes, left);
            }
        }

        #[test]
        fn a_taken_trick_names_who_took_it(seed: u64) {
            let updates = Bots::new(seed).whole_game();

            let mut taken = 0;
            let mut to_lead = None;
            for event in events(&updates) {
                match event {
                    &TableEvent::TrickTaken { taker } => {
                        taken += 1;
                        to_lead = Some(taker);
                    }
                    &TableEvent::Played { seat, .. } => {
                        if let Some(taker) = to_lead.take() {
                            prop_assert_eq!(seat, taker);
                        }
                    }
                    // A new hand is led by the seat after the dealer.
                    TableEvent::Dealt { .. } => to_lead = None,
                    _ => {}
                }
            }
            prop_assert!(taken > 0);
        }

        #[test]
        fn the_score_of_the_game_is_reported_until_it_is_over(seed: u64) {
            let updates = Bots::new(seed).whole_game();

            let scores: Vec<PerTeam<u8>> = events(&updates)
                .filter_map(|event| match event {
                    &TableEvent::HandScored { score } => Some(score),
                    _ => None,
                })
                .collect();
            prop_assert!(!scores.is_empty());
            // The game's score only goes up, unlike a hand's points.
            for team in [Team::NorthSouth, Team::EastWest] {
                prop_assert!(scores.is_sorted_by_key(|score| score[team]));
            }
            prop_assert!(updates.last().is_some_and(|update| update
                .events
                .iter()
                .any(|event| matches!(event, TableEvent::GameOver))));
        }
    }
}
