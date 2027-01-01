use bevy::prelude::*;

pub struct CameraPlugin;

impl Plugin for CameraPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Startup, camera.spawn());
    }
}

/// A 2D camera where a world unit is a logical pixel, so the table layout can
/// size things for the actual screen. Without multisampling, which flat sprites
/// don't need and costs phones a lot of memory traffic.
fn camera() -> impl Scene {
    bsn! {
        Camera2d
        Msaa::Off
    }
}
