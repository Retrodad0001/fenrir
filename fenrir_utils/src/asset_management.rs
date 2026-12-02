//! Asset packs: the encrypted `.fen_pack` files that hold the assets of a game.

use std::fs;

use chacha20::ChaCha20;
use chacha20::KeyIvInit;
use chacha20::cipher::StreamCipher;

use glam::IVec2;

use crate::graphics::{
    Gpu, GpuUpload, GpuUploadRegion, create_properties_with_debug_name,
    try_upload_bytes_to_gpu_once,
};

/// The extension of a pack file.
pub const PACK_FILE_EXTENSION: &str = ".fen_pack";
/// The extension of a shader in a pack.
pub const SHADER_BINARY_EXTENSION: &str = ".wgsl";

/// The size of the header of a pack in bytes: the magic, the version, the asset count and the
/// index size, 4 bytes each.
const PACK_HEADER_SIZE: usize = 4 + 4 + 4 + 4;
/// The size in bytes of an index entry without its name: the name size (2 bytes), the offset
/// (8 bytes) and the size (8 bytes) of the asset.
const PACK_INDEX_ENTRY_FIXED_SIZE: usize = 2 + 8 + 8;
/// The 4 bytes a pack starts with.
const PACK_MAGIC: &str = "FGPK";
/// The version of the pack format that is read and written.
const PACK_VERSION: u32 = 1;

/// An asset in the index of a pack.
#[derive(Debug, Clone, PartialEq, Eq)]
struct PackEntry {
    /// The name the asset is found by.
    name: String,
    /// Where the encrypted bytes of the asset start, in bytes from the start of the pack.
    offset: isize,
    /// The size of the asset in bytes.
    size: isize,
}

impl PackEntry {
    /// Returns an index entry, and panics when the offset or the size is below 0.
    #[must_use]
    fn new(name: String, offset: isize, size: isize) -> Self {
        assert!(
            offset >= 0 && size >= 0,
            "the pack entry {name} has the offset {offset} and the size {size}, which are not both 0 or more"
        );

        Self { name, offset, size }
    }
}

/// The assets of a game, as the encrypted bytes of its pack and the index of the assets in it.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Pack {
    /// The bytes of the whole pack file, with the index and the assets still encrypted.
    bytes: Vec<u8>,
    /// The decrypted index of the assets in the pack.
    entries: Vec<PackEntry>,
}

impl Pack {
    /// Returns a pack of its bytes and its index.
    #[must_use]
    const fn new(bytes: Vec<u8>, entries: Vec<PackEntry>) -> Self {
        Self { bytes, entries }
    }
}

/// Returns the decrypted bytes of an asset in a pack, or `None` when the pack does not hold it.
#[must_use]
pub fn find_asset_in_pack(pack: &Pack, name: &str) -> Option<Vec<u8>> {
    for (index, entry) in pack.entries.iter().enumerate() {
        if entry.name != name {
            continue;
        }

        let offset = usize::try_from(entry.offset).ok()?;
        let size = usize::try_from(entry.size).ok()?;
        let mut result = pack.bytes.get(offset..offset.checked_add(size)?)?.to_vec();
        encrypt_or_decrypt_part_pack(index + 1, &mut result);

        return Some(result);
    }

    None
}

/// The atlases of a game as the layers of one texture array.
#[derive(Debug)]
pub struct AtlasArray {
    /// The texture array.
    pub texture: wgpu::Texture,
    /// The size of every layer: the largest width and height of the atlases.
    pub layer_size: IVec2,
}

/// Creates a texture array with one layer per atlas and uploads the atlases into it.
///
/// Returns `None` when an atlas is empty, has another texel size than the format, or the texture
/// could not be created or filled.
#[must_use]
#[expect(
    clippy::cast_possible_wrap,
    reason = "atlas sizes fit an i32, as the GPU limits textures far below that"
)]
pub fn create_atlas_array(
    gpu: &Gpu,
    surfaces: &[image::DynamicImage],
    format: wgpu::TextureFormat,
    name: &str,
) -> Option<AtlasArray> {
    let bytes_per_pixel = format.block_copy_size(None)?;
    let mut layer_size = IVec2::new(0, 0);
    for (layer, surface) in surfaces.iter().enumerate() {
        if surface.width() == 0 || surface.height() == 0 {
            tracing::warn!("utils | the atlas of layer {layer} of the atlas array {name} is empty");
            return None;
        }

        if u32::from(surface.color().bytes_per_pixel()) != bytes_per_pixel {
            tracing::warn!(
                "utils | the atlas of layer {layer} of the atlas array {name} has not the {bytes_per_pixel} bytes per pixel of its texture"
            );
            return None;
        }

        layer_size = IVec2::new(
            layer_size.x.max(surface.width() as i32),
            layer_size.y.max(surface.height() as i32),
        );
    }

    let width = u32::try_from(layer_size.x).ok()?;
    let height = u32::try_from(layer_size.y).ok()?;
    let layer_count = u32::try_from(surfaces.len()).ok()?;
    let label = create_properties_with_debug_name(name);
    let error_scope = gpu.device.push_error_scope(wgpu::ErrorFilter::Validation);
    let texture = gpu.device.create_texture(&wgpu::TextureDescriptor {
        label: label.as_deref(),
        size: wgpu::Extent3d {
            width,
            height,
            depth_or_array_layers: layer_count,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
    });
    if let Some(error) = futures_lite::future::block_on(error_scope.pop()) {
        tracing::warn!(
            "utils | the texture of the atlas array {name} could not be created: {error}"
        );
        return None;
    }

    let bytes_per_pixel = usize::try_from(bytes_per_pixel).ok()?;
    let bytes_row = usize::try_from(width).ok()? * bytes_per_pixel;
    let bytes_layer = bytes_row * usize::try_from(height).ok()?;
    let mut bytes = vec![0_u8; bytes_layer * surfaces.len()];
    let mut uploads = Vec::with_capacity(surfaces.len());
    for (layer, surface) in surfaces.iter().enumerate() {
        let offset_layer = layer * bytes_layer;
        let bytes_row_surface = usize::try_from(surface.width()).ok()? * bytes_per_pixel;
        let pixels_surface = surface.as_bytes();
        for (row, pixels_row) in pixels_surface.chunks(bytes_row_surface).enumerate() {
            let start = offset_layer + row * bytes_row;
            bytes
                .get_mut(start..start + bytes_row_surface)?
                .copy_from_slice(pixels_row);
        }

        uploads.push(GpuUpload::new(
            u32::try_from(offset_layer).ok()?,
            GpuUploadRegion::Texture {
                texture: &texture,
                layer: u32::try_from(layer).ok()?,
                x: 0,
                y: 0,
                w: width,
                h: height,
            },
        ));
    }

    if !try_upload_bytes_to_gpu_once(gpu, &bytes, &uploads, name) {
        return None;
    }

    tracing::debug!(
        "utils | the atlas array {name} holds {} layers of {} by {}",
        surfaces.len(),
        layer_size.x,
        layer_size.y
    );

    Some(AtlasArray {
        texture,
        layer_size,
    })
}

/// Loads an image of a pack, or returns `None` when the pack does not hold it or it is no image.
#[must_use]
pub fn load_surface_from_pack(name: &str, asset_pack: &Pack) -> Option<image::DynamicImage> {
    let Some(bytes_image) = find_asset_in_pack(asset_pack, name) else {
        tracing::error!("fenrir_utils | the image {name} is not in the pack");
        return None;
    };

    match image::load_from_memory(&bytes_image) {
        Ok(result) => Some(result),
        Err(error) => {
            tracing::error!("fenrir_utils | the image {name} could not be loaded: {error}");
            None
        }
    }
}

/// Returns the code of a shader in a pack, or `None` when the pack does not hold it.
#[must_use]
pub fn load_code_shader(path: &str, asset_pack: &Pack) -> Option<Vec<u8>> {
    let Some(result) = find_asset_in_pack(asset_pack, path) else {
        tracing::error!("fenrir_utils | the shader {path} is not in the pack");
        return None;
    };

    Some(result)
}

/// Loads a pack from its bytes, as a game holds them when it carries its pack inside the program,
/// or returns `None` when the bytes are no pack of this version.
#[must_use]
pub fn load_pack_from_bytes(bytes: Vec<u8>) -> Option<Pack> {
    if bytes.len() < PACK_HEADER_SIZE {
        return None;
    }

    let magic_matches = bytes.get(0..4) == Some(PACK_MAGIC.as_bytes());
    let version = read_u32_little_endian(&bytes, 4)?;
    let version_matches = version == PACK_VERSION;
    if !magic_matches || !version_matches {
        return None;
    }

    let asset_count = usize::try_from(read_u32_little_endian(&bytes, 8)?).ok()?;
    let index_size = usize::try_from(read_u32_little_endian(&bytes, 12)?).ok()?;
    let end_index = PACK_HEADER_SIZE.checked_add(index_size)?;
    let index_fits_in_pack = end_index <= bytes.len();
    let entries_fit_in_index = asset_count.checked_mul(PACK_INDEX_ENTRY_FIXED_SIZE)? <= index_size;
    if !index_fits_in_pack || !entries_fit_in_index {
        return None;
    }

    let mut index_bytes = bytes.get(PACK_HEADER_SIZE..end_index)?.to_vec();
    encrypt_or_decrypt_part_pack(0, &mut index_bytes);

    let start_data = u64::try_from(end_index).ok()?;
    let end_data = u64::try_from(bytes.len()).ok()?;
    let mut entries = Vec::with_capacity(asset_count);
    let mut place_in_index = 0;
    for _ in 0..asset_count {
        let name_size = usize::from(read_u16_little_endian(&index_bytes, place_in_index)?);
        let name_is_empty = name_size == 0;
        let entry_fits = place_in_index + PACK_INDEX_ENTRY_FIXED_SIZE + name_size <= index_size;
        if name_is_empty || !entry_fits {
            return None;
        }

        place_in_index += 2;
        let name =
            String::from_utf8_lossy(index_bytes.get(place_in_index..place_in_index + name_size)?)
                .into_owned();
        place_in_index += name_size;
        let offset = read_u64_little_endian(&index_bytes, place_in_index)?;
        place_in_index += 8;
        let size = read_u64_little_endian(&index_bytes, place_in_index)?;
        place_in_index += 8;
        let offset_is_in_data = offset >= start_data && offset <= end_data;
        let asset_fits = offset_is_in_data && size <= end_data - offset;
        if !asset_fits {
            return None;
        }

        entries.push(PackEntry::new(
            name,
            isize::try_from(offset).ok()?,
            isize::try_from(size).ok()?,
        ));
    }

    let result = Pack::new(bytes, entries);

    Some(result)
}

/// An asset to write into a pack with [`try_write_pack`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AssetToPack<'a> {
    /// The name the asset is found by in the pack.
    pub name: &'a str,
    /// The bytes of the asset, before they are encrypted.
    pub content: &'a [u8],
}

/// Writes a pack file that holds every asset, in the order of the slice.
///
/// Returns whether the pack is written.
#[must_use]
pub fn try_write_pack(path: &str, assets: &[AssetToPack<'_>]) -> bool {
    for &AssetToPack { name, .. } in assets {
        if u16::try_from(name.len()).is_err() {
            const PACK_NAME_SIZE_MAX: usize = u16::MAX as usize;
            tracing::warn!(
                "fenrir_utils | the asset name {name:?} to write is longer than {PACK_NAME_SIZE_MAX} bytes"
            );
            return false;
        }
    }

    let index_size: usize = assets
        .iter()
        .map(|asset| PACK_INDEX_ENTRY_FIXED_SIZE + asset.name.len())
        .sum();
    let data_size: usize = assets.iter().map(|asset| asset.content.len()).sum();
    let (Ok(asset_count), Ok(index_size_in_header)) =
        (u32::try_from(assets.len()), u32::try_from(index_size))
    else {
        tracing::warn!(
            "fenrir_utils | the pack {path:?} could not be written: the index of {} assets in {index_size} bytes does not fit its header",
            assets.len()
        );
        return false;
    };

    let mut index_bytes = Vec::with_capacity(index_size);
    let mut data_bytes = Vec::with_capacity(data_size);
    let mut offset_asset = PACK_HEADER_SIZE + index_size;
    for (index, &AssetToPack { name, content }) in assets.iter().enumerate() {
        index_bytes.extend_from_slice(&u16::try_from(name.len()).unwrap_or(u16::MAX).to_le_bytes());
        index_bytes.extend_from_slice(name.as_bytes());
        index_bytes.extend_from_slice(
            &u64::try_from(offset_asset)
                .unwrap_or(u64::MAX)
                .to_le_bytes(),
        );
        index_bytes.extend_from_slice(
            &u64::try_from(content.len())
                .unwrap_or(u64::MAX)
                .to_le_bytes(),
        );

        let mut asset_bytes = content.to_vec();
        encrypt_or_decrypt_part_pack(index + 1, &mut asset_bytes);
        data_bytes.append(&mut asset_bytes);
        offset_asset += content.len();
    }

    encrypt_or_decrypt_part_pack(0, &mut index_bytes);

    let mut bytes = Vec::with_capacity(PACK_HEADER_SIZE + index_size + data_size);
    bytes.extend_from_slice(PACK_MAGIC.as_bytes());
    bytes.extend_from_slice(&PACK_VERSION.to_le_bytes());
    bytes.extend_from_slice(&asset_count.to_le_bytes());
    bytes.extend_from_slice(&index_size_in_header.to_le_bytes());
    bytes.append(&mut index_bytes);
    bytes.append(&mut data_bytes);

    if let Err(write_error) = fs::write(path, &bytes) {
        tracing::warn!("fenrir_utils | the pack {path:?} could not be written: {write_error}");
        return false;
    }

    tracing::debug!(
        "fenrir_utils | the pack {path:?} is written and holds {} assets in {} bytes",
        assets.len(),
        bytes.len()
    );

    true
}

/// Applies the `ChaCha20` key stream of a part of a pack to its bytes in place, which encrypts
/// plain bytes and decrypts encrypted ones.
///
/// Part 0 is the index, and part `n` is the asset at place `n - 1` of the index.
#[expect(
    clippy::cast_possible_truncation,
    reason = "the key stream of a part of a pack starts from the low 32 bits of its index, as the packs that the Odin version wrote"
)]
fn encrypt_or_decrypt_part_pack(index_part: usize, bytes: &mut [u8]) {
    let [byte_0, byte_1, byte_2, byte_3] = (index_part as u32).to_le_bytes();
    let iv = [byte_0, byte_1, byte_2, byte_3, 0, 0, 0, 0, 0, 0, 0, 0];

    const PACK_KEY: [u8; 32] = [
        0x3a, 0x91, 0x5c, 0x07, 0xe4, 0x28, 0xb6, 0x4f, 0x13, 0xd9, 0x72, 0xac, 0x5e, 0x80, 0x2b,
        0xf1, 0x66, 0x0d, 0xc3, 0x98, 0x41, 0x7a, 0xe2, 0x35, 0xbf, 0x54, 0x19, 0x8e, 0xd7, 0x22,
        0x6b, 0xa0,
    ];
    let mut cipher = ChaCha20::new(&PACK_KEY.into(), &iv.into());
    cipher.apply_keystream(bytes);
}

/// Returns the little-endian `u16` at a place in bytes, or `None` when the bytes end before it.
#[must_use]
fn read_u16_little_endian(bytes: &[u8], place: usize) -> Option<u16> {
    bytes
        .get(place..)?
        .first_chunk()
        .copied()
        .map(u16::from_le_bytes)
}

/// Returns the little-endian `u32` at a place in bytes, or `None` when the bytes end before it.
#[must_use]
fn read_u32_little_endian(bytes: &[u8], place: usize) -> Option<u32> {
    bytes
        .get(place..)?
        .first_chunk()
        .copied()
        .map(u32::from_le_bytes)
}

/// Returns the little-endian `u64` at a place in bytes, or `None` when the bytes end before it.
#[must_use]
fn read_u64_little_endian(bytes: &[u8], place: usize) -> Option<u64> {
    bytes
        .get(place..)?
        .first_chunk()
        .copied()
        .map(u64::from_le_bytes)
}

#[cfg(test)]
#[path = "asset_management_tests.rs"]
mod tests;
