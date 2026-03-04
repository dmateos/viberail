mod camera;
mod core;
mod economy;
mod input;
mod terrain;
mod track;
mod train;
mod ui;

use bevy::{prelude::*, window::WindowResolution};
use crate::core::{BuildMode, GameSet, HoveredCell};
use crate::economy::{PlayerWallet, Station};
use crate::terrain::TerrainMap;
use crate::track::{TrackGraph, TrackSegment};
use crate::train::Train;

fn main() {
    App::new()
        .add_plugins(DefaultPlugins.set(WindowPlugin {
            primary_window: Some(Window {
                title: "ViberRail".to_string(),
                resolution: WindowResolution::new(1280, 720),
                ..default()
            }),
            ..default()
        }))
        .add_plugins((
            core::CorePlugin,
            camera::CameraPlugin,
            terrain::TerrainPlugin,
            input::InputPlugin,
            track::TrackPlugin,
            train::TrainPlugin,
            economy::EconomyPlugin,
            ui::UiPlugin,
        ))
        .add_systems(
            Update,
            (handle_build_input, ApplyDeferred)
                .chain()
                .in_set(GameSet::Input),
        )
        .run();
}

fn handle_build_input(
    mut commands: Commands,
    mouse: Res<ButtonInput<MouseButton>>,
    keyboard: Res<ButtonInput<KeyCode>>,
    hovered: Res<HoveredCell>,
    mode: Res<State<BuildMode>>,
    graph: Res<TrackGraph>,
    terrain_map: Res<TerrainMap>,
    mut wallet: ResMut<PlayerWallet>,
    track_query: Query<(Entity, &TrackSegment)>,
    station_query: Query<(Entity, &Station)>,
    mut train_query: Query<&mut Train>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let Some(coord) = hovered.0 else { return };

    if mouse.just_pressed(MouseButton::Left) {
        match **mode {
            BuildMode::TrackPlace | BuildMode::None => {
                track::place_track(&mut commands, coord, &graph, &terrain_map, &mut wallet);
            }
            BuildMode::StationPlace => {
                economy::place_station(&mut commands, coord, &graph, &station_query, &mut wallet);
            }
            BuildMode::Demolish => {
                economy::remove_station(&mut commands, coord, &station_query);
                track::remove_track(&mut commands, coord, &track_query);
            }
            _ => {}
        }
    }

    if mouse.just_pressed(MouseButton::Right) {
        if !economy::remove_station(&mut commands, coord, &station_query) {
            track::remove_track(&mut commands, coord, &track_query);
        }
    }

    if keyboard.just_pressed(KeyCode::KeyT) && graph.has_track(&coord) {
        let occupied = train_query.iter().any(|t| t.current_segment == coord);
        if !occupied {
            train::spawn_train(&mut commands, &mut meshes, &mut materials, &terrain_map, coord);
        }
    }

    if keyboard.just_pressed(KeyCode::KeyR) {
        let station_coords: Vec<_> = station_query.iter().map(|(_, s)| s.coord).collect();
        if station_coords.len() >= 2 {
            for mut train in &mut train_query {
                if train.current_segment == coord {
                    train.route = station_coords.clone();
                    train.route_index = 0;
                }
            }
        }
    }
}
