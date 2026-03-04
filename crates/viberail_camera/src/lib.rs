use bevy::{camera::ScalingMode, input::mouse::MouseWheel, prelude::*};
use viberail_core::GRID_SIZE;

pub struct CameraPlugin;

impl Plugin for CameraPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Startup, spawn_camera)
            .add_systems(Update, (camera_pan, camera_zoom, camera_rotate));
    }
}

#[derive(Component)]
pub struct GameCamera {
    /// Orbit angle in radians around Y axis.
    pub yaw: f32,
    /// Distance-like zoom factor controlling viewport height.
    pub zoom: f32,
}

impl Default for GameCamera {
    fn default() -> Self {
        Self {
            yaw: std::f32::consts::FRAC_PI_4,
            zoom: 40.0,
        }
    }
}

/// Pivot point the camera orbits around.
#[derive(Component)]
pub struct CameraPivot;

fn spawn_camera(mut commands: Commands) {
    let cam = GameCamera::default();
    let center = Vec3::new(GRID_SIZE as f32 / 2.0, 0.0, GRID_SIZE as f32 / 2.0);
    let camera_offset = camera_offset(cam.yaw);

    // Pivot with camera as child
    commands
        .spawn((
            CameraPivot,
            Transform::from_translation(center),
            Visibility::default(),
        ))
        .with_child((
            cam,
            Camera3d::default(),
            Projection::from(OrthographicProjection {
                scaling_mode: ScalingMode::FixedVertical {
                    viewport_height: 40.0,
                },
                ..OrthographicProjection::default_3d()
            }),
            Transform::from_translation(camera_offset).looking_at(Vec3::ZERO, Vec3::Y),
        ));

    // Directional light (sun)
    commands.spawn((
        DirectionalLight {
            illuminance: 10_000.0,
            shadows_enabled: true,
            ..default()
        },
        Transform::from_rotation(Quat::from_euler(EulerRot::XYZ, -0.8, 0.4, 0.0)),
    ));
}

fn camera_offset(yaw: f32) -> Vec3 {
    let dist = 50.0_f32;
    let pitch = 0.9_f32;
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
    let Ok(cam) = cam_query.single() else {
        return;
    };
    let Ok(mut pivot) = pivot_query.single_mut() else {
        return;
    };

    let speed = cam.zoom * 0.5 * time.delta_secs();
    let mut dir = Vec3::ZERO;

    let forward = Vec3::new(-cam.yaw.cos(), 0.0, -cam.yaw.sin());
    let right = Vec3::new(-cam.yaw.sin(), 0.0, cam.yaw.cos());

    if keyboard.pressed(KeyCode::KeyW) {
        dir += forward;
    }
    if keyboard.pressed(KeyCode::KeyS) {
        dir -= forward;
    }
    if keyboard.pressed(KeyCode::KeyA) {
        dir -= right;
    }
    if keyboard.pressed(KeyCode::KeyD) {
        dir += right;
    }

    if dir.length_squared() > 0.0 {
        pivot.translation += dir.normalize() * speed;
    }
}

fn camera_zoom(
    mut wheel: MessageReader<MouseWheel>,
    mut cam_query: Query<(&mut GameCamera, &mut Projection)>,
) {
    let Ok((mut cam, mut proj)) = cam_query.single_mut() else {
        return;
    };

    for ev in wheel.read() {
        cam.zoom = (cam.zoom - ev.y * 3.0).clamp(10.0, 120.0);

        if let Projection::Orthographic(ref mut ortho) = *proj {
            ortho.scaling_mode = ScalingMode::FixedVertical {
                viewport_height: cam.zoom,
            };
        }
    }
}

fn camera_rotate(
    keyboard: Res<ButtonInput<KeyCode>>,
    time: Res<Time>,
    mut cam_query: Query<(&mut GameCamera, &mut Transform)>,
) {
    let Ok((mut cam, mut transform)) = cam_query.single_mut() else {
        return;
    };

    let rotate_speed = 1.5 * time.delta_secs();
    let mut rotated = false;

    if keyboard.pressed(KeyCode::KeyQ) {
        cam.yaw += rotate_speed;
        rotated = true;
    }
    if keyboard.pressed(KeyCode::KeyE) {
        cam.yaw -= rotate_speed;
        rotated = true;
    }

    if rotated {
        let offset = camera_offset(cam.yaw);
        *transform = Transform::from_translation(offset).looking_at(Vec3::ZERO, Vec3::Y);
    }
}
