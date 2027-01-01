//! The other players around the table: their card backs, how many cards they
//! hold, their names and whose turn it is.

use bevy::{ecs::schedule::common_conditions::any_with_component, prelude::*};
use shuftlib::tressette::Seat;

use super::{THEM_COLOR, TURN_COLOR, US_COLOR, put, side};
use crate::{
    assets::CardImages,
    game::{
        felt::{Badge, Glow},
        layout::{Place, TableLayout},
        messages::{POV, TableNow, TableSystems},
    },
    state::AppState,
    ui::text::regular,
};

/// Returns the colour of the team `seat` plays for.
fn team_color(seat: Seat) -> Color {
    if seat.team() == POV.team() {
        US_COLOR
    } else {
        THEM_COLOR
    }
}

/// Size of a turn glow, relative to its marker.
const GLOW_SCALE: f32 = 1.7;
/// A turn glow's opacity swings this much either side of its middle, once a
/// second.
const PULSE_MIDDLE: f32 = 0.55;
const PULSE_SWING: f32 = 0.3;
/// Height of the card count, as a share of its badge's, and its colour, dark on
/// the white badge.
const COUNT_SHARE: f32 = 0.6;
const COUNT_COLOR: Color = Color::srgb(0.1, 0.1, 0.1);
/// Depth of a badge, over its marker.
const BADGE_Z: f32 = 1.;
/// Depth of a marker.
const MARKER_Z: f32 = 20.;

pub(super) struct MarkersPlugin;

impl Plugin for MarkersPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(
            Update,
            (
                place_markers.run_if(
                    resource_exists_and_changed::<TableNow>
                        .or_else(resource_changed::<TableLayout>),
                ),
                show_turn.run_if(
                    any_with_component::<Pulse>
                        .or_else(resource_exists_and_changed::<TableNow>)
                        .or_else(resource_changed::<TableLayout>),
                ),
            )
                .run_if(in_state(AppState::InGame))
                .after(TableSystems::Show),
        );
    }
}

/// Spawns the markers of the players other than the POV one.
pub(super) fn spawn_markers(
    commands: &mut Commands,
    images: &CardImages,
    glow: &Glow,
    badge: &Badge,
) {
    let scoped = DespawnOnExit(AppState::InGame);

    // The other players are shown by a card back with how many cards they
    // hold, named in their team's colour and glowing when it's their turn.
    let card_back = images.back.clone();
    for seat in Seat::ALL.into_iter().filter(|&seat| seat != POV) {
        let marker = Marker(seat);
        let name = seat.to_string();
        let color = team_color(seat);
        let scoped = scoped.clone();
        commands.spawn_scene(bsn! {
            marker
            scoped
            Sprite { image: {card_back.clone()} }
            Children [
                MarkerBadge
                Sprite { image: {badge.0.clone()} }
                Children [
                    MarkerCount
                    Text2d
                    TextFont { font: {regular()} }
                    TextColor(COUNT_COLOR)
                    Transform { translation: {Vec3::Z} }
                ]
                --
                MarkerName
                Text2d({name})
                TextFont { font: {regular()} }
                TextColor({color})
                --
                TurnGlow
                Sprite { image: {glow.0.clone()} }
                Transform { translation: {Vec3::NEG_Z} }
                Visibility::Hidden
            ]
        });
    }
}

/// Places the other players' markers, showing how many cards they hold.
/// Shows whose turn it is: a glow pulsing behind the marker of the player to
/// play. The POV player's turn shows in the glow around their playable cards.
fn show_turn(
    layout: Res<TableLayout>,
    now: Res<TableNow>,
    time: Res<Time>,
    markers: Query<(&Marker, &Children)>,
    mut glows: Query<(&mut Sprite, &mut Visibility), With<TurnGlow>>,
    mut commands: Commands,
) {
    let to_act = now.to_act;
    for (marker, children) in &markers {
        for &child in children {
            let Ok((mut sprite, mut visibility)) = glows.get_mut(child) else {
                continue;
            };
            if to_act != Some(marker.0) {
                if visibility.set_if_neq(Visibility::Hidden) {
                    commands.entity(child).remove::<Pulse>();
                }
                continue;
            }
            if visibility.set_if_neq(Visibility::Inherited) {
                commands.entity(child).insert(Pulse);
            }
            let size = layout.card_size(Place::Marker(side(marker.0))) * GLOW_SCALE;
            if sprite.custom_size != Some(size) {
                sprite.custom_size = Some(size);
            }
            let pulse =
                PULSE_MIDDLE + PULSE_SWING * (time.elapsed_secs() * std::f32::consts::TAU).sin();
            sprite.color = TURN_COLOR.with_alpha(pulse);
        }
    }
}

/// Sets the size of a marker's text, if it's a new one.
fn resize(mut font: Mut<TextFont>, size: f32) {
    let size = FontSize::Px(size);
    if font.font_size != size {
        font.font_size = size;
    }
}

fn place_markers(
    layout: Res<TableLayout>,
    now: Res<TableNow>,
    mut markers: Query<(&Marker, &Children, &mut Transform, &mut Sprite)>,
    mut badges: Query<
        (&Children, &mut Transform, &mut Sprite),
        (With<MarkerBadge>, Without<Marker>),
    >,
    mut counts: Query<(&mut Text2d, &mut TextFont), (With<MarkerCount>, Without<MarkerName>)>,
    mut names: Query<
        (&mut Transform, &mut TextFont),
        (With<MarkerName>, Without<Marker>, Without<MarkerBadge>),
    >,
) {
    for (marker, children, mut transform, mut sprite) in &mut markers {
        let place = Place::Marker(side(marker.0));
        let size = layout.card_size(place);
        put(
            &mut transform,
            &mut sprite,
            layout.position(place).extend(MARKER_Z),
            size,
        );

        let count = now.hand_sizes[marker.0].to_string();
        for &child in children {
            if let Ok((badge_children, mut badge_transform, mut badge_sprite)) =
                badges.get_mut(child)
            {
                let badge = Place::Badge(side(marker.0));
                let badge_size = layout.card_size(badge);
                let corner = layout.position(badge) - layout.position(place);
                put(
                    &mut badge_transform,
                    &mut badge_sprite,
                    corner.extend(BADGE_Z),
                    badge_size,
                );
                for &grandchild in badge_children {
                    let Ok((mut text, font)) = counts.get_mut(grandchild) else {
                        continue;
                    };
                    if text.0 != count {
                        text.0 = count.clone();
                    }
                    // A squeezed window can shrink markers to nothing, but text
                    // can't be sized 0.
                    resize(font, (badge_size.y * COUNT_SHARE).max(1.));
                }
            }
            if let Ok((mut name_transform, font)) = names.get_mut(child) {
                let (font_size, below) = layout.marker_label();
                resize(font, font_size.max(1.));
                name_transform.set_if_neq(Transform::from_xyz(0., below, 1.));
            }
        }
    }
}

/// The card back standing for another player's hand.
#[derive(Component, Clone)]
struct Marker(Seat);

/// The white badge in a marker's corner.
#[derive(Component, Default, Clone)]
struct MarkerBadge;

/// The number of cards on a marker, on its badge.
#[derive(Component, Default, Clone)]
struct MarkerCount;

/// The halo around a marker, shown while that player is to play.
#[derive(Component, Default, Clone)]
struct TurnGlow;

/// On a turn glow while it's shown, and pulses.
#[derive(Component)]
pub(super) struct Pulse;

/// The name under a marker.
#[derive(Component, Default, Clone)]
struct MarkerName;

#[cfg(test)]
mod tests {
    use proptest::prelude::*;
    use shuftlib::tressette::PerSeat;

    use super::{
        super::test_utils::{Table, UPRIGHT, other_seat, update},
        *,
    };

    /// Cases for properties, each of which starts an app.
    const CASES: u32 = 32;

    /// The count on the badge of `seat`, and whether its turn glow shows.
    fn marker(table: &mut Table, seat: Seat) -> (String, bool) {
        let world = table.app.world_mut();
        let mut markers = world.query::<(Entity, &Marker)>();
        let marker = markers
            .iter(world)
            .find(|(_, marker)| marker.0 == seat)
            .map(|(entity, _)| entity)
            .expect("every other player has a marker");
        let mut parts = vec![marker];
        let mut children = world.query::<&Children>();
        let mut count = String::new();
        let mut glowing = false;
        while let Some(part) = parts.pop() {
            if let Ok(below) = children.get(world, part) {
                parts.extend(below.iter());
            }
            if world.get::<MarkerCount>(part).is_some() {
                count = world
                    .get::<Text2d>(part)
                    .map_or_else(String::new, |text| text.0.clone());
            }
            if world.get::<TurnGlow>(part).is_some() {
                glowing = world.get::<Visibility>(part) != Some(&Visibility::Hidden);
            }
        }
        (count, glowing)
    }

    #[test]
    fn markers_follow_the_screen_when_it_changes() {
        let mut table = Table::new();
        table.tell([update(Vec::new())]);

        table.resize(UPRIGHT);
        table.settle();

        let places: Vec<(Seat, Vec2)> = table
            .app
            .world_mut()
            .query::<(&Marker, &Transform)>()
            .iter(table.app.world())
            .map(|(marker, at)| (marker.0, at.translation.truncate()))
            .collect();
        assert_eq!(places.len(), Seat::ALL.len() - 1);
        for (seat, at) in places {
            assert_eq!(at, table.place(Place::Marker(side(seat))));
        }
    }

    proptest! {
        #![proptest_config(ProptestConfig::with_cases(CASES))]

        #[test]
        fn markers_show_who_holds_what_and_whose_turn_it_is(
            sizes in prop::array::uniform4(0..=10usize),
            to_act in prop::option::of(other_seat()),
        ) {
            let mut table = Table::new();
            let hand_sizes = PerSeat::from_fn(|seat| sizes[seat as usize]);
            let mut told = update(Vec::new());
            told.now.hand_sizes = hand_sizes;
            told.now.to_act = to_act;

            table.tell([told]);
            table.settle();

            for seat in Seat::ALL.into_iter().filter(|&seat| seat != POV) {
                let expected = (hand_sizes[seat].to_string(), to_act == Some(seat));
                prop_assert_eq!(marker(&mut table, seat), expected);
            }
        }
    }
}
