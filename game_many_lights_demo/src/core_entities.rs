//! The lights and the walls of the cave.

use fenrir_utils::types::IRect;
use glam::IVec2;

/// A light that moves through the cave and bounces off the walls and the other lights.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Light {
    /// Where the light is.
    pub(crate) collider: IRect,
    /// Where the light moves to in this tick.
    pub(crate) collider_moved: IRect,
    /// Where the light is after the bounces of this tick.
    pub(crate) collider_bounced: IRect,
    /// The velocity in world units per second.
    pub(crate) velocity: IVec2,
    /// The velocity after the bounces of this tick.
    pub(crate) velocity_bounced: IVec2,
    /// How far the light reaches in pixels.
    pub(crate) reach: i32,
}

impl Light {
    /// Creates a light at a place with a velocity that reaches a number of pixels.
    #[must_use]
    pub(crate) const fn new(collider: IRect, velocity: IVec2, reach: i32) -> Self {
        Self {
            collider,
            collider_moved: collider,
            collider_bounced: collider,
            velocity,
            velocity_bounced: velocity,
            reach,
        }
    }
}

/// A wall of the cave: an edge wall that stays, or an inner wall that moves up and down.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Wall {
    /// Where the wall is.
    pub(crate) collider: IRect,
    /// Where an inner wall started, from which it moves up and down.
    pub(crate) start_y: i32,
    /// Where an inner wall heads.
    pub(crate) direction: WallDirectionKind,
}

impl Wall {
    /// Creates a wall at a place.
    #[must_use]
    pub(crate) const fn new(collider: IRect) -> Self {
        Self {
            collider,
            start_y: 0,
            direction: WallDirectionKind::Up,
        }
    }
}

/// Where an inner wall heads, as the sign of its moves on the y axis.
#[repr(i32)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum WallDirectionKind {
    /// The wall moves up.
    #[default]
    Up = -1,
    /// The wall moves down.
    Down = 1,
}
