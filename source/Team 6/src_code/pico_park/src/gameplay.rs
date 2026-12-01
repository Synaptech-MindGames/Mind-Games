use bevy::math::Vec2;

pub const KEY_PICKUP_RADIUS: f32 = 38.0;
pub const GOAL_RADIUS: f32 = 58.0;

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
