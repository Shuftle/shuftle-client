//! What the game is, under which licences, and where to find more.

use bevy::{prelude::*, text::LineHeight, ui_widgets::Activate};

use super::brand::brand;
use crate::{
    state::Screen,
    ui::{
        text::{body, small},
        theme::{
            FULL, ITEM_GAP, LINK_MIN_WIDTH, PARAGRAPH_GAP, PARAGRAPH_LINE_HEIGHT, SECTION_GAP,
        },
        widgets::{menu_button, screen},
    },
};

const ABOUT: [&str; 3] = [
    "Shuftle is a collection of turn-based games. It's free software: free as in \
     free speech, and free as in free beer.",
    "Made with Bevy, written in Rust.",
    "The code is licensed under the GNU AGPLv3. The art keeps its own \
     licences, listed in the README of shuftle-client on GitHub.",
];

/// Where the code is: the organisation, with the game and its libraries.
const SOURCE_URL: &str = "https://github.com/Shuftle";
/// The game's page on the web.
const WEBSITE_URL: &str = "https://vitkorp.eu/shuftle";

/// The name and version at the top, the text under them, and the links at the
/// bottom.
pub fn scene() -> impl Scene {
    let paragraphs: Vec<_> = ABOUT
        .into_iter()
        .map(|paragraph| {
            let line_height = LineHeight::RelativeToFont(PARAGRAPH_LINE_HEIGHT);
            bsn! {
                @body(paragraph)
                line_height
                Node { width: FULL }
            }
        })
        .collect();
    let version = format!("Version {}", env!("CARGO_PKG_VERSION"));
    screen(
        Screen::About,
        "About",
        bsn_list! {
            Node {
                width: FULL,
                flex_grow: 1.,
                flex_direction: FlexDirection::Column,
                justify_content: JustifyContent::SpaceBetween,
                row_gap: px(SECTION_GAP),
            }
            Children [
                Node {
                    width: FULL,
                    flex_direction: FlexDirection::Column,
                    row_gap: px(PARAGRAPH_GAP),
                }
                Children [
                    Node {
                        flex_direction: FlexDirection::Column,
                        align_items: AlignItems::Center,
                        padding: {UiRect::vertical(px(PARAGRAPH_GAP))},
                    }
                    Children [
                        @brand()
                        --
                        @small(&version)
                    ]
                    --
                    {paragraphs}
                ]
                --
                // Side by side where they fit, one above the other otherwise.
                Node {
                    width: FULL,
                    flex_wrap: FlexWrap::Wrap,
                    column_gap: px(ITEM_GAP),
                    row_gap: px(ITEM_GAP),
                }
                Children [
                    @link("Source code", SOURCE_URL)
                    --
                    @link("Website", WEBSITE_URL)
                ]
            ]
        },
    )
}

/// A button opening `url`, sharing its row when there's room.
fn link(label: &str, url: &'static str) -> impl Scene {
    bsn! {
        Node {
            flex_grow: 1.,
            flex_basis: px(LINK_MIN_WIDTH),
            justify_content: JustifyContent::Center,
        }
        Children [ @menu_button(label) on(open(url)) ]
    }
}

/// Returns what opens `url` in the system's browser when a button is
/// activated.
fn open(url: &'static str) -> impl Fn(On<Activate>) + Clone {
    move |_| {
        if let Err(e) = webbrowser::open(url) {
            warn!("Couldn't open {url}: {e}");
        }
    }
}
