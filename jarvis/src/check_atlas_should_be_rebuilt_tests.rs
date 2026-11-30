use super::{
    determine_atlas_source_text_based_on_sprites,
    determine_atlas_sprite_kind_name_based_on_sprite_name, find_name_of_sprite_in_two_atlases,
    is_left_frame_before_right_frame, is_left_sprite_before_right_sprite,
};
use crate::{Frame, Sprite};

#[test]
fn given_frames_of_lower_and_higher_index_when_they_are_ordered_then_frame_of_lower_index_comes_first()
 {
    const CURRENT_FRAME_LEFT: Frame = Frame::new(1, 0, 0, 0, 0, 0);
    const CURRENT_FRAME_RIGHT: Frame = Frame::new(2, 0, 0, 0, 0, 0);
    let before = is_left_frame_before_right_frame(CURRENT_FRAME_LEFT, CURRENT_FRAME_RIGHT);

    const EXPECTED_BEFORE: bool = true;
    assert_eq!(
        before, EXPECTED_BEFORE,
        "that the frame with the lower index comes first should be {EXPECTED_BEFORE}, it is {before}"
    );
}

#[test]
fn given_atlases_and_frames_when_atlas_source_is_generated_then_every_brace_is_closed() {
    let current_sprites = [
        Sprite {
            atlas: "atlas1".to_owned(),
            name: "ball".to_owned(),
            frames: vec![Frame::new(0, 0, 0, 8, 8, 0)],
            ..Sprite::default()
        },
        Sprite {
            atlas: "atlas2".to_owned(),
            name: "paddle".to_owned(),
            frames: vec![
                Frame::new(0, 0, 0, 4, 16, 8),
                Frame::new(1, 0, 0, 4, 16, 12),
            ],
            ..Sprite::default()
        },
    ];
    const CURRENT_NAMES_OF_THE_ATLASES: [&str; 2] = ["atlas1", "atlas2"];
    let text_of_the_atlas_source = determine_atlas_source_text_based_on_sprites(
        "pong",
        &CURRENT_NAMES_OF_THE_ATLASES,
        &current_sprites,
    );

    let opening_braces = text_of_the_atlas_source.matches('{').count();
    let closing_braces = text_of_the_atlas_source.matches('}').count();
    assert_eq!(
        closing_braces, opening_braces,
        "the generated atlas source should close each of its {opening_braces} opening braces, it holds {closing_braces} closing braces"
    );
}

#[test]
fn given_atlases_and_frames_when_atlas_source_is_generated_then_it_holds_frect_literal_of_every_frame()
 {
    let current_sprites = [
        Sprite {
            atlas: "atlas1".to_owned(),
            name: "ball".to_owned(),
            frames: vec![Frame::new(0, 0, 0, 8, 8, 0)],
            ..Sprite::default()
        },
        Sprite {
            atlas: "atlas2".to_owned(),
            name: "paddle".to_owned(),
            frames: vec![
                Frame::new(0, 0, 0, 4, 16, 8),
                Frame::new(1, 0, 0, 4, 16, 12),
            ],
            ..Sprite::default()
        },
    ];
    const CURRENT_NAMES_OF_THE_ATLASES: [&str; 2] = ["atlas1", "atlas2"];
    let text_of_the_atlas_source = determine_atlas_source_text_based_on_sprites(
        "pong",
        &CURRENT_NAMES_OF_THE_ATLASES,
        &current_sprites,
    );

    const EXPECTED_FRECT_LITERALS: [&str; 3] = [
        "        AtlasSpriteKind::Ball0 => (AtlasKind::Atlas1, FRect::new(0.0, 0.0, 8.0, 8.0)),\n",
        "        AtlasSpriteKind::Paddle0 => (AtlasKind::Atlas2, FRect::new(8.0, 0.0, 4.0, 16.0)),\n",
        "        AtlasSpriteKind::Paddle1 => (AtlasKind::Atlas2, FRect::new(12.0, 0.0, 4.0, 16.0)),\n",
    ];
    let first_missing_frect_literal = EXPECTED_FRECT_LITERALS
        .into_iter()
        .find(|expected_frect_literal| !text_of_the_atlas_source.contains(expected_frect_literal))
        .unwrap_or_default();
    let holds_every_frect_literal = first_missing_frect_literal.is_empty();

    assert!(
        holds_every_frect_literal,
        "the generated atlas source should hold the frect literal of every frame, it misses {first_missing_frect_literal:?} in {text_of_the_atlas_source:?}"
    );
}

#[test]
fn given_atlases_and_frames_when_atlas_source_is_generated_then_it_holds_no_format_error() {
    let current_sprites = [
        Sprite {
            atlas: "atlas1".to_owned(),
            name: "ball".to_owned(),
            frames: vec![Frame::new(0, 0, 0, 8, 8, 0)],
            ..Sprite::default()
        },
        Sprite {
            atlas: "atlas2".to_owned(),
            name: "paddle".to_owned(),
            frames: vec![
                Frame::new(0, 0, 0, 4, 16, 8),
                Frame::new(1, 0, 0, 4, 16, 12),
            ],
            ..Sprite::default()
        },
    ];
    const CURRENT_NAMES_OF_THE_ATLASES: [&str; 2] = ["atlas1", "atlas2"];
    let text_of_the_atlas_source = determine_atlas_source_text_based_on_sprites(
        "pong",
        &CURRENT_NAMES_OF_THE_ATLASES,
        &current_sprites,
    );

    let format_errors = text_of_the_atlas_source.matches("%!").count();

    const EXPECTED_FORMAT_ERRORS: usize = 0;
    assert_eq!(
        format_errors, EXPECTED_FORMAT_ERRORS,
        "the generated atlas source should hold {EXPECTED_FORMAT_ERRORS} format errors, it holds {format_errors}"
    );
}

#[test]
fn given_atlases_and_frames_when_atlas_source_is_generated_then_it_imports_types_of_fenrir_utils_from_package_of_game()
 {
    let current_sprites = [
        Sprite {
            atlas: "atlas1".to_owned(),
            name: "ball".to_owned(),
            frames: vec![Frame::new(0, 0, 0, 8, 8, 0)],
            ..Sprite::default()
        },
        Sprite {
            atlas: "atlas2".to_owned(),
            name: "paddle".to_owned(),
            frames: vec![
                Frame::new(0, 0, 0, 4, 16, 8),
                Frame::new(1, 0, 0, 4, 16, 12),
            ],
            ..Sprite::default()
        },
    ];
    const CURRENT_NAMES_OF_THE_ATLASES: [&str; 2] = ["atlas1", "atlas2"];
    let text_of_the_atlas_source = determine_atlas_source_text_based_on_sprites(
        "pong",
        &CURRENT_NAMES_OF_THE_ATLASES,
        &current_sprites,
    );

    const EXPECTED_IMPORT: &str = "use fenrir_utils::types::FRect;\n";
    assert!(
        text_of_the_atlas_source.contains(EXPECTED_IMPORT),
        "the generated atlas source should hold the import {EXPECTED_IMPORT:?}, it is {text_of_the_atlas_source:?}"
    );
}

#[test]
fn given_atlases_and_frames_when_atlas_source_is_generated_then_it_is_text_rustfmt_leaves_unchanged()
 {
    let current_sprites = [
        Sprite {
            atlas: "atlas1".to_owned(),
            name: "ball".to_owned(),
            frames: vec![Frame::new(0, 0, 0, 8, 8, 0)],
            ..Sprite::default()
        },
        Sprite {
            atlas: "atlas_long".to_owned(),
            name: "paddle".to_owned(),
            frames: vec![
                Frame::new(0, 0, 0, 4, 16, 8),
                Frame::new(1, 0, 0, 4, 16, 12),
            ],
            ..Sprite::default()
        },
    ];
    const CURRENT_NAMES_OF_THE_ATLASES: [&str; 2] = ["atlas1", "atlas_long"];
    let text_of_the_atlas_source = determine_atlas_source_text_based_on_sprites(
        "pong",
        &CURRENT_NAMES_OF_THE_ATLASES,
        &current_sprites,
    );

    const EXPECTED_TEXT: &str = concat!(
        "//! The atlas files of `pong` and where their sprite frames lie, written by jarvis.\n",
        "\n",
        "use fenrir_utils::types::FRect;\n",
        "\n",
        "use crate::atlas_generated::{AtlasKind, AtlasSpriteKind};\n",
        "\n",
        "/// Returns the file of an atlas in the pack.\n",
        "pub(crate) const fn file_of_atlas(atlas: AtlasKind) -> &'static str {\n",
        "    match atlas {\n",
        "        AtlasKind::Atlas1 => \"graphics/atlas1.png\",\n",
        "        AtlasKind::AtlasLong => \"graphics/atlas_long.png\",\n",
        "    }\n",
        "}\n",
        "\n",
        "/// Returns the atlas of a sprite frame and the rectangle of the frame in it.\n",
        "pub(crate) fn atlas_and_frame_of_sprite(sprite: AtlasSpriteKind) -> (AtlasKind, FRect) {\n",
        "    match sprite {\n",
        "        AtlasSpriteKind::Ball0 => (AtlasKind::Atlas1, FRect::new(0.0, 0.0, 8.0, 8.0)),\n",
        "        AtlasSpriteKind::Paddle0 => (AtlasKind::AtlasLong, FRect::new(8.0, 0.0, 4.0, 16.0)),\n",
        "        AtlasSpriteKind::Paddle1 => (AtlasKind::AtlasLong, FRect::new(12.0, 0.0, 4.0, 16.0)),\n",
        "    }\n",
        "}\n",
    );
    assert_eq!(
        text_of_the_atlas_source, EXPECTED_TEXT,
        "the generated atlas source should be {EXPECTED_TEXT:?}, it is {text_of_the_atlas_source:?}"
    );
}

#[test]
fn given_one_atlas_and_one_frame_when_atlas_source_is_generated_then_it_holds_constants() {
    let current_sprites = [Sprite {
        atlas: "atlas1".to_owned(),
        name: "asteroid_small".to_owned(),
        frames: vec![Frame::new(0, 0, 0, 32, 32, 0)],
        ..Sprite::default()
    }];
    const CURRENT_NAMES_OF_THE_ATLASES: [&str; 1] = ["atlas1"];
    let text_of_the_atlas_source = determine_atlas_source_text_based_on_sprites(
        "asteroid_syndicate",
        &CURRENT_NAMES_OF_THE_ATLASES,
        &current_sprites,
    );

    const EXPECTED_TEXT: &str = concat!(
        "//! The atlas file of `asteroid_syndicate` and where its sprite frame lies, written by jarvis.
",
        "
",
        "use fenrir_utils::types::FRect;
",
        "
",
        "/// The file of the atlas in the pack.
",
        "pub(crate) const ATLAS_FILE: &str = \"graphics/atlas1.png\";
",
        "
",
        "/// The rectangle of the one sprite frame, `AsteroidSmall0`, in the atlas.
",
        "pub(crate) const FRAME_OF_ASTEROID_SMALL_0: FRect = FRect {
",
        "    x: 0.0,
",
        "    y: 0.0,
",
        "    w: 32.0,
",
        "    h: 32.0,
",
        "};
",
    );
    assert_eq!(
        text_of_the_atlas_source, EXPECTED_TEXT,
        "the generated atlas source should be {EXPECTED_TEXT:?}, it is {text_of_the_atlas_source:?}"
    );
}

#[test]
fn given_one_atlas_when_atlas_source_is_generated_then_it_holds_its_file_without_atlas_kind() {
    let current_sprites = [
        Sprite {
            atlas: "atlas1".to_owned(),
            name: "ball".to_owned(),
            frames: vec![Frame::new(0, 0, 0, 8, 8, 0)],
            ..Sprite::default()
        },
        Sprite {
            atlas: "atlas1".to_owned(),
            name: "paddle".to_owned(),
            frames: vec![
                Frame::new(0, 0, 0, 4, 16, 9),
                Frame::new(1, 0, 0, 4, 16, 14),
            ],
            ..Sprite::default()
        },
    ];
    const CURRENT_NAMES_OF_THE_ATLASES: [&str; 1] = ["atlas1"];
    let text_of_the_atlas_source = determine_atlas_source_text_based_on_sprites(
        "pong",
        &CURRENT_NAMES_OF_THE_ATLASES,
        &current_sprites,
    );

    const EXPECTED_TEXT: &str = concat!(
        "//! The atlas file of `pong` and where its sprite frames lie, written by jarvis.
",
        "
",
        "use fenrir_utils::types::FRect;
",
        "
",
        "use crate::atlas_generated::AtlasSpriteKind;
",
        "
",
        "/// The file of the atlas in the pack.
",
        "pub(crate) const ATLAS_FILE: &str = \"graphics/atlas1.png\";
",
        "
",
        "/// Returns the rectangle of a sprite frame in the atlas.
",
        "pub(crate) fn frame_of_sprite(sprite: AtlasSpriteKind) -> FRect {
",
        "    match sprite {
",
        "        AtlasSpriteKind::Ball0 => FRect::new(0.0, 0.0, 8.0, 8.0),
",
        "        AtlasSpriteKind::Paddle0 => FRect::new(9.0, 0.0, 4.0, 16.0),
",
        "        AtlasSpriteKind::Paddle1 => FRect::new(14.0, 0.0, 4.0, 16.0),
",
        "    }
",
        "}
",
    );
    assert_eq!(
        text_of_the_atlas_source, EXPECTED_TEXT,
        "the generated atlas source should be {EXPECTED_TEXT:?}, it is {text_of_the_atlas_source:?}"
    );
}

#[test]
fn given_atlases_and_frames_when_atlas_source_is_generated_then_it_names_atlas_of_every_frame() {
    let current_sprites = [
        Sprite {
            atlas: "atlas1".to_owned(),
            name: "ball".to_owned(),
            frames: vec![Frame::new(0, 0, 0, 8, 8, 0)],
            ..Sprite::default()
        },
        Sprite {
            atlas: "atlas2".to_owned(),
            name: "paddle".to_owned(),
            frames: vec![
                Frame::new(0, 0, 0, 4, 16, 8),
                Frame::new(1, 0, 0, 4, 16, 12),
            ],
            ..Sprite::default()
        },
    ];
    const CURRENT_NAMES_OF_THE_ATLASES: [&str; 2] = ["atlas1", "atlas2"];
    let text_of_the_atlas_source = determine_atlas_source_text_based_on_sprites(
        "pong",
        &CURRENT_NAMES_OF_THE_ATLASES,
        &current_sprites,
    );

    const EXPECTED_ATLAS_KINDS: [&str; 3] = [
        "        AtlasSpriteKind::Ball0 => (AtlasKind::Atlas1, ",
        "        AtlasSpriteKind::Paddle0 => (AtlasKind::Atlas2, ",
        "        AtlasSpriteKind::Paddle1 => (AtlasKind::Atlas2, ",
    ];
    let first_missing_atlas_kind = EXPECTED_ATLAS_KINDS
        .into_iter()
        .find(|expected_atlas_kind| !text_of_the_atlas_source.contains(expected_atlas_kind))
        .unwrap_or_default();

    assert!(
        first_missing_atlas_kind.is_empty(),
        "the generated atlas source should name the atlas of every frame, it misses {first_missing_atlas_kind:?} in {text_of_the_atlas_source:?}"
    );
}

#[test]
fn given_atlases_and_frames_when_atlas_source_is_generated_then_it_names_file_of_every_atlas() {
    let current_sprites = [
        Sprite {
            atlas: "atlas1".to_owned(),
            name: "ball".to_owned(),
            frames: vec![Frame::new(0, 0, 0, 8, 8, 0)],
            ..Sprite::default()
        },
        Sprite {
            atlas: "atlas2".to_owned(),
            name: "paddle".to_owned(),
            frames: vec![
                Frame::new(0, 0, 0, 4, 16, 8),
                Frame::new(1, 0, 0, 4, 16, 12),
            ],
            ..Sprite::default()
        },
    ];
    const CURRENT_NAMES_OF_THE_ATLASES: [&str; 2] = ["atlas1", "atlas2"];
    let text_of_the_atlas_source = determine_atlas_source_text_based_on_sprites(
        "pong",
        &CURRENT_NAMES_OF_THE_ATLASES,
        &current_sprites,
    );

    const EXPECTED_ATLAS_FILES: [&str; 2] = [
        "        AtlasKind::Atlas1 => \"graphics/atlas1.png\",\n",
        "        AtlasKind::Atlas2 => \"graphics/atlas2.png\",\n",
    ];
    let first_missing_atlas_file = EXPECTED_ATLAS_FILES
        .into_iter()
        .find(|expected_atlas_file| !text_of_the_atlas_source.contains(expected_atlas_file))
        .unwrap_or_default();

    assert!(
        first_missing_atlas_file.is_empty(),
        "the generated atlas source should name the file of every atlas, it misses {first_missing_atlas_file:?} in {text_of_the_atlas_source:?}"
    );
}

#[test]
fn given_sprite_name_and_index_when_atlas_sprite_kind_is_named_then_name_is_sprite_name_in_capitals_with_index()
 {
    const CURRENT_FRAME_INDEX: usize = 3;
    const CURRENT_SPRITE_NAME: &str = "ball";
    let name = determine_atlas_sprite_kind_name_based_on_sprite_name(
        CURRENT_SPRITE_NAME,
        CURRENT_FRAME_INDEX,
    );

    const EXPECTED_NAME: &str = "BALL_3";
    assert_eq!(
        name, EXPECTED_NAME,
        "the name of the atlas sprite kind should be {EXPECTED_NAME:?}, it is {name:?}"
    );
}

#[test]
fn given_sprite_name_in_two_atlases_in_other_case_when_names_are_checked_for_duplicates_then_name_is_found()
 {
    const CURRENT_NAMES_OF_THE_SPRITES: [&str; 2] = ["Ball", "ball"];
    let name = find_name_of_sprite_in_two_atlases(&CURRENT_NAMES_OF_THE_SPRITES);

    let found = name.is_some();
    let name = name.unwrap_or_default();

    const EXPECTED_NAME: &str = "Ball";
    assert!(
        found && name == EXPECTED_NAME,
        "the sprite name found in two atlases in another case should be {EXPECTED_NAME:?}, it is {name:?} (found {found})"
    );
}

#[test]
fn given_sprite_name_in_two_atlases_when_names_are_checked_for_duplicates_then_name_is_found() {
    const CURRENT_NAMES_OF_THE_SPRITES: [&str; 3] = ["ball", "paddle", "ball"];
    let name = find_name_of_sprite_in_two_atlases(&CURRENT_NAMES_OF_THE_SPRITES);

    let found = name.is_some();
    let name = name.unwrap_or_default();

    const EXPECTED_NAME: &str = "ball";
    assert!(
        found && name == EXPECTED_NAME,
        "the sprite name found in two atlases should be {EXPECTED_NAME:?}, it is {name:?} (found {found})"
    );
}

#[test]
fn given_sprite_names_unique_over_atlases_when_names_are_checked_for_duplicates_then_no_name_is_found()
 {
    const CURRENT_NAMES_OF_THE_SPRITES: [&str; 2] = ["ball", "paddle"];
    let found = find_name_of_sprite_in_two_atlases(&CURRENT_NAMES_OF_THE_SPRITES).is_some();

    const EXPECTED_FOUND: bool = false;
    assert_eq!(
        found, EXPECTED_FOUND,
        "that a sprite name is found in two atlases should be {EXPECTED_FOUND}, it is {found}"
    );
}

#[test]
fn given_sprites_of_earlier_and_later_atlas_when_they_are_ordered_then_sprite_of_earlier_atlas_comes_first()
 {
    let current_sprite_left = Sprite {
        atlas: "atlas1".to_owned(),
        name: "paddle".to_owned(),
        ..Sprite::default()
    };
    let current_sprite_right = Sprite {
        atlas: "atlas2".to_owned(),
        name: "ball".to_owned(),
        ..Sprite::default()
    };
    let before = is_left_sprite_before_right_sprite(&current_sprite_left, &current_sprite_right);

    const EXPECTED_BEFORE: bool = true;
    assert_eq!(
        before, EXPECTED_BEFORE,
        "that the sprite of the earlier atlas comes first should be {EXPECTED_BEFORE}, it is {before}"
    );
}

#[test]
fn given_sprites_with_earlier_and_later_name_when_they_are_ordered_then_sprite_with_earlier_name_comes_first()
 {
    let current_sprite_left = Sprite {
        name: "ball".to_owned(),
        ..Sprite::default()
    };
    let current_sprite_right = Sprite {
        name: "paddle".to_owned(),
        ..Sprite::default()
    };
    let before = is_left_sprite_before_right_sprite(&current_sprite_left, &current_sprite_right);

    const EXPECTED_BEFORE: bool = true;
    assert_eq!(
        before, EXPECTED_BEFORE,
        "that the sprite with the earlier name comes first should be {EXPECTED_BEFORE}, it is {before}"
    );
}
