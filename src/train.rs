use std::collections::HashMap;
use bevy::prelude::*;
use crate::core::{GameSet, GridCoord};
use crate::economy::{CargoType, PlayerWallet, Station, delivery_income};
use crate::terrain::{track_world_pos, TerrainMap};
use crate::track::TrackGraph;

pub struct TrainPlugin;

impl Plugin for TrainPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(
            Update,
            (move_trains, handle_cargo_at_stations, update_train_transforms)
                .chain()
                .in_set(GameSet::Simulation),
        );
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum TrainState {
    Moving,
    Stopped,
    WaitingAtStation { remaining: f32 },
}

#[derive(Component)]
pub struct Train {
    pub current_segment: GridCoord,
    pub previous_segment: Option<GridCoord>,
    pub progress: f32,
    pub speed: f32,
    pub state: TrainState,
    pub route: Vec<GridCoord>,
    pub route_index: usize,
    pub path: Vec<GridCoord>,
    pub path_index: usize,
    pub cargo: HashMap<CargoType, u32>,
    pub cargo_capacity: u32,
    pub loaded_at: Option<GridCoord>,
}

impl Train {
    pub fn current_target_station(&self) -> Option<GridCoord> {
        self.route.get(self.route_index).copied()
    }
}

const STATION_WAIT_SECS: f32 = 3.0;

fn move_trains(time: Res<Time>, graph: Res<TrackGraph>, mut trains: Query<&mut Train>) {
    for mut train in &mut trains {
        match train.state {
            TrainState::Stopped => {
                recompute_path(&mut train, &graph);
            }
            TrainState::WaitingAtStation { remaining } => {
                let new_remaining = remaining - time.delta_secs();
                if new_remaining <= 0.0 {
                    advance_route(&mut train);
                    recompute_path(&mut train, &graph);
                } else {
                    train.state = TrainState::WaitingAtStation { remaining: new_remaining };
                }
                continue;
            }
            TrainState::Moving => {}
        }

        if train.state != TrainState::Moving { continue; }

        train.progress += train.speed * time.delta_secs();

        while train.progress >= 1.0 {
            train.progress -= 1.0;

            if train.path_index + 1 < train.path.len() {
                train.previous_segment = Some(train.current_segment);
                train.path_index += 1;
                train.current_segment = train.path[train.path_index];

                if let Some(target) = train.current_target_station() {
                    if train.current_segment == target {
                        train.progress = 0.0;
                        train.state = TrainState::WaitingAtStation { remaining: STATION_WAIT_SECS };
                        break;
                    }
                }
            } else if train.route.is_empty() {
                let neighbors = graph.neighbors_of(&train.current_segment);
                let next = neighbors
                    .iter()
                    .find(|&&n| Some(n) != train.previous_segment)
                    .or(neighbors.first())
                    .copied();

                match next {
                    Some(next_coord) => {
                        train.previous_segment = Some(train.current_segment);
                        train.current_segment = next_coord;
                    }
                    None => {
                        train.progress = 0.0;
                        train.state = TrainState::Stopped;
                        break;
                    }
                }
            } else {
                train.progress = 0.0;
                train.state = TrainState::Stopped;
                break;
            }
        }
    }
}

fn advance_route(train: &mut Train) {
    if train.route.is_empty() { return; }
    train.route_index = (train.route_index + 1) % train.route.len();
}

fn recompute_path(train: &mut Train, graph: &TrackGraph) {
    if train.route.is_empty() {
        let neighbors = graph.neighbors_of(&train.current_segment);
        if !neighbors.is_empty() {
            train.state = TrainState::Moving;
        }
        return;
    }

    let target = train.route[train.route_index];
    if target == train.current_segment {
        advance_route(train);
    }

    let target = train.route[train.route_index];
    if let Some(path) = graph.find_path(train.current_segment, target) {
        train.path = path;
        train.path_index = 0;
        train.state = TrainState::Moving;
    }
}

fn handle_cargo_at_stations(
    mut trains: Query<&mut Train>,
    mut stations: Query<&mut Station>,
    mut wallet: ResMut<PlayerWallet>,
) {
    for mut train in &mut trains {
        let TrainState::WaitingAtStation { .. } = train.state else { continue };

        for mut station in &mut stations {
            if station.coord != train.current_segment { continue; }

            // Unload cargo and earn money
            let total_cargo: u32 = train.cargo.values().sum();
            if total_cargo > 0 {
                let distance = if let Some(loaded_at) = train.loaded_at {
                    (loaded_at.x - station.coord.x).abs() + (loaded_at.z - station.coord.z).abs()
                } else {
                    1
                };

                for (&cargo_type, &amount) in train.cargo.iter() {
                    if amount > 0 {
                        let income = delivery_income(cargo_type, amount, distance);
                        wallet.earn(income);
                    }
                }
                train.cargo.clear();
            }

            // Load available cargo
            let mut space = train.cargo_capacity;
            let cargo_types = [
                CargoType::Passengers,
                CargoType::Grain,
                CargoType::Coal,
                CargoType::Iron,
                CargoType::Food,
                CargoType::Goods,
            ];

            for cargo_type in cargo_types {
                if space == 0 { break; }
                let waiting = station.cargo_waiting.get(&cargo_type).copied().unwrap_or(0);
                let to_load = waiting.min(space);
                if to_load > 0 {
                    *train.cargo.entry(cargo_type).or_insert(0) += to_load;
                    *station.cargo_waiting.entry(cargo_type).or_insert(0) -= to_load;
                    space -= to_load;
                }
            }

            if train.cargo.values().sum::<u32>() > 0 {
                train.loaded_at = Some(station.coord);
            }

            break;
        }
    }
}

fn update_train_transforms(
    graph: Res<TrackGraph>,
    terrain_map: Res<TerrainMap>,
    mut trains: Query<(&Train, &mut Transform)>,
) {
    for (train, mut transform) in &mut trains {
        let current_pos = track_world_pos(&terrain_map, train.current_segment);

        let next_pos = if !train.path.is_empty() && train.path_index + 1 < train.path.len() {
            track_world_pos(&terrain_map, train.path[train.path_index + 1])
        } else {
            let neighbors = graph.neighbors_of(&train.current_segment);
            neighbors
                .iter()
                .find(|&&n| Some(n) != train.previous_segment)
                .or(neighbors.first())
                .map(|n| track_world_pos(&terrain_map, *n))
                .unwrap_or(current_pos)
        };

        let prev_pos = train
            .previous_segment
            .map(|p| track_world_pos(&terrain_map, p))
            .unwrap_or(current_pos);

        let pos = current_pos.lerp(next_pos, train.progress);
        transform.translation = pos + Vec3::Y * 0.15;

        let direction = (next_pos - prev_pos).normalize_or_zero();
        if direction.length_squared() > 0.01 {
            let look_target = transform.translation + direction;
            transform.look_at(look_target, Vec3::Y);
        }
    }
}

pub fn spawn_train(
    commands: &mut Commands,
    meshes: &mut ResMut<Assets<Mesh>>,
    materials: &mut ResMut<Assets<StandardMaterial>>,
    terrain_map: &TerrainMap,
    coord: GridCoord,
) -> Entity {
    let pos = track_world_pos(terrain_map, coord) + Vec3::Y * 0.15;
    commands
        .spawn((
            Train {
                current_segment: coord,
                previous_segment: None,
                progress: 0.0,
                speed: 1.5,
                state: TrainState::Moving,
                route: Vec::new(),
                route_index: 0,
                path: Vec::new(),
                path_index: 0,
                cargo: HashMap::new(),
                cargo_capacity: 20,
                loaded_at: None,
            },
            Mesh3d(meshes.add(Cuboid::new(0.3, 0.2, 0.5))),
            MeshMaterial3d(materials.add(StandardMaterial {
                base_color: Color::srgb(0.8, 0.2, 0.2),
                ..default()
            })),
            Transform::from_translation(pos),
        ))
        .id()
}
