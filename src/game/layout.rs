//! Where things go on the table, worked out from the window size so that
//! portrait phones, landscape screens and resized windows all get a layout
//! that fits.
//!
//! Positions are in world units, which match logical pixels, with the origin
//! at the centre of the screen.

use bevy::{
    prelude::*,
    window::{PrimaryWindow, WindowResized, WindowScaleFactorChanged},
};

use crate::assets::{CARD_HEIGHT, CARD_WIDTH};

/// Width over height of the card images.
const CARD_ASPECT: f32 = CARD_WIDTH as f32 / CARD_HEIGHT as f32;

/// Another player's seat, at full size: its widest, its picture, its name tag
/// and how far that overlaps the picture, the row with their card count, and
/// the text of the name.
pub const SEAT_WIDTH: f32 = 136.;
pub const SEAT_AVATAR: f32 = 56.;
pub const SEAT_TAG: f32 = 22.;
pub const SEAT_TAG_OVERLAP: f32 = 8.;
pub const SEAT_COUNT: f32 = 22.;
pub const SEAT_HEIGHT: f32 = SEAT_AVATAR + SEAT_TAG - SEAT_TAG_OVERLAP + SEAT_COUNT;
pub const SEAT_NAME_SIZE: f32 = 15.;
/// A seat's width, as a share of the table's, and at most this many margins,
/// so a name a bit wider than it stays on screen.
const SEAT_WIDTH_SHARE: f32 = 0.26;
const SEAT_WIDTH_PER_MARGIN: f32 = 10.;
/// How much wider than its seat a name may get.
const NAME_ALLOWANCE: f32 = 0.1;
/// The most of the table's height a seat takes: shorter screens shrink it.
const SEAT_HEIGHT_SHARE: f32 = 0.32;
/// Height of a card flying to or from a seat, as a share of the seat's.
const FLIGHT_SHARE: f32 = 0.5;
/// Height of the row above the hand with the POV player's picture and whose
/// turn it is. Upright screens keep it free of the trick; wide ones have room
/// beside it.
pub const POV_ROW: f32 = 44.;

/// The screen size assumed until the window reports its own.
const INITIAL_SIZE: Vec2 = Vec2::new(1280., 720.);

/// Space around the edges of the screen, as a share of its shorter side, but
/// never less than `MIN_MARGIN`.
const MARGIN_SHARE: f32 = 0.03;
const MIN_MARGIN: f32 = 4.;
/// Space between cards, as a share of the margin.
const GAP_SHARE: f32 = 0.5;

/// How the hand is laid out: the most cards on a row, the rows, and the share
/// of the screen's height it takes.
struct HandShape {
    columns: usize,
    rows: usize,
    share: f32,
}

/// Phones held upright have room for two rows of five big cards; wide screens
/// fit all ten in a row.
const PORTRAIT_HAND: HandShape = HandShape {
    columns: 5,
    rows: 2,
    share: 0.45,
};
const LANDSCAPE_HAND: HandShape = HandShape {
    columns: 10,
    rows: 1,
    share: 0.35,
};

/// The trick is a diamond this many cards wide and tall.
const TRICK_COLUMNS: f32 = 3.;
const TRICK_ROWS: f32 = 2.;

/// Room at the top that phones keep for the status bar and the selfie camera,
/// which the game draws under but can't put anything to see or tap in. It's
/// the status bar's height on current phones: their cameras sit inside it.
pub const SAFE_TOP: f32 = if cfg!(target_os = "android") { 48. } else { 0. };

/// Height of the bar at the top of every screen, below `SAFE_TOP`.
pub const BAR_HEIGHT: f32 = 56.;

pub struct LayoutPlugin;

impl Plugin for LayoutPlugin {
    fn build(&self, app: &mut App) {
        app.insert_resource(TableLayout::new(INITIAL_SIZE, SAFE_TOP))
            .add_systems(
                PreUpdate,
                update_layout.run_if(
                    on_message::<WindowResized>.or_else(on_message::<WindowScaleFactorChanged>),
                ),
            );
    }
}

/// Recomputes the layout when the window is resized or rotated.
fn update_layout(window: Single<&Window, With<PrimaryWindow>>, mut layout: ResMut<TableLayout>) {
    let size = window.size();
    // The window can report no size while it's being created.
    if size.min_element() > 0. && size != layout.size {
        *layout = TableLayout::new(size, SAFE_TOP);
    }
}

/// A side of the screen, where a player sits.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Side {
    Bottom,
    Right,
    Top,
    Left,
}

impl Side {
    pub const ALL: [Side; 4] = [Side::Bottom, Side::Right, Side::Top, Side::Left];
}

/// Somewhere a card can be on the table.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Place {
    /// The `index`th of the `count` cards in the POV player's hand.
    Hand { index: usize, count: usize },
    /// Played in the trick by the player at this side.
    Trick(Side),
    /// The seat of the player at this side, where their cards come from and
    /// the tricks they take go. The POV player has none on screen: theirs is
    /// just below the bottom edge.
    Marker(Side),
}

/// The table's layout for the current window size.
#[derive(Resource, Clone, Debug, PartialEq)]
pub struct TableLayout {
    pub size: Vec2,
    hand_card: Vec2,
    trick_card: Vec2,
    seat: Vec2,
    /// How much seats are shrunk from their full size.
    seat_scale: f32,
    gap: f32,
    margin: f32,
    /// Top of the hand's highest row.
    hand_top: f32,
    /// Height left free above the hand before the side seats.
    side_floor: f32,
    /// Most hand cards on a row.
    columns: usize,
    /// Centre of the bottom row of the hand.
    hand_bottom_row: f32,
    /// Bounds of the area above the hand, as min and max corners.
    table_min: Vec2,
    table_max: Vec2,
    trick_center: Vec2,
    /// Height kept free at the top of the screen, for the top bar.
    top: f32,
}

impl TableLayout {
    /// Lays the table out for a screen of `size`: the hand at the bottom, as
    /// large as fits, the other players' markers along the remaining edges, and
    /// the trick between them. The top bar goes below `safe_top`.
    pub fn new(size: Vec2, safe_top: f32) -> Self {
        let margin = (size.min_element() * MARGIN_SHARE).max(MIN_MARGIN);
        let gap = margin * GAP_SHARE;
        let half = size * 0.5;

        let HandShape {
            columns,
            rows,
            share,
        } = if is_portrait(size) {
            PORTRAIT_HAND
        } else {
            LANDSCAPE_HAND
        };
        let hand_height = size.y * share - margin;
        let width_bound = (size.x - 2. * margin - (columns - 1) as f32 * gap) / columns as f32;
        let height_bound = (hand_height - (rows - 1) as f32 * gap) / rows as f32;
        let hand_card = card_of_width(width_bound.min(height_bound * CARD_ASPECT));
        let hand_bottom_row = -half.y + margin + hand_card.y * 0.5;

        let hand_top = -half.y + margin + rows as f32 * hand_card.y + (rows - 1) as f32 * gap;
        let top = safe_top + BAR_HEIGHT;
        let table_max = half - margin - Vec2::Y * top;
        // Upright screens have the POV player's row between the hand and the
        // table; on wide ones only the side seats stay above it.
        let (reserved, side_floor) = if is_portrait(size) {
            (POV_ROW + gap, 0.)
        } else {
            (0., POV_ROW + gap)
        };
        let table_min = Vec2::new(-half.x + margin, hand_top + gap + reserved);
        let table_size = (table_max - table_min).max(Vec2::ZERO);

        let seat_width = (table_size.x * SEAT_WIDTH_SHARE)
            .min(margin * SEAT_WIDTH_PER_MARGIN)
            .min(SEAT_WIDTH);
        let seat_scale = (table_size.y * SEAT_HEIGHT_SHARE / SEAT_HEIGHT).min(1.);
        let seat = Vec2::new(seat_width, SEAT_HEIGHT * seat_scale);

        // The trick fills what the seats leave, but never with cards bigger
        // than the hand's.
        let trick_width = table_size.x - 2. * (seat.x * (1. + NAME_ALLOWANCE) + gap);
        // The top player's seat takes the top of the table.
        let top_seat = seat.y + gap;
        let trick_height = table_size.y - top_seat;
        let trick_card = card_of_width(
            ((trick_width - (TRICK_COLUMNS - 1.) * gap) / TRICK_COLUMNS)
                .min((trick_height - (TRICK_ROWS - 1.) * gap) / TRICK_ROWS * CARD_ASPECT)
                .min(hand_card.x),
        );
        let trick_center = Vec2::new(
            (table_min.x + table_max.x) * 0.5,
            (table_min.y + table_max.y - top_seat) * 0.5,
        );

        Self {
            size,
            hand_card,
            trick_card,
            seat,
            seat_scale,
            gap,
            margin,
            hand_top,
            side_floor,
            columns,
            hand_bottom_row,
            table_min,
            table_max,
            trick_center,
            top,
        }
    }

    /// Returns where the centre of a card at `place` goes.
    pub fn position(&self, place: Place) -> Vec2 {
        match place {
            Place::Hand { index, count } => self.hand_position(index, count),
            Place::Trick(side) => {
                let card = self.trick_card;
                self.trick_center
                    + match side {
                        Side::Bottom => Vec2::new(0., -(card.y + self.gap) * 0.5),
                        Side::Right => Vec2::new(card.x + self.gap, 0.),
                        Side::Top => Vec2::new(0., (card.y + self.gap) * 0.5),
                        Side::Left => Vec2::new(-card.x - self.gap, 0.),
                    }
            }
            Place::Marker(side) => {
                let seat = self.seat;
                let middle = (self.table_min.y + self.side_floor + self.table_max.y) * 0.5;
                match side {
                    Side::Bottom => Vec2::new(0., -self.size.y * 0.5 - seat.y),
                    Side::Right => Vec2::new(self.table_max.x - seat.x * 0.5, middle),
                    Side::Top => Vec2::new(0., self.table_max.y - seat.y * 0.5),
                    Side::Left => Vec2::new(self.table_min.x + seat.x * 0.5, middle),
                }
            }
        }
    }

    /// Returns the size of the name in a seat, and how far from the seat's
    /// centre the name's centre is.
    pub fn marker_label(&self) -> (f32, f32) {
        let from_top = SEAT_AVATAR - SEAT_TAG_OVERLAP + SEAT_TAG * 0.5;
        (
            SEAT_NAME_SIZE * self.seat_scale,
            (SEAT_HEIGHT * 0.5 - from_top) * self.seat_scale,
        )
    }

    /// Returns how much seats are shrunk from their full size.
    pub fn seat_scale(&self) -> f32 {
        self.seat_scale
    }

    /// Returns the bottom left corner of the POV player's row, and how far from
    /// the screen's sides it is.
    pub fn pov_row(&self) -> (Vec2, f32) {
        let corner = Vec2::new(-self.size.x * 0.5 + self.margin, self.hand_top + self.gap);
        (corner, self.margin)
    }

    /// Returns the size a card has at `place`: at a seat, a small card.
    pub fn flight_size(&self, place: Place) -> Vec2 {
        match place {
            Place::Marker(_) => card_of_height(self.seat.y * FLIGHT_SHARE),
            Place::Hand { .. } | Place::Trick(_) => self.card_size(place),
        }
    }

    /// Returns the size of a card at `place`.
    pub fn card_size(&self, place: Place) -> Vec2 {
        match place {
            Place::Hand { .. } => self.hand_card,
            Place::Trick(_) => self.trick_card,
            Place::Marker(_) => self.seat,
        }
    }

    /// Spreads `count` cards evenly over as few rows as fit, in reading order,
    /// each row centred.
    fn hand_position(&self, index: usize, count: usize) -> Vec2 {
        let rows = count.div_ceil(self.columns).max(1);
        let per_row = count.div_ceil(rows).max(1);
        let row = index / per_row;
        let in_row = per_row.min(count - row * per_row);
        let column = (index % per_row) as f32 - (in_row - 1) as f32 * 0.5;
        let rows_below = (rows - 1 - row) as f32;
        Vec2::new(
            column * (self.hand_card.x + self.gap),
            self.hand_bottom_row + rows_below * (self.hand_card.y + self.gap),
        )
    }
}

/// Returns whether a screen of `size` is taller than wide.
fn is_portrait(size: Vec2) -> bool {
    size.y > size.x
}

/// Returns the size of a card `width` wide. Screens too small to fit anything
/// get empty cards rather than negative ones.
fn card_of_width(width: f32) -> Vec2 {
    let width = width.max(0.);
    Vec2::new(width, width / CARD_ASPECT)
}

fn card_of_height(height: f32) -> Vec2 {
    card_of_width(height * CARD_ASPECT)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Phone screens, upright and sideways, in logical pixels.
    const PHONES: [Vec2; 6] = [
        // Small.
        Vec2::new(360., 640.),
        Vec2::new(640., 360.),
        // Pixel 9a.
        Vec2::new(411., 923.),
        Vec2::new(923., 411.),
        // Large.
        Vec2::new(430., 932.),
        Vec2::new(932., 430.),
    ];

    /// Other screens the layout must handle.
    const OTHERS: [Vec2; 7] = [
        // A foldable's inner screen, almost square.
        Vec2::new(673., 841.),
        // Tablet, upright and sideways.
        Vec2::new(800., 1280.),
        Vec2::new(1280., 800.),
        // Desktop.
        Vec2::new(1280., 720.),
        Vec2::new(1920., 1080.),
        // Smallest desktop window.
        Vec2::new(640., 400.),
        // Very wide and short.
        Vec2::new(1600., 400.),
    ];

    /// Every screen, with and without room for a phone's status bar.
    fn layouts() -> impl Iterator<Item = TableLayout> {
        PHONES
            .into_iter()
            .chain(OTHERS)
            .flat_map(|size| [0., 48.].map(|safe_top| TableLayout::new(size, safe_top)))
    }

    fn rect(layout: &TableLayout, place: Place) -> Rect {
        Rect::from_center_size(layout.position(place), layout.card_size(place))
    }

    /// The cards of a hand of `count`.
    fn hand(count: usize) -> impl Iterator<Item = Place> {
        (0..count).map(move |index| Place::Hand { index, count })
    }

    /// Everything on the table but the hand: the trick and the markers on
    /// screen.
    fn table() -> Vec<Place> {
        Side::ALL
            .map(Place::Trick)
            .into_iter()
            .chain([Side::Right, Side::Top, Side::Left].map(Place::Marker))
            .collect()
    }

    /// The screen below the top bar.
    fn screen(layout: &TableLayout) -> Rect {
        let half = layout.size * 0.5;
        Rect::from_corners(-half, half - Vec2::Y * layout.top)
    }

    fn inside(outer: Rect, inner: Rect) -> bool {
        outer.contains(inner.min) && outer.contains(inner.max)
    }

    fn overlap(a: Rect, b: Rect) -> bool {
        // Touching edges don't count.
        let inner = a.intersect(b);
        inner.width() > 0.01 && inner.height() > 0.01
    }

    #[test]
    fn everything_but_the_bottom_marker_is_on_screen() {
        for layout in layouts() {
            let size = layout.size;
            let screen = screen(&layout);
            for place in table() {
                assert!(
                    inside(screen, rect(&layout, place)),
                    "{place:?} off a {size} screen"
                );
            }
            for count in 1..=10 {
                for place in hand(count) {
                    assert!(
                        inside(screen, rect(&layout, place)),
                        "{place:?} off a {size} screen"
                    );
                }
            }
        }
    }

    #[test]
    fn nothing_overlaps() {
        for layout in layouts() {
            let size = layout.size;
            let table = table();
            for (i, &a) in table.iter().enumerate() {
                for &b in &table[i + 1..] {
                    assert!(
                        !overlap(rect(&layout, a), rect(&layout, b)),
                        "{a:?} and {b:?} overlap on a {size} screen"
                    );
                }
            }
            for count in 1..=10 {
                let hand: Vec<_> = hand(count).collect();
                for (i, &a) in hand.iter().enumerate() {
                    for &b in &hand[i + 1..] {
                        assert!(
                            !overlap(rect(&layout, a), rect(&layout, b)),
                            "{a:?} and {b:?} overlap on a {size} screen"
                        );
                    }
                    for &other in &table {
                        assert!(
                            !overlap(rect(&layout, a), rect(&layout, other)),
                            "{a:?} and {other:?} overlap on a {size} screen"
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn hand_cards_are_big_enough_to_tap() {
        // Android's minimum touch target is 48dp, which are logical pixels.
        for size in PHONES {
            let card = TableLayout::new(size, 48.).card_size(Place::Hand {
                index: 0,
                count: 10,
            });
            assert!(card.x >= 48., "{card} cards on a {size} phone");
        }
    }

    /// Returns the rows of a hand of `count`, from the top, as the indices of
    /// their cards.
    fn rows(layout: &TableLayout, count: usize) -> Vec<Vec<usize>> {
        let mut rows: Vec<(f32, Vec<usize>)> = Vec::new();
        for (index, place) in hand(count).enumerate() {
            let y = layout.position(place).y;
            match rows.iter_mut().find(|(row, _)| *row == y) {
                Some((_, cards)) => cards.push(index),
                None => rows.push((y, vec![index])),
            }
        }
        rows.sort_by(|a, b| b.0.total_cmp(&a.0));
        rows.into_iter().map(|(_, cards)| cards).collect()
    }

    #[test]
    fn portrait_hands_take_two_rows_of_five() {
        let layout = TableLayout::new(Vec2::new(411., 923.), 48.);
        assert_eq!(
            rows(&layout, 10),
            [vec![0, 1, 2, 3, 4], vec![5, 6, 7, 8, 9]]
        );
        // As cards are played the rows even out, then merge.
        assert_eq!(rows(&layout, 7), [vec![0, 1, 2, 3], vec![4, 5, 6]]);
        assert_eq!(rows(&layout, 5), [vec![0, 1, 2, 3, 4]]);
    }

    #[test]
    fn landscape_hands_take_one_row() {
        let layout = TableLayout::new(Vec2::new(1280., 720.), 0.);
        assert_eq!(rows(&layout, 10), [Vec::from_iter(0..10)]);
    }

    #[test]
    fn trick_cards_keep_apart() {
        for layout in layouts() {
            let size = layout.size;
            for (i, &a) in Side::ALL.iter().enumerate() {
                for &b in &Side::ALL[i + 1..] {
                    let a = rect(&layout, Place::Trick(a)).inflate(0.5);
                    let b = rect(&layout, Place::Trick(b));
                    assert!(!overlap(a, b), "{a:?} touches {b:?} on a {size} screen");
                }
            }
        }
    }

    #[test]
    fn marker_names_stay_clear() {
        for layout in layouts() {
            let size = layout.size;
            let (font_size, below) = layout.marker_label();
            let mut others: Vec<_> = Side::ALL.map(Place::Trick).into();
            others.extend(hand(10));
            for side in [Side::Right, Side::Top, Side::Left] {
                let marker = rect(&layout, Place::Marker(side));
                // Names are about as wide as the marker: allow some more.
                let name = Rect::from_center_size(
                    marker.center() + Vec2::Y * below,
                    Vec2::new(marker.width() * 1.2, font_size),
                );
                assert!(
                    inside(screen(&layout), name),
                    "{side:?} name off a {size} screen"
                );
                for &other in &others {
                    assert!(
                        !overlap(name, rect(&layout, other)),
                        "{side:?} name overlaps {other:?} on a {size} screen"
                    );
                }
            }
        }
    }

    #[test]
    fn tiny_screens_get_no_negative_sizes() {
        // A browser can squeeze the canvas to nothing.
        for size in [Vec2::new(60., 60.), Vec2::new(1., 1.), Vec2::new(300., 20.)] {
            let layout = TableLayout::new(size, 0.);
            let mut places = table();
            places.extend(hand(10));
            for place in places {
                let card = layout.card_size(place);
                assert!(
                    card.min_element() >= 0.,
                    "{place:?} is {card} on a {size} screen"
                );
            }
        }
    }
}
