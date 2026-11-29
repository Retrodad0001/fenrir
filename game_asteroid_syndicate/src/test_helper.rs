//! The helpers the tests of asteroid syndicate share.

use fenrir_utils::graphics::{FRAME_FORMAT, Gpu};
use fenrir_utils::test_helpers::{
    Snapshot, calculate_rect_in_image_by_rect_projection, download_texture_into_a_snapshot,
    is_any_pixel_rect_different_from_background_by_difference, read_pixel_image_by_place,
};
use fenrir_utils::types::FRect;
use glam::IVec2;

/// The title the log of the tests carries.
pub(crate) const TITLE_LOG_OF_THE_TESTS: &str = "asteroid_syndicate_tests";

/// Returns whether a rectangle of the projection holds a pixel that differs from the background.
#[must_use]
pub(crate) fn is_rect_projection_on_snapshot(
    snapshot: &Snapshot,
    rect_projection: FRect,
    background: [u8; 4],
    projection_size: IVec2,
) -> bool {
    let rect_image =
        calculate_rect_in_image_by_rect_projection(rect_projection, snapshot.size, projection_size);

    const CURRENT_DIFFERENCE_AT_LEAST: i32 = 8;
    is_any_pixel_rect_different_from_background_by_difference(
        &snapshot.pixels,
        snapshot.size,
        rect_image,
        background,
        CURRENT_DIFFERENCE_AT_LEAST,
    )
}

/// Returns the color of the top left corner of a snapshot, which is the background.
#[must_use]
pub(crate) fn read_background_of_snapshot(snapshot: &Snapshot) -> [u8; 4] {
    const CURRENT_CORNER_BACKGROUND: IVec2 = IVec2::new(0, 0);
    read_pixel_image_by_place(&snapshot.pixels, snapshot.size, CURRENT_CORNER_BACKGROUND)
}

/// Reads the final frame texture back from the GPU, as the window shows it.
#[must_use]
pub(crate) fn read_snapshot_output(
    output_texture: Option<&wgpu::Texture>,
    frame_size: IVec2,
    gpu_device: &Gpu,
) -> Option<Snapshot> {
    download_texture_into_a_snapshot(FRAME_FORMAT, gpu_device, output_texture?, frame_size)
}
