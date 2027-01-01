//! The players around the table: their pictures, names and how many cards they
//! hold, and whose turn it is.

use bevy::{ecs::schedule::common_conditions::any_match_filter, prelude::*};
use shuftlib::{
    cards::italian::{ItalianRank, Suit},
    tressette::{Seat, TressetteCard},
};

use super::{player_name, side};
use crate::{
    assets::CardImages,
    game::{
        layout::{
            Place, SEAT_AVATAR, SEAT_COUNT, SEAT_HEIGHT, SEAT_NAME_SIZE, SEAT_TAG,
            SEAT_TAG_OVERLAP, TableLayout,
        },
        messages::{POV, TableNow, TableSystems},
    },
    state::AppState,
    ui::{
        text::{small, strong},
        theme::*,
    },
};

/// The part of a card's image a player's picture shows: the figure's head and
/// shoulders.
const PORTRAIT: Rect = Rect {
    min: Vec2::new(22., 18.),
    max: Vec2::new(290., 286.),
};
/// Size of the POV player's picture.
const POV_AVATAR: f32 = 44.;
/// Space between the POV player's picture and name.
const POV_GAP: f32 = 8.;
/// The sign over the picture of the player to play, its size, and how far
/// above the picture it starts.
const POINTER: &str = "▼";
const POINTER_SIZE: f32 = 48.;
const POINTER_RISE: f32 = 47.;

/// Returns the colour of the team `seat` plays for.
fn team_color(seat: Seat) -> Color {
    if seat.team() == POV.team() {
        US_COLOR
    } else {
        THEM_COLOR
    }
}

/// Returns the suit of the king that pictures the player at `seat`.
fn portrait_suit(seat: Seat) -> Suit {
    match seat {
        Seat::South => Suit::Cups,
        Seat::North => Suit::Coins,
        Seat::East => Suit::Clubs,
        Seat::West => Suit::Swords,
    }
}

pub(super) struct MarkersPlugin;

impl Plugin for MarkersPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(
            Update,
            (
                // Seats and names appear a moment after they're spawned.
                place_markers.run_if(
                    resource_exists_and_changed::<TableNow>
                        .or_else(resource_changed::<TableLayout>)
                        .or_else(any_match_filter::<Added<Marker>>),
                ),
                place_pov.run_if(
                    resource_changed::<TableLayout>.or_else(any_match_filter::<Added<PovName>>),
                ),
                show_turn.run_if(
                    resource_exists_and_changed::<TableNow>
                        .or_else(any_match_filter::<Added<TurnPointer>>),
                ),
            )
                .run_if(in_state(AppState::InGame))
                .after(TableSystems::Show),
        );
    }
}

/// Spawns the other players' seats, and the POV player's picture and name.
pub(super) fn spawn_markers(commands: &mut Commands, images: &CardImages) {
    let king = |seat| images.face(TressetteCard::new(ItalianRank::King, portrait_suit(seat)));
    let ignore = Pickable::IGNORE;
    for seat in Seat::ALL.into_iter().filter(|&seat| seat != POV) {
        let marker = Marker(seat);
        let card_back = images.back.clone();
        let scoped = DespawnOnExit(AppState::InGame);
        commands.spawn_scene(bsn! {
            marker
            scoped
            ignore
            Node {
                position_type: PositionType::Absolute,
                height: px(SEAT_HEIGHT),
                flex_direction: FlexDirection::Column,
                align_items: AlignItems::Center,
            }
            Children [
                @avatar(seat, king(seat), SEAT_AVATAR)
                --
                @name_tag(seat)
                Node {
                    width: FULL,
                    margin: {UiRect::top(px(-SEAT_TAG_OVERLAP))},
                }
                --
                Node {
                    height: px(SEAT_COUNT),
                    align_items: AlignItems::Center,
                    column_gap: px(COUNT_GAP),
                }
                ignore
                Children [
                    Node {
                        width: px(COUNT_CARD.x),
                        height: px(COUNT_CARD.y),
                    }
                    ImageNode { image: {card_back} }
                    ignore
                    --
                    MarkerCount
                    @small("")
                    ignore
                ]
            ]
        });
    }

    let scoped = DespawnOnExit(AppState::InGame);
    commands.spawn_scene(bsn! {
        PovRow
        scoped
        ignore
        Node {
            position_type: PositionType::Absolute,
            align_items: AlignItems::Center,
            column_gap: px(POV_GAP),
        }
        Children [
            @avatar(POV, king(POV), POV_AVATAR)
            --
            PovName
            @name_tag(POV)
        ]
    });
}

/// The picture of the player at `seat`: the figure of `card`, in a ring, with
/// the sign that shows over it while they're to play.
fn avatar(seat: Seat, card: Handle<Image>, size: f32) -> impl Scene {
    let ignore = Pickable::IGNORE;
    let pointer = TurnPointer(seat);
    bsn! {
        Node {
            width: px(size),
            height: px(size),
            flex_shrink: 0.,
            border: {UiRect::all(px(AVATAR_RING))},
            border_radius: {BorderRadius::MAX},
        }
        BorderColor::all(TEXT)
        BackgroundColor(TEXT)
        ImageNode {
            image: {card},
            rect: {Some(PORTRAIT)},
        }
        ignore
        Children [
            pointer
            ignore
            Node {
                position_type: PositionType::Absolute,
                top: px(-POINTER_RISE),
                width: FULL,
                justify_content: JustifyContent::Center,
            }
            Visibility::Hidden
            Children [
                @strong(POINTER, POINTER_SIZE, GOLD)
                ignore
            ]
        ]
    }
}

/// The name of the player at `seat`, centred in a tag underlined in their
/// team's colour. It's as wide as it's told to be, whatever the name.
fn name_tag(seat: Seat) -> impl Scene {
    let ignore = Pickable::IGNORE;
    let text = player_name(seat);
    let edge = BorderColor {
        bottom: team_color(seat),
        ..BorderColor::all(Color::NONE)
    };
    let no_wrap = TextLayout::no_wrap();
    bsn! {
        ignore
        Node {
            height: px(SEAT_TAG),
            align_items: AlignItems::Center,
            padding: {UiRect::horizontal(px(TAG_PADDING))},
            border: {UiRect::bottom(px(TAG_UNDERLINE))},
            border_radius: {BorderRadius::all(px(TAG_RADIUS))},
            overflow: Overflow::clip(),
        }
        BackgroundColor(SURFACE)
        edge
        Children [
            @strong(&text, SEAT_NAME_SIZE, TEXT)
            // Centred while it fits, and cut at its end when it doesn't.
            Node {
                flex_shrink: 0.,
                margin: {UiRect::horizontal(Val::Auto)},
            }
            no_wrap
            ignore
        ]
    }
}

/// Puts the other players' seats where the layout has them, showing how many
/// cards they hold.
fn place_markers(
    layout: Res<TableLayout>,
    now: Res<TableNow>,
    mut markers: Query<(Entity, &Marker, &mut Node, &mut UiTransform)>,
    children: Query<&Children>,
    mut counts: Query<&mut Text, With<MarkerCount>>,
) {
    let scale = layout.seat_scale();
    // A squeezed window can shrink seats to nothing, but not to a scale.
    let shown = scale.max(f32::EPSILON);
    for (entity, marker, mut node, mut transform) in &mut markers {
        let place = Place::Marker(side(marker.0));
        // Sized before scaling, around the same centre.
        let width = layout.card_size(place).x / shown;
        let centre = layout.position(place);
        let left = px(layout.size.x * 0.5 + centre.x - width * 0.5);
        let top = px(layout.size.y * 0.5 - centre.y - SEAT_HEIGHT * 0.5);
        if node.left != left || node.top != top || node.width != px(width) {
            node.left = left;
            node.top = top;
            node.width = px(width);
            transform.scale = Vec2::splat(scale);
        }

        let count = now.hand_sizes[marker.0].to_string();
        for child in children.iter_descendants(entity) {
            if let Ok(mut text) = counts.get_mut(child)
                && text.0 != count
            {
                text.0 = count.clone();
            }
        }
    }
}

/// Puts the POV player's picture and name at the bottom left, above the hand.
fn place_pov(
    layout: Res<TableLayout>,
    mut row: Single<&mut Node, (With<PovRow>, Without<PovName>)>,
    mut name: Single<&mut Node, With<PovName>>,
) {
    let (corner, margin) = layout.pov_row();
    row.left = px(margin);
    row.bottom = px(layout.size.y * 0.5 + corner.y);
    // As wide as the other players' tags.
    name.width = px(layout.card_size(Place::Marker(side(POV))).x);
}

/// Shows whose turn it is, with the sign over their picture.
fn show_turn(now: Res<TableNow>, mut pointers: Query<(&TurnPointer, &mut Visibility)>) {
    for (pointer, mut visibility) in &mut pointers {
        visibility.set_if_neq(if now.to_act == Some(pointer.0) {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        });
    }
}

/// Another player's seat.
#[derive(Component, Clone)]
struct Marker(Seat);

/// The number of cards in a seat.
#[derive(Component, Default, Clone)]
struct MarkerCount;

/// The sign over a player's picture, shown while they're to play.
#[derive(Component, Clone)]
struct TurnPointer(Seat);

/// The POV player's picture and name.
#[derive(Component, Default, Clone)]
struct PovRow;

#[derive(Component, Default, Clone)]
struct PovName;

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
    /// How far off a position may be by rounding.
    const CLOSE: f32 = 0.01;

    /// The count in the seat of `seat`, and whether its turn sign shows.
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
        let mut pointed = false;
        while let Some(part) = parts.pop() {
            if let Ok(below) = children.get(world, part) {
                parts.extend(below.iter());
            }
            if world.get::<MarkerCount>(part).is_some() {
                count = world
                    .get::<Text>(part)
                    .map_or_else(String::new, |text| text.0.clone());
            }
            if world.get::<TurnPointer>(part).is_some() {
                pointed = world.get::<Visibility>(part) != Some(&Visibility::Hidden);
            }
        }
        (count, pointed)
    }

    #[test]
    fn markers_follow_the_screen_when_it_changes() {
        let mut table = Table::new();
        table.tell([update(Vec::new())]);

        table.resize(UPRIGHT);
        table.settle();

        let px = |val: Val| match val {
            Val::Px(px) => px,
            _ => panic!("a seat is placed in pixels, not {val:?}"),
        };
        let places: Vec<(Seat, Vec2)> = table
            .app
            .world_mut()
            .query::<(&Marker, &Node)>()
            .iter(table.app.world())
            .map(|(marker, node)| {
                let x = px(node.left) + px(node.width) * 0.5 - UPRIGHT.x * 0.5;
                let y = UPRIGHT.y * 0.5 - px(node.top) - px(node.height) * 0.5;
                (marker.0, Vec2::new(x, y))
            })
            .collect();
        assert_eq!(places.len(), Seat::ALL.len() - 1);
        for (seat, at) in places {
            let expected = table.place(Place::Marker(side(seat)));
            assert!(
                at.distance(expected) < CLOSE,
                "{seat} at {at}, not {expected}"
            );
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
