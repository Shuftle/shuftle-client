//! A game's page: what it is, and what the player can do with it.

use bevy::{prelude::*, ui_widgets::Activate};
use shuftlib::cards::italian::{ItalianRank, Suit};

use super::{fan::card_fan, go_to};
use crate::{
    catalog::Game,
    settings::{CardLook, DeckId},
    state::{AppState, Screen},
    ui::{
        text::small,
        theme::{FULL, ITEM_GAP, PAGE_FAN, SECTION_GAP},
        widgets::{link_button, main_button, screen},
    },
};

/// The cards fanned out at the top, from left to right.
const FAN: [(Suit, ItalianRank); 3] = [
    (Suit::Cups, ItalianRank::Ace),
    (Suit::Cups, ItalianRank::Two),
    (Suit::Cups, ItalianRank::Three),
];

/// Returns the system that shows `game`'s page, with the player's deck.
pub fn spawn(game: Game) -> impl Fn(Commands, Res<CardLook>) {
    move |mut commands, card_look| {
        commands.spawn_scene(scene(game, &card_look.deck));
    }
}

/// The cards and what the game is at the top, the buttons at the bottom.
fn scene(game: Game, deck: &DeckId) -> impl Scene {
    screen(
        Screen::Game(game),
        game.name(),
        bsn_list! {
            Node {
                width: FULL,
                flex_grow: 1.,
                flex_direction: FlexDirection::Column,
                align_items: AlignItems::Center,
                justify_content: JustifyContent::SpaceBetween,
                row_gap: px(SECTION_GAP),
            }
            Children [
                Node {
                    flex_direction: FlexDirection::Column,
                    align_items: AlignItems::Center,
                    row_gap: px(SECTION_GAP),
                    padding: {UiRect::top(px(SECTION_GAP))},
                }
                Children [
                    @card_fan(deck, &FAN, PAGE_FAN)
                    --
                    @small(game.summary())
                ]
                --
                Node {
                    width: FULL,
                    flex_direction: FlexDirection::Column,
                    align_items: AlignItems::Center,
                    row_gap: px(ITEM_GAP),
                }
                Children [
                    @main_button("Play") on(start)
                    --
                    @link_button("How to play") on(go_to(Screen::Rules(game)))
                ]
            ]
        },
    )
}

fn start(_: On<Activate>, mut next: ResMut<NextState<AppState>>) {
    next.set(AppState::Loading);
}
