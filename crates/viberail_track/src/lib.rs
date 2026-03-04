use std::collections::{BinaryHeap, HashMap, HashSet};
use std::cmp::Ordering;

use bevy::prelude::*;
use viberail_core::{Direction, GameSet, GridCoord, GRID_SIZE};

pub struct TrackPlugin;

impl Plugin for TrackPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<TrackGraph>()
            .add_message::<TrackChanged>()
            .add_systems(
                Update,
                (
                    rebuild_track_graph,
                    update_track_types,
                    invalidate_track_meshes,
                    ApplyDeferred,
                    spawn_track_meshes,
                )
                    .chain()
                    .in_set(GameSet::Simulation),
            );
    }
}

// -- Events --

#[derive(Message)]
pub struct TrackChanged;

// -- Components --

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TrackType {
    Straight(Axis),
    Curve(Corner),
    Cross,
    DeadEnd(Direction),
    Single,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Axis {
    NorthSouth,
    EastWest,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Corner {
    NorthEast,
    NorthWest,
    SouthEast,
    SouthWest,
}

#[derive(Component)]
pub struct TrackSegment {
    pub coord: GridCoord,
    pub track_type: TrackType,
}

/// Marker: this entity already has its 3D mesh children spawned.
#[derive(Component)]
struct HasMesh;

// -- Resources --

#[derive(Resource, Default)]
pub struct TrackGraph {
    pub adjacency: HashMap<GridCoord, HashSet<GridCoord>>,
}

impl TrackGraph {
    pub fn has_track(&self, coord: &GridCoord) -> bool {
        self.adjacency.contains_key(coord)
    }

    pub fn neighbors_of(&self, coord: &GridCoord) -> Vec<GridCoord> {
        self.adjacency
            .get(coord)
            .map(|s| s.iter().copied().collect())
            .unwrap_or_default()
    }

    /// A* pathfinding from `start` to `goal`. Returns path including both endpoints, or None.
    pub fn find_path(&self, start: GridCoord, goal: GridCoord) -> Option<Vec<GridCoord>> {
        if !self.has_track(&start) || !self.has_track(&goal) {
            return None;
        }
        if start == goal {
            return Some(vec![start]);
        }

        let mut open = BinaryHeap::new();
        let mut g_score: HashMap<GridCoord, i32> = HashMap::new();
        let mut came_from: HashMap<GridCoord, GridCoord> = HashMap::new();

        g_score.insert(start, 0);
        open.push(AStarNode {
            coord: start,
            f_score: heuristic(start, goal),
        });

        while let Some(current) = open.pop() {
            if current.coord == goal {
                // Reconstruct path
                let mut path = vec![goal];
                let mut node = goal;
                while let Some(&prev) = came_from.get(&node) {
                    path.push(prev);
                    node = prev;
                }
                path.reverse();
                return Some(path);
            }

            let current_g = g_score[&current.coord];

            for neighbor in self.neighbors_of(&current.coord) {
                let tentative_g = current_g + 1;
                if tentative_g < *g_score.get(&neighbor).unwrap_or(&i32::MAX) {
                    g_score.insert(neighbor, tentative_g);
                    came_from.insert(neighbor, current.coord);
                    open.push(AStarNode {
                        coord: neighbor,
                        f_score: tentative_g + heuristic(neighbor, goal),
                    });
                }
            }
        }

        None
    }
}

// -- A* helpers --

fn heuristic(a: GridCoord, b: GridCoord) -> i32 {
    (a.x - b.x).abs() + (a.z - b.z).abs()
}

struct AStarNode {
    coord: GridCoord,
    f_score: i32,
}

impl Eq for AStarNode {}

impl PartialEq for AStarNode {
    fn eq(&self, other: &Self) -> bool {
        self.f_score == other.f_score
    }
}

impl Ord for AStarNode {
    fn cmp(&self, other: &Self) -> Ordering {
        // Reversed for min-heap
        other.f_score.cmp(&self.f_score)
    }
}

impl PartialOrd for AStarNode {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

// -- Systems --

fn rebuild_track_graph(
    mut graph: ResMut<TrackGraph>,
    changed: MessageReader<TrackChanged>,
    tracks: Query<&TrackSegment>,
) {
    if changed.is_empty() {
        return;
    }

    let mut adjacency: HashMap<GridCoord, HashSet<GridCoord>> = HashMap::new();
    let occupied: HashSet<GridCoord> = tracks.iter().map(|t| t.coord).collect();

    for &coord in &occupied {
        let entry = adjacency.entry(coord).or_default();
        for neighbor in coord.neighbors() {
            if occupied.contains(&neighbor) {
                entry.insert(neighbor);
            }
        }
    }

    graph.adjacency = adjacency;
}

fn update_track_types(
    changed: MessageReader<TrackChanged>,
    graph: Res<TrackGraph>,
    mut tracks: Query<&mut TrackSegment>,
) {
    if changed.is_empty() {
        return;
    }

    for mut seg in &mut tracks {
        seg.track_type = detect_track_type(seg.coord, &graph);
    }
}

fn detect_track_type(coord: GridCoord, graph: &TrackGraph) -> TrackType {
    let neighbors = graph.neighbors_of(&coord);
    let has_n = neighbors.contains(&GridCoord::new(coord.x, coord.z - 1));
    let has_e = neighbors.contains(&GridCoord::new(coord.x + 1, coord.z));
    let has_s = neighbors.contains(&GridCoord::new(coord.x, coord.z + 1));
    let has_w = neighbors.contains(&GridCoord::new(coord.x - 1, coord.z));

    let count = [has_n, has_e, has_s, has_w]
        .iter()
        .filter(|&&b| b)
        .count();

    match count {
        0 => TrackType::Single,
        1 => {
            if has_n {
                TrackType::DeadEnd(Direction::North)
            } else if has_e {
                TrackType::DeadEnd(Direction::East)
            } else if has_s {
                TrackType::DeadEnd(Direction::South)
            } else {
                TrackType::DeadEnd(Direction::West)
            }
        }
        2 => {
            if has_n && has_s {
                TrackType::Straight(Axis::NorthSouth)
            } else if has_e && has_w {
                TrackType::Straight(Axis::EastWest)
            } else if has_n && has_e {
                TrackType::Curve(Corner::NorthEast)
            } else if has_n && has_w {
                TrackType::Curve(Corner::NorthWest)
            } else if has_s && has_e {
                TrackType::Curve(Corner::SouthEast)
            } else {
                TrackType::Curve(Corner::SouthWest)
            }
        }
        _ => TrackType::Cross,
    }
}

/// When track changes, mark all existing tracks as needing mesh rebuild.
fn invalidate_track_meshes(
    mut commands: Commands,
    changed: MessageReader<TrackChanged>,
    tracks_with_mesh: Query<(Entity, &Children), With<HasMesh>>,
) {
    if changed.is_empty() {
        return;
    }
    for (entity, children) in &tracks_with_mesh {
        for child in children.iter() {
            commands.entity(child).despawn();
        }
        commands.entity(entity).remove::<HasMesh>();
    }
}

/// Spawn meshes for any track entity that doesn't have one yet.
fn spawn_track_meshes(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    tracks_without_mesh: Query<(Entity, &TrackSegment), Without<HasMesh>>,
) {
    if tracks_without_mesh.is_empty() {
        return;
    }

    let rail_mat = materials.add(StandardMaterial {
        base_color: Color::srgb(0.4, 0.35, 0.3),
        perceptual_roughness: 0.8,
        ..default()
    });
    let tie_mat = materials.add(StandardMaterial {
        base_color: Color::srgb(0.35, 0.25, 0.15),
        perceptual_roughness: 0.9,
        ..default()
    });

    for (entity, seg) in &tracks_without_mesh {
        let center = seg.coord.world_pos() + Vec3::Y * 0.01;
        spawn_track_mesh_children(
            &mut commands,
            &mut meshes,
            &rail_mat,
            &tie_mat,
            entity,
            center,
            &seg.track_type,
        );
        commands.entity(entity).insert(HasMesh);
    }
}

fn spawn_track_mesh_children(
    commands: &mut Commands,
    meshes: &mut ResMut<Assets<Mesh>>,
    rail_mat: &Handle<StandardMaterial>,
    tie_mat: &Handle<StandardMaterial>,
    parent: Entity,
    center: Vec3,
    track_type: &TrackType,
) {
    // Determine rotation for the whole track piece — applied to parent node
    let rotation = match track_type {
        TrackType::Straight(Axis::NorthSouth) | TrackType::Single => Quat::IDENTITY,
        TrackType::Straight(Axis::EastWest) => Quat::from_rotation_y(std::f32::consts::FRAC_PI_2),
        TrackType::DeadEnd(Direction::North | Direction::South) => Quat::IDENTITY,
        TrackType::DeadEnd(Direction::East | Direction::West) => {
            Quat::from_rotation_y(std::f32::consts::FRAC_PI_2)
        }
        TrackType::Curve(corner) => {
            // Base curve (rotation=0) connects North and West = NorthWest
            match corner {
                Corner::NorthWest => Quat::IDENTITY,
                Corner::NorthEast => Quat::from_rotation_y(-std::f32::consts::FRAC_PI_2),
                Corner::SouthWest => Quat::from_rotation_y(std::f32::consts::FRAC_PI_2),
                Corner::SouthEast => Quat::from_rotation_y(std::f32::consts::PI),
            }
        }
        TrackType::Cross => Quat::IDENTITY,
    };

    let node = commands
        .spawn((
            Transform::from_translation(center).with_rotation(rotation),
            Visibility::default(),
        ))
        .id();
    commands.entity(parent).add_child(node);

    match track_type {
        TrackType::Straight(_) | TrackType::DeadEnd(_) | TrackType::Single => {
            spawn_straight_rails(commands, meshes, rail_mat, tie_mat, node);
        }
        TrackType::Curve(_) => {
            spawn_curve_rails(commands, meshes, rail_mat, tie_mat, node);
        }
        TrackType::Cross => {
            spawn_straight_rails(commands, meshes, rail_mat, tie_mat, node);
            // Second axis rotated 90°
            let node2 = commands
                .spawn((
                    Transform::from_translation(center)
                        .with_rotation(Quat::from_rotation_y(std::f32::consts::FRAC_PI_2)),
                    Visibility::default(),
                ))
                .id();
            commands.entity(parent).add_child(node2);
            spawn_straight_rails(commands, meshes, rail_mat, tie_mat, node2);
        }
    }
}

/// Spawn rails and ties for a straight track. All positions in local space (NorthSouth orientation).
fn spawn_straight_rails(
    commands: &mut Commands,
    meshes: &mut ResMut<Assets<Mesh>>,
    rail_mat: &Handle<StandardMaterial>,
    tie_mat: &Handle<StandardMaterial>,
    parent: Entity,
) {
    // Two rails offset on X
    for offset in [-0.15_f32, 0.15] {
        let rail = commands
            .spawn((
                Mesh3d(meshes.add(Cuboid::new(0.06, 0.04, 0.9))),
                MeshMaterial3d(rail_mat.clone()),
                Transform::from_translation(Vec3::new(offset, 0.02, 0.0)),
            ))
            .id();
        commands.entity(parent).add_child(rail);
    }
    // Ties along Z
    for i in -2..=2 {
        let z = i as f32 * 0.2;
        let tie = commands
            .spawn((
                Mesh3d(meshes.add(Cuboid::new(0.5, 0.02, 0.08))),
                MeshMaterial3d(tie_mat.clone()),
                Transform::from_translation(Vec3::new(0.0, 0.0, z)),
            ))
            .id();
        commands.entity(parent).add_child(tie);
    }
}

/// Spawn rails and ties for a curve. All in local space (base = NorthWest corner).
fn spawn_curve_rails(
    commands: &mut Commands,
    meshes: &mut ResMut<Assets<Mesh>>,
    rail_mat: &Handle<StandardMaterial>,
    tie_mat: &Handle<StandardMaterial>,
    parent: Entity,
) {
    let segments = 6;
    for i in 0..segments {
        let angle0 = std::f32::consts::FRAC_PI_2 * (i as f32 / segments as f32);
        let angle1 = std::f32::consts::FRAC_PI_2 * ((i + 1) as f32 / segments as f32);
        let mid_angle = (angle0 + angle1) / 2.0;
        let seg_len = 0.4 * std::f32::consts::FRAC_PI_2 / segments as f32;

        for rail_r in [0.25_f32, 0.55] {
            let cx = -0.5 + mid_angle.cos() * rail_r;
            let cz = -0.5 + mid_angle.sin() * rail_r;
            let seg_rot = Quat::from_rotation_y(-mid_angle);

            let rail = commands
                .spawn((
                    Mesh3d(meshes.add(Cuboid::new(0.06, 0.04, seg_len + 0.02))),
                    MeshMaterial3d(rail_mat.clone()),
                    Transform::from_translation(Vec3::new(cx, 0.02, cz)).with_rotation(seg_rot),
                ))
                .id();
            commands.entity(parent).add_child(rail);
        }
    }

    for i in 0..5 {
        let angle = std::f32::consts::FRAC_PI_2 * (i as f32 + 0.5) / 5.0;
        let cx = -0.5 + angle.cos() * 0.4;
        let cz = -0.5 + angle.sin() * 0.4;
        let tie_rot = Quat::from_rotation_y(-angle);

        let tie = commands
            .spawn((
                Mesh3d(meshes.add(Cuboid::new(0.5, 0.02, 0.08))),
                MeshMaterial3d(tie_mat.clone()),
                Transform::from_translation(Vec3::new(cx, 0.0, cz)).with_rotation(tie_rot),
            ))
            .id();
        commands.entity(parent).add_child(tie);
    }
}

// -- Public API --

pub fn place_track(commands: &mut Commands, coord: GridCoord, existing: &TrackGraph) -> bool {
    if coord.x < 0 || coord.x >= GRID_SIZE || coord.z < 0 || coord.z >= GRID_SIZE {
        return false;
    }
    if existing.has_track(&coord) {
        return false;
    }

    commands.spawn((
        TrackSegment {
            coord,
            track_type: TrackType::Single,
        },
        Transform::default(),
        Visibility::default(),
    ));
    commands.write_message(TrackChanged);
    true
}

pub fn remove_track(
    commands: &mut Commands,
    coord: GridCoord,
    tracks: &Query<(Entity, &TrackSegment)>,
) -> bool {
    for (entity, seg) in tracks {
        if seg.coord == coord {
            commands.entity(entity).despawn();
            commands.write_message(TrackChanged);
            return true;
        }
    }
    false
}
