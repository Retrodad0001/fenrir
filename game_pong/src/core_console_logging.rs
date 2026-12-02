//! The log of pong on the console and in a log file.

use std::sync::Mutex;

use fenrir_utils::file_helpers::{
    LOG_FILE_EXTENSION, create_log_file_beside_program, remove_old_log_files,
};
use std::time::{SystemTime, UNIX_EPOCH};
use tracing_subscriber::layer::SubscriberExt;
use tracing_subscriber::util::SubscriberInitExt;

use tracing_subscriber::EnvFilter;

/// Starts the log on the console and in a new log file beside the program, which write debug
/// lines in a debug build and warnings and errors in a release build. The two newest log files
/// stay; older ones are removed. The tests log to the console only. A log that another part of
/// the program already started stays.
pub(crate) fn start_logging(game_title: &str, game_version: &str) {
    let log_filter = if cfg!(debug_assertions) {
        const LOG_FILTER_OF_DEBUG_BUILD: &str = "warn,game_pong=debug,fenrir_utils=debug";
        LOG_FILTER_OF_DEBUG_BUILD
    } else {
        const LOG_FILTER_OF_RELEASE_BUILD: &str = "warn";
        LOG_FILTER_OF_RELEASE_BUILD
    };

    let filter = EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new(log_filter));
    let mut place_of_the_log_file = None;
    let mut error_of_the_log_file = None;
    let file_layer = match (!cfg!(test)).then(|| create_log_file_beside_program(game_title)) {
        Some(Ok(log_file)) => {
            place_of_the_log_file = Some((log_file.directory, log_file.name));
            Some(
                tracing_subscriber::fmt::layer()
                    .with_ansi(false)
                    .with_writer(Mutex::new(log_file.file)),
            )
        }
        Some(Err(create_error)) => {
            error_of_the_log_file = Some(create_error);
            None
        }
        None => None,
    };
    let console_layer = (!cfg!(test)).then(tracing_subscriber::fmt::layer);
    let test_layer = cfg!(test).then(|| tracing_subscriber::fmt::layer().with_test_writer());
    let started = tracing_subscriber::registry()
        .with(filter)
        .with(console_layer)
        .with(test_layer)
        .with(file_layer)
        .try_init();
    if started.is_err() {
        tracing::debug!("pong | the log was already started");
    }

    tracing::debug!("{game_title} | {game_title} has started");
    if cfg!(debug_assertions) {
        tracing::debug!("{game_title}");
        tracing::debug!("{game_title} | version {game_version}");
        let created = determine_civil_time(SystemTime::now());
        tracing::debug!(
            "pong | debug logging started at {:04}-{:02}-{:02} {:02}:{:02}:{:02}",
            created.year,
            created.month,
            created.day,
            created.hour,
            created.minute,
            created.second
        );
    }

    if let Some(create_error) = error_of_the_log_file {
        tracing::warn!(
            "pong | the log file could not be created, so the log only goes to the console: {create_error}"
        );
    }
    if let Some((directory, name)) = place_of_the_log_file {
        tracing::debug!("pong | the log is also written to {directory}{name}");
        if directory.is_empty() {
            tracing::warn!(
                "pong | the directory of the program was not read, so the log file is in the working directory"
            );
        }
        remove_old_log_files(&directory, game_title, &name, LOG_FILE_EXTENSION);
    }
}

/// Writes the last line of the log.
pub(crate) fn stop_logging() {
    tracing::debug!("pong | quit");
}

/// A time of the calendar in UTC.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct CivilTime {
    /// The year.
    year: i64,
    /// The month of the year, from 1 to 12.
    month: i64,
    /// The day of the month, from 1.
    day: i64,
    /// The hour of the day, from 0 to 23.
    hour: i64,
    /// The minute of the hour, from 0 to 59.
    minute: i64,
    /// The second of the minute, from 0 to 59.
    second: i64,
}

/// Returns the date and the clock in UTC of a time, as the Odin version reads them from the time
/// SDL gives.
#[must_use]
fn determine_civil_time(time: SystemTime) -> CivilTime {
    let seconds = match time.duration_since(UNIX_EPOCH) {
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
    };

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
