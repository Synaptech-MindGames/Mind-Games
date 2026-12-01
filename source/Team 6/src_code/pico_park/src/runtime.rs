use crate::bridge::{BciControlState, InterfaceBridge, update_interface};
use crate::gameplay::{
    JumpAssistState, advance_platformer_motor, all_players_reached_goal, can_pick_up_key,
    horizontal_direction,
};
use crate::levels::{HazardDefinition, LEVELS, LevelDefinition, player_spawn, rectangles_overlap};
use avian2d::prelude::*;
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
struct ModeMenu;

#[derive(Component)]
struct ModeButton(InputMode);

#[derive(Resource, Default)]
struct ModeSelection(Option<InputMode>);

#[derive(Resource, Default)]
struct GameProgress {
    started: bool,
    key_collected: bool,
    won: bool,
    level_index: usize,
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
            .init_resource::<ModeSelection>()
            .add_plugins(InputManagerPlugin::<GameAction>::default())
            .add_observer(on_mode_button_activate)
            .add_systems(Startup, setup_game)
            .add_systems(FixedUpdate, apply_player_motor)
            .add_systems(
                Update,
                (
                    update_interface,
                    choose_mode_with_keyboard,
                    apply_mode_selection,
                    update_mode_menu,
                    update_mode_button_styles,
                    refresh_grounded,
                    apply_player_input,
                    respawn_fallen_players,
                    restart_game,
                    collect_key,
                    check_goal,
                    advance_level,
                    update_hud,
                )
                    .chain(),
            );
    }
}

fn setup_game(mut commands: Commands, config: Res<GameConfig>, mut progress: ResMut<GameProgress>) {
    progress.started = config.headless;
    progress.level_index = 0;
    if !config.headless {
        commands.spawn(Camera2d);
    }

    let level = &LEVELS[progress.level_index];
    spawn_level(&mut commands, level, config.headless);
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
            entity.insert(Sprite::from_color(color, PLAYER_SIZE));
        }
    }

    if !config.headless {
        commands.spawn((
            Text2d::new("MINDGAMES CO-OP PARK"),
            TextFont {
                font_size: FontSize::Px(23.0),
                ..default()
            },
            Transform::from_xyz(-460.0, 270.0, 5.0),
            HudText,
        ));
        spawn_mode_menu(&mut commands);
    }
}

fn spawn_level(commands: &mut Commands, level: &LevelDefinition, headless: bool) {
    for platform in level.platforms {
        spawn_platform(commands, platform.center, platform.size, headless);
    }
    for hazard in level.hazards {
        spawn_hazard(commands, *hazard, headless);
    }

    let mut key = commands.spawn((
        LevelObject,
        KeyItem,
        Visibility::Inherited,
        Transform::from_xyz(level.key.x, level.key.y, 1.0),
    ));
    if !headless {
        key.insert(Sprite::from_color(
            Color::srgb(1.0, 0.78, 0.15),
            Vec2::new(22.0, 28.0),
        ));
    }

    let mut door = commands.spawn((
        LevelObject,
        GoalDoor,
        Transform::from_xyz(level.goal.x, level.goal.y, 0.0),
    ));
    if !headless {
        door.insert(Sprite::from_color(
            Color::srgb(0.75, 0.24, 0.34),
            Vec2::new(74.0, 102.0),
        ));
        commands.spawn((
            LevelObject,
            Text2d::new("EXIT"),
            TextFont {
                font_size: FontSize::Px(19.0),
                ..default()
            },
            Transform::from_xyz(level.goal.x, level.goal.y + 3.0, 3.0),
        ));
    }
}

fn spawn_hazard(commands: &mut Commands, hazard: HazardDefinition, headless: bool) {
    let mut entity = commands.spawn((
        LevelObject,
        Hazard { size: hazard.size },
        RigidBody::Static,
        Collider::rectangle(hazard.size.x, hazard.size.y),
        Sensor,
        Transform::from_xyz(hazard.center.x, hazard.center.y, 0.5),
    ));
    if !headless {
        entity.insert(Sprite::from_color(
            Color::srgb(0.88, 0.20, 0.30),
            hazard.size,
        ));
    }
}

fn spawn_mode_menu(commands: &mut Commands) {
    commands
        .spawn((
            Node {
                width: percent(100),
                height: percent(100),
                align_items: AlignItems::Center,
                justify_content: JustifyContent::Center,
                ..default()
            },
            BackgroundColor(Color::srgba(0.035, 0.045, 0.065, 0.96)),
            ModeMenu,
            ZIndex(10),
        ))
        .with_children(|parent| {
            parent
                .spawn((
                    Node {
                        width: px(620),
                        max_width: percent(90),
                        flex_direction: FlexDirection::Column,
                        align_items: AlignItems::Center,
                        row_gap: px(14),
                        padding: UiRect::all(px(28)),
                        border_radius: BorderRadius::all(px(16)),
                        ..default()
                    },
                    BackgroundColor(Color::srgb(0.10, 0.13, 0.18)),
                ))
                .with_children(|panel| {
                    panel.spawn((
                        Text::new("PICO PARK"),
                        TextFont {
                            font_size: FontSize::Px(38.0),
                            ..default()
                        },
                        TextColor(Color::srgb(0.95, 0.97, 1.0)),
                    ));
                    panel.spawn((
                        Text::new("Choose how you want to play"),
                        TextFont {
                            font_size: FontSize::Px(22.0),
                            ..default()
                        },
                        TextLayout::justify(Justify::Center),
                        TextColor(Color::srgb(0.68, 0.75, 0.84)),
                        Node {
                            width: percent(100),
                            ..default()
                        },
                    ));
                    spawn_mode_button(panel, InputMode::Keyboard, "Keyboard (K)");
                    spawn_mode_button(panel, InputMode::Bci, "BCI controls (B)");
                    panel.spawn((
                        Text::new(
                            "Hand tracking is not available yet.\nBCI needs configured task actions; otherwise player 1 stays neutral.",
                        ),
                        TextFont {
                            font_size: FontSize::Px(16.0),
                            ..default()
                        },
                        TextLayout::justify(Justify::Center),
                        TextColor(Color::srgb(0.56, 0.63, 0.72)),
                        Node {
                            width: percent(100),
                            ..default()
                        },
                    ));
                    panel.spawn((
                        Text::new("Keyboard controls: P1 A/D + Space | P2 arrows + Right Shift"),
                        TextFont {
                            font_size: FontSize::Px(15.0),
                            ..default()
                        },
                        TextLayout::justify(Justify::Center),
                        TextColor(Color::srgb(0.68, 0.75, 0.84)),
                        Node {
                            width: percent(100),
                            ..default()
                        },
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

fn spawn_platform(commands: &mut Commands, center: Vec2, size: Vec2, headless: bool) {
    let mut platform = commands.spawn((
        LevelObject,
        Platform,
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

fn refresh_grounded(mut players: Query<(Entity, &mut Grounded)>, collisions: Collisions) {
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
            .any(|normal| normal.dot(Vec2::Y) >= 0.55);
    }
}

fn apply_player_input(
    progress: Res<GameProgress>,
    mut bci: ResMut<BciControlState>,
    mut players: Query<(&Player, &ActionState<GameAction>, &mut PlayerInputState)>,
) {
    let bci_controls = bci.controls(Instant::now());
    for (player, actions, mut input) in &mut players {
        if !progress.started || progress.won {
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

fn apply_player_motor(
    time: Res<Time<Fixed>>,
    progress: Res<GameProgress>,
    mut players: Query<(
        &mut LinearVelocity,
        &mut Grounded,
        &mut PlayerMotorState,
        &mut PlayerInputState,
    )>,
) {
    let active = progress.started && !progress.won;
    for (mut velocity, mut grounded, mut motor, mut input) in &mut players {
        let jumped = advance_platformer_motor(
            &mut velocity.0,
            &mut motor.0,
            grounded.0,
            if active { input.direction } else { 0 },
            active && input.jump_pressed,
            active && input.jump_held,
            time.delta_secs(),
        );
        if jumped {
            grounded.0 = false;
        }
        input.jump_pressed = false;
    }
}

fn respawn_fallen_players(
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
    for (player, mut transform, mut velocity, mut grounded, mut motor, mut input) in &mut players {
        let hazard_collision = hazards.iter().any(|(hazard_transform, hazard)| {
            rectangles_overlap(
                transform.translation.truncate(),
                PLAYER_SIZE,
                hazard_transform.translation.truncate(),
                hazard.size,
            )
        });
        if transform.translation.y < -430.0 || hazard_collision {
            transform.translation.x = player.spawn.x;
            transform.translation.y = player.spawn.y;
            velocity.0 = Vec2::ZERO;
            grounded.0 = false;
            motor.0 = JumpAssistState::default();
            input.direction = 0;
            input.jump_pressed = false;
        }
    }
}

fn restart_game(
    keyboard: Res<ButtonInput<KeyCode>>,
    mut progress: ResMut<GameProgress>,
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
    if !progress.started || progress.key_collected || progress.won {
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
    if !progress.started {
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
    if !progress.started || !progress.won || !keyboard.just_pressed(KeyCode::KeyN) {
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
    }
    progress.level_index = next_index;
    progress.key_collected = false;
    progress.won = false;
    spawn_level(&mut commands, level, config.headless);
}

fn update_hud(
    config: Res<GameConfig>,
    bridge: Res<InterfaceBridge>,
    progress: Res<GameProgress>,
    mut hud: Query<&mut Text2d, With<HudText>>,
    mut previous_text: Local<String>,
) {
    if config.headless || !progress.started {
        return;
    }
    let level = &LEVELS[progress.level_index.min(LEVELS.len() - 1)];
    let level_title = format!(
        "LEVEL {}/{} · {}",
        progress.level_index + 1,
        LEVELS.len(),
        level.name
    );
    let controls = match config.input_mode {
        InputMode::Keyboard => "Keyboard · P1 A/D + Space · P2 Arrows + Right Shift",
        InputMode::Bci => "BCI player 1 · task actions only · P2 uses Arrows + Right Shift",
    };
    let objective = if progress.won && progress.level_index + 1 == LEVELS.len() {
        "ALL LEVELS COMPLETE! Press N to play again."
    } else if progress.won {
        "LEVEL CLEAR! Press N for the next level or R to replay."
    } else if progress.key_collected {
        "Key found · bring every player to the green exit."
    } else {
        "Find the key, then bring every player to the exit."
    };
    let input_status = if config.input_mode == InputMode::Bci {
        bridge.status()
    } else {
        "Keyboard controls selected."
    };
    let text = format!(
        "MINDGAMES CO-OP PARK\n{level_title}\n{}\n{controls}\n{objective}\n{input_status}\nR restarts · N next level",
        level.hint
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

pub fn run_game(player_count: u8, bridge: InterfaceBridge) {
    let config = GameConfig::new(player_count);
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
        app
    }

    #[test]
    fn startup_menu_offers_only_supported_control_modes() {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins)
            .insert_resource(GameConfig::new(2))
            .init_resource::<GameProgress>()
            .add_systems(Startup, setup_game);

        app.update();

        let world = app.world_mut();
        let mut menus = world.query_filtered::<Entity, With<ModeMenu>>();
        assert_eq!(menus.iter(world).count(), 1);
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
        let world = app.world_mut();
        let mut hazards = world.query_filtered::<Entity, With<Hazard>>();
        assert_eq!(hazards.iter(world).count(), 1);
    }
}
