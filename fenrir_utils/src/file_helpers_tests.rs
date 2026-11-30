use std::fs;
use std::io::ErrorKind;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use super::{
    LOG_FILE_EXTENSION, PATH_SEPARATORS, copy_file, delete_tree_directory, determine_civil_time,
    determine_path_asset, format_name_log_file, format_stamp_time, is_name_an_old_log_file,
    is_path_present, make_directory, read_directory_program, remove_old_log_files,
    try_save_bytes_to_file,
};
use crate::asset_management::SHADER_BINARY_EXTENSION;

#[must_use]
fn components_to_time(
    year: i64,
    month: i64,
    day: i64,
    hour: i64,
    minute: i64,
    second: i64,
) -> Option<SystemTime> {
    let parts_are_valid = (1..=12).contains(&month)
        && (1..=31).contains(&day)
        && (0..24).contains(&hour)
        && (0..60).contains(&minute)
        && (0..60).contains(&second);
    if !parts_are_valid {
        return None;
    }

    let year_from_march = if month <= 2 { year - 1 } else { year };
    let era = year_from_march.div_euclid(400);
    let year_of_era = year_from_march.rem_euclid(400);
    let month_from_march = if month > 2 { month - 3 } else { month + 9 };
    let day_of_year = (153 * month_from_march + 2) / 5 + day - 1;
    let day_of_era = year_of_era * 365 + year_of_era / 4 - year_of_era / 100 + day_of_year;
    let days = era * 146_097 + day_of_era - 719_468;
    let seconds = days * 86_400 + hour * 3_600 + minute * 60 + second;

    let distance_to_epoch = Duration::from_secs(seconds.unsigned_abs());
    if seconds < 0 {
        UNIX_EPOCH.checked_sub(distance_to_epoch)
    } else {
        UNIX_EPOCH.checked_add(distance_to_epoch)
    }
}

#[must_use]
fn make_test_directory(name: &str) -> String {
    let result = std::env::temp_dir()
        .join(format!("{name}_{}", std::process::id()))
        .to_string_lossy()
        .into_owned();
    let remove_result = match fs::remove_dir_all(&result) {
        Err(remove_error) if remove_error.kind() == ErrorKind::NotFound => Ok(()),
        other => other,
    };
    assert!(
        remove_result.is_ok(),
        "the directory {result:?} of an earlier test should be removed: {remove_result:?}"
    );

    let make_result = fs::create_dir_all(&result);
    assert!(
        make_result.is_ok(),
        "the directory {result:?} of the test should be made: {make_result:?}"
    );

    result
}

fn remove_test_directory(directory: &str) {
    if let Err(remove_error) = fs::remove_dir_all(directory) {
        tracing::warn!("the directory {directory:?} of the test was not removed: {remove_error}");
    }
}

fn write_log_files_and_remove_old_ones(
    directory: &str,
    prefix: &str,
    names_log_files: &[&str],
    current_file: &str,
) {
    for name in names_log_files {
        let path = format!("{directory}/{name}");
        let write_result = fs::write(&path, "[DEBUG] --- a line of the run\n");
        assert!(
            write_result.is_ok(),
            "the log file {path:?} of the test should be written: {write_result:?}"
        );
    }

    remove_old_log_files(
        &format!("{directory}/"),
        prefix,
        current_file,
        LOG_FILE_EXTENSION,
    );
}

#[test]
fn given_source_file_when_it_is_copied_then_copy_holds_bytes_of_source() {
    let directory = make_test_directory("test_copy_file");
    let source = format!("{directory}/source.bin");

    const CURRENT_BYTES: [u8; 4] = [4, 3, 2, 1];
    let write_result = fs::write(&source, CURRENT_BYTES);
    assert!(
        write_result.is_ok(),
        "the source file of the test should be written"
    );
    let destination_directory = format!("{directory}/copies");
    let make_result = fs::create_dir_all(&destination_directory);
    assert!(
        make_result.is_ok(),
        "the destination of the test should be made"
    );
    let copied = copy_file(&source, &destination_directory);
    assert!(copied, "the file of the test should be copied");

    let bytes_read = fs::read(format!("{destination_directory}/source.bin"));
    assert!(
        bytes_read.is_ok(),
        "the copied file of the test should be read"
    );
    let bytes_read = bytes_read.unwrap_or_default();

    const EXPECTED_BYTES: [u8; 4] = CURRENT_BYTES;
    assert_eq!(
        bytes_read, EXPECTED_BYTES,
        "the bytes of the copied file should be {EXPECTED_BYTES:?}, they are {bytes_read:?}"
    );
    remove_test_directory(&directory);
}

#[test]
fn given_missing_directory_when_file_is_copied_into_it_then_copy_is_on_disk() {
    let directory = make_test_directory("test_copy_file_missing_directory");
    let source = format!("{directory}/source.bin");
    let write_result = fs::write(&source, [1_u8]);
    assert!(
        write_result.is_ok(),
        "the source file of the test should be written"
    );
    let destination_directory = format!("{directory}/new/copies");
    let copied = copy_file(&source, &destination_directory);
    assert!(copied, "the file of the test should be copied");

    let present = is_path_present(&format!("{destination_directory}/source.bin"));
    assert!(present.is_some(), "the copy should be inspected");
    let present = present.unwrap_or_default();

    const EXPECTED_PRESENT: bool = true;
    assert_eq!(
        present, EXPECTED_PRESENT,
        "that the copy in the directory that was missing is on the disk should be {EXPECTED_PRESENT}, it is {present}"
    );
    remove_test_directory(&directory);
}

#[test]
fn given_current_and_two_old_log_files_when_old_log_files_are_removed_then_current_log_file_is_kept()
 {
    let directory = make_test_directory("test_keep_current_log_file");
    let current_file = format!("pong_20261015_090530{LOG_FILE_EXTENSION}");
    let current_newest_old_file = format!("pong_20261014_090530{LOG_FILE_EXTENSION}");
    let current_oldest_file = format!("pong_20261013_090530{LOG_FILE_EXTENSION}");

    const CURRENT_PREFIX: &str = "pong";
    write_log_files_and_remove_old_ones(
        &directory,
        CURRENT_PREFIX,
        &[
            &current_oldest_file,
            &current_newest_old_file,
            &current_file,
        ],
        &current_file,
    );

    let current_is_kept = is_path_present(&format!("{directory}/{current_file}"));
    assert!(
        current_is_kept.is_some(),
        "the current log file should be inspected"
    );
    let current_is_kept = current_is_kept.unwrap_or_default();

    const EXPECTED_CURRENT_IS_KEPT: bool = true;
    assert_eq!(
        current_is_kept, EXPECTED_CURRENT_IS_KEPT,
        "that the current log file is kept should be {EXPECTED_CURRENT_IS_KEPT}, it is {current_is_kept}"
    );
    remove_test_directory(&directory);
}

#[test]
fn given_current_log_file_when_it_is_checked_for_old_log_file_then_it_is_not_old() {
    let current_file = format!("pong_20261015_090530{LOG_FILE_EXTENSION}");

    const CURRENT_PREFIX: &str = "pong";
    let old_log_file = is_name_an_old_log_file(
        &current_file,
        CURRENT_PREFIX,
        &current_file,
        LOG_FILE_EXTENSION,
    );

    const EXPECTED_OLD_LOG_FILE: bool = false;
    assert_eq!(
        old_log_file, EXPECTED_OLD_LOG_FILE,
        "that the current log file is an old log file should be {EXPECTED_OLD_LOG_FILE}, it is {old_log_file}"
    );
}

#[test]
fn given_directory_tree_with_file_when_it_is_deleted_then_it_is_not_on_disk() {
    let directory = make_test_directory("test_delete_tree_directory");
    let path = format!("{directory}/tree/branch");
    let make_result = fs::create_dir_all(&path);
    assert!(make_result.is_ok(), "the tree of the test should be made");
    let write_result = fs::write(format!("{path}/leaf.txt"), "leaf");
    assert!(
        write_result.is_ok(),
        "the file in the tree of the test should be written"
    );
    let tree = format!("{directory}/tree");
    let deleted = delete_tree_directory(&tree);
    assert!(deleted, "the tree of the test should be deleted");

    let present = is_path_present(&tree);
    assert!(present.is_some(), "the deleted tree should be inspected");
    let present = present.unwrap_or_default();

    const EXPECTED_PRESENT: bool = false;
    assert_eq!(
        present, EXPECTED_PRESENT,
        "that the deleted tree is on the disk should be {EXPECTED_PRESENT}, it is {present}"
    );
    remove_test_directory(&directory);
}

#[test]
fn given_missing_directory_when_it_is_deleted_then_deleting_succeeds() {
    let directory = make_test_directory("test_delete_missing_directory");
    let path = format!("{directory}/missing");
    let deleted = delete_tree_directory(&path);

    const EXPECTED_DELETED: bool = true;
    assert_eq!(
        deleted, EXPECTED_DELETED,
        "that deleting the missing directory succeeds should be {EXPECTED_DELETED}, it is {deleted}"
    );
    remove_test_directory(&directory);
}

#[test]
fn given_running_program_when_its_directory_is_read_then_directory_is_on_disk() {
    let directory_program = read_directory_program();
    assert!(
        directory_program.is_some(),
        "the directory of the test program should be found"
    );
    let directory_program = directory_program.unwrap_or_default();
    let present = is_path_present(&directory_program);
    assert!(
        present.is_some(),
        "the directory of the test program should be inspected"
    );
    let present = present.unwrap_or_default();

    const EXPECTED_PRESENT: bool = true;
    assert_eq!(
        present, EXPECTED_PRESENT,
        "that the directory {directory_program:?} of the program is on the disk should be {EXPECTED_PRESENT}, it is {present}"
    );
}

#[test]
fn given_running_program_when_its_directory_is_read_then_directory_has_no_trailing_separator() {
    let directory_program = read_directory_program();
    assert!(
        directory_program
            .as_ref()
            .is_some_and(|directory_program| !directory_program.is_empty()),
        "the directory of the program should be found"
    );
    let directory_program = directory_program.unwrap_or_default();

    let ends_with_a_separator =
        directory_program.ends_with(|character| PATH_SEPARATORS.contains(character));

    const EXPECTED_ENDS_WITH_A_SEPARATOR: bool = false;
    assert_eq!(
        ends_with_a_separator, EXPECTED_ENDS_WITH_A_SEPARATOR,
        "that the directory {directory_program:?} of the program ends with a separator should be {EXPECTED_ENDS_WITH_A_SEPARATOR}, it is {ends_with_a_separator}"
    );
}

#[test]
fn given_log_file_of_earlier_run_when_it_is_checked_for_old_log_file_then_it_is_old() {
    let current_file = format!("pong_20261015_090530{LOG_FILE_EXTENSION}");
    let current_name_earlier_run = format!("pong_20261014_120000{LOG_FILE_EXTENSION}");

    const CURRENT_PREFIX: &str = "pong";
    let old_log_file = is_name_an_old_log_file(
        &current_name_earlier_run,
        CURRENT_PREFIX,
        &current_file,
        LOG_FILE_EXTENSION,
    );

    const EXPECTED_OLD_LOG_FILE: bool = true;
    assert_eq!(
        old_log_file, EXPECTED_OLD_LOG_FILE,
        "that the log file of an earlier run is an old log file should be {EXPECTED_OLD_LOG_FILE}, it is {old_log_file}"
    );
}

#[test]
fn given_existing_directory_when_it_is_made_then_making_succeeds() {
    let directory = make_test_directory("test_make_existing_directory");
    let made = make_directory(&directory);

    const EXPECTED_MADE: bool = true;
    assert_eq!(
        made, EXPECTED_MADE,
        "that making the existing directory succeeds should be {EXPECTED_MADE}, it is {made}"
    );
    remove_test_directory(&directory);
}

#[test]
fn given_missing_path_when_it_is_inspected_then_inspection_succeeds() {
    let directory = make_test_directory("test_is_path_inspected");
    let path = format!("{directory}/missing.txt");
    let inspected = is_path_present(&path).is_some();

    const EXPECTED_INSPECTED: bool = true;
    assert_eq!(
        inspected, EXPECTED_INSPECTED,
        "that the missing path is inspected should be {EXPECTED_INSPECTED}, it is {inspected}"
    );
    remove_test_directory(&directory);
}

#[test]
fn given_missing_path_when_it_is_inspected_then_path_is_not_present() {
    let directory = make_test_directory("test_is_path_not_present");
    let path = format!("{directory}/missing.txt");
    let present = is_path_present(&path);
    assert!(present.is_some(), "the missing path should be inspected");
    let present = present.unwrap_or_default();

    const EXPECTED_PRESENT: bool = false;
    assert_eq!(
        present, EXPECTED_PRESENT,
        "that the missing path is present should be {EXPECTED_PRESENT}, it is {present}"
    );
    remove_test_directory(&directory);
}

#[test]
fn given_directory_title_and_time_when_log_file_name_is_made_then_it_joins_directory_title_and_stamp()
 {
    const CURRENT_DAY: i64 = 15;
    const CURRENT_HOUR: i64 = 9;
    const CURRENT_MINUTE: i64 = 5;
    const CURRENT_MONTH: i64 = 10;
    const CURRENT_SECOND: i64 = 30;
    const CURRENT_YEAR: i64 = 2026;
    let created = components_to_time(
        CURRENT_YEAR,
        CURRENT_MONTH,
        CURRENT_DAY,
        CURRENT_HOUR,
        CURRENT_MINUTE,
        CURRENT_SECOND,
    );
    assert!(
        created.is_some(),
        "the time of the test should be made from its parts"
    );
    let created = created.unwrap_or(UNIX_EPOCH);

    const CURRENT_DIRECTORY: &str = "logs/";
    const CURRENT_TITLE: &str = "pong";
    let name = format_name_log_file(
        CURRENT_DIRECTORY,
        CURRENT_TITLE,
        created,
        LOG_FILE_EXTENSION,
    );

    const EXPECTED_NAME: &str = "logs/pong_20261015_090530.log";
    assert_eq!(
        name, EXPECTED_NAME,
        "the name of the log file should be {EXPECTED_NAME:?}, it is {name:?}"
    );
}

#[test]
fn given_title_and_time_without_directory_when_log_file_name_is_made_then_it_starts_with_title() {
    let created = components_to_time(2026, 10, 15, 9, 5, 30);
    assert!(
        created.is_some(),
        "the time of the test should be made from its parts"
    );
    let created = created.unwrap_or(UNIX_EPOCH);

    const CURRENT_DIRECTORY: &str = "";
    const CURRENT_TITLE: &str = "pong";
    let name = format_name_log_file(
        CURRENT_DIRECTORY,
        CURRENT_TITLE,
        created,
        LOG_FILE_EXTENSION,
    );

    const EXPECTED_NAME: &str = "pong_20261015_090530.log";
    assert_eq!(
        name, EXPECTED_NAME,
        "the name of the log file without a directory should be {EXPECTED_NAME:?}, it is {name:?}"
    );
}

#[test]
fn given_missing_nested_directory_when_it_is_made_then_it_is_on_disk() {
    let directory = make_test_directory("test_make_directory");
    let path = format!("{directory}/outer/inner");
    let made = make_directory(&path);
    assert!(made, "the nested directory of the test should be made");

    let info = fs::metadata(&path);
    assert!(
        info.is_ok(),
        "the nested directory {path:?} should be inspected: {info:?}"
    );
    let present = info.is_ok_and(|info| info.is_dir());

    const EXPECTED_PRESENT: bool = true;
    assert_eq!(
        present, EXPECTED_PRESENT,
        "that the nested directory is on the disk should be {EXPECTED_PRESENT}, it is {present}"
    );
    remove_test_directory(&directory);
}

#[test]
fn given_current_and_two_old_log_files_when_old_log_files_are_removed_then_newest_old_log_file_is_kept()
 {
    let directory = make_test_directory("test_keep_newest_old_log_file");
    let current_file = format!("pong_20261015_090530{LOG_FILE_EXTENSION}");
    let current_newest_old_file = format!("pong_20261014_090530{LOG_FILE_EXTENSION}");
    let current_oldest_file = format!("pong_20261013_090530{LOG_FILE_EXTENSION}");

    const CURRENT_PREFIX: &str = "pong";
    write_log_files_and_remove_old_ones(
        &directory,
        CURRENT_PREFIX,
        &[
            &current_oldest_file,
            &current_newest_old_file,
            &current_file,
        ],
        &current_file,
    );

    let newest_old_is_kept = is_path_present(&format!("{directory}/{current_newest_old_file}"));
    assert!(
        newest_old_is_kept.is_some(),
        "the newest old log file should be inspected"
    );
    let newest_old_is_kept = newest_old_is_kept.unwrap_or_default();

    const EXPECTED_NEWEST_OLD_IS_KEPT: bool = true;
    assert_eq!(
        newest_old_is_kept, EXPECTED_NEWEST_OLD_IS_KEPT,
        "that the newest old log file is kept should be {EXPECTED_NEWEST_OLD_IS_KEPT}, it is {newest_old_is_kept}"
    );
    remove_test_directory(&directory);
}

#[test]
fn given_current_and_two_old_log_files_when_old_log_files_are_removed_then_oldest_old_log_file_is_removed()
 {
    let directory = make_test_directory("test_remove_oldest_log_file");
    let current_file = format!("pong_20261015_090530{LOG_FILE_EXTENSION}");
    let current_newest_old_file = format!("pong_20261014_090530{LOG_FILE_EXTENSION}");
    let current_oldest_file = format!("pong_20261013_090530{LOG_FILE_EXTENSION}");

    const CURRENT_PREFIX: &str = "pong";
    write_log_files_and_remove_old_ones(
        &directory,
        CURRENT_PREFIX,
        &[
            &current_oldest_file,
            &current_newest_old_file,
            &current_file,
        ],
        &current_file,
    );

    let oldest_is_kept = is_path_present(&format!("{directory}/{current_oldest_file}"));
    assert!(
        oldest_is_kept.is_some(),
        "the oldest log file should be inspected"
    );
    let oldest_is_kept = oldest_is_kept.unwrap_or_default();

    const EXPECTED_OLDEST_IS_KEPT: bool = false;
    assert_eq!(
        oldest_is_kept, EXPECTED_OLDEST_IS_KEPT,
        "that the oldest log file is kept should be {EXPECTED_OLDEST_IS_KEPT}, it is {oldest_is_kept}"
    );
    remove_test_directory(&directory);
}

#[test]
fn given_directory_and_file_name_when_asset_path_is_made_then_it_joins_directory_and_file() {
    let current_file = format!("sprite_vertex{SHADER_BINARY_EXTENSION}");

    const CURRENT_DIRECTORY: &str = "shaders";
    let path = determine_path_asset(CURRENT_DIRECTORY, &current_file);

    const EXPECTED_PATH: &str = "shaders/sprite_vertex.wgsl";
    assert_eq!(
        path, EXPECTED_PATH,
        "the path of the asset should be {EXPECTED_PATH:?}, it is {path:?}"
    );
}

#[test]
fn given_file_name_without_directory_when_asset_path_is_made_then_it_starts_with_separator() {
    let current_file = format!("sprite_vertex{SHADER_BINARY_EXTENSION}");

    const CURRENT_DIRECTORY: &str = "";
    let path = determine_path_asset(CURRENT_DIRECTORY, &current_file);

    const EXPECTED_PATH: &str = "/sprite_vertex.wgsl";
    assert_eq!(
        path, EXPECTED_PATH,
        "the path of the asset without a directory should be {EXPECTED_PATH:?}, it is {path:?}"
    );
}

#[test]
fn given_path_without_file_when_bytes_are_saved_to_it_then_file_holds_those_bytes() {
    let directory_program = read_directory_program();
    assert!(
        directory_program.is_some(),
        "the directory of the test program should be found"
    );
    let directory_program = directory_program.unwrap_or_default();

    const CURRENT_NAME_FILE: &str = "test_try_save_bytes_to_file.bin";
    let path = format!("{directory_program}/{CURRENT_NAME_FILE}");

    const CURRENT_BYTES: [u8; 4] = [1, 2, 3, 4];
    let saved = try_save_bytes_to_file(&path, &CURRENT_BYTES);
    assert!(saved, "the bytes of the test should be saved");

    let bytes_read = fs::read(&path);
    assert!(
        bytes_read.is_ok(),
        "the saved file of the test should be read"
    );
    let bytes_read = bytes_read.unwrap_or_default();

    const EXPECTED_BYTES: [u8; 4] = CURRENT_BYTES;
    assert_eq!(
        bytes_read, EXPECTED_BYTES,
        "the bytes read back should be {EXPECTED_BYTES:?}, they are {bytes_read:?}"
    );
    if let Err(remove_error) = fs::remove_file(&path)
        && remove_error.kind() != ErrorKind::NotFound
    {
        tracing::warn!("the file {path:?} of the test was not removed: {remove_error}");
    }
}

#[test]
fn given_existing_file_when_bytes_are_saved_over_it_then_file_holds_new_bytes() {
    let directory = make_test_directory("test_save_bytes_over_file");
    let path = format!("{directory}/saved.bin");
    let write_result = fs::write(&path, [9_u8, 9, 9, 9, 9, 9]);
    assert!(
        write_result.is_ok(),
        "the existing file of the test should be written"
    );

    const CURRENT_BYTES: [u8; 2] = [1, 2];
    let saved = try_save_bytes_to_file(&path, &CURRENT_BYTES);
    assert!(saved, "the bytes of the test should be saved");

    let bytes_read = fs::read(&path);
    assert!(
        bytes_read.is_ok(),
        "the saved file of the test should be read"
    );
    let bytes_read = bytes_read.unwrap_or_default();

    const EXPECTED_BYTES: [u8; 2] = CURRENT_BYTES;
    assert_eq!(
        bytes_read, EXPECTED_BYTES,
        "the bytes of the file saved over an existing one should be {EXPECTED_BYTES:?}, they are {bytes_read:?}"
    );
    remove_test_directory(&directory);
}

#[test]
fn given_current_and_one_old_log_file_when_old_log_files_are_removed_then_old_log_file_is_kept() {
    let directory = make_test_directory("test_keep_single_old_log_file");
    let current_file = format!("pong_20261015_090530{LOG_FILE_EXTENSION}");
    let current_old_file = format!("pong_20261014_090530{LOG_FILE_EXTENSION}");

    const CURRENT_PREFIX: &str = "pong";
    write_log_files_and_remove_old_ones(
        &directory,
        CURRENT_PREFIX,
        &[&current_old_file, &current_file],
        &current_file,
    );

    let old_is_kept = is_path_present(&format!("{directory}/{current_old_file}"));
    assert!(
        old_is_kept.is_some(),
        "the old log file should be inspected"
    );
    let old_is_kept = old_is_kept.unwrap_or_default();

    const EXPECTED_OLD_IS_KEPT: bool = true;
    assert_eq!(
        old_is_kept, EXPECTED_OLD_IS_KEPT,
        "that the single old log file is kept should be {EXPECTED_OLD_IS_KEPT}, it is {old_is_kept}"
    );
    remove_test_directory(&directory);
}

#[test]
fn given_time_when_stamp_is_made_then_it_holds_date_and_clock() {
    const CURRENT_DAY: i64 = 15;
    const CURRENT_HOUR: i64 = 9;
    const CURRENT_MINUTE: i64 = 5;
    const CURRENT_MONTH: i64 = 10;
    const CURRENT_SECOND: i64 = 30;
    const CURRENT_YEAR: i64 = 2026;
    let created = components_to_time(
        CURRENT_YEAR,
        CURRENT_MONTH,
        CURRENT_DAY,
        CURRENT_HOUR,
        CURRENT_MINUTE,
        CURRENT_SECOND,
    );
    assert!(
        created.is_some(),
        "the time of the test should be made from its parts"
    );
    let created = created.unwrap_or(UNIX_EPOCH);
    let stamp = format_stamp_time(created);

    const EXPECTED_STAMP: &str = "20261015_090530";
    assert_eq!(
        stamp, EXPECTED_STAMP,
        "the stamp of the time should be {EXPECTED_STAMP:?}, it is {stamp:?}"
    );
}

#[test]
fn given_first_second_of_year_when_stamp_is_made_then_it_is_padded_with_zeros() {
    let created = components_to_time(2026, 1, 1, 0, 0, 0);
    assert!(
        created.is_some(),
        "the time of the test should be made from its parts"
    );
    let created = created.unwrap_or(UNIX_EPOCH);
    let stamp = format_stamp_time(created);

    const EXPECTED_STAMP: &str = "20260101_000000";
    assert_eq!(
        stamp, EXPECTED_STAMP,
        "the stamp of the first second of the year should be {EXPECTED_STAMP:?}, it is {stamp:?}"
    );
}

#[test]
fn given_time_of_system_clock_when_civil_time_is_determined_then_year_is_at_least_2000() {
    let time_of_system_clock = SystemTime::now();

    let year = determine_civil_time(time_of_system_clock).year;

    const EXPECTED_YEAR_AT_LEAST: i64 = 2000;
    assert!(
        year >= EXPECTED_YEAR_AT_LEAST,
        "the year of the time of the system clock should be at least {EXPECTED_YEAR_AT_LEAST}, it is {year}"
    );
}

#[test]
fn given_file_when_it_is_written_then_it_is_present() {
    let directory = make_test_directory("test_is_path_present");
    let path = format!("{directory}/present.txt");
    let write_result = fs::write(&path, "present");
    assert!(
        write_result.is_ok(),
        "the file of the test should be written"
    );
    let present = is_path_present(&path);
    assert!(present.is_some(), "the written file should be inspected");
    let present = present.unwrap_or_default();

    const EXPECTED_PRESENT: bool = true;
    assert_eq!(
        present, EXPECTED_PRESENT,
        "that the written file is present should be {EXPECTED_PRESENT}, it is {present}"
    );
    remove_test_directory(&directory);
}
