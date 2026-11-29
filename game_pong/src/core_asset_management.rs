//! Loads the images of the pack of pong.

use fenrir_utils::asset_management::{Pack, load_surface_from_pack};

/// Loads an image of the pack and converts it to RGBA bytes.
///
/// Returns `None` when the pack does not hold the image or it is no image.
#[must_use]
pub(crate) fn load_surface_of_image_from_pack(
    file: &str,
    asset_pack: &Pack,
) -> Option<image::RgbaImage> {
    let surface_loaded = load_surface_from_pack(file, asset_pack)?;

    Some(surface_loaded.to_rgba8())
}
