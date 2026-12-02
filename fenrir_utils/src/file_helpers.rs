//! File, directory and log file helpers.

use std::fs::{self, File};
use std::io::ErrorKind;
use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

/// The extension of a log file.
pub const LOG_FILE_EXTENSION: &str = ".log";
/// The characters that separate the parts of a path.
pub const PATH_SEPARATORS: &str = "/\\";

/// Copies a file into a directory, which is made first when it is missing.
///
/// Returns whether the file is copied.
#[must_use]
pub fn copy_file(source: &str, destination_directory: &str) -> bool {
    tracing::debug!("files | copy {source} to {destination_directory}");
    if let Err(make_error) = fs::create_dir_all(destination_directory) {
        tracing::error!(
            "files | {source} was not copied, the directory {destination_directory} was not made: {make_error}"
        );
        return false;
    }

    let name = determine_base_name(source);
    let destination = format!("{destination_directory}/{name}");
    if let Err(copy_error) = fs::copy(source, &destination) {
        tracing::error!("files | {source} was not copied to {destination}: {copy_error}");
        return false;
    }

    tracing::debug!("files | {source} is copied to {destination}");
    true
}

/// Deletes a directory with everything in it.
///
/// Returns whether the directory is gone, which is also so when it did not exist.
#[must_use]
pub fn delete_tree_directory(path: &str) -> bool {
    tracing::debug!("files | delete the directory {path}");
    match fs::metadata(path) {
        Ok(_) => {}
        Err(stat_error) if stat_error.kind() == ErrorKind::NotFound => {
            tracing::debug!("files | the directory {path} does not exist, nothing to delete");
            return true;
        }
        Err(stat_error) => {
            tracing::warn!(
                "files | the directory {path} was not deleted, it could not be inspected: {stat_error}"
            );
            return false;
        }
    }

    if let Err(remove_error) = fs::remove_dir_all(path) {
        tracing::warn!(
            "files | the directory {path} was not deleted, close the program that uses it: {remove_error}"
        );
        return false;
    }

    tracing::debug!("files | the directory {path} is deleted");
    true
}

/// Returns the path of an asset file in a directory.
#[must_use]
pub fn determine_path_asset(directory: &str, file: &str) -> String {
    format!("{directory}/{file}")
}

/// Returns the name of a log file: the directory, the title, the time stamp of its creation and
/// the extension.
#[must_use]
pub fn format_name_log_file(
    directory: &str,
    title: &str,
    created: SystemTime,
    log_file_extension: &str,
) -> String {
    let stamp = format_stamp_time(created);

    format!("{directory}{title}_{stamp}{log_file_extension}")
}

/// A log file that is open for writing, the directory it is in and its name.
#[derive(Debug)]
pub struct LogFile {
    /// The open file.
    pub file: File,
    /// The directory of the file: empty, or ending with a separator.
    pub directory: String,
    /// The name of the file, without its directory.
    pub name: String,
}

/// Creates a new log file of a title beside the program, named with the title and the time it is
/// created.
///
/// # Errors
///
/// Returns the error of the file system when the file could not be created.
#[must_use = "the log file is written through the file it returns"]
pub fn create_log_file_beside_program(title: &str) -> std::io::Result<LogFile> {
    let directory =
        read_directory_program().map_or_else(String::new, |directory| format!("{directory}/"));
    let path = format_name_log_file(&directory, title, SystemTime::now(), LOG_FILE_EXTENSION);
    let file = File::create(&path)?;
    let name = path.get(directory.len()..).unwrap_or_default().to_owned();

    Ok(LogFile {
        file,
        directory,
        name,
    })
}

/// Returns whether a path is on the disk, or `None` when the path could not be inspected.
#[must_use]
pub fn is_path_present(path: &str) -> Option<bool> {
    tracing::debug!("files | inspect the path {path}");
    match fs::metadata(path) {
        Ok(_) => {
            tracing::debug!("files | the path {path} is present");
            Some(true)
        }
        Err(stat_error) if stat_error.kind() == ErrorKind::NotFound => {
            tracing::debug!("files | the path {path} is not present");
            Some(false)
        }
        Err(_) => None,
    }
}

/// Makes a directory and every missing directory above it.
///
/// Returns whether the directory is made, which is also so when it was already there.
#[must_use]
pub fn make_directory(path: &str) -> bool {
    tracing::debug!("files | make the directory {path}");
    if let Err(make_error) = fs::create_dir_all(path) {
        tracing::warn!("files | the directory {path} was not made: {make_error}");
        return false;
    }

    tracing::debug!("files | the directory {path} is made");
    true
}

/// Returns the directory of the running program, without a trailing separator, or `None` when it
/// could not be read.
#[must_use]
pub fn read_directory_program() -> Option<String> {
    tracing::debug!("files | read the directory of the program");
    let path_program = match std::env::current_exe() {
        Ok(path_program) => path_program,
        Err(base_path_error) => {
            tracing::warn!("files | the directory of the program was not read: {base_path_error}");
            return None;
        }
    };
    let Some(base_path) = path_program.parent().and_then(Path::to_str) else {
        tracing::warn!(
            "files | the directory of the program was not read: {path_program:?} has no directory that is UTF-8"
        );
        return None;
    };

    let result = base_path
        .trim_end_matches(|character| PATH_SEPARATORS.contains(character))
        .to_owned();

    tracing::debug!("files | the directory of the program is {result}");
    Some(result)
}

/// Removes the old log files of a prefix in a directory, except the current one and the newest
/// old one.
///
/// The directory is empty or ends with a separator.
pub fn remove_old_log_files(
    directory: &str,
    prefix: &str,
    current_file: &str,
    log_file_extension: &str,
) {
    let path = if directory.is_empty() { "." } else { directory };

    tracing::debug!("files | remove the old log files of {prefix} in {path}");
    let entries = match fs::read_dir(path) {
        Ok(entries) => entries,
        Err(read_error) => {
            tracing::warn!(
                "files | the old log files in {path} were not removed, the directory was not read: {read_error}"
            );
            return;
        }
    };

    let mut names_old_log_files = Vec::new();
    for entry in entries {
        let kind_and_name = entry.and_then(|entry| {
            let file_type = entry.file_type()?;
            Ok((file_type.is_dir(), entry.file_name()))
        });
        let (is_directory, name) = match kind_and_name {
            Ok(kind_and_name) => kind_and_name,
            Err(read_error) => {
                tracing::warn!(
                    "files | the old log files in {path} were not removed, the directory was not read: {read_error}"
                );
                return;
            }
        };
        if is_directory {
            continue;
        }

        let Ok(name) = name.into_string() else {
            continue;
        };
        if !is_name_an_old_log_file(&name, prefix, current_file, log_file_extension) {
            continue;
        }

        names_old_log_files.push(name);
    }

    const OLDER_LOG_FILES_KEPT: usize = 1;
    if names_old_log_files.len() <= OLDER_LOG_FILES_KEPT {
        tracing::debug!("files | no old log file of {prefix} is removed");
        return;
    }

    names_old_log_files.sort();
    let count_removed = names_old_log_files.len() - OLDER_LOG_FILES_KEPT;
    for name_old_log_file in names_old_log_files.iter().take(count_removed) {
        let path_old_log_file = format!("{directory}{name_old_log_file}");
        if let Err(remove_error) = fs::remove_file(&path_old_log_file) {
            tracing::warn!(
                "files | the old log file {path_old_log_file} was not removed: {remove_error}"
            );
            return;
        }
    }

    tracing::debug!("files | {count_removed} old log files of {prefix} are removed");
}

/// Saves bytes to a file, which replaces a file that is already there.
///
/// Returns whether the bytes are saved.
#[must_use]
pub fn try_save_bytes_to_file(path: &str, data: &[u8]) -> bool {
    tracing::debug!("files | save {} bytes to the file {path}", data.len());
    if let Err(save_error) = fs::write(path, data) {
        tracing::warn!(
            "files | {} bytes were not saved to the file {path}: {save_error}",
            data.len()
        );
        return false;
    }

    tracing::debug!("files | {} bytes are saved to the file {path}", data.len());
    true
}

/// A date and time in UTC, in the proleptic Gregorian calendar.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct CivilTime {
    /// The year.
    year: i64,
    /// The month, from 1 to 12.
    month: i64,
    /// The day of the month, from 1.
    day: i64,
    /// The hour, from 0 to 23.
    hour: i64,
    /// The minute, from 0 to 59.
    minute: i64,
    /// The second, from 0 to 59.
    second: i64,
}

/// Returns the last part of a path, without trailing separators, or `.` when the path has only
/// separators or is empty.
#[must_use]
fn determine_base_name(path: &str) -> &str {
    let trimmed = path.trim_end_matches(|character| PATH_SEPARATORS.contains(character));
    if trimmed.is_empty() {
        return ".";
    }

    trimmed
        .rsplit(|character| PATH_SEPARATORS.contains(character))
        .next()
        .unwrap_or_default()
}

/// Returns the date and time in UTC of a point in time.
#[must_use]
fn determine_civil_time(time: SystemTime) -> CivilTime {
    let seconds = determine_seconds_since_epoch(time);

    const SECONDS_PER_DAY: i64 = 86_400;
    let days = seconds.div_euclid(SECONDS_PER_DAY);
    let second_of_day = seconds.rem_euclid(SECONDS_PER_DAY);

    const DAYS_FROM_YEAR_0_MARCH_TO_EPOCH: i64 = 719_468;
    let days_from_year_0_march = days + DAYS_FROM_YEAR_0_MARCH_TO_EPOCH;

    const DAYS_PER_ERA: i64 = 146_097;
    let era = days_from_year_0_march.div_euclid(DAYS_PER_ERA);
    let day_of_era = days_from_year_0_march.rem_euclid(DAYS_PER_ERA);
    let year_of_era =
        (day_of_era - day_of_era / 1_460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let month_from_march = (5 * day_of_year + 2) / 153;
    let day = day_of_year - (153 * month_from_march + 2) / 5 + 1;
    let month = if month_from_march < 10 {
        month_from_march + 3
    } else {
        month_from_march - 9
    };
    let year = year_of_era + era * 400 + i64::from(month <= 2);

    const SECONDS_PER_HOUR: i64 = 3_600;
    const SECONDS_PER_MINUTE: i64 = 60;
    CivilTime {
        year,
        month,
        day,
        hour: second_of_day / SECONDS_PER_HOUR,
        minute: second_of_day % SECONDS_PER_HOUR / SECONDS_PER_MINUTE,
        second: second_of_day % SECONDS_PER_MINUTE,
    }
}

/// Returns the whole seconds from the Unix epoch to a point in time, rounded down, so they are
/// below 0 before the epoch.
#[must_use]
fn determine_seconds_since_epoch(time: SystemTime) -> i64 {
    match time.duration_since(UNIX_EPOCH) {
        Ok(since_epoch) => i64::try_from(since_epoch.as_secs()).unwrap_or(i64::MAX),
        Err(before_epoch) => {
            let before_epoch = before_epoch.duration();
            let seconds = i64::try_from(before_epoch.as_secs()).unwrap_or(i64::MAX);
            if before_epoch.subsec_nanos() > 0 {
                -seconds - 1
            } else {
                -seconds
            }
        }
    }
}

/// Returns the time stamp of a log file name, `yyyymmdd_hhmmss` in UTC.
#[must_use]
fn format_stamp_time(created: SystemTime) -> String {
    let civil_time = determine_civil_time(created);

    format!(
        "{:04}{:02}{:02}_{:02}{:02}{:02}",
        civil_time.year,
        civil_time.month,
        civil_time.day,
        civil_time.hour,
        civil_time.minute,
        civil_time.second
    )
}

/// Returns whether a file name is a log file of the prefix, `<prefix>_<yyyymmdd_hhmmss><extension>`,
/// other than the current log file.
#[must_use]
fn is_name_an_old_log_file(
    name: &str,
    prefix: &str,
    current_file: &str,
    log_file_extension: &str,
) -> bool {
    let name_is_current_file = name == current_file;

    const LOG_DATE_DIGITS: usize = 8;
    const LOG_TIME_DIGITS: usize = 6;
    const STAMP_LENGTH: usize = LOG_DATE_DIGITS + "_".len() + LOG_TIME_DIGITS;
    let name_has_length_a_log_file =
        name.len() == prefix.len() + "_".len() + STAMP_LENGTH + log_file_extension.len();
    if name_is_current_file || !name_has_length_a_log_file {
        return false;
    }

    let name_bytes = name.as_bytes();
    let name_starts_with_prefix = name.starts_with(prefix);
    let underscore_follows_prefix = name_bytes.get(prefix.len()) == Some(&b'_');
    let name_ends_with_extension = name.ends_with(log_file_extension);
    if !name_starts_with_prefix || !underscore_follows_prefix || !name_ends_with_extension {
        return false;
    }

    let start_stamp = prefix.len() + "_".len();
    let Some(stamp) = name_bytes.get(start_stamp..start_stamp + STAMP_LENGTH) else {
        return false;
    };

    stamp.iter().enumerate().all(|(index, &character)| {
        if index == LOG_DATE_DIGITS {
            character == b'_'
        } else {
            character.is_ascii_digit()
        }
    })
}

#[cfg(test)]
#[path = "file_helpers_tests.rs"]
mod tests;
