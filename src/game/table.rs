//! A game at the table: shows the updates of a game one at a time, at a pace
//! the player can follow.

mod cards;
mod markers;
#[cfg(test)]
mod test_utils;

use std::collections::VecDeque;

use bevy::{
    ecs::schedule::common_conditions::any_with_component, prelude::*, time::DelayedCommandQueue,
    window::RequestRedraw,
};
use shuftlib::tressette::{Seat, Team, TressetteCard};

use self::{
    cards::{Arrived, Card, CardsPlugin, Spot, Travel, enable_pov, play_card, travel_start},
    markers::{MarkersPlugin, spawn_markers},
};
use super::{
    layout::{Place, Side, TableLayout},
    messages::{POV, PlayCard, RestartGame, TableEvent, TableNow, TableSystems, TableUpdate},
};
use crate::{
    assets::CardImages,
    state::{AppState, GameSession},
};

/// The updates still to show, and the one on the table.
#[derive(Resource, Default)]
struct Playback {
    waiting: VecDeque<TableUpdate>,
    /// What happened in the update on the table.
    events: Vec<TableEvent>,
    /// Whether an update is being shown, so the next one has to wait.
    busy: bool,
}

impl Playback {
    /// Returns the seat that took the trick completed by the update on the
    /// table, if any.
    fn trick_taker(&self) -> Option<Seat> {
        self.events.iter().find_map(|event| match event {
            TableEvent::TrickTaken { taker } => Some(*taker),
            _ => None,
        })
    }

    /// Returns whether the update on the table ended the game.
    fn is_over(&self) -> bool {
        self.events
            .iter()
            .any(|event| matches!(event, TableEvent::GameOver))
    }

    /// Returns whether the next update starts with another player's card.
    fn next_is_another_play(&self) -> bool {
        self.waiting.front().is_some_and(|update| {
            update
                .events
                .iter()
                .any(|event| matches!(event, TableEvent::Played { seat, .. } if *seat != POV))
        })
    }
}

/// Returns the side of the screen `seat` sits at: the POV player at the
/// bottom, then the others in play order, counter-clockwise.
fn side(seat: Seat) -> Side {
    match seat {
        Seat::South => Side::Bottom,
        Seat::East => Side::Right,
        Seat::North => Side::Top,
        Seat::West => Side::Left,
    }
}

const COLLECTION_DELAY: f32 = 2.;
/// Seconds before another player's card is shown.
const PLAY_DELAY: f32 = 0.7;

/// Returns what the player at `seat` is called.
fn player_name(seat: Seat) -> String {
    if seat == POV {
        "You".into()
    } else {
        seat.to_string()
    }
}

/// Returns the names of the players of the POV player's team, the POV player
/// first, or of the other team.
pub fn team_names(ours: bool) -> String {
    let mut seats: Vec<_> = Seat::ALL
        .into_iter()
        .filter(|&seat| (seat.team() == POV.team()) == ours)
        .collect();
    seats.sort_by_key(|&seat| seat != POV);
    let names: Vec<_> = seats.into_iter().map(player_name).collect();
    names.join(" and ")
}

pub struct TablePlugin;

impl Plugin for TablePlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins((CardsPlugin, MarkersPlugin))
            // What the table and a game's source say to each other.
            .add_message::<TableUpdate>()
            .add_message::<PlayCard>()
            .configure_sets(Update, TableSystems::Source.before(TableSystems::Show))
            .add_systems(OnEnter(AppState::InGame), init_scene)
            .add_systems(OnExit(AppState::InGame), cancel_delayed)
            .add_systems(OnExit(GameSession), end_game)
            .add_systems(
                Update,
                receive_updates
                    .run_if(in_state(AppState::InGame).and_then(on_message::<TableUpdate>))
                    .in_set(TableSystems::Show),
            )
            .add_systems(
                Last,
                // Frames are only drawn on input, or while something here
                // needs them: what moves, and what only gets on while frames
                // are drawn.
                redraw.run_if(
                    any_with_component::<Travel>.or_else(any_with_component::<DelayedCommandQueue>),
                ),
            )
            .add_observer(card_arrived)
            .add_observer(restart_game);
    }
}

/// Removes what a game kept, once it's over.
fn end_game(mut commands: Commands) {
    commands.remove_resource::<Playback>();
    commands.remove_resource::<TableNow>();
    commands.remove_resource::<ShownScore>();
    commands.remove_resource::<CardsBeingCollected>();
}

/// System called at the beginning of every game, once its images are loaded,
/// to set the table.
fn init_scene(mut commands: Commands, images: Res<CardImages>) {
    commands.insert_resource(Playback::default());
    commands.insert_resource(TableNow::default());
    commands.insert_resource(ShownScore::default());
    commands.insert_resource(CardsBeingCollected::default());

    spawn_markers(&mut commands, &images);
}

/// Queues the updates that came in, and starts showing them if the table is
/// idle.
fn receive_updates(
    mut updates: MessageReader<TableUpdate>,
    mut playback: ResMut<Playback>,
    mut commands: Commands,
) {
    playback.waiting.extend(updates.read().cloned());
    if !playback.busy {
        playback.busy = true;
        commands.run_system_cached(show_next);
    }
}

/// Puts the next update on the table, if there's one.
fn show_next(
    mut commands: Commands,
    mut playback: ResMut<Playback>,
    mut now: ResMut<TableNow>,
    cards: Query<(Entity, &Card, &Spot)>,
    images: Res<CardImages>,
    layout: Res<TableLayout>,
) {
    let Some(update) = playback.waiting.pop_front() else {
        playback.busy = false;
        return;
    };
    *now = update.now;
    playback.events = update.events;
    // A played card has to get to the trick before the table goes on.
    let mut card_moving = false;
    let mut dealt = false;
    for event in &playback.events {
        match event {
            TableEvent::Dealt { hand } => {
                deal(&mut commands, hand, &images, &layout);
                dealt = true;
            }
            &TableEvent::Played { seat, card } if seat == POV => {
                if let Some((entity, ..)) = cards
                    .iter()
                    .find(|(_, held, spot)| held.0 == card && **spot == Spot::Hand)
                {
                    commands
                        .entity(entity)
                        .insert((Spot::Trick(side(seat)), Travel::default()));
                    card_moving = true;
                }
            }
            &TableEvent::Played { seat, card } => {
                play_from_marker(&mut commands, seat, card, &images, &layout);
                card_moving = true;
            }
            TableEvent::TrickTaken { .. }
            | TableEvent::HandScored { .. }
            | TableEvent::GameOver => {}
        }
    }
    if dealt {
        commands.run_system_cached(finish_update);
    } else if !card_moving {
        commands.run_system_cached(handle_effect);
    }
}

/// Only the POV player's cards are known: they come up into the hand from
/// below the screen, while the markers show how many the others got.
fn deal(
    commands: &mut Commands,
    hand: &[TressetteCard],
    images: &CardImages,
    layout: &TableLayout,
) {
    for &card in hand {
        let start = Place::Marker(Side::Bottom);
        let (at, size) = travel_start(layout, start, card);
        let transform = Transform::from_translation(at);
        let face = images.face(card);
        let card = Card(card);
        let spot = Spot::Hand;
        let travel = Travel::default().starting_at(start);
        let scoped = DespawnOnExit(AppState::InGame);
        commands.spawn_scene(bsn! {
            card
            spot
            travel
            scoped
            transform
            Sprite { image: {face}, custom_size: {Some(size)} }
            // Sprites only get taps and clicks when they're pickable.
            Pickable
            on(play_card)
        });
    }
}

/// Another player's card comes out of their marker into the trick.
fn play_from_marker(
    commands: &mut Commands,
    seat: Seat,
    card: TressetteCard,
    images: &CardImages,
    layout: &TableLayout,
) {
    let start = Place::Marker(side(seat));
    let (at, size) = travel_start(layout, start, card);
    let transform = Transform::from_translation(at);
    let face = images.face(card);
    let card = Card(card);
    let spot = Spot::Trick(side(seat));
    let travel = Travel::default().starting_at(start);
    let scoped = DespawnOnExit(AppState::InGame);
    commands.spawn_scene(bsn! {
        card
        spot
        travel
        scoped
        transform
        Sprite { image: {face}, custom_size: {Some(size)} }
    });
}

/// Once an update is fully shown: lets the player play if it's their turn, and
/// moves on to the next one.
fn finish_update(playback: Res<Playback>, now: Res<TableNow>, mut commands: Commands) {
    if now.to_act == Some(POV) {
        commands.run_system_cached(enable_pov);
    }
    if playback.next_is_another_play() {
        commands
            .delayed()
            .secs(PLAY_DELAY)
            .run_system_cached(show_next);
    } else {
        commands.run_system_cached(show_next);
    }
}

/// Goes on once a card is where it was going: a played card in the trick, or a
/// collected one with whoever took it. A card arriving in the hand changes
/// nothing.
fn card_arrived(
    arrived: On<Arrived>,
    cards: Query<(Entity, &Spot)>,
    playback: Res<Playback>,
    mut cards_being_collected: ResMut<CardsBeingCollected>,
    mut commands: Commands,
) {
    match cards.get(arrived.entity) {
        Ok((_, Spot::Trick(_))) => commands.run_system_cached(handle_effect),
        Ok((_, Spot::Taken(_))) => {
            cards_being_collected.0 = cards_being_collected.0.saturating_sub(1);
            if cards_being_collected.0 > 0 {
                return;
            }
            for (card, spot) in &cards {
                if matches!(spot, Spot::Taken(_)) {
                    commands.entity(card).despawn();
                }
            }
            if playback.is_over() {
                commands.trigger(GameOver);
            } else {
                commands.run_system_cached(finish_update);
            }
        }
        Ok((_, Spot::Hand)) | Err(_) => {}
    }
}

/// Runs once the update's card, if any, is on the table.
fn handle_effect(playback: Res<Playback>, mut commands: Commands, mut shown: ResMut<ShownScore>) {
    if playback.trick_taker().is_none() {
        commands.run_system_cached(finish_update);
        return;
    }

    commands
        .delayed()
        .secs(COLLECTION_DELAY)
        .run_system_cached(collect_cards);
    for event in &playback.events {
        if let TableEvent::HandScored { score } = event {
            let us = POV.team();
            let them = if us == Team::NorthSouth {
                Team::EastWest
            } else {
                Team::NorthSouth
            };
            *shown = ShownScore {
                us: score[us],
                them: score[them],
            };
        }
    }
}

/// Moves and sizes a sprite, touching it only if that changes anything: a
/// change makes Bevy redo its transforms and rendering data.
fn put(transform: &mut Mut<Transform>, sprite: &mut Mut<Sprite>, at: Vec3, size: Vec2) {
    if transform.translation != at {
        transform.translation = at;
    }
    if sprite.custom_size != Some(size) {
        sprite.custom_size = Some(size);
    }
}

/// Sends the cards of the trick to whoever took it.
fn collect_cards(
    cards: Query<(Entity, &Spot)>,
    playback: Res<Playback>,
    mut cards_being_collected: ResMut<CardsBeingCollected>,
    mut commands: Commands,
) {
    if let Some(taker) = playback.trick_taker() {
        let mut count = 0;
        for (card, spot) in &cards {
            if matches!(spot, Spot::Trick(_)) {
                commands
                    .entity(card)
                    .insert((Spot::Taken(side(taker)), Travel::default()));
                count += 1;
            }
        }
        cards_being_collected.0 = count;
    }
}

#[derive(Resource, Default)]
struct CardsBeingCollected(usize);

/// Triggered once the game is over.
#[derive(Event)]
pub struct GameOver;

/// Clears the table for the new game.
fn restart_game(
    _: On<RestartGame>,
    mut playback: ResMut<Playback>,
    mut shown: ResMut<ShownScore>,
    card_query: Query<Entity, With<Card>>,
    mut commands: Commands,
) {
    for card_entity in card_query.iter() {
        commands.entity(card_entity).despawn();
    }
    *playback = Playback::default();
    *shown = ShownScore::default();
}

/// Drops what the game left to do later, like showing the next card, so it
/// doesn't happen in the menu.
fn cancel_delayed(mut commands: Commands, mut queues: Query<(Entity, &mut DelayedCommandQueue)>) {
    for (entity, mut queue) in &mut queues {
        // Dropped on purpose, unlike commands someone forgot to apply.
        queue.queue.silence_drop_warning();
        commands.entity(entity).despawn();
    }
}

/// The score to show: the POV player's team's, and the other team's.
#[derive(Resource, Default)]
pub struct ShownScore {
    pub us: u8,
    pub them: u8,
}

/// Asks for another frame.
fn redraw(mut redraw: MessageWriter<RequestRedraw>) {
    redraw.write(RequestRedraw);
}

#[cfg(test)]
mod tests {
    use proptest::prelude::*;
    use shuftlib::tressette::PerTeam;

    use super::{
        test_utils::{Table, UPRIGHT, cards, deal, deck, other_seat, played, update},
        *,
    };

    /// Frames shorter than the pause before another player's card.
    const WITHIN_THE_PAUSE: usize = 5;
    /// Frames between a pause and a travel followed by a pause.
    const WITHIN_THE_TRAVEL_AND_PAUSE: usize = 8;
    /// Cases for properties, each of which starts an app.
    const CASES: u32 = 32;

    /// `seat` plays `card`, which completes the trick and then does `more`.
    fn last_of_trick(seat: Seat, card: TressetteCard, more: Vec<TableEvent>) -> TableUpdate {
        let mut events = vec![
            TableEvent::Played { seat, card },
            TableEvent::TrickTaken { taker: seat },
        ];
        events.extend(more);
        update(events)
    }

    proptest! {
        #![proptest_config(ProptestConfig::with_cases(CASES))]

        #[test]
        fn dealt_cards_land_sorted_in_the_hand(hand in cards(1..=10)) {
            let mut table = Table::new();

            table.tell([deal(&hand, &[])]);
            table.settle();

            let mut sorted = hand.clone();
            sorted.sort();
            for (index, card) in sorted.into_iter().enumerate() {
                let slot = table.place(Place::Hand { index, count: hand.len() });
                prop_assert_eq!(table.position(card), Some(slot));
            }
        }

        #[test]
        fn another_players_card_reaches_the_trick_after_a_pause(
            seat in other_seat(),
            two in cards(2),
        ) {
            let mut table = Table::new();

            table.tell([deal(&two[..1], &[]), played(seat, two[1])]);
            table.pass(WITHIN_THE_PAUSE);
            prop_assert_eq!(table.position(two[1]), None);
            table.settle();

            let trick = table.place(Place::Trick(side(seat)));
            prop_assert_eq!(table.position(two[1]), Some(trick));
        }

        #[test]
        fn the_score_is_shown_once_a_hand_ends(north_south: u8, east_west: u8) {
            let mut table = Table::new();
            let score = PerTeam::from_fn(|team| match team {
                Team::NorthSouth => north_south,
                Team::EastWest => east_west,
            });

            table.tell([last_of_trick(
                Seat::East,
                deck()[0],
                vec![TableEvent::HandScored { score }],
            )]);
            table.settle();

            let shown = table.app.world().resource::<ShownScore>();
            prop_assert_eq!((shown.us, shown.them), (north_south, east_west));
        }
    }

    #[test]
    fn the_players_card_goes_to_the_trick_once_it_is_confirmed() {
        let mut table = Table::new();
        let (other, card) = (deck()[0], deck()[1]);
        table.tell([deal(&[other, card], &[card])]);
        table.settle();
        let in_hand = table.position(card);

        table.tap(card);
        table.settle();
        assert_eq!(table.position(card), in_hand);

        table.tell([played(POV, card)]);
        table.settle();
        assert_eq!(
            table.position(card),
            Some(table.place(Place::Trick(Side::Bottom)))
        );
    }

    #[test]
    fn a_card_is_shown_once_the_one_before_it_has_arrived() {
        let mut table = Table::new();
        let deck = deck();
        table.tell([
            deal(&deck[..1], &[]),
            played(Seat::East, deck[1]),
            played(Seat::North, deck[2]),
        ]);
        table.pass_until(|table| table.position(deck[1]).is_some());

        // Longer than the pause alone, shorter than the travel and the pause.
        table.pass(WITHIN_THE_TRAVEL_AND_PAUSE);

        assert_eq!(table.position(deck[2]), None);
    }

    #[test]
    fn cards_follow_the_screen_when_it_changes() {
        let mut table = Table::new();
        let card = deck()[0];
        table.tell([deal(&[card], &[])]);
        table.settle();

        table.resize(UPRIGHT);
        table.settle();

        let slot = table.place(Place::Hand { index: 0, count: 1 });
        assert_eq!(table.position(card), Some(slot));
        let size = table.size(Place::Hand { index: 0, count: 1 });
        assert_eq!(table.card_size(card), Some(size));
    }

    #[test]
    fn the_players_card_is_shown_without_a_pause() {
        let mut table = Table::new();
        let card = deck()[0];

        table.tell([deal(&[card], &[]), played(POV, card)]);
        table.pass(WITHIN_THE_PAUSE);

        let trick = table.place(Place::Trick(Side::Bottom));
        assert_eq!(table.position(card), Some(trick));
    }

    #[test]
    fn a_finished_trick_is_collected() {
        let mut table = Table::new();
        let deck = deck();
        let (mine, kept) = (deck[0], deck[1]);

        table.tell([
            deal(&[mine, kept], &[]),
            played(Seat::East, deck[2]),
            played(Seat::North, deck[3]),
            played(Seat::West, deck[4]),
            last_of_trick(POV, mine, Vec::new()),
        ]);
        table.settle();

        assert_eq!(table.cards_on_table(), 1);
        assert!(table.entity(kept).is_some());
        assert_eq!(table.games_over(), 0);
    }

    #[test]
    fn the_game_ends_after_the_last_trick_is_collected() {
        let mut table = Table::new();

        table.tell([last_of_trick(
            Seat::East,
            deck()[0],
            vec![TableEvent::GameOver],
        )]);
        table.pass(WITHIN_THE_PAUSE);
        assert_eq!(table.games_over(), 0);
        table.settle();

        assert_eq!(table.games_over(), 1);
        assert_eq!(table.cards_on_table(), 0);
    }

    #[test]
    fn a_new_game_starts_from_an_empty_table() {
        let mut table = Table::new();
        let deck = deck();
        let score = PerTeam::from_fn(|_| 1);
        table.tell([
            deal(&deck[..2], &[]),
            last_of_trick(Seat::East, deck[2], vec![TableEvent::HandScored { score }]),
        ]);
        table.settle();

        table.app.world_mut().trigger(RestartGame);
        table.pass(1);

        assert_eq!(table.cards_on_table(), 0);
        let shown = table.app.world().resource::<ShownScore>();
        assert_eq!((shown.us, shown.them), (0, 0));
        table.tell([deal(&deck[..2], &[])]);
        table.settle();
        assert_eq!(table.cards_on_table(), 2);
    }

    #[test]
    fn leaving_a_game_leaves_nothing_behind() {
        let mut table = Table::new();
        let deck = deck();
        table.tell([deal(&deck[..1], &[]), played(Seat::East, deck[1])]);
        table.pass(3);

        table.go_to(AppState::Menu);
        assert_eq!(table.cards_on_table(), 0);
        table.go_to(AppState::InGame);
        table.tell([deal(&deck[..1], &[]), played(Seat::East, deck[1])]);
        table.pass(WITHIN_THE_PAUSE);

        // What the left game was waiting to show doesn't hurry the new one.
        assert_eq!(table.position(deck[1]), None);
    }

    #[test]
    fn frames_are_asked_for_while_a_card_moves() {
        let mut table = Table::new();
        table.settle();
        let asked = |table: &mut Table| {
            let messages = table
                .app
                .world_mut()
                .resource_mut::<Messages<RequestRedraw>>()
                .drain()
                .count();
            messages > 0
        };
        asked(&mut table);
        table.pass(1);
        assert!(!asked(&mut table));

        table.tell([deal(&deck()[..1], &[])]);
        table.pass(1);

        assert!(asked(&mut table));
    }
}
