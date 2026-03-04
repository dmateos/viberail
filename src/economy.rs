use std::collections::HashMap;

use bevy::prelude::*;
use crate::core::{GameSet, GridCoord, GRID_SIZE};
use crate::track::TrackGraph;
use crate::terrain::{terrain_world_pos, TerrainMap};

pub struct EconomyPlugin;

impl Plugin for EconomyPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<PlayerWallet>()
            .add_systems(Startup, spawn_towns_and_industries)
            .add_systems(
                Update,
                (
                    generate_passengers,
                    industry_produce,
                    industry_output_to_stations,
                    spawn_station_meshes,
                    spawn_town_meshes,
                    spawn_industry_meshes,
                )
                    .in_set(GameSet::Simulation),
            );
    }
}

// -- Money --

pub const TRACK_COST: i32 = 100;
pub const STATION_COST: i32 = 500;

#[derive(Resource)]
pub struct PlayerWallet {
    pub money: i32,
}

impl Default for PlayerWallet {
    fn default() -> Self {
        Self { money: 10_000 }
    }
}

impl PlayerWallet {
    pub fn can_afford(&self, cost: i32) -> bool {
        self.money >= cost
    }

    pub fn spend(&mut self, cost: i32) -> bool {
        if self.money >= cost {
            self.money -= cost;
            true
        } else {
            false
        }
    }

    pub fn earn(&mut self, amount: i32) {
        self.money += amount;
    }
}

pub fn delivery_income(cargo_type: CargoType, amount: u32, distance: i32) -> i32 {
    let base = match cargo_type {
        CargoType::Passengers => 2,
        CargoType::Grain => 3,
        CargoType::Coal => 4,
        CargoType::Iron => 5,
        CargoType::Food => 6,
        CargoType::Goods => 8,
    };
    base * amount as i32 * distance.max(1)
}

// -- Cargo --

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum CargoType {
    Passengers,
    Grain,
    Coal,
    Iron,
    Food,
    Goods,
}

// -- Station --

#[derive(Component)]
pub struct Station {
    pub name: String,
    pub coord: GridCoord,
    pub cargo_waiting: HashMap<CargoType, u32>,
}

impl Station {
    pub fn new(name: String, coord: GridCoord) -> Self {
        Self { name, coord, cargo_waiting: HashMap::new() }
    }
}

#[derive(Component)]
struct StationHasMesh;

// -- Town --

#[derive(Component)]
pub struct Town {
    pub name: String,
    pub coord: GridCoord,
    pub population: u32,
    pub demands: Vec<CargoType>,
}

#[derive(Component)]
struct TownHasMesh;

// -- Industry --

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum IndustryType {
    Farm,
    Mine,
}

#[derive(Component)]
pub struct Industry {
    pub industry_type: IndustryType,
    pub coord: GridCoord,
    pub output_timer: f32,
    pub stockpile: HashMap<CargoType, u32>,
}

impl Industry {
    pub fn outputs(&self) -> Vec<(CargoType, u32)> {
        match self.industry_type {
            IndustryType::Farm => vec![(CargoType::Grain, 2)],
            IndustryType::Mine => vec![(CargoType::Coal, 1), (CargoType::Iron, 1)],
        }
    }
}

#[derive(Component)]
struct IndustryHasMesh;

const INDUSTRY_OUTPUT_INTERVAL: f32 = 5.0;
const INDUSTRY_STATION_RANGE: i32 = 5;

// -- Systems --

fn spawn_towns_and_industries(mut commands: Commands) {
    // Spawn a few towns
    let towns = [
        ("Riverside", GridCoord::new(10, 10)),
        ("Hilltop", GridCoord::new(30, 15)),
        ("Lakewood", GridCoord::new(50, 40)),
    ];

    for (name, coord) in towns {
        commands.spawn((
            Town {
                name: name.to_string(),
                coord,
                population: 100,
                demands: vec![CargoType::Passengers, CargoType::Food, CargoType::Goods],
            },
            Transform::default(),
            Visibility::default(),
        ));
    }

    // Spawn industries
    let industries = [
        (IndustryType::Farm, GridCoord::new(15, 8)),
        (IndustryType::Farm, GridCoord::new(45, 35)),
        (IndustryType::Mine, GridCoord::new(25, 20)),
        (IndustryType::Mine, GridCoord::new(48, 45)),
    ];

    for (itype, coord) in industries {
        commands.spawn((
            Industry {
                industry_type: itype,
                coord,
                output_timer: 0.0,
                stockpile: HashMap::new(),
            },
            Transform::default(),
            Visibility::default(),
        ));
    }
}

fn generate_passengers(time: Res<Time>, mut stations: Query<&mut Station>, towns: Query<&Town>) {
    let town_coords: Vec<GridCoord> = towns.iter().map(|t| t.coord).collect();

    for mut station in &mut stations {
        // Stations near towns generate more passengers
        let near_town = town_coords.iter().any(|tc| {
            (tc.x - station.coord.x).abs() + (tc.z - station.coord.z).abs() <= 5
        });

        let rate = if near_town { 1.0 } else { 0.2 };
        let current = station.cargo_waiting.entry(CargoType::Passengers).or_insert(0);
        if *current < 50 {
            *current = (*current as f32 + rate * time.delta_secs()) as u32;
        }
    }
}

fn industry_produce(time: Res<Time>, mut industries: Query<&mut Industry>) {
    for mut industry in &mut industries {
        industry.output_timer += time.delta_secs();
        if industry.output_timer >= INDUSTRY_OUTPUT_INTERVAL {
            industry.output_timer -= INDUSTRY_OUTPUT_INTERVAL;
            let outputs = industry.outputs();
            for (cargo, amount) in outputs {
                let stockpile = industry.stockpile.entry(cargo).or_insert(0);
                if *stockpile < 100 {
                    *stockpile += amount;
                }
            }
        }
    }
}

fn industry_output_to_stations(
    mut industries: Query<&mut Industry>,
    mut stations: Query<&mut Station>,
) {
    // Collect industry data first to avoid borrow conflicts
    let industry_data: Vec<(GridCoord, Vec<(CargoType, u32)>)> = industries
        .iter()
        .filter_map(|industry| {
            let cargo: Vec<(CargoType, u32)> = industry.stockpile
                .iter()
                .filter(|(_, amount)| **amount > 0)
                .map(|(cargo, amount)| (*cargo, *amount))
                .collect();
            if cargo.is_empty() { None } else { Some((industry.coord, cargo)) }
        })
        .collect();

    for (industry_coord, cargo_to_transfer) in &industry_data {
        // Find nearest station in range
        let mut nearest_coord: Option<(GridCoord, i32)> = None;
        for station in stations.iter() {
            let dist = (station.coord.x - industry_coord.x).abs()
                + (station.coord.z - industry_coord.z).abs();
            if dist <= INDUSTRY_STATION_RANGE {
                if nearest_coord.is_none() || dist < nearest_coord.unwrap().1 {
                    nearest_coord = Some((station.coord, dist));
                }
            }
        }

        let Some((target_coord, _)) = nearest_coord else { continue };

        // Transfer to station
        for mut station in &mut stations {
            if station.coord == target_coord {
                for &(cargo, amount) in cargo_to_transfer {
                    *station.cargo_waiting.entry(cargo).or_insert(0) += amount;
                }
                break;
            }
        }

        // Clear industry stockpile
        for mut industry in &mut industries {
            if industry.coord == *industry_coord {
                for &(cargo, _) in cargo_to_transfer {
                    industry.stockpile.insert(cargo, 0);
                }
                break;
            }
        }
    }
}

fn spawn_station_meshes(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    terrain_map: Res<TerrainMap>,
    stations_without_mesh: Query<(Entity, &Station), Without<StationHasMesh>>,
) {
    if stations_without_mesh.is_empty() { return; }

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
        let center = terrain_world_pos(&terrain_map, station.coord);

        let platform = commands.spawn((
            Mesh3d(meshes.add(Cuboid::new(0.9, 0.08, 0.9))),
            MeshMaterial3d(platform_mat.clone()),
            Transform::from_translation(center + Vec3::Y * 0.04),
        )).id();

        let building = commands.spawn((
            Mesh3d(meshes.add(Cuboid::new(0.4, 0.3, 0.4))),
            MeshMaterial3d(platform_mat.clone()),
            Transform::from_translation(center + Vec3::new(0.0, 0.23, 0.0)),
        )).id();

        let roof = commands.spawn((
            Mesh3d(meshes.add(Cuboid::new(0.5, 0.05, 0.5))),
            MeshMaterial3d(roof_mat.clone()),
            Transform::from_translation(center + Vec3::new(0.0, 0.41, 0.0)),
        )).id();

        commands.entity(entity)
            .insert(StationHasMesh)
            .add_child(platform)
            .add_child(building)
            .add_child(roof);
    }
}

fn spawn_town_meshes(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    terrain_map: Res<TerrainMap>,
    towns_without_mesh: Query<(Entity, &Town), Without<TownHasMesh>>,
) {
    if towns_without_mesh.is_empty() { return; }

    let building_mat = materials.add(StandardMaterial {
        base_color: Color::srgb(0.75, 0.7, 0.6),
        perceptual_roughness: 0.8,
        ..default()
    });
    let roof_mat = materials.add(StandardMaterial {
        base_color: Color::srgb(0.4, 0.3, 0.25),
        perceptual_roughness: 0.7,
        ..default()
    });

    for (entity, town) in &towns_without_mesh {
        let center = terrain_world_pos(&terrain_map, town.coord);

        // Main building
        let main_building = commands.spawn((
            Mesh3d(meshes.add(Cuboid::new(0.6, 0.4, 0.6))),
            MeshMaterial3d(building_mat.clone()),
            Transform::from_translation(center + Vec3::new(0.0, 0.2, 0.0)),
        )).id();

        // Roof
        let roof = commands.spawn((
            Mesh3d(meshes.add(Cuboid::new(0.7, 0.06, 0.7))),
            MeshMaterial3d(roof_mat.clone()),
            Transform::from_translation(center + Vec3::new(0.0, 0.43, 0.0)),
        )).id();

        // A couple smaller buildings nearby
        let small1 = commands.spawn((
            Mesh3d(meshes.add(Cuboid::new(0.35, 0.3, 0.35))),
            MeshMaterial3d(building_mat.clone()),
            Transform::from_translation(center + Vec3::new(0.8, 0.15, 0.3)),
        )).id();

        let small2 = commands.spawn((
            Mesh3d(meshes.add(Cuboid::new(0.3, 0.25, 0.4))),
            MeshMaterial3d(building_mat.clone()),
            Transform::from_translation(center + Vec3::new(-0.7, 0.125, -0.2)),
        )).id();

        commands.entity(entity)
            .insert(TownHasMesh)
            .add_child(main_building)
            .add_child(roof)
            .add_child(small1)
            .add_child(small2);
    }
}

fn spawn_industry_meshes(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    terrain_map: Res<TerrainMap>,
    industries_without_mesh: Query<(Entity, &Industry), Without<IndustryHasMesh>>,
) {
    if industries_without_mesh.is_empty() { return; }

    for (entity, industry) in &industries_without_mesh {
        let center = terrain_world_pos(&terrain_map, industry.coord);

        let (color, height) = match industry.industry_type {
            IndustryType::Farm => (Color::srgb(0.6, 0.7, 0.3), 0.25),
            IndustryType::Mine => (Color::srgb(0.5, 0.45, 0.4), 0.35),
        };

        let mat = materials.add(StandardMaterial {
            base_color: color,
            perceptual_roughness: 0.9,
            ..default()
        });

        let building = commands.spawn((
            Mesh3d(meshes.add(Cuboid::new(0.7, height, 0.7))),
            MeshMaterial3d(mat.clone()),
            Transform::from_translation(center + Vec3::new(0.0, height / 2.0, 0.0)),
        )).id();

        // Chimney/silo for mines, barn roof for farms
        let detail = match industry.industry_type {
            IndustryType::Farm => {
                let barn_mat = materials.add(StandardMaterial {
                    base_color: Color::srgb(0.7, 0.25, 0.2),
                    perceptual_roughness: 0.8,
                    ..default()
                });
                commands.spawn((
                    Mesh3d(meshes.add(Cuboid::new(0.8, 0.05, 0.8))),
                    MeshMaterial3d(barn_mat),
                    Transform::from_translation(center + Vec3::new(0.0, height + 0.025, 0.0)),
                )).id()
            }
            IndustryType::Mine => {
                let chimney_mat = materials.add(StandardMaterial {
                    base_color: Color::srgb(0.35, 0.3, 0.3),
                    perceptual_roughness: 0.9,
                    ..default()
                });
                commands.spawn((
                    Mesh3d(meshes.add(Cuboid::new(0.15, 0.3, 0.15))),
                    MeshMaterial3d(chimney_mat),
                    Transform::from_translation(center + Vec3::new(0.2, height + 0.15, 0.2)),
                )).id()
            }
        };

        commands.entity(entity)
            .insert(IndustryHasMesh)
            .add_child(building)
            .add_child(detail);
    }
}

// -- Public API --

pub fn place_station(
    commands: &mut Commands,
    coord: GridCoord,
    graph: &TrackGraph,
    existing_stations: &Query<(Entity, &Station)>,
    wallet: &mut PlayerWallet,
) -> bool {
    if !wallet.can_afford(STATION_COST) { return false; }
    if !graph.has_track(&coord) { return false; }
    if coord.x < 0 || coord.x >= GRID_SIZE || coord.z < 0 || coord.z >= GRID_SIZE { return false; }
    for (_, station) in existing_stations {
        if station.coord == coord { return false; }
    }

    wallet.spend(STATION_COST);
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
