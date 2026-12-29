//! A game at the table: shows the updates of a game one at a time, at a pace
//! the player can follow.

mod cards;
mod markers;

use std::collections::VecDeque;

use bevy::{
    ecs::schedule::common_conditions::any_with_component, prelude::*, time::DelayedCommandQueue,
    window::RequestRedraw,
};
use shuftlib::tressette::{Seat, Team, TressetteCard};

use self::{
    cards::{Arrived, Card, CardsPlugin, Spot, Travel, enable_pov, play_card, travel_start},
    markers::{MarkersPlugin, Pulse, spawn_markers},
};
use super::{
    felt::{Badge, Glow},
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

/// Colour of what shows whose turn it is.
const TURN_COLOR: Color = Color::srgb(1., 0.84, 0.45);

/// Colours of the POV player's team, and of the other one.
pub const US_COLOR: Color = Color::srgb(0.55, 0.78, 1.);
pub const THEM_COLOR: Color = Color::srgb(1., 0.6, 0.55);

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
                    any_with_component::<Travel>
                        .or_else(any_with_component::<Pulse>)
                        .or_else(any_with_component::<DelayedCommandQueue>),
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
fn init_scene(mut commands: Commands, images: Res<CardImages>, glow: Res<Glow>, badge: Res<Badge>) {
    commands.insert_resource(Playback::default());
    commands.insert_resource(TableNow::default());
    commands.insert_resource(ShownScore::default());
    commands.insert_resource(CardsBeingCollected::default());

    spawn_markers(&mut commands, &images, &glow, &badge);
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
