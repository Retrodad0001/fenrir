//! Loads the images of the pack of dimpact chill game.

use fenrir_utils::asset_management::{Pack, find_asset_in_pack, load_surface_from_pack};
use swash::zeno::{Fill, Mask, Placement, Transform};

/// The order of the bytes of a pixel of a surface.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum PixelFormat {
    /// Blue, green, red and alpha.
    Bgra32,
    /// Red, green, blue and alpha.
    Rgba32,
}

/// Returns the order of the bytes of a pixel of a texture format.
#[must_use]
#[expect(
    clippy::wildcard_enum_match_arm,
    reason = "as the partial switch of the Odin code, every other format is read as RGBA"
)]
pub(crate) const fn determine_pixel_format_based_on_texture_format(
    texture_format: wgpu::TextureFormat,
) -> PixelFormat {
    match texture_format {
        wgpu::TextureFormat::Bgra8Unorm | wgpu::TextureFormat::Bgra8UnormSrgb => {
            PixelFormat::Bgra32
        }
        _ => PixelFormat::Rgba32,
    }
}

/// Loads an image of the pack and converts it to the order of the bytes of a pixel format. An
/// SVG image is drawn at its own size, rounded up to whole pixels.
///
/// Returns `None` when the pack does not hold the image or it is no image.
#[must_use]
pub(crate) fn load_surface_of_image_from_pack(
    file: &str,
    pixel_format: PixelFormat,
    asset_pack: &Pack,
) -> Option<image::RgbaImage> {
    const SVG_FILE_EXTENSION: &str = ".svg";
    let mut result = if file.ends_with(SVG_FILE_EXTENSION) {
        load_surface_of_svg_from_pack(file, asset_pack)?
    } else {
        load_surface_from_pack(file, asset_pack)?.to_rgba8()
    };

    if pixel_format == PixelFormat::Bgra32 {
        for pixel in result.pixels_mut() {
            pixel.0.swap(0, 2);
        }
    }

    Some(result)
}

/// Loads an SVG image of the pack and draws its filled paths on a surface of its size.
///
/// Returns `None` when the image is not in the pack, is not UTF-8 text, has no svg element or
/// has no size above 0.
#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "the size of an SVG image of the pack is a few hundred pixels"
)]
#[expect(
    clippy::similar_names,
    reason = "the names follow the elements and the attributes of SVG"
)]
#[must_use]
fn load_surface_of_svg_from_pack(file: &str, asset_pack: &Pack) -> Option<image::RgbaImage> {
    let Some(bytes_image) = find_asset_in_pack(asset_pack, file) else {
        tracing::error!("dimpact_chill_game | the image {file} is not in the pack");
        return None;
    };

    let Ok(text) = String::from_utf8(bytes_image) else {
        tracing::error!("dimpact_chill_game | the SVG image {file} is not UTF-8 text");
        return None;
    };

    let Some(svg_element) = find_elements_of_svg(&text, "svg").into_iter().next() else {
        tracing::error!("dimpact_chill_game | the SVG image {file} has no svg element");
        return None;
    };

    let width = read_attribute_of_element(svg_element, "width")
        .and_then(|width| width.parse::<f32>().ok())
        .unwrap_or(0.0)
        .ceil();
    let height = read_attribute_of_element(svg_element, "height")
        .and_then(|height| height.parse::<f32>().ok())
        .unwrap_or(0.0)
        .ceil();
    if width <= 0.0 || height <= 0.0 {
        tracing::error!(
            "dimpact_chill_game | the SVG image {file} has the size {width} by {height}, which is not above 0"
        );
        return None;
    }

    let mut result = image::RgbaImage::new(width as u32, height as u32);
    for path_element in find_elements_of_svg(&text, "path") {
        let (Some(path_data), Some(fill)) = (
            read_attribute_of_element(path_element, "d"),
            read_attribute_of_element(path_element, "fill").and_then(read_color_of_svg),
        ) else {
            continue;
        };

        let translation = read_attribute_of_element(path_element, "transform")
            .and_then(read_translation_of_svg)
            .unwrap_or((0.0, 0.0));
        let path_data = write_every_arc_of_svg_path_with_its_command(path_data);
        let (coverage, placement) = Mask::new(path_data.as_str())
            .style(Fill::NonZero)
            .transform(Some(Transform::translation(translation.0, translation.1)))
            .render();
        blend_coverage_into_surface(&mut result, &coverage, placement, fill);
    }

    Some(result)
}

/// Writes the command letter before every arc of an SVG path that repeats the arc before it
/// without one, because zeno reads only arcs that have their own letter.
#[must_use]
fn write_every_arc_of_svg_path_with_its_command(path_data: &str) -> String {
    let characters: Vec<char> = path_data.chars().collect();
    let mut result = String::with_capacity(path_data.len() + path_data.len() / 8);
    let mut command = ' ';
    let mut arguments = 0;
    let mut index = 0;
    while let Some(&character) = characters.get(index) {
        if character.is_ascii_alphabetic() && character != 'e' && character != 'E' {
            command = character;
            arguments = 0;
            result.push(character);
            index += 1;
            continue;
        }

        if character == ',' || character.is_whitespace() {
            result.push(character);
            index += 1;
            continue;
        }

        let in_an_arc = command == 'a' || command == 'A';

        const ARGUMENTS_OF_AN_ARC: usize = 7;
        if in_an_arc && arguments == ARGUMENTS_OF_AN_ARC {
            let kept = result
                .trim_end_matches(|character: char| character == ',' || character.is_whitespace());
            result.truncate(kept.len());
            result.push(command);
            arguments = 0;
        }

        const FLAGS_OF_AN_ARC: std::ops::RangeInclusive<usize> = 3..=4;
        let length = if in_an_arc && FLAGS_OF_AN_ARC.contains(&arguments) {
            1
        } else {
            count_characters_of_number(&characters, index)
        };
        result.extend(characters.iter().skip(index).take(length));
        index += length;
        arguments += 1;
    }

    result
}

/// Returns how many characters the number at an index of an SVG path holds: its sign, its
/// digits, its point and its exponent. A character that starts no number counts as one.
#[must_use]
fn count_characters_of_number(characters: &[char], start: usize) -> usize {
    let is_digit = |index: usize| characters.get(index).is_some_and(char::is_ascii_digit);
    let is_one_of = |index: usize, wanted: &[char]| {
        characters
            .get(index)
            .is_some_and(|character| wanted.contains(character))
    };

    let mut index = start;
    if is_one_of(index, &['+', '-']) {
        index += 1;
    }
    while is_digit(index) {
        index += 1;
    }
    if is_one_of(index, &['.']) {
        index += 1;
        while is_digit(index) {
            index += 1;
        }
    }
    if is_one_of(index, &['e', 'E']) {
        let mut after_the_exponent = index + 1;
        if is_one_of(after_the_exponent, &['+', '-']) {
            after_the_exponent += 1;
        }
        if is_digit(after_the_exponent) {
            index = after_the_exponent;
            while is_digit(index) {
                index += 1;
            }
        }
    }

    (index - start).max(1)
}

/// Blends a fill color into a surface over the pixels of a coverage mask, with the coverage of
/// each pixel as its alpha. Pixels outside the surface are skipped.
fn blend_coverage_into_surface(
    surface: &mut image::RgbaImage,
    coverage: &[u8],
    placement: Placement,
    fill: [u8; 3],
) {
    let width = usize::try_from(placement.width).unwrap_or(0);
    if width == 0 {
        return;
    }

    for (index, alpha) in coverage.iter().enumerate() {
        if *alpha == 0 {
            continue;
        }

        let (Ok(column), Ok(row)) = (i32::try_from(index % width), i32::try_from(index / width))
        else {
            continue;
        };
        let (Ok(x), Ok(y)) = (
            u32::try_from(placement.left + column),
            u32::try_from(placement.top + row),
        ) else {
            continue;
        };
        let Some(pixel) = surface.get_pixel_mut_checked(x, y) else {
            continue;
        };

        let alpha = u32::from(*alpha);
        let [red, green, blue, alpha_before] = pixel.0;
        let blend = |source: u8, destination: u8| {
            let mixed = (u32::from(source) * alpha + u32::from(destination) * (255 - alpha)) / 255;
            u8::try_from(mixed).unwrap_or(u8::MAX)
        };
        let alpha_after = alpha + u32::from(alpha_before) * (255 - alpha) / 255;
        pixel.0 = [
            blend(fill[0], red),
            blend(fill[1], green),
            blend(fill[2], blue),
            u8::try_from(alpha_after).unwrap_or(u8::MAX),
        ];
    }
}

/// Returns the text of every element of SVG text with a name, from its `<` up to, but not
/// including, its `>`.
#[must_use]
fn find_elements_of_svg<'a>(text: &'a str, name: &str) -> Vec<&'a str> {
    let opening = format!("<{name} ");
    let mut result = Vec::new();
    let mut rest = text;
    while let Some(start) = rest.find(&opening) {
        let Some(after_the_start) = rest.get(start..) else {
            break;
        };
        let Some(end) = after_the_start.find('>') else {
            break;
        };
        if let Some(element) = after_the_start.get(..end) {
            result.push(element);
        }
        rest = after_the_start.get(end..).unwrap_or_default();
    }

    result
}

/// Returns the value of an attribute of the text of an SVG element, or `None` when the element
/// does not have it.
#[must_use]
fn read_attribute_of_element<'a>(element: &'a str, name: &str) -> Option<&'a str> {
    let opening = format!(" {name}=\"");
    let start = element.find(&opening)? + opening.len();
    let value = element.get(start..)?;
    let end = value.find('"')?;

    value.get(..end)
}

/// Returns the red, green and blue of an SVG color written as `#rgb` or `#rrggbb`, or `None`
/// for any other color.
#[must_use]
fn read_color_of_svg(color: &str) -> Option<[u8; 3]> {
    let digits = color.strip_prefix('#')?;
    let read_channel = |text: &str| u8::from_str_radix(text, 16).ok();

    const DIGITS_OF_A_SHORT_COLOR: usize = 3;
    const DIGITS_OF_A_LONG_COLOR: usize = 6;
    match digits.len() {
        DIGITS_OF_A_SHORT_COLOR => {
            let mut result = [0; 3];
            for (channel, index) in result.iter_mut().zip(0..DIGITS_OF_A_SHORT_COLOR) {
                const SHORT_DIGIT_TO_BYTE: u8 = 17;
                *channel = read_channel(digits.get(index..=index)?)? * SHORT_DIGIT_TO_BYTE;
            }
            Some(result)
        }
        DIGITS_OF_A_LONG_COLOR => Some([
            read_channel(digits.get(0..2)?)?,
            read_channel(digits.get(2..4)?)?,
            read_channel(digits.get(4..6)?)?,
        ]),
        _ => None,
    }
}

/// Returns the x and y of an SVG `translate(x, y)` transform, with a y of 0 when it has none,
/// or `None` for any other transform.
#[must_use]
fn read_translation_of_svg(transform: &str) -> Option<(f32, f32)> {
    let numbers = transform
        .trim()
        .strip_prefix("translate(")?
        .strip_suffix(')')?;
    let mut parts = numbers
        .split(|character: char| character == ',' || character.is_whitespace())
        .filter(|part| !part.is_empty())
        .map(str::parse::<f32>);
    let x = parts.next()?.ok()?;
    let y = parts.next().and_then(Result::ok).unwrap_or(0.0);

    Some((x, y))
}
