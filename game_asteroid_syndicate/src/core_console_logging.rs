//! The log of asteroid syndicate on the console and in a log file.

use std::sync::Mutex;

use fenrir_utils::file_helpers::{
    LOG_FILE_EXTENSION, create_log_file_beside_program, remove_old_log_files,
};
use tracing_subscriber::EnvFilter;
use tracing_subscriber::layer::SubscriberExt;
use tracing_subscriber::util::SubscriberInitExt;

/// Starts the log on the console and in a new log file beside the program, which write debug
/// lines in a debug build and warnings and errors in a release build. The two newest log files
/// stay; older ones are removed. The tests log to the console only. A log that another part of
/// the program already started stays.
pub(crate) fn start_logging(game_title: &str, game_version: &str) {
    let log_filter = if cfg!(debug_assertions) {
        const LOG_FILTER_OF_DEBUG_BUILD: &str =
            "warn,game_asteroid_syndicate=debug,fenrir_utils=debug";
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
        tracing::debug!("asteroid_syndicate | the log was already started");
    }

    tracing::debug!("{game_title} | {game_title} has started");
    if cfg!(debug_assertions) {
        tracing::debug!("{game_title}");
        tracing::debug!("{game_title} | version {game_version}");
        tracing::debug!("asteroid_syndicate | debug logging started");
    }

    if let Some(create_error) = error_of_the_log_file {
        tracing::warn!(
            "asteroid_syndicate | the log file could not be created, so the log only goes to the console: {create_error}"
        );
    }
    if let Some((directory, name)) = place_of_the_log_file {
        tracing::debug!("asteroid_syndicate | the log is also written to {directory}{name}");
        if directory.is_empty() {
            tracing::warn!(
                "asteroid_syndicate | the directory of the program was not read, so the log file is in the working directory"
            );
        }
        remove_old_log_files(&directory, game_title, &name, LOG_FILE_EXTENSION);
    }
}

/// Writes the last line of the log.
pub(crate) fn stop_logging() {
    tracing::debug!("asteroid_syndicate | quit");
}
