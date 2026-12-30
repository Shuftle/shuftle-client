//! A few cards fanned out, to picture a game.

use bevy::prelude::*;
use shuftlib::cards::italian::{ItalianRank, Suit};

use crate::{
    assets::{ITALIAN_DECKS_DIR, italian_face},
    settings::DeckId,
    ui::{
        theme::{Fan, PREVIEW_RADIUS},
        widgets::soft_shadow,
    },
};

/// The `cards` of `deck` from left to right, in the shape of `fan`: those
/// towards the ends lean away from the middle and tuck in under it. Taps go
/// through them.
pub fn card_fan(deck: &DeckId, cards: &[(Suit, ItalianRank)], fan: Fan) -> impl Scene {
    let deck = deck.deck().id;
    let last = cards.len().saturating_sub(1).max(1) as f32;
    let cards: Vec<_> = cards
        .iter()
        .enumerate()
        .map(|(at, &(suit, rank))| {
            // From -1 for the leftmost card to 1 for the rightmost.
            let side = at as f32 / last * 2. - 1.;
            let image = format!("{ITALIAN_DECKS_DIR}/{deck}/{}", italian_face(suit, rank));
            let lean = UiTransform {
                translation: Val2::px(-side * fan.overlap, side.abs() * fan.drop),
                rotation: Rot2::degrees(side * fan.tilt),
                ..default()
            };
            let shadow = soft_shadow();
            let ignore = Pickable::IGNORE;
            bsn! {
                Node {
                    width: px(fan.width),
                    border_radius: {BorderRadius::all(px(PREVIEW_RADIUS))},
                }
                ImageNode { image: {image} }
                lean
                shadow
                ignore
            }
        })
        .collect();
    let ignore = Pickable::IGNORE;
    bsn! {
        Node { justify_content: JustifyContent::Center }
        ignore
        Children [ {cards} ]
    }
}
