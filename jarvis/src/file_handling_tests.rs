use super::determine_fault_of_file_in_sprite_directory;
use crate::check_atlas_should_be_rebuilt::{
    SPRITE_DATA_EXTENSION, SPRITE_SHEET_EXTENSION, SPRITE_SOURCE_EXTENSION,
};
use crate::{IONode, SpriteFileFault};

#[test]
fn given_directory_in_sprite_directory_when_its_fault_is_determined_then_fault_is_fourth_file() {
    let current_io_node = IONode::new("bat".to_owned(), true);

    const CURRENT_EXTENSIONS: [&str; 3] = [
        SPRITE_SOURCE_EXTENSION,
        SPRITE_SHEET_EXTENSION,
        SPRITE_DATA_EXTENSION,
    ];
    let fault =
        determine_fault_of_file_in_sprite_directory(&current_io_node, "bat", &CURRENT_EXTENSIONS);

    const EXPECTED_FAULT: SpriteFileFault = SpriteFileFault::FourthFile;
    assert_eq!(
        fault, EXPECTED_FAULT,
        "the fault of a directory in the sprite directory should be {EXPECTED_FAULT:?}, it is {fault:?}"
    );
}

#[test]
fn given_file_of_other_name_in_sprite_directory_when_its_fault_is_determined_then_fault_is_name_is_not_directory_name()
 {
    let current_io_node = IONode::new("bomb.png".to_owned(), false);

    const CURRENT_EXTENSIONS: [&str; 3] = [
        SPRITE_SOURCE_EXTENSION,
        SPRITE_SHEET_EXTENSION,
        SPRITE_DATA_EXTENSION,
    ];
    let fault =
        determine_fault_of_file_in_sprite_directory(&current_io_node, "bat", &CURRENT_EXTENSIONS);

    const EXPECTED_FAULT: SpriteFileFault = SpriteFileFault::NameIsNotTheDirectoryName;
    assert_eq!(
        fault, EXPECTED_FAULT,
        "the fault of a file of another name in the sprite directory should be {EXPECTED_FAULT:?}, it is {fault:?}"
    );
}

#[test]
fn given_file_of_other_type_in_sprite_directory_when_its_fault_is_determined_then_fault_is_fourth_file()
 {
    let current_io_node = IONode::new("bat.txt".to_owned(), false);

    const CURRENT_EXTENSIONS: [&str; 3] = [
        SPRITE_SOURCE_EXTENSION,
        SPRITE_SHEET_EXTENSION,
        SPRITE_DATA_EXTENSION,
    ];
    let fault =
        determine_fault_of_file_in_sprite_directory(&current_io_node, "bat", &CURRENT_EXTENSIONS);

    const EXPECTED_FAULT: SpriteFileFault = SpriteFileFault::FourthFile;
    assert_eq!(
        fault, EXPECTED_FAULT,
        "the fault of a file of another type in the sprite directory should be {EXPECTED_FAULT:?}, it is {fault:?}"
    );
}

#[test]
fn given_sprite_source_in_its_directory_when_its_fault_is_determined_then_it_has_no_fault() {
    let current_io_node = IONode::new("bat.aseprite".to_owned(), false);

    const CURRENT_EXTENSIONS: [&str; 3] = [
        SPRITE_SOURCE_EXTENSION,
        SPRITE_SHEET_EXTENSION,
        SPRITE_DATA_EXTENSION,
    ];
    let fault =
        determine_fault_of_file_in_sprite_directory(&current_io_node, "bat", &CURRENT_EXTENSIONS);

    const EXPECTED_FAULT: SpriteFileFault = SpriteFileFault::None;
    assert_eq!(
        fault, EXPECTED_FAULT,
        "the fault of the source of the sprite in its directory should be {EXPECTED_FAULT:?}, it is {fault:?}"
    );
}
