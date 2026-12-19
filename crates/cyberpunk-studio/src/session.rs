//! The image session: the currently open image and its metadata.

use image::{RgbImage, RgbaImage};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

/// The image the studio is working on.
#[derive(Clone, Debug)]
pub struct LoadedImage {
    /// Where the image was loaded from.
    #[allow(dead_code)]
    pub path: PathBuf,
    pub image: RgbImage,
    /// Full RGBA image preserving transparency.
    pub rgba: RgbaImage,
    pub has_alpha: bool,
    /// The raw EXIF (TIFF) payload of the source, if it had one.
    pub exif: Option<Vec<u8>>,
}

impl LoadedImage {
    pub fn from_rgba(path: PathBuf, rgba: RgbaImage, exif: Option<Vec<u8>>) -> Self {
        let image = image::buffer::ConvertBuffer::convert(&rgba);
        let has_alpha = rgba.as_raw().chunks_exact(4).any(|p|p[3]!=255);
        Self {
            path,
            image,
            has_alpha,
            rgba,
            exif,
        }
    }

    pub fn width(&self) -> u32 {
        self.rgba.width()
    }

    pub fn height(&self) -> u32 {
        self.rgba.height()
    }
}

/// The open image, shared between the commands.
#[derive(Default)]
pub struct Session {
    inner: Mutex<Option<Arc<LoadedImage>>>,
}

impl Session {
    pub fn new() -> Session {
        Session {
            inner: Mutex::new(None),
        }
    }

    /// The open image. The image is shared, not copied, so a render can work
    /// on it without duplicating the pixels.
    pub fn get(&self) -> Option<Arc<LoadedImage>> {
        self.inner.lock().ok().and_then(|guard| guard.clone())
    }

    pub fn set(&self, image: Arc<LoadedImage>) {
        if let Ok(mut guard) = self.inner.lock() {
            *guard = Some(image);
        }
    }

    pub fn clear(&self) {
        if let Ok(mut guard) = self.inner.lock() {
            *guard = None;
        }
    }
}

/// Errors raised while loading an image.
#[derive(Debug, thiserror::Error)]
pub enum LoadError {
    #[error("Could not read the file: {0}")]
    Io(String),
    #[error("Could not decode the image: {0}")]
    Decode(String),
}

/// Load an image from disk, preserving alpha channel.
pub fn load_image(path: &Path) -> Result<Arc<LoadedImage>, LoadError> {
    let bytes = std::fs::read(path).map_err(|error| LoadError::Io(error.to_string()))?;
    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    if ext == "ase" || ext == "aseprite" {
        let name = path
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("sprite");
        let doc = cyberpunk_engine::decode_aseprite(&bytes, name).map_err(LoadError::Decode)?;
        let rgba = doc.composite_frame(0);
        return Ok(Arc::new(LoadedImage::from_rgba(
            path.to_path_buf(),
            rgba,
            None,
        )));
    }
    let decoded = image::load_from_memory(&bytes)
        .map_err(|error| LoadError::Decode(error.to_string()))?;
    let exif = extract_exif(&bytes);
    let rgba = decoded.to_rgba8();
    Ok(Arc::new(LoadedImage::from_rgba(
        path.to_path_buf(),
        rgba,
        exif,
    )))
}

/// Extract the raw EXIF (TIFF) payload of an encoded image.
pub fn extract_exif(bytes: &[u8]) -> Option<Vec<u8>> {
    if bytes.starts_with(&[0xFF, 0xD8]) {
        extract_jpeg_exif(bytes)
    } else if bytes.starts_with(b"\x89PNG") {
        extract_png_exif(bytes)
    } else if bytes.starts_with(b"RIFF") {
        extract_webp_exif(bytes)
    } else {
        None
    }
}

fn extract_jpeg_exif(bytes: &[u8]) -> Option<Vec<u8>> {
    let mut position = 2usize; // skip the SOI marker
    while position + 4 <= bytes.len() {
        if bytes[position] != 0xFF {
            position += 1;
            continue;
        }
        let marker = bytes[position + 1];
        position += 2;
        match marker {
            // Standalone markers carry no payload.
            0x01 | 0xD0..=0xD9 => continue,
            _ => {}
        }
        if position + 2 > bytes.len() {
            break;
        }
        let length = u16::from_be_bytes([bytes[position], bytes[position + 1]]) as usize;
        if length < 2 || position + length > bytes.len() {
            break;
        }
        let payload = &bytes[position + 2..position + length];
        if marker == 0xE1 && payload.len() > 6 && &payload[0..6] == b"Exif\0\0" {
            return Some(payload[6..].to_vec());
        }
        position += length;
    }
    None
}

fn extract_png_exif(bytes: &[u8]) -> Option<Vec<u8>> {
    let mut position = 8usize; // skip the PNG signature
    while position + 8 <= bytes.len() {
        let length = u32::from_be_bytes([
            bytes[position],
            bytes[position + 1],
            bytes[position + 2],
            bytes[position + 3],
        ]) as usize;
        let kind = &bytes[position + 4..position + 8];
        let data_start = position + 8;
        let data_end = data_start.checked_add(length)?;
        if data_end > bytes.len() {
            break;
        }
        if kind == b"eXIf" {
            return Some(bytes[data_start..data_end].to_vec());
        }
        position = data_end + 4; // skip the CRC
    }
    None
}

fn extract_webp_exif(bytes: &[u8]) -> Option<Vec<u8>> {
    let mut position = 12usize; // RIFF header + WEBP
    while position + 8 <= bytes.len() {
        let kind = &bytes[position..position + 4];
        let length =
            u32::from_le_bytes([
                bytes[position + 4],
                bytes[position + 5],
                bytes[position + 6],
                bytes[position + 7],
            ]) as usize;
        let data_start = position + 8;
        let data_end = data_start.checked_add(length)?;
        if data_end > bytes.len() {
            break;
        }
        if kind == b"EXIF" {
            return Some(bytes[data_start..data_end].to_vec());
        }
        position = data_end + (length % 2);
    }
    None
}
