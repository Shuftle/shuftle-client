//! How the UI looks: colours, text sizes and spacing shared by every screen.
//!
//! Sizes are in logical pixels.

use bevy::prelude::*;

use crate::assets::{CARD_HEIGHT, CARD_WIDTH};

/// The felt, in the middle of the screen and at its edges.
pub const FELT: Color = Color::srgb_u8(0x1E, 0x52, 0x35);
pub const FELT_DEEP: Color = Color::srgb_u8(0x0E, 0x2A, 0x1B);
/// Panels over the felt, like a dialog.
pub const SURFACE: Color = Color::srgb_u8(0x16, 0x32, 0x22);

/// Text on the felt.
pub const TEXT: Color = Color::srgb_u8(0xF3, 0xEB, 0xD8);
/// Text that matters less, like a version number.
pub const TEXT_DIM: Color = Color::srgb_u8(0xC3, 0xCF, 0xBE);

/// The main action of a screen, and the chosen option.
pub const GOLD: Color = Color::srgb_u8(0xE8, 0xBC, 0x66);
pub const GOLD_HOVERED: Color = Color::srgb_u8(0xDC, 0xAF, 0x57);
pub const GOLD_PRESSED: Color = Color::srgb_u8(0xC9, 0x9C, 0x46);
/// Text on gold.
pub const INK: Color = Color::srgb_u8(0x1D, 0x19, 0x0F);

/// Other buttons and options: a lighter green than the felt, darker when
/// hovered and pressed.
pub const BUTTON: Color = Color::srgb_u8(0x2F, 0x6B, 0x4A);
pub const BUTTON_HOVERED: Color = Color::srgb_u8(0x28, 0x5C, 0x40);
pub const BUTTON_PRESSED: Color = Color::srgb_u8(0x21, 0x4D, 0x35);

/// The soft shadow under buttons and options: its colour, how far down it
/// falls and how blurred it is.
pub const SHADOW: Color = Color::srgba(0., 0., 0., 0.45);
pub const SHADOW_OFFSET: f32 = 3.;
pub const SHADOW_BLUR: f32 = 8.;

/// Behind the score.
pub const PILL: Color = Color::srgba(0., 0., 0., 0.35);

/// Behind a button with no fill of its own, while it's hovered and pressed.
pub const BARE_HOVERED: Color = Color::srgba(0., 0., 0., 0.2);
pub const BARE_PRESSED: Color = Color::srgba(0., 0., 0., 0.35);

/// Over the table while a dialog is open.
pub const SCRIM: Color = Color::srgba(0.012, 0.047, 0.031, 0.55);

/// Text sizes, from the game's name down to the smallest labels.
pub const FONT_TITLE: f32 = 56.;
pub const FONT_HEADING: f32 = 28.;
pub const FONT_SECTION: f32 = 22.;
/// The back arrow, a thin sign that needs a bigger size to be seen.
pub const FONT_ARROW: f32 = 34.;
pub const FONT_BUTTON: f32 = 21.;
pub const FONT_BODY: f32 = 18.;
pub const FONT_SMALL: f32 = 14.;
/// The name of an option in a row of choices.
pub const FONT_CHOICE: f32 = 16.;
/// The score over the table, and the width of each team's side of it.
pub const FONT_SCORE: f32 = 20.;
pub const SCORE_WIDTH: f32 = 56.;
/// Height of a line in paragraphs, relative to the font size: looser than
/// Bevy's default, for running text.
pub const PARAGRAPH_LINE_HEIGHT: f32 = 1.5;

/// Space between a screen's edges and what's on it.
pub const GUTTER: f32 = 16.;
/// Space between the sections of a screen.
pub const SECTION_GAP: f32 = 24.;
/// Space between items in a list, like buttons.
pub const ITEM_GAP: f32 = 12.;
/// Space between paragraphs.
pub const PARAGRAPH_GAP: f32 = 16.;

/// Android's minimum touch target.
pub const MIN_TAP: f32 = 48.;
/// Widest a button gets.
pub const BUTTON_MAX_WIDTH: f32 = 360.;
/// Widest a screen's content gets.
pub const CONTENT_MAX_WIDTH: f32 = 720.;
/// Space around a button's label, sideways and up and down.
pub const BUTTON_PADDING: Vec2 = Vec2::new(24., 10.);
pub const BUTTON_RADIUS: f32 = 14.;
/// Height of a button with a label.
pub const BUTTON_HEIGHT: f32 = 56.;
pub const BORDER: f32 = 1.;
/// Width of the edge of an option in a row of choices.
pub const CHOICE_BORDER: f32 = 2.;
/// Space inside an option, around its preview and name, and between them.
pub const CHOICE_PADDING: Vec2 = Vec2::new(4., 12.);
/// Space between options, and between an option's preview and name.
pub const CHOICE_GAP: f32 = 8.;
/// Options narrower than this go to a new row.
pub const CHOICE_MIN_WIDTH: f32 = 70.;
/// An option's preview: a small card, in the cards' shape.
pub const PREVIEW_WIDTH: f32 = 48.;
pub const PREVIEW_HEIGHT: f32 = PREVIEW_WIDTH * CARD_HEIGHT as f32 / CARD_WIDTH as f32;
/// Corner roundness of a preview, like a card's.
pub const PREVIEW_RADIUS: f32 = 4.;

/// The scrollbar beside a screen's content: its width, its space to the
/// screen's edge, and the shortest its thumb gets.
pub const SCROLLBAR_WIDTH: f32 = 6.;
pub const SCROLLBAR_MARGIN: f32 = 4.;
pub const SCROLLBAR_MIN_THUMB: f32 = 32.;
/// Its thumb: faint light glass, brighter while hovered or dragged.
pub const THUMB: Color = Color::srgba(1., 1., 1., 0.25);
pub const THUMB_ACTIVE: Color = Color::srgba(1., 1., 1., 0.5);

/// The shape of a fan of cards: their width, how far those at the ends tuck
/// towards the middle and drop below it, and how much they lean, in degrees.
#[derive(Clone, Copy)]
pub struct Fan {
    pub width: f32,
    pub overlap: f32,
    pub drop: f32,
    pub tilt: f32,
}

/// The fan on a game's page.
pub const PAGE_FAN: Fan = Fan {
    width: 76.,
    overlap: 25.,
    drop: 8.,
    tilt: 13.,
};
/// The fan on a game's tile.
pub const TILE_FAN: Fan = Fan {
    width: 60.,
    overlap: 10.,
    drop: 0.,
    tilt: 9.,
};

/// A game's tile: the narrowest it gets, its height, corners and the space
/// around what's in it.
pub const TILE_MIN_WIDTH: f32 = 150.;
pub const TILE_HEIGHT: f32 = 212.;
pub const TILE_RADIUS: f32 = 20.;
pub const TILE_PADDING: Vec2 = Vec2::new(8., 16.);

/// The width of a card shown in the rules.
pub const RULES_CARD_WIDTH: f32 = 56.;

/// The narrowest a link button sharing a row gets.
pub const LINK_MIN_WIDTH: f32 = 240.;

/// The width of the logo above the game's name.
pub const LOGO_WIDTH: f32 = 150.;

/// The colours of the POV player's team, and of the other one.
pub const US_COLOR: Color = Color::srgb_u8(0xA8, 0xD1, 0xFF);
pub const THEM_COLOR: Color = Color::srgb_u8(0xFF, 0xB7, 0xAB);

/// A player's name tag: its corners and the team's underline. The pictures'
/// ring, and the small card beside a card count.
pub const TAG_RADIUS: f32 = 10.;
pub const TAG_UNDERLINE: f32 = 3.;
pub const AVATAR_RING: f32 = 3.;
pub const COUNT_CARD: Vec2 = Vec2::new(12., 20.);
pub const COUNT_GAP: f32 = 5.;
/// The space around and corners of the pill behind the score.
pub const PILL_PADDING: Vec2 = Vec2::new(18., 6.);
pub const PILL_RADIUS: f32 = 20.;

/// A dialog: its widest, corners, edge, space around what's in it and the
/// least it keeps to the screen's edges.
pub const DIALOG_MAX_WIDTH: f32 = 420.;
pub const DIALOG_RADIUS: f32 = 24.;
pub const DIALOG_EDGE: f32 = 2.;
pub const DIALOG_PADDING: Vec2 = Vec2::new(24., 28.);
pub const DIALOG_MARGIN: f32 = 24.;

/// Space kept inside a name tag at its sides.
pub const TAG_PADDING: f32 = 4.;
/// Text sizes of a game's result and of the two scores under it.
pub const FONT_RESULT: f32 = 44.;
pub const FONT_RESULT_SCORE: f32 = 48.;

/// All of the parent's width or height.
pub const FULL: Val = Val::Percent(100.);
