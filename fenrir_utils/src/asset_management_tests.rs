use std::fs;
use std::path::Path;

use super::{
    AssetToPack, PACK_FILE_EXTENSION, Pack, PackEntry, create_atlas_array, find_asset_in_pack,
    load_code_shader, load_pack_from_bytes, load_surface_from_pack, try_write_pack,
};
use crate::file_helpers::{is_path_present, read_directory_program};
use crate::test_helpers::create_gpu_of_the_test;

#[derive(Debug, Clone, PartialEq, Eq)]
struct PackOfTest {
    directory: String,
    path: String,
}

#[must_use]
const fn create_pack_of_test(directory: String, path: String) -> PackOfTest {
    PackOfTest { directory, path }
}

#[must_use]
fn determine_directory_of_path(path: &str) -> String {
    Path::new(path)
        .parent()
        .map_or_default(|directory| directory.to_string_lossy().into_owned())
}

#[must_use]
fn make_directory_and_path_of_pack_of_test(game_title: &str) -> PackOfTest {
    let directory_of_the_program = read_directory_program();
    assert!(
        directory_of_the_program.is_some(),
        "the directory of the test program should be found"
    );
    let directory_of_the_program = directory_of_the_program.unwrap_or_default();

    let directory_of_the_test = format!("{directory_of_the_program}/{game_title}");
    let path_pack = format!("{directory_of_the_test}/{game_title}{PACK_FILE_EXTENSION}");
    let directory_pack = determine_directory_of_path(&path_pack);
    let make_result = fs::create_dir_all(&directory_pack);
    assert!(
        make_result.is_ok(),
        "the directory {directory_pack:?} of the pack of the test should be made: {make_result:?}"
    );

    create_pack_of_test(directory_of_the_test, path_pack)
}

/// Reads the pack file of a test and loads the pack from its bytes, as a game loads its
/// embedded pack.
#[must_use]
fn load_pack_of_test(pack_of_the_test: &PackOfTest) -> Option<Pack> {
    let bytes_of_the_pack = fs::read(&pack_of_the_test.path).ok()?;
    load_pack_from_bytes(bytes_of_the_pack)
}

fn remove_directory_of_test(pack_of_the_test: &PackOfTest) {
    if let Err(remove_directory_error) = fs::remove_dir_all(&pack_of_the_test.directory) {
        tracing::warn!(
            "the directory {:?} that the test made was not removed: {remove_directory_error}",
            pack_of_the_test.directory
        );
    }
}

const TWO_ASSETS_OF_TEST: [AssetToPack<'static>; 2] = [
    AssetToPack {
        name: "a.txt",
        content: &[1, 2, 3],
    },
    AssetToPack {
        name: "b.txt",
        content: &[4, 5],
    },
];

#[must_use]
fn load_pack_of_two_assets_from_its_bytes(game_title: &str) -> Pack {
    let pack_of_the_test = make_directory_and_path_of_pack_of_test(game_title);
    let written = try_write_pack(&pack_of_the_test.path, &TWO_ASSETS_OF_TEST);
    assert!(written, "the pack of the test should be written");
    let bytes_of_the_pack = fs::read(&pack_of_the_test.path);
    remove_directory_of_test(&pack_of_the_test);
    assert!(
        bytes_of_the_pack.is_ok(),
        "the bytes of the pack of the test should be read: {bytes_of_the_pack:?}"
    );
    let bytes_of_the_pack = bytes_of_the_pack.unwrap_or_default();

    let pack = load_pack_from_bytes(bytes_of_the_pack);
    assert!(
        pack.is_some(),
        "the pack of the test should be loaded from its bytes"
    );
    pack.unwrap_or_default()
}

#[test]
fn given_there_is_a_pack_with_two_assets_when_it_is_loaded_from_its_bytes_then_it_holds_two_entries()
 {
    let pack = load_pack_of_two_assets_from_its_bytes("test_load_pack_from_bytes_count");
    let asset_count = pack.entries.len();

    const EXPECTED_ASSET_COUNT: usize = 2;
    assert_eq!(
        asset_count, EXPECTED_ASSET_COUNT,
        "the count of the assets in the pack loaded from its bytes should be {EXPECTED_ASSET_COUNT}, it is {asset_count}"
    );
}

#[test]
fn given_there_is_a_pack_with_two_assets_when_it_is_loaded_from_its_bytes_then_second_asset_holds_its_bytes()
 {
    let pack = load_pack_of_two_assets_from_its_bytes("test_load_pack_from_bytes_bytes");
    let bytes_of_the_asset = find_asset_in_pack(&pack, TWO_ASSETS_OF_TEST[1].name);

    const EXPECTED_BYTES: &[u8] = TWO_ASSETS_OF_TEST[1].content;
    assert_eq!(
        bytes_of_the_asset.as_deref(),
        Some(EXPECTED_BYTES),
        "the bytes of the asset in the pack loaded from its bytes should be {EXPECTED_BYTES:?}, they are {bytes_of_the_asset:?}"
    );
}

#[test]
fn given_pack_with_asset_when_it_is_written_then_writing_succeeds() {
    const CURRENT_GAME_TITLE: &str = "test_try_write_pack";
    let pack_of_the_test = make_directory_and_path_of_pack_of_test(CURRENT_GAME_TITLE);

    const CURRENT_ASSETS: [AssetToPack<'static>; 1] = [AssetToPack {
        name: "a.txt",
        content: &[1, 2, 3],
    }];
    let written = try_write_pack(&pack_of_the_test.path, &CURRENT_ASSETS);

    const EXPECTED_WRITTEN: bool = true;
    assert_eq!(
        written, EXPECTED_WRITTEN,
        "that the pack is written should be {EXPECTED_WRITTEN}, it is {written}"
    );
    remove_directory_of_test(&pack_of_the_test);
}

#[test]
fn given_pack_with_asset_when_it_is_written_then_its_file_exists() {
    const CURRENT_GAME_TITLE: &str = "test_try_write_pack_saved_as_file";
    let pack_of_the_test = make_directory_and_path_of_pack_of_test(CURRENT_GAME_TITLE);

    const CURRENT_ASSETS: [AssetToPack<'static>; 1] = [AssetToPack {
        name: "a.txt",
        content: &[1, 2, 3],
    }];
    let written = try_write_pack(&pack_of_the_test.path, &CURRENT_ASSETS);
    assert!(written, "the pack of the test should be written");

    let file_exists = is_path_present(&pack_of_the_test.path);
    assert!(
        file_exists.is_some(),
        "the file of the pack should be inspected"
    );
    let file_exists = file_exists.unwrap_or_default();

    const EXPECTED_FILE_EXISTS: bool = true;
    assert_eq!(
        file_exists, EXPECTED_FILE_EXISTS,
        "that the file of the pack exists should be {EXPECTED_FILE_EXISTS}, it is {file_exists}"
    );
    remove_directory_of_test(&pack_of_the_test);
}

#[test]
fn given_there_is_a_pack_in_memory_with_asset_when_asset_is_looked_up_then_it_holds_its_bytes() {
    const CURRENT_GAME_TITLE: &str = "test_find_asset_in_pack";
    let pack_of_the_test = make_directory_and_path_of_pack_of_test(CURRENT_GAME_TITLE);

    const CURRENT_ASSETS: [AssetToPack<'static>; 2] = [
        AssetToPack {
            name: "a.txt",
            content: &[1, 2, 3],
        },
        AssetToPack {
            name: "b.txt",
            content: &[4, 5],
        },
    ];
    let written = try_write_pack(&pack_of_the_test.path, &CURRENT_ASSETS);
    assert!(written, "the pack of the test should be written");
    let pack = load_pack_of_test(&pack_of_the_test);
    assert!(pack.is_some(), "the pack of the test should be loaded");
    let pack = pack.unwrap_or_default();

    let bytes_of_the_asset = find_asset_in_pack(&pack, CURRENT_ASSETS[1].name);
    assert!(
        bytes_of_the_asset.is_some(),
        "the asset of the test should be found in the pack"
    );
    let bytes_of_the_asset = bytes_of_the_asset.unwrap_or_default();

    const EXPECTED_BYTES: &[u8] = CURRENT_ASSETS[1].content;
    assert_eq!(
        bytes_of_the_asset, EXPECTED_BYTES,
        "the bytes of the asset should be {EXPECTED_BYTES:?}, they are {bytes_of_the_asset:?}"
    );
    remove_directory_of_test(&pack_of_the_test);
}

#[test]
fn given_there_is_a_pack_in_memory_without_asset_when_asset_is_looked_up_then_it_is_not_found() {
    const CURRENT_GAME_TITLE: &str = "test_find_missing_asset_in_pack";
    let pack_of_the_test = make_directory_and_path_of_pack_of_test(CURRENT_GAME_TITLE);
    let written = try_write_pack(
        &pack_of_the_test.path,
        &[AssetToPack {
            name: "a.txt",
            content: &[1],
        }],
    );
    assert!(written, "the pack of the test should be written");
    let pack = load_pack_of_test(&pack_of_the_test);
    assert!(pack.is_some(), "the pack of the test should be loaded");
    let pack = pack.unwrap_or_default();

    let asset_found = find_asset_in_pack(&pack, "missing.txt").is_some();

    const EXPECTED_ASSET_FOUND: bool = false;
    assert_eq!(
        asset_found, EXPECTED_ASSET_FOUND,
        "that the asset missing from the pack is found should be {EXPECTED_ASSET_FOUND}, it is {asset_found}"
    );
    remove_directory_of_test(&pack_of_the_test);
}

#[test]
fn given_there_is_a_pack_without_assets_when_it_is_loaded_then_it_holds_no_entries() {
    const CURRENT_GAME_TITLE: &str = "test_load_empty_pack";
    let pack_of_the_test = make_directory_and_path_of_pack_of_test(CURRENT_GAME_TITLE);
    let written = try_write_pack(&pack_of_the_test.path, &[]);
    assert!(written, "the pack of the test should be written");

    let pack = load_pack_of_test(&pack_of_the_test);
    assert!(pack.is_some(), "the pack of the test should be loaded");
    let pack = pack.unwrap_or_default();

    let asset_count = pack.entries.len();

    const EXPECTED_ASSET_COUNT: usize = 0;
    assert_eq!(
        asset_count, EXPECTED_ASSET_COUNT,
        "the count of the assets in the loaded pack without assets should be {EXPECTED_ASSET_COUNT}, it is {asset_count}"
    );
    remove_directory_of_test(&pack_of_the_test);
}

#[test]
fn given_pack_without_assets_when_it_is_written_then_writing_succeeds() {
    const CURRENT_GAME_TITLE: &str = "test_try_write_empty_pack";
    let pack_of_the_test = make_directory_and_path_of_pack_of_test(CURRENT_GAME_TITLE);
    let written = try_write_pack(&pack_of_the_test.path, &[]);

    const EXPECTED_WRITTEN: bool = true;
    assert_eq!(
        written, EXPECTED_WRITTEN,
        "that the pack without assets is written should be {EXPECTED_WRITTEN}, it is {written}"
    );
    remove_directory_of_test(&pack_of_the_test);
}

#[test]
fn given_there_is_a_pack_in_memory_with_shader_when_shader_is_loaded_then_its_code_is_code_of_the_shader()
 {
    const CURRENT_GAME_TITLE: &str = "test_load_code_of_shader";
    let pack_of_the_test = make_directory_and_path_of_pack_of_test(CURRENT_GAME_TITLE);

    const CURRENT_ASSETS: [AssetToPack<'static>; 1] = [AssetToPack {
        name: "shaders/sprite_vertex.spirv",
        content: &[3, 2, 35, 7],
    }];
    let written = try_write_pack(&pack_of_the_test.path, &CURRENT_ASSETS);
    assert!(written, "the pack of the test should be written");
    let pack = load_pack_of_test(&pack_of_the_test);
    assert!(pack.is_some(), "the pack of the test should be loaded");
    let pack = pack.unwrap_or_default();

    let code_of_the_shader = load_code_shader(CURRENT_ASSETS[0].name, &pack);
    assert!(
        code_of_the_shader.is_some(),
        "the code of the shader of the test should be loaded"
    );
    let code_of_the_shader = code_of_the_shader.unwrap_or_default();

    const EXPECTED_CODE: &[u8] = CURRENT_ASSETS[0].content;
    assert_eq!(
        code_of_the_shader, EXPECTED_CODE,
        "the code of the shader should be {EXPECTED_CODE:?}, it is {code_of_the_shader:?}"
    );
    remove_directory_of_test(&pack_of_the_test);
}

#[test]
fn given_there_is_a_pack_in_memory_without_shader_when_shader_is_loaded_then_no_code_is_loaded() {
    const CURRENT_GAME_TITLE: &str = "test_load_missing_shader";
    let pack_of_the_test = make_directory_and_path_of_pack_of_test(CURRENT_GAME_TITLE);
    let written = try_write_pack(
        &pack_of_the_test.path,
        &[AssetToPack {
            name: "a.txt",
            content: &[1],
        }],
    );
    assert!(written, "the pack of the test should be written");
    let pack = load_pack_of_test(&pack_of_the_test);
    assert!(pack.is_some(), "the pack of the test should be loaded");
    let pack = pack.unwrap_or_default();

    let shader_loaded = load_code_shader("shaders/missing.spirv", &pack).is_some();

    const EXPECTED_SHADER_LOADED: bool = false;
    assert_eq!(
        shader_loaded, EXPECTED_SHADER_LOADED,
        "that the shader missing from the pack is loaded should be {EXPECTED_SHADER_LOADED}, it is {shader_loaded}"
    );
    remove_directory_of_test(&pack_of_the_test);
}

#[test]
#[should_panic(
    expected = "the pack entry sprite.png has the offset 16 and the size -8, which are not both 0 or more"
)]
fn given_size_of_minus_8_when_pack_entry_is_made_then_it_stops_on_assert() {
    const CURRENT_SIZE: isize = -8;
    let _pack_entry = PackEntry::new(String::from("sprite.png"), 16, CURRENT_SIZE);
}

#[test]
fn given_there_is_a_pack_in_memory_with_image_when_image_is_loaded_as_surface_then_surface_has_size_of_image()
 {
    const CURRENT_GAME_TITLE: &str = "test_load_surface_from_pack";
    let pack_of_the_test = make_directory_and_path_of_pack_of_test(CURRENT_GAME_TITLE);

    const CURRENT_BYTES_OF_A_RED_PIXEL_BMP: [u8; 58] = [
        b'B', b'M', 58, 0, 0, 0, 0, 0, 0, 0, 54, 0, 0, 0, 40, 0, 0, 0, 1, 0, 0, 0, 1, 0, 0, 0, 1,
        0, 24, 0, 0, 0, 0, 0, 4, 0, 0, 0, 0x13, 0x0b, 0, 0, 0x13, 0x0b, 0, 0, 0, 0, 0, 0, 0, 0, 0,
        0, 0, 0, 255, 0,
    ];
    const CURRENT_NAMES: [&str; 1] = ["graphics/red_pixel.bmp"];
    let written = try_write_pack(
        &pack_of_the_test.path,
        &[AssetToPack {
            name: CURRENT_NAMES[0],
            content: &CURRENT_BYTES_OF_A_RED_PIXEL_BMP,
        }],
    );
    assert!(written, "the pack of the test should be written");
    let pack = load_pack_of_test(&pack_of_the_test);
    assert!(pack.is_some(), "the pack of the test should be loaded");
    let pack = pack.unwrap_or_default();

    let surface = load_surface_from_pack(CURRENT_NAMES[0], &pack);
    remove_directory_of_test(&pack_of_the_test);
    assert!(
        surface.is_some(),
        "the image of the test should load as a surface"
    );
    let surface = surface.unwrap_or_default();
    let size_of_the_surface = glam::UVec2::new(surface.width(), surface.height()).as_ivec2();

    const EXPECTED_SIZE_OF_THE_SURFACE: glam::IVec2 = glam::IVec2::new(1, 1);
    assert_eq!(
        size_of_the_surface, EXPECTED_SIZE_OF_THE_SURFACE,
        "the size of the surface should be {EXPECTED_SIZE_OF_THE_SURFACE:?}, it is {size_of_the_surface:?}"
    );
}

#[test]
fn given_there_is_a_pack_in_memory_with_asset_that_is_no_image_when_it_is_loaded_as_surface_then_no_surface_is_loaded()
 {
    const CURRENT_GAME_TITLE: &str = "test_load_surface_of_no_image";
    let pack_of_the_test = make_directory_and_path_of_pack_of_test(CURRENT_GAME_TITLE);

    const CURRENT_NAMES: [&str; 1] = ["graphics/not_an_image.bmp"];
    let written = try_write_pack(
        &pack_of_the_test.path,
        &[AssetToPack {
            name: CURRENT_NAMES[0],
            content: &[1, 2, 3],
        }],
    );
    assert!(written, "the pack of the test should be written");
    let pack = load_pack_of_test(&pack_of_the_test);
    assert!(pack.is_some(), "the pack of the test should be loaded");
    let pack = pack.unwrap_or_default();

    let surface_loaded = load_surface_from_pack(CURRENT_NAMES[0], &pack).is_some();

    const EXPECTED_SURFACE_LOADED: bool = false;
    assert_eq!(
        surface_loaded, EXPECTED_SURFACE_LOADED,
        "that the asset that is no image loads as a surface should be {EXPECTED_SURFACE_LOADED}, it is {surface_loaded}"
    );
    remove_directory_of_test(&pack_of_the_test);
}

#[test]
fn render_given_atlases_of_4_by_2_and_2_by_8_when_atlas_array_is_created_then_its_layers_are_4_by_8()
 {
    let gpu_of_the_test = create_gpu_of_the_test();
    assert!(
        gpu_of_the_test.is_some(),
        "the GPU device of the test should be created"
    );
    let Some(gpu) = gpu_of_the_test.as_ref() else {
        return;
    };
    let wide_surface = image::DynamicImage::ImageRgba8(image::RgbaImage::new(4, 2));
    let tall_surface = image::DynamicImage::ImageRgba8(image::RgbaImage::new(2, 8));
    let surfaces = [wide_surface, tall_surface];
    let atlas_array = create_atlas_array(
        gpu,
        &surfaces,
        wgpu::TextureFormat::Rgba8Unorm,
        "utils test atlas array",
    );
    let atlas_array_created = atlas_array.is_some();
    let layer_size = atlas_array
        .as_ref()
        .map_or(glam::IVec2::ZERO, |atlas_array| atlas_array.layer_size);

    const EXPECTED_LAYER_SIZE: glam::IVec2 = glam::IVec2::new(4, 8);
    assert!(
        atlas_array_created && layer_size == EXPECTED_LAYER_SIZE,
        "the atlas array of a 4 by 2 and a 2 by 8 atlas should hold layers of {EXPECTED_LAYER_SIZE:?}, it was created {atlas_array_created} with layers of {layer_size:?}"
    );
}
