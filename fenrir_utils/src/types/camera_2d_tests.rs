use glam::IVec2;

use super::Camera2D;

#[test]
fn given_place_and_zoom_when_camera_is_created_then_it_holds_them() {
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
fn given_zoom_of_zero_when_camera_is_created_then_it_stops_on_assert() {
    const CURRENT_ZOOM_FACTOR: f32 = 0.0;
    let _camera = Camera2D::new(IVec2::new(0, 0), CURRENT_ZOOM_FACTOR);
}
