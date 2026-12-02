use bevy::math::Vec2;

pub const KEY_PICKUP_RADIUS: f32 = 38.0;
pub const GOAL_RADIUS: f32 = 58.0;
pub const PLAYER_MAX_SPEED: f32 = 240.0;
pub const PLAYER_JUMP_SPEED: f32 = 455.0;
pub const NORMAL_GRAVITY: Vec2 = Vec2::new(0.0, -900.0);
const GROUND_ACCELERATION: f32 = 1_900.0;
const AIR_ACCELERATION: f32 = 850.0;
const GROUND_FRICTION: f32 = 2_100.0;
const AIR_FRICTION: f32 = 360.0;
const JUMP_BUFFER_SECONDS: f32 = 0.14;
const COYOTE_SECONDS: f32 = 0.10;
const JUMP_CUT_MULTIPLIER: f32 = 0.45;
const MAX_MOTOR_STEP_SECONDS: f32 = 1.0 / 30.0;

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct JumpAssistState {
    coyote_seconds: f32,
    jump_buffer_seconds: f32,
    jump_is_held: bool,
}

#[derive(Debug, Clone, Copy)]
pub struct PlatformerInput {
    pub grounded: bool,
    pub direction: i8,
    pub jump_pressed: bool,
    pub jump_held: bool,
    pub gravity: Vec2,
}

/// Advance deterministic platformer input and jump assistance by one physics step.
/// Gravity and collision response remain owned by Avian2D.
pub fn advance_platformer_motor(
    velocity: &mut Vec2,
    state: &mut JumpAssistState,
    grounded: bool,
    direction: i8,
    jump_pressed: bool,
    jump_held: bool,
    delta_seconds: f32,
) -> bool {
    advance_platformer_motor_with_gravity(
        velocity,
        state,
        PlatformerInput {
            grounded,
            direction,
            jump_pressed,
            jump_held,
            gravity: NORMAL_GRAVITY,
        },
        delta_seconds,
    )
}

/// Advance movement relative to the active gravity direction.
pub fn advance_platformer_motor_with_gravity(
    velocity: &mut Vec2,
    state: &mut JumpAssistState,
    input: PlatformerInput,
    delta_seconds: f32,
) -> bool {
    if !delta_seconds.is_finite() || delta_seconds <= 0.0 {
        return false;
    }
    let delta_seconds = delta_seconds.min(MAX_MOTOR_STEP_SECONDS);
    let direction = input.direction.clamp(-1, 1);
    let gravity_sign = if input.gravity.y.is_finite() && input.gravity.y != 0.0 {
        input.gravity.y.signum()
    } else {
        -1.0
    };
    let against_gravity = velocity.y * gravity_sign < 0.0;

    state.coyote_seconds = if input.grounded {
        COYOTE_SECONDS
    } else {
        (state.coyote_seconds - delta_seconds).max(0.0)
    };
    state.jump_buffer_seconds = if input.jump_pressed {
        JUMP_BUFFER_SECONDS
    } else {
        (state.jump_buffer_seconds - delta_seconds).max(0.0)
    };

    let jumped = state.jump_buffer_seconds > 0.0 && state.coyote_seconds > 0.0;
    if jumped {
        velocity.y = -gravity_sign * PLAYER_JUMP_SPEED;
        state.jump_buffer_seconds = 0.0;
        state.coyote_seconds = 0.0;
        state.jump_is_held = true;
    } else if state.jump_is_held && !input.jump_held && against_gravity {
        velocity.y *= JUMP_CUT_MULTIPLIER;
        state.jump_is_held = false;
    }
    if velocity.y * gravity_sign >= 0.0 {
        state.jump_is_held = false;
    }

    let target_speed = f32::from(direction) * PLAYER_MAX_SPEED;
    let (acceleration, friction) = if input.grounded {
        (GROUND_ACCELERATION, GROUND_FRICTION)
    } else {
        (AIR_ACCELERATION, AIR_FRICTION)
    };
    let max_change = if direction == 0 {
        friction * delta_seconds
    } else {
        acceleration * delta_seconds
    };
    velocity.x = move_towards(velocity.x, target_speed, max_change);
    jumped
}

fn move_towards(current: f32, target: f32, max_change: f32) -> f32 {
    if current < target {
        (current + max_change).min(target)
    } else {
        (current - max_change).max(target)
    }
}

pub fn horizontal_direction(left: bool, right: bool) -> i8 {
    right as i8 - left as i8
}

pub fn can_pick_up_key(player: Vec2, key: Vec2) -> bool {
    player.distance_squared(key) <= KEY_PICKUP_RADIUS * KEY_PICKUP_RADIUS
}

pub fn all_players_reached_goal(players: &[Vec2], goal: Vec2, key_collected: bool) -> bool {
    key_collected
        && !players.is_empty()
        && players
            .iter()
            .all(|player| player.distance_squared(goal) <= GOAL_RADIUS * GOAL_RADIUS)
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::{prop_assert, prop_assert_eq};

    #[test]
    fn opposing_direction_inputs_cancel() {
        assert_eq!(horizontal_direction(true, false), -1);
        assert_eq!(horizontal_direction(false, true), 1);
        assert_eq!(horizontal_direction(false, false), 0);
        assert_eq!(horizontal_direction(true, true), 0);
    }

    #[test]
    fn key_pickup_uses_a_bounded_radius() {
        assert!(can_pick_up_key(Vec2::ZERO, Vec2::new(38.0, 0.0)));
        assert!(!can_pick_up_key(Vec2::ZERO, Vec2::new(38.1, 0.0)));
    }

    proptest::proptest! {
        #[test]
        fn horizontal_direction_is_bounded_and_cancels_equal_inputs(left: bool, right: bool) {
            let direction = horizontal_direction(left, right);
            prop_assert!((-1..=1).contains(&direction));
            prop_assert_eq!(direction, right as i8 - left as i8);
        }
    }

    #[test]
    fn movement_accelerates_to_a_speed_cap_and_brakes_on_the_ground() {
        let mut velocity = Vec2::ZERO;
        let mut state = JumpAssistState::default();
        for _ in 0..30 {
            advance_platformer_motor(&mut velocity, &mut state, true, 1, false, false, 1.0 / 60.0);
        }
        assert_eq!(velocity.x, PLAYER_MAX_SPEED);

        for _ in 0..30 {
            advance_platformer_motor(&mut velocity, &mut state, true, 0, false, false, 1.0 / 60.0);
        }
        assert_eq!(velocity.x, 0.0);
    }

    #[test]
    fn air_control_is_weaker_and_air_friction_preserves_more_momentum() {
        let mut grounded_velocity = Vec2::ZERO;
        let mut air_velocity = Vec2::ZERO;
        advance_platformer_motor(
            &mut grounded_velocity,
            &mut JumpAssistState::default(),
            true,
            1,
            false,
            false,
            1.0 / 60.0,
        );
        advance_platformer_motor(
            &mut air_velocity,
            &mut JumpAssistState::default(),
            false,
            1,
            false,
            false,
            1.0 / 60.0,
        );
        assert!(grounded_velocity.x > air_velocity.x);

        let mut grounded_velocity = Vec2::new(100.0, 0.0);
        let mut air_velocity = grounded_velocity;
        advance_platformer_motor(
            &mut grounded_velocity,
            &mut JumpAssistState::default(),
            true,
            0,
            false,
            false,
            1.0 / 60.0,
        );
        advance_platformer_motor(
            &mut air_velocity,
            &mut JumpAssistState::default(),
            false,
            0,
            false,
            false,
            1.0 / 60.0,
        );
        assert!(air_velocity.x > grounded_velocity.x);
    }

    #[test]
    fn buffered_jump_triggers_when_landing() {
        let mut velocity = Vec2::ZERO;
        let mut state = JumpAssistState::default();
        assert!(!advance_platformer_motor(
            &mut velocity,
            &mut state,
            false,
            0,
            true,
            true,
            1.0 / 60.0,
        ));
        assert!(advance_platformer_motor(
            &mut velocity,
            &mut state,
            true,
            0,
            false,
            true,
            1.0 / 60.0,
        ));
        assert_eq!(velocity.y, PLAYER_JUMP_SPEED);
    }

    #[test]
    fn coyote_jump_and_variable_jump_height_work() {
        let mut velocity = Vec2::ZERO;
        let mut state = JumpAssistState::default();
        advance_platformer_motor(&mut velocity, &mut state, true, 0, false, false, 1.0 / 60.0);
        assert!(advance_platformer_motor(
            &mut velocity,
            &mut state,
            false,
            0,
            true,
            true,
            1.0 / 60.0,
        ));
        assert_eq!(velocity.y, PLAYER_JUMP_SPEED);

        advance_platformer_motor(&mut velocity, &mut state, false, 0, false, true, 1.0 / 60.0);
        assert_eq!(velocity.y, PLAYER_JUMP_SPEED);
        advance_platformer_motor(
            &mut velocity,
            &mut state,
            false,
            0,
            false,
            false,
            1.0 / 60.0,
        );
        assert_eq!(velocity.y, PLAYER_JUMP_SPEED * JUMP_CUT_MULTIPLIER);
    }

    #[test]
    fn jump_assistance_reverses_with_gravity_and_keeps_variable_height() {
        let mut velocity = Vec2::ZERO;
        let mut state = JumpAssistState::default();
        let gravity = Vec2::Y * 900.0;
        assert!(advance_platformer_motor_with_gravity(
            &mut velocity,
            &mut state,
            PlatformerInput {
                grounded: true,
                direction: 0,
                jump_pressed: true,
                jump_held: true,
                gravity,
            },
            1.0 / 60.0,
        ));
        assert_eq!(velocity.y, -PLAYER_JUMP_SPEED);

        advance_platformer_motor_with_gravity(
            &mut velocity,
            &mut state,
            PlatformerInput {
                grounded: false,
                direction: 0,
                jump_pressed: false,
                jump_held: false,
                gravity,
            },
            1.0 / 60.0,
        );
        assert_eq!(velocity.y, -PLAYER_JUMP_SPEED * JUMP_CUT_MULTIPLIER);
    }

    #[test]
    fn invalid_motor_steps_do_not_change_velocity() {
        let mut velocity = Vec2::new(12.0, 34.0);
        let mut state = JumpAssistState::default();
        assert!(!advance_platformer_motor(
            &mut velocity,
            &mut state,
            true,
            1,
            true,
            true,
            f32::NAN,
        ));
        assert_eq!(velocity, Vec2::new(12.0, 34.0));
    }

    #[test]
    fn exit_requires_the_key_and_every_active_player() {
        let goal = Vec2::ZERO;
        assert!(!all_players_reached_goal(&[], goal, true));
        assert!(!all_players_reached_goal(&[goal], goal, false));
        assert!(!all_players_reached_goal(
            &[goal, Vec2::new(100.0, 0.0)],
            goal,
            true
        ));
        assert!(all_players_reached_goal(
            &[goal, Vec2::new(10.0, 0.0)],
            goal,
            true
        ));
    }
}
