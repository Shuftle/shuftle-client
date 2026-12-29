//! The cards on the table: where they are, how they move, and playing them.

use bevy::{
    ecs::schedule::common_conditions::any_with_component,
    prelude::*,
    sprite::{BorderRect, TextureSlicer},
    transform::TransformSystems,
};
use shuftlib::tressette::TressetteCard;

use super::{TURN_COLOR, put};
use crate::{
    game::{
        felt::{GLOW_FADE, Glow},
        layout::{Place, Side, TableLayout},
        messages::{PlayCard, TableNow},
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
        .add_observer(unglow_playable);
    }
}

/// This is called when the POV player taps or clicks one of their cards: if
/// the card can be played, it's picked.
pub(super) fn play_card(
    click: On<PointerClick>,
    playable: Query<&Card, With<Playable>>,
    mut hand: Query<(Entity, &Spot, &mut Sprite)>,
    mut plays: MessageWriter<PlayCard>,
    mut commands: Commands,
) {
    let Ok(card) = playable.get(click.entity) else {
        return;
    };
    plays.write(PlayCard(card.0));
    // Until it's their turn again, the hand looks neither playable nor dimmed,
    // and a second tap does nothing.
    for (entity, spot, mut sprite) in &mut hand {
        if *spot == Spot::Hand {
            commands.entity(entity).remove::<Playable>();
            sprite.color = Color::WHITE;
        }
    }
}

/// Puts every card where the layout wants its spot, moving it there if it's
/// travelling. Runs while a card travels, and when the layout changes, so cards
/// follow it as the window is resized or the phone rotated.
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
            commands.trigger(Arrived { entity });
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

pub(super) fn enable_pov(
    now: Res<TableNow>,
    mut commands: Commands,
    mut query: Query<(Entity, &Card, &Spot, &mut Sprite)>,
) {
    for (entity, card, spot, mut sprite) in query.iter_mut() {
        if *spot != Spot::Hand {
            continue;
        }
        if now.playable.contains(&card.0) {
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
}

/// A travelling card got to its spot.
#[derive(EntityEvent)]
pub(super) struct Arrived {
    pub entity: Entity,
}

impl Travel {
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

#[cfg(test)]
mod tests {
    use proptest::prelude::*;

    use super::{
        super::test_utils::{Table, cards, deal, deck},
        *,
    };

    /// Cases for properties, each of which starts an app.
    const CASES: u32 = 32;

    fn is_greyed(table: &mut Table, card: TressetteCard) -> bool {
        let entity = table.entity(card).expect("the card is on the table");
        let sprite = table.app.world().get::<Sprite>(entity);
        sprite.is_some_and(|sprite| sprite.color != Color::WHITE)
    }

    fn glows(table: &mut Table, card: TressetteCard) -> usize {
        let entity = table.entity(card).expect("the card is on the table");
        let children = table.app.world().get::<Children>(entity);
        children.map_or(0, |children| {
            children
                .iter()
                .filter(|&child| table.app.world().get::<PlayableGlow>(child).is_some())
                .count()
        })
    }

    #[test]
    fn a_tap_picks_a_playable_card_once() {
        let mut table = Table::new();
        let deck = deck();
        let (playable, other) = (deck[0], deck[1]);
        table.tell([deal(&[playable, other], &[playable])]);
        table.settle();

        table.tap(other);
        assert_eq!(table.picked(), []);
        table.tap(playable);
        assert_eq!(table.picked(), [playable]);
        table.tap(playable);
        assert_eq!(table.picked(), []);
    }

    proptest! {
        #![proptest_config(ProptestConfig::with_cases(CASES))]

        #[test]
        fn on_the_players_turn_only_playable_cards_stand_out(
            (hand, playable) in cards(1..=10).prop_flat_map(|hand| {
                let count = hand.len();
                (Just(hand.clone()), prop::sample::subsequence(hand, 1..=count))
            }),
        ) {
            let mut table = Table::new();

            table.tell([deal(&hand, &playable)]);
            table.settle();

            for &card in &hand {
                let can_play = playable.contains(&card);
                prop_assert_eq!(is_greyed(&mut table, card), !can_play);
                prop_assert_eq!(glows(&mut table, card), usize::from(can_play));
            }

            // Once a card is picked, none does until the next turn.
            table.tap(playable[0]);
            for &card in &hand {
                prop_assert!(!is_greyed(&mut table, card));
                prop_assert_eq!(glows(&mut table, card), 0);
            }
        }
    }
}
