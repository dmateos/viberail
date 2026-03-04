use bevy::prelude::*;

pub struct CorePlugin;

impl Plugin for CorePlugin {
    fn build(&self, app: &mut App) {
        app.init_state::<GameState>()
            .init_state::<BuildMode>()
            .configure_sets(
                Update,
                (GameSet::Input, GameSet::Simulation, GameSet::Rendering).chain(),
            );
    }
}

/// System sets for ordering across plugins. Input -> apply_deferred -> Simulation -> Rendering.
#[derive(SystemSet, Debug, Clone, PartialEq, Eq, Hash)]
pub enum GameSet {
    Input,
    Simulation,
    Rendering,
}

/// Grid coordinate in the world. Each cell is 1x1 unit.
#[derive(Component, Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct GridCoord {
    pub x: i32,
    pub z: i32,
}

impl GridCoord {
    pub fn new(x: i32, z: i32) -> Self {
        Self { x, z }
    }

    /// World-space center of this grid cell (y = 0).
    pub fn world_pos(&self) -> Vec3 {
        Vec3::new(self.x as f32 + 0.5, 0.0, self.z as f32 + 0.5)
    }

    /// Convert a world position to the grid coordinate it falls in.
    pub fn from_world(pos: Vec3) -> Self {
        Self {
            x: pos.x.floor() as i32,
            z: pos.z.floor() as i32,
        }
    }

    pub fn neighbors(&self) -> [GridCoord; 4] {
        [
            GridCoord::new(self.x, self.z - 1), // North
            GridCoord::new(self.x + 1, self.z), // East
            GridCoord::new(self.x, self.z + 1), // South
            GridCoord::new(self.x - 1, self.z), // West
        ]
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Direction {
    North,
    East,
    South,
    West,
}

impl Direction {
    pub fn offset(&self) -> (i32, i32) {
        match self {
            Direction::North => (0, -1),
            Direction::East => (1, 0),
            Direction::South => (0, 1),
            Direction::West => (-1, 0),
        }
    }

    pub fn opposite(&self) -> Self {
        match self {
            Direction::North => Direction::South,
            Direction::East => Direction::West,
            Direction::South => Direction::North,
            Direction::West => Direction::East,
        }
    }
}

#[derive(States, Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum GameState {
    #[default]
    Playing,
}

#[derive(SubStates, Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
#[source(GameState = GameState::Playing)]
pub enum BuildMode {
    #[default]
    None,
    TrackPlace,
    StationPlace,
    SignalPlace,
    Demolish,
}

/// Currently hovered grid cell.
#[derive(Resource, Default, Debug)]
pub struct HoveredCell(pub Option<GridCoord>);

// Constants
pub const GRID_SIZE: i32 = 64;
pub const CELL_SIZE: f32 = 1.0;
