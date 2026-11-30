use fenrir_utils::graphics::COLOR_COMPONENT_MAX;
use fenrir_utils::types::IRect;
use glam::IVec2;

use crate::core_game_info::GameInfo;
use crate::core_game_settings::convert_meters_to_world_units as meters;
use crate::core_graphics::WallPictureUpdate;
use crate::core_rendering::{
    create_pixels_of_wall_picture, describe_render_configuration,
    update_wall_picture_with_walls_of_world,
};
use crate::test_helper::{LightAndWallOfTest, add_light_to_world, add_wall_to_world};
use crate::{setup_game, switch_world_to_scene_of_game};

#[test]
fn given_whole_wall_picture_shows_two_walls_when_both_walls_move_1_meter_down_then_wall_picture_has_2_regions_to_upload()
 {
    let mut game = GameInfo::new(describe_render_configuration());
    setup_game(&mut game);

    let world_state_game = switch_world_to_scene_of_game(&mut game.current_scene);
    assert!(
        world_state_game.is_some(),
        "the world of the test switches to the game scene"
    );
    let Some(world_state_game) = world_state_game else {
        return;
    };

    let game_settings = game.settings;

    const CURRENT_CENTER_OF_THE_ALL_AROUND_LIGHT: IVec2 = IVec2::new(meters(6.0), meters(5.4));
    const CURRENT_CENTER_OF_THE_TORCH: IVec2 = IVec2::new(meters(14.0), meters(5.4));
    let lights_and_walls = [
        LightAndWallOfTest {
            center: CURRENT_CENTER_OF_THE_ALL_AROUND_LIGHT,
            velocity: IVec2::new(game_settings.light_speed_slowest_meters_per_second, 0),
            size_of_the_wall: IVec2::new(game_settings.wall_length, game_settings.wall_thickness),
        },
        LightAndWallOfTest {
            center: CURRENT_CENTER_OF_THE_TORCH,
            velocity: IVec2::new(0, game_settings.light_speed_slowest_meters_per_second),
            size_of_the_wall: IVec2::new(game_settings.wall_thickness, game_settings.wall_length),
        },
    ];
    for light_and_wall in lights_and_walls {
        add_light_to_world(
            &mut world_state_game.lights,
            &mut world_state_game.light_count,
            light_and_wall.center,
            light_and_wall.velocity,
            game_settings.light_size,
        );

        const CURRENT_GAP_BETWEEN_THE_LIGHT_AND_ITS_WALL: i32 = meters(0.64);
        add_wall_to_world(
            &mut world_state_game.walls,
            &mut world_state_game.wall_count,
            IRect::new(
                light_and_wall.center.x - light_and_wall.size_of_the_wall.x / 2,
                light_and_wall.center.y
                    + game_settings.light_size / 2
                    + CURRENT_GAP_BETWEEN_THE_LIGHT_AND_ITS_WALL,
                light_and_wall.size_of_the_wall.x,
                light_and_wall.size_of_the_wall.y,
            ),
        );
    }

    let wall_pixels = create_pixels_of_wall_picture();
    assert!(
        wall_pixels.is_some(),
        "the pixels of the wall picture of the test are created"
    );
    let Some(mut wall_pixels) = wall_pixels else {
        return;
    };

    let mut wall_picture_update = WallPictureUpdate::default();
    let colliders_of_the_walls: Vec<IRect> = world_state_game
        .walls
        .iter()
        .take(world_state_game.wall_count)
        .map(|wall| wall.collider)
        .collect();
    let _wall_picture_drawn_whole = update_wall_picture_with_walls_of_world(
        &colliders_of_the_walls,
        true,
        &mut wall_pixels,
        &mut wall_picture_update,
        COLOR_COMPONENT_MAX,
    );

    for wall in world_state_game
        .walls
        .iter_mut()
        .take(world_state_game.wall_count)
    {
        const CURRENT_DISTANCE_THE_WALLS_MOVE: i32 = meters(1.0);
        wall.collider.y += CURRENT_DISTANCE_THE_WALLS_MOVE;
    }

    let colliders_of_the_walls: Vec<IRect> = world_state_game
        .walls
        .iter()
        .take(world_state_game.wall_count)
        .map(|wall| wall.collider)
        .collect();
    let _wall_picture_drawn_whole = update_wall_picture_with_walls_of_world(
        &colliders_of_the_walls,
        false,
        &mut wall_pixels,
        &mut wall_picture_update,
        COLOR_COMPONENT_MAX,
    );

    const EXPECTED_REGION_COUNT: usize = 2;
    assert_eq!(
        wall_picture_update.region_count, EXPECTED_REGION_COUNT,
        "the regions of the wall picture to upload after both walls of the world moved should be {EXPECTED_REGION_COUNT}, there are {}",
        wall_picture_update.region_count
    );
}
