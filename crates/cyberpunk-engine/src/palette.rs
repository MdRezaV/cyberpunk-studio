//! First-class palette management: classic pixel-art presets, import/export
//! for `.gpl` (GIMP/Aseprite), `.hex` (Lospec), `.pal` (JASC-PAL), and `.ase`
//! (Adobe Swatch Exchange), hue-shifted ramp generation, usage stats, and
//! indexed color mode with live swatch remapping.

use crate::color_space::{generate_hue_shifted_ramp, oklab_distance_sq, rgb_to_oklab, Oklab};
use crate::effects::Rgb;
use image::{Rgba, RgbaImage};
use serde::{Deserialize, Serialize};

/// A first-class RGBA palette with lock flags and optional transparent index.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Palette {
    pub name: String,
    pub colors: Vec<[u8; 4]>,
    #[serde(default)]
    pub locked: Vec<bool>,
    #[serde(default)]
    pub transparent_index: Option<usize>,
}

impl Default for Palette {
    fn default() -> Self {
        Self::builtin("sweetie16").unwrap_or_else(|| Self::new("Default", vec![[0, 0, 0, 255], [255, 255, 255, 255]]))
    }
}

impl Palette {
    pub fn new(name: impl Into<String>, colors: Vec<[u8; 4]>) -> Self {
        let len = colors.len();
        Self {
            name: name.into(),
            colors,
            locked: vec![false; len],
            transparent_index: None,
        }
    }

    pub fn from_rgb(name: impl Into<String>, rgb: Vec<Rgb>) -> Self {
        let colors = rgb.into_iter().map(|c| [c[0], c[1], c[2], 255]).collect();
        Self::new(name, colors)
    }

    pub fn rgb_colors(&self) -> Vec<Rgb> {
        self.colors.iter().map(|c| [c[0], c[1], c[2]]).collect()
    }

    pub fn len(&self) -> usize {
        self.colors.len()
    }

    pub fn is_empty(&self) -> bool {
        self.colors.is_empty()
    }

    pub fn add_color(&mut self, color: [u8; 4]) -> usize {
        self.colors.push(color);
        self.locked.push(false);
        self.colors.len() - 1
    }

    pub fn remove_color(&mut self, index: usize) -> Option<[u8; 4]> {
        if index >= self.colors.len() {
            return None;
        }
        if index < self.locked.len() {
            self.locked.remove(index);
        }
        if let Some(t) = self.transparent_index {
            if t == index {
                self.transparent_index = None;
            } else if t > index {
                self.transparent_index = Some(t - 1);
            }
        }
        Some(self.colors.remove(index))
    }

    pub fn move_color(&mut self, from: usize, to: usize) {
        if from >= self.colors.len() || to >= self.colors.len() || from == to {
            return;
        }
        self.ensure_locked_len();
        let c = self.colors.remove(from);
        let l = self.locked.remove(from);
        self.colors.insert(to, c);
        self.locked.insert(to, l);
    }

    pub fn is_locked(&self, index: usize) -> bool {
        self.locked.get(index).copied().unwrap_or(false)
    }

    pub fn set_locked(&mut self, index: usize, locked: bool) {
        self.ensure_locked_len();
        if let Some(slot) = self.locked.get_mut(index) {
            *slot = locked;
        }
    }

    fn ensure_locked_len(&mut self) {
        if self.locked.len() != self.colors.len() {
            self.locked.resize(self.colors.len(), false);
        }
    }

    /// Append a hue-shifted ramp around `base` (cooler shadows, warmer highlights).
    pub fn append_ramp(&mut self, base: Rgb, steps: usize, hue_shift_deg: f32, contrast: f32) {
        for c in generate_hue_shifted_ramp(base, steps, hue_shift_deg, contrast) {
            self.add_color([c[0], c[1], c[2], 255]);
        }
    }

    /// Find the nearest palette index using perceptual Oklab distance.
    pub fn nearest_index(&self, color: Rgb) -> usize {
        if self.colors.is_empty() {
            return 0;
        }
        let target = rgb_to_oklab(color);
        let mut best = 0usize;
        let mut best_dist = f32::INFINITY;
        for (i, c) in self.colors.iter().enumerate() {
            let lab = rgb_to_oklab([c[0], c[1], c[2]]);
            let d = oklab_distance_sq(target, lab);
            if d < best_dist {
                best_dist = d;
                best = i;
            }
        }
        best
    }

    /// Count how many pixels in `image` match each swatch exactly.
    pub fn usage_counts(&self, image: &RgbaImage) -> Vec<u64> {
        let mut counts = vec![0u64; self.colors.len()];
        for p in image.pixels() {
            if p[3] == 0 {
                continue;
            }
            if let Some(idx) = self.colors.iter().position(|c| *c == p.0) {
                counts[idx] += 1;
            }
        }
        counts
    }

    /// Remove unlocked swatches that are never used in `image`.
    /// Returns the number of swatches removed.
    pub fn prune_unused(&mut self, image: &RgbaImage) -> usize {
        self.ensure_locked_len();
        let counts = self.usage_counts(image);
        let mut removed = 0usize;
        let mut i = self.colors.len();
        while i > 0 {
            i -= 1;
            if counts[i] == 0 && !self.locked[i] && self.transparent_index != Some(i) {
                self.remove_color(i);
                removed += 1;
            }
        }
        removed
    }

    /// Export as comma-separated hex string (compatible with Cyberpunk Engine's `palette` param).
    pub fn to_hex_csv(&self) -> String {
        self.colors
            .iter()
            .map(|c| format!("{:02x}{:02x}{:02x}", c[0], c[1], c[2]))
            .collect::<Vec<_>>()
            .join(",")
    }

    /// Export as Lospec `.hex` format (one 6-digit hex color per line).
    pub fn to_hex_file(&self) -> String {
        let mut out = String::new();
        for c in &self.colors {
            out.push_str(&format!("{:02x}{:02x}{:02x}\n", c[0], c[1], c[2]));
        }
        out
    }

    /// Parse a Lospec `.hex` file (or any newline/comma-separated hex list).
    pub fn from_hex_file(name: impl Into<String>, text: &str) -> Result<Self, String> {
        let mut colors = Vec::new();
        for raw in text.split(|c: char| c.is_whitespace() || c == ',' || c == ';') {
            let trimmed = raw.trim().trim_start_matches('#');
            if trimmed.is_empty() {
                continue;
            }
            if let Some(rgb) = crate::params::parse_hex(trimmed) {
                colors.push([rgb[0], rgb[1], rgb[2], 255]);
            }
        }
        if colors.is_empty() {
            return Err("No valid hex colors found".into());
        }
        Ok(Self::new(name, colors))
    }

    /// Export as GIMP / Aseprite `.gpl` format.
    pub fn to_gpl(&self) -> String {
        let mut out = format!("GIMP Palette\nName: {}\nColumns: 8\n#\n", self.name);
        for (i, c) in self.colors.iter().enumerate() {
            out.push_str(&format!("{:3} {:3} {:3}\tColor {}\n", c[0], c[1], c[2], i));
        }
        out
    }

    /// Parse a GIMP / Aseprite `.gpl` palette file.
    pub fn from_gpl(text: &str) -> Result<Self, String> {
        let mut name = "Imported GPL".to_string();
        let mut colors = Vec::new();
        for line in text.lines() {
            let trimmed = line.trim();
            if trimmed.is_empty() || trimmed.starts_with('#') || trimmed.starts_with("GIMP Palette") || trimmed.starts_with("Columns:") {
                continue;
            }
            if let Some(rest) = trimmed.strip_prefix("Name:") {
                let n = rest.trim();
                if !n.is_empty() {
                    name = n.to_string();
                }
                continue;
            }
            let parts: Vec<&str> = trimmed.split_whitespace().collect();
            if parts.len() >= 3 {
                if let (Ok(r), Ok(g), Ok(b)) = (
                    parts[0].parse::<u8>(),
                    parts[1].parse::<u8>(),
                    parts[2].parse::<u8>(),
                ) {
                    colors.push([r, g, b, 255]);
                }
            }
        }
        if colors.is_empty() {
            return Err("No valid colors found in GPL palette".into());
        }
        Ok(Self::new(name, colors))
    }

    /// Export as JASC-PAL `.pal` format.
    pub fn to_jasc_pal(&self) -> String {
        let mut out = format!("JASC-PAL\r\n0100\r\n{}\r\n", self.colors.len());
        for c in &self.colors {
            out.push_str(&format!("{} {} {}\r\n", c[0], c[1], c[2]));
        }
        out
    }

    /// Parse a JASC-PAL `.pal` file.
    pub fn from_jasc_pal(name: impl Into<String>, text: &str) -> Result<Self, String> {
        let mut lines = text.lines().map(str::trim).filter(|l| !l.is_empty());
        let header = lines.next().unwrap_or_default();
        if header != "JASC-PAL" {
            return Err("Missing JASC-PAL header".into());
        }
        let _version = lines.next();
        let _count = lines.next();
        let mut colors = Vec::new();
        for line in lines {
            let parts: Vec<&str> = line.split_whitespace().collect();
            if parts.len() >= 3 {
                if let (Ok(r), Ok(g), Ok(b)) = (
                    parts[0].parse::<u8>(),
                    parts[1].parse::<u8>(),
                    parts[2].parse::<u8>(),
                ) {
                    colors.push([r, g, b, 255]);
                }
            }
        }
        if colors.is_empty() {
            return Err("No valid colors found in JASC-PAL file".into());
        }
        Ok(Self::new(name, colors))
    }

    /// Export as Adobe Swatch Exchange (`.ase`) binary format.
    pub fn to_ase_bytes(&self) -> Vec<u8> {
        let mut buf = Vec::new();
        buf.extend_from_slice(b"ASEF");
        buf.extend_from_slice(&1u16.to_be_bytes()); // major
        buf.extend_from_slice(&0u16.to_be_bytes()); // minor
        buf.extend_from_slice(&(self.colors.len() as u32).to_be_bytes());

        for (i, c) in self.colors.iter().enumerate() {
            let label = format!("Color {i}");
            let utf16: Vec<u16> = label.encode_utf16().chain(std::iter::once(0)).collect();
            let mut block = Vec::new();
            block.extend_from_slice(&(utf16.len() as u16).to_be_bytes());
            for code in utf16 {
                block.extend_from_slice(&code.to_be_bytes());
            }
            block.extend_from_slice(b"RGB ");
            block.extend_from_slice(&(c[0] as f32 / 255.0).to_be_bytes());
            block.extend_from_slice(&(c[1] as f32 / 255.0).to_be_bytes());
            block.extend_from_slice(&(c[2] as f32 / 255.0).to_be_bytes());
            block.extend_from_slice(&2u16.to_be_bytes()); // normal color type

            buf.extend_from_slice(&0x0001u16.to_be_bytes()); // color entry block
            buf.extend_from_slice(&(block.len() as u32).to_be_bytes());
            buf.extend_from_slice(&block);
        }
        buf
    }

    /// Parse an Adobe Swatch Exchange (`.ase`) binary palette file.
    pub fn from_ase_bytes(name: impl Into<String>, bytes: &[u8]) -> Result<Self, String> {
        if bytes.len() < 12 || &bytes[0..4] != b"ASEF" {
            return Err("Invalid ASEF header".into());
        }
        let block_count = u32::from_be_bytes([bytes[8], bytes[9], bytes[10], bytes[11]]) as usize;
        let mut pos = 12usize;
        let mut colors = Vec::new();

        for _ in 0..block_count {
            if pos + 6 > bytes.len() {
                break;
            }
            let block_type = u16::from_be_bytes([bytes[pos], bytes[pos + 1]]);
            let block_len = u32::from_be_bytes([
                bytes[pos + 2],
                bytes[pos + 3],
                bytes[pos + 4],
                bytes[pos + 5],
            ]) as usize;
            pos += 6;
            if pos + block_len > bytes.len() {
                break;
            }
            let block = &bytes[pos..pos + block_len];
            pos += block_len;

            if block_type != 0x0001 || block.len() < 2 {
                continue;
            }
            let name_len = u16::from_be_bytes([block[0], block[1]]) as usize;
            let mut bpos = 2 + name_len * 2;
            if bpos + 4 > block.len() {
                continue;
            }
            let model = &block[bpos..bpos + 4];
            bpos += 4;
            if model == b"RGB " && bpos + 12 <= block.len() {
                let r = f32::from_be_bytes([block[bpos], block[bpos + 1], block[bpos + 2], block[bpos + 3]]);
                let g = f32::from_be_bytes([block[bpos + 4], block[bpos + 5], block[bpos + 6], block[bpos + 7]]);
                let b = f32::from_be_bytes([block[bpos + 8], block[bpos + 9], block[bpos + 10], block[bpos + 11]]);
                colors.push([
                    (r.clamp(0.0, 1.0) * 255.0).round() as u8,
                    (g.clamp(0.0, 1.0) * 255.0).round() as u8,
                    (b.clamp(0.0, 1.0) * 255.0).round() as u8,
                    255,
                ]);
            } else if model == b"Gray" && bpos + 4 <= block.len() {
                let v = f32::from_be_bytes([block[bpos], block[bpos + 1], block[bpos + 2], block[bpos + 3]]);
                let g = (v.clamp(0.0, 1.0) * 255.0).round() as u8;
                colors.push([g, g, g, 255]);
            }
        }
        if colors.is_empty() {
            return Err("No RGB/Gray swatches found in ASE file".into());
        }
        Ok(Self::new(name, colors))
    }

    /// Auto-detect palette format from extension or content.
    pub fn from_bytes(name: &str, ext: &str, bytes: &[u8]) -> Result<Self, String> {
        match ext.trim_start_matches('.').to_ascii_lowercase().as_str() {
            "ase" => Self::from_ase_bytes(name, bytes),
            "gpl" => Self::from_gpl(&String::from_utf8_lossy(bytes)),
            "pal" => Self::from_jasc_pal(name, &String::from_utf8_lossy(bytes)),
            "hex" => Self::from_hex_file(name, &String::from_utf8_lossy(bytes)),
            _ => {
                if bytes.starts_with(b"ASEF") {
                    Self::from_ase_bytes(name, bytes)
                } else {
                    let text = String::from_utf8_lossy(bytes);
                    if text.trim_start().starts_with("GIMP Palette") {
                        Self::from_gpl(&text)
                    } else if text.trim_start().starts_with("JASC-PAL") {
                        Self::from_jasc_pal(name, &text)
                    } else {
                        Self::from_hex_file(name, &text)
                    }
                }
            }
        }
    }

    /// List of built-in pixel-art palette IDs.
    pub fn builtin_ids() -> &'static [&'static str] {
        &[
            "sweetie16",
            "pico8",
            "endesga32",
            "db16",
            "gameboy_dmg",
            "cga",
            "mocha",
            "nord",
            "dracula",
        ]
    }

    /// Load a built-in classic pixel-art palette by ID.
    pub fn builtin(id: &str) -> Option<Self> {
        let (name, hex) = match id {
            "sweetie16" => (
                "Sweetie 16",
                "1a1c2c,5d275d,b13e53,ef7d57,ffcd75,a7f070,38b764,257179,29366f,3b5dc9,41a6f6,73eff7,f4f4f4,94b0c2,566c86,333c57",
            ),
            "pico8" => (
                "PICO-8",
                "000000,1d2b53,7e2553,008751,ab5236,5f574f,c2c3c7,fff1e8,ff004d,ffa300,ffec27,00e436,29adff,83769c,ff77a8,ffccaa",
            ),
            "endesga32" => (
                "EDG 32",
                "be4a2f,d77643,ead4aa,e4a672,b86f50,733e39,3e2731,a22633,e43b44,f77622,feae34,fee761,63c74d,3e8948,265c42,193c3e,124e89,0099db,2ce8f5,ffffff,c0cbdc,8b9bb4,5a6988,3a4466,262b44,181425,ff0044,68386c,b55088,f6757a,e8b796,c28569",
            ),
            "db16" => (
                "DawnBringer 16",
                "140c1c,442434,30346d,4e4a4e,854c30,346524,d04648,757161,597dce,d27d2c,8595a1,6daa2c,d2aa99,6dc2ca,dad45e,deeed6",
            ),
            "gameboy_dmg" => ("GameBoy DMG", "0f380f,306230,8bac0f,9bbc0f"),
            "cga" => ("CGA", "000000,55ffff,ff55ff,ffffff"),
            "mocha" => (
                "Dark Mocha",
                "100c0d,20191b,35292c,594448,ad9590,d9c18f,e5a580,f0ba99,f5e6d8,a8bf8a,91b4c7,d98080",
            ),
            "nord" => (
                "Nord",
                "2e3440,3b4252,434c5e,4c566a,d8dee9,e5e9f0,eceff4,8fbcbb,88c0d0,81a1c1,5e81ac,bf616a,d08770,ebcb8b,a3be8c,b48ead",
            ),
            "dracula" => (
                "Dracula",
                "1e1f29,282a36,44475a,6272a4,f8f8f2,bd93f9,ff79c6,8be9fd,50fa7b,ffb86c,ff5555,f1fa8c",
            ),
            _ => return None,
        };
        Self::from_hex_file(name, hex).ok()
    }
}

/// An indexed-color image whose pixels reference swatches in `palette`.
/// Editing a swatch live-remaps every pixel using that index.
#[derive(Clone, Debug)]
pub struct IndexedImage {
    pub width: u32,
    pub height: u32,
    pub indices: Vec<u16>,
    pub palette: Palette,
}

impl IndexedImage {
    pub fn from_rgba(image: &RgbaImage, palette: Palette) -> Self {
        let (w, h) = image.dimensions();
        let transparent = palette.transparent_index.unwrap_or(0) as u16;
        let palette_lab: Vec<Oklab> = palette
            .colors
            .iter()
            .map(|c| rgb_to_oklab([c[0], c[1], c[2]]))
            .collect();
        let mut indices = Vec::with_capacity((w * h) as usize);
        for p in image.pixels() {
            if p[3] < 128 && palette.transparent_index.is_some() {
                indices.push(transparent);
                continue;
            }
            let lab = rgb_to_oklab([p[0], p[1], p[2]]);
            let mut best = 0u16;
            let mut best_d = f32::INFINITY;
            for (i, &pl) in palette_lab.iter().enumerate() {
                if palette.transparent_index == Some(i) {
                    continue;
                }
                let d = oklab_distance_sq(lab, pl);
                if d < best_d {
                    best_d = d;
                    best = i as u16;
                }
            }
            indices.push(best);
        }
        Self {
            width: w,
            height: h,
            indices,
            palette,
        }
    }

    pub fn set_swatch(&mut self, index: usize, color: [u8; 4]) {
        if let Some(slot) = self.palette.colors.get_mut(index) {
            *slot = color;
        }
    }

    pub fn to_rgba(&self) -> RgbaImage {
        let mut out = RgbaImage::new(self.width, self.height);
        for y in 0..self.height {
            for x in 0..self.width {
                let idx = self.indices[(y * self.width + x) as usize] as usize;
                if self.palette.transparent_index == Some(idx) {
                    out.put_pixel(x, y, Rgba([0, 0, 0, 0]));
                } else if let Some(&c) = self.palette.colors.get(idx) {
                    out.put_pixel(x, y, Rgba(c));
                }
            }
        }
        out
    }
}
