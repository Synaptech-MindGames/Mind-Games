use bevy::math::Vec2;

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

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LevelDefinition {
    pub name: &'static str,
    pub hint: &'static str,
    pub spawn_points: &'static [Vec2],
    pub platforms: &'static [PlatformDefinition],
    pub hazards: &'static [HazardDefinition],
    pub blink_gravity: bool,
    pub key: Vec2,
    pub goal: Vec2,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LevelValidationError {
    MissingName,
    MissingPlatforms,
    InvalidPlayerCount,
    NonFinitePosition,
    InvalidSize,
}

const FIRST_SPAWNS: [Vec2; 4] = [
    Vec2::new(-420.0, -165.0),
    Vec2::new(-365.0, -165.0),
    Vec2::new(-310.0, -165.0),
    Vec2::new(-255.0, -165.0),
];
const LEFT_SPAWNS: [Vec2; 4] = [
    Vec2::new(-440.0, -165.0),
    Vec2::new(-395.0, -165.0),
    Vec2::new(-350.0, -165.0),
    Vec2::new(-305.0, -165.0),
];

const FIRST_PLATFORMS: [PlatformDefinition; 4] = [
    platform(0.0, -225.0, 1000.0, 40.0),
    platform(-220.0, -120.0, 180.0, 20.0),
    platform(-40.0, -25.0, 160.0, 20.0),
    platform(210.0, -105.0, 170.0, 20.0),
];
const TANDEM_PLATFORMS: [PlatformDefinition; 3] = [
    platform(-310.0, -225.0, 380.0, 40.0),
    platform(310.0, -225.0, 380.0, 40.0),
    platform(0.0, -55.0, 150.0, 18.0),
];
const SWITCHBACK_PLATFORMS: [PlatformDefinition; 5] = [
    platform(0.0, -225.0, 1000.0, 40.0),
    platform(-235.0, -135.0, 150.0, 18.0),
    platform(-70.0, -75.0, 120.0, 18.0),
    platform(100.0, -75.0, 120.0, 18.0),
    platform(270.0, -135.0, 150.0, 18.0),
];
const BLINK_GRAVITY_PLATFORMS: [PlatformDefinition; 5] = [
    platform(0.0, -225.0, 1000.0, 40.0),
    platform(0.0, 245.0, 1000.0, 40.0),
    platform(-260.0, -60.0, 180.0, 18.0),
    platform(0.0, 80.0, 170.0, 18.0),
    platform(260.0, -60.0, 180.0, 18.0),
];
const NO_HAZARDS: [HazardDefinition; 0] = [];
const SWITCHBACK_HAZARDS: [HazardDefinition; 1] = [HazardDefinition {
    center: Vec2::new(0.0, -194.0),
    size: Vec2::new(120.0, 14.0),
}];

const fn platform(x: f32, y: f32, width: f32, height: f32) -> PlatformDefinition {
    PlatformDefinition {
        center: Vec2::new(x, y),
        size: Vec2::new(width, height),
    }
}

pub const LEVELS: &[LevelDefinition] = &[
    LevelDefinition {
        name: "First Steps",
        hint: "Climb the platforms, find the key, and regroup at the exit.",
        spawn_points: &FIRST_SPAWNS,
        platforms: &FIRST_PLATFORMS,
        hazards: &NO_HAZARDS,
        blink_gravity: false,
        key: Vec2::new(-40.0, 10.0),
        goal: Vec2::new(420.0, -155.0),
    },
    LevelDefinition {
        name: "Tandem Rise",
        hint: "The high key ledge rewards standing on a teammate.",
        spawn_points: &LEFT_SPAWNS,
        platforms: &TANDEM_PLATFORMS,
        hazards: &NO_HAZARDS,
        blink_gravity: false,
        key: Vec2::new(0.0, -22.0),
        goal: Vec2::new(420.0, -155.0),
    },
    LevelDefinition {
        name: "Switchback",
        hint: "Cross the spike strip, collect the key, then meet at the exit.",
        spawn_points: &LEFT_SPAWNS,
        platforms: &SWITCHBACK_PLATFORMS,
        hazards: &SWITCHBACK_HAZARDS,
        blink_gravity: false,
        key: Vec2::new(100.0, -38.0),
        goal: Vec2::new(420.0, -155.0),
    },
    LevelDefinition {
        name: "Blink Reversal",
        hint: "In connected BCI mode, each accepted jump/blink task action flips gravity; otherwise the switch is locked.",
        spawn_points: &LEFT_SPAWNS,
        platforms: &BLINK_GRAVITY_PLATFORMS,
        hazards: &NO_HAZARDS,
        blink_gravity: true,
        key: Vec2::new(0.0, 202.0),
        goal: Vec2::new(420.0, -155.0),
    },
];

impl LevelDefinition {
    pub fn validate(&self) -> Result<(), LevelValidationError> {
        if self.name.trim().is_empty() {
            return Err(LevelValidationError::MissingName);
        }
        if self.platforms.is_empty() {
            return Err(LevelValidationError::MissingPlatforms);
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

fn is_finite(point: Vec2) -> bool {
    point.x.is_finite() && point.y.is_finite()
}

fn valid_size(size: Vec2) -> bool {
    is_finite(size) && size.x > 0.0 && size.y > 0.0
}

pub fn player_spawn(level: &LevelDefinition, slot: u8) -> Vec2 {
    let spawn_count = level.spawn_points.len();
    if spawn_count == 0 {
        return Vec2::ZERO;
    }
    let spawn = level.spawn_points[usize::from(slot) % spawn_count];
    let tier = usize::from(slot) / spawn_count;
    Vec2::new(spawn.x, spawn.y + tier as f32 * 50.0)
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
    fn every_authored_level_has_valid_geometry_and_four_spawns() {
        assert_eq!(LEVELS.len(), 4);
        for level in LEVELS {
            assert_eq!(level.validate(), Ok(()), "invalid level: {}", level.name);
            assert_eq!(level.spawn_points.len(), 4);
        }
    }

    #[test]
    fn levels_have_distinct_layouts_and_objectives() {
        assert_ne!(LEVELS[0].platforms, LEVELS[1].platforms);
        assert_ne!(LEVELS[1].platforms, LEVELS[2].platforms);
        assert_ne!(LEVELS[2].platforms, LEVELS[3].platforms);
        assert_eq!(LEVELS[2].hazards.len(), 1);
        assert!(LEVELS[0].hint.contains("key"));
        assert!(LEVELS[3].blink_gravity);
        assert!(LEVELS[..3].iter().all(|level| !level.blink_gravity));
    }

    #[test]
    fn player_spawns_cycle_and_stack_excess_players_safely() {
        assert_eq!(player_spawn(&LEVELS[0], 0), FIRST_SPAWNS[0]);
        assert_eq!(player_spawn(&LEVELS[0], 3), FIRST_SPAWNS[3]);
        assert_eq!(
            player_spawn(&LEVELS[0], 4),
            Vec2::new(FIRST_SPAWNS[0].x, -115.0)
        );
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
            Vec2::new(10.0, 0.0),
            Vec2::splat(10.0)
        ));
    }

    #[test]
    fn validation_rejects_missing_geometry_and_invalid_dimensions() {
        let missing_platforms = LevelDefinition {
            platforms: &[],
            ..LEVELS[0]
        };
        assert_eq!(
            missing_platforms.validate(),
            Err(LevelValidationError::MissingPlatforms)
        );

        let invalid_level = LevelDefinition {
            platforms: &INVALID_SIZE,
            ..LEVELS[0]
        };
        assert_eq!(
            invalid_level.validate(),
            Err(LevelValidationError::InvalidSize)
        );

        let no_spawns = LevelDefinition {
            spawn_points: &[],
            ..LEVELS[0]
        };
        assert_eq!(
            no_spawns.validate(),
            Err(LevelValidationError::InvalidPlayerCount)
        );
        assert_eq!(player_spawn(&no_spawns, 0), Vec2::ZERO);

        let non_finite_level = LevelDefinition {
            spawn_points: &NON_FINITE_SPAWNS,
            ..LEVELS[0]
        };
        assert_eq!(
            non_finite_level.validate(),
            Err(LevelValidationError::NonFinitePosition)
        );
    }
}
