use bevy::{prelude::*, window::PrimaryWindow};
use crate::core::HoveredCell;
use crate::terrain::{raycast_terrain, TerrainMap};

pub struct InputPlugin;

impl Plugin for InputPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<HoveredCell>()
            .add_systems(Update, mouse_pick_grid);
    }
}

fn mouse_pick_grid(
    camera_query: Query<(&Camera, &GlobalTransform)>,
    window_query: Query<&Window, With<PrimaryWindow>>,
    terrain_map: Res<TerrainMap>,
    mut hovered: ResMut<HoveredCell>,
) {
    let Ok((camera, cam_transform)) = camera_query.single() else { return };
    let Ok(window) = window_query.single() else { return };

    let Some(cursor_pos) = window.cursor_position() else {
        hovered.0 = None;
        return;
    };

    let Ok(ray) = camera.viewport_to_world(cam_transform, cursor_pos) else {
        hovered.0 = None;
        return;
    };

    if ray.direction.y.abs() < 1e-6 {
        hovered.0 = None;
        return;
    }

    hovered.0 = raycast_terrain(&terrain_map, &ray, 800.0, 0.35);
}
