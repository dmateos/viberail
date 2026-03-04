use std::collections::HashMap;

use bevy::prelude::*;
use viberail_core::{GameSet, GridCoord, GRID_SIZE};
use viberail_track::TrackGraph;

pub struct EconomyPlugin;

impl Plugin for EconomyPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(
            Update,
            (generate_passengers, spawn_station_meshes)
                .in_set(GameSet::Simulation),
        );
    }
}

// -- Cargo types --

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum CargoType {
    Passengers,
}

// -- Components --

#[derive(Component)]
pub struct Station {
    pub name: String,
    pub coord: GridCoord,
    /// Cargo waiting to be picked up, keyed by type.
    pub cargo_waiting: HashMap<CargoType, u32>,
}

impl Station {
    pub fn new(name: String, coord: GridCoord) -> Self {
        Self {
            name,
            coord,
            cargo_waiting: HashMap::new(),
        }
    }
}

/// Marker for station mesh.
#[derive(Component)]
struct StationHasMesh;

// -- Systems --

fn generate_passengers(time: Res<Time>, mut stations: Query<&mut Station>) {
    // Generate 1 passenger per station every 2 seconds
    for mut station in &mut stations {
        let current = station
            .cargo_waiting
            .entry(CargoType::Passengers)
            .or_insert(0);
        // Cap at 50
        if *current < 50 {
            // Use a simple timer approach: add fractionally based on delta
            // ~0.5 passengers/sec
            *current = (*current as f32 + 0.5 * time.delta_secs()) as u32;
        }
    }
}

fn spawn_station_meshes(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    stations_without_mesh: Query<(Entity, &Station), Without<StationHasMesh>>,
) {
    if stations_without_mesh.is_empty() {
        return;
    }

    let platform_mat = materials.add(StandardMaterial {
        base_color: Color::srgb(0.6, 0.6, 0.65),
        perceptual_roughness: 0.7,
        ..default()
    });
    let roof_mat = materials.add(StandardMaterial {
        base_color: Color::srgb(0.7, 0.3, 0.2),
        perceptual_roughness: 0.6,
        ..default()
    });

    for (entity, station) in &stations_without_mesh {
        let center = station.coord.world_pos();

        // Platform
        let platform = commands
            .spawn((
                Mesh3d(meshes.add(Cuboid::new(0.9, 0.08, 0.9))),
                MeshMaterial3d(platform_mat.clone()),
                Transform::from_translation(center + Vec3::Y * 0.04),
            ))
            .id();

        // Small building
        let building = commands
            .spawn((
                Mesh3d(meshes.add(Cuboid::new(0.4, 0.3, 0.4))),
                MeshMaterial3d(platform_mat.clone()),
                Transform::from_translation(center + Vec3::new(0.0, 0.23, 0.0)),
            ))
            .id();

        // Roof
        let roof = commands
            .spawn((
                Mesh3d(meshes.add(Cuboid::new(0.5, 0.05, 0.5))),
                MeshMaterial3d(roof_mat.clone()),
                Transform::from_translation(center + Vec3::new(0.0, 0.41, 0.0)),
            ))
            .id();

        commands
            .entity(entity)
            .insert(StationHasMesh)
            .add_child(platform)
            .add_child(building)
            .add_child(roof);
    }
}

// -- Public API --

pub fn place_station(
    commands: &mut Commands,
    coord: GridCoord,
    graph: &TrackGraph,
    existing_stations: &Query<&Station>,
) -> bool {
    // Must be on track
    if !graph.has_track(&coord) {
        return false;
    }
    // Must be in bounds
    if coord.x < 0 || coord.x >= GRID_SIZE || coord.z < 0 || coord.z >= GRID_SIZE {
        return false;
    }
    // No duplicate station at same coord
    for station in existing_stations {
        if station.coord == coord {
            return false;
        }
    }

    let station_num = existing_stations.iter().count() + 1;
    commands.spawn((
        Station::new(format!("Station {station_num}"), coord),
        Transform::default(),
        Visibility::default(),
    ));
    true
}

pub fn remove_station(
    commands: &mut Commands,
    coord: GridCoord,
    stations: &Query<(Entity, &Station)>,
) -> bool {
    for (entity, station) in stations {
        if station.coord == coord {
            commands.entity(entity).despawn();
            return true;
        }
    }
    false
}
