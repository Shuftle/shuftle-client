//! The fonts, and the text styles every screen shares.

use bevy::{prelude::*, text::FontSourceTemplate};

use super::theme::*;
use crate::assets::PendingAssets;

/// The font families, by the names their files give them.
const SANS: &str = "Alegreya Sans";
const CAPS: &str = "Alegreya SC";

/// The files of the faces the game uses.
const FONT_FILES: [&str; 3] = [
    "fonts/alegreya-sans/AlegreyaSans-Regular.ttf",
    "fonts/alegreya-sans/AlegreyaSans-Bold.ttf",
    "fonts/alegreya-sc/AlegreyaSC-Bold.ttf",
];

/// Loads the fonts, which text finds by family and weight once they're in.
pub struct FontPlugin;

impl Plugin for FontPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Startup, load_fonts);
    }
}

/// Keeps the fonts loaded.
#[derive(Resource)]
struct Fonts {
    _faces: [Handle<Font>; FONT_FILES.len()],
}

fn load_fonts(
    asset_server: Res<AssetServer>,
    mut pending: ResMut<PendingAssets>,
    mut commands: Commands,
) {
    let faces = FONT_FILES.map(|file| pending.wait_for(asset_server.load(file)));
    commands.insert_resource(Fonts { _faces: faces });
}

/// The font of running text, for text that isn't spawned in one of the styles
/// below.
pub fn regular() -> FontSourceTemplate {
    FontSourceTemplate::Family(SANS.into())
}

/// The game's name.
pub fn title(text: &str) -> impl Scene {
    styled(text, CAPS, FontWeight::BOLD, FONT_TITLE, TEXT)
}

/// The name of a screen or dialog.
pub fn heading(text: &str) -> impl Scene {
    styled(text, CAPS, FontWeight::BOLD, FONT_HEADING, TEXT)
}

/// The name of a part of a screen.
pub fn section(text: &str) -> impl Scene {
    styled(text, CAPS, FontWeight::BOLD, FONT_SECTION, TEXT)
}

/// Running text and names.
pub fn body(text: &str) -> impl Scene {
    styled(text, SANS, FontWeight::NORMAL, FONT_BODY, TEXT)
}

/// Text that matters less.
pub fn small(text: &str) -> impl Scene {
    styled(text, SANS, FontWeight::NORMAL, FONT_SMALL, TEXT_DIM)
}

/// Bold text of a given size, like a name, a score or a result.
pub fn strong(text: &str, size: f32, color: Color) -> impl Scene {
    styled(text, SANS, FontWeight::BOLD, size, color)
}

/// The label of a button, in `color`. Taps land on the button, not on it.
pub fn button_label(text: &str, color: Color) -> impl Scene {
    let ignore = Pickable::IGNORE;
    bsn! {
        @styled(text, SANS, FontWeight::BOLD, FONT_BUTTON, color)
        ignore
    }
}

/// The sign on an icon button. Taps land on the button, not on it.
pub fn icon_label(sign: &str) -> impl Scene {
    let ignore = Pickable::IGNORE;
    bsn! {
        @styled(sign, SANS, FontWeight::BOLD, FONT_ARROW, TEXT)
        ignore
    }
}

fn styled(text: &str, family: &str, weight: FontWeight, size: f32, color: Color) -> impl Scene {
    bsn! {
        Text(text)
        TextFont {
            font: {FontSourceTemplate::Family(family.into())},
            weight: {weight},
            font_size: FontSize::Px(size),
        }
        TextColor(color)
    }
}
