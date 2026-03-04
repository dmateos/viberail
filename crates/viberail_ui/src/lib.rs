use bevy::prelude::*;
use viberail_core::{BuildMode, GameSet, HoveredCell};

pub struct UiPlugin;

impl Plugin for UiPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Startup, setup_ui)
            .add_systems(
                Update,
                (handle_mode_keys, update_toolbar_text).in_set(GameSet::Rendering),
            );
    }
}

#[derive(Component)]
struct ToolbarText;

fn setup_ui(mut commands: Commands) {
    commands.spawn((
        ToolbarText,
        Text::new("[1] Track  [2] Station  [3] Demolish  [Esc] Select  |  [T] Spawn Train"),
        TextFont {
            font_size: 18.0,
            ..default()
        },
        TextColor(Color::WHITE),
        Node {
            position_type: PositionType::Absolute,
            bottom: Val::Px(10.0),
            left: Val::Px(10.0),
            ..default()
        },
    ));
}

fn handle_mode_keys(
    keyboard: Res<ButtonInput<KeyCode>>,
    _current_mode: Res<State<BuildMode>>,
    mut next_mode: ResMut<NextState<BuildMode>>,
) {
    if keyboard.just_pressed(KeyCode::Digit1) {
        next_mode.set(BuildMode::TrackPlace);
    }
    if keyboard.just_pressed(KeyCode::Digit2) {
        next_mode.set(BuildMode::StationPlace);
    }
    if keyboard.just_pressed(KeyCode::Digit3) {
        next_mode.set(BuildMode::Demolish);
    }
    if keyboard.just_pressed(KeyCode::Escape) {
        next_mode.set(BuildMode::None);
    }
}

fn update_toolbar_text(
    mode: Res<State<BuildMode>>,
    hovered: Res<HoveredCell>,
    mut query: Query<(&mut Text, &mut TextColor), With<ToolbarText>>,
) {
    let Ok((mut text, mut color)) = query.single_mut() else {
        return;
    };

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
        "[1] Track  [2] Station  [3] Demolish  [Esc] Select  |  Mode: {mode_str}  |  {hover_str}  |  [T] Spawn Train"
    );

    *color = match **mode {
        BuildMode::None => TextColor(Color::WHITE),
        BuildMode::TrackPlace => TextColor(Color::srgb(0.5, 1.0, 0.5)),
        BuildMode::StationPlace => TextColor(Color::srgb(0.5, 0.5, 1.0)),
        BuildMode::Demolish => TextColor(Color::srgb(1.0, 0.5, 0.5)),
        _ => TextColor(Color::WHITE),
    };
}
