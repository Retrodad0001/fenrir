//! The ball and the paddles of the field.

use fenrir_utils::types::{ICircle, IRect};
use glam::IVec2;

/// The ball.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Ball {
    /// Where the ball is.
    pub(crate) collider: ICircle,
    /// Where the ball moves to in this tick.
    pub(crate) collider_moved: ICircle,
    /// The velocity in world units per second.
    pub(crate) velocity: IVec2,
    /// The velocity of this tick.
    pub(crate) velocity_new: IVec2,
    /// The velocity after the bounces of this tick.
    pub(crate) velocity_bounced: IVec2,
    /// The speed in world units per second.
    pub(crate) current_speed: i32,
    /// The paddle the ball hits in this tick.
    pub(crate) paddle_hit: PaddleHitKind,
    /// The wall the ball hits in this tick.
    pub(crate) wall_hit: WallHitKind,
}

/// The paddle the ball hits.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum PaddleHitKind {
    /// No paddle.
    #[default]
    None,
    /// The paddle of the player.
    Player,
    /// The paddle of the ai.
    Ai,
}

/// The wall the ball hits.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum WallHitKind {
    /// No wall.
    #[default]
    None,
    /// The wall above the field.
    Above,
    /// The wall below the field.
    Below,
}

impl Ball {
    /// Creates a ball that moves with its velocity at its speed.
    ///
    /// # Panics
    ///
    /// Panics when the speed is negative.
    #[must_use]
    pub(crate) fn new(collider: ICircle, velocity: IVec2, speed_meter_per_sec: i32) -> Self {
        assert!(
            speed_meter_per_sec >= 0,
            "the speed of a ball is {speed_meter_per_sec}, which is negative"
        );

        Self {
            collider,
            collider_moved: collider,
            velocity,
            velocity_new: velocity,
            velocity_bounced: velocity,
            current_speed: speed_meter_per_sec,
            paddle_hit: PaddleHitKind::None,
            wall_hit: WallHitKind::None,
        }
    }
}

/// A paddle.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Paddle {
    /// Where the paddle is.
    pub(crate) collider: IRect,
    /// Where the paddle moves to in this tick.
    pub(crate) collider_moved: IRect,
    /// The velocity in world units per second.
    pub(crate) velocity: IVec2,
    /// The velocity of this tick.
    pub(crate) velocity_new: IVec2,
    /// The full speed in world units per second.
    pub(crate) speed: i32,
    /// How far the paddle ramped up to its full speed, in fixed point.
    pub(crate) ramp_progress: i32,
    /// The ramp progress of this tick.
    pub(crate) ramp_progress_new: i32,
    /// The direction the paddle moves in: -1 up, 1 down or 0.
    pub(crate) direction: i32,
}

impl Paddle {
    /// Creates a paddle that stands still.
    ///
    /// # Panics
    ///
    /// Panics when the speed or the ramp progress is negative.
    #[must_use]
    pub(crate) fn new(
        collider: IRect,
        velocity: IVec2,
        speed_meter_per_sec: i32,
        ramp_progress: i32,
    ) -> Self {
        assert!(
            speed_meter_per_sec >= 0 && ramp_progress >= 0,
            "the speed {speed_meter_per_sec} and the ramp progress {ramp_progress} of a paddle are not both 0 or more"
        );

        Self {
            collider,
            collider_moved: collider,
            velocity,
            velocity_new: velocity,
            speed: speed_meter_per_sec,
            ramp_progress,
            ramp_progress_new: ramp_progress,
            direction: 0,
        }
    }
}
