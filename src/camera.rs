use bevy::{input::mouse::MouseWheel, prelude::*, window::PrimaryWindow};
use crate::core::GRID_SIZE;
use crate::terrain::{raycast_terrain, terrain_world_pos, TerrainMap};

pub struct CameraPlugin;

impl Plugin for CameraPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Startup, spawn_camera)
            .add_systems(Update, (camera_pan, camera_zoom, camera_rotate, camera_tilt));
    }
}

#[derive(Component)]
pub struct GameCamera {
    pub yaw: f32,
    pub pitch: f32,
    pub zoom: f32,
}

impl Default for GameCamera {
    fn default() -> Self {
        Self {
            yaw: std::f32::consts::FRAC_PI_4,
            pitch: 0.72,
            zoom: 40.0,
        }
    }
}

#[derive(Component)]
pub struct CameraPivot;

fn spawn_camera(mut commands: Commands) {
    let cam = GameCamera::default();
    let center = Vec3::new(GRID_SIZE as f32 / 2.0, 0.0, GRID_SIZE as f32 / 2.0);
    let camera_offset = camera_offset(cam.yaw, cam.pitch, cam.zoom);

    commands
        .spawn((
            CameraPivot,
            Transform::from_translation(center),
            Visibility::default(),
        ))
        .with_child((
            cam,
            Camera3d::default(),
            Projection::from(PerspectiveProjection {
                fov: 45.0_f32.to_radians(),
                near: 0.1,
                far: 2000.0,
                ..default()
            }),
            Transform::from_translation(camera_offset).looking_at(Vec3::ZERO, Vec3::Y),
        ));

    commands.spawn((
        DirectionalLight {
            illuminance: 18_000.0,
            shadows_enabled: false,
            ..default()
        },
        Transform::from_rotation(Quat::from_euler(EulerRot::XYZ, -0.8, 0.4, 0.0)),
    ));

    commands.spawn((
        DirectionalLight {
            illuminance: 8_500.0,
            shadows_enabled: false,
            color: Color::srgb(0.84, 0.90, 1.0),
            ..default()
        },
        Transform::from_rotation(Quat::from_euler(EulerRot::XYZ, -0.35, -2.3, 0.0)),
    ));
}

fn camera_offset(yaw: f32, pitch: f32, zoom: f32) -> Vec3 {
    let dist = (zoom * 1.35).clamp(28.0, 120.0);
    Vec3::new(
        yaw.cos() * pitch.cos() * dist,
        pitch.sin() * dist,
        yaw.sin() * pitch.cos() * dist,
    )
}

fn camera_pan(
    keyboard: Res<ButtonInput<KeyCode>>,
    time: Res<Time>,
    cam_query: Query<&GameCamera>,
    mut pivot_query: Query<&mut Transform, With<CameraPivot>>,
) {
    let Ok(cam) = cam_query.single() else { return };
    let Ok(mut pivot) = pivot_query.single_mut() else { return };

    let speed = cam.zoom * 0.5 * time.delta_secs();
    let mut dir = Vec3::ZERO;
    let forward = Vec3::new(-cam.yaw.cos(), 0.0, -cam.yaw.sin());
    let right = Vec3::new(-cam.yaw.sin(), 0.0, cam.yaw.cos());

    if keyboard.pressed(KeyCode::KeyW) { dir += forward; }
    if keyboard.pressed(KeyCode::KeyS) { dir -= forward; }
    if keyboard.pressed(KeyCode::KeyA) { dir -= right; }
    if keyboard.pressed(KeyCode::KeyD) { dir += right; }

    if dir.length_squared() > 0.0 {
        pivot.translation += dir.normalize() * speed;
    }
}

fn camera_zoom(
    mut wheel: MessageReader<MouseWheel>,
    window_query: Query<&Window, With<PrimaryWindow>>,
    terrain_map: Res<TerrainMap>,
    mut pivot_query: Query<&mut Transform, (With<CameraPivot>, Without<GameCamera>)>,
    mut cam_query: Query<(&Camera, &mut GameCamera, &mut Transform), (With<GameCamera>, Without<CameraPivot>)>,
) {
    let Ok((camera, mut cam, mut transform)) = cam_query.single_mut() else { return };
    let Ok(mut pivot) = pivot_query.single_mut() else { return };
    let cursor_pos = window_query.single().ok().and_then(|w| w.cursor_position());
    let zoom_focus_before = cursor_pos.and_then(|cursor| {
        screen_to_terrain_pos(camera, &pivot, &transform, cursor, &terrain_map)
    });
    let mut changed = false;

    for ev in wheel.read() {
        cam.zoom = (cam.zoom - ev.y * 1.0).clamp(12.0, 180.0);
        changed = true;
    }

    if changed {
        apply_camera_transform(&cam, &mut transform);
        if let (Some(cursor), Some(before)) = (cursor_pos, zoom_focus_before) {
            if let Some(after) = screen_to_terrain_pos(camera, &pivot, &transform, cursor, &terrain_map) {
                let delta = before - after;
                pivot.translation += Vec3::new(delta.x, 0.0, delta.z);
            }
        }
    }
}

fn camera_rotate(
    keyboard: Res<ButtonInput<KeyCode>>,
    time: Res<Time>,
    mut cam_query: Query<(&mut GameCamera, &mut Transform)>,
) {
    let Ok((mut cam, mut transform)) = cam_query.single_mut() else { return };

    let rotate_speed = 1.5 * time.delta_secs();
    let mut rotated = false;

    if keyboard.pressed(KeyCode::KeyQ) { cam.yaw += rotate_speed; rotated = true; }
    if keyboard.pressed(KeyCode::KeyE) { cam.yaw -= rotate_speed; rotated = true; }

    if rotated {
        apply_camera_transform(&cam, &mut transform);
    }
}

fn camera_tilt(
    keyboard: Res<ButtonInput<KeyCode>>,
    time: Res<Time>,
    mut cam_query: Query<(&mut GameCamera, &mut Transform)>,
) {
    let Ok((mut cam, mut transform)) = cam_query.single_mut() else { return };

    let tilt_speed = 1.2 * time.delta_secs();
    let mut tilted = false;

    if keyboard.pressed(KeyCode::KeyZ) {
        cam.pitch = (cam.pitch + tilt_speed).clamp(0.35, 1.25);
        tilted = true;
    }
    if keyboard.pressed(KeyCode::KeyX) {
        cam.pitch = (cam.pitch - tilt_speed).clamp(0.35, 1.25);
        tilted = true;
    }

    if tilted {
        apply_camera_transform(&cam, &mut transform);
    }
}

fn apply_camera_transform(cam: &GameCamera, transform: &mut Transform) {
    let offset = camera_offset(cam.yaw, cam.pitch, cam.zoom);
    *transform = Transform::from_translation(offset).looking_at(Vec3::ZERO, Vec3::Y);
}

fn screen_to_terrain_pos(
    camera: &Camera,
    pivot: &Transform,
    cam_local: &Transform,
    cursor: Vec2,
    terrain_map: &TerrainMap,
) -> Option<Vec3> {
    let cam_world = pivot.mul_transform(*cam_local);
    let ray = camera.viewport_to_world(&GlobalTransform::from(cam_world), cursor).ok()?;
    let coord = raycast_terrain(terrain_map, &ray, 1200.0, 0.35)?;
    Some(terrain_world_pos(terrain_map, coord))
}
