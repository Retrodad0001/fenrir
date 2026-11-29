//! Reads directories, files and their modified times, and finds the root of the repository.

use std::fs;
use std::io::ErrorKind;
use std::time::UNIX_EPOCH;

use fenrir_utils::file_helpers::is_path_present;

use crate::{IONode, SpriteFileFault};

/// Returns what is wrong with an entry of a sprite directory: whether it does not carry the name
/// of its directory, or is none of the three files of a sprite.
#[must_use]
pub(crate) fn determine_fault_of_file_in_sprite_directory(
    io_node: &IONode,
    sprite_name: &str,
    extensions_of_the_sprite_files: &[&str],
) -> SpriteFileFault {
    let base_name = io_node
        .name
        .rfind('.')
        .and_then(|index_of_the_extension| io_node.name.get(..index_of_the_extension))
        .unwrap_or(&io_node.name);

    if base_name != sprite_name {
        return SpriteFileFault::NameIsNotTheDirectoryName;
    }

    let extension = io_node.name.get(base_name.len()..).unwrap_or_default();
    if !io_node.is_directory && extensions_of_the_sprite_files.contains(&extension) {
        return SpriteFileFault::None;
    }

    SpriteFileFault::FourthFile
}

/// Returns the first directory from the directory of the program upward that holds the marker,
/// or `None` when no directory holds it or a path could not be inspected.
#[must_use]
pub(crate) fn find_root_of_repository(
    directory_of_the_program: &str,
    marker: &str,
    path_separators: &str,
) -> Option<String> {
    let mut path = directory_of_the_program;

    const DEPTH_MAX: usize = 12;
    for _ in 0..DEPTH_MAX {
        let path_of_the_marker = format!("{path}/{marker}");
        let Some(marker_present) = is_path_present(&path_of_the_marker) else {
            tracing::warn!(
                "jarvis | the path {path_of_the_marker} could not be inspected, so the root of the repository was not found, the shaders, the atlases and the packs stay as they are"
            );
            return None;
        };
        if marker_present {
            return Some(path.to_owned());
        }

        let Some(last_index_any) = path.rfind(|character| path_separators.contains(character))
        else {
            break;
        };
        if last_index_any == 0 {
            break;
        }

        path = path.get(..last_index_any).unwrap_or_default();
    }

    tracing::warn!(
        "jarvis | no directory above {directory_of_the_program} holds {marker}, so the root of the repository was not found, the shaders, the atlases and the packs stay as they are"
    );

    None
}

/// Returns the entries of a directory, or `None` when it could not be read.
#[must_use]
pub(crate) fn list_entries_of_directory(path: &str) -> Option<Vec<IONode>> {
    let entries = fs::read_dir(path).ok()?;

    let mut result = Vec::new();
    for entry in entries {
        let entry = entry.ok()?;
        let file_type = entry.file_type().ok()?;
        let name = entry.file_name().to_string_lossy().into_owned();
        result.push(IONode::new(name, file_type.is_dir()));
    }

    Some(result)
}

/// Returns the bytes of a file, or `None` when it could not be read.
#[must_use]
pub(crate) fn load_bytes_of_file(path: &str) -> Option<Vec<u8>> {
    let result = match fs::read(path) {
        Ok(result) => result,
        Err(read_error) => {
            tracing::warn!("jarvis | the file {path} could not be read: {read_error}");
            return None;
        }
    };

    tracing::debug!("jarvis | file read | {path}, {} bytes", result.len());

    Some(result)
}

/// Returns the modified time of a file or directory in nanoseconds since 1970, or `None` when it
/// does not exist or could not be inspected.
#[must_use]
pub(crate) fn read_modified_time_of_file_in_nanoseconds(path: &str) -> Option<i64> {
    let metadata = match fs::metadata(path) {
        Ok(metadata) => metadata,
        Err(stat_error) if stat_error.kind() == ErrorKind::NotFound => return None,
        Err(stat_error) => {
            tracing::warn!("jarvis | the modified time of {path} could not be read: {stat_error}");
            return None;
        }
    };

    let modified = match metadata.modified() {
        Ok(modified) => modified,
        Err(stat_error) => {
            tracing::warn!("jarvis | the modified time of {path} could not be read: {stat_error}");
            return None;
        }
    };

    let since_1970 = modified.duration_since(UNIX_EPOCH).ok()?;

    i64::try_from(since_1970.as_nanos()).ok()
}

#[cfg(test)]
#[path = "file_handling_tests.rs"]
mod tests;
