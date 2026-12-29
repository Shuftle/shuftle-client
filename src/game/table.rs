//! A game at the table: the order things happen in.

mod cards;
mod markers;

use bevy::{
    ecs::{schedule::common_conditions::any_with_component, system::SystemId},
    prelude::*,
    time::DelayedCommandQueue,
    window::RequestRedraw,
};
use shuftlib::{
    engine::{Session, Status, UpdateOf},
    tressette::{Action, Event, PerTeam, Seat, Team, Tressette},
};

use self::{
    cards::{Card, CardsPlugin, EnablePovId, Spot, Travel, play_card, travel_start},
    markers::{MarkersPlugin, Pulse, spawn_markers},
};
use super::{
    felt::{Badge, Glow},
    layout::{Place, Side, TableLayout},
};
use crate::{
    assets::CardImages,
    state::{AppState, GameSession},
};

/// The seat of the player in front of the screen.
const POV: Seat = Seat::South;

/// The game, and what the POV player saw of its last step.
#[derive(Resource)]
struct GameState {
    session: Session<Tressette>,
    /// The events of the last step that the POV player may receive.
    last_events: Vec<Event>,
}

impl GameState {
    fn new() -> Self {
        Self {
            session: Session::new(Default::default()),
            last_events: Vec::new(),
        }
    }

    /// Keeps the events of `update` that the POV player may receive.
    fn record(&mut self, update: UpdateOf<Tressette>) {
        self.last_events = update.events().for_seat(POV).cloned().collect();
    }

    /// Returns the seat the game waits on, if any.
    fn to_act(&self) -> Option<Seat> {
        self.session.status().to_act().first().copied()
    }

    /// Returns whether the game is over.
    fn is_over(&self) -> bool {
        matches!(self.session.status(), Status::Over(_))
    }

    /// Returns the seat that took the trick completed by the last step, if
    /// any.
    fn trick_taker(&self) -> Option<Seat> {
        self.last_events.iter().find_map(|event| match event {
            Event::TrickTaken { trick } => Some(trick.taker()),
            _ => None,
        })
    }

    /// Returns the score of the game, if the last step ended a hand.
    fn hand_score(&self) -> Option<PerTeam<u8>> {
        self.last_events.iter().find_map(|event| match event {
            Event::HandScored { score, .. } => Some(*score),
            _ => None,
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
/// Seconds a bot "thinks" before playing.
const BOT_PLAY_DELAY: f32 = 0.7;

/// Colour of what shows whose turn it is.
const TURN_COLOR: Color = Color::srgb(1., 0.84, 0.45);

/// Colours of the POV player's team, and of the other one.
pub const US_COLOR: Color = Color::srgb(0.55, 0.78, 1.);
pub const THEM_COLOR: Color = Color::srgb(1., 0.6, 0.55);

pub struct GameLogic;

impl Plugin for GameLogic {
    fn build(&self, app: &mut App) {
        app.add_plugins((CardsPlugin, MarkersPlugin))
            .add_systems(OnEnter(AppState::InGame), init_scene)
            .add_systems(OnExit(AppState::InGame), cancel_delayed)
            .add_systems(OnExit(GameSession), end_game)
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
            .add_observer(restart_game)
            .init_resource::<SetupGameId>()
            .init_resource::<NonPovPlayId>()
            .init_resource::<HandleEffectId>()
            .init_resource::<CollectCardsId>()
            .init_resource::<DespawnAndContinueId>();
    }
}

/// Removes what a game kept, once it's over.
fn end_game(mut commands: Commands) {
    commands.remove_resource::<GameState>();
    commands.remove_resource::<ShownScore>();
    commands.remove_resource::<CardsBeingCollected>();
}

/// System called at the beginning of every game, once its images are loaded,
/// to set the table.
fn init_scene(
    mut commands: Commands,
    images: Res<CardImages>,
    glow: Res<Glow>,
    badge: Res<Badge>,
    setup_game_sys: Res<SetupGameId>,
) {
    commands.insert_resource(GameState::new());
    commands.insert_resource(ShownScore::default());
    commands.insert_resource(CardsBeingCollected::default());

    spawn_markers(&mut commands, &images, &glow, &badge);

    // Call system to setup game.
    commands.run_system(setup_game_sys.0);
}

#[derive(Resource)]
struct SetupGameId(SystemId);
impl FromWorld for SetupGameId {
    fn from_world(world: &mut World) -> Self {
        let id = world.register_system(setup_game);
        SetupGameId(id)
    }
}
/// One shot system that gets called after initial setup is done and every
/// time a new hand has to be dealt.
fn setup_game(
    mut commands: Commands,
    mut game: ResMut<GameState>,
    images: Res<CardImages>,
    layout: Res<TableLayout>,
    non_pov_play_id: Res<NonPovPlayId>,
    enable_pov_id: Res<EnablePovId>,
) {
    if matches!(game.session.status(), Status::Chance) {
        match game.session.resolve_chance(&mut rand::rng()) {
            Ok(update) => game.record(update),
            Err(e) => warn!("Couldn't deal: {e}"),
        }
    }

    // Only the POV player's cards are known: they come up into the hand from
    // below the screen, while the markers show how many the others got.
    for &card in game.session.observe(POV).hand() {
        let start = Place::Marker(Side::Bottom);
        let (at, size) = travel_start(&layout, start, card);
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

    players_play(&game, &mut commands, &non_pov_play_id, &enable_pov_id);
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

#[derive(Resource)]
struct HandleEffectId(SystemId);
impl FromWorld for HandleEffectId {
    fn from_world(world: &mut World) -> Self {
        let id = world.register_system(handle_effect);
        HandleEffectId(id)
    }
}
fn handle_effect(
    non_pov_play_id: Res<NonPovPlayId>,
    enable_pov_id: Res<EnablePovId>,
    collect_cards_id: Res<CollectCardsId>,
    mut commands: Commands,
    game: Res<GameState>,
    mut shown: ResMut<ShownScore>,
) {
    if game.trick_taker().is_none() {
        players_play(&game, &mut commands, &non_pov_play_id, &enable_pov_id);
        return;
    }

    commands
        .delayed()
        .secs(COLLECTION_DELAY)
        .run_system(collect_cards_id.0);
    if let Some(score) = game.hand_score() {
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

#[derive(Resource)]
struct CollectCardsId(SystemId);
impl FromWorld for CollectCardsId {
    fn from_world(world: &mut World) -> Self {
        let id = world.register_system(collect_cards);
        CollectCardsId(id)
    }
}

/// Sends the cards of the trick to whoever took it.
fn collect_cards(
    cards: Query<(Entity, &Spot)>,
    game: Res<GameState>,
    despawn_and_continue_id: Res<DespawnAndContinueId>,
    mut cards_being_collected: ResMut<CardsBeingCollected>,
    mut commands: Commands,
) {
    if let Some(taker) = game.trick_taker() {
        let mut count = 0;
        for (card, spot) in &cards {
            if matches!(spot, Spot::Trick(_)) {
                commands.entity(card).insert((
                    Spot::Taken(side(taker)),
                    Travel::then(despawn_and_continue_id.0),
                ));
                count += 1;
            }
        }
        cards_being_collected.0 = count;
    }
}

#[derive(Resource, Default)]
struct CardsBeingCollected(usize);

#[derive(Resource)]
struct DespawnAndContinueId(SystemId);
impl FromWorld for DespawnAndContinueId {
    fn from_world(world: &mut World) -> Self {
        let id = world.register_system(despawn_and_continue);
        DespawnAndContinueId(id)
    }
}
fn despawn_and_continue(
    cards: Query<(Entity, &Spot), Without<Travel>>,
    non_pov_play_id: Res<NonPovPlayId>,
    enable_pov_id: Res<EnablePovId>,
    setup_game_id: Res<SetupGameId>,
    game: Res<GameState>,
    mut cards_being_collected: ResMut<CardsBeingCollected>,
    mut commands: Commands,
) {
    // Decrement counter for the card that just arrived
    if cards_being_collected.0 > 0 {
        cards_being_collected.0 -= 1;
    }

    // If all cards have finished collecting
    if cards_being_collected.0 == 0 {
        for (card, spot) in &cards {
            if matches!(spot, Spot::Taken(_)) {
                commands.entity(card).despawn();
            }
        }

        // Check what to do next based on the last step
        if game.is_over() {
            commands.trigger(GameOver);
        } else if game.hand_score().is_some() {
            commands.run_system(setup_game_id.0);
        } else if game.trick_taker().is_some() {
            players_play(&game, &mut commands, &non_pov_play_id, &enable_pov_id);
        }
    }
}

/// Triggered once the game is over.
#[derive(Event)]
pub struct GameOver;

/// Trigger to start a new game once one is over.
#[derive(Event)]
pub struct RestartGame;

fn restart_game(
    _: On<RestartGame>,
    setup_game_id: Res<SetupGameId>,
    mut game: ResMut<GameState>,
    mut shown: ResMut<ShownScore>,
    card_query: Query<Entity, With<Card>>,
    mut commands: Commands,
) {
    for card_entity in card_query.iter() {
        commands.entity(card_entity).despawn();
    }
    // Reset game state
    *game = GameState::new();
    *shown = ShownScore::default();
    // Restart game
    commands.run_system(setup_game_id.0);
}

/// Drops what the game left to do later, like a bot's next play, so it
/// doesn't happen in the menu.
fn cancel_delayed(mut commands: Commands, mut queues: Query<(Entity, &mut DelayedCommandQueue)>) {
    for (entity, mut queue) in &mut queues {
        // Dropped on purpose, unlike commands someone forgot to apply.
        queue.queue.silence_drop_warning();
        commands.entity(entity).despawn();
    }
}

/// One shot system that determines whether it's the POV player's turn or not
/// and calls the correct system to handle the play operations.
fn players_play(
    game: &GameState,
    commands: &mut Commands,
    non_pov_play_id: &NonPovPlayId,
    enable_pov_id: &EnablePovId,
) {
    match game.to_act() {
        Some(POV) => commands.run_system(enable_pov_id.0),
        Some(_) => commands
            .delayed()
            .secs(BOT_PLAY_DELAY)
            .run_system(non_pov_play_id.0),
        None => {}
    }
}

#[derive(Resource)]
struct NonPovPlayId(SystemId);
impl FromWorld for NonPovPlayId {
    fn from_world(world: &mut World) -> Self {
        let id = world.register_system(non_pov_play);
        NonPovPlayId(id)
    }
}

/// One shot system called for non POV players: their card comes out of their
/// marker into the trick.
fn non_pov_play(
    mut game: ResMut<GameState>,
    mut commands: Commands,
    handle_effect_id: Res<HandleEffectId>,
    images: Res<CardImages>,
    layout: Res<TableLayout>,
) {
    let Some(seat) = game.to_act() else {
        return;
    };
    // A bot only knows what its seat may see.
    let Some(card) = game.session.observe(seat).legal_cards().first().copied() else {
        return;
    };
    match game.session.act(seat, Action::Play(card)) {
        Ok(update) => {
            game.record(update);
            let start = Place::Marker(side(seat));
            let (at, size) = travel_start(&layout, start, card);
            let transform = Transform::from_translation(at);
            let face = images.face(card);
            let card = Card(card);
            let spot = Spot::Trick(side(seat));
            let travel = Travel::then(handle_effect_id.0).starting_at(start);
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
        Err(e) => {
            warn!("AI invalid play: {e}");
        }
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
