use glam::IVec2;

use super::{
    are_images_same_within_difference, calculate_rect_in_image_by_rect_projection,
    is_any_pixel_rect_different_from_background_by_difference,
    is_color_different_from_background_by_difference, read_pixel_image_by_place,
};
use crate::types::{FRect, IRect};

#[test]
fn given_rect_in_projection_when_it_is_scaled_to_image_then_it_has_size_in_image() {
    const CURRENT_IMAGE_SIZE: IVec2 = IVec2::new(200, 200);
    const CURRENT_PROJECTION_SIZE: IVec2 = IVec2::new(100, 100);
    const CURRENT_RECT_PROJECTION: FRect = FRect {
        x: 10.0,
        y: 10.0,
        w: 20.0,
        h: 20.0,
    };
    let rect_in_image = calculate_rect_in_image_by_rect_projection(
        CURRENT_RECT_PROJECTION,
        CURRENT_IMAGE_SIZE,
        CURRENT_PROJECTION_SIZE,
    );

    const EXPECTED_RECT_IN_IMAGE: IRect = IRect {
        x: 20,
        y: 20,
        w: 40,
        h: 40,
    };
    assert_eq!(
        rect_in_image, EXPECTED_RECT_IN_IMAGE,
        "the rect in the image should be {EXPECTED_RECT_IN_IMAGE:?}, it is {rect_in_image:?}"
    );
}

#[test]
fn given_rect_holding_colored_pixel_when_compared_with_black_background_then_it_differs() {
    let current_pixels: [[u8; 4]; 4] = [
        [0, 0, 0, 255],
        [0, 0, 0, 255],
        [0, 0, 0, 255],
        [255, 0, 0, 255],
    ];

    const CURRENT_IMAGE_SIZE: IVec2 = IVec2::new(2, 2);
    const CURRENT_BACKGROUND: [u8; 4] = [0, 0, 0, 255];
    const CURRENT_DIFFERENCE_AT_LEAST: i32 = 8;
    const CURRENT_RECT_IN_IMAGE: IRect = IRect {
        x: 0,
        y: 0,
        w: 2,
        h: 2,
    };
    let different = is_any_pixel_rect_different_from_background_by_difference(
        current_pixels.as_flattened(),
        CURRENT_IMAGE_SIZE,
        CURRENT_RECT_IN_IMAGE,
        CURRENT_BACKGROUND,
        CURRENT_DIFFERENCE_AT_LEAST,
    );

    const EXPECTED_DIFFERENT: bool = true;
    assert_eq!(
        different, EXPECTED_DIFFERENT,
        "that a pixel of the rect differs from the background should be {EXPECTED_DIFFERENT}, it is {different}"
    );
}

#[test]
fn given_red_color_when_compared_with_black_background_then_it_differs() {
    const CURRENT_BACKGROUND: [u8; 4] = [0, 0, 0, 255];
    const CURRENT_COLOR: [u8; 4] = [255, 0, 0, 255];
    const CURRENT_DIFFERENCE_AT_LEAST: i32 = 8;
    let different = is_color_different_from_background_by_difference(
        CURRENT_COLOR,
        CURRENT_BACKGROUND,
        CURRENT_DIFFERENCE_AT_LEAST,
    );

    const EXPECTED_DIFFERENT: bool = true;
    assert_eq!(
        different, EXPECTED_DIFFERENT,
        "that the red color differs from the black background should be {EXPECTED_DIFFERENT}, it is {different}"
    );
}

#[test]
fn given_color_within_difference_when_compared_with_background_then_it_does_not_differ() {
    const CURRENT_BACKGROUND: [u8; 4] = [0, 0, 0, 255];
    const CURRENT_COLOR: [u8; 4] = [4, 4, 4, 255];
    const CURRENT_DIFFERENCE_AT_LEAST: i32 = 8;
    let different = is_color_different_from_background_by_difference(
        CURRENT_COLOR,
        CURRENT_BACKGROUND,
        CURRENT_DIFFERENCE_AT_LEAST,
    );

    const EXPECTED_DIFFERENT: bool = false;
    assert_eq!(
        different, EXPECTED_DIFFERENT,
        "that a color within the difference differs from the background should be {EXPECTED_DIFFERENT}, it is {different}"
    );
}

#[test]
fn given_two_images_that_differ_in_one_pixel_when_compared_then_they_are_not_same() {
    let current_pixels: [[u8; 4]; 2] = [[255, 0, 0, 255], [0, 255, 0, 255]];
    let current_pixels_other: [[u8; 4]; 2] = [[255, 0, 0, 255], [0, 0, 255, 255]];

    const CURRENT_SIZE: IVec2 = IVec2::new(2, 1);
    const CURRENT_DIFFERENCE_AT_LEAST: i32 = 8;
    let same = are_images_same_within_difference(
        current_pixels.as_flattened(),
        CURRENT_SIZE,
        current_pixels_other.as_flattened(),
        CURRENT_SIZE,
        CURRENT_DIFFERENCE_AT_LEAST,
    );

    const EXPECTED_SAME: bool = false;
    assert_eq!(
        same, EXPECTED_SAME,
        "that two images that differ in one pixel are the same should be {EXPECTED_SAME}, it is {same}"
    );
}

#[test]
fn given_there_is_an_image_with_a_color_at_place_when_pixel_is_read_there_then_it_is_that_color() {
    let current_pixels: [[u8; 4]; 2] = [[0, 0, 0, 255], [10, 20, 30, 255]];

    const CURRENT_IMAGE_SIZE: IVec2 = IVec2::new(2, 1);
    const CURRENT_PLACE: IVec2 = IVec2::new(1, 0);
    let pixel = read_pixel_image_by_place(
        current_pixels.as_flattened(),
        CURRENT_IMAGE_SIZE,
        CURRENT_PLACE,
    );
    let [_, expected_pixel] = current_pixels;
    assert_eq!(
        pixel, expected_pixel,
        "the pixel read at the place should be {expected_pixel:?}, it is {pixel:?}"
    );
}

#[test]
fn given_there_is_an_image_with_a_color_at_last_place_when_pixel_is_read_there_then_it_is_that_color()
 {
    let current_pixels: [[u8; 4]; 4] = [
        [0, 0, 0, 255],
        [0, 0, 0, 255],
        [0, 0, 0, 255],
        [40, 50, 60, 255],
    ];

    const CURRENT_IMAGE_SIZE: IVec2 = IVec2::new(2, 2);
    const CURRENT_PLACE: IVec2 = IVec2::new(1, 1);
    let pixel = read_pixel_image_by_place(
        current_pixels.as_flattened(),
        CURRENT_IMAGE_SIZE,
        CURRENT_PLACE,
    );
    let [_, _, _, expected_pixel] = current_pixels;
    assert_eq!(
        pixel, expected_pixel,
        "the pixel read at the last place should be {expected_pixel:?}, it is {pixel:?}"
    );
}

#[test]
fn given_image_when_pixel_is_read_on_its_right_edge_then_pixel_is_empty() {
    let current_pixels: [[u8; 4]; 2] = [[10, 20, 30, 255], [40, 50, 60, 255]];

    const CURRENT_IMAGE_SIZE: IVec2 = IVec2::new(2, 1);
    const CURRENT_PLACE: IVec2 = IVec2::new(2, 0);
    let pixel = read_pixel_image_by_place(
        current_pixels.as_flattened(),
        CURRENT_IMAGE_SIZE,
        CURRENT_PLACE,
    );

    const EXPECTED_PIXEL: [u8; 4] = [0, 0, 0, 0];
    assert_eq!(
        pixel, EXPECTED_PIXEL,
        "the pixel read on the right edge of the image should be {EXPECTED_PIXEL:?}, it is {pixel:?}"
    );
}

#[test]
fn given_rect_of_only_background_pixels_when_compared_with_background_then_it_does_not_differ() {
    let current_pixels: [[u8; 4]; 4] = [
        [0, 0, 0, 255],
        [0, 0, 0, 255],
        [0, 0, 0, 255],
        [0, 0, 0, 255],
    ];

    const CURRENT_IMAGE_SIZE: IVec2 = IVec2::new(2, 2);
    const CURRENT_BACKGROUND: [u8; 4] = [0, 0, 0, 255];
    const CURRENT_DIFFERENCE_AT_LEAST: i32 = 8;
    const CURRENT_RECT_IN_IMAGE: IRect = IRect {
        x: 0,
        y: 0,
        w: 2,
        h: 2,
    };
    let different = is_any_pixel_rect_different_from_background_by_difference(
        current_pixels.as_flattened(),
        CURRENT_IMAGE_SIZE,
        CURRENT_RECT_IN_IMAGE,
        CURRENT_BACKGROUND,
        CURRENT_DIFFERENCE_AT_LEAST,
    );

    const EXPECTED_DIFFERENT: bool = false;
    assert_eq!(
        different, EXPECTED_DIFFERENT,
        "that a rect of only background pixels differs from the background should be {EXPECTED_DIFFERENT}, it is {different}"
    );
}

#[test]
fn given_rect_past_edge_of_projection_when_it_is_scaled_to_image_then_it_is_cut_at_edge_of_image() {
    const CURRENT_IMAGE_SIZE: IVec2 = IVec2::new(200, 200);
    const CURRENT_PROJECTION_SIZE: IVec2 = IVec2::new(100, 100);
    const CURRENT_RECT_PROJECTION: FRect = FRect {
        x: 80.0,
        y: 80.0,
        w: 40.0,
        h: 40.0,
    };
    let rect_in_image = calculate_rect_in_image_by_rect_projection(
        CURRENT_RECT_PROJECTION,
        CURRENT_IMAGE_SIZE,
        CURRENT_PROJECTION_SIZE,
    );

    const EXPECTED_RECT_IN_IMAGE: IRect = IRect {
        x: 160,
        y: 160,
        w: 40,
        h: 40,
    };
    assert_eq!(
        rect_in_image, EXPECTED_RECT_IN_IMAGE,
        "the rect past the edge of the projection should be cut to {EXPECTED_RECT_IN_IMAGE:?}, it is {rect_in_image:?}"
    );
}

#[test]
fn given_rect_reaching_past_edge_of_image_when_compared_with_background_then_it_does_not_differ() {
    let current_pixels: [[u8; 4]; 4] = [
        [0, 0, 0, 255],
        [0, 0, 0, 255],
        [0, 0, 0, 255],
        [255, 0, 0, 255],
    ];

    const CURRENT_IMAGE_SIZE: IVec2 = IVec2::new(2, 2);
    const CURRENT_BACKGROUND: [u8; 4] = [0, 0, 0, 255];
    const CURRENT_DIFFERENCE_AT_LEAST: i32 = 8;
    const CURRENT_RECT_IN_IMAGE: IRect = IRect {
        x: 1,
        y: 1,
        w: 2,
        h: 2,
    };
    let different = is_any_pixel_rect_different_from_background_by_difference(
        current_pixels.as_flattened(),
        CURRENT_IMAGE_SIZE,
        CURRENT_RECT_IN_IMAGE,
        CURRENT_BACKGROUND,
        CURRENT_DIFFERENCE_AT_LEAST,
    );

    const EXPECTED_DIFFERENT: bool = false;
    assert_eq!(
        different, EXPECTED_DIFFERENT,
        "that a rect reaching past the edge of the image differs from the background should be {EXPECTED_DIFFERENT}, it is {different}"
    );
}

#[test]
fn given_two_images_with_same_pixels_when_compared_then_they_are_same() {
    let current_pixels: [[u8; 4]; 2] = [[255, 0, 0, 255], [0, 255, 0, 255]];
    let current_pixels_other = current_pixels;

    const CURRENT_SIZE: IVec2 = IVec2::new(2, 1);
    const CURRENT_DIFFERENCE_AT_LEAST: i32 = 8;
    let same = are_images_same_within_difference(
        current_pixels.as_flattened(),
        CURRENT_SIZE,
        current_pixels_other.as_flattened(),
        CURRENT_SIZE,
        CURRENT_DIFFERENCE_AT_LEAST,
    );

    const EXPECTED_SAME: bool = true;
    assert_eq!(
        same, EXPECTED_SAME,
        "that two images with the same pixels are the same should be {EXPECTED_SAME}, it is {same}"
    );
}
