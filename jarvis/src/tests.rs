use std::fs;
use std::io::ErrorKind;

use fenrir_utils::file_helpers::read_directory_program;

use crate::file_handling::list_entries_of_directory;
use crate::{Frame, Sprite, determine_text_of_enum_of_atlas_sprites};

#[must_use = "a directory of a test that could not be removed leaves the test without a clean start"]
fn remove_directory_of_test(directory: &str) -> std::io::Result<()> {
    match fs::remove_dir_all(directory) {
        Err(remove_error) if remove_error.kind() == ErrorKind::NotFound => Ok(()),
        other => other,
    }
}

#[test]
fn given_directory_holding_directory_when_it_is_listed_then_listing_holds_that_directory() {
    let directory_program = read_directory_program();
    assert!(
        directory_program.is_some(),
        "the directory of the test program should be found"
    );
    let directory_program = directory_program.unwrap_or_default();

    let directory = format!("{directory_program}/test_list_directory_of_directory");
    let remove_earlier_result = remove_directory_of_test(&directory);
    assert!(
        remove_earlier_result.is_ok(),
        "the directory {directory:?} of an earlier test should be removed: {remove_earlier_result:?}"
    );

    let make_result = fs::create_dir_all(format!("{directory}/inner"));
    assert!(
        make_result.is_ok(),
        "the directories of the test should be made: {make_result:?}"
    );
    let write_result = fs::write(format!("{directory}/file.txt"), "file");
    assert!(
        write_result.is_ok(),
        "the file of the test should be written: {write_result:?}"
    );

    let io_nodes = list_entries_of_directory(&directory);
    assert!(
        io_nodes.is_some(),
        "the directory of the test should be listed"
    );
    let io_nodes = io_nodes.unwrap_or_default();

    let directory_listed = io_nodes
        .iter()
        .any(|io_node| io_node.name == "inner" && io_node.is_directory);

    if let Err(remove_error) = remove_directory_of_test(&directory) {
        tracing::warn!("the directory {directory:?} of the test was not removed: {remove_error}");
    }

    const EXPECTED_DIRECTORY_LISTED: bool = true;
    assert_eq!(
        directory_listed, EXPECTED_DIRECTORY_LISTED,
        "that the directory inside the directory is listed should be {EXPECTED_DIRECTORY_LISTED}, it is {directory_listed}"
    );
}

#[test]
fn given_directory_holding_file_when_it_is_listed_then_listing_holds_that_file() {
    let directory_program = read_directory_program();
    assert!(
        directory_program.is_some(),
        "the directory of the test program should be found"
    );
    let directory_program = directory_program.unwrap_or_default();

    let directory = format!("{directory_program}/test_list_file_of_directory");
    let remove_earlier_result = remove_directory_of_test(&directory);
    assert!(
        remove_earlier_result.is_ok(),
        "the directory {directory:?} of an earlier test should be removed: {remove_earlier_result:?}"
    );

    let make_result = fs::create_dir_all(format!("{directory}/inner"));
    assert!(
        make_result.is_ok(),
        "the directories of the test should be made: {make_result:?}"
    );
    let write_result = fs::write(format!("{directory}/file.txt"), "file");
    assert!(
        write_result.is_ok(),
        "the file of the test should be written: {write_result:?}"
    );

    let io_nodes = list_entries_of_directory(&directory);
    assert!(
        io_nodes.is_some(),
        "the directory of the test should be listed"
    );
    let io_nodes = io_nodes.unwrap_or_default();

    let file_listed = io_nodes
        .iter()
        .any(|io_node| io_node.name == "file.txt" && !io_node.is_directory);

    if let Err(remove_error) = remove_directory_of_test(&directory) {
        tracing::warn!("the directory {directory:?} of the test was not removed: {remove_error}");
    }

    const EXPECTED_FILE_LISTED: bool = true;
    assert_eq!(
        file_listed, EXPECTED_FILE_LISTED,
        "that the file of the directory is listed should be {EXPECTED_FILE_LISTED}, it is {file_listed}"
    );
}

#[test]
fn given_one_atlas_and_one_frame_when_enum_of_atlas_sprites_is_generated_then_it_holds_no_enum() {
    let current_sprites = [Sprite {
        atlas: "atlas1".to_owned(),
        name: "asteroid_small".to_owned(),
        frames: vec![Frame::new(0, 0, 0, 32, 32, 0)],
        ..Sprite::default()
    }];
    let text_of_the_enum_of_atlas_sprites = determine_text_of_enum_of_atlas_sprites(
        "asteroid_syndicate",
        &["atlas1"],
        &current_sprites,
    );

    const EXPECTED_TEXT: &str =
        "//! The atlas of `asteroid_syndicate` holds one sprite frame, so jarvis writes no kinds for it.
";
    assert_eq!(
        text_of_the_enum_of_atlas_sprites, EXPECTED_TEXT,
        "the generated enum of atlas sprites should be {EXPECTED_TEXT:?}, it is {text_of_the_enum_of_atlas_sprites:?}"
    );
}

#[test]
fn given_one_atlas_when_enum_of_atlas_sprites_is_generated_then_it_holds_no_atlas_kind() {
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
    let text_of_the_enum_of_atlas_sprites =
        determine_text_of_enum_of_atlas_sprites("pong", &["atlas1"], &current_sprites);

    const EXPECTED_TEXT: &str = concat!(
        "//! The atlas of `pong` and the sprite frames it holds, written by jarvis.
",
        "
",
        "/// The sprite frames of the atlas.
",
        "#[derive(Clone, Copy, Debug, PartialEq, Eq)]
",
        "pub(crate) enum AtlasSpriteKind {
",
        "    /// Frame 0 of the sprite `ball`.
",
        "    Ball0,
",
        "    /// Frame 0 of the sprite `paddle`.
",
        "    Paddle0,
",
        "    /// Frame 1 of the sprite `paddle`.
",
        "    Paddle1,
",
        "}
",
        "
",
        "/// Every sprite frame of the atlas, in the order of the enum.
",
        "pub(crate) const ATLAS_SPRITE_KINDS: [AtlasSpriteKind; 3] = [
",
        "    AtlasSpriteKind::Ball0,
",
        "    AtlasSpriteKind::Paddle0,
",
        "    AtlasSpriteKind::Paddle1,
",
        "];
",
    );
    assert_eq!(
        text_of_the_enum_of_atlas_sprites, EXPECTED_TEXT,
        "the generated enum of atlas sprites should be {EXPECTED_TEXT:?}, it is {text_of_the_enum_of_atlas_sprites:?}"
    );
}

#[test]
fn given_two_atlases_when_enum_of_atlas_sprites_is_generated_then_it_holds_both_enums() {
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
            frames: vec![Frame::new(0, 0, 0, 4, 16, 0)],
            ..Sprite::default()
        },
    ];
    let text_of_the_enum_of_atlas_sprites = determine_text_of_enum_of_atlas_sprites(
        "pong",
        &["atlas1", "atlas_long"],
        &current_sprites,
    );

    const EXPECTED_TEXT: &str = concat!(
        "//! The atlases of `pong` and the sprite frames they hold, written by jarvis.
",
        "
",
        "/// The atlases of the game.
",
        "#[derive(Clone, Copy, Debug, PartialEq, Eq)]
",
        "pub(crate) enum AtlasKind {
",
        "    /// The atlas `atlas1`.
",
        "    Atlas1,
",
        "    /// The atlas `atlas_long`.
",
        "    AtlasLong,
",
        "}
",
        "
",
        "/// The sprite frames of the atlases.
",
        "#[derive(Clone, Copy, Debug, PartialEq, Eq)]
",
        "pub(crate) enum AtlasSpriteKind {
",
        "    /// Frame 0 of the sprite `ball`.
",
        "    Ball0,
",
        "    /// Frame 0 of the sprite `paddle`.
",
        "    Paddle0,
",
        "}
",
        "
",
        "/// Every atlas of the game, in the order of the enum.
",
        "pub(crate) const ATLAS_KINDS: [AtlasKind; 2] = [AtlasKind::Atlas1, AtlasKind::AtlasLong];
",
        "
",
        "/// Every sprite frame of the atlases, in the order of the enum.
",
        "pub(crate) const ATLAS_SPRITE_KINDS: [AtlasSpriteKind; 2] =
",
        "    [AtlasSpriteKind::Ball0, AtlasSpriteKind::Paddle0];
",
    );
    assert_eq!(
        text_of_the_enum_of_atlas_sprites, EXPECTED_TEXT,
        "the generated enum of atlas sprites should be {EXPECTED_TEXT:?}, it is {text_of_the_enum_of_atlas_sprites:?}"
    );
}
