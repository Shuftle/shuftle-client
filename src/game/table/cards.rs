//! The cards on the table: where they are, how they move, and playing them.

use bevy::{
    ecs::{schedule::common_conditions::any_with_component, system::SystemId},
    prelude::*,
    sprite::{BorderRect, TextureSlicer},
    transform::TransformSystems,
};
use shuftlib::tressette::{Action, TressetteCard};

use super::{GameState, HandleEffectId, POV, TURN_COLOR, put};
use crate::{
    game::{
        felt::{GLOW_FADE, Glow},
        layout::{Place, Side, TableLayout},
    },
    state::AppState,
};

/// Seconds a card takes to move between places.
const TRAVEL_SECS: f32 = 0.3;
/// Tint of the cards in the hand that can't be played.
const UNPLAYABLE_TINT: Color = Color::linear_rgb(0.3, 0.3, 0.3);
/// How far off its slot a hand card can be before it moves there rather than
/// jumping.
const SNAP_DISTANCE: f32 = 0.5;
/// How opaque the glow around the cards the POV player can play is, in the turn
/// colour, and how far it reaches past their edges.
const PLAYABLE_ALPHA: f32 = 0.85;
const PLAYABLE_REACH: f32 = 6.;
/// Depth of that glow, below every card in the hand.
const PLAYABLE_GLOW_Z: f32 = 0.5;

/// Drawing order: hand cards are 1 and up, in hand order. Cards in the same
/// layer are ordered by [`card_order`], so overlapping ones don't flicker.
const TRICK_Z: f32 = 30.;
const TRAVEL_Z: f32 = 40.;

/// Returns a depth offset, below 1, that's different for every card.
fn card_order(card: TressetteCard) -> f32 {
    (card.suit() as usize * 10 + card.rank() as usize) as f32 * 0.01
}

pub(super) struct CardsPlugin;

impl Plugin for CardsPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(
            Update,
            place_cards
                .run_if(any_with_component::<Travel>.or_else(resource_changed::<TableLayout>))
                .run_if(in_state(AppState::InGame)),
        )
        .add_systems(
            PostUpdate,
            fit_playable_glows
                .before(TransformSystems::Propagate)
                .run_if(any_with_component::<PlayableGlow>),
        )
        .add_observer(glow_playable)
        .add_observer(unglow_playable)
        .init_resource::<EnablePovId>();
    }
}

/// This is called when the POV player taps or clicks one of their cards: if
/// it's their turn and the card can be played, it's played.
pub(super) fn play_card(
    click: On<PointerClick>,
    mut game: ResMut<GameState>,
    playable: Query<&Card, With<Playable>>,
    mut hand: Query<(Entity, &Spot, &mut Sprite)>,
    handle_effect_id: Res<HandleEffectId>,
    mut commands: Commands,
) {
    // The game itself says whose turn it is right away, even for a second
    // tap in the same frame.
    if game.to_act() != Some(POV) {
        return;
    }
    let clicked = click.entity;
    let Ok(card) = playable.get(clicked) else {
        return;
    };
    match game.session.act(POV, Action::Play(card.0)) {
        Ok(update) => {
            game.record(update);
            commands
                .entity(clicked)
                .insert((Spot::Trick(Side::Bottom), Travel::then(handle_effect_id.0)));
            // Until it's their turn again, the hand looks neither playable nor
            // dimmed.
            for (entity, spot, mut sprite) in &mut hand {
                if *spot == Spot::Hand {
                    commands.entity(entity).remove::<Playable>();
                    sprite.color = Color::WHITE;
                }
            }
        }
        Err(e) => {
            warn!("Invalid play: {e}");
        }
    }
}

/// Puts every card where the layout wants its spot, moving it there if it's
/// travelling. Runs every frame, so cards follow the layout as the window is
/// resized or the phone rotated.
fn place_cards(
    layout: Res<TableLayout>,
    time: Res<Time>,
    mut commands: Commands,
    mut cards: Query<(
        Entity,
        &Card,
        &Spot,
        &mut Transform,
        &mut Sprite,
        Option<&mut Travel>,
    )>,
) {
    // The hand is kept sorted.
    let mut hand: Vec<_> = cards
        .iter()
        .filter(|(_, _, spot, ..)| **spot == Spot::Hand)
        .map(|(entity, card, ..)| (card.0, entity))
        .collect();
    hand.sort();

    for (entity, card, spot, mut transform, mut sprite, travel) in &mut cards {
        let order = card_order(card.0);
        let (place, z) = match *spot {
            Spot::Hand => {
                let index = hand.iter().position(|&(_, e)| e == entity).unwrap_or(0);
                let count = hand.len();
                (Place::Hand { index, count }, 1. + index as f32)
            }
            Spot::Trick(side) => (Place::Trick(side), TRICK_Z + order),
            Spot::Taken(side) => (Place::Marker(side), TRICK_Z + order),
        };
        let target = layout.position(place).extend(z);
        let size = layout.card_size(place);

        let Some(mut travel) = travel else {
            if *spot == Spot::Hand
                && transform.translation.with_z(z).distance(target) >= SNAP_DISTANCE
            {
                // Move rather than jump to a new slot, as when two rows merge
                // into one.
                commands.entity(entity).insert(Travel::default());
            } else {
                put(&mut transform, &mut sprite, target, size);
            }
            continue;
        };
        // A start place follows the layout for as long as the card travels, as
        // the window can still get its real size, or the phone be rotated.
        let (from, from_size) = match travel.start {
            Some(start) => travel_start(&layout, start, card.0),
            None => *travel
                .from
                .get_or_insert((transform.translation, sprite.custom_size.unwrap_or(size))),
        };
        travel.elapsed += time.delta_secs();
        let progress = (travel.elapsed / TRAVEL_SECS).min(1.);
        let eased = progress * progress * (3. - 2. * progress);
        put(
            &mut transform,
            &mut sprite,
            from.lerp(target, eased).with_z(TRAVEL_Z + order),
            from_size.lerp(size, eased),
        );
        if progress >= 1. {
            put(&mut transform, &mut sprite, target, size);
            commands.entity(entity).remove::<Travel>();
            if let Some(system_id) = travel.on_arrival {
                commands.run_system(system_id);
            }
        }
    }
}

/// Returns where `card` is, and its size, as it sets off from `start`.
pub(super) fn travel_start(
    layout: &TableLayout,
    start: Place,
    card: TressetteCard,
) -> (Vec3, Vec2) {
    (
        layout.position(start).extend(TRAVEL_Z + card_order(card)),
        layout.card_size(start),
    )
}

#[derive(Resource)]
pub(super) struct EnablePovId(pub(super) SystemId);
impl FromWorld for EnablePovId {
    fn from_world(world: &mut World) -> Self {
        let id = world.register_system(enable_pov);
        EnablePovId(id)
    }
}

fn enable_pov(
    game: Res<GameState>,
    mut commands: Commands,
    mut query: Query<(Entity, &Card, &Spot, &mut Sprite)>,
) {
    let view = game.session.observe(POV);
    let playable = view.legal_cards();
    for (entity, card, spot, mut sprite) in query.iter_mut() {
        if *spot != Spot::Hand {
            continue;
        }
        if playable.contains(&card.0) {
            commands.entity(entity).insert(Playable);
            sprite.color = Color::WHITE;
        } else {
            commands.entity(entity).remove::<Playable>();
            sprite.color = UNPLAYABLE_TINT;
        }
    }
}

/// A card whose face is shown.
#[derive(Component, Clone)]
pub(super) struct Card(pub(super) TressetteCard);

/// Where a card belongs on the table.
#[derive(Component, Clone, Copy, PartialEq)]
pub(super) enum Spot {
    /// In the POV player's hand.
    Hand,
    /// Played in the trick by the player at this side.
    Trick(Side),
    /// In a trick taken by the player at this side.
    Taken(Side),
}

/// Moves a card to its spot instead of putting it there.
#[derive(Component, Clone, Default)]
pub(super) struct Travel {
    /// Where the card sets off from, if not where it is.
    start: Option<Place>,
    /// Where the card started from, and its size there, once it's moving,
    /// when it has no `start`.
    from: Option<(Vec3, Vec2)>,
    elapsed: f32,
    /// Run when the card gets there.
    on_arrival: Option<SystemId>,
}

impl Travel {
    pub(super) fn then(on_arrival: SystemId) -> Self {
        Self {
            on_arrival: Some(on_arrival),
            ..default()
        }
    }

    /// Sets off from `start`, wherever the layout has it while the card
    /// travels: the window may not have its real size yet when the card is
    /// spawned.
    pub(super) fn starting_at(self, start: Place) -> Self {
        Self {
            start: Some(start),
            ..self
        }
    }
}

#[derive(Component, Default, Clone)]
pub(super) struct Playable;

/// The glow behind a card that can be played.
#[derive(Component)]
struct PlayableGlow;

/// Puts a glow behind a card once it can be played.
fn glow_playable(add: On<Add<Playable>>, glow: Res<Glow>, mut commands: Commands) {
    commands.entity(add.entity).with_child((
        PlayableGlow,
        Sprite {
            image: glow.0.clone(),
            color: TURN_COLOR.with_alpha(PLAYABLE_ALPHA),
            // Sliced, so the glow fades out over the same width around any
            // card, starting at its edges.
            image_mode: SpriteImageMode::Sliced(TextureSlicer {
                border: BorderRect::all(GLOW_FADE),
                max_corner_scale: PLAYABLE_REACH / GLOW_FADE,
                ..default()
            }),
            ..default()
        },
    ));
}

/// Takes the glow away once a card can't be played anymore.
fn unglow_playable(
    remove: On<Remove<Playable>>,
    children: Query<&Children>,
    glows: Query<(), With<PlayableGlow>>,
    mut commands: Commands,
) {
    for child in children.iter_descendants(remove.entity) {
        if glows.contains(child) {
            // The card may be on its way out, with its glow.
            commands.entity(child).try_despawn();
        }
    }
}

/// Sizes the glows of playable cards to their cards, and keeps them below
/// every card in the hand.
fn fit_playable_glows(
    cards: Query<(&Sprite, &Transform), Without<PlayableGlow>>,
    mut glows: Query<(&ChildOf, &mut Sprite, &mut Transform), With<PlayableGlow>>,
) {
    for (child_of, mut sprite, mut transform) in &mut glows {
        let Ok((card, card_transform)) = cards.get(child_of.parent()) else {
            continue;
        };
        let Some(card_size) = card.custom_size else {
            continue;
        };
        let size = card_size + Vec2::splat(PLAYABLE_REACH * 2.);
        if sprite.custom_size != Some(size) {
            sprite.custom_size = Some(size);
        }
        let z = PLAYABLE_GLOW_Z - card_transform.translation.z;
        if transform.translation.z != z {
            transform.translation.z = z;
        }
    }
}
