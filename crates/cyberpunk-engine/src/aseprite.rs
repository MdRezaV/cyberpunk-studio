//! Pure-Rust Aseprite (`.ase` / `.aseprite`) binary file format encoder & decoder.
//!
//! Supports RGBA sprites, multiple layers (with blend mode, opacity, visibility),
//! animation frames with durations, zlib-compressed cels (`0x2005`), palettes
//! (`0x2019`), and animation tags (`0x2018`).

use crate::palette::Palette;
use crate::sprite::{AnimationTag, FrameData, Layer, LayerBlendMode, SpriteDocument, TagDirection};
use flate2::read::ZlibDecoder;
use flate2::write::ZlibEncoder;
use flate2::Compression;
use image::{Rgba, RgbaImage};
use std::io::{Read, Write};

const FILE_MAGIC: u16 = 0xA5E0;
const FRAME_MAGIC: u16 = 0xF1FA;
const CHUNK_LAYER: u16 = 0x2004;
const CHUNK_CEL: u16 = 0x2005;
const CHUNK_TAGS: u16 = 0x2018;
const CHUNK_PALETTE: u16 = 0x2019;

fn push_string(buf: &mut Vec<u8>, s: &str) {
    let bytes = s.as_bytes();
    buf.extend_from_slice(&(bytes.len() as u16).to_le_bytes());
    buf.extend_from_slice(bytes);
}

fn read_u16(b: &[u8], off: usize) -> u16 {
    u16::from_le_bytes([b[off], b[off + 1]])
}

fn read_i16(b: &[u8], off: usize) -> i16 {
    i16::from_le_bytes([b[off], b[off + 1]])
}

fn read_u32(b: &[u8], off: usize) -> u32 {
    u32::from_le_bytes([b[off], b[off + 1], b[off + 2], b[off + 3]])
}

fn blend_to_ase(mode: LayerBlendMode) -> u16 {
    match mode {
        LayerBlendMode::Normal => 0,
        LayerBlendMode::Multiply => 1,
        LayerBlendMode::Screen => 2,
        LayerBlendMode::Overlay => 3,
        LayerBlendMode::Darken => 4,
        LayerBlendMode::Lighten => 5,
        LayerBlendMode::Difference => 10,
        LayerBlendMode::Add => 16,
    }
}

fn ase_to_blend(v: u16) -> LayerBlendMode {
    match v {
        1 => LayerBlendMode::Multiply,
        2 => LayerBlendMode::Screen,
        3 => LayerBlendMode::Overlay,
        4 => LayerBlendMode::Darken,
        5 => LayerBlendMode::Lighten,
        10 => LayerBlendMode::Difference,
        16 => LayerBlendMode::Add,
        _ => LayerBlendMode::Normal,
    }
}

fn wrap_chunk(chunk_type: u16, data: &[u8]) -> Vec<u8> {
    let size = (6 + data.len()) as u32;
    let mut out = Vec::with_capacity(size as usize);
    out.extend_from_slice(&size.to_le_bytes());
    out.extend_from_slice(&chunk_type.to_le_bytes());
    out.extend_from_slice(data);
    out
}

/// Encode a `SpriteDocument` into valid `.aseprite` binary bytes.
pub fn encode_aseprite(doc: &SpriteDocument) -> Result<Vec<u8>, String> {
    let mut frames_bytes = Vec::new();
    let frame_count = doc.frames.len().max(1);

    for f in 0..frame_count {
        let mut chunks: Vec<Vec<u8>> = Vec::new();

        // Layer, Tag, and Palette chunks live in frame 0.
        if f == 0 {
            // Palette chunk (0x2019)
            let pcount = doc.palette.colors.len() as u32;
            let mut pdata = Vec::new();
            pdata.extend_from_slice(&pcount.to_le_bytes());
            pdata.extend_from_slice(&0u32.to_le_bytes()); // first
            pdata.extend_from_slice(&pcount.saturating_sub(1).to_le_bytes()); // last
            pdata.extend_from_slice(&[0u8; 8]); // reserved
            for c in &doc.palette.colors {
                pdata.extend_from_slice(&0u16.to_le_bytes()); // flags
                pdata.extend_from_slice(c);
            }
            chunks.push(wrap_chunk(CHUNK_PALETTE, &pdata));

            // Layer chunks (0x2004)
            for layer in &doc.layers {
                let mut flags: u16 = 0;
                if layer.visible {
                    flags |= 1;
                }
                if !layer.locked {
                    flags |= 2;
                }
                let mut ldata = Vec::new();
                ldata.extend_from_slice(&flags.to_le_bytes());
                ldata.extend_from_slice(&0u16.to_le_bytes()); // normal image layer
                ldata.extend_from_slice(&0u16.to_le_bytes()); // child level
                ldata.extend_from_slice(&0u16.to_le_bytes()); // default width
                ldata.extend_from_slice(&0u16.to_le_bytes()); // default height
                ldata.extend_from_slice(&blend_to_ase(layer.blend_mode).to_le_bytes());
                ldata.push((layer.opacity.clamp(0.0, 1.0) * 255.0).round() as u8);
                ldata.extend_from_slice(&[0u8; 3]); // future
                push_string(&mut ldata, &layer.name);
                chunks.push(wrap_chunk(CHUNK_LAYER, &ldata));
            }

            // Tags chunk (0x2018)
            if !doc.tags.is_empty() {
                let mut tdata = Vec::new();
                tdata.extend_from_slice(&(doc.tags.len() as u16).to_le_bytes());
                tdata.extend_from_slice(&[0u8; 8]); // future
                for tag in &doc.tags {
                    tdata.extend_from_slice(&(tag.from_frame as u16).to_le_bytes());
                    tdata.extend_from_slice(&(tag.to_frame as u16).to_le_bytes());
                    let dir: u8 = match tag.direction {
                        TagDirection::Forward => 0,
                        TagDirection::Reverse => 1,
                        TagDirection::PingPong => 2,
                    };
                    tdata.push(dir);
                    tdata.extend_from_slice(&0u16.to_le_bytes()); // repeat infinite
                    tdata.extend_from_slice(&[0u8; 6]); // future
                    tdata.extend_from_slice(&[0xE5, 0xA5, 0x80]); // tag RGB
                    tdata.push(0); // extra zero
                    push_string(&mut tdata, &tag.name);
                }
                chunks.push(wrap_chunk(CHUNK_TAGS, &tdata));
            }
        }

        // Cel chunks (0x2005, compressed image cel type 2)
        for (li, layer) in doc.layers.iter().enumerate() {
            let Some(Some(cel)) = layer.cels.get(f) else {
                continue;
            };
            let mut encoder = ZlibEncoder::new(Vec::new(), Compression::default());
            encoder
                .write_all(cel.as_raw())
                .map_err(|e| format!("zlib encode failed: {e}"))?;
            let compressed = encoder
                .finish()
                .map_err(|e| format!("zlib finish failed: {e}"))?;

            let mut cdata = Vec::new();
            cdata.extend_from_slice(&(li as u16).to_le_bytes()); // layer index
            cdata.extend_from_slice(&0i16.to_le_bytes()); // x
            cdata.extend_from_slice(&0i16.to_le_bytes()); // y
            cdata.push(255); // cel opacity
            cdata.extend_from_slice(&2u16.to_le_bytes()); // compressed image
            cdata.extend_from_slice(&0i16.to_le_bytes()); // z-index
            cdata.extend_from_slice(&[0u8; 5]); // future
            cdata.extend_from_slice(&(cel.width() as u16).to_le_bytes());
            cdata.extend_from_slice(&(cel.height() as u16).to_le_bytes());
            cdata.extend_from_slice(&compressed);
            chunks.push(wrap_chunk(CHUNK_CEL, &cdata));
        }

        let chunks_len: usize = chunks.iter().map(|c| c.len()).sum();
        let frame_bytes = (16 + chunks_len) as u32;
        let duration = doc
            .frames
            .get(f)
            .map(|fd| fd.duration_ms)
            .unwrap_or(100)
            .min(u16::MAX as u32) as u16;

        frames_bytes.extend_from_slice(&frame_bytes.to_le_bytes());
        frames_bytes.extend_from_slice(&FRAME_MAGIC.to_le_bytes());
        let old_count = chunks.len().min(u16::MAX as usize) as u16;
        frames_bytes.extend_from_slice(&old_count.to_le_bytes());
        frames_bytes.extend_from_slice(&duration.to_le_bytes());
        frames_bytes.extend_from_slice(&[0u8; 2]); // future
        frames_bytes.extend_from_slice(&(chunks.len() as u32).to_le_bytes());
        for c in chunks {
            frames_bytes.extend_from_slice(&c);
        }
    }

    let file_size = (128 + frames_bytes.len()) as u32;
    let mut header = vec![0u8; 128];
    header[0..4].copy_from_slice(&file_size.to_le_bytes());
    header[4..6].copy_from_slice(&FILE_MAGIC.to_le_bytes());
    header[6..8].copy_from_slice(&(frame_count as u16).to_le_bytes());
    header[8..10].copy_from_slice(&(doc.width as u16).to_le_bytes());
    header[10..12].copy_from_slice(&(doc.height as u16).to_le_bytes());
    header[12..14].copy_from_slice(&32u16.to_le_bytes()); // RGBA 32 bpp
    header[14..18].copy_from_slice(&1u32.to_le_bytes()); // opacity valid flag
    header[18..20].copy_from_slice(&100u16.to_le_bytes()); // default speed
    header[28] = 0; // transparent palette index
    let ncolors = doc.palette.colors.len().min(u16::MAX as usize) as u16;
    header[32..34].copy_from_slice(&ncolors.to_le_bytes());
    header[34] = 1; // pixel width ratio
    header[35] = 1; // pixel height ratio

    let mut out = Vec::with_capacity(file_size as usize);
    out.extend_from_slice(&header);
    out.extend_from_slice(&frames_bytes);
    Ok(out)
}

/// Decode an `.ase` / `.aseprite` binary file into a `SpriteDocument`.
pub fn decode_aseprite(bytes: &[u8], name: impl Into<String>) -> Result<SpriteDocument, String> {
    if bytes.len() < 128 {
        return Err("File too small to be an Aseprite document".into());
    }
    if read_u16(bytes, 4) != FILE_MAGIC {
        return Err("Invalid Aseprite magic header".into());
    }
    let frame_count = read_u16(bytes, 6) as usize;
    let width = read_u16(bytes, 8) as u32;
    let height = read_u16(bytes, 10) as u32;
    let bpp = read_u16(bytes, 12);
    if width == 0 || height == 0 {
        return Err("Invalid sprite dimensions".into());
    }

    let mut doc = SpriteDocument::new_blank(width, height, name);
    doc.layers.clear();
    doc.frames.clear();
    doc.palette = Palette::new("Aseprite", Vec::new());

    let mut pos = 128usize;
    for f in 0..frame_count {
        if pos + 16 > bytes.len() {
            break;
        }
        let frame_size = read_u32(bytes, pos) as usize;
        if read_u16(bytes, pos + 4) != FRAME_MAGIC {
            return Err("Invalid Aseprite frame magic".into());
        }
        let old_chunks = read_u16(bytes, pos + 6) as usize;
        let duration = read_u16(bytes, pos + 8) as u32;
        let new_chunks = read_u32(bytes, pos + 12) as usize;
        let chunk_count = if new_chunks == 0 { old_chunks } else { new_chunks };
        doc.frames.push(FrameData {
            duration_ms: duration.max(10),
        });

        let frame_end = (pos + frame_size).min(bytes.len());
        let mut cpos = pos + 16;

        for _ in 0..chunk_count {
            if cpos + 6 > frame_end {
                break;
            }
            let csize = read_u32(bytes, cpos) as usize;
            let ctype = read_u16(bytes, cpos + 4);
            if csize < 6 || cpos + csize > frame_end {
                break;
            }
            let data = &bytes[cpos + 6..cpos + csize];
            cpos += csize;

            match ctype {
                CHUNK_LAYER if data.len() >= 18 => {
                    let flags = read_u16(data, 0);
                    let blend = ase_to_blend(read_u16(data, 10));
                    let opacity = data[12] as f32 / 255.0;
                    let name_len = read_u16(data, 16) as usize;
                    let lname = if 18 + name_len <= data.len() {
                        String::from_utf8_lossy(&data[18..18 + name_len]).into_owned()
                    } else {
                        format!("Layer {}", doc.layers.len() + 1)
                    };
                    let mut layer = Layer::new(doc.alloc_layer_id(), lname, frame_count);
                    layer.visible = (flags & 1) != 0;
                    layer.locked = (flags & 2) == 0;
                    layer.blend_mode = blend;
                    layer.opacity = opacity;
                    doc.layers.push(layer);
                }
                CHUNK_PALETTE if data.len() >= 20 => {
                    let first = read_u32(data, 4) as usize;
                    let last = read_u32(data, 8) as usize;
                    let mut ppos = 20usize;
                    let mut idx = first;
                    while idx <= last && ppos + 6 <= data.len() {
                        let eflags = read_u16(data, ppos);
                        let color = [data[ppos + 2], data[ppos + 3], data[ppos + 4], data[ppos + 5]];
                        ppos += 6;
                        if (eflags & 1) != 0 && ppos + 2 <= data.len() {
                            let slen = read_u16(data, ppos) as usize;
                            ppos += 2 + slen;
                        }
                        if idx >= doc.palette.colors.len() {
                            doc.palette.colors.resize(idx + 1, [0, 0, 0, 255]);
                            doc.palette.locked.resize(idx + 1, false);
                        }
                        doc.palette.colors[idx] = color;
                        idx += 1;
                    }
                }
                CHUNK_TAGS if data.len() >= 10 => {
                    let tcount = read_u16(data, 0) as usize;
                    let mut tpos = 10usize;
                    for _ in 0..tcount {
                        if tpos + 19 > data.len() {
                            break;
                        }
                        let from = read_u16(data, tpos) as usize;
                        let to = read_u16(data, tpos + 2) as usize;
                        let dir = match data[tpos + 4] {
                            1 => TagDirection::Reverse,
                            2 | 3 => TagDirection::PingPong,
                            _ => TagDirection::Forward,
                        };
                        let nlen = read_u16(data, tpos + 17) as usize;
                        let tname = if tpos + 19 + nlen <= data.len() {
                            String::from_utf8_lossy(&data[tpos + 19..tpos + 19 + nlen]).into_owned()
                        } else {
                            "Tag".into()
                        };
                        tpos += 19 + nlen;
                        doc.tags.push(AnimationTag {
                            name: tname,
                            from_frame: from,
                            to_frame: to,
                            direction: dir,
                        });
                    }
                }
                CHUNK_CEL if data.len() >= 16 => {
                    let li = read_u16(data, 0) as usize;
                    let ox = read_i16(data, 2) as i32;
                    let oy = read_i16(data, 4) as i32;
                    let cel_type = read_u16(data, 7);
                    while doc.layers.len() <= li {
                        let id = doc.alloc_layer_id();
                        doc.layers.push(Layer::new(id, format!("Layer {}", li + 1), frame_count));
                    }
                    match cel_type {
                        0 | 2 if data.len() >= 20 => {
                            let cw = read_u16(data, 16) as u32;
                            let ch = read_u16(data, 18) as u32;
                            let raw_bytes: Vec<u8> = if cel_type == 0 {
                                data[20..].to_vec()
                            } else {
                                let mut dec = ZlibDecoder::new(&data[20..]);
                                let mut out = Vec::new();
                                dec.read_to_end(&mut out)
                                    .map_err(|e| format!("zlib decode failed: {e}"))?;
                                out
                            };
                            let mut img = RgbaImage::new(width, height);
                            let px_bytes = (bpp / 8).max(1) as usize;
                            for cy in 0..ch {
                                for cx in 0..cw {
                                    let tx = ox + cx as i32;
                                    let ty = oy + cy as i32;
                                    if tx < 0 || ty < 0 || tx >= width as i32 || ty >= height as i32 {
                                        continue;
                                    }
                                    let off = (cy * cw + cx) as usize * px_bytes;
                                    if off + px_bytes > raw_bytes.len() {
                                        continue;
                                    }
                                    let px = match bpp {
                                        32 => [
                                            raw_bytes[off],
                                            raw_bytes[off + 1],
                                            raw_bytes[off + 2],
                                            raw_bytes[off + 3],
                                        ],
                                        16 => [
                                            raw_bytes[off],
                                            raw_bytes[off],
                                            raw_bytes[off],
                                            raw_bytes[off + 1],
                                        ],
                                        8 => {
                                            let idx = raw_bytes[off] as usize;
                                            doc.palette.colors.get(idx).copied().unwrap_or([0, 0, 0, 0])
                                        }
                                        _ => [0, 0, 0, 0],
                                    };
                                    img.put_pixel(tx as u32, ty as u32, Rgba(px));
                                }
                            }
                            if f < doc.layers[li].cels.len() {
                                doc.layers[li].cels[f] = Some(img.into());
                            }
                        }
                        1 if data.len() >= 18 => {
                            let linked_frame = read_u16(data, 16) as usize;
                            let linked = doc.layers[li]
                                .cels
                                .get(linked_frame)
                                .cloned()
                                .flatten();
                            if f < doc.layers[li].cels.len() {
                                doc.layers[li].cels[f] = linked;
                            }
                        }
                        _ => {}
                    }
                }
                _ => {}
            }
        }
        pos = frame_end;
    }

    if doc.layers.is_empty() {
        let id = doc.alloc_layer_id();
        doc.layers.push(Layer::new(id, "Layer 1", doc.frames.len().max(1)));
    }
    if doc.frames.is_empty() {
        doc.frames.push(FrameData::default());
    }
    if doc.palette.colors.is_empty() {
        doc.palette = Palette::default();
    }
    Ok(doc)
}
