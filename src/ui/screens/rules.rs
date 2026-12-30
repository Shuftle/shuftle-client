//! How a game is played.

use bevy::prelude::*;

use crate::{
    catalog::Game,
    state::Screen,
    ui::{text::body, theme::FULL, widgets::screen},
};

pub fn scene(game: Game) -> impl Scene {
    screen(
        Screen::Rules(game),
        game.name(),
        bsn_list! {
            @body(game.rules())
            Node { width: FULL }
        },
    )
}
