//! The asteroids of the field.

use fenrir_utils::types::IRect;

/// A small asteroid.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct AsteroidSmall {
    /// Where the asteroid is.
    pub(crate) collider: IRect,
}

impl AsteroidSmall {
    /// Creates a small asteroid.
    #[must_use]
    pub(crate) const fn new(collider: IRect) -> Self {
        Self { collider }
    }
}
