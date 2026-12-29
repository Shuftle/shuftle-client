//! What the table and whoever runs the game say to each other. The source of
//! a game, such as the bots, holds its rules: the table only shows what it's
//! told.

use bevy::prelude::*;
use shuftlib::tressette::{PerSeat, PerTeam, Seat, TressetteCard};

/// The seat of the player in front of the screen.
pub(super) const POV: Seat = Seat::South;

/// One step of the game: what happened, in order, and how the table looks to
/// the player afterwards.
#[derive(Message, Clone, Debug)]
pub(super) struct TableUpdate {
    pub events: Vec<TableEvent>,
    pub now: TableNow,
}

#[derive(Clone, Debug)]
pub(super) enum TableEvent {
    /// The player was dealt these cards.
    Dealt {
        hand: Vec<TressetteCard>,
    },
    Played {
        seat: Seat,
        card: TressetteCard,
    },
    TrickTaken {
        taker: Seat,
    },
    /// A hand ended, with this score for the game.
    HandScored {
        score: PerTeam<u8>,
    },
    GameOver,
}

/// What the player sees of the game's state.
#[derive(Resource, Clone, Debug)]
pub(super) struct TableNow {
    /// The seat the game waits on, if any.
    pub to_act: Option<Seat>,
    /// The cards the player may play: none unless it's their turn.
    pub playable: Vec<TressetteCard>,
    pub hand_sizes: PerSeat<usize>,
}

impl Default for TableNow {
    fn default() -> Self {
        Self {
            to_act: None,
            playable: Vec::new(),
            hand_sizes: PerSeat::from_fn(|_| 0),
        }
    }
}

/// The player picked a card to play.
#[derive(Message, Clone, Copy, Debug)]
pub(super) struct PlayCard(pub TressetteCard);

/// Asks for a new game once one is over.
#[derive(Event)]
pub struct RestartGame;

/// The order of a frame: the source answers before the table shows.
#[derive(SystemSet, Clone, Debug, PartialEq, Eq, Hash)]
pub(super) enum TableSystems {
    Source,
    Show,
}
