use crate::bridge::{BciControlState, InterfaceBridge, update_interface};
use crate::gameplay::{all_players_reached_goal, can_pick_up_key, horizontal_direction};
use avian2d::prelude::*;
use bevy::input::InputPlugin;
use bevy::prelude::*;
use bevy::time::TimeUpdateStrategy;
use leafwing_input_manager::prelude::*;
use std::time::{Duration, Instant};

const PLAYER_SIZE: Vec2 = Vec2::new(34.0, 46.0);
const PLAYER_SPEED: f32 = 240.0;
const JUMP_SPEED: f32 = 455.0;
const PLAYER_SPAWNS: [Vec2; 4] = [
    Vec2::new(-420.0, -165.0),
    Vec2::new(-365.0, -165.0),
    Vec2::new(-310.0, -165.0),
    Vec2::new(-255.0, -165.0),
];
const KEY_POSITION: Vec2 = Vec2::new(-40.0, 10.0);
const GOAL_POSITION: Vec2 = Vec2::new(420.0, -155.0);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InputMode {
    Keyboard,
    Bci,
    HandTracking,
}

#[derive(Debug, Clone, Copy, Resource)]
pub struct GameConfig {
    pub input_mode: InputMode,
    pub player_count: u8,
    pub headless: bool,
}

impl GameConfig {
    pub fn new(input_mode: InputMode, player_count: u8) -> Self {
        Self {
            input_mode,
            player_count: player_count.clamp(1, 4),
            headless: false,
        }
    }

    fn headless(input_mode: InputMode, player_count: u8) -> Self {
        Self {
            input_mode,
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
    control: PlayerControl,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum PlayerControl {
    Keyboard,
    Bci,
    UnavailableHandTracking,
}

#[derive(Component, Default)]
struct Grounded(bool);

#[derive(Component)]
struct Platform {
    size: Vec2,
}

#[derive(Component)]
struct KeyItem;

#[derive(Component)]
struct GoalDoor;

#[derive(Component)]
struct HudText;

#[derive(Resource, Default)]
struct GameProgress {
    key_collected: bool,
    won: bool,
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
            .add_plugins(InputManagerPlugin::<GameAction>::default())
            .add_systems(Startup, setup_game)
            .add_systems(
                Update,
                (
                    update_interface,
                    refresh_grounded,
                    apply_player_input,
                    respawn_fallen_players,
                    restart_game,
                    collect_key,
                    check_goal,
                    update_hud,
                )
                    .chain(),
            );
    }
}

fn setup_game(mut commands: Commands, config: Res<GameConfig>) {
    if !config.headless {
        commands.spawn(Camera2d);
    }

    spawn_platform(
        &mut commands,
        Vec2::new(0.0, -225.0),
        Vec2::new(1000.0, 40.0),
        config.headless,
    );
    spawn_platform(
        &mut commands,
        Vec2::new(-220.0, -120.0),
        Vec2::new(180.0, 20.0),
        config.headless,
    );
    spawn_platform(
        &mut commands,
        Vec2::new(-40.0, -25.0),
        Vec2::new(160.0, 20.0),
        config.headless,
    );
    spawn_platform(
        &mut commands,
        Vec2::new(210.0, -105.0),
        Vec2::new(170.0, 20.0),
        config.headless,
    );

    for slot in 0..config.player_count {
        let spawn = PLAYER_SPAWNS[slot as usize];
        let control = if slot == 0 {
            match config.input_mode {
                InputMode::Keyboard => PlayerControl::Keyboard,
                InputMode::Bci => PlayerControl::Bci,
                InputMode::HandTracking => PlayerControl::UnavailableHandTracking,
            }
        } else {
            PlayerControl::Keyboard
        };
        let color = player_color(slot);
        let mut entity = commands.spawn((
            Player { spawn, control },
            Grounded::default(),
            RigidBody::Dynamic,
            Collider::rectangle(PLAYER_SIZE.x, PLAYER_SIZE.y),
            LinearVelocity::default(),
            LockedAxes::ROTATION_LOCKED,
            Friction::new(0.8),
            Restitution::new(0.0),
            Transform::from_xyz(spawn.x, spawn.y, 2.0),
            input_map(slot),
        ));
        if !config.headless {
            entity.insert(Sprite::from_color(color, PLAYER_SIZE));
        }
    }

    let mut key = commands.spawn((
        KeyItem,
        Transform::from_xyz(KEY_POSITION.x, KEY_POSITION.y, 1.0),
    ));
    if !config.headless {
        key.insert(Sprite::from_color(
            Color::srgb(1.0, 0.78, 0.15),
            Vec2::new(22.0, 28.0),
        ));
    }

    let mut door = commands.spawn((
        GoalDoor,
        Transform::from_xyz(GOAL_POSITION.x, GOAL_POSITION.y, 0.0),
    ));
    if !config.headless {
        door.insert(Sprite::from_color(
            Color::srgb(0.75, 0.24, 0.34),
            Vec2::new(74.0, 102.0),
        ));
        commands.spawn((
            Text2d::new("EXIT"),
            TextFont {
                font_size: FontSize::Px(19.0),
                ..default()
            },
            Transform::from_xyz(GOAL_POSITION.x, GOAL_POSITION.y + 3.0, 3.0),
        ));
        commands.spawn((
            Text2d::new("MINDGAMES CO-OP PARK"),
            TextFont {
                font_size: FontSize::Px(23.0),
                ..default()
            },
            Transform::from_xyz(-460.0, 270.0, 5.0),
            HudText,
        ));
    }
}

fn spawn_platform(commands: &mut Commands, center: Vec2, size: Vec2, headless: bool) {
    let mut platform = commands.spawn((
        Platform { size },
        RigidBody::Static,
        Collider::rectangle(size.x, size.y),
        Transform::from_xyz(center.x, center.y, 0.0),
    ));
    if !headless {
        platform.insert(Sprite::from_color(Color::srgb(0.28, 0.35, 0.46), size));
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
    mut players: Query<(&Player, &Transform, &LinearVelocity, &mut Grounded)>,
    platforms: Query<(&Transform, &Platform)>,
) {
    for (_, transform, velocity, mut grounded) in &mut players {
        let feet_y = transform.translation.y - PLAYER_SIZE.y * 0.5;
        grounded.0 = velocity.y <= 1.0
            && platforms.iter().any(|(platform_transform, platform)| {
                let overlaps_x = (transform.translation.x - platform_transform.translation.x).abs()
                    <= (PLAYER_SIZE.x + platform.size.x) * 0.5;
                let platform_top = platform_transform.translation.y + platform.size.y * 0.5;
                overlaps_x && (feet_y - platform_top).abs() <= 7.0
            });
    }
}

fn apply_player_input(
    progress: Res<GameProgress>,
    mut bci: ResMut<BciControlState>,
    mut players: Query<(
        &Player,
        &ActionState<GameAction>,
        &Grounded,
        &mut LinearVelocity,
    )>,
) {
    let now = Instant::now();
    let bci_controls = bci.controls(now);
    if progress.won {
        for (_, _, _, mut velocity) in &mut players {
            velocity.x = 0.0;
        }
        return;
    }

    for (player, actions, grounded, mut velocity) in &mut players {
        let (direction, jump) = match player.control {
            PlayerControl::Keyboard => (
                horizontal_direction(
                    actions.pressed(&GameAction::MoveLeft),
                    actions.pressed(&GameAction::MoveRight),
                ),
                actions.just_pressed(&GameAction::Jump),
            ),
            PlayerControl::Bci => (bci_controls.0, bci_controls.1),
            PlayerControl::UnavailableHandTracking => (0, false),
        };
        velocity.x = f32::from(direction) * PLAYER_SPEED;
        if jump && grounded.0 {
            velocity.y = JUMP_SPEED;
        }
    }
}

fn respawn_fallen_players(
    mut players: Query<(&Player, &mut Transform, &mut LinearVelocity, &mut Grounded)>,
) {
    for (player, mut transform, mut velocity, mut grounded) in &mut players {
        if transform.translation.y < -430.0 {
            transform.translation.x = player.spawn.x;
            transform.translation.y = player.spawn.y;
            velocity.0 = Vec2::ZERO;
            grounded.0 = false;
        }
    }
}

fn restart_game(
    keyboard: Res<ButtonInput<KeyCode>>,
    mut progress: ResMut<GameProgress>,
    mut players: Query<(&Player, &mut Transform, &mut LinearVelocity, &mut Grounded)>,
    mut key_visibility: Query<&mut Visibility, With<KeyItem>>,
    mut door_sprites: Query<&mut Sprite, With<GoalDoor>>,
) {
    if !keyboard.just_pressed(KeyCode::KeyR) {
        return;
    }
    progress.key_collected = false;
    progress.won = false;
    for (player, mut transform, mut velocity, mut grounded) in &mut players {
        transform.translation.x = player.spawn.x;
        transform.translation.y = player.spawn.y;
        velocity.0 = Vec2::ZERO;
        grounded.0 = false;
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
    mut key_visibility: Query<&mut Visibility, With<KeyItem>>,
) {
    if progress.key_collected || progress.won {
        return;
    }
    let picked_up = players
        .iter()
        .any(|player| can_pick_up_key(player.translation.truncate(), KEY_POSITION));
    if picked_up {
        progress.key_collected = true;
        for mut visibility in &mut key_visibility {
            *visibility = Visibility::Hidden;
        }
    }
}

fn check_goal(
    mut progress: ResMut<GameProgress>,
    players: Query<&Transform, With<Player>>,
    mut door_sprites: Query<&mut Sprite, With<GoalDoor>>,
) {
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
    if all_players_reached_goal(&positions, GOAL_POSITION, progress.key_collected) {
        progress.won = true;
    }
}

fn update_hud(
    config: Res<GameConfig>,
    bridge: Res<InterfaceBridge>,
    progress: Res<GameProgress>,
    mut hud: Query<&mut Text2d, With<HudText>>,
    mut previous_text: Local<String>,
) {
    if config.headless {
        return;
    }
    let controls = match config.input_mode {
        InputMode::Keyboard => "Keyboard · P1 A/D + Space · P2 Arrows + Right Shift",
        InputMode::Bci => "BCI player 1 · task actions only · P2 uses Arrows + Right Shift",
        InputMode::HandTracking => "Hand tracking provider unavailable · player 1 stays neutral",
    };
    let objective = if progress.won {
        "YOU WIN! Press R to restart."
    } else if progress.key_collected {
        "Key found · bring every player to the green exit."
    } else {
        "Find the key, then bring every player to the exit."
    };
    let text = format!(
        "MINDGAMES CO-OP PARK\n{controls}\n{objective}\n{}\nR restarts",
        bridge.status()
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
    let config = GameConfig::headless(InputMode::Keyboard, 2);
    let mut app = App::new();
    app.add_plugins((
        MinimalPlugins,
        InputPlugin,
        TransformPlugin,
        PhysicsPlugins::default().with_length_unit(50.0),
    ))
    .insert_resource(Gravity(Vec2::NEG_Y * 900.0))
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

pub fn run_game(input_mode: InputMode, player_count: u8, bridge: InterfaceBridge) {
    let config = GameConfig::new(input_mode, player_count);
    App::new()
        .add_plugins(DefaultPlugins.set(WindowPlugin {
            primary_window: Some(Window {
                title: "Mind-Games Co-op Park".into(),
                resolution: (1000, 600).into(),
                ..default()
            }),
            ..default()
        }))
        .add_plugins(PhysicsPlugins::default().with_length_unit(50.0))
        .insert_resource(Gravity(Vec2::NEG_Y * 900.0))
        .insert_resource(ClearColor(Color::srgb(0.08, 0.10, 0.14)))
        .add_plugins(PicoParkPlugin::new(config, bridge))
        .run();
}
