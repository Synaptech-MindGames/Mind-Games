use crate::bridge::{BciControlState, InterfaceBridge, update_interface};
use crate::gameplay::{
    JumpAssistState, NORMAL_GRAVITY, PlatformerInput, advance_platformer_motor_with_gravity,
    can_pick_up_key, horizontal_direction,
};
use crate::levels::{
    HazardDefinition, LEVELS, LevelDefinition, REFERENCE_LEVELS, TILE_SIZE, grid_object_positions,
    player_spawn, rectangles_overlap, reference_door_rect, reference_key_position, reference_size,
    source_rect_to_world,
};
use crate::visuals::{GameSprites, build_game_sprites};
use avian2d::prelude::*;
use bevy::camera::ScalingMode;
use bevy::input::InputPlugin;
use bevy::picking::hover::Hovered;
use bevy::prelude::*;
use bevy::time::TimeUpdateStrategy;
use bevy::ui::{Pressed, ZIndex};
use bevy::ui_widgets::{Activate, Button as UiButton};
use leafwing_input_manager::prelude::*;
use std::time::{Duration, Instant};

const PLAYER_SIZE: Vec2 = Vec2::new(12.0, 14.0);
const ROPE_SEGMENTS_PER_LINK: u8 = 8;
const MAX_ROPE_LINKS: u8 = 3;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InputMode {
    Keyboard,
    Bci,
}

#[derive(Debug, Clone, Copy, Resource)]
pub struct GameConfig {
    pub input_mode: InputMode,
    pub player_count: u8,
    pub headless: bool,
}

impl GameConfig {
    pub fn new(player_count: u8) -> Self {
        Self {
            input_mode: InputMode::Keyboard,
            player_count: player_count.clamp(1, 4),
            headless: false,
        }
    }

    fn headless(player_count: u8) -> Self {
        Self {
            input_mode: InputMode::Keyboard,
            player_count: player_count.clamp(1, 4),
            headless: true,
        }
    }
}

#[derive(Actionlike, PartialEq, Eq, Clone, Copy, Hash, Debug, Reflect)]
enum GameAction {
    MoveLeft,
    MoveRight,
    Jump,
    Down,
    Grab,
}

#[derive(Component, Clone, Copy)]
struct Player {
    spawn: Vec2,
    slot: u8,
    control: PlayerControl,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum PlayerControl {
    Keyboard,
    Bci,
}

#[derive(Component, Default)]
struct Grounded(bool);

#[derive(Component)]
struct Facing(i8);

impl Default for Facing {
    fn default() -> Self {
        Self(1)
    }
}

#[derive(Component, Default)]
struct PlayerMotorState(JumpAssistState);

#[derive(Component)]
struct CarryState {
    carrying: Option<Entity>,
    has_key: bool,
    facing: i8,
}

impl Default for CarryState {
    fn default() -> Self {
        Self {
            carrying: None,
            has_key: false,
            facing: 1,
        }
    }
}

#[derive(Component, Clone, Copy)]
struct CarriedBy(Entity);

#[derive(Component, Default)]
struct PlayerInputState {
    direction: i8,
    jump_pressed: bool,
    jump_held: bool,
    drop_through: bool,
    interact_pressed: bool,
}

#[derive(Component)]
struct LevelObject;

#[derive(Component)]
struct Platform;

#[derive(Component)]
struct OneWayPlatform;

#[derive(Component)]
struct ReferenceCrate;

#[derive(Component, Clone, Copy)]
struct SwitchState {
    id: &'static str,
    active: bool,
    initial_active: bool,
}

#[derive(Component, Clone, Copy)]
struct PressurePlate {
    tile_width: u8,
    required_weight: u8,
    size: Vec2,
}

#[derive(Component, Clone, Copy)]
struct Lever {
    size: Vec2,
}

#[derive(Component, Clone, Copy)]
struct GateState {
    definition: crate::levels::GateDefinition,
    open: bool,
}

#[derive(Component)]
struct MovingPlatformRuntime {
    definition: crate::levels::MovingPlatformDefinition,
    points: Vec<Vec2>,
    next_index: usize,
    direction: isize,
}

#[derive(Component, Clone, Copy)]
struct RopeSegment {
    gap: u8,
    segment: u8,
}

#[derive(Component, Clone, Copy)]
struct Hazard {
    size: Vec2,
}

#[derive(Component)]
struct KeyItem {
    reference: bool,
    spawn_position: Vec2,
    held_by: Option<Entity>,
    delivered: bool,
}

#[derive(Component, Clone, Copy)]
struct GoalDoor {
    size: Vec2,
    links: &'static [&'static str],
}

#[derive(Component)]
struct HudText;

#[derive(Component)]
struct HudPanel;

#[derive(Component)]
struct PauseMenu;

#[derive(Component)]
struct FloatingKey {
    base_y: f32,
    phase: f32,
}

#[derive(Component)]
struct ModeMenu;

#[derive(Component)]
struct ModeButton(InputMode);

#[derive(Resource, Default)]
struct ModeSelection(Option<InputMode>);

#[derive(Resource, Default)]
struct GameProgress {
    started: bool,
    paused: bool,
    key_collected: bool,
    won: bool,
    level_index: usize,
    gravity_epoch: u64,
}

pub struct PicoParkPlugin {
    config: GameConfig,
    bridge: InterfaceBridge,
}

impl PicoParkPlugin {
    pub fn new(config: GameConfig, bridge: InterfaceBridge) -> Self {
        Self { config, bridge }
    }
}

impl Plugin for PicoParkPlugin {
    fn build(&self, app: &mut App) {
        app.insert_resource(self.config)
            .insert_resource(self.bridge.clone())
            .init_resource::<BciControlState>()
            .init_resource::<GameProgress>()
            .init_resource::<GameSprites>()
            .init_resource::<ModeSelection>()
            .add_plugins(InputManagerPlugin::<GameAction>::default())
            .add_observer(on_mode_button_activate)
            .add_systems(Startup, setup_game)
            .add_systems(
                FixedUpdate,
                (
                    apply_player_motor,
                    move_reference_platforms,
                    constrain_player_rope,
                )
                    .chain(),
            )
            .add_systems(
                Update,
                (
                    update_interface,
                    toggle_pause,
                    choose_mode_with_keyboard,
                    apply_mode_selection,
                    update_mode_menu,
                    update_mode_button_styles,
                    refresh_grounded,
                    apply_player_input,
                    update_reference_mechanics,
                    update_reference_carry,
                    animate_key,
                    update_player_visuals,
                    respawn_fallen_players,
                    restart_game,
                    collect_key,
                    check_goal,
                    advance_level,
                    apply_blink_gravity,
                    update_pause_menu,
                    update_hud,
                )
                    .chain(),
            )
            .add_systems(
                Update,
                update_rope_visuals
                    .after(update_reference_carry)
                    .before(update_player_visuals),
            );
    }
}

fn setup_game(
    mut commands: Commands,
    config: Res<GameConfig>,
    mut progress: ResMut<GameProgress>,
    mut virtual_time: ResMut<Time<Virtual>>,
    mut game_sprites: ResMut<GameSprites>,
    mut images: Option<ResMut<Assets<Image>>>,
) {
    progress.started = config.headless;
    progress.level_index = 0;
    progress.gravity_epoch = 0;
    if progress.started {
        virtual_time.unpause();
    } else {
        virtual_time.pause();
    }
    if !config.headless {
        if let Some(images) = images.as_deref_mut() {
            *game_sprites = build_game_sprites(images);
        }
        let mut projection = OrthographicProjection::default_2d();
        projection.scaling_mode = ScalingMode::AutoMin {
            min_width: 1000.0,
            min_height: 600.0,
        };
        projection.scale = level_camera_scale(&LEVELS[progress.level_index]);
        commands.spawn((Camera2d, Projection::Orthographic(projection)));
        if let Some(background) = game_sprites.background.clone() {
            commands.spawn((
                Sprite {
                    image: background,
                    custom_size: Some(Vec2::new(1400.0, 1000.0)),
                    ..default()
                },
                Transform::from_xyz(0.0, 0.0, -100.0),
            ));
        }
    }

    let level = &LEVELS[progress.level_index];
    spawn_level(&mut commands, level, config.headless, &game_sprites);
    for slot in 0..config.player_count {
        let spawn = player_spawn(level, slot);
        let control = player_control_for(config.input_mode, slot);
        let color = player_color(slot);
        let mut entity = commands.spawn((
            Player {
                spawn,
                slot,
                control,
            },
            Grounded::default(),
            Facing::default(),
            PlayerMotorState::default(),
            CarryState::default(),
            PlayerInputState::default(),
            RigidBody::Dynamic,
            Collider::rectangle(PLAYER_SIZE.x, PLAYER_SIZE.y),
            LinearVelocity::default(),
            LockedAxes::ROTATION_LOCKED,
            Friction::new(0.0),
            Restitution::new(0.0),
            Transform::from_xyz(spawn.x, spawn.y, 2.0),
            input_map(slot),
        ));
        if !config.headless {
            let image = if level.reference.is_some() {
                game_sprites.reference_players.get(slot as usize)
            } else {
                game_sprites.players.get(slot as usize)
            };
            if let Some(image) = image {
                entity.insert(Sprite {
                    image: image.clone(),
                    custom_size: Some(PLAYER_SIZE),
                    ..default()
                });
            } else {
                entity.insert(Sprite::from_color(color, PLAYER_SIZE));
            }
        }
    }

    if !config.headless {
        spawn_hud(&mut commands);
        spawn_mode_menu(&mut commands, config.player_count);
        spawn_pause_menu(&mut commands);
    }
}

fn spawn_level(
    commands: &mut Commands,
    level: &LevelDefinition,
    headless: bool,
    sprites: &GameSprites,
) {
    if let Some(reference) = level.reference {
        spawn_reference_level(commands, reference, headless, sprites);
        return;
    }
    for platform in level.platforms {
        spawn_platform(commands, platform.center, platform.size, headless, sprites);
    }
    for hazard in level.hazards {
        spawn_hazard(commands, *hazard, headless, sprites);
    }

    spawn_key(
        commands,
        level.key,
        headless,
        sprites,
        Vec2::new(30.0, 34.0),
    );

    let door_size = Vec2::new(74.0, 102.0);
    let mut door = commands.spawn((
        LevelObject,
        GoalDoor {
            size: door_size,
            links: &[],
        },
        Transform::from_xyz(level.goal.x, level.goal.y, 0.0),
    ));
    if !headless {
        if let Some(image) = &sprites.exit {
            door.insert(Sprite {
                image: image.clone(),
                color: Color::srgb(0.75, 0.24, 0.34),
                custom_size: Some(door_size),
                ..default()
            });
        } else {
            door.insert(Sprite::from_color(Color::srgb(0.75, 0.24, 0.34), door_size));
        }
        commands.spawn((
            LevelObject,
            Text2d::new("EXIT"),
            TextFont {
                font_size: FontSize::Px(19.0),
                ..default()
            },
            Transform::from_xyz(level.goal.x, level.goal.y + 3.0, 3.0),
        ));
        if level.blink_gravity {
            commands.spawn((
                LevelObject,
                Text2d::new("BLINK / JUMP TO FLIP GRAVITY"),
                TextFont {
                    font_size: FontSize::Px(22.0),
                    ..default()
                },
                TextColor(Color::srgb(0.36, 0.91, 0.74)),
                Transform::from_xyz(0.0, 282.0, 3.0),
            ));
        }
    }
}

fn spawn_reference_level(
    commands: &mut Commands,
    level: &crate::levels::ReferenceLevel,
    headless: bool,
    sprites: &GameSprites,
) {
    if !headless
        && let Some(level_index) = REFERENCE_LEVELS
            .iter()
            .position(|candidate| candidate.name == level.name)
        && let Some(image) = sprites.reference_levels.get(level_index)
    {
        let (width, height) = reference_size(level);
        commands.spawn((
            LevelObject,
            Sprite {
                image: image.clone(),
                custom_size: Some(Vec2::new(
                    width as f32 * TILE_SIZE,
                    height as f32 * TILE_SIZE,
                )),
                ..default()
            },
            Transform::from_xyz(0.0, 0.0, -2.0),
        ));
    }
    if !headless && level.rope {
        for gap in 0..MAX_ROPE_LINKS {
            for segment in 0..ROPE_SEGMENTS_PER_LINK {
                commands.spawn((
                    LevelObject,
                    RopeSegment { gap, segment },
                    Visibility::Hidden,
                    Sprite::from_color(
                        Color::srgba(226.0 / 255.0, 200.0 / 255.0, 150.0 / 255.0, 0.85),
                        Vec2::splat(1.6),
                    ),
                    Transform::from_xyz(0.0, 0.0, 1.5),
                ));
            }
        }
    }
    for (tile_y, row) in level.grid.iter().enumerate() {
        let tiles = row.as_bytes();
        let mut tile_x = 0;
        while tile_x < tiles.len() {
            let tile = tiles[tile_x];
            if !matches!(tile, b'#' | b'-' | b'^') {
                if tile == b'C' {
                    let (center, size) = source_rect_to_world(
                        level,
                        tile_x as f32 * TILE_SIZE,
                        tile_y as f32 * TILE_SIZE,
                        TILE_SIZE,
                        TILE_SIZE,
                    );
                    let mut crate_entity = commands.spawn((
                        LevelObject,
                        ReferenceCrate,
                        RigidBody::Dynamic,
                        Collider::rectangle(size.x, size.y),
                        LinearVelocity::default(),
                        Friction::new(0.8),
                        Restitution::new(0.0),
                        Transform::from_xyz(center.x, center.y, 1.0),
                    ));
                    if !headless {
                        if let Some(image) = &sprites.reference_crate {
                            crate_entity.insert(Sprite {
                                image: image.clone(),
                                custom_size: Some(size),
                                ..default()
                            });
                        } else {
                            crate_entity
                                .insert(Sprite::from_color(Color::srgb(0.60, 0.43, 0.27), size));
                        }
                    }
                }
                tile_x += 1;
                continue;
            }
            let mut end = tile_x + 1;
            while end < tiles.len() && tiles[end] == tile {
                end += 1;
            }
            let (center, size) = source_rect_to_world(
                level,
                tile_x as f32 * TILE_SIZE,
                tile_y as f32 * TILE_SIZE,
                (end - tile_x) as f32 * TILE_SIZE,
                TILE_SIZE,
            );
            match tile {
                b'^' => spawn_hazard(commands, HazardDefinition { center, size }, true, sprites),
                b'#' => {
                    spawn_platform(commands, center, size, true, sprites);
                }
                b'-' => {
                    let (one_way_center, one_way_size) = source_rect_to_world(
                        level,
                        tile_x as f32 * TILE_SIZE,
                        tile_y as f32 * TILE_SIZE,
                        (end - tile_x) as f32 * TILE_SIZE,
                        4.0,
                    );
                    let platform =
                        spawn_platform(commands, one_way_center, one_way_size, true, sprites);
                    commands.entity(platform).insert(OneWayPlatform);
                }
                _ => unreachable!("filtered reference tile"),
            }
            tile_x = end;
        }
    }

    spawn_reference_objects(commands, level, headless, sprites);

    if let Some(key_position) = reference_key_position(level) {
        spawn_key(
            commands,
            key_position,
            headless,
            sprites,
            Vec2::new(10.0, 12.0),
        );
    }
    if let Some((door_center, door_size)) = reference_door_rect(level) {
        let mut door = commands.spawn((
            LevelObject,
            GoalDoor {
                size: door_size,
                links: level.door_links,
            },
            Transform::from_xyz(door_center.x, door_center.y, 0.0),
        ));
        if !headless {
            door.insert(Sprite::from_color(
                Color::srgba(0.43, 0.91, 0.66, 0.20),
                door_size,
            ));
        }
    }

    for (tile_x, tile_y) in grid_object_positions(level, b'@') {
        let (center, size) = source_rect_to_world(
            level,
            tile_x as f32 * TILE_SIZE,
            tile_y as f32 * TILE_SIZE,
            TILE_SIZE,
            TILE_SIZE,
        );
        let mut checkpoint =
            commands.spawn((LevelObject, Transform::from_xyz(center.x, center.y, 0.5)));
        if !headless {
            checkpoint.insert(Sprite::from_color(Color::srgb(0.35, 0.78, 0.91), size));
        }
    }
}

fn spawn_key(
    commands: &mut Commands,
    position: Vec2,
    headless: bool,
    sprites: &GameSprites,
    size: Vec2,
) {
    let is_reference_key = size == Vec2::new(10.0, 12.0);
    let mut key = commands.spawn((
        LevelObject,
        KeyItem {
            reference: is_reference_key,
            spawn_position: position,
            held_by: None,
            delivered: false,
        },
        Visibility::Inherited,
        FloatingKey {
            base_y: position.y,
            phase: position.x.abs() * 0.01,
        },
        Transform::from_xyz(position.x, position.y, 1.0),
    ));
    if is_reference_key {
        key.insert((
            RigidBody::Dynamic,
            Collider::rectangle(size.x, size.y),
            LinearVelocity::default(),
            Friction::new(0.4),
            Restitution::new(0.0),
        ));
    }
    if !headless {
        let image = if is_reference_key {
            sprites.reference_key.as_ref().or(sprites.key.as_ref())
        } else {
            sprites.key.as_ref()
        };
        let sprite_size = if is_reference_key {
            Vec2::splat(16.0)
        } else {
            size
        };
        if let Some(image) = image {
            key.insert(Sprite {
                image: image.clone(),
                custom_size: Some(sprite_size),
                ..default()
            });
        } else {
            key.insert(Sprite::from_color(
                Color::srgb(1.0, 0.78, 0.15),
                sprite_size,
            ));
        }
    }
}

fn spawn_hazard(
    commands: &mut Commands,
    hazard: HazardDefinition,
    headless: bool,
    sprites: &GameSprites,
) {
    let mut entity = commands.spawn((
        LevelObject,
        Hazard { size: hazard.size },
        RigidBody::Static,
        Collider::rectangle(hazard.size.x, hazard.size.y),
        Sensor,
        Transform::from_xyz(hazard.center.x, hazard.center.y, 0.5),
    ));
    if !headless {
        if let Some(image) = &sprites.hazard {
            entity.insert(Sprite {
                image: image.clone(),
                custom_size: Some(hazard.size),
                image_mode: SpriteImageMode::Tiled {
                    tile_x: true,
                    tile_y: false,
                    stretch_value: 1.0,
                },
                ..default()
            });
        } else {
            entity.insert(Sprite::from_color(
                Color::srgb(0.88, 0.20, 0.30),
                hazard.size,
            ));
        }
    }
}

fn spawn_mode_menu(commands: &mut Commands, player_count: u8) {
    commands
        .spawn((
            Node {
                width: percent(100),
                height: percent(100),
                align_items: AlignItems::Center,
                justify_content: JustifyContent::Center,
                padding: UiRect::all(px(18)),
                ..default()
            },
            BackgroundColor(Color::srgba(0.025, 0.045, 0.075, 0.92)),
            ModeMenu,
            ZIndex(10),
        ))
        .with_children(|parent| {
            parent
                .spawn((
                    Node {
                        width: percent(100),
                        max_width: px(600),
                        max_height: percent(94),
                        flex_direction: FlexDirection::Column,
                        align_items: AlignItems::Center,
                        row_gap: px(11),
                        padding: UiRect::all(px(26)),
                        border_radius: BorderRadius::all(px(18)),
                        ..default()
                    },
                    BackgroundColor(Color::srgba(0.075, 0.11, 0.16, 0.98)),
                ))
                .with_children(|panel| {
                    panel.spawn((
                        Text::new("MINDGAMES · TEAM 6"),
                        TextFont {
                            font_size: FontSize::Px(15.0),
                            ..default()
                        },
                        TextColor(Color::srgb(0.36, 0.91, 0.74)),
                    ));
                    panel.spawn((
                        Text::new("CO-OP PARK"),
                        TextFont {
                            font_size: FontSize::Px(40.0),
                            ..default()
                        },
                        TextColor(Color::srgb(0.96, 0.98, 1.0)),
                    ));
                    panel.spawn((
                        Text::new(format!("{player_count} players · local co-op")),
                        TextFont {
                            font_size: FontSize::Px(18.0),
                            ..default()
                        },
                        TextColor(Color::srgb(0.62, 0.80, 0.85)),
                    ));
                    panel.spawn((
                        Text::new("Choose a control mode"),
                        TextFont {
                            font_size: FontSize::Px(19.0),
                            ..default()
                        },
                        TextColor(Color::srgb(0.77, 0.83, 0.90)),
                    ));
                    spawn_mode_button(panel, InputMode::Keyboard, "KEYBOARD  ·  K");
                    spawn_mode_button(panel, InputMode::Bci, "BCI TASK ACTIONS  ·  B");
                    panel.spawn((
                        Text::new(
                            "Keyboard stays local and never connects to EEG. BCI accepts only validated emitted Pico Park actions; missing or abstaining actions stay neutral. No classifier is configured yet. Hand tracking is unavailable.",
                        ),
                        TextFont {
                            font_size: FontSize::Px(14.0),
                            ..default()
                        },
                        TextLayout::justify(Justify::Center),
                        TextColor(Color::srgb(0.68, 0.77, 0.84)),
                        Node {
                            width: percent(100),
                            ..default()
                        },
                    ));
                    panel.spawn((
                        Text::new(
                            "P1 A/D + Space  ·  P2 ←/→ + Right Shift\nP3 J/L + I  ·  P4 numpad 4/6 + 8\nEsc pause  ·  R restart  ·  N next level",
                        ),
                        TextFont {
                            font_size: FontSize::Px(14.0),
                            ..default()
                        },
                        TextLayout::justify(Justify::Center),
                        TextColor(Color::srgb(0.50, 0.66, 0.75)),
                        Node {
                            width: percent(100),
                            ..default()
                        },
                    ));
                });
        });
}

fn spawn_hud(commands: &mut Commands) {
    commands
        .spawn((
            Node {
                position_type: PositionType::Absolute,
                left: px(18),
                top: px(18),
                width: px(560),
                max_width: percent(96),
                flex_direction: FlexDirection::Column,
                padding: UiRect::all(px(14)),
                border_radius: BorderRadius::all(px(12)),
                display: Display::None,
                ..default()
            },
            BackgroundColor(Color::srgba(0.035, 0.065, 0.095, 0.88)),
            HudPanel,
            ZIndex(2),
        ))
        .with_children(|panel| {
            panel.spawn((
                Text::new(""),
                TextFont {
                    font_size: FontSize::Px(17.0),
                    ..default()
                },
                TextLayout::justify(Justify::Left),
                TextColor(Color::srgb(0.91, 0.96, 0.98)),
                Node {
                    width: percent(100),
                    ..default()
                },
                HudText,
            ));
        });
}

fn spawn_pause_menu(commands: &mut Commands) {
    commands
        .spawn((
            Node {
                width: percent(100),
                height: percent(100),
                align_items: AlignItems::Center,
                justify_content: JustifyContent::Center,
                display: Display::None,
                ..default()
            },
            BackgroundColor(Color::srgba(0.015, 0.025, 0.045, 0.78)),
            PauseMenu,
            ZIndex(20),
        ))
        .with_children(|parent| {
            parent
                .spawn((
                    Node {
                        width: percent(84),
                        max_width: px(420),
                        flex_direction: FlexDirection::Column,
                        align_items: AlignItems::Center,
                        row_gap: px(12),
                        padding: UiRect::all(px(26)),
                        border_radius: BorderRadius::all(px(16)),
                        ..default()
                    },
                    BackgroundColor(Color::srgb(0.075, 0.11, 0.16)),
                ))
                .with_children(|panel| {
                    panel.spawn((
                        Text::new("PAUSED"),
                        TextFont {
                            font_size: FontSize::Px(34.0),
                            ..default()
                        },
                        TextColor(Color::srgb(0.96, 0.98, 1.0)),
                    ));
                    panel.spawn((
                        Text::new("Esc to resume\nR to restart this level"),
                        TextFont {
                            font_size: FontSize::Px(19.0),
                            ..default()
                        },
                        TextLayout::justify(Justify::Center),
                        TextColor(Color::srgb(0.62, 0.80, 0.85)),
                    ));
                });
        });
}

fn spawn_mode_button(parent: &mut ChildSpawnerCommands, mode: InputMode, label: &'static str) {
    parent.spawn((
        UiButton,
        Hovered::default(),
        ModeButton(mode),
        Node {
            width: percent(100),
            height: px(68),
            align_items: AlignItems::Center,
            justify_content: JustifyContent::Center,
            border_radius: BorderRadius::all(px(10)),
            ..default()
        },
        BackgroundColor(Color::srgb(0.20, 0.31, 0.43)),
        children![(
            Text::new(label),
            TextFont {
                font_size: FontSize::Px(25.0),
                ..default()
            },
            TextColor(Color::srgb(0.96, 0.98, 1.0)),
        )],
    ));
}

fn on_mode_button_activate(
    activate: On<Activate>,
    buttons: Query<&ModeButton>,
    mut selection: ResMut<ModeSelection>,
) {
    if let Ok(button) = buttons.get(activate.entity) {
        selection.0 = Some(button.0);
    }
}

fn choose_mode_with_keyboard(
    keyboard: Res<ButtonInput<KeyCode>>,
    progress: Res<GameProgress>,
    mut selection: ResMut<ModeSelection>,
) {
    if progress.started {
        return;
    }
    if keyboard.just_pressed(KeyCode::KeyK) {
        selection.0 = Some(InputMode::Keyboard);
    } else if keyboard.just_pressed(KeyCode::KeyB) {
        selection.0 = Some(InputMode::Bci);
    }
}

fn apply_mode_selection(
    mut selection: ResMut<ModeSelection>,
    mut config: ResMut<GameConfig>,
    mut progress: ResMut<GameProgress>,
    mut virtual_time: ResMut<Time<Virtual>>,
    mut bridge: ResMut<InterfaceBridge>,
    mut players: Query<&mut Player>,
) {
    if progress.started {
        selection.0 = None;
        return;
    }
    let Some(mode) = selection.0.take() else {
        return;
    };
    config.input_mode = mode;
    *bridge = InterfaceBridge::start(mode == InputMode::Bci);
    for mut player in &mut players {
        player.control = player_control_for(mode, player.slot);
    }
    progress.started = true;
    virtual_time.unpause();
}

fn toggle_pause(
    keyboard: Res<ButtonInput<KeyCode>>,
    config: Res<GameConfig>,
    mut progress: ResMut<GameProgress>,
    mut virtual_time: ResMut<Time<Virtual>>,
    mut bci: ResMut<BciControlState>,
    mut bridge: ResMut<InterfaceBridge>,
) {
    if !progress.started || !keyboard.just_pressed(KeyCode::Escape) {
        return;
    }
    progress.paused = !progress.paused;
    bci.neutral();
    if progress.paused {
        virtual_time.pause();
        if config.input_mode == InputMode::Bci {
            bridge.game_paused();
        }
    } else {
        virtual_time.unpause();
        if config.input_mode == InputMode::Bci {
            bridge.game_resumed();
        }
    }
}

fn update_pause_menu(progress: Res<GameProgress>, mut menus: Query<&mut Node, With<PauseMenu>>) {
    for mut node in &mut menus {
        node.display = if progress.paused {
            Display::Flex
        } else {
            Display::None
        };
    }
}

fn update_mode_menu(progress: Res<GameProgress>, mut menus: Query<&mut Node, With<ModeMenu>>) {
    if progress.is_changed() {
        for mut node in &mut menus {
            node.display = if progress.started {
                Display::None
            } else {
                Display::Flex
            };
        }
    }
}

fn update_mode_button_styles(
    mut buttons: Query<(&Hovered, Has<Pressed>, &mut BackgroundColor), With<ModeButton>>,
) {
    for (hovered, pressed, mut background) in &mut buttons {
        background.0 = match (hovered.get(), pressed) {
            (_, true) => Color::srgb(0.15, 0.60, 0.48),
            (true, false) => Color::srgb(0.25, 0.43, 0.57),
            (false, false) => Color::srgb(0.20, 0.31, 0.43),
        };
    }
}

fn player_control_for(mode: InputMode, slot: u8) -> PlayerControl {
    if slot != 0 {
        return PlayerControl::Keyboard;
    }
    match mode {
        InputMode::Keyboard => PlayerControl::Keyboard,
        InputMode::Bci => PlayerControl::Bci,
    }
}

fn spawn_reference_objects(
    commands: &mut Commands,
    level: &crate::levels::ReferenceLevel,
    headless: bool,
    sprites: &GameSprites,
) {
    for button in level.buttons {
        let (center, size) = source_rect_to_world(
            level,
            f32::from(button.tile_x) * TILE_SIZE,
            f32::from(button.tile_y) * TILE_SIZE + TILE_SIZE - 6.0,
            f32::from(button.tile_width) * TILE_SIZE,
            6.0,
        );
        let mut plate = commands.spawn((
            LevelObject,
            PressurePlate {
                tile_width: button.tile_width,
                required_weight: button.required_weight,
                size,
            },
            SwitchState {
                id: button.id,
                active: false,
                initial_active: false,
            },
            Transform::from_xyz(center.x, center.y, 0.5),
        ));
        if !headless
            && let Some(image) =
                sprites
                    .reference_buttons
                    .get(&(button.tile_width, button.required_weight, false))
        {
            plate.insert(Sprite {
                image: image.clone(),
                custom_size: Some(Vec2::new(size.x, 10.0)),
                ..default()
            });
        }
    }
    for lever in level.levers {
        let (center, size) = source_rect_to_world(
            level,
            f32::from(lever.tile_x) * TILE_SIZE,
            f32::from(lever.tile_y) * TILE_SIZE,
            TILE_SIZE,
            TILE_SIZE,
        );
        let mut entity = commands.spawn((
            LevelObject,
            Lever { size },
            SwitchState {
                id: lever.id,
                active: lever.starts_on,
                initial_active: lever.starts_on,
            },
            Transform::from_xyz(center.x, center.y, 0.6),
        ));
        if !headless {
            let image = if lever.starts_on {
                sprites.reference_lever_on.as_ref()
            } else {
                sprites.reference_lever_off.as_ref()
            };
            if let Some(image) = image {
                entity.insert(Sprite {
                    image: image.clone(),
                    custom_size: Some(size),
                    ..default()
                });
            }
        }
    }
    for moving in level.moving_platforms {
        let size = Vec2::new(f32::from(moving.tile_width) * TILE_SIZE, 6.0);
        let points: Vec<Vec2> = moving
            .path
            .iter()
            .map(|(tile_x, tile_y)| {
                source_rect_to_world(
                    level,
                    f32::from(*tile_x) * TILE_SIZE,
                    f32::from(*tile_y) * TILE_SIZE,
                    size.x,
                    size.y,
                )
                .0
            })
            .collect();
        let Some(&start) = points.first() else {
            continue;
        };
        let mut entity = commands.spawn((
            LevelObject,
            Platform,
            MovingPlatformRuntime {
                definition: *moving,
                points,
                next_index: 1,
                direction: 1,
            },
            RigidBody::Kinematic,
            Collider::rectangle(size.x, size.y),
            Transform::from_xyz(start.x, start.y, 0.9),
        ));
        if !headless {
            if let Some(image) = &sprites.reference_moving_platform_active {
                entity.insert(Sprite {
                    image: image.clone(),
                    custom_size: Some(size),
                    image_mode: SpriteImageMode::Tiled {
                        tile_x: true,
                        tile_y: false,
                        stretch_value: 1.0,
                    },
                    ..default()
                });
            } else {
                entity.insert(Sprite::from_color(Color::srgb_u8(107, 123, 168), size));
            }
        }
    }
    for gate in level.gates {
        let (center, size) = source_rect_to_world(
            level,
            f32::from(gate.tile_x) * TILE_SIZE,
            f32::from(gate.tile_y) * TILE_SIZE,
            f32::from(gate.tile_width) * TILE_SIZE,
            f32::from(gate.tile_height) * TILE_SIZE,
        );
        let mut entity = commands.spawn((
            LevelObject,
            Platform,
            GateState {
                definition: *gate,
                open: false,
            },
            Visibility::Inherited,
            RigidBody::Static,
            Collider::rectangle(size.x, size.y),
            Transform::from_xyz(center.x, center.y, 0.8),
        ));
        if !headless {
            if let Some(image) = &sprites.reference_gate {
                entity.insert(Sprite {
                    image: image.clone(),
                    custom_size: Some(size),
                    image_mode: SpriteImageMode::Tiled {
                        tile_x: true,
                        tile_y: false,
                        stretch_value: 1.0,
                    },
                    ..default()
                });
            } else {
                entity.insert(Sprite::from_color(Color::srgb_u8(79, 91, 128), size));
            }
        }
    }
}

fn spawn_platform(
    commands: &mut Commands,
    center: Vec2,
    size: Vec2,
    headless: bool,
    sprites: &GameSprites,
) -> Entity {
    let mut platform = commands.spawn((
        LevelObject,
        Platform,
        RigidBody::Static,
        Collider::rectangle(size.x, size.y),
        Transform::from_xyz(center.x, center.y, 0.0),
    ));
    if !headless {
        if let Some(image) = &sprites.platform {
            platform.insert(Sprite {
                image: image.clone(),
                custom_size: Some(size),
                image_mode: SpriteImageMode::Tiled {
                    tile_x: true,
                    tile_y: true,
                    stretch_value: 1.0,
                },
                ..default()
            });
        } else {
            platform.insert(Sprite::from_color(Color::srgb(0.28, 0.35, 0.46), size));
        }
    }
    platform.id()
}

fn move_reference_platforms(
    time: Res<Time<Fixed>>,
    progress: Res<GameProgress>,
    sprites: Res<GameSprites>,
    switches: Query<&SwitchState>,
    mut platforms: Query<(
        &mut Transform,
        &mut MovingPlatformRuntime,
        Option<&mut Sprite>,
    )>,
) {
    let level = &LEVELS[progress.level_index.min(LEVELS.len() - 1)];
    if !progress.started || progress.paused || level.reference.is_none() {
        return;
    }
    let step_scale = 60.0 * time.delta_secs();
    for (mut transform, mut platform, sprite) in &mut platforms {
        if platform.points.len() < 2 {
            continue;
        }
        let definition = platform.definition;
        let links_active = if definition.links.is_empty() {
            true
        } else if definition.any_link {
            definition
                .links
                .iter()
                .any(|id| switches.iter().any(|state| state.id == *id && state.active))
        } else {
            definition
                .links
                .iter()
                .all(|id| switches.iter().any(|state| state.id == *id && state.active))
        };
        if let Some(mut sprite) = sprite {
            let image = if links_active {
                sprites.reference_moving_platform_active.as_ref()
            } else {
                sprites.reference_moving_platform_inactive.as_ref()
            };
            if let Some(image) = image {
                sprite.image = image.clone();
            }
        }
        if !links_active {
            continue;
        }
        let target = platform.points[platform.next_index];
        let current = transform.translation.truncate();
        let delta = target - current;
        let distance = delta.length();
        let step = definition.speed * step_scale;
        if distance <= step || distance <= f32::EPSILON {
            transform.translation.x = target.x;
            transform.translation.y = target.y;
            let next = platform.next_index as isize + platform.direction;
            if next < 0 || next >= platform.points.len() as isize {
                if definition.cycles {
                    platform.direction = 1;
                    platform.next_index = 0;
                } else {
                    platform.direction = -platform.direction;
                    platform.next_index =
                        (platform.next_index as isize + platform.direction) as usize;
                }
            } else {
                platform.next_index = next as usize;
            }
        } else {
            let movement = delta * (step / distance);
            transform.translation.x += movement.x;
            transform.translation.y += movement.y;
        }
    }
}

fn constrain_player_rope(
    progress: Res<GameProgress>,
    mut players: Query<(Entity, &Player, &mut Transform, Option<&CarriedBy>)>,
) {
    let level = &LEVELS[progress.level_index.min(LEVELS.len() - 1)];
    if !progress.started
        || progress.paused
        || !level.reference.is_some_and(|reference| reference.rope)
    {
        return;
    }
    let mut chain: Vec<(u8, Entity)> = players
        .iter()
        .filter_map(|(entity, player, _, carried_by)| {
            carried_by.is_none().then_some((player.slot, entity))
        })
        .collect();
    chain.sort_unstable_by_key(|(slot, _)| *slot);
    if chain.len() < 2 {
        return;
    }
    for _ in 0..6 {
        for pair in chain.windows(2) {
            let (Ok((_, _, a, _)), Ok((_, _, b, _))) =
                (players.get(pair[0].1), players.get(pair[1].1))
            else {
                continue;
            };
            let delta = b.translation.truncate() - a.translation.truncate();
            let distance = delta.length();
            if distance <= 44.0 || distance <= f32::EPSILON {
                continue;
            }
            let correction = delta / distance * ((distance - 44.0) * 0.55 / 2.0);
            if let Ok((_, _, mut a, _)) = players.get_mut(pair[0].1) {
                a.translation.x += correction.x;
                a.translation.y += correction.y;
            }
            if let Ok((_, _, mut b, _)) = players.get_mut(pair[1].1) {
                b.translation.x -= correction.x;
                b.translation.y -= correction.y;
            }
        }
    }
}

fn level_camera_scale(level: &LevelDefinition) -> f32 {
    let Some(reference) = level.reference else {
        return 1.0;
    };
    let (width, height) = reference_size(reference);
    let fit = (976.0 / (width as f32 * TILE_SIZE))
        .min(576.0 / (height as f32 * TILE_SIZE))
        .clamp(0.6, 6.0);
    fit.recip()
}

fn player_color(slot: u8) -> Color {
    match slot {
        0 => Color::srgb(0.93, 0.29, 0.34),
        1 => Color::srgb(0.24, 0.67, 0.92),
        2 => Color::srgb(0.46, 0.78, 0.36),
        _ => Color::srgb(0.98, 0.71, 0.22),
    }
}

fn input_map(slot: u8) -> InputMap<GameAction> {
    let (left, right, jump, down, grab) = match slot {
        0 => (
            KeyCode::KeyA,
            KeyCode::KeyD,
            KeyCode::Space,
            KeyCode::KeyS,
            KeyCode::KeyE,
        ),
        1 => (
            KeyCode::KeyJ,
            KeyCode::KeyL,
            KeyCode::KeyI,
            KeyCode::KeyK,
            KeyCode::KeyU,
        ),
        2 => (
            KeyCode::KeyZ,
            KeyCode::KeyC,
            KeyCode::KeyX,
            KeyCode::KeyV,
            KeyCode::KeyB,
        ),
        _ => (
            KeyCode::Numpad4,
            KeyCode::Numpad6,
            KeyCode::Numpad8,
            KeyCode::Numpad5,
            KeyCode::Numpad7,
        ),
    };
    let mut input = InputMap::default()
        .with(GameAction::MoveLeft, left)
        .with(GameAction::MoveRight, right)
        .with(GameAction::Jump, jump)
        .with(GameAction::Down, down)
        .with(GameAction::Grab, grab);
    if slot == 0 {
        input = input
            .with(GameAction::MoveLeft, KeyCode::ArrowLeft)
            .with(GameAction::MoveRight, KeyCode::ArrowRight)
            .with(GameAction::Jump, KeyCode::ArrowUp)
            .with(GameAction::Grab, KeyCode::ShiftLeft)
            .with(GameAction::Grab, KeyCode::ShiftRight)
            .with(GameAction::Grab, KeyCode::KeyF);
    } else if slot == 1 {
        input = input
            .with(GameAction::Grab, KeyCode::KeyH)
            .with(GameAction::Grab, KeyCode::KeyO);
    }
    input
}

fn refresh_grounded(
    mut players: Query<(Entity, &mut Grounded)>,
    collisions: Collisions,
    gravity: Option<Res<Gravity>>,
) {
    let gravity = gravity
        .as_deref()
        .map_or(NORMAL_GRAVITY, |gravity| gravity.0);
    let support_normal = support_normal_for_gravity(gravity);
    for (entity, mut grounded) in &mut players {
        grounded.0 = collisions
            .collisions_with(entity)
            .filter(|pair| pair.generates_constraints())
            .flat_map(|pair| {
                pair.manifolds.iter().map(|manifold| {
                    if pair.collider1 == entity {
                        -manifold.normal
                    } else {
                        manifold.normal
                    }
                })
            })
            .any(|normal| normal.dot(support_normal) >= 0.55);
    }
}

fn support_normal_for_gravity(gravity: Vec2) -> Vec2 {
    if gravity.is_finite() && gravity.length_squared() > f32::EPSILON {
        -gravity.normalize()
    } else {
        Vec2::Y
    }
}

fn apply_player_input(
    config: Res<GameConfig>,
    progress: Res<GameProgress>,
    mut bci: ResMut<BciControlState>,
    mut bridge: ResMut<InterfaceBridge>,
    mut players: Query<(
        &Player,
        &ActionState<GameAction>,
        &mut PlayerInputState,
        Option<&CarriedBy>,
    )>,
) {
    if progress.paused {
        bci.neutral();
        if config.input_mode == InputMode::Bci
            && bridge.status() != "Game paused; BCI controls are neutral."
        {
            bridge.game_paused();
        }
    }
    let bci_controls = bci.controls(Instant::now());
    let blink_gravity_level = LEVELS[progress.level_index.min(LEVELS.len() - 1)].blink_gravity;
    for (player, actions, mut input, carried_by) in &mut players {
        if carried_by.is_some() || !progress.started || progress.paused || progress.won {
            input.direction = 0;
            input.jump_pressed = false;
            input.jump_held = false;
            input.drop_through = false;
            input.interact_pressed = false;
            continue;
        }

        let (direction, jump_pressed, jump_held, drop_through, interact_pressed) =
            match player.control {
                PlayerControl::Keyboard => (
                    horizontal_direction(
                        actions.pressed(&GameAction::MoveLeft),
                        actions.pressed(&GameAction::MoveRight),
                    ),
                    actions.just_pressed(&GameAction::Jump),
                    actions.pressed(&GameAction::Jump),
                    actions.pressed(&GameAction::Down),
                    actions.just_pressed(&GameAction::Grab),
                ),
                PlayerControl::Bci if blink_gravity_level => {
                    (bci_controls.0, false, false, false, false)
                }
                PlayerControl::Bci => {
                    let jump_held = bci_controls.1;
                    (
                        bci_controls.0,
                        jump_held && !input.jump_held,
                        jump_held,
                        false,
                        false,
                    )
                }
            };
        input.direction = direction;
        input.jump_pressed = jump_pressed;
        input.jump_held = jump_held;
        input.drop_through = drop_through;
        input.interact_pressed = interact_pressed;
    }
}

#[allow(clippy::too_many_arguments, clippy::type_complexity)]
fn update_reference_mechanics(
    progress: Res<GameProgress>,
    sprites: Res<GameSprites>,
    mut commands: Commands,
    mut players: Query<
        (
            Entity,
            &Transform,
            &mut PlayerInputState,
            Option<&mut CarryState>,
        ),
        With<Player>,
    >,
    mut keys: Query<
        (
            Entity,
            &mut KeyItem,
            &mut Transform,
            &mut Visibility,
            &mut FloatingKey,
        ),
        Without<Player>,
    >,
    crates: Query<&Transform, (With<ReferenceCrate>, Without<KeyItem>)>,
    mut switches: Query<
        (
            &Transform,
            &mut SwitchState,
            Option<&PressurePlate>,
            Option<&Lever>,
            Option<&mut Sprite>,
        ),
        Without<KeyItem>,
    >,
    mut gates: Query<(Entity, &mut GateState, &mut Visibility), Without<KeyItem>>,
    one_way_platforms: Query<Entity, With<OneWayPlatform>>,
) {
    let level = &LEVELS[progress.level_index.min(LEVELS.len() - 1)];
    if !progress.started || progress.paused || level.reference.is_none() {
        return;
    }

    let mut player_positions = Vec::new();
    let mut interact_positions = Vec::new();
    let mut any_drop_through = false;
    for (entity, transform, mut input, mut carry) in &mut players {
        let position = transform.translation.truncate();
        if input.interact_pressed
            && let Some(carry) = carry.as_deref_mut()
            && carry.carrying.is_none()
        {
            if carry.has_key {
                if let Some((
                    key_entity,
                    mut key,
                    mut key_transform,
                    mut visibility,
                    mut floating,
                )) = keys.iter_mut().find(|(_, key, ..)| {
                    key.reference && key.held_by == Some(entity) && !key.delivered
                }) {
                    key.held_by = None;
                    let facing = f32::from(carry.facing);
                    let drop_position = position + Vec2::new(facing * 8.0, 2.0);
                    key_transform.translation.x = drop_position.x;
                    key_transform.translation.y = drop_position.y;
                    key_transform.translation.z = 1.0;
                    floating.base_y = drop_position.y;
                    *visibility = Visibility::Inherited;
                    commands
                        .entity(key_entity)
                        .insert(RigidBody::Dynamic)
                        .remove::<Sensor>()
                        .remove::<ColliderDisabled>()
                        .insert(LinearVelocity(Vec2::new(facing * 90.0, 120.0)));
                }
                carry.has_key = false;
                input.interact_pressed = false;
            } else if let Some((key_entity, mut key, _, _, _)) =
                keys.iter_mut().find(|(_, key, key_transform, ..)| {
                    key.reference
                        && !key.delivered
                        && key.held_by.is_none()
                        && rectangles_overlap(
                            position,
                            Vec2::new(PLAYER_SIZE.x + 20.0, PLAYER_SIZE.y + 20.0),
                            key_transform.translation.truncate(),
                            Vec2::new(10.0, 12.0),
                        )
                })
            {
                key.held_by = Some(entity);
                carry.has_key = true;
                input.interact_pressed = false;
                commands
                    .entity(key_entity)
                    .insert((RigidBody::Kinematic, Sensor, LinearVelocity(Vec2::ZERO)))
                    .remove::<ColliderDisabled>();
            }
        }
        player_positions.push(position);
        if input.interact_pressed {
            interact_positions.push((
                entity,
                position,
                carry.as_deref().and_then(|carry| carry.carrying),
            ));
        }
        any_drop_through |= input.drop_through;
    }
    let crate_positions: Vec<Vec2> = crates
        .iter()
        .map(|transform| transform.translation.truncate())
        .collect();

    let mut consumed_interactions = Vec::new();
    for (transform, mut state, pressure_plate, lever, sprite) in &mut switches {
        let position = transform.translation.truncate();
        if let Some(plate) = pressure_plate {
            let player_weight = player_positions
                .iter()
                .filter(|player| rectangles_overlap(**player, PLAYER_SIZE, position, plate.size))
                .count();
            let crate_weight = crate_positions
                .iter()
                .filter(|crate_position| {
                    rectangles_overlap(
                        **crate_position,
                        Vec2::splat(TILE_SIZE),
                        position,
                        plate.size,
                    )
                })
                .count();
            state.active = player_weight + crate_weight >= usize::from(plate.required_weight);
        } else if let Some(lever) = lever {
            let toggled_by: Vec<Entity> = interact_positions
                .iter()
                .filter_map(|(entity, player, carrying)| {
                    (carrying.is_none()
                        && rectangles_overlap(*player, PLAYER_SIZE, position, lever.size))
                    .then_some(*entity)
                })
                .collect();
            if !toggled_by.is_empty() {
                state.active = !state.active;
                consumed_interactions.extend(toggled_by);
            }
        }
        if let Some(mut sprite) = sprite {
            let image = if let Some(plate) = pressure_plate {
                sprites.reference_buttons.get(&(
                    plate.tile_width,
                    plate.required_weight,
                    state.active,
                ))
            } else if lever.is_some() {
                if state.active {
                    sprites.reference_lever_on.as_ref()
                } else {
                    sprites.reference_lever_off.as_ref()
                }
            } else {
                None
            };
            if let Some(image) = image {
                sprite.image = image.clone();
            }
            if let Some(plate) = pressure_plate {
                sprite.custom_size = Some(Vec2::new(plate.size.x, 10.0));
            }
        }
    }
    for (entity, _, mut input, _) in &mut players {
        if consumed_interactions.contains(&entity) {
            input.interact_pressed = false;
        }
    }

    for (entity, mut gate, mut visibility) in &mut gates {
        let links = gate.definition.links;
        let linked = if links.is_empty() {
            false
        } else if gate.definition.any_link {
            links.iter().any(|id| {
                switches
                    .iter()
                    .any(|(_, state, _, _, _)| state.id == *id && state.active)
            })
        } else {
            links.iter().all(|id| {
                switches
                    .iter()
                    .any(|(_, state, _, _, _)| state.id == *id && state.active)
            })
        };
        let open = if gate.definition.inverted {
            !linked
        } else {
            linked
        };
        if open != gate.open {
            gate.open = open;
            if open {
                commands.entity(entity).insert(ColliderDisabled);
                *visibility = Visibility::Hidden;
            } else {
                commands.entity(entity).remove::<ColliderDisabled>();
                *visibility = Visibility::Inherited;
            }
        }
    }

    for entity in &one_way_platforms {
        if any_drop_through {
            commands.entity(entity).insert(ColliderDisabled);
        } else {
            commands.entity(entity).remove::<ColliderDisabled>();
        }
    }
}

#[allow(clippy::type_complexity)]
fn update_reference_carry(
    progress: Res<GameProgress>,
    mut commands: Commands,
    mut players: Query<
        (
            Entity,
            &Transform,
            &mut PlayerInputState,
            &mut CarryState,
            Option<&CarriedBy>,
            &LinearVelocity,
        ),
        With<Player>,
    >,
) {
    let level = &LEVELS[progress.level_index.min(LEVELS.len() - 1)];
    if !progress.started || progress.paused || level.reference.is_none() {
        return;
    }

    let snapshots: Vec<_> = players
        .iter()
        .map(|(entity, transform, _, carry, carried_by, velocity)| {
            (
                entity,
                transform.translation.truncate(),
                velocity.0,
                carry.carrying,
                carried_by.map(|carried_by| carried_by.0),
            )
        })
        .collect();
    let mut released_targets = Vec::new();
    for (entity, transform, mut input, mut carry, carried_by, velocity) in &mut players {
        if carried_by.is_some() {
            input.interact_pressed = false;
            continue;
        }
        if input.direction != 0 {
            carry.facing = input.direction.signum();
        }
        if !input.interact_pressed {
            continue;
        }
        input.interact_pressed = false;
        if let Some(target) = carry.carrying.take() {
            let facing = f32::from(carry.facing);
            commands
                .entity(target)
                .remove::<CarriedBy>()
                .insert(Transform::from_xyz(
                    transform.translation.x + facing * (PLAYER_SIZE.x * 0.6),
                    transform.translation.y + PLAYER_SIZE.y,
                    2.0,
                ))
                .insert(LinearVelocity(Vec2::new(
                    240.0 * facing + velocity.0.x * 0.5,
                    360.0,
                )));
            released_targets.push(target);
            continue;
        }
        let candidate = snapshots
            .iter()
            .filter(|(other, position, _, carrying, carried_by)| {
                *other != entity
                    && carrying.is_none()
                    && carried_by.is_none()
                    && rectangles_overlap(
                        transform.translation.truncate(),
                        Vec2::new(PLAYER_SIZE.x + 18.0, PLAYER_SIZE.y + 8.0),
                        *position,
                        PLAYER_SIZE,
                    )
            })
            .min_by(|a, b| {
                transform
                    .translation
                    .truncate()
                    .distance_squared(a.1)
                    .total_cmp(&transform.translation.truncate().distance_squared(b.1))
            })
            .map(|candidate| candidate.0);
        if let Some(target) = candidate {
            carry.carrying = Some(target);
            commands
                .entity(target)
                .insert(CarriedBy(entity))
                .insert(LinearVelocity(Vec2::ZERO))
                .insert(Transform::from_xyz(
                    transform.translation.x,
                    transform.translation.y + PLAYER_SIZE.y,
                    2.0,
                ));
        }
    }

    for (entity, _, _, _, carried_by) in &snapshots {
        let Some(carrier) = carried_by else {
            continue;
        };
        if released_targets.contains(entity) {
            continue;
        }
        if let Some((_, carrier_position, carrier_velocity, _, _)) = snapshots
            .iter()
            .find(|(candidate, ..)| candidate == carrier)
        {
            commands.entity(*entity).insert(Transform::from_xyz(
                carrier_position.x,
                carrier_position.y + PLAYER_SIZE.y,
                2.0,
            ));
            commands
                .entity(*entity)
                .insert(LinearVelocity(*carrier_velocity));
        } else {
            commands.entity(*entity).remove::<CarriedBy>();
            commands.entity(*entity).insert(LinearVelocity(Vec2::ZERO));
        }
    }
}

fn update_rope_visuals(
    progress: Res<GameProgress>,
    players: Query<(&Player, &Transform, Option<&CarriedBy>)>,
    mut segments: Query<
        (&RopeSegment, &mut Transform, &mut Sprite, &mut Visibility),
        Without<Player>,
    >,
) {
    let rope_enabled = progress.started
        && LEVELS[progress.level_index.min(LEVELS.len() - 1)]
            .reference
            .is_some_and(|reference| reference.rope);
    let mut chain: Vec<(u8, Vec2)> = players
        .iter()
        .filter_map(|(player, transform, carried_by)| {
            carried_by
                .is_none()
                .then_some((player.slot, transform.translation.truncate()))
        })
        .collect();
    chain.sort_unstable_by_key(|(slot, _)| *slot);

    for (segment, mut transform, mut sprite, mut visibility) in &mut segments {
        let gap = usize::from(segment.gap);
        if !rope_enabled || gap + 1 >= chain.len() {
            *visibility = Visibility::Hidden;
            continue;
        }
        let start = chain[gap].1;
        let end = chain[gap + 1].1;
        let t0 = f32::from(segment.segment) / f32::from(ROPE_SEGMENTS_PER_LINK);
        let t1 = f32::from(segment.segment + 1) / f32::from(ROPE_SEGMENTS_PER_LINK);
        let from = source_rope_point(start, end, t0);
        let to = source_rope_point(start, end, t1);
        let delta = to - from;
        transform.translation = ((from + to) * 0.5).extend(1.5);
        transform.rotation = Quat::from_rotation_z(delta.y.atan2(delta.x));
        sprite.custom_size = Some(Vec2::new(delta.length().max(1.0), 1.6));
        *visibility = Visibility::Inherited;
    }
}

fn source_rope_point(start: Vec2, end: Vec2, amount: f32) -> Vec2 {
    let control = (start + end) * 0.5 + Vec2::new(0.0, -5.0);
    let inverse = 1.0 - amount;
    start * inverse * inverse + control * (2.0 * inverse * amount) + end * amount * amount
}

fn animate_key(
    time: Res<Time>,
    players: Query<&Transform, With<Player>>,
    mut keys: Query<(&KeyItem, &FloatingKey, &mut Transform), Without<Player>>,
) {
    for (key, animation, mut transform) in &mut keys {
        if key.delivered {
            continue;
        }
        if key.reference {
            if let Some(owner) = key.held_by.and_then(|owner| players.get(owner).ok()) {
                transform.translation =
                    owner.translation + Vec3::new(0.0, PLAYER_SIZE.y * 0.75, 0.25);
            } else {
                transform.translation.y = animation.base_y;
            }
            transform.rotation = Quat::IDENTITY;
            continue;
        }
        let wave = time.elapsed_secs() * 2.4 + animation.phase;
        transform.translation.y = animation.base_y + wave.sin() * 4.0;
        transform.rotation = Quat::from_rotation_z(wave.cos() * 0.045);
    }
}

#[allow(clippy::type_complexity)]
fn update_player_visuals(
    progress: Res<GameProgress>,
    sprites: Res<GameSprites>,
    mut players: Query<
        (
            &Player,
            &Grounded,
            &PlayerInputState,
            &LinearVelocity,
            &mut Facing,
            &mut Sprite,
            Option<&CarriedBy>,
        ),
        With<Player>,
    >,
) {
    let is_reference = LEVELS[progress.level_index.min(LEVELS.len() - 1)]
        .reference
        .is_some();
    for (player, grounded, input, velocity, mut facing, mut sprite, carried_by) in &mut players {
        if input.direction != 0 {
            facing.0 = input.direction.signum();
        }
        if is_reference {
            let blink = !grounded.0 && carried_by.is_none() && velocity.0.y > 120.0;
            let image = match (facing.0 < 0, blink) {
                (false, false) => sprites.reference_players.get(player.slot as usize),
                (true, false) => sprites.reference_players_left.get(player.slot as usize),
                (false, true) => sprites.reference_players_blink.get(player.slot as usize),
                (true, true) => sprites
                    .reference_players_blink_left
                    .get(player.slot as usize),
            };
            if let Some(image) = image {
                sprite.image = image.clone();
            }
            sprite.flip_x = false;
        } else if input.direction != 0 {
            sprite.flip_x = input.direction < 0;
        }

        let speed_x = (velocity.0.x.abs() / 60.0).min(4.0);
        let speed_y = (velocity.0.y.abs() / 60.0 / 6.0).min(1.0);
        let (scale_x, scale_y) = if grounded.0 || carried_by.is_some() {
            (
                1.0 + (speed_x * 0.03).min(0.12),
                1.0 - (speed_x * 0.02).min(0.12),
            )
        } else {
            (1.0 - speed_y * 0.16, 1.0 + speed_y * 0.2)
        };
        sprite.custom_size = Some(Vec2::new(PLAYER_SIZE.x * scale_x, PLAYER_SIZE.y * scale_y));
    }
}

fn apply_player_motor(
    time: Res<Time<Fixed>>,
    progress: Res<GameProgress>,
    gravity: Option<Res<Gravity>>,
    mut players: Query<(
        &mut LinearVelocity,
        &mut Grounded,
        &mut PlayerMotorState,
        &mut PlayerInputState,
        Option<&CarriedBy>,
    )>,
) {
    let active = progress.started && !progress.paused && !progress.won;
    let gravity = gravity
        .as_deref()
        .map_or(NORMAL_GRAVITY, |gravity| gravity.0);
    for (mut velocity, mut grounded, mut motor, mut input, carried_by) in &mut players {
        if carried_by.is_some() {
            velocity.0 = Vec2::ZERO;
            grounded.0 = false;
            input.jump_pressed = false;
            input.jump_held = false;
            continue;
        }
        let jumped = advance_platformer_motor_with_gravity(
            &mut velocity.0,
            &mut motor.0,
            PlatformerInput {
                grounded: grounded.0,
                direction: if active { input.direction } else { 0 },
                jump_pressed: active && input.jump_pressed,
                jump_held: active && input.jump_held,
                gravity,
            },
            time.delta_secs(),
        );
        if jumped {
            grounded.0 = false;
        }
        input.jump_pressed = false;
    }
}

fn respawn_fallen_players(
    progress: Res<GameProgress>,
    mut players: Query<(
        &Player,
        &mut Transform,
        &mut LinearVelocity,
        &mut Grounded,
        &mut PlayerMotorState,
        &mut PlayerInputState,
    )>,
    hazards: Query<(&Transform, &Hazard), Without<Player>>,
) {
    if !progress.started || progress.paused {
        return;
    }
    let level = &LEVELS[progress.level_index.min(LEVELS.len() - 1)];
    for (player, mut transform, mut velocity, mut grounded, mut motor, mut input) in &mut players {
        let below_level = level.reference.map_or_else(
            || transform.translation.y.abs() > 430.0,
            |reference| {
                let (_, height) = reference_size(reference);
                let extent = height as f32 * TILE_SIZE / 2.0 + 32.0;
                transform.translation.y.abs() > extent
            },
        );
        let hazard_collision = hazards.iter().any(|(hazard_transform, hazard)| {
            rectangles_overlap(
                transform.translation.truncate(),
                PLAYER_SIZE,
                hazard_transform.translation.truncate(),
                hazard.size,
            )
        });
        if below_level || hazard_collision {
            transform.translation.x = player.spawn.x;
            transform.translation.y = player.spawn.y;
            velocity.0 = Vec2::ZERO;
            grounded.0 = false;
            motor.0 = JumpAssistState::default();
            input.direction = 0;
            input.jump_pressed = false;
            input.jump_held = false;
            input.drop_through = false;
            input.interact_pressed = false;
        }
    }
}

// Keep the restart's ECS resources and disjoint entity queries explicit.
#[allow(clippy::too_many_arguments, clippy::type_complexity)]
fn restart_game(
    keyboard: Res<ButtonInput<KeyCode>>,
    config: Res<GameConfig>,
    mut progress: ResMut<GameProgress>,
    mut virtual_time: ResMut<Time<Virtual>>,
    mut bci: ResMut<BciControlState>,
    mut bridge: ResMut<InterfaceBridge>,
    mut commands: Commands,
    mut switches: Query<&mut SwitchState>,
    mut gates: Query<(Entity, &mut GateState, &mut Visibility), Without<KeyItem>>,
    mut players: Query<(
        Entity,
        &Player,
        &mut Transform,
        &mut LinearVelocity,
        &mut Grounded,
        &mut PlayerMotorState,
        &mut PlayerInputState,
        Option<&mut CarryState>,
        Option<&CarriedBy>,
    )>,
    mut key_items: Query<
        (
            Entity,
            &mut KeyItem,
            &mut Transform,
            &mut Visibility,
            &mut FloatingKey,
        ),
        Without<Player>,
    >,
    mut door_sprites: Query<&mut Sprite, With<GoalDoor>>,
) {
    if !progress.started || !keyboard.just_pressed(KeyCode::KeyR) {
        return;
    }
    progress.gravity_epoch = progress.gravity_epoch.wrapping_add(1);
    progress.paused = false;
    virtual_time.unpause();
    bci.neutral();
    if config.input_mode == InputMode::Bci {
        bridge.game_restarted();
    }
    progress.key_collected = false;
    progress.won = false;
    for (
        entity,
        player,
        mut transform,
        mut velocity,
        mut grounded,
        mut motor,
        mut input,
        carry,
        carried_by,
    ) in &mut players
    {
        if let Some(mut carry) = carry {
            carry.carrying = None;
            carry.has_key = false;
        }
        if carried_by.is_some() {
            commands.entity(entity).remove::<CarriedBy>();
        }
        transform.translation.x = player.spawn.x;
        transform.translation.y = player.spawn.y;
        velocity.0 = Vec2::ZERO;
        grounded.0 = false;
        motor.0 = JumpAssistState::default();
        input.direction = 0;
        input.jump_pressed = false;
        input.jump_held = false;
        input.drop_through = false;
        input.interact_pressed = false;
    }
    for mut state in &mut switches {
        state.active = state.initial_active;
    }
    for (entity, mut gate, mut visibility) in &mut gates {
        gate.open = false;
        commands.entity(entity).remove::<ColliderDisabled>();
        *visibility = Visibility::Inherited;
    }
    for (entity, mut key, mut transform, mut visibility, mut animation) in &mut key_items {
        key.held_by = None;
        key.delivered = false;
        transform.translation = key.spawn_position.extend(1.0);
        animation.base_y = key.spawn_position.y;
        *visibility = Visibility::Inherited;
        if key.reference {
            commands
                .entity(entity)
                .insert((RigidBody::Dynamic, LinearVelocity::default()))
                .remove::<Sensor>()
                .remove::<ColliderDisabled>();
        }
    }
    for mut sprite in &mut door_sprites {
        sprite.color = Color::srgb(0.75, 0.24, 0.34);
    }
}

fn collect_key(
    mut commands: Commands,
    mut progress: ResMut<GameProgress>,
    mut players: Query<(Entity, &Transform, Option<&mut CarryState>), With<Player>>,
    mut key_items: Query<(Entity, &mut KeyItem, &Transform, &mut Visibility), Without<Player>>,
    goals: Query<(&Transform, &GoalDoor)>,
) {
    if !progress.started || progress.paused || progress.key_collected || progress.won {
        return;
    }
    if LEVELS[progress.level_index.min(LEVELS.len() - 1)]
        .reference
        .is_some()
    {
        let Some((goal_transform, goal_door)) = goals.iter().next() else {
            return;
        };
        let goal_position = goal_transform.translation.truncate();
        for (key_entity, mut key, key_transform, mut visibility) in &mut key_items {
            if !key.reference
                || key.delivered
                || !rectangles_overlap(
                    key_transform.translation.truncate(),
                    Vec2::new(10.0, 12.0),
                    goal_position,
                    goal_door.size,
                )
            {
                continue;
            }
            key.delivered = true;
            commands.entity(key_entity).insert(ColliderDisabled);
            if let Some(owner) = key.held_by.take()
                && let Ok((_, _, Some(mut carry))) = players.get_mut(owner)
            {
                carry.has_key = false;
            }
            progress.key_collected = true;
            *visibility = Visibility::Hidden;
            return;
        }
        return;
    }

    let player_positions: Vec<Vec2> = players
        .iter()
        .map(|(_, player, _)| player.translation.truncate())
        .collect();
    for (_, mut key, key_transform, mut visibility) in &mut key_items {
        if key.reference
            || key.delivered
            || !player_positions
                .iter()
                .any(|player| can_pick_up_key(*player, key_transform.translation.truncate()))
        {
            continue;
        }
        key.delivered = true;
        progress.key_collected = true;
        *visibility = Visibility::Hidden;
        return;
    }
}

fn check_goal(
    mut progress: ResMut<GameProgress>,
    sprites: Res<GameSprites>,
    players: Query<&Transform, With<Player>>,
    goals: Query<(&Transform, &GoalDoor)>,
    switches: Query<&SwitchState>,
    mut door_sprites: Query<&mut Sprite, With<GoalDoor>>,
) {
    if !progress.started || progress.paused {
        return;
    }
    let Some((goal_transform, goal_door)) = goals.iter().next() else {
        return;
    };
    let goal = goal_transform.translation.truncate();
    let level = &LEVELS[progress.level_index.min(LEVELS.len() - 1)];
    let key_required = level
        .reference
        .is_none_or(|reference| reference_key_position(reference).is_some());
    let key_ready = !key_required || progress.key_collected;
    let links_ready = goal_door
        .links
        .iter()
        .all(|id| switches.iter().any(|state| state.id == *id && state.active));
    for mut sprite in &mut door_sprites {
        if level.reference.is_some() {
            let image = if key_ready && links_ready {
                sprites.reference_door_open.as_ref()
            } else {
                sprites.reference_door_locked.as_ref()
            };
            if let Some(image) = image {
                sprite.image = image.clone();
                sprite.color = Color::WHITE;
            }
        } else {
            sprite.color = if key_ready && links_ready {
                Color::srgb(0.22, 0.77, 0.43)
            } else {
                Color::srgb(0.75, 0.24, 0.34)
            };
        }
    }
    if progress.won {
        return;
    }
    let positions: Vec<Vec2> = players
        .iter()
        .map(|transform| transform.translation.truncate())
        .collect();
    if key_ready
        && links_ready
        && !positions.is_empty()
        && positions
            .iter()
            .all(|position| rectangles_overlap(*position, PLAYER_SIZE, goal, goal_door.size))
    {
        progress.won = true;
    }
}

#[allow(clippy::too_many_arguments, clippy::type_complexity)]
fn advance_level(
    keyboard: Res<ButtonInput<KeyCode>>,
    config: Res<GameConfig>,
    sprites: Res<GameSprites>,
    mut commands: Commands,
    mut progress: ResMut<GameProgress>,
    level_objects: Query<Entity, With<LevelObject>>,
    mut cameras: Query<&mut Projection, With<Camera2d>>,
    mut players: Query<(
        Entity,
        &mut Player,
        &mut Transform,
        &mut LinearVelocity,
        &mut Grounded,
        &mut PlayerMotorState,
        &mut PlayerInputState,
        Option<&mut Sprite>,
        Option<&mut CarryState>,
        Option<&CarriedBy>,
    )>,
) {
    if !progress.started
        || progress.paused
        || !progress.won
        || !keyboard.just_pressed(KeyCode::KeyN)
    {
        return;
    }
    let next_index = (progress.level_index + 1) % LEVELS.len();
    let level = &LEVELS[next_index];
    for entity in &level_objects {
        commands.entity(entity).despawn();
    }
    for mut projection in &mut cameras {
        if let Projection::Orthographic(projection) = &mut *projection {
            projection.scale = level_camera_scale(level);
        }
    }
    for (
        entity,
        mut player,
        mut transform,
        mut velocity,
        mut grounded,
        mut motor,
        mut input,
        sprite,
        carry,
        carried_by,
    ) in &mut players
    {
        if let Some(mut sprite) = sprite {
            let player_image = if level.reference.is_some() {
                sprites.reference_players.get(player.slot as usize)
            } else {
                sprites.players.get(player.slot as usize)
            };
            if let Some(image) = player_image {
                sprite.image = image.clone();
                sprite.custom_size = Some(PLAYER_SIZE);
            }
        }
        if let Some(mut carry) = carry {
            carry.carrying = None;
            carry.has_key = false;
        }
        if carried_by.is_some() {
            commands.entity(entity).remove::<CarriedBy>();
        }
        let spawn = player_spawn(level, player.slot);
        player.spawn = spawn;
        transform.translation = Vec3::new(spawn.x, spawn.y, 2.0);
        velocity.0 = Vec2::ZERO;
        grounded.0 = false;
        motor.0 = JumpAssistState::default();
        input.direction = 0;
        input.jump_pressed = false;
        input.jump_held = false;
        input.drop_through = false;
        input.interact_pressed = false;
    }
    progress.level_index = next_index;
    progress.gravity_epoch = progress.gravity_epoch.wrapping_add(1);
    progress.key_collected = false;
    progress.won = false;
    spawn_level(&mut commands, level, config.headless, &sprites);
}

fn apply_blink_gravity(
    config: Res<GameConfig>,
    bridge: Res<InterfaceBridge>,
    bci: Res<BciControlState>,
    progress: Res<GameProgress>,
    gravity: Option<ResMut<Gravity>>,
    mut last_pulse_count: Local<u64>,
    mut last_gravity_epoch: Local<u64>,
) {
    let Some(mut gravity) = gravity else {
        return;
    };
    let pulse_count = bci.blink_pulse_count();
    if *last_gravity_epoch != progress.gravity_epoch {
        gravity.0 = NORMAL_GRAVITY;
        *last_gravity_epoch = progress.gravity_epoch;
        *last_pulse_count = pulse_count;
        return;
    }

    let level = &LEVELS[progress.level_index.min(LEVELS.len() - 1)];
    if !progress.started
        || !level.blink_gravity
        || config.input_mode != InputMode::Bci
        || !bridge.is_connected()
    {
        gravity.0 = NORMAL_GRAVITY;
        *last_pulse_count = pulse_count;
        return;
    }
    if progress.paused || progress.won {
        *last_pulse_count = pulse_count;
        return;
    }

    let new_pulses = pulse_count.saturating_sub(*last_pulse_count);
    if new_pulses % 2 == 1 {
        gravity.0 = -gravity.0;
    }
    *last_pulse_count = pulse_count;
}

fn update_hud(
    config: Res<GameConfig>,
    bridge: Res<InterfaceBridge>,
    progress: Res<GameProgress>,
    gravity: Option<Res<Gravity>>,
    mut panels: Query<&mut Node, With<HudPanel>>,
    mut hud: Query<&mut Text, With<HudText>>,
    mut previous_text: Local<String>,
) {
    if config.headless {
        return;
    }
    for mut panel in &mut panels {
        panel.display = if progress.started {
            Display::Flex
        } else {
            Display::None
        };
    }
    if !progress.started {
        return;
    }
    let level = &LEVELS[progress.level_index.min(LEVELS.len() - 1)];
    let objective = if progress.paused {
        "PAUSED · Esc resumes or R restarts this level."
    } else if progress.won && progress.level_index + 1 == LEVELS.len() {
        "ALL LEVELS CLEAR · Press N to play again or R to replay."
    } else if progress.won {
        "LEVEL CLEAR · Press N for the next level or R to replay."
    } else if progress.key_collected {
        "Key found · regroup every player at the green exit."
    } else if level
        .reference
        .is_some_and(|reference| reference_key_position(reference).is_none())
    {
        "Complete the stage puzzle, then bring every player to the exit."
    } else {
        "Find the key, then bring every player to the exit."
    };
    let gravity_info = if level.blink_gravity {
        if config.input_mode == InputMode::Bci && bridge.is_connected() {
            let direction = gravity
                .as_deref()
                .map_or(NORMAL_GRAVITY, |gravity| gravity.0)
                .y;
            if direction > 0.0 {
                "GRAVITY UP · Each accepted BCI blink/jump pulse flips it."
            } else {
                "GRAVITY DOWN · Each accepted BCI blink/jump pulse flips it."
            }
        } else {
            "GRAVITY LOCKED · Select BCI mode and connect the interface."
        }
    } else {
        ""
    };
    let (mode, input_status) = if config.input_mode == InputMode::Bci {
        ("BCI task actions", bridge.status())
    } else {
        (
            "Local keyboard co-op",
            "Keyboard only · not connected to EEG.",
        )
    };
    let text = format!(
        "LEVEL {}/{} · {}\n{}\n{}\n{} players · {mode}\n{}\n{}\nP1 A/D + Space · P2 ←/→ + Right Shift\nP3 J/L + I · P4 numpad 4/6 + 8\nEsc pause · R restart · N next level",
        progress.level_index + 1,
        LEVELS.len(),
        level.name,
        level.hint,
        gravity_info,
        config.player_count,
        objective,
        input_status
    );
    if text == *previous_text {
        return;
    }
    for mut component in &mut hud {
        component.0 = text.clone();
    }
    *previous_text = text;
}

pub fn run_headless_smoke_test() -> Result<(), String> {
    let config = GameConfig::headless(2);
    let mut app = App::new();
    app.add_plugins((
        MinimalPlugins,
        InputPlugin,
        TransformPlugin,
        PhysicsPlugins::default().with_length_unit(50.0),
    ))
    .insert_resource(Gravity(NORMAL_GRAVITY))
    .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs_f64(
        1.0 / 60.0,
    )))
    .add_plugins(PicoParkPlugin::new(config, InterfaceBridge::start(false)));
    app.finish();
    app.cleanup();

    for _ in 0..120 {
        app.update();
    }
    let world = app.world_mut();
    let mut player_query = world.query_filtered::<Entity, With<Player>>();
    let players = player_query.iter(world).count();
    let mut platform_query = world.query_filtered::<Entity, With<Platform>>();
    let platforms = platform_query.iter(world).count();
    let mut key_query = world.query_filtered::<Entity, With<KeyItem>>();
    let keys = key_query.iter(world).count();
    let mut door_query = world.query_filtered::<Entity, With<GoalDoor>>();
    let doors = door_query.iter(world).count();
    let mut grounded_query = world.query_filtered::<&Grounded, With<Player>>();
    let grounded = grounded_query.iter(world).filter(|state| state.0).count();

    if players != 2 || platforms == 0 || keys != 0 || doors != 1 || grounded != 2 {
        return Err(format!(
            "headless gameplay smoke mismatch: players={players}, platforms={platforms}, keys={keys}, doors={doors}, grounded={grounded}"
        ));
    }
    Ok(())
}

pub fn run_game(player_count: u8, bridge: InterfaceBridge) {
    let config = GameConfig::new(player_count);
    App::new()
        .add_plugins(
            DefaultPlugins
                .set(ImagePlugin::default_nearest())
                .set(WindowPlugin {
                    primary_window: Some(Window {
                        title: "Mind-Games Co-op Park".into(),
                        resolution: (1000, 600).into(),
                        ..default()
                    }),
                    ..default()
                }),
        )
        .add_plugins(PhysicsPlugins::default().with_length_unit(50.0))
        .insert_resource(Gravity(NORMAL_GRAVITY))
        .insert_resource(ClearColor(Color::srgb(0.035, 0.065, 0.12)))
        .add_plugins(PicoParkPlugin::new(config, bridge))
        .run();
}

#[cfg(test)]
mod tests {
    use super::*;

    fn app_with_mode_selection() -> App {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins)
            .insert_resource(GameConfig::new(2))
            .insert_resource(InterfaceBridge::start(false))
            .init_resource::<GameProgress>()
            .init_resource::<ModeSelection>()
            .add_observer(on_mode_button_activate)
            .add_systems(Update, apply_mode_selection);
        app.world_mut().resource_mut::<Time<Virtual>>().pause();
        app
    }

    fn app_with_blink_gravity(mode: InputMode, connected: bool) -> App {
        let mut config = GameConfig::new(1);
        config.input_mode = mode;
        let mut bridge = InterfaceBridge::start(false);
        bridge.set_connected(connected);
        let mut app = App::new();
        app.add_plugins(MinimalPlugins)
            .insert_resource(config)
            .insert_resource(bridge)
            .insert_resource(GameProgress {
                started: true,
                level_index: LEVELS.len() - 1,
                ..default()
            })
            .init_resource::<BciControlState>()
            .insert_resource(Gravity(NORMAL_GRAVITY))
            .add_systems(Update, apply_blink_gravity);
        app
    }

    #[test]
    fn support_normal_tracks_the_direction_of_gravity() {
        assert_eq!(support_normal_for_gravity(NORMAL_GRAVITY), Vec2::Y);
        assert_eq!(support_normal_for_gravity(-NORMAL_GRAVITY), Vec2::NEG_Y);
        assert_eq!(support_normal_for_gravity(Vec2::ZERO), Vec2::Y);
    }

    #[test]
    fn blink_gravity_is_locked_in_keyboard_mode_or_without_an_interface_connection() {
        for (mode, connected, level_index) in [
            (InputMode::Keyboard, true, LEVELS.len() - 1),
            (InputMode::Bci, false, LEVELS.len() - 1),
            (InputMode::Bci, true, 0),
        ] {
            let mut app = app_with_blink_gravity(mode, connected);
            app.world_mut().resource_mut::<GameProgress>().level_index = level_index;
            app.world_mut()
                .resource_mut::<BciControlState>()
                .record_blink_pulses(1);
            app.update();
            assert_eq!(
                app.world().resource::<Gravity>().0,
                NORMAL_GRAVITY,
                "gravity must stay locked for {mode:?} with connected={connected}"
            );
        }
    }

    #[test]
    fn each_connected_blink_pulse_flips_gravity_and_pause_disconnect_and_restart_reset_safely() {
        let mut app = app_with_blink_gravity(InputMode::Bci, true);
        app.update();
        for expected in [-NORMAL_GRAVITY, NORMAL_GRAVITY] {
            app.world_mut()
                .resource_mut::<BciControlState>()
                .record_blink_pulses(1);
            app.update();
            assert_eq!(app.world().resource::<Gravity>().0, expected);
        }

        app.world_mut().resource_mut::<GameProgress>().paused = true;
        app.world_mut()
            .resource_mut::<BciControlState>()
            .record_blink_pulses(1);
        app.update();
        app.world_mut().resource_mut::<GameProgress>().paused = false;
        app.update();
        assert_eq!(app.world().resource::<Gravity>().0, NORMAL_GRAVITY);

        app.world_mut()
            .resource_mut::<BciControlState>()
            .record_blink_pulses(1);
        app.update();
        assert_eq!(app.world().resource::<Gravity>().0, -NORMAL_GRAVITY);
        app.world_mut()
            .resource_mut::<InterfaceBridge>()
            .set_connected(false);
        app.update();
        assert_eq!(app.world().resource::<Gravity>().0, NORMAL_GRAVITY);

        app.world_mut()
            .resource_mut::<InterfaceBridge>()
            .set_connected(true);
        app.world_mut()
            .resource_mut::<BciControlState>()
            .record_blink_pulses(1);
        app.update();
        assert_eq!(app.world().resource::<Gravity>().0, -NORMAL_GRAVITY);
        app.world_mut().resource_mut::<GameProgress>().gravity_epoch += 1;
        app.update();
        assert_eq!(app.world().resource::<Gravity>().0, NORMAL_GRAVITY);
    }

    #[test]
    fn startup_menu_offers_only_supported_control_modes() {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins)
            .insert_resource(GameConfig::new(2))
            .init_resource::<GameProgress>()
            .init_resource::<GameSprites>()
            .add_systems(Startup, setup_game);

        app.update();
        assert!(app.world().resource::<Time<Virtual>>().is_paused());

        let world = app.world_mut();
        let mut menus = world.query_filtered::<Entity, With<ModeMenu>>();
        assert_eq!(menus.iter(world).count(), 1);
        let mut pause_menus = world.query_filtered::<&Node, With<PauseMenu>>();
        let pause_menu = pause_menus.iter(world).next().unwrap();
        assert_eq!(pause_menu.display, Display::None);
        let mut hud_panels = world.query_filtered::<&Node, With<HudPanel>>();
        let hud_panel = hud_panels.iter(world).next().unwrap();
        assert_eq!(hud_panel.display, Display::None);
        let mut projections = world.query::<&Projection>();
        let Projection::Orthographic(projection) = projections.iter(world).next().unwrap() else {
            panic!("game camera must use an orthographic projection");
        };
        assert!(matches!(
            projection.scaling_mode,
            ScalingMode::AutoMin { .. }
        ));
        let mut buttons = world.query::<&ModeButton>();
        let mut modes: Vec<InputMode> = buttons.iter(world).map(|button| button.0).collect();
        modes.sort_by_key(|mode| match mode {
            InputMode::Keyboard => 0,
            InputMode::Bci => 1,
        });
        assert_eq!(modes, [InputMode::Keyboard, InputMode::Bci]);
    }

    #[test]
    fn bci_mode_button_starts_game_and_assigns_controls() {
        let mut app = app_with_mode_selection();
        let player_one = app
            .world_mut()
            .spawn(Player {
                spawn: Vec2::ZERO,
                slot: 0,
                control: PlayerControl::Keyboard,
            })
            .id();
        let player_two = app
            .world_mut()
            .spawn(Player {
                spawn: Vec2::ZERO,
                slot: 1,
                control: PlayerControl::Bci,
            })
            .id();
        let button = app.world_mut().spawn(ModeButton(InputMode::Bci)).id();

        app.world_mut().trigger(Activate { entity: button });
        app.update();

        assert!(!app.world().resource::<Time<Virtual>>().is_paused());
        assert_eq!(
            app.world().resource::<GameConfig>().input_mode,
            InputMode::Bci
        );
        assert!(app.world().resource::<GameProgress>().started);
        assert_eq!(
            app.world().get::<Player>(player_one).unwrap().control,
            PlayerControl::Bci
        );
        assert_eq!(
            app.world().get::<Player>(player_two).unwrap().control,
            PlayerControl::Keyboard
        );
    }

    #[test]
    fn keyboard_mode_button_starts_game_with_local_controls() {
        let mut app = app_with_mode_selection();
        let player_one = app
            .world_mut()
            .spawn(Player {
                spawn: Vec2::ZERO,
                slot: 0,
                control: PlayerControl::Bci,
            })
            .id();
        let button = app.world_mut().spawn(ModeButton(InputMode::Keyboard)).id();

        app.world_mut().trigger(Activate { entity: button });
        app.update();

        assert!(!app.world().resource::<Time<Virtual>>().is_paused());
        assert_eq!(
            app.world().resource::<GameConfig>().input_mode,
            InputMode::Keyboard
        );
        assert!(app.world().resource::<GameProgress>().started);
        assert_eq!(
            app.world().get::<Player>(player_one).unwrap().control,
            PlayerControl::Keyboard
        );
        assert_eq!(
            app.world().resource::<InterfaceBridge>().status(),
            "Keyboard mode"
        );
    }

    #[test]
    fn keyboard_shortcut_selects_mode_from_inside_game() {
        let mut app = app_with_mode_selection();
        app.insert_resource(ButtonInput::<KeyCode>::default())
            .add_systems(
                Update,
                choose_mode_with_keyboard.before(apply_mode_selection),
            );
        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .press(KeyCode::KeyB);

        app.update();

        assert_eq!(
            app.world().resource::<GameConfig>().input_mode,
            InputMode::Bci
        );
        assert!(app.world().resource::<GameProgress>().started);
    }

    #[test]
    fn respawn_waits_until_the_game_has_started_and_resumed() {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins)
            .insert_resource(GameProgress::default())
            .add_systems(Update, respawn_fallen_players);
        let spawn = Vec2::new(120.0, 80.0);
        let start = Vec3::new(0.0, -500.0, 2.0);
        let player = app
            .world_mut()
            .spawn((
                Player {
                    spawn,
                    slot: 0,
                    control: PlayerControl::Keyboard,
                },
                Transform::from_translation(start),
                LinearVelocity(Vec2::new(25.0, -30.0)),
                Grounded(true),
                PlayerMotorState::default(),
                PlayerInputState {
                    direction: 1,
                    jump_pressed: true,
                    jump_held: true,
                    drop_through: false,
                    interact_pressed: false,
                },
            ))
            .id();
        app.world_mut().spawn((
            Hazard {
                size: Vec2::splat(50.0),
            },
            Transform::from_translation(start),
        ));

        app.update();
        assert_eq!(
            app.world().get::<Transform>(player).unwrap().translation,
            start
        );
        assert_eq!(
            app.world().get::<LinearVelocity>(player).unwrap().0,
            Vec2::new(25.0, -30.0)
        );
        assert!(app.world().get::<Grounded>(player).unwrap().0);
        let input = app.world().get::<PlayerInputState>(player).unwrap();
        assert_eq!(input.direction, 1);
        assert!(input.jump_pressed);
        assert!(input.jump_held);

        {
            let mut progress = app.world_mut().resource_mut::<GameProgress>();
            progress.started = true;
            progress.paused = true;
        }
        app.update();
        assert_eq!(
            app.world().get::<Transform>(player).unwrap().translation,
            start
        );
        assert_eq!(
            app.world().get::<LinearVelocity>(player).unwrap().0,
            Vec2::new(25.0, -30.0)
        );
        assert!(app.world().get::<Grounded>(player).unwrap().0);
        let input = app.world().get::<PlayerInputState>(player).unwrap();
        assert_eq!(input.direction, 1);
        assert!(input.jump_pressed);
        assert!(input.jump_held);

        app.world_mut().resource_mut::<GameProgress>().paused = false;
        app.update();
        assert_eq!(
            app.world().get::<Transform>(player).unwrap().translation,
            Vec3::new(spawn.x, spawn.y, 2.0)
        );
        assert_eq!(
            app.world().get::<LinearVelocity>(player).unwrap().0,
            Vec2::ZERO
        );
        assert!(!app.world().get::<Grounded>(player).unwrap().0);
        let input = app.world().get::<PlayerInputState>(player).unwrap();
        assert_eq!(input.direction, 0);
        assert!(!input.jump_pressed);
        assert!(!input.jump_held);
    }

    #[test]
    fn respawn_also_catches_players_who_leave_the_world_above() {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins)
            .insert_resource(GameProgress {
                started: true,
                ..default()
            })
            .add_systems(Update, respawn_fallen_players);
        let spawn = Vec2::new(120.0, 80.0);
        let player = app
            .world_mut()
            .spawn((
                Player {
                    spawn,
                    slot: 0,
                    control: PlayerControl::Keyboard,
                },
                Transform::from_xyz(0.0, 500.0, 2.0),
                LinearVelocity(Vec2::new(10.0, 120.0)),
                Grounded(false),
                PlayerMotorState::default(),
                PlayerInputState {
                    direction: 1,
                    jump_pressed: true,
                    jump_held: true,
                    drop_through: false,
                    interact_pressed: false,
                },
            ))
            .id();

        app.update();

        assert_eq!(
            app.world().get::<Transform>(player).unwrap().translation,
            Vec3::new(spawn.x, spawn.y, 2.0)
        );
        assert_eq!(
            app.world().get::<LinearVelocity>(player).unwrap().0,
            Vec2::ZERO
        );
        assert_eq!(
            app.world()
                .get::<PlayerInputState>(player)
                .unwrap()
                .direction,
            0
        );
    }

    #[test]
    fn escape_pauses_and_resumes_and_restart_resets_the_paused_game() {
        let progress = GameProgress {
            started: true,
            paused: false,
            key_collected: true,
            won: true,
            level_index: 1,
            gravity_epoch: 0,
        };
        let mut app = App::new();
        app.add_plugins(MinimalPlugins)
            .insert_resource(GameConfig {
                input_mode: InputMode::Bci,
                player_count: 2,
                headless: false,
            })
            .insert_resource(InterfaceBridge::start(false))
            .init_resource::<BciControlState>()
            .insert_resource(progress)
            .insert_resource(ButtonInput::<KeyCode>::default())
            .add_systems(
                Update,
                (toggle_pause, update_pause_menu, restart_game).chain(),
            );
        let pause_menu = app.world_mut().spawn((PauseMenu, Node::default())).id();
        let spawn = Vec2::new(140.0, -80.0);
        let player = app
            .world_mut()
            .spawn((
                Player {
                    spawn,
                    slot: 0,
                    control: PlayerControl::Keyboard,
                },
                Transform::from_xyz(-20.0, 30.0, 2.0),
                LinearVelocity(Vec2::new(40.0, 80.0)),
                Grounded(true),
                PlayerMotorState::default(),
                PlayerInputState {
                    direction: 1,
                    jump_pressed: true,
                    jump_held: true,
                    drop_through: false,
                    interact_pressed: false,
                },
            ))
            .id();
        let key = app
            .world_mut()
            .spawn((
                KeyItem {
                    reference: false,
                    spawn_position: Vec2::ZERO,
                    held_by: None,
                    delivered: false,
                },
                Visibility::Hidden,
                FloatingKey {
                    base_y: 0.0,
                    phase: 0.0,
                },
                Transform::from_xyz(0.0, 0.0, 1.0),
            ))
            .id();
        let door = app
            .world_mut()
            .spawn((
                GoalDoor {
                    size: Vec2::ONE,
                    links: &[],
                },
                Sprite::from_color(Color::srgb(0.75, 0.24, 0.34), Vec2::ONE),
            ))
            .id();
        app.update();

        {
            let mut keyboard = app.world_mut().resource_mut::<ButtonInput<KeyCode>>();
            keyboard.reset_all();
            keyboard.press(KeyCode::Escape);
        }
        app.update();
        assert!(app.world().resource::<GameProgress>().paused);
        assert!(app.world().resource::<Time<Virtual>>().is_paused());
        assert_eq!(
            app.world().resource::<InterfaceBridge>().status(),
            "Game paused; BCI controls are neutral."
        );
        assert_eq!(
            app.world().get::<Node>(pause_menu).unwrap().display,
            Display::Flex
        );

        {
            let mut keyboard = app.world_mut().resource_mut::<ButtonInput<KeyCode>>();
            keyboard.reset_all();
            keyboard.press(KeyCode::Escape);
        }
        app.update();
        assert!(!app.world().resource::<GameProgress>().paused);
        assert!(!app.world().resource::<Time<Virtual>>().is_paused());
        assert_eq!(
            app.world().resource::<InterfaceBridge>().status(),
            "Game resumed; waiting for a fresh task action (neutral)."
        );
        assert_eq!(
            app.world().get::<Node>(pause_menu).unwrap().display,
            Display::None
        );

        {
            let mut keyboard = app.world_mut().resource_mut::<ButtonInput<KeyCode>>();
            keyboard.reset_all();
            keyboard.press(KeyCode::Escape);
        }
        app.update();
        {
            let mut keyboard = app.world_mut().resource_mut::<ButtonInput<KeyCode>>();
            keyboard.reset_all();
            keyboard.press(KeyCode::KeyR);
        }
        app.update();
        assert!(!app.world().resource::<GameProgress>().paused);
        assert!(!app.world().resource::<GameProgress>().key_collected);
        assert!(!app.world().resource::<GameProgress>().won);
        assert_eq!(app.world().resource::<GameProgress>().gravity_epoch, 1);
        assert!(!app.world().resource::<Time<Virtual>>().is_paused());
        assert_eq!(
            app.world().resource::<InterfaceBridge>().status(),
            "Game restarted; waiting for a fresh task action (neutral)."
        );
        assert_eq!(
            app.world().get::<Transform>(player).unwrap().translation,
            Vec3::new(spawn.x, spawn.y, 2.0)
        );
        assert_eq!(
            app.world().get::<LinearVelocity>(player).unwrap().0,
            Vec2::ZERO
        );
        assert_eq!(
            app.world().get::<Visibility>(key),
            Some(&Visibility::Inherited)
        );
        assert_eq!(
            app.world().get::<Sprite>(door).unwrap().color,
            Color::srgb(0.75, 0.24, 0.34)
        );
    }

    #[test]
    fn winning_a_level_and_pressing_next_rebuilds_its_authored_world() {
        let progress = GameProgress {
            started: true,
            ..default()
        };
        let mut app = App::new();
        app.add_plugins(MinimalPlugins)
            .insert_resource(GameConfig::headless(2))
            .insert_resource(progress)
            .insert_resource(ButtonInput::<KeyCode>::default())
            .init_resource::<GameSprites>()
            .add_systems(Update, advance_level);
        let player = app
            .world_mut()
            .spawn((
                Player {
                    spawn: Vec2::ZERO,
                    slot: 0,
                    control: PlayerControl::Keyboard,
                },
                Transform::from_xyz(50.0, 50.0, 2.0),
                LinearVelocity(Vec2::new(30.0, 20.0)),
                Grounded(true),
                PlayerMotorState::default(),
                PlayerInputState {
                    direction: 1,
                    jump_pressed: true,
                    jump_held: false,
                    drop_through: false,
                    interact_pressed: false,
                },
            ))
            .id();
        app.world_mut().spawn((LevelObject, Platform));

        app.update();
        assert_eq!(app.world().resource::<GameProgress>().level_index, 0);

        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .press(KeyCode::KeyN);
        {
            let mut progress = app.world_mut().resource_mut::<GameProgress>();
            progress.key_collected = true;
            progress.won = true;
        }
        app.update();

        let progress = app.world().resource::<GameProgress>();
        assert_eq!(progress.level_index, 1);
        assert_eq!(progress.gravity_epoch, 1);
        assert!(!progress.key_collected);
        assert!(!progress.won);
        let player_data = app.world().get::<Player>(player).unwrap();
        assert_eq!(player_data.spawn, player_spawn(&LEVELS[1], 0));
        assert_eq!(
            app.world()
                .get::<Transform>(player)
                .unwrap()
                .translation
                .truncate(),
            player_data.spawn
        );
        assert_eq!(
            app.world().get::<LinearVelocity>(player).unwrap().0,
            Vec2::ZERO
        );
        let world = app.world_mut();
        let mut platforms = world.query_filtered::<Entity, With<Platform>>();
        assert!(platforms.iter(world).count() > 0);
        let mut keys = world.query_filtered::<Entity, With<KeyItem>>();
        assert_eq!(keys.iter(world).count(), 1);
        let mut doors = world.query_filtered::<Entity, With<GoalDoor>>();
        assert_eq!(doors.iter(world).count(), 1);

        {
            let mut progress = app.world_mut().resource_mut::<GameProgress>();
            progress.level_index = 1;
            progress.key_collected = true;
            progress.won = true;
        }
        {
            let mut input = app.world_mut().resource_mut::<ButtonInput<KeyCode>>();
            input.release(KeyCode::KeyN);
            input.press(KeyCode::KeyN);
        }
        app.update();
        assert_eq!(app.world().resource::<GameProgress>().level_index, 2);
        assert_eq!(app.world().resource::<GameProgress>().gravity_epoch, 2);
        let world = app.world_mut();
        let mut hazards = world.query_filtered::<Entity, With<Hazard>>();
        assert_eq!(hazards.iter(world).count(), 0);

        {
            let mut progress = app.world_mut().resource_mut::<GameProgress>();
            progress.key_collected = true;
            progress.won = true;
        }
        {
            let mut input = app.world_mut().resource_mut::<ButtonInput<KeyCode>>();
            input.release(KeyCode::KeyN);
            input.press(KeyCode::KeyN);
        }
        app.update();
        assert_eq!(app.world().resource::<GameProgress>().level_index, 3);
        let world = app.world_mut();
        let mut hazards = world.query_filtered::<Entity, With<Hazard>>();
        assert_eq!(hazards.iter(world).count(), 1);
    }

    #[test]
    fn reference_pressure_plate_uses_authored_weight_and_opens_its_linked_gate() {
        let level = &REFERENCE_LEVELS[2];
        let button = level.buttons[0];
        let (plate_position, plate_size) = source_rect_to_world(
            level,
            f32::from(button.tile_x) * TILE_SIZE,
            f32::from(button.tile_y) * TILE_SIZE + TILE_SIZE - 6.0,
            f32::from(button.tile_width) * TILE_SIZE,
            6.0,
        );
        let gate_definition = level.gates[0];

        for (player_count, expected_active) in [(1, false), (2, true)] {
            let mut app = App::new();
            app.add_plugins(MinimalPlugins)
                .insert_resource(GameProgress {
                    started: true,
                    level_index: 2,
                    ..default()
                })
                .insert_resource(GameSprites::default())
                .add_systems(Update, update_reference_mechanics);
            let button_entity = app
                .world_mut()
                .spawn((
                    PressurePlate {
                        tile_width: button.tile_width,
                        required_weight: button.required_weight,
                        size: plate_size,
                    },
                    SwitchState {
                        id: button.id,
                        active: false,
                        initial_active: false,
                    },
                    Transform::from_xyz(plate_position.x, plate_position.y, 0.0),
                ))
                .id();
            let gate_entity = app
                .world_mut()
                .spawn((
                    GateState {
                        definition: gate_definition,
                        open: false,
                    },
                    Visibility::Inherited,
                ))
                .id();
            for slot in 0..player_count {
                app.world_mut().spawn((
                    Player {
                        spawn: plate_position,
                        slot,
                        control: PlayerControl::Keyboard,
                    },
                    PlayerInputState::default(),
                    Transform::from_xyz(plate_position.x, plate_position.y, 0.0),
                ));
            }

            app.update();

            assert_eq!(
                app.world()
                    .get::<SwitchState>(button_entity)
                    .unwrap()
                    .active,
                expected_active
            );
            assert_eq!(
                app.world().get::<GateState>(gate_entity).unwrap().open,
                expected_active
            );
            assert_eq!(
                app.world().get::<Visibility>(gate_entity).unwrap(),
                if expected_active {
                    &Visibility::Hidden
                } else {
                    &Visibility::Inherited
                }
            );
            assert_eq!(
                app.world().get::<ColliderDisabled>(gate_entity).is_some(),
                expected_active
            );
        }
    }

    #[test]
    fn reference_players_can_carry_and_throw_each_other() {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins)
            .insert_resource(GameProgress {
                started: true,
                level_index: 3,
                ..default()
            })
            .add_systems(Update, update_reference_carry);
        let carrier = app
            .world_mut()
            .spawn((
                Player {
                    spawn: Vec2::ZERO,
                    slot: 0,
                    control: PlayerControl::Keyboard,
                },
                CarryState::default(),
                PlayerInputState {
                    direction: 1,
                    interact_pressed: true,
                    ..default()
                },
                Transform::from_xyz(0.0, 0.0, 2.0),
                LinearVelocity::default(),
            ))
            .id();
        let carried = app
            .world_mut()
            .spawn((
                Player {
                    spawn: Vec2::ZERO,
                    slot: 1,
                    control: PlayerControl::Keyboard,
                },
                CarryState::default(),
                PlayerInputState::default(),
                Transform::from_xyz(10.0, 0.0, 2.0),
                LinearVelocity::default(),
            ))
            .id();

        app.update();
        assert_eq!(app.world().get::<CarriedBy>(carried).unwrap().0, carrier);
        assert_eq!(
            app.world().get::<CarryState>(carrier).unwrap().carrying,
            Some(carried)
        );

        app.world_mut()
            .get_mut::<PlayerInputState>(carrier)
            .unwrap()
            .interact_pressed = true;
        app.update();
        assert!(app.world().get::<CarriedBy>(carried).is_none());
        let thrown_velocity = app.world().get::<LinearVelocity>(carried).unwrap().0;
        assert!(thrown_velocity.x > 0.0);
        assert!(thrown_velocity.y > 0.0);
    }

    #[test]
    fn reference_key_can_be_picked_up_and_dropped_with_interact() {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins)
            .insert_resource(GameProgress {
                started: true,
                level_index: 0,
                ..default()
            })
            .insert_resource(GameSprites::default())
            .add_systems(
                Update,
                (update_reference_mechanics, update_reference_carry).chain(),
            );
        let player = app
            .world_mut()
            .spawn((
                Player {
                    spawn: Vec2::ZERO,
                    slot: 0,
                    control: PlayerControl::Keyboard,
                },
                CarryState::default(),
                PlayerInputState {
                    interact_pressed: true,
                    ..default()
                },
                Transform::from_xyz(0.0, 0.0, 2.0),
                LinearVelocity::default(),
            ))
            .id();
        let key = app
            .world_mut()
            .spawn((
                KeyItem {
                    reference: true,
                    spawn_position: Vec2::ZERO,
                    held_by: None,
                    delivered: false,
                },
                Visibility::Inherited,
                FloatingKey {
                    base_y: 0.0,
                    phase: 0.0,
                },
                Transform::from_xyz(0.0, 0.0, 1.0),
            ))
            .id();

        app.update();
        assert!(app.world().get::<CarryState>(player).unwrap().has_key);
        assert_eq!(
            app.world().get::<KeyItem>(key).unwrap().held_by,
            Some(player)
        );

        app.world_mut()
            .get_mut::<PlayerInputState>(player)
            .unwrap()
            .interact_pressed = true;
        app.update();
        assert!(!app.world().get::<CarryState>(player).unwrap().has_key);
        assert_eq!(app.world().get::<KeyItem>(key).unwrap().held_by, None);
        assert_eq!(
            app.world()
                .get::<Transform>(key)
                .unwrap()
                .translation
                .truncate(),
            Vec2::new(8.0, 2.0)
        );
    }

    #[test]
    fn delivering_a_reference_key_inside_the_door_unlocks_the_goal() {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins)
            .insert_resource(GameProgress {
                started: true,
                level_index: 0,
                ..default()
            })
            .add_systems(Update, collect_key);
        let player = app
            .world_mut()
            .spawn((
                Player {
                    spawn: Vec2::ZERO,
                    slot: 0,
                    control: PlayerControl::Keyboard,
                },
                CarryState {
                    has_key: true,
                    ..default()
                },
                Transform::from_xyz(0.0, 0.0, 2.0),
            ))
            .id();
        let key = app
            .world_mut()
            .spawn((
                KeyItem {
                    reference: true,
                    spawn_position: Vec2::ZERO,
                    held_by: Some(player),
                    delivered: false,
                },
                Visibility::Inherited,
                Transform::from_xyz(0.0, 0.0, 1.0),
            ))
            .id();
        app.world_mut().spawn((
            GoalDoor {
                size: Vec2::splat(32.0),
                links: &[],
            },
            Transform::from_xyz(0.0, 0.0, 0.5),
        ));

        app.update();

        assert!(app.world().resource::<GameProgress>().key_collected);
        assert!(!app.world().get::<CarryState>(player).unwrap().has_key);
        assert!(app.world().get::<KeyItem>(key).unwrap().delivered);
        assert_eq!(app.world().get::<KeyItem>(key).unwrap().held_by, None);
        assert_eq!(
            app.world().get::<Visibility>(key).unwrap(),
            &Visibility::Hidden
        );
    }

    #[test]
    fn source_rope_curve_meets_players_and_places_control_point_five_pixels_downward() {
        let start = Vec2::new(10.0, 20.0);
        let end = Vec2::new(50.0, 20.0);
        assert_eq!(source_rope_point(start, end, 0.0), start);
        assert_eq!(source_rope_point(start, end, 1.0), end);
        assert_eq!(source_rope_point(start, end, 0.5), Vec2::new(30.0, 17.5));
    }

    #[test]
    fn chain_gang_rope_keeps_adjacent_players_within_source_segment_length() {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins)
            .insert_resource(GameProgress {
                started: true,
                level_index: 7,
                ..default()
            })
            .add_systems(Update, constrain_player_rope);
        for (slot, x) in [(0, 0.0), (1, 100.0)] {
            app.world_mut().spawn((
                Player {
                    spawn: Vec2::new(x, 0.0),
                    slot,
                    control: PlayerControl::Keyboard,
                },
                Transform::from_xyz(x, 0.0, 2.0),
            ));
        }

        app.update();

        let world = app.world_mut();
        let mut players = world.query::<(&Player, &Transform)>();
        let mut positions: Vec<_> = players
            .iter(world)
            .map(|(player, transform)| (player.slot, transform.translation.truncate()))
            .collect();
        positions.sort_unstable_by_key(|(slot, _)| *slot);
        assert!((positions[1].1 - positions[0].1).length() <= 45.0);
    }

    #[test]
    fn elevator_spawns_both_authored_kinematic_platform_paths() {
        fn spawn_elevator(mut commands: Commands) {
            spawn_reference_objects(
                &mut commands,
                &REFERENCE_LEVELS[4],
                true,
                &GameSprites::default(),
            );
        }

        let mut app = App::new();
        app.add_plugins(MinimalPlugins)
            .add_systems(Startup, spawn_elevator);
        app.update();

        let world = app.world_mut();
        let mut platforms = world.query::<&MovingPlatformRuntime>();
        let mut ids: Vec<_> = platforms
            .iter(world)
            .map(|platform| platform.definition.id)
            .collect();
        ids.sort_unstable();
        assert_eq!(ids, ["p0", "p1"]);
        let world = app.world_mut();
        let mut platforms = world.query::<&RigidBody>();
        assert_eq!(platforms.iter(world).count(), 2);
    }
}
