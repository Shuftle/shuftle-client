//! The games to pick from.

use bevy::prelude::*;
use shuftlib::cards::italian::{ItalianRank, Suit};

use super::{fan::card_fan, go_to};
use crate::{
    catalog::Game,
    settings::{CardLook, DeckId},
    state::Screen,
    ui::{
        text::{section, small},
        theme::{FULL, ITEM_GAP, TEXT, TILE_FAN, TILE_MIN_WIDTH},
        widgets::{screen, tile_button},
    },
};

/// The cards on a game's tile.
const TILE_CARDS: [(Suit, ItalianRank); 2] = [
    (Suit::Cups, ItalianRank::Ace),
    (Suit::Cups, ItalianRank::King),
];

/// Shows the games, with the player's deck.
pub fn spawn(mut commands: Commands, card_look: Res<CardLook>) {
    commands.spawn_scene(scene(&card_look.deck));
}

/// A tile per game, opening its page, as many to a row as fit.
fn scene(deck: &DeckId) -> impl Scene {
    let tiles: Vec<_> = Game::ALL.into_iter().map(|game| tile(game, deck)).collect();
    let columns = vec![RepeatedGridTrack::minmax(
        GridTrackRepetition::AutoFill,
        MinTrackSizingFunction::Px(TILE_MIN_WIDTH),
        MaxTrackSizingFunction::Fraction(1.),
    )];
    screen(
        Screen::Games,
        "Pick a game",
        bsn_list! {
            Node {
                display: Display::Grid,
                width: FULL,
                grid_template_columns: {columns},
                column_gap: px(ITEM_GAP),
                row_gap: px(ITEM_GAP),
            }
            Children [ {tiles} ]
        },
    )
}

/// `game`'s cards, name and number of players.
fn tile(game: Game, deck: &DeckId) -> impl Scene {
    let ignore = Pickable::IGNORE;
    let content = bsn_list! {
        @card_fan(deck, &TILE_CARDS, TILE_FAN)
        --
        @section(game.name())
        ignore
        --
        @small(game.players())
        TextColor(TEXT)
        ignore
    };
    bsn! {
        @tile_button(content)
        on(go_to(Screen::Game(game)))
    }
}
