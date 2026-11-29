use glam::IVec2;

use super::Camera2D;

#[test]
fn assert_that_created_camera_holds_place_and_zoom_it_was_given() {
    const CURRENT_CORNER: IVec2 = IVec2::new(3, -2);
    const CURRENT_ZOOM_FACTOR: f32 = 1.25;
    let camera = Camera2D::new(CURRENT_CORNER, CURRENT_ZOOM_FACTOR);

    const EXPECTED_CAMERA: Camera2D = Camera2D {
        corner: IVec2::new(3, -2),
        zoom_factor: 1.25,
    };
    assert_eq!(
        camera, EXPECTED_CAMERA,
        "the created camera should be {EXPECTED_CAMERA:?}, it is {camera:?}"
    );
}

#[test]
#[should_panic(expected = "the zoom factor of a camera is 0, which is not greater than 0")]
fn assert_that_camera_with_zoom_of_zero_stops_on_assert() {
    const CURRENT_ZOOM_FACTOR: f32 = 0.0;
    let _camera = Camera2D::new(IVec2::new(0, 0), CURRENT_ZOOM_FACTOR);
}
