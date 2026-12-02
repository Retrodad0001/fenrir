//! The settings of the atlases and the Rust source that jarvis writes for them.

use std::cmp::Ordering;

use serde_json::{Map, Value};

use crate::{Frame, Sprite};

/// The directory of the pack that holds the atlases.
pub(crate) const ATLAS_PACK_DIRECTORY: &str = "graphics";
/// The extension of the frames of a sprite, as Aseprite exports them.
pub(crate) const SPRITE_DATA_EXTENSION: &str = ".json";
/// The extension of the sheet of a sprite, as Aseprite exports it.
pub(crate) const SPRITE_SHEET_EXTENSION: &str = ".png";
/// The extension of the Aseprite source of a sprite.
pub(crate) const SPRITE_SOURCE_EXTENSION: &str = ".aseprite";

/// Returns the whole number of a key of a frame rectangle, or `None` when the key is missing or
/// holds no number of 0 or more.
#[must_use]
#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "a fractional frame rectangle is cut to whole pixels, as the Odin version did"
)]
pub(crate) fn calculate_integer_of_key(
    frame_rect: &Map<String, Value>,
    key: &str,
) -> Option<usize> {
    let value = frame_rect.get(key)?;
    if let Some(number) = value.as_u64() {
        return usize::try_from(number).ok();
    }

    let number = value.as_f64()?;
    if number < 0.0 {
        return None;
    }

    Some(number as usize)
}

/// Returns the Rust source that holds the files of the atlases and, for every sprite frame, its
/// atlas and its rectangle in the atlas.
///
/// With one atlas, the source holds the file of that atlas as `ATLAS_FILE` and only the rectangle
/// of every frame. With one sprite frame, the source holds the rectangle of that frame as a
/// constant instead of a `match` over the frames.
#[must_use]
pub(crate) fn determine_atlas_source_text_based_on_sprites(
    package_name: &str,
    names_of_the_atlases: &[&str],
    sprites: &[Sprite],
) -> String {
    let has_many_atlases = names_of_the_atlases.len() > 1;
    let count_of_the_frames: usize = sprites.iter().map(|sprite| sprite.frames.len()).sum();
    let has_many_frames = count_of_the_frames > 1;

    let (atlas_files, owner_of_the_frames) = if has_many_atlases {
        ("atlas files", "their")
    } else {
        ("atlas file", "its")
    };
    let frames_lie = if has_many_frames {
        "sprite frames lie"
    } else {
        "sprite frame lies"
    };

    const TYPES_IMPORT_PATH: &str = "fenrir_utils::types";
    let mut items = vec![
        format!(
            "//! The {atlas_files} of `{package_name}` and where {owner_of_the_frames} {frames_lie}, written by jarvis.\n"
        ),
        format!("use {TYPES_IMPORT_PATH}::FRect;\n"),
    ];

    let kinds_to_import: Vec<&str> = [
        (has_many_atlases, "AtlasKind"),
        (has_many_frames, "AtlasSpriteKind"),
    ]
    .into_iter()
    .filter_map(|(is_imported, kind)| is_imported.then_some(kind))
    .collect();
    match kinds_to_import.as_slice() {
        [] => {}
        [kind] => items.push(format!("use crate::atlas_generated::{kind};\n")),
        kinds => items.push(format!(
            "use crate::atlas_generated::{{{}}};\n",
            kinds.join(", ")
        )),
    }

    if has_many_atlases {
        items.push(determine_text_of_function_of_atlas_files(
            names_of_the_atlases,
        ));
    } else {
        let name_of_the_atlas = names_of_the_atlases.first().copied().unwrap_or_default();
        items.push(format!(
            "/// The file of the atlas in the pack.\npub(crate) const ATLAS_FILE: &str = \"{ATLAS_PACK_DIRECTORY}/{name_of_the_atlas}{SPRITE_SHEET_EXTENSION}\";\n"
        ));
    }

    let frames_with_their_atlas_and_name = sprites.iter().flat_map(|sprite| {
        sprite
            .frames
            .iter()
            .map(move |frame| (*frame, sprite.atlas.as_str(), sprite.name.as_str()))
    });
    if has_many_frames {
        items.push(determine_text_of_function_of_frames(
            frames_with_their_atlas_and_name,
            has_many_atlases,
        ));
    } else {
        for (frame, atlas_of_the_sprite, name_of_the_sprite) in frames_with_their_atlas_and_name {
            items.extend(determine_texts_of_constants_of_one_frame(
                frame,
                atlas_of_the_sprite,
                name_of_the_sprite,
                has_many_atlases,
            ));
        }
    }

    items.join("\n")
}

/// Returns the Rust source of `file_of_atlas`, the generated function that returns the file of
/// an atlas in the pack, with one match arm per atlas.
#[must_use]
fn determine_text_of_function_of_atlas_files(names_of_the_atlases: &[&str]) -> String {
    let mut parts = vec![
        "/// Returns the file of an atlas in the pack.\n".to_owned(),
        "pub(crate) const fn file_of_atlas(atlas: AtlasKind) -> &'static str {\n".to_owned(),
        "    match atlas {\n".to_owned(),
    ];
    for name_of_the_atlas in names_of_the_atlases {
        let pattern = format!(
            "AtlasKind::{}",
            determine_rust_name_based_on_kind_name(&name_of_the_atlas.to_uppercase())
        );
        let body =
            format!("\"{ATLAS_PACK_DIRECTORY}/{name_of_the_atlas}{SPRITE_SHEET_EXTENSION}\"");
        parts.push(determine_text_of_match_arm(&pattern, &body, None));
    }

    parts.push("    }\n}\n".to_owned());

    parts.concat()
}

/// Returns the Rust source of the generated function that returns the rectangle of every sprite
/// frame in its atlas: `atlas_and_frame_of_sprite`, which also returns the atlas, when there are
/// many atlases, else `frame_of_sprite`.
#[must_use]
fn determine_text_of_function_of_frames<'a>(
    frames_with_their_atlas_and_name: impl Iterator<Item = (Frame, &'a str, &'a str)>,
    has_many_atlases: bool,
) -> String {
    let mut parts = if has_many_atlases {
        vec![
            "/// Returns the atlas of a sprite frame and the rectangle of the frame in it.\n"
                .to_owned(),
            "pub(crate) fn atlas_and_frame_of_sprite(sprite: AtlasSpriteKind) -> (AtlasKind, FRect) {\n"
                .to_owned(),
        ]
    } else {
        vec![
            "/// Returns the rectangle of a sprite frame in the atlas.\n".to_owned(),
            "pub(crate) fn frame_of_sprite(sprite: AtlasSpriteKind) -> FRect {\n".to_owned(),
        ]
    };
    parts.push("    match sprite {\n".to_owned());
    for (frame, atlas_of_the_sprite, name_of_the_sprite) in frames_with_their_atlas_and_name {
        let pattern = format!(
            "AtlasSpriteKind::{}",
            determine_rust_name_based_on_kind_name(
                &determine_atlas_sprite_kind_name_based_on_sprite_name(
                    name_of_the_sprite,
                    frame.index
                )
            )
        );
        let frect = format!(
            "FRect::new({}.0, 0.0, {}.0, {}.0)",
            frame.atlas_x, frame.width, frame.height
        );
        if has_many_atlases {
            let atlas = format!(
                "AtlasKind::{}",
                determine_rust_name_based_on_kind_name(&atlas_of_the_sprite.to_uppercase())
            );
            let tuple_items = [atlas.as_str(), frect.as_str()];
            let body = format!("({})", tuple_items.join(", "));
            parts.push(determine_text_of_match_arm(
                &pattern,
                &body,
                Some(&tuple_items),
            ));
        } else {
            parts.push(determine_text_of_match_arm(&pattern, &frect, None));
        }
    }

    parts.push("    }\n}\n".to_owned());

    parts.concat()
}

/// Returns the Rust source of the generated constants of the one sprite frame: its rectangle, and
/// its atlas first when there are many atlases.
#[must_use]
fn determine_texts_of_constants_of_one_frame(
    frame: Frame,
    atlas_of_the_sprite: &str,
    name_of_the_sprite: &str,
    has_many_atlases: bool,
) -> Vec<String> {
    let kind_name =
        determine_atlas_sprite_kind_name_based_on_sprite_name(name_of_the_sprite, frame.index);
    let rust_name = determine_rust_name_based_on_kind_name(&kind_name);
    let mut texts = Vec::with_capacity(2);
    if has_many_atlases {
        texts.push(format!(
            "/// The atlas of the one sprite frame, `{rust_name}`.\npub(crate) const ATLAS_OF_{kind_name}: AtlasKind = AtlasKind::{};\n",
            determine_rust_name_based_on_kind_name(&atlas_of_the_sprite.to_uppercase())
        ));
    }

    let atlas_of_the_frame = if has_many_atlases {
        "its atlas"
    } else {
        "the atlas"
    };
    texts.push(format!(
        "/// The rectangle of the one sprite frame, `{rust_name}`, in {atlas_of_the_frame}.\npub(crate) const FRAME_OF_{kind_name}: FRect = FRect {{\n    x: {}.0,\n    y: 0.0,\n    w: {}.0,\n    h: {}.0,\n}};\n",
        frame.atlas_x, frame.width, frame.height
    ));

    texts
}

/// Returns the name of the sprite kind of a frame: the sprite name in capitals and the frame
/// index.
#[must_use]
pub(crate) fn determine_atlas_sprite_kind_name_based_on_sprite_name(
    sprite_name: &str,
    frame_index: usize,
) -> String {
    format!("{}_{frame_index}", sprite_name.to_uppercase())
}

/// Returns the name of a Rust enum variant for the name of a kind in capitals: every word starts
/// with a capital, and an underscore stays only between two digits.
#[must_use]
pub(crate) fn determine_rust_name_based_on_kind_name(kind_name: &str) -> String {
    let mut result = String::with_capacity(kind_name.len());
    for word in kind_name.split('_').filter(|word| !word.is_empty()) {
        let last_is_digit = result
            .chars()
            .last()
            .is_some_and(|last| last.is_ascii_digit());
        let first_is_digit = word
            .chars()
            .next()
            .is_some_and(|first| first.is_ascii_digit());
        if last_is_digit && first_is_digit {
            result.push('_');
        }

        let mut characters = word.chars();
        if let Some(first) = characters.next() {
            result.extend(first.to_uppercase());
        }
        result.extend(characters.flat_map(char::to_lowercase));
    }

    result
}

/// Returns the first sprite name that two atlases hold, in any case, or `None` when every sprite
/// name is unique over the atlases.
#[must_use]
pub(crate) fn find_name_of_sprite_in_two_atlases<'a>(
    names_of_the_sprites: &[&'a str],
) -> Option<&'a str> {
    for (index, name_of_the_sprite) in names_of_the_sprites.iter().enumerate() {
        let name_in_lower_case = name_of_the_sprite.to_lowercase();
        let later_names = names_of_the_sprites.get(index + 1..).unwrap_or_default();
        if later_names.iter().any(|name_of_the_sprite_other| {
            name_of_the_sprite_other.to_lowercase() == name_in_lower_case
        }) {
            return Some(name_of_the_sprite);
        }
    }

    None
}

/// Returns whether the left frame comes before the right frame.
#[must_use]
pub(crate) const fn is_left_frame_before_right_frame(
    frame_left: Frame,
    frame_right: Frame,
) -> bool {
    frame_left.index < frame_right.index
}

/// Returns whether the left sprite comes before the right sprite: by atlas, then by name.
#[must_use]
pub(crate) fn is_left_sprite_before_right_sprite(
    sprite_left: &Sprite,
    sprite_right: &Sprite,
) -> bool {
    sprite_left.atlas < sprite_right.atlas
        || (sprite_left.atlas == sprite_right.atlas && sprite_left.name < sprite_right.name)
}

/// Returns the order of two things from whether one comes before the other.
#[must_use]
pub(crate) fn determine_order_based_on_before<T>(
    left: &T,
    right: &T,
    is_before: impl Fn(&T, &T) -> bool,
) -> Ordering {
    if is_before(left, right) {
        return Ordering::Less;
    }

    if is_before(right, left) {
        return Ordering::Greater;
    }

    Ordering::Equal
}

/// Returns the Rust source of a match arm, `pattern => body,`, laid out within 100 columns when
/// it can be: on one line when it fits, else with the body on a line of its own in a block, else
/// with each item of a tuple body on a line of its own. Any other body that does not fit stays on
/// one line. A tuple body whose items take more than 60 columns always gets a line per item.
#[must_use]
fn determine_text_of_match_arm(pattern: &str, body: &str, tuple_items: Option<&[&str]>) -> String {
    const CALL_WIDTH_MAX: usize = 60;
    let body_fits_a_call = tuple_items.is_none_or(|items| items.join(", ").len() <= CALL_WIDTH_MAX);

    const ARM_INDENT: &str = "        ";
    let line = format!(
        "{ARM_INDENT}{pattern} => {body},
"
    );

    const LINE_WIDTH_MAX: usize = 100;
    if body_fits_a_call
        && line.len()
            <= LINE_WIDTH_MAX
                + "
"
                .len()
    {
        return line;
    }

    const BLOCK_INDENT: &str = "            ";
    if body_fits_a_call && BLOCK_INDENT.len() + body.len() <= LINE_WIDTH_MAX {
        return format!(
            "{ARM_INDENT}{pattern} => {{
{BLOCK_INDENT}{body}
{ARM_INDENT}}}
"
        );
    }

    let Some(items) = tuple_items else {
        return line;
    };

    let mut parts = vec![format!(
        "{ARM_INDENT}{pattern} => (
"
    )];
    parts.extend(items.iter().map(|item| {
        format!(
            "{BLOCK_INDENT}{item},
"
        )
    }));
    parts.push(format!(
        "{ARM_INDENT}),
"
    ));

    parts.concat()
}

#[cfg(test)]
#[path = "check_atlas_should_be_rebuilt_tests.rs"]
mod tests;
