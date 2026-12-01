use crate::bridge::{BciControlState, InterfaceBridge, update_interface};
use crate::gameplay::{
    JumpAssistState, NORMAL_GRAVITY, PlatformerInput, advance_platformer_motor_with_gravity,
    all_players_reached_goal, can_pick_up_key, horizontal_direction,
};
use crate::levels::{HazardDefinition, LEVELS, LevelDefinition, player_spawn, rectangles_overlap};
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

const PLAYER_SIZE: Vec2 = Vec2::new(34.0, 46.0);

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

#[derive(Component, Default)]
struct PlayerMotorState(JumpAssistState);

#[derive(Component, Default)]
struct PlayerInputState {
    direction: i8,
    jump_pressed: bool,
    jump_held: bool,
}

#[derive(Component)]
struct LevelObject;

#[derive(Component)]
struct Platform;

#[derive(Component, Clone, Copy)]
struct Hazard {
    size: Vec2,
}

#[derive(Component)]
struct KeyItem;

#[derive(Component)]
struct GoalDoor;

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
            .add_systems(FixedUpdate, apply_player_motor)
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
        commands.spawn((
            Camera2d,
            Projection::Orthographic(OrthographicProjection {
                scaling_mode: ScalingMode::AutoMin {
                    min_width: 1000.0,
                    min_height: 600.0,
                },
                ..OrthographicProjection::default_2d()
            }),
        ));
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
            PlayerMotorState::default(),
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
            if let Some(image) = game_sprites.players.get(slot as usize) {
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
    for platform in level.platforms {
        spawn_platform(commands, platform.center, platform.size, headless, sprites);
    }
    for hazard in level.hazards {
        spawn_hazard(commands, *hazard, headless, sprites);
    }

    let mut key = commands.spawn((
        LevelObject,
        KeyItem,
        Visibility::Inherited,
        FloatingKey {
            base_y: level.key.y,
            phase: level.key.x.abs() * 0.01,
        },
        Transform::from_xyz(level.key.x, level.key.y, 1.0),
    ));
    if !headless {
        if let Some(image) = &sprites.key {
            key.insert(Sprite {
                image: image.clone(),
                custom_size: Some(Vec2::new(30.0, 34.0)),
                ..default()
            });
        } else {
            key.insert(Sprite::from_color(
                Color::srgb(1.0, 0.78, 0.15),
                Vec2::new(22.0, 28.0),
            ));
        }
    }

    let mut door = commands.spawn((
        LevelObject,
        GoalDoor,
        Transform::from_xyz(level.goal.x, level.goal.y, 0.0),
    ));
    if !headless {
        if let Some(image) = &sprites.exit {
            door.insert(Sprite {
                image: image.clone(),
                color: Color::srgb(0.75, 0.24, 0.34),
                custom_size: Some(Vec2::new(74.0, 102.0)),
                ..default()
            });
        } else {
            door.insert(Sprite::from_color(
                Color::srgb(0.75, 0.24, 0.34),
                Vec2::new(74.0, 102.0),
            ));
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

fn spawn_platform(
    commands: &mut Commands,
    center: Vec2,
    size: Vec2,
    headless: bool,
    sprites: &GameSprites,
) {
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
    let (left, right, jump) = match slot {
        0 => (KeyCode::KeyA, KeyCode::KeyD, KeyCode::Space),
        1 => (KeyCode::ArrowLeft, KeyCode::ArrowRight, KeyCode::ShiftRight),
        2 => (KeyCode::KeyJ, KeyCode::KeyL, KeyCode::KeyI),
        _ => (KeyCode::Numpad4, KeyCode::Numpad6, KeyCode::Numpad8),
    };
    InputMap::default()
        .with(GameAction::MoveLeft, left)
        .with(GameAction::MoveRight, right)
        .with(GameAction::Jump, jump)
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
    mut players: Query<(&Player, &ActionState<GameAction>, &mut PlayerInputState)>,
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
    for (player, actions, mut input) in &mut players {
        if !progress.started || progress.paused || progress.won {
            input.direction = 0;
            input.jump_pressed = false;
            input.jump_held = false;
            continue;
        }

        let (direction, jump_pressed, jump_held) = match player.control {
            PlayerControl::Keyboard => (
                horizontal_direction(
                    actions.pressed(&GameAction::MoveLeft),
                    actions.pressed(&GameAction::MoveRight),
                ),
                actions.just_pressed(&GameAction::Jump),
                actions.pressed(&GameAction::Jump),
            ),
            PlayerControl::Bci if blink_gravity_level => (bci_controls.0, false, false),
            PlayerControl::Bci => {
                let jump_held = bci_controls.1;
                (bci_controls.0, jump_held && !input.jump_held, jump_held)
            }
        };
        input.direction = direction;
        input.jump_pressed = jump_pressed;
        input.jump_held = jump_held;
    }
}

fn animate_key(time: Res<Time>, mut keys: Query<(&FloatingKey, &mut Transform)>) {
    for (animation, mut transform) in &mut keys {
        let wave = time.elapsed_secs() * 2.4 + animation.phase;
        transform.translation.y = animation.base_y + wave.sin() * 4.0;
        transform.rotation = Quat::from_rotation_z(wave.cos() * 0.045);
    }
}

fn update_player_visuals(
    mut players: Query<(&Grounded, &PlayerInputState, &mut Sprite), With<Player>>,
) {
    for (grounded, input, mut sprite) in &mut players {
        if input.direction != 0 {
            sprite.flip_x = input.direction < 0;
        }
        sprite.custom_size = Some(if grounded.0 {
            PLAYER_SIZE
        } else {
            Vec2::new(31.0, 48.0)
        });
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
    )>,
) {
    let active = progress.started && !progress.paused && !progress.won;
    let gravity = gravity
        .as_deref()
        .map_or(NORMAL_GRAVITY, |gravity| gravity.0);
    for (mut velocity, mut grounded, mut motor, mut input) in &mut players {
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
    for (player, mut transform, mut velocity, mut grounded, mut motor, mut input) in &mut players {
        let hazard_collision = hazards.iter().any(|(hazard_transform, hazard)| {
            rectangles_overlap(
                transform.translation.truncate(),
                PLAYER_SIZE,
                hazard_transform.translation.truncate(),
                hazard.size,
            )
        });
        if transform.translation.y.abs() > 430.0 || hazard_collision {
            transform.translation.x = player.spawn.x;
            transform.translation.y = player.spawn.y;
            velocity.0 = Vec2::ZERO;
            grounded.0 = false;
            motor.0 = JumpAssistState::default();
            input.direction = 0;
            input.jump_pressed = false;
            input.jump_held = false;
        }
    }
}

// Keep the restart's ECS resources and disjoint entity queries explicit.
#[allow(clippy::too_many_arguments)]
fn restart_game(
    keyboard: Res<ButtonInput<KeyCode>>,
    config: Res<GameConfig>,
    mut progress: ResMut<GameProgress>,
    mut virtual_time: ResMut<Time<Virtual>>,
    mut bci: ResMut<BciControlState>,
    mut bridge: ResMut<InterfaceBridge>,
    mut players: Query<(
        &Player,
        &mut Transform,
        &mut LinearVelocity,
        &mut Grounded,
        &mut PlayerMotorState,
        &mut PlayerInputState,
    )>,
    mut key_visibility: Query<&mut Visibility, With<KeyItem>>,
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
    for (player, mut transform, mut velocity, mut grounded, mut motor, mut input) in &mut players {
        transform.translation.x = player.spawn.x;
        transform.translation.y = player.spawn.y;
        velocity.0 = Vec2::ZERO;
        grounded.0 = false;
        motor.0 = JumpAssistState::default();
        input.direction = 0;
        input.jump_pressed = false;
        input.jump_held = false;
    }
    for mut visibility in &mut key_visibility {
        *visibility = Visibility::Inherited;
    }
    for mut sprite in &mut door_sprites {
        sprite.color = Color::srgb(0.75, 0.24, 0.34);
    }
}

fn collect_key(
    mut progress: ResMut<GameProgress>,
    players: Query<&Transform, With<Player>>,
    mut key_items: Query<(&Transform, &mut Visibility), With<KeyItem>>,
) {
    if !progress.started || progress.paused || progress.key_collected || progress.won {
        return;
    }
    let player_positions: Vec<Vec2> = players
        .iter()
        .map(|player| player.translation.truncate())
        .collect();
    for (key_transform, mut visibility) in &mut key_items {
        if player_positions
            .iter()
            .any(|player| can_pick_up_key(*player, key_transform.translation.truncate()))
        {
            progress.key_collected = true;
            *visibility = Visibility::Hidden;
            return;
        }
    }
}

fn check_goal(
    mut progress: ResMut<GameProgress>,
    players: Query<&Transform, With<Player>>,
    goals: Query<&Transform, With<GoalDoor>>,
    mut door_sprites: Query<&mut Sprite, With<GoalDoor>>,
) {
    if !progress.started || progress.paused {
        return;
    }
    let Some(goal) = goals
        .iter()
        .next()
        .map(|transform| transform.translation.truncate())
    else {
        return;
    };
    if progress.key_collected {
        for mut sprite in &mut door_sprites {
            sprite.color = Color::srgb(0.22, 0.77, 0.43);
        }
    }
    if progress.won {
        return;
    }
    let positions: Vec<Vec2> = players
        .iter()
        .map(|transform| transform.translation.truncate())
        .collect();
    if all_players_reached_goal(&positions, goal, progress.key_collected) {
        progress.won = true;
    }
}

fn advance_level(
    keyboard: Res<ButtonInput<KeyCode>>,
    config: Res<GameConfig>,
    sprites: Res<GameSprites>,
    mut commands: Commands,
    mut progress: ResMut<GameProgress>,
    level_objects: Query<Entity, With<LevelObject>>,
    mut players: Query<(
        &mut Player,
        &mut Transform,
        &mut LinearVelocity,
        &mut Grounded,
        &mut PlayerMotorState,
        &mut PlayerInputState,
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
    for (mut player, mut transform, mut velocity, mut grounded, mut motor, mut input) in
        &mut players
    {
        let spawn = player_spawn(level, player.slot);
        player.spawn = spawn;
        transform.translation = Vec3::new(spawn.x, spawn.y, 2.0);
        velocity.0 = Vec2::ZERO;
        grounded.0 = false;
        motor.0 = JumpAssistState::default();
        input.direction = 0;
        input.jump_pressed = false;
        input.jump_held = false;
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

    if players != 2 || platforms != 4 || keys != 1 || doors != 1 || grounded != 2 {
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
                },
            ))
            .id();
        let key = app.world_mut().spawn((KeyItem, Visibility::Hidden)).id();
        let door = app
            .world_mut()
            .spawn((
                GoalDoor,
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
        assert_eq!(platforms.iter(world).count(), LEVELS[1].platforms.len());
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
        assert_eq!(hazards.iter(world).count(), 1);
    }
}
