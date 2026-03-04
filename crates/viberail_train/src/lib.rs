use bevy::prelude::*;
use viberail_core::{GameSet, GridCoord};
use viberail_economy::{CargoType, Station};
use viberail_track::TrackGraph;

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
    /// Waiting at a station for the given remaining seconds.
    WaitingAtStation { remaining: f32 },
}

#[derive(Component)]
pub struct Train {
    pub current_segment: GridCoord,
    pub previous_segment: Option<GridCoord>,
    pub progress: f32,
    pub speed: f32,
    pub state: TrainState,
    /// Ordered list of station coords to visit. Loops back to start.
    pub route: Vec<GridCoord>,
    /// Index into route for the next station to head toward.
    pub route_index: usize,
    /// Pre-computed path to the next station (list of grid coords to follow).
    pub path: Vec<GridCoord>,
    /// Current index in `path`.
    pub path_index: usize,
    /// Cargo currently on this train (passengers).
    pub cargo: u32,
    pub cargo_capacity: u32,
}

impl Train {
    pub fn current_target_station(&self) -> Option<GridCoord> {
        self.route.get(self.route_index).copied()
    }
}

const STATION_WAIT_SECS: f32 = 3.0;

fn move_trains(
    time: Res<Time>,
    graph: Res<TrackGraph>,
    mut trains: Query<&mut Train>,
) {
    for mut train in &mut trains {
        match train.state {
            TrainState::Stopped => {
                // Try to compute path to next station
                recompute_path(&mut train, &graph);
            }
            TrainState::WaitingAtStation { remaining } => {
                let new_remaining = remaining - time.delta_secs();
                if new_remaining <= 0.0 {
                    advance_route(&mut train);
                    recompute_path(&mut train, &graph);
                } else {
                    train.state = TrainState::WaitingAtStation {
                        remaining: new_remaining,
                    };
                }
                continue;
            }
            TrainState::Moving => {}
        }

        if train.state != TrainState::Moving {
            continue;
        }

        train.progress += train.speed * time.delta_secs();

        while train.progress >= 1.0 {
            train.progress -= 1.0;

            // Follow pre-computed path
            if train.path_index + 1 < train.path.len() {
                train.previous_segment = Some(train.current_segment);
                train.path_index += 1;
                train.current_segment = train.path[train.path_index];

                // Check if we arrived at target station
                if let Some(target) = train.current_target_station() {
                    if train.current_segment == target {
                        train.progress = 0.0;
                        train.state = TrainState::WaitingAtStation {
                            remaining: STATION_WAIT_SECS,
                        };
                        break;
                    }
                }
            } else if train.route.is_empty() {
                // No route — free-roam like before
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
                // Path exhausted but have route — recompute
                train.progress = 0.0;
                train.state = TrainState::Stopped;
                break;
            }
        }
    }
}

fn advance_route(train: &mut Train) {
    if train.route.is_empty() {
        return;
    }
    train.route_index = (train.route_index + 1) % train.route.len();
}

fn recompute_path(train: &mut Train, graph: &TrackGraph) {
    if train.route.is_empty() {
        // No route, try free-roam
        let neighbors = graph.neighbors_of(&train.current_segment);
        if !neighbors.is_empty() {
            train.state = TrainState::Moving;
        }
        return;
    }

    // Skip the current station if we're already on it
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
    // If no path found, stay stopped (will retry next frame if graph changes)
}

/// When a train is waiting at a station, load/unload cargo.
fn handle_cargo_at_stations(
    mut trains: Query<&mut Train>,
    mut stations: Query<&mut Station>,
) {
    for mut train in &mut trains {
        let TrainState::WaitingAtStation { .. } = train.state else {
            continue;
        };

        // Find the station at this coord
        for mut station in &mut stations {
            if station.coord != train.current_segment {
                continue;
            }

            // Unload passengers at any station (for now, all deliveries count)
            if train.cargo > 0 {
                train.cargo = 0;
            }

            // Load passengers
            let waiting = station
                .cargo_waiting
                .get(&CargoType::Passengers)
                .copied()
                .unwrap_or(0);
            let space = train.cargo_capacity - train.cargo;
            let to_load = waiting.min(space);
            if to_load > 0 {
                train.cargo += to_load;
                *station
                    .cargo_waiting
                    .entry(CargoType::Passengers)
                    .or_insert(0) -= to_load;
            }

            break;
        }
    }
}

fn update_train_transforms(
    graph: Res<TrackGraph>,
    mut trains: Query<(&Train, &mut Transform)>,
) {
    for (train, mut transform) in &mut trains {
        let current_pos = train.current_segment.world_pos();

        // Determine next position for interpolation
        let next_pos = if !train.path.is_empty() && train.path_index + 1 < train.path.len() {
            train.path[train.path_index + 1].world_pos()
        } else {
            let neighbors = graph.neighbors_of(&train.current_segment);
            neighbors
                .iter()
                .find(|&&n| Some(n) != train.previous_segment)
                .or(neighbors.first())
                .map(|n| n.world_pos())
                .unwrap_or(current_pos)
        };

        let prev_pos = train
            .previous_segment
            .map(|p| p.world_pos())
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

/// Spawn a train at the given track coordinate.
pub fn spawn_train(
    commands: &mut Commands,
    meshes: &mut ResMut<Assets<Mesh>>,
    materials: &mut ResMut<Assets<StandardMaterial>>,
    coord: GridCoord,
) -> Entity {
    let pos = coord.world_pos() + Vec3::Y * 0.15;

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
                cargo: 0,
                cargo_capacity: 20,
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
