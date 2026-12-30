//! How a game is played.

use bevy::{prelude::*, text::LineHeight};

use crate::{
    assets::{ITALIAN_DECKS_DIR, italian_face},
    catalog::{Game, RulesSection},
    settings::{CardLook, DeckId},
    state::Screen,
    ui::{
        text::{body, section, small},
        theme::{
            FULL, ITEM_GAP, PARAGRAPH_GAP, PARAGRAPH_LINE_HEIGHT, PREVIEW_RADIUS, RULES_CARD_WIDTH,
        },
        widgets::{screen, soft_shadow},
    },
};

/// Returns the system that shows `game`'s rules, with the player's deck.
pub fn spawn(game: Game) -> impl Fn(Commands, Res<CardLook>) {
    move |mut commands, card_look| {
        commands.spawn_scene(scene(game, &card_look.deck));
    }
}

fn scene(game: Game, deck: &DeckId) -> impl Scene {
    let sections: Vec<_> = game
        .rules()
        .iter()
        .map(|rules| rules_section(rules, deck))
        .collect();
    screen(
        Screen::Rules(game),
        "How to play",
        bsn_list! {
            Node {
                width: FULL,
                flex_direction: FlexDirection::Column,
                row_gap: px(PARAGRAPH_GAP),
            }
            Children [ {sections} ]
        },
    )
}

/// A part of the rules: its title, its text and, if it shows some, its cards
/// in a row with a note under them.
fn rules_section(rules: &RulesSection, deck: &DeckId) -> impl Scene {
    let deck = deck.deck().id;
    let line_height = LineHeight::RelativeToFont(PARAGRAPH_LINE_HEIGHT);
    let cards: Vec<_> = rules
        .cards
        .iter()
        .map(|&(suit, rank)| {
            let image = format!("{ITALIAN_DECKS_DIR}/{deck}/{}", italian_face(suit, rank));
            let shadow = soft_shadow();
            bsn! {
                Node {
                    width: px(RULES_CARD_WIDTH),
                    border_radius: {BorderRadius::all(px(PREVIEW_RADIUS))},
                }
                ImageNode { image: {image} }
                shadow
            }
        })
        .collect();
    let shown = (!cards.is_empty()).then(|| {
        bsn_list! {
            Node { column_gap: px(ITEM_GAP) }
            Children [ {cards} ]
            --
            @small(rules.note)
        }
    });
    bsn! {
        Node {
            flex_direction: FlexDirection::Column,
            row_gap: px(ITEM_GAP),
        }
        Children [
            @section(rules.title)
            --
            @body(rules.text)
            line_height
            --
            {shown}
        ]
    }
}
