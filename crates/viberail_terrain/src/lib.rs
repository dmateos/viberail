use bevy::prelude::*;
use viberail_core::{GRID_SIZE, HoveredCell};

pub struct TerrainPlugin;

impl Plugin for TerrainPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Startup, spawn_terrain)
            .add_systems(Update, draw_grid);
    }
}

fn spawn_terrain(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let size = GRID_SIZE as f32;

    // Flat green ground plane
    commands.spawn((
        Mesh3d(meshes.add(Plane3d::new(Vec3::Y, Vec2::splat(size / 2.0)))),
        MeshMaterial3d(materials.add(StandardMaterial {
            base_color: Color::srgb(0.3, 0.6, 0.2),
            perceptual_roughness: 0.9,
            ..default()
        })),
        Transform::from_translation(Vec3::new(size / 2.0, 0.0, size / 2.0)),
    ));
}

fn draw_grid(mut gizmos: Gizmos, hovered: Res<HoveredCell>) {
    let size = GRID_SIZE as f32;
    let y = 0.01; // Slightly above ground to avoid z-fighting
    let color = Color::srgba(1.0, 1.0, 1.0, 0.08);

    // Draw grid lines
    for i in 0..=GRID_SIZE {
        let f = i as f32;
        // Lines along X
        gizmos.line(Vec3::new(0.0, y, f), Vec3::new(size, y, f), color);
        // Lines along Z
        gizmos.line(Vec3::new(f, y, 0.0), Vec3::new(f, y, size), color);
    }

    // Highlight hovered cell
    if let Some(coord) = hovered.0 {
        if coord.x >= 0 && coord.x < GRID_SIZE && coord.z >= 0 && coord.z < GRID_SIZE {
            let center = coord.world_pos() + Vec3::Y * 0.02;
            let half = 0.5;
            let highlight = Color::srgba(1.0, 1.0, 0.2, 0.5);

            let corners = [
                center + Vec3::new(-half, 0.0, -half),
                center + Vec3::new(half, 0.0, -half),
                center + Vec3::new(half, 0.0, half),
                center + Vec3::new(-half, 0.0, half),
            ];

            for i in 0..4 {
                gizmos.line(corners[i], corners[(i + 1) % 4], highlight);
            }
        }
    }
}
