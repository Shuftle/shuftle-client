//! The games the player can pick, and what's shown about each of them.

use shuftlib::cards::italian::{ItalianRank, Suit};

/// A part of a game's rules.
pub struct RulesSection {
    pub title: &'static str,
    pub text: &'static str,
    /// Cards shown under the text, if any.
    pub cards: &'static [(Suit, ItalianRank)],
    /// What the cards show.
    pub note: &'static str,
}

/// A game in the list the player picks from.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Game {
    Tressette,
}

impl Game {
    /// Every game, in the order they're listed.
    pub const ALL: [Game; 1] = [Game::Tressette];

    pub fn name(self) -> &'static str {
        match self {
            Game::Tressette => "Tressette",
        }
    }

    /// How many play it.
    pub fn players(self) -> &'static str {
        match self {
            Game::Tressette => "4 players",
        }
    }

    /// Who plays it and to what, in a line.
    pub fn summary(self) -> &'static str {
        match self {
            Game::Tressette => "4 players, 2 teams, first to 31",
        }
    }

    /// How the game is played, in parts.
    pub fn rules(self) -> &'static [RulesSection] {
        match self {
            Game::Tressette => TRESSETTE_RULES,
        }
    }
}

const TRESSETTE_RULES: &[RulesSection] = &[
    RulesSection {
        title: "The table",
        text: "Four players in two teams, partners sitting opposite each other. Play goes \
               counter-clockwise, and everyone is dealt ten cards from the 40-card deck.",
        cards: &[],
        note: "",
    },
    RulesSection {
        title: "A trick",
        text: "The player after the dealer leads the first trick. Everyone must follow the \
               suit led if they can, and may play any card otherwise. The highest card of \
               the suit led takes the trick, and its player leads the next one.",
        cards: &[
            (Suit::Cups, ItalianRank::Three),
            (Suit::Cups, ItalianRank::Two),
            (Suit::Cups, ItalianRank::Ace),
            (Suit::Cups, ItalianRank::King),
            (Suit::Cups, ItalianRank::Knight),
        ],
        note: "Strongest first: 3, 2, Ace, King, Knight, Jack, 7, 6, 5, 4.",
    },
    RulesSection {
        title: "Points",
        text: "Aces are worth one point each, and Threes, Twos and face cards a third of a \
               point each; the other cards are worth nothing. Thirds left over are dropped, \
               and the last trick is worth one more point, for 11 points a hand. A team wins \
               with 31 points or more, as long as it's ahead of the other team. Otherwise a \
               new hand is dealt.",
        cards: &[],
        note: "",
    },
];
