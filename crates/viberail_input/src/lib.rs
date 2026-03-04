use bevy::{prelude::*, window::PrimaryWindow};
use viberail_core::{GridCoord, HoveredCell};

pub struct InputPlugin;

impl Plugin for InputPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<HoveredCell>()
            .add_systems(Update, mouse_pick_grid);
    }
}

/// Resource to signal track placement/removal requests from input to other systems.
#[derive(Resource, Default)]
pub struct InputActions {
    pub place_track: Option<GridCoord>,
    pub remove_track: Option<GridCoord>,
    pub spawn_train: Option<GridCoord>,
}

fn mouse_pick_grid(
    camera_query: Query<(&Camera, &GlobalTransform)>,
    window_query: Query<&Window, With<PrimaryWindow>>,
    mut hovered: ResMut<HoveredCell>,
) {
    let Ok((camera, cam_transform)) = camera_query.single() else {
        return;
    };
    let Ok(window) = window_query.single() else {
        return;
    };

    let Some(cursor_pos) = window.cursor_position() else {
        hovered.0 = None;
        return;
    };

    // Cast ray from camera through cursor
    let Ok(ray) = camera.viewport_to_world(cam_transform, cursor_pos) else {
        hovered.0 = None;
        return;
    };

    // Intersect with ground plane (y = 0)
    if ray.direction.y.abs() < 1e-6 {
        hovered.0 = None;
        return;
    }

    let t = -ray.origin.y / ray.direction.y;
    if t < 0.0 {
        hovered.0 = None;
        return;
    }

    let hit = ray.origin + ray.direction * t;
    hovered.0 = Some(GridCoord::from_world(hit));
}
