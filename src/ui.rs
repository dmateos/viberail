use bevy::prelude::*;
use crate::core::{BuildMode, GameSet, HoveredCell};
use crate::economy::{PlayerWallet, Station, Town, Industry, IndustryType};
use crate::train::Train;

pub struct UiPlugin;

impl Plugin for UiPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Startup, setup_ui)
            .add_systems(
                Update,
                (handle_mode_keys, update_toolbar_text, update_info_panel).in_set(GameSet::Rendering),
            );
    }
}

#[derive(Component)]
struct ToolbarText;

#[derive(Component)]
struct InfoPanelText;

fn setup_ui(mut commands: Commands) {
    // Bottom toolbar
    commands.spawn((
        ToolbarText,
        Text::new("[1] Track  [2] Station  [3] Demolish  [Esc] Select  |  [T] Spawn Train"),
        TextFont { font_size: 18.0, ..default() },
        TextColor(Color::WHITE),
        Node {
            position_type: PositionType::Absolute,
            bottom: Val::Px(10.0),
            left: Val::Px(10.0),
            ..default()
        },
    ));

    // Top-right info panel
    commands.spawn((
        InfoPanelText,
        Text::new(""),
        TextFont { font_size: 16.0, ..default() },
        TextColor(Color::srgb(0.9, 0.9, 0.8)),
        Node {
            position_type: PositionType::Absolute,
            top: Val::Px(10.0),
            right: Val::Px(10.0),
            ..default()
        },
    ));
}

fn handle_mode_keys(
    keyboard: Res<ButtonInput<KeyCode>>,
    _current_mode: Res<State<BuildMode>>,
    mut next_mode: ResMut<NextState<BuildMode>>,
) {
    if keyboard.just_pressed(KeyCode::Digit1) { next_mode.set(BuildMode::TrackPlace); }
    if keyboard.just_pressed(KeyCode::Digit2) { next_mode.set(BuildMode::StationPlace); }
    if keyboard.just_pressed(KeyCode::Digit3) { next_mode.set(BuildMode::Demolish); }
    if keyboard.just_pressed(KeyCode::Escape) { next_mode.set(BuildMode::None); }
}

fn update_toolbar_text(
    mode: Res<State<BuildMode>>,
    hovered: Res<HoveredCell>,
    wallet: Res<PlayerWallet>,
    mut query: Query<(&mut Text, &mut TextColor), With<ToolbarText>>,
) {
    let Ok((mut text, mut color)) = query.single_mut() else { return };

    let mode_str = match **mode {
        BuildMode::None => "SELECT",
        BuildMode::TrackPlace => "TRACK",
        BuildMode::StationPlace => "STATION",
        BuildMode::SignalPlace => "SIGNAL",
        BuildMode::Demolish => "DEMOLISH",
    };

    let hover_str = match hovered.0 {
        Some(c) => format!("({}, {})", c.x, c.z),
        None => "---".to_string(),
    };

    **text = format!(
        "${money}  |  [1] Track  [2] Station  [3] Demolish  [Esc] Select  |  Mode: {mode_str}  |  {hover_str}  |  [T] Train  [R] Route  [Z/X] Tilt",
        money = wallet.money,
    );

    *color = match **mode {
        BuildMode::TrackPlace => TextColor(Color::srgb(0.5, 1.0, 0.5)),
        BuildMode::StationPlace => TextColor(Color::srgb(0.5, 0.5, 1.0)),
        BuildMode::Demolish => TextColor(Color::srgb(1.0, 0.5, 0.5)),
        _ => TextColor(Color::WHITE),
    };
}

fn update_info_panel(
    hovered: Res<HoveredCell>,
    stations: Query<&Station>,
    towns: Query<&Town>,
    industries: Query<&Industry>,
    trains: Query<&Train>,
    mut query: Query<&mut Text, With<InfoPanelText>>,
) {
    let Ok(mut text) = query.single_mut() else { return };

    let Some(coord) = hovered.0 else {
        **text = String::new();
        return;
    };

    let mut lines = Vec::new();

    // Check for station at hovered coord
    for station in &stations {
        if station.coord == coord {
            lines.push(format!("-- {} --", station.name));
            for (cargo, amount) in &station.cargo_waiting {
                if *amount > 0 {
                    lines.push(format!("  {:?}: {}", cargo, amount));
                }
            }
            if station.cargo_waiting.values().all(|&v| v == 0) {
                lines.push("  (empty)".to_string());
            }
        }
    }

    // Check for town
    for town in &towns {
        if town.coord == coord {
            lines.push(format!("-- {} (Pop: {}) --", town.name, town.population));
            lines.push(format!("  Demands: {:?}", town.demands));
        }
    }

    // Check for industry
    for industry in &industries {
        if industry.coord == coord {
            let name = match industry.industry_type {
                IndustryType::Farm => "Farm",
                IndustryType::Mine => "Mine",
            };
            lines.push(format!("-- {} --", name));
            for (cargo, amount) in &industry.stockpile {
                if *amount > 0 {
                    lines.push(format!("  {:?}: {}", cargo, amount));
                }
            }
        }
    }

    // Check for train
    for train in &trains {
        if train.current_segment == coord {
            let total_cargo: u32 = train.cargo.values().sum();
            lines.push(format!("-- Train --"));
            lines.push(format!("  Cargo: {}/{}", total_cargo, train.cargo_capacity));
            for (cargo, amount) in &train.cargo {
                if *amount > 0 {
                    lines.push(format!("    {:?}: {}", cargo, amount));
                }
            }
            let state_str = match train.state {
                crate::train::TrainState::Moving => "Moving",
                crate::train::TrainState::Stopped => "Stopped",
                crate::train::TrainState::WaitingAtStation { .. } => "At Station",
            };
            lines.push(format!("  State: {}", state_str));
        }
    }

    **text = lines.join("\n");
}
