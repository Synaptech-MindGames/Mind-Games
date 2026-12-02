use bevy::math::Vec2;

pub const TILE_SIZE: f32 = 16.0;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PlatformDefinition {
    pub center: Vec2,
    pub size: Vec2,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HazardDefinition {
    pub center: Vec2,
    pub size: Vec2,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ButtonDefinition {
    pub id: &'static str,
    pub tile_x: u8,
    pub tile_y: u8,
    pub tile_width: u8,
    pub required_weight: u8,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LeverDefinition {
    pub id: &'static str,
    pub tile_x: u8,
    pub tile_y: u8,
    pub starts_on: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GateDefinition {
    pub id: &'static str,
    pub tile_x: u8,
    pub tile_y: u8,
    pub tile_width: u8,
    pub tile_height: u8,
    pub links: &'static [&'static str],
    pub any_link: bool,
    pub inverted: bool,
    pub moves_up: bool,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MovingPlatformDefinition {
    pub id: &'static str,
    pub path: &'static [(u8, u8)],
    pub tile_width: u8,
    /// Source units are pixels per simulation tick at 60 ticks per second.
    pub speed: f32,
    pub cycles: bool,
    pub links: &'static [&'static str],
    pub any_link: bool,
}

/// Authored grid and interactable data from the MIT-licensed Pico Park Online
/// reference. Coordinates are retained in 16-pixel source tiles.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ReferenceLevel {
    pub name: &'static str,
    pub hint: &'static str,
    pub min_players: u8,
    pub grid: &'static [&'static str],
    pub buttons: &'static [ButtonDefinition],
    pub levers: &'static [LeverDefinition],
    pub gates: &'static [GateDefinition],
    pub moving_platforms: &'static [MovingPlatformDefinition],
    pub door_links: &'static [&'static str],
    pub rope: bool,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LevelDefinition {
    pub name: &'static str,
    pub hint: &'static str,
    /// Used by the original Mind-Games gravity stage.
    pub spawn_points: &'static [Vec2],
    pub platforms: &'static [PlatformDefinition],
    pub hazards: &'static [HazardDefinition],
    pub blink_gravity: bool,
    pub key: Vec2,
    pub goal: Vec2,
    /// Present for the eight source-faithful reference stages.
    pub reference: Option<&'static ReferenceLevel>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LevelValidationError {
    MissingName,
    MissingGeometry,
    InvalidPlayerCount,
    NonFinitePosition,
    InvalidSize,
    InvalidGrid,
    InvalidTile,
    InvalidReferenceObject,
}

const NO_BUTTONS: [ButtonDefinition; 0] = [];
const NO_LEVERS: [LeverDefinition; 0] = [];
const NO_GATES: [GateDefinition; 0] = [];
const NO_MOVING_PLATFORMS: [MovingPlatformDefinition; 0] = [];
const NO_LINKS: [&str; 0] = [];

const FIRST_STEPS_GRID: [&str; 16] = [
    "################################################",
    "#..............................................#",
    "#..............................................#",
    "#..............................................#",
    "#..............................................#",
    "#..............................................#",
    "#..............................................#",
    "#..............................................#",
    "#..............................................#",
    "#.................#################............#",
    "#..............................................#",
    "#.......................................DDDDDDD#",
    "#..S.S..................................DDDDDDD#",
    "################################################",
    "################################################",
    "################################################",
];
const FIRST_STEPS_LEVERS: [LeverDefinition; 1] = [LeverDefinition {
    id: "l0",
    tile_x: 26,
    tile_y: 8,
    starts_on: false,
}];
const FIRST_STEPS_GATES: [GateDefinition; 1] = [GateDefinition {
    id: "g0",
    tile_x: 18,
    tile_y: 10,
    tile_width: 1,
    tile_height: 3,
    links: &["l0"],
    any_link: false,
    inverted: false,
    moves_up: false,
}];

const KEY_BEARER_GRID: [&str; 16] = [
    "################################################",
    "#..............................................#",
    "#..............................................#",
    "#..............................................#",
    "#..............................................#",
    "#..............................................#",
    "#..............................................#",
    "#.......................................K......#",
    "#...............................################",
    "#..............................................#",
    "#..............................................#",
    "#.......................................DDDDDDD#",
    "#..S.S......C.C.........................DDDDDDD#",
    "################################################",
    "################################################",
    "################################################",
];

const PRESSURE_GRID: [&str; 16] = [
    "################################################",
    "#..............................................#",
    "#..............................................#",
    "#..............................................#",
    "#..............................................#",
    "#...............#..............................#",
    "#...............#..............................#",
    "#...............#..............................#",
    "#..............##..............................#",
    "#............####..............................#",
    "#............####..............................#",
    "#..........#####........................DDDDDDD#",
    "#.S.SC.....#####........................DDDDDDD#",
    "################################################",
    "################################################",
    "################################################",
];
const PRESSURE_BUTTONS: [ButtonDefinition; 1] = [ButtonDefinition {
    id: "b0",
    tile_x: 6,
    tile_y: 12,
    tile_width: 2,
    required_weight: 2,
}];
const PRESSURE_LEVERS: [LeverDefinition; 1] = [LeverDefinition {
    id: "l0",
    tile_x: 24,
    tile_y: 12,
    starts_on: false,
}];
const PRESSURE_GATES: [GateDefinition; 2] = [
    GateDefinition {
        id: "g0",
        tile_x: 16,
        tile_y: 11,
        tile_width: 1,
        tile_height: 2,
        links: &["b0"],
        any_link: false,
        inverted: false,
        moves_up: false,
    },
    GateDefinition {
        id: "g1",
        tile_x: 16,
        tile_y: 1,
        tile_width: 1,
        tile_height: 4,
        links: &["l0"],
        any_link: false,
        inverted: false,
        moves_up: false,
    },
];

const THROW_ME_GRID: [&str; 16] = [
    "################################################",
    "#..............................................#",
    "#..............................................#",
    "#..............................................#",
    "#..............................................#",
    "#..............................................#",
    "#..............................................#",
    "#..............................................#",
    "#..............................................#",
    "#..............................................#",
    "#..............................................#",
    "#.......................................DDDDDDD#",
    "#.S.S.K.........^^^^^^..................DDDDDDD#",
    "################################################",
    "################################################",
    "################################################",
];
const THROW_ME_LEVERS: [LeverDefinition; 1] = [LeverDefinition {
    id: "l0",
    tile_x: 30,
    tile_y: 12,
    starts_on: false,
}];
const THROW_ME_PLATFORM_PATH: [(u8, u8); 2] = [(22, 12), (14, 12)];
const THROW_ME_PLATFORMS: [MovingPlatformDefinition; 1] = [MovingPlatformDefinition {
    id: "p0",
    path: &THROW_ME_PLATFORM_PATH,
    tile_width: 3,
    speed: 0.8,
    cycles: false,
    links: &["l0"],
    any_link: false,
}];

const ELEVATOR_GRID: [&str; 16] = [
    "################################################",
    "#..............................................#",
    "#..............................................#",
    "#..............................................#",
    "#..............................DDDDDDD.........#",
    "#..............................DDDDDDD.........#",
    "#.............................#########........#",
    "#.....#######................#########.........#",
    "#.....#######..................................#",
    "#..............................................#",
    "#..............................................#",
    "#..............................................#",
    "#.......S.S....................................#",
    "################################################",
    "################################################",
    "################################################",
];
const ELEVATOR_BUTTONS: [ButtonDefinition; 1] = [ButtonDefinition {
    id: "b0",
    tile_x: 9,
    tile_y: 6,
    tile_width: 2,
    required_weight: 1,
}];
const ELEVATOR_LEVERS: [LeverDefinition; 1] = [LeverDefinition {
    id: "l0",
    tile_x: 32,
    tile_y: 5,
    starts_on: false,
}];
const ELEVATOR_LIFT_PATH: [(u8, u8); 2] = [(2, 12), (2, 7)];
const ELEVATOR_FERRY_PATH: [(u8, u8); 2] = [(14, 6), (27, 6)];
const ELEVATOR_PLATFORMS: [MovingPlatformDefinition; 2] = [
    MovingPlatformDefinition {
        id: "p0",
        path: &ELEVATOR_LIFT_PATH,
        tile_width: 3,
        speed: 0.45,
        cycles: false,
        links: &[],
        any_link: false,
    },
    MovingPlatformDefinition {
        id: "p1",
        path: &ELEVATOR_FERRY_PATH,
        tile_width: 3,
        speed: 0.7,
        cycles: false,
        links: &["b0", "l0"],
        any_link: true,
    },
];

const LONG_DROP_GRID: [&str; 26] = [
    "################################",
    "#..............................#",
    "#..S.S.........................#",
    "##########.....................#",
    "#..............................#",
    "#..............................#",
    "#.............---------........#",
    "#..............................#",
    "#..............................#",
    "#...---------..................#",
    "#..............................#",
    "#..............................#",
    "#...............-----------....#",
    "#..............................#",
    "#..............................#",
    "#..---------...................#",
    "#...........####################",
    "#..............................#",
    "#.......................K......#",
    "#.......................###....#",
    "#.......................###....#",
    "#DDDDDDD................###....#",
    "#DDDDDDD...^^^..........###....#",
    "################################",
    "################################",
    "################################",
];

const SPLIT_PATHS_GRID: [&str; 16] = [
    "################################################",
    "#..............#................#..............#",
    "#..............#................#..............#",
    "#..............#................#..............#",
    "#..............#................#..............#",
    "#..............#................#..............#",
    "#..............#................#..............#",
    "#..............#................#..............#",
    "#..............#................#..............#",
    "#..............#................#..............#",
    "#..............#................#..............#",
    "#...#####......:.....DDDDD......:.....#####....#",
    "#...#####......:....SDDDDDS.....:.....#####....#",
    "################################################",
    "################################################",
    "################################################",
];
const SPLIT_PATHS_BUTTONS: [ButtonDefinition; 2] = [
    ButtonDefinition {
        id: "b0",
        tile_x: 17,
        tile_y: 12,
        tile_width: 2,
        required_weight: 1,
    },
    ButtonDefinition {
        id: "b1",
        tile_x: 29,
        tile_y: 12,
        tile_width: 2,
        required_weight: 1,
    },
];
const SPLIT_PATHS_LEVERS: [LeverDefinition; 2] = [
    LeverDefinition {
        id: "l0",
        tile_x: 6,
        tile_y: 10,
        starts_on: false,
    },
    LeverDefinition {
        id: "l1",
        tile_x: 40,
        tile_y: 10,
        starts_on: false,
    },
];
const SPLIT_PATHS_GATES: [GateDefinition; 2] = [
    GateDefinition {
        id: "gL",
        tile_x: 15,
        tile_y: 11,
        tile_width: 1,
        tile_height: 2,
        links: &["b1"],
        any_link: false,
        inverted: false,
        moves_up: false,
    },
    GateDefinition {
        id: "gR",
        tile_x: 32,
        tile_y: 11,
        tile_width: 1,
        tile_height: 2,
        links: &["b0"],
        any_link: false,
        inverted: false,
        moves_up: false,
    },
];
const SPLIT_PATHS_DOOR_LINKS: [&str; 2] = ["l0", "l1"];

const CHAIN_GANG_GRID: [&str; 16] = [
    "################################################",
    "#..............................................#",
    "#..............................................#",
    "#..............................................#",
    "#..............................................#",
    "#..............................................#",
    "#..............................................#",
    "#..............................................#",
    "#......................................DDDDDDD.#",
    "#......................................DDDDDDD.#",
    "#...............#######................#########",
    "#...............#######................#########",
    "#.S.S.....^^^...#######...^^^..........#########",
    "################################################",
    "################################################",
    "################################################",
];

pub const REFERENCE_LEVELS: [ReferenceLevel; 8] = [
    ReferenceLevel {
        name: "First Steps",
        hint: "That ledge is too high for one. Stand on a friend, then find the lever.",
        min_players: 2,
        grid: &FIRST_STEPS_GRID,
        buttons: &NO_BUTTONS,
        levers: &FIRST_STEPS_LEVERS,
        gates: &FIRST_STEPS_GATES,
        moving_platforms: &NO_MOVING_PLATFORMS,
        door_links: &NO_LINKS,
        rope: false,
    },
    ReferenceLevel {
        name: "Key Bearer",
        hint: "Five tiles is too high, even standing on someone. What else can you stand on?",
        min_players: 2,
        grid: &KEY_BEARER_GRID,
        buttons: &NO_BUTTONS,
        levers: &NO_LEVERS,
        gates: &NO_GATES,
        moving_platforms: &NO_MOVING_PLATFORMS,
        door_links: &NO_LINKS,
        rope: false,
    },
    ReferenceLevel {
        name: "Pressure",
        hint: "The plate needs two. Someone has to stay behind — until they do not.",
        min_players: 2,
        grid: &PRESSURE_GRID,
        buttons: &PRESSURE_BUTTONS,
        levers: &PRESSURE_LEVERS,
        gates: &PRESSURE_GATES,
        moving_platforms: &NO_MOVING_PLATFORMS,
        door_links: &NO_LINKS,
        rope: false,
    },
    ReferenceLevel {
        name: "Throw Me",
        hint: "You cannot jump that. You can be thrown that. Mind the key.",
        min_players: 2,
        grid: &THROW_ME_GRID,
        buttons: &NO_BUTTONS,
        levers: &THROW_ME_LEVERS,
        gates: &NO_GATES,
        moving_platforms: &THROW_ME_PLATFORMS,
        door_links: &NO_LINKS,
        rope: false,
    },
    ReferenceLevel {
        name: "Elevator",
        hint: "The ferry runs while the plate is loaded. Find a way to keep it running.",
        min_players: 2,
        grid: &ELEVATOR_GRID,
        buttons: &ELEVATOR_BUTTONS,
        levers: &ELEVATOR_LEVERS,
        gates: &NO_GATES,
        moving_platforms: &ELEVATOR_PLATFORMS,
        door_links: &NO_LINKS,
        rope: false,
    },
    ReferenceLevel {
        name: "The Long Drop",
        hint: "Hold DOWN to drop through a platform. The key is higher than it looks.",
        min_players: 2,
        grid: &LONG_DROP_GRID,
        buttons: &NO_BUTTONS,
        levers: &NO_LEVERS,
        gates: &NO_GATES,
        moving_platforms: &NO_MOVING_PLATFORMS,
        door_links: &NO_LINKS,
        rope: false,
    },
    ReferenceLevel {
        name: "Split Paths",
        hint: "Each plate opens the other side. You will have to take turns.",
        min_players: 2,
        grid: &SPLIT_PATHS_GRID,
        buttons: &SPLIT_PATHS_BUTTONS,
        levers: &SPLIT_PATHS_LEVERS,
        gates: &SPLIT_PATHS_GATES,
        moving_platforms: &NO_MOVING_PLATFORMS,
        door_links: &SPLIT_PATHS_DOOR_LINKS,
        rope: false,
    },
    ReferenceLevel {
        name: "Chain Gang",
        hint: "You are tied together. Move as one.",
        min_players: 2,
        grid: &CHAIN_GANG_GRID,
        buttons: &NO_BUTTONS,
        levers: &NO_LEVERS,
        gates: &NO_GATES,
        moving_platforms: &NO_MOVING_PLATFORMS,
        door_links: &NO_LINKS,
        rope: true,
    },
];

const GRAVITY_SPAWNS: [Vec2; 4] = [
    Vec2::new(-440.0, -165.0),
    Vec2::new(-395.0, -165.0),
    Vec2::new(-350.0, -165.0),
    Vec2::new(-305.0, -165.0),
];
const BLINK_GRAVITY_PLATFORMS: [PlatformDefinition; 5] = [
    platform(0.0, -225.0, 1000.0, 40.0),
    platform(0.0, 245.0, 1000.0, 40.0),
    platform(-260.0, -60.0, 180.0, 18.0),
    platform(0.0, 80.0, 170.0, 18.0),
    platform(260.0, -60.0, 180.0, 18.0),
];
const NO_HAZARDS: [HazardDefinition; 0] = [];

const fn platform(x: f32, y: f32, width: f32, height: f32) -> PlatformDefinition {
    PlatformDefinition {
        center: Vec2::new(x, y),
        size: Vec2::new(width, height),
    }
}

pub const LEVELS: &[LevelDefinition] = &[
    LevelDefinition {
        name: REFERENCE_LEVELS[0].name,
        hint: REFERENCE_LEVELS[0].hint,
        spawn_points: &[],
        platforms: &[],
        hazards: &[],
        blink_gravity: false,
        key: Vec2::ZERO,
        goal: Vec2::ZERO,
        reference: Some(&REFERENCE_LEVELS[0]),
    },
    LevelDefinition {
        name: REFERENCE_LEVELS[1].name,
        hint: REFERENCE_LEVELS[1].hint,
        spawn_points: &[],
        platforms: &[],
        hazards: &[],
        blink_gravity: false,
        key: Vec2::ZERO,
        goal: Vec2::ZERO,
        reference: Some(&REFERENCE_LEVELS[1]),
    },
    LevelDefinition {
        name: REFERENCE_LEVELS[2].name,
        hint: REFERENCE_LEVELS[2].hint,
        spawn_points: &[],
        platforms: &[],
        hazards: &[],
        blink_gravity: false,
        key: Vec2::ZERO,
        goal: Vec2::ZERO,
        reference: Some(&REFERENCE_LEVELS[2]),
    },
    LevelDefinition {
        name: REFERENCE_LEVELS[3].name,
        hint: REFERENCE_LEVELS[3].hint,
        spawn_points: &[],
        platforms: &[],
        hazards: &[],
        blink_gravity: false,
        key: Vec2::ZERO,
        goal: Vec2::ZERO,
        reference: Some(&REFERENCE_LEVELS[3]),
    },
    LevelDefinition {
        name: REFERENCE_LEVELS[4].name,
        hint: REFERENCE_LEVELS[4].hint,
        spawn_points: &[],
        platforms: &[],
        hazards: &[],
        blink_gravity: false,
        key: Vec2::ZERO,
        goal: Vec2::ZERO,
        reference: Some(&REFERENCE_LEVELS[4]),
    },
    LevelDefinition {
        name: REFERENCE_LEVELS[5].name,
        hint: REFERENCE_LEVELS[5].hint,
        spawn_points: &[],
        platforms: &[],
        hazards: &[],
        blink_gravity: false,
        key: Vec2::ZERO,
        goal: Vec2::ZERO,
        reference: Some(&REFERENCE_LEVELS[5]),
    },
    LevelDefinition {
        name: REFERENCE_LEVELS[6].name,
        hint: REFERENCE_LEVELS[6].hint,
        spawn_points: &[],
        platforms: &[],
        hazards: &[],
        blink_gravity: false,
        key: Vec2::ZERO,
        goal: Vec2::ZERO,
        reference: Some(&REFERENCE_LEVELS[6]),
    },
    LevelDefinition {
        name: REFERENCE_LEVELS[7].name,
        hint: REFERENCE_LEVELS[7].hint,
        spawn_points: &[],
        platforms: &[],
        hazards: &[],
        blink_gravity: false,
        key: Vec2::ZERO,
        goal: Vec2::ZERO,
        reference: Some(&REFERENCE_LEVELS[7]),
    },
    LevelDefinition {
        name: "Blink Reversal",
        hint: "In connected BCI mode, each accepted jump/blink task action flips gravity; otherwise the switch is locked.",
        spawn_points: &GRAVITY_SPAWNS,
        platforms: &BLINK_GRAVITY_PLATFORMS,
        hazards: &NO_HAZARDS,
        blink_gravity: true,
        key: Vec2::new(0.0, 202.0),
        goal: Vec2::new(420.0, -155.0),
        reference: None,
    },
];

impl LevelDefinition {
    pub fn validate(&self) -> Result<(), LevelValidationError> {
        if self.name.trim().is_empty() {
            return Err(LevelValidationError::MissingName);
        }
        if let Some(reference) = self.reference {
            return validate_reference_level(reference);
        }
        if self.platforms.is_empty() {
            return Err(LevelValidationError::MissingGeometry);
        }
        if !(1..=4).contains(&self.spawn_points.len()) {
            return Err(LevelValidationError::InvalidPlayerCount);
        }
        if !is_finite(self.key)
            || !is_finite(self.goal)
            || self.spawn_points.iter().any(|point| !is_finite(*point))
            || self
                .platforms
                .iter()
                .any(|platform| !is_finite(platform.center))
            || self.hazards.iter().any(|hazard| !is_finite(hazard.center))
        {
            return Err(LevelValidationError::NonFinitePosition);
        }
        if self
            .platforms
            .iter()
            .any(|platform| !valid_size(platform.size))
            || self.hazards.iter().any(|hazard| !valid_size(hazard.size))
        {
            return Err(LevelValidationError::InvalidSize);
        }
        Ok(())
    }
}

fn validate_reference_level(level: &ReferenceLevel) -> Result<(), LevelValidationError> {
    if !(2..=8).contains(&level.min_players) {
        return Err(LevelValidationError::InvalidPlayerCount);
    }
    let Some(first_row) = level.grid.first() else {
        return Err(LevelValidationError::InvalidGrid);
    };
    let width = first_row.len();
    if width == 0 || level.grid.iter().any(|row| row.len() != width) {
        return Err(LevelValidationError::InvalidGrid);
    }
    let mut spawn_count = 0;
    let mut has_door = false;
    for row in level.grid {
        for tile in row.bytes() {
            if !matches!(
                tile,
                b'.' | b'#' | b'-' | b'^' | b'S' | b'C' | b'K' | b'@' | b'D' | b':'
            ) {
                return Err(LevelValidationError::InvalidTile);
            }
            spawn_count += usize::from(tile == b'S');
            has_door |= tile == b'D';
        }
    }
    if spawn_count == 0 || !has_door {
        return Err(LevelValidationError::InvalidGrid);
    }
    if level.buttons.iter().any(|button| {
        button.tile_width == 0 || button.required_weight == 0 || !source_id_exists(level, button.id)
    }) || level
        .levers
        .iter()
        .any(|lever| !source_id_exists(level, lever.id))
        || level.gates.iter().any(|gate| {
            gate.tile_width == 0
                || gate.tile_height == 0
                || gate.links.iter().any(|id| !source_id_exists(level, id))
        })
        || level.moving_platforms.iter().any(|platform| {
            platform.tile_width == 0
                || platform.path.len() < 2
                || !platform.speed.is_finite()
                || platform.speed <= 0.0
                || platform.links.iter().any(|id| !source_id_exists(level, id))
        })
        || level
            .door_links
            .iter()
            .any(|id| !source_id_exists(level, id))
    {
        return Err(LevelValidationError::InvalidReferenceObject);
    }
    Ok(())
}

fn source_id_exists(level: &ReferenceLevel, id: &str) -> bool {
    level.buttons.iter().any(|button| button.id == id)
        || level.levers.iter().any(|lever| lever.id == id)
}

fn is_finite(point: Vec2) -> bool {
    point.x.is_finite() && point.y.is_finite()
}

fn valid_size(size: Vec2) -> bool {
    is_finite(size) && size.x > 0.0 && size.y > 0.0
}

pub fn reference_size(level: &ReferenceLevel) -> (usize, usize) {
    (
        level.grid.first().map_or(0, |row| row.len()),
        level.grid.len(),
    )
}

pub fn source_point_to_world(level: &ReferenceLevel, x: f32, y: f32) -> Vec2 {
    let (width, height) = reference_size(level);
    Vec2::new(
        x - width as f32 * TILE_SIZE / 2.0,
        height as f32 * TILE_SIZE / 2.0 - y,
    )
}

pub fn source_rect_to_world(
    level: &ReferenceLevel,
    x: f32,
    y: f32,
    width: f32,
    height: f32,
) -> (Vec2, Vec2) {
    (
        source_point_to_world(level, x + width / 2.0, y + height / 2.0),
        Vec2::new(width, height),
    )
}

pub fn reference_spawn_points(
    level: &ReferenceLevel,
    player_width: f32,
    player_height: f32,
) -> Vec<Vec2> {
    let mut spawns = Vec::new();
    for (tile_y, row) in level.grid.iter().enumerate() {
        for (tile_x, tile) in row.bytes().enumerate() {
            if tile != b'S' {
                continue;
            }
            let x = tile_x as f32 * TILE_SIZE + 2.0 + player_width / 2.0;
            let y = tile_y as f32 * TILE_SIZE + 2.0 + player_height / 2.0;
            spawns.push(source_point_to_world(level, x, y));
        }
    }
    spawns
}

pub fn player_spawn(level: &LevelDefinition, slot: u8) -> Vec2 {
    let reference_spawns = level
        .reference
        .map(|reference| reference_spawn_points(reference, 12.0, 14.0));
    let spawn_points = reference_spawns.as_deref().unwrap_or(level.spawn_points);
    let spawn_count = spawn_points.len();
    if spawn_count == 0 {
        return Vec2::ZERO;
    }
    let spawn = spawn_points[usize::from(slot) % spawn_count];
    let tier = usize::from(slot) / spawn_count;
    if level.reference.is_some() {
        Vec2::new(spawn.x, spawn.y - tier as f32 * 18.0)
    } else {
        Vec2::new(spawn.x, spawn.y + tier as f32 * 50.0)
    }
}

pub fn grid_object_positions(level: &ReferenceLevel, tile_marker: u8) -> Vec<(usize, usize)> {
    level
        .grid
        .iter()
        .enumerate()
        .flat_map(|(y, row)| {
            row.bytes()
                .enumerate()
                .filter_map(move |(x, tile)| (tile == tile_marker).then_some((x, y)))
        })
        .collect()
}

pub fn reference_door_rect(level: &ReferenceLevel) -> Option<(Vec2, Vec2)> {
    let positions = grid_object_positions(level, b'D');
    let min_x = positions.iter().map(|(x, _)| *x).min()?;
    let max_x = positions.iter().map(|(x, _)| *x).max()?;
    let min_y = positions.iter().map(|(_, y)| *y).min()?;
    let max_y = positions.iter().map(|(_, y)| *y).max()?;
    Some(source_rect_to_world(
        level,
        min_x as f32 * TILE_SIZE,
        min_y as f32 * TILE_SIZE,
        (max_x - min_x + 1) as f32 * TILE_SIZE,
        (max_y - min_y + 1) as f32 * TILE_SIZE,
    ))
}

pub fn reference_key_position(level: &ReferenceLevel) -> Option<Vec2> {
    let &(tile_x, tile_y) = grid_object_positions(level, b'K').first()?;
    Some(source_point_to_world(
        level,
        tile_x as f32 * TILE_SIZE + 8.0,
        tile_y as f32 * TILE_SIZE + 10.0,
    ))
}

pub fn rectangles_overlap(center_a: Vec2, size_a: Vec2, center_b: Vec2, size_b: Vec2) -> bool {
    (center_a.x - center_b.x).abs() * 2.0 < size_a.x + size_b.x
        && (center_a.y - center_b.y).abs() * 2.0 < size_a.y + size_b.y
}

#[cfg(test)]
mod tests {
    use super::*;

    const INVALID_SIZE: [PlatformDefinition; 1] = [platform(0.0, 0.0, 0.0, 10.0)];
    const NON_FINITE_SPAWNS: [Vec2; 1] = [Vec2::new(f32::NAN, 0.0)];

    #[test]
    fn all_eight_reference_grids_and_the_bci_stage_are_valid() {
        assert_eq!(REFERENCE_LEVELS.len(), 8);
        assert_eq!(LEVELS.len(), 9);
        for reference in &REFERENCE_LEVELS {
            assert_eq!(
                validate_reference_level(reference),
                Ok(()),
                "{}",
                reference.name
            );
            assert_eq!(reference.min_players, 2);
            assert!(!reference_spawn_points(reference, 12.0, 14.0).is_empty());
        }
        for level in LEVELS {
            assert_eq!(level.validate(), Ok(()), "invalid level: {}", level.name);
        }
        assert!(LEVELS[8].blink_gravity);
        assert!(LEVELS[..8].iter().all(|level| !level.blink_gravity));
    }

    #[test]
    fn reference_stage_names_and_unique_mechanics_match_the_source_order() {
        assert_eq!(
            REFERENCE_LEVELS.map(|level| level.name),
            [
                "First Steps",
                "Key Bearer",
                "Pressure",
                "Throw Me",
                "Elevator",
                "The Long Drop",
                "Split Paths",
                "Chain Gang",
            ]
        );
        assert_eq!(REFERENCE_LEVELS[2].buttons[0].required_weight, 2);
        assert_eq!(REFERENCE_LEVELS[3].moving_platforms[0].links, ["l0"]);
        assert_eq!(REFERENCE_LEVELS[4].moving_platforms.len(), 2);
        assert!(REFERENCE_LEVELS[5].grid.iter().any(|row| row.contains('-')));
        assert_eq!(REFERENCE_LEVELS[6].door_links, ["l0", "l1"]);
        assert!(REFERENCE_LEVELS[7].rope);
    }

    #[test]
    fn source_tile_geometry_converts_to_centered_world_coordinates() {
        let level = &REFERENCE_LEVELS[0];
        assert_eq!(reference_size(level), (48, 16));
        let spawns = reference_spawn_points(level, 12.0, 14.0);
        assert_eq!(spawns.len(), 2);
        assert_eq!(spawns[0], Vec2::new(-328.0, -73.0));
        let (door_center, door_size) = reference_door_rect(level).unwrap();
        assert_eq!(door_size, Vec2::new(112.0, 32.0));
        assert_eq!(door_center, Vec2::new(312.0, -64.0));
    }

    #[test]
    fn reference_spawns_stack_downward_and_blink_spawns_keep_legacy_behavior() {
        assert_eq!(player_spawn(&LEVELS[0], 0), Vec2::new(-328.0, -73.0));
        assert_eq!(player_spawn(&LEVELS[0], 2), Vec2::new(-328.0, -91.0));
        assert_eq!(player_spawn(&LEVELS[8], 4), Vec2::new(-440.0, -115.0));
    }

    #[test]
    fn key_and_door_markers_are_compiled_from_the_authored_grid() {
        let key = reference_key_position(&REFERENCE_LEVELS[1]).unwrap();
        assert_eq!(key, Vec2::new(264.0, 6.0));
        assert_eq!(reference_key_position(&REFERENCE_LEVELS[0]), None);
        assert!(reference_door_rect(&REFERENCE_LEVELS[0]).is_some());
    }

    #[test]
    fn rectangle_overlap_uses_centered_bounds() {
        assert!(rectangles_overlap(
            Vec2::ZERO,
            Vec2::splat(10.0),
            Vec2::new(9.0, 0.0),
            Vec2::splat(10.0)
        ));
        assert!(!rectangles_overlap(
            Vec2::ZERO,
            Vec2::splat(10.0),
            Vec2::splat(10.0),
            Vec2::splat(10.0)
        ));
    }

    #[test]
    fn validation_rejects_invalid_legacy_geometry_and_spawn_counts() {
        let missing_geometry = LevelDefinition {
            platforms: &[],
            ..LEVELS[8]
        };
        assert_eq!(
            missing_geometry.validate(),
            Err(LevelValidationError::MissingGeometry)
        );

        let invalid_level = LevelDefinition {
            platforms: &INVALID_SIZE,
            ..LEVELS[8]
        };
        assert_eq!(
            invalid_level.validate(),
            Err(LevelValidationError::InvalidSize)
        );

        let no_spawns = LevelDefinition {
            spawn_points: &[],
            ..LEVELS[8]
        };
        assert_eq!(
            no_spawns.validate(),
            Err(LevelValidationError::InvalidPlayerCount)
        );
        assert_eq!(player_spawn(&no_spawns, 0), Vec2::ZERO);

        let non_finite_level = LevelDefinition {
            spawn_points: &NON_FINITE_SPAWNS,
            ..LEVELS[8]
        };
        assert_eq!(
            non_finite_level.validate(),
            Err(LevelValidationError::NonFinitePosition)
        );
    }
}
