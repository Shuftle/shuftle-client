//! The game's logo, name and who makes it.

use std::path::{Path, PathBuf};

use bevy::{asset::io::embedded::EmbeddedAssetRegistry, prelude::*};

use crate::{
    assets::PendingAssets,
    ui::{
        text::{small, title},
        theme::{ITEM_GAP, LOGO_WIDTH},
    },
};

/// The logo is the cards of the Android launcher icon, built into the program
/// from the icon's own file.
const LOGO_PATH: &str = "shuftle/logo.png";
const LOGO: &str = "embedded://shuftle/logo.png";
/// Where the cards are in that file, in its pixels.
const LOGO_RECT: Rect = Rect {
    min: Vec2::new(89., 153.),
    max: Vec2::new(424., 359.),
};

pub struct BrandPlugin;

impl Plugin for BrandPlugin {
    fn build(&self, app: &mut App) {
        const FILE: &str = "android/app/src/main/res/drawable-nodpi/ic_launcher_foreground.png";
        app.world()
            .resource::<EmbeddedAssetRegistry>()
            .insert_asset(
                PathBuf::from(FILE),
                Path::new(LOGO_PATH),
                include_bytes!(
                    "../../../android/app/src/main/res/drawable-nodpi/ic_launcher_foreground.png"
                ),
            );
        app.add_systems(Startup, load_logo);
    }
}

/// Keeps the logo loaded.
#[derive(Resource)]
struct Logo {
    _image: Handle<Image>,
}

fn load_logo(
    asset_server: Res<AssetServer>,
    mut pending: ResMut<PendingAssets>,
    mut commands: Commands,
) {
    commands.insert_resource(Logo {
        _image: pending.wait_for(asset_server.load(LOGO)),
    });
}

/// The logo above the name and its maker.
pub fn brand() -> impl Scene {
    let size = LOGO_RECT.size();
    bsn! {
        Node {
            flex_direction: FlexDirection::Column,
            align_items: AlignItems::Center,
        }
        Children [
            Node {
                width: px(LOGO_WIDTH),
                height: {px(LOGO_WIDTH * size.y / size.x)},
                margin: {UiRect::bottom(px(ITEM_GAP))},
            }
            ImageNode {
                image: {LOGO},
                rect: {Some(LOGO_RECT)},
            }
            --
            @title("Shuftle")
            --
            @small("by VitKorp")
        ]
    }
}
