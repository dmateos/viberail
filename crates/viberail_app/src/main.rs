use bevy::{prelude::*, window::WindowResolution};
use viberail_core::{BuildMode, GameSet, HoveredCell};
use viberail_economy::{self, Station};
use viberail_track::{self, TrackGraph, TrackSegment};
use viberail_train::{self, Train};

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
            viberail_core::CorePlugin,
            viberail_camera::CameraPlugin,
            viberail_terrain::TerrainPlugin,
            viberail_input::InputPlugin,
            viberail_track::TrackPlugin,
            viberail_train::TrainPlugin,
            viberail_economy::EconomyPlugin,
            viberail_ui::UiPlugin,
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
    track_query: Query<(Entity, &TrackSegment)>,
    station_query: Query<(Entity, &Station)>,
    mut train_query: Query<&mut Train>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let Some(coord) = hovered.0 else {
        return;
    };

    if mouse.just_pressed(MouseButton::Left) {
        match **mode {
            BuildMode::TrackPlace | BuildMode::None => {
                viberail_track::place_track(&mut commands, coord, &graph);
            }
            BuildMode::StationPlace => {
                let station_read: Vec<_> = station_query.iter().map(|(_, s)| s.coord).collect();
                // Reuse place_station with a read-only query workaround
                if graph.has_track(&coord)
                    && !station_read.iter().any(|&c| c == coord)
                {
                    let station_num = station_read.len() + 1;
                    commands.spawn((
                        Station::new(format!("Station {station_num}"), coord),
                        Transform::default(),
                        Visibility::default(),
                    ));
                }
            }
            BuildMode::Demolish => {
                viberail_economy::remove_station(&mut commands, coord, &station_query);
                viberail_track::remove_track(&mut commands, coord, &track_query);
            }
            _ => {}
        }
    }

    // Right click: remove station or track
    if mouse.just_pressed(MouseButton::Right) {
        if !viberail_economy::remove_station(&mut commands, coord, &station_query) {
            viberail_track::remove_track(&mut commands, coord, &track_query);
        }
    }

    // T key: spawn train at hovered track cell
    if keyboard.just_pressed(KeyCode::KeyT) && graph.has_track(&coord) {
        let occupied = train_query.iter().any(|t| t.current_segment == coord);
        if !occupied {
            viberail_train::spawn_train(&mut commands, &mut meshes, &mut materials, coord);
        }
    }

    // R key: assign route to train at hovered cell
    // Collects all station coords as the route for any train on this cell
    if keyboard.just_pressed(KeyCode::KeyR) {
        let station_coords: Vec<_> = station_query.iter().map(|(_, s)| s.coord).collect();
        if station_coords.len() >= 2 {
            for mut train in &mut train_query {
                if train.current_segment == coord {
                    train.route = station_coords.clone();
                    train.route_index = 0;
                    info!(
                        "Assigned route with {} stations to train at {:?}",
                        train.route.len(),
                        coord
                    );
                }
            }
        }
    }
}
