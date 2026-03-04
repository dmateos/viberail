use bevy::asset::RenderAssetUsages;
use bevy::mesh::Indices;
use bevy::prelude::*;
use bevy::render::render_resource::PrimitiveTopology;
use crate::core::{GRID_SIZE, GridCoord, HoveredCell};

pub struct TerrainPlugin;

impl Plugin for TerrainPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<TerrainMap>()
            .add_systems(Startup, spawn_terrain)
            .add_systems(Update, draw_grid);
    }
}

const TERRAIN_BASE_Y: f32 = -2.0;
pub const SEA_LEVEL: f32 = -1.35;
const TERRAIN_SEED: u32 = 0xC0FFEE77;
const CHUNK_SIZE: i32 = 16;
const TREE_DENSITY: f32 = 0.32;
const HEIGHT_SCALE: f32 = 4.5;
const TERRACE_STEP: f32 = 0.30;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Biome {
    Water,
    Sand,
    Grass,
    Forest,
    Mountain,
}

#[derive(Resource, Default)]
pub struct TerrainMap {
    heights: Vec<f32>,
    moisture: Vec<f32>,
    biomes: Vec<Biome>,
}

impl TerrainMap {
    fn idx(x: i32, z: i32) -> usize {
        (z as usize) * (GRID_SIZE as usize) + (x as usize)
    }

    pub fn height_at(&self, x: i32, z: i32) -> Option<f32> {
        if x < 0 || z < 0 || x >= GRID_SIZE || z >= GRID_SIZE {
            return None;
        }
        self.heights.get(Self::idx(x, z)).copied()
    }

    pub fn moisture_at(&self, x: i32, z: i32) -> Option<f32> {
        if x < 0 || z < 0 || x >= GRID_SIZE || z >= GRID_SIZE {
            return None;
        }
        self.moisture.get(Self::idx(x, z)).copied()
    }

    fn biome_at(&self, x: i32, z: i32) -> Option<Biome> {
        if x < 0 || z < 0 || x >= GRID_SIZE || z >= GRID_SIZE {
            return None;
        }
        self.biomes.get(Self::idx(x, z)).copied()
    }
}

pub fn terrain_height_at_coord(map: &TerrainMap, coord: GridCoord) -> f32 {
    map.height_at(coord.x, coord.z).unwrap_or(0.0)
}

pub fn terrain_world_pos(map: &TerrainMap, coord: GridCoord) -> Vec3 {
    Vec3::new(
        coord.x as f32 + 0.5,
        terrain_height_at_coord(map, coord),
        coord.z as f32 + 0.5,
    )
}

pub fn track_height_at_coord(map: &TerrainMap, coord: GridCoord) -> f32 {
    // Terrain chunk triangles use a NE<->SW diagonal in each cell.
    // Center sits on that edge; add adaptive tiny clearance on rough cells.
    let x0 = coord.x.clamp(0, GRID_SIZE - 1);
    let z0 = coord.z.clamp(0, GRID_SIZE - 1);
    let x1 = (coord.x + 1).clamp(0, GRID_SIZE - 1);
    let z1 = (coord.z + 1).clamp(0, GRID_SIZE - 1);

    let h00 = map.height_at(x0, z0).unwrap_or_else(|| terrain_height_at_coord(map, coord));
    let h10 = map.height_at(x1, z0).unwrap_or(h00);
    let h01 = map.height_at(x0, z1).unwrap_or(h00);
    let h11 = map.height_at(x1, z1).unwrap_or(h00);
    let center = (h10 + h01) * 0.5;
    let _rough = [h00, h10, h01, h11]
        .into_iter()
        .map(|h| (h - center).abs())
        .fold(0.0_f32, f32::max);

    center + 0.05
}

pub fn track_world_pos(map: &TerrainMap, coord: GridCoord) -> Vec3 {
    Vec3::new(coord.x as f32 + 0.5, track_height_at_coord(map, coord), coord.z as f32 + 0.5)
}

pub fn is_water_cell(map: &TerrainMap, coord: GridCoord) -> bool {
    terrain_height_at_coord(map, coord) <= SEA_LEVEL + 0.02
}

pub fn raycast_terrain(map: &TerrainMap, ray: &Ray3d, max_t: f32, dt: f32) -> Option<GridCoord> {
    let mut t = 0.0_f32;
    while t <= max_t {
        let p = ray.origin + ray.direction * t;
        let coord = GridCoord::from_world(p);
        if let Some(cell_h) = map.height_at(coord.x, coord.z) {
            if p.y <= cell_h + 0.02 {
                return Some(coord);
            }
        }
        t += dt;
    }
    None
}

fn spawn_terrain(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut terrain_map: ResMut<TerrainMap>,
) {
    let terrain_mat = materials.add(StandardMaterial {
        base_color: Color::WHITE,
        unlit: true,
        perceptual_roughness: 0.9,
        ..default()
    });
    let water_mat = materials.add(StandardMaterial {
        base_color: Color::srgb(0.10, 0.36, 0.62),
        perceptual_roughness: 0.18,
        metallic: 0.04,
        ..default()
    });
    let sky_mat = materials.add(StandardMaterial {
        base_color: Color::srgb(0.54, 0.74, 0.96),
        unlit: true,
        cull_mode: None,
        ..default()
    });
    let cloud_mat = materials.add(StandardMaterial {
        base_color: Color::srgba(1.0, 1.0, 1.0, 0.18),
        unlit: true,
        alpha_mode: AlphaMode::Blend,
        cull_mode: None,
        ..default()
    });

    terrain_map.heights.clear();
    terrain_map.moisture.clear();
    terrain_map.biomes.clear();
    terrain_map.heights.reserve((GRID_SIZE * GRID_SIZE) as usize);
    terrain_map.moisture.reserve((GRID_SIZE * GRID_SIZE) as usize);
    terrain_map.biomes.reserve((GRID_SIZE * GRID_SIZE) as usize);

    for z in 0..GRID_SIZE {
        for x in 0..GRID_SIZE {
            let h = terrain_height(x, z);
            let m = terrain_moisture(x, z);
            let b = classify_biome(h, m);
            terrain_map.heights.push(h);
            terrain_map.moisture.push(m);
            terrain_map.biomes.push(b);
        }
    }

    for chunk_z in (0..GRID_SIZE).step_by(CHUNK_SIZE as usize) {
        for chunk_x in (0..GRID_SIZE).step_by(CHUNK_SIZE as usize) {
            let mesh = build_terrain_chunk_mesh(chunk_x, chunk_z, &terrain_map);
            commands.spawn((
                Mesh3d(meshes.add(mesh)),
                MeshMaterial3d(terrain_mat.clone()),
                Transform::default(),
            ));
        }
    }

    let size = GRID_SIZE as f32 + 8.0;
    commands.spawn((
        Mesh3d(meshes.add(Plane3d::new(Vec3::Y, Vec2::splat(size / 2.0)))),
        MeshMaterial3d(water_mat),
        Transform::from_translation(Vec3::new(GRID_SIZE as f32 / 2.0, SEA_LEVEL, GRID_SIZE as f32 / 2.0)),
    ));

    // Simple skybox shell.
    commands.spawn((
        Mesh3d(meshes.add(Cuboid::new(5000.0, 2400.0, 5000.0))),
        MeshMaterial3d(sky_mat),
        Transform::from_translation(Vec3::new(GRID_SIZE as f32 / 2.0, 900.0, GRID_SIZE as f32 / 2.0)),
    ));
    spawn_cloud_layers(&mut commands, &mut meshes, cloud_mat);

    spawn_forest_trees(&mut commands, &mut meshes, &mut materials, &terrain_map);
}

fn draw_grid(mut gizmos: Gizmos, hovered: Res<HoveredCell>, terrain_map: Res<TerrainMap>) {
    if let Some(coord) = hovered.0 {
        if coord.x >= 0 && coord.x < GRID_SIZE && coord.z >= 0 && coord.z < GRID_SIZE {
            let y = terrain_map.height_at(coord.x, coord.z).unwrap_or(0.0) + 0.03;
            let center = Vec3::new(coord.x as f32 + 0.5, y, coord.z as f32 + 0.5);
            let half = 0.5;
            let highlight = Color::srgba(1.0, 0.95, 0.45, 0.8);
            let corners = [
                center + Vec3::new(-half, 0.0, -half),
                center + Vec3::new(half, 0.0, -half),
                center + Vec3::new(half, 0.0, half),
                center + Vec3::new(-half, 0.0, half),
            ];
            for i in 0..4 {
                gizmos.line(corners[i], corners[(i + 1) % 4], highlight);
            }
        }
    }
}

fn terrain_height(x: i32, z: i32) -> f32 {
    let xf = x as f32;
    let zf = z as f32;
    let large = fractal_noise2(xf * 0.050, zf * 0.050, TERRAIN_SEED, 4, 0.5);
    let detail = fractal_noise2(xf * 0.120, zf * 0.120, TERRAIN_SEED ^ 0xA5A5_5A5A, 3, 0.55);
    let n = (large * 0.75 + detail * 0.25).clamp(0.0, 1.0);
    let h = (-0.42 + n * 0.82) * HEIGHT_SCALE;
    (h / TERRACE_STEP).round() * TERRACE_STEP
}

fn terrain_moisture(x: i32, z: i32) -> f32 {
    fractal_noise2(
        x as f32 * 0.070,
        z as f32 * 0.070,
        TERRAIN_SEED ^ 0x1F2E_3D4C,
        3,
        0.6,
    )
}

fn classify_biome(height: f32, moisture: f32) -> Biome {
    if height <= SEA_LEVEL + 0.02 {
        Biome::Water
    } else if height > 1.15 {
        Biome::Mountain
    } else if height < SEA_LEVEL + 0.32 {
        Biome::Sand
    } else if moisture > 0.56 {
        Biome::Forest
    } else {
        Biome::Grass
    }
}

fn biome_color(biome: Biome) -> [f32; 4] {
    match biome {
        Biome::Water => [0.12, 0.40, 0.66, 1.0],
        Biome::Sand => [0.74, 0.68, 0.45, 1.0],
        Biome::Grass => [0.24, 0.67, 0.20, 1.0],
        Biome::Forest => [0.12, 0.47, 0.14, 1.0],
        Biome::Mountain => [0.46, 0.50, 0.50, 1.0],
    }
}

fn build_terrain_chunk_mesh(chunk_x: i32, chunk_z: i32, terrain_map: &TerrainMap) -> Mesh {
    let end_x = (chunk_x + CHUNK_SIZE).min(GRID_SIZE);
    let end_z = (chunk_z + CHUNK_SIZE).min(GRID_SIZE);
    let width = (end_x - chunk_x + 1) as usize;
    let depth = (end_z - chunk_z + 1) as usize;

    let mut positions: Vec<[f32; 3]> = Vec::with_capacity(width * depth);
    let mut normals: Vec<Vec3> = vec![Vec3::ZERO; width * depth];
    let mut colors: Vec<[f32; 4]> = Vec::with_capacity(width * depth);
    let mut uvs: Vec<[f32; 2]> = Vec::with_capacity(width * depth);
    let mut indices: Vec<u32> = Vec::with_capacity((width - 1) * (depth - 1) * 6);

    for vz in chunk_z..=end_z {
        for vx in chunk_x..=end_x {
            let height = sample_vertex_height(vx, vz, terrain_map);
            let moisture = sample_vertex_moisture(vx, vz, terrain_map);
            let biome = classify_biome(height, moisture);
            positions.push([vx as f32, height, vz as f32]);
            colors.push(biome_color(biome));
            uvs.push([vx as f32 / GRID_SIZE as f32, vz as f32 / GRID_SIZE as f32]);
        }
    }

    for z in 0..(depth - 1) {
        for x in 0..(width - 1) {
            let i0 = (z * width + x) as u32;
            let i1 = i0 + 1;
            let i2 = i0 + width as u32;
            let i3 = i2 + 1;

            indices.extend_from_slice(&[i0, i2, i1, i1, i2, i3]);
        }
    }

    for tri in indices.chunks_exact(3) {
        let a = tri[0] as usize;
        let b = tri[1] as usize;
        let c = tri[2] as usize;
        let pa = Vec3::from_array(positions[a]);
        let pb = Vec3::from_array(positions[b]);
        let pc = Vec3::from_array(positions[c]);
        let n = (pb - pa).cross(pc - pa).normalize_or_zero();
        normals[a] += n;
        normals[b] += n;
        normals[c] += n;
    }

    let final_normals: Vec<[f32; 3]> = normals
        .into_iter()
        .map(|n| n.normalize_or_zero().to_array())
        .collect();

    let mut mesh = Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::MAIN_WORLD | RenderAssetUsages::RENDER_WORLD,
    );
    mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, positions);
    mesh.insert_attribute(Mesh::ATTRIBUTE_NORMAL, final_normals);
    mesh.insert_attribute(Mesh::ATTRIBUTE_UV_0, uvs);
    mesh.insert_attribute(Mesh::ATTRIBUTE_COLOR, colors);
    mesh.insert_indices(Indices::U32(indices));
    mesh
}

fn sample_vertex_height(vx: i32, vz: i32, terrain_map: &TerrainMap) -> f32 {
    let sx = vx.clamp(0, GRID_SIZE - 1);
    let sz = vz.clamp(0, GRID_SIZE - 1);
    terrain_map.height_at(sx, sz).unwrap_or(TERRAIN_BASE_Y)
}

fn sample_vertex_moisture(vx: i32, vz: i32, terrain_map: &TerrainMap) -> f32 {
    let sx = vx.clamp(0, GRID_SIZE - 1);
    let sz = vz.clamp(0, GRID_SIZE - 1);
    terrain_map.moisture_at(sx, sz).unwrap_or(0.5)
}

fn spawn_forest_trees(
    commands: &mut Commands,
    meshes: &mut ResMut<Assets<Mesh>>,
    materials: &mut ResMut<Assets<StandardMaterial>>,
    terrain_map: &TerrainMap,
) {
    let trunk_mesh = meshes.add(Cuboid::new(0.14, 0.52, 0.14));
    let leaf_mesh_big = meshes.add(Cuboid::new(0.62, 0.38, 0.62));
    let leaf_mesh_small = meshes.add(Cuboid::new(0.44, 0.32, 0.44));
    let trunk_mat = materials.add(StandardMaterial {
        base_color: Color::srgb(0.22, 0.14, 0.09),
        perceptual_roughness: 0.95,
        ..default()
    });
    let leaf_mat_dark = materials.add(StandardMaterial {
        base_color: Color::srgb(0.10, 0.34, 0.12),
        perceptual_roughness: 0.9,
        ..default()
    });
    let leaf_mat_light = materials.add(StandardMaterial {
        base_color: Color::srgb(0.20, 0.52, 0.20),
        perceptual_roughness: 0.9,
        ..default()
    });

    for z in 0..GRID_SIZE {
        for x in 0..GRID_SIZE {
            if terrain_map.biome_at(x, z) != Some(Biome::Forest) {
                continue;
            }
            let h = terrain_map.height_at(x, z).unwrap_or(0.0);
            if h <= SEA_LEVEL + 0.03 {
                continue;
            }

            let r = hash_to_unit(x, z, TERRAIN_SEED ^ 0x55AA_11EE);
            if r > TREE_DENSITY {
                continue;
            }

            let jitter_x = hash_to_unit(x, z, TERRAIN_SEED ^ 0x1234_4321) - 0.5;
            let jitter_z = hash_to_unit(x, z, TERRAIN_SEED ^ 0x89AB_CDEF) - 0.5;
            let height_scale = 1.05 + hash_to_unit(x, z, TERRAIN_SEED ^ 0xDEAD_BEEF) * 0.7;
            let pos = Vec3::new(
                x as f32 + 0.5 + jitter_x * 0.35,
                h,
                z as f32 + 0.5 + jitter_z * 0.35,
            );

            commands
                .spawn((Transform::from_translation(pos), Visibility::default()))
                .with_children(|parent| {
                    parent.spawn((
                        Mesh3d(trunk_mesh.clone()),
                        MeshMaterial3d(trunk_mat.clone()),
                        Transform::from_translation(Vec3::new(0.0, 0.26 * height_scale, 0.0))
                            .with_scale(Vec3::new(1.0, height_scale, 1.0)),
                    ));
                    parent.spawn((
                        Mesh3d(leaf_mesh_big.clone()),
                        MeshMaterial3d(leaf_mat_dark.clone()),
                        Transform::from_translation(Vec3::new(0.0, 0.58 * height_scale, 0.0))
                            .with_scale(Vec3::new(1.0, height_scale, 1.0)),
                    ));
                    parent.spawn((
                        Mesh3d(leaf_mesh_small.clone()),
                        MeshMaterial3d(leaf_mat_light.clone()),
                        Transform::from_translation(Vec3::new(0.0, 0.82 * height_scale, 0.0))
                            .with_scale(Vec3::new(1.0, height_scale, 1.0)),
                    ));
                });
        }
    }
}

fn spawn_cloud_layers(
    commands: &mut Commands,
    meshes: &mut ResMut<Assets<Mesh>>,
    cloud_mat: Handle<StandardMaterial>,
) {
    let cloud_mesh = meshes.add(Cuboid::new(120.0, 0.6, 52.0));
    for i in 0..14 {
        let x = hash_to_unit(i, 11, TERRAIN_SEED ^ 0xA11C_E5A1) * GRID_SIZE as f32;
        let z = hash_to_unit(i, 37, TERRAIN_SEED ^ 0xBEEF_5501) * GRID_SIZE as f32;
        let y = 42.0 + hash_to_unit(i, 73, TERRAIN_SEED ^ 0x33CC_1188) * 26.0;
        let yaw = (hash_to_unit(i, 29, TERRAIN_SEED ^ 0xCC77_9999) - 0.5) * 0.9;
        let sx = 0.6 + hash_to_unit(i, 91, TERRAIN_SEED ^ 0x517E_0199) * 1.4;
        let sz = 0.55 + hash_to_unit(i, 103, TERRAIN_SEED ^ 0x82CC_12AA) * 1.6;

        commands.spawn((
            Mesh3d(cloud_mesh.clone()),
            MeshMaterial3d(cloud_mat.clone()),
            Transform::from_translation(Vec3::new(x, y, z))
                .with_rotation(Quat::from_rotation_y(yaw))
                .with_scale(Vec3::new(sx, 1.0, sz)),
        ));
    }
}

fn fractal_noise2(x: f32, z: f32, seed: u32, octaves: u32, persistence: f32) -> f32 {
    let mut freq = 1.0;
    let mut amp = 1.0;
    let mut sum = 0.0;
    let mut norm = 0.0;

    for i in 0..octaves {
        let octave_seed = seed.wrapping_add(i.wrapping_mul(0x9E37_79B9));
        sum += value_noise2(x * freq, z * freq, octave_seed) * amp;
        norm += amp;
        freq *= 2.0;
        amp *= persistence;
    }

    if norm > 0.0 { sum / norm } else { 0.0 }
}

fn value_noise2(x: f32, z: f32, seed: u32) -> f32 {
    let x0 = x.floor() as i32;
    let z0 = z.floor() as i32;
    let x1 = x0 + 1;
    let z1 = z0 + 1;

    let tx = smoothstep(x - x0 as f32);
    let tz = smoothstep(z - z0 as f32);

    let v00 = hash_to_unit(x0, z0, seed);
    let v10 = hash_to_unit(x1, z0, seed);
    let v01 = hash_to_unit(x0, z1, seed);
    let v11 = hash_to_unit(x1, z1, seed);

    let a = lerp(v00, v10, tx);
    let b = lerp(v01, v11, tx);
    lerp(a, b, tz)
}

fn hash_to_unit(x: i32, z: i32, seed: u32) -> f32 {
    let mut h = seed ^ (x as u32).wrapping_mul(0x85EB_CA6B) ^ (z as u32).wrapping_mul(0xC2B2_AE35);
    h ^= h >> 16;
    h = h.wrapping_mul(0x7FEB_352D);
    h ^= h >> 15;
    h = h.wrapping_mul(0x846C_A68B);
    h ^= h >> 16;
    h as f32 / u32::MAX as f32
}

fn smoothstep(t: f32) -> f32 {
    t * t * (3.0 - 2.0 * t)
}

fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}
