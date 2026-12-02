//! The log file, the log on the screen and the times their lines carry.

use std::fs::File;
use std::io::Write;
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::{SystemTime, UNIX_EPOCH};

use tracing::{Event, Level, Subscriber};
use tracing_log::NormalizeEvent;
use tracing_subscriber::fmt::FormatFields;
use tracing_subscriber::fmt::format::{DefaultFields, Writer};
use tracing_subscriber::layer::{Context, SubscriberExt};
use tracing_subscriber::{EnvFilter, Layer, Registry, reload};

use crate::{Logger, LoggingState, ScreenLoggerState};

/// The format of a clock time, as Odin's `fmt` takes it: hours, minutes and seconds.
pub(crate) const CLOCK_FORMAT: &str = "%02d:%02d:%02d";
/// The format of a date, as Odin's `fmt` takes it: year, month and day.
pub(crate) const DATE_FORMAT: &str = "%04d-%02d-%02d ";
/// The most bytes a line of the log on the screen holds.
pub(crate) const SCREEN_LINE_LENGTH_MAX: usize = 256;
/// The most lines the log on the screen holds.
pub(crate) const SCREEN_LINE_MAX: usize = 1024;

/// The handle that swaps the logger of the context, as Odin's `context.logger`: `None` until the
/// first logger is made the logger of the context.
pub(crate) type LoggerOfContext = Option<reload::Handle<Logger, Registry>>;

/// Where a line of the log was written in the source, as Odin's `runtime.Source_Code_Location`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct SourceLocation<'a> {
    /// The file of the source.
    pub(crate) file: Option<&'a str>,
    /// The line in the file.
    pub(crate) line: Option<u32>,
}

impl<S: Subscriber> Layer<S> for Logger {
    fn on_event(&self, event: &Event<'_>, _context: Context<'_, S>) {
        let normalized_metadata = event.normalized_metadata();
        let metadata = normalized_metadata
            .as_ref()
            .unwrap_or_else(|| event.metadata());

        let mut text_of_the_event = String::new();
        let _formatted =
            DefaultFields::new().format_fields(Writer::new(&mut text_of_the_event), event);
        let text = determine_text_of_event(metadata.target(), &text_of_the_event);
        let location = SourceLocation {
            file: metadata.file(),
            line: metadata.line(),
        };

        pass_line_to_logger(self, *metadata.level(), &text, location);
    }
}

/// Writes a line to the log file when its level is not below the lowest level of the file.
pub(crate) fn append_line_to_log_file(
    logging_state: &Mutex<LoggingState>,
    level: Level,
    text: &str,
    location: SourceLocation<'_>,
) {
    let mut logging_state = lock_or_take_over(logging_state);
    if level > logging_state.log_level_lowest {
        return;
    }

    write_line_to_log_file(logging_state.log_file.as_mut(), level, text, location);
}

/// Returns the index of a line of the log on the screen from its place after the oldest line.
#[must_use]
pub(crate) const fn calculate_index_of_screen_line(
    place_from_the_oldest: usize,
    screen_line_first: usize,
) -> usize {
    (screen_line_first + place_from_the_oldest) % SCREEN_LINE_MAX
}

/// Returns the date and the clock time of a moment in the formats of the date and the clock.
#[must_use]
pub(crate) fn determine_date_and_clock_text_based_on_moment(
    moment: SystemTime,
    date_format: &str,
    clock_format: &str,
) -> String {
    let civil_time = determine_civil_time(moment);

    let format_of_the_date_and_the_clock = [date_format, clock_format].concat();
    format_text_of_numbers(
        &format_of_the_date_and_the_clock,
        &[
            civil_time.year,
            civil_time.month,
            civil_time.day,
            civil_time.hour,
            civil_time.minute,
            civil_time.second,
        ],
    )
}

/// Returns a line of the log file: its level, its time, where it was written and its text.
#[must_use]
pub(crate) fn determine_line_of_log(
    created: SystemTime,
    level: Level,
    text: &str,
    location: SourceLocation<'_>,
) -> String {
    let level_header = format!("{:<5}", level.as_str());
    let short_file = location
        .file
        .and_then(|file| file.rsplit(['/', '\\']).next())
        .unwrap_or("?");
    let line = location.line.unwrap_or_default();

    format!(
        "[{level_header}] --- [{}] [{short_file}:{line}] {text}\n",
        determine_date_and_clock_text_based_on_moment(created, DATE_FORMAT, CLOCK_FORMAT)
    )
}

/// Puts a line with its clock time in the log on the screen, in the place of the oldest line when
/// the log is full.
pub(crate) fn drop_oldest_line_and_append_stamped_line_to_screen_log(
    screen_logger_state: &mut ScreenLoggerState,
    level: Level,
    text: &str,
) {
    let written_at = SystemTime::now();

    let mut index_of_the_screen_line = calculate_index_of_screen_line(
        screen_logger_state.screen_line_count,
        screen_logger_state.screen_line_first,
    );
    if screen_logger_state.screen_line_count == SCREEN_LINE_MAX {
        index_of_the_screen_line = screen_logger_state.screen_line_first;
        screen_logger_state.screen_line_first =
            calculate_index_of_screen_line(1, screen_logger_state.screen_line_first);
        screen_logger_state.screen_line_count -= 1;
    }

    let civil_time = determine_civil_time(written_at);
    let bprintf_clock = format_text_of_numbers(
        screen_logger_state.clock_format,
        &[civil_time.hour, civil_time.minute, civil_time.second],
    );
    let line = format!("{bprintf_clock} - {text}");
    let mut length = line.len().min(SCREEN_LINE_LENGTH_MAX);
    while !line.is_char_boundary(length) {
        length -= 1;
    }

    if let Some(screen_line) = screen_logger_state
        .screen_lines
        .get_mut(index_of_the_screen_line)
    {
        if let (Some(start_of_the_screen_line), Some(start_of_the_line)) = (
            screen_line.bytes.get_mut(..length),
            line.as_bytes().get(..length),
        ) {
            start_of_the_screen_line.copy_from_slice(start_of_the_line);
        }
        screen_line.length = length;
        screen_line.level = level;
    }
    screen_logger_state.screen_line_count += 1;
}

/// Returns a text of numbers in a format as Odin's `fmt` takes it: `%d` and `%0Nd` stand for the
/// next number and `%%` for a percent sign.
#[must_use]
pub(crate) fn format_text_of_numbers(format: &str, numbers: &[i64]) -> String {
    let mut result = String::with_capacity(format.len());
    let mut numbers = numbers.iter();
    let mut characters = format.chars().peekable();
    while let Some(character) = characters.next() {
        if character != '%' {
            result.push(character);
            continue;
        }

        if characters.next_if_eq(&'%').is_some() {
            result.push('%');
            continue;
        }

        let pads_with_zeros = characters.next_if_eq(&'0').is_some();
        let mut width = 0;
        while let Some(digit) = characters.next_if(char::is_ascii_digit) {
            width = width * 10 + digit.to_digit(10).map_or(0, |digit| digit as usize);
        }

        if characters.next_if_eq(&'d').is_none() {
            result.push('%');
            continue;
        }

        let number = numbers.next().copied().unwrap_or_default();
        let text_of_the_number = if pads_with_zeros {
            format!("{number:0width$}")
        } else {
            format!("{number:width$}")
        };
        result.push_str(&text_of_the_number);
    }

    result
}

/// Passes a line on to the next logger and puts it in the log on the screen.
pub(crate) fn pass_line_on_and_append_it_to_screen_log(
    screen_logger_state: &Mutex<ScreenLoggerState>,
    level: Level,
    text: &str,
    location: SourceLocation<'_>,
) {
    let logger_next = lock_or_take_over(screen_logger_state).logger_next.clone();
    pass_line_to_logger(&logger_next, level, text, location);

    drop_oldest_line_and_append_stamped_line_to_screen_log(
        &mut lock_or_take_over(screen_logger_state),
        level,
        text,
    );
}

/// Calls the procedure of a logger with its data, as Odin calls `logger.procedure`.
pub(crate) fn pass_line_to_logger(
    logger: &Logger,
    level: Level,
    text: &str,
    location: SourceLocation<'_>,
) {
    match logger {
        Logger::Nil => {}
        Logger::AppendLineToLogFile(logging_state) => {
            append_line_to_log_file(logging_state, level, text, location);
        }
        Logger::PassLineOnAndAppendItToScreenLog(screen_logger_state) => {
            pass_line_on_and_append_it_to_screen_log(screen_logger_state, level, text, location);
        }
    }
}

/// Makes a logger the logger of the context, as Odin's `context.logger = logger`: it takes every
/// line of jarvis and of the crates jarvis uses.
///
/// The first call sets the subscriber of tracing and keeps its handle in the logger of the
/// context; later calls swap the logger through that handle.
pub(crate) fn set_logger_of_context(logger_of_the_context: &mut LoggerOfContext, logger: Logger) {
    if let Some(handle) = logger_of_the_context {
        let _reloaded = handle.reload(logger);
        return;
    }

    let (logger_layer, handle) = reload::Layer::new(logger);

    const LOG_FILTER_DEFAULT: &str = "warn,jarvis=debug,fenrir_utils=debug";
    let filter =
        EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new(LOG_FILTER_DEFAULT));
    let subscriber = tracing_subscriber::registry()
        .with(logger_layer)
        .with(filter);
    let _subscriber_set = tracing::subscriber::set_global_default(subscriber);
    *logger_of_the_context = Some(handle);
}

/// Writes a line to the log file and to the standard output.
pub(crate) fn write_line_to_log_file(
    log_file: Option<&mut File>,
    level: Level,
    text: &str,
    location: SourceLocation<'_>,
) {
    let line_of_the_log = determine_line_of_log(SystemTime::now(), level, text, location);

    if let Some(log_file) = log_file {
        let _written = log_file.write_all(line_of_the_log.as_bytes());
    }

    let _written = std::io::stdout().write_all(line_of_the_log.as_bytes());
}

/// Locks a mutex, and takes it over when a thread panicked while it held it.
#[must_use = "the mutex stays locked only while the returned guard lives"]
pub(crate) fn lock_or_take_over<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

/// A date and time in UTC, in the proleptic Gregorian calendar.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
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

/// Returns the date and time in UTC of a moment, in whole seconds.
#[must_use]
fn determine_civil_time(moment: SystemTime) -> CivilTime {
    let seconds = match moment.duration_since(UNIX_EPOCH) {
        Ok(since_1970) => i64::try_from(since_1970.as_secs()).unwrap_or(i64::MAX),
        Err(before_1970) => -i64::try_from(before_1970.duration().as_secs()).unwrap_or(i64::MAX),
    };

    const SECONDS_PER_DAY: i64 = 86_400;
    let days = seconds.div_euclid(SECONDS_PER_DAY);
    let second_of_the_day = seconds.rem_euclid(SECONDS_PER_DAY);

    const DAYS_FROM_YEAR_0_MARCH_TO_1970: i64 = 719_468;
    let days_from_year_0_march = days + DAYS_FROM_YEAR_0_MARCH_TO_1970;

    const DAYS_PER_ERA: i64 = 146_097;
    let era = days_from_year_0_march.div_euclid(DAYS_PER_ERA);
    let day_of_the_era = days_from_year_0_march.rem_euclid(DAYS_PER_ERA);
    let year_of_the_era = (day_of_the_era - day_of_the_era / 1_460 + day_of_the_era / 36_524
        - day_of_the_era / 146_096)
        / 365;
    let day_of_the_year =
        day_of_the_era - (365 * year_of_the_era + year_of_the_era / 4 - year_of_the_era / 100);
    let month_from_march = (5 * day_of_the_year + 2) / 153;
    let day = day_of_the_year - (153 * month_from_march + 2) / 5 + 1;
    let month = if month_from_march < 10 {
        month_from_march + 3
    } else {
        month_from_march - 9
    };
    let year = year_of_the_era + era * 400 + i64::from(month <= 2);

    const SECONDS_PER_HOUR: i64 = 3_600;
    const SECONDS_PER_MINUTE: i64 = 60;
    CivilTime {
        year,
        month,
        day,
        hour: second_of_the_day / SECONDS_PER_HOUR,
        minute: second_of_the_day % SECONDS_PER_HOUR / SECONDS_PER_MINUTE,
        second: second_of_the_day % SECONDS_PER_MINUTE,
    }
}

/// Returns the text of a log event: the text as it is for an event of jarvis or `fenrir_utils`,
/// else the crate of its target in front of it, as `<crate> | <text>`.
#[must_use]
fn determine_text_of_event(target: &str, text: &str) -> String {
    let crate_of_the_target = target.split("::").next().unwrap_or(target);

    const CRATES_OF_JARVIS: [&str; 2] = ["jarvis", "fenrir_utils"];
    if CRATES_OF_JARVIS.contains(&crate_of_the_target) {
        return text.to_owned();
    }

    format!("{crate_of_the_target} | {text}")
}

#[cfg(test)]
#[path = "core_logging_tests.rs"]
mod tests;
