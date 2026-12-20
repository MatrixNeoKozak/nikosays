//! `nikotext.png` - шрифт и `terminus.png` - лаяут

mod glyphs;

use glyphs::GLYPHS;

const FRAME: &[u8] = include_bytes!("nikotext.png");
const ATLAS: &[u8] = include_bytes!("terminus.png");

// Иконки Niko: имя из `[[sad]]` или `[[wtf2]]` → файл `facepics/niko_<имя>.png`.
// Пустое имя и неизвестное имя даёт `facepics/niko.png` (дефолт).
// Таблица генерируется build.rs по содержимому `src/facepics/`.
include!(concat!(env!("OUT_DIR"), "/facepics.rs"));

pub fn facepic(name: &str) -> &'static [u8] {
    if name.is_empty() {
        return DEFAULT_FACEPIC;
    }
    let key = format!("niko_{name}");
    FACEPICS
        .iter()
        .find(|(k, _)| *k == key)
        .map_or(DEFAULT_FACEPIC, |(_, bytes)| *bytes)
}

const ICON_X: i32 = 498;
const ICON_Y: i32 = 18;
const ICON_SIZE: i32 = 96;
const BACKGROUND: [u8; 3] = [21, 10, 26];

const TEXT_LEFT: i32 = 18;
const TEXT_RIGHT: i32 = 482;
const TEXT_TOP: i32 = 14;
const LINE_HEIGHT: i32 = 32;
const SPACE: i32 = 7;
const TRACKING: i32 = 2;

struct Image {
    width: i32,
    height: i32,
    color: png::ColorType,
    data: Vec<u8>,
}

/// Рисует `text` и иконку `icon` на рамке и возвращает готовый PNG.
pub fn render(text: &str, icon: &str) -> Vec<u8> {
    let Some(frame) = decode(FRAME) else {
        return FRAME.to_vec();
    };
    let Some(atlas) = decode(ATLAS) else {
        return FRAME.to_vec();
    };

    let mut pixels = to_rgb(&frame);
    draw_icon(&mut pixels, frame.width, frame.height, icon);
    draw_text(&mut pixels, frame.width, frame.height, &atlas, text);

    encode(frame.width, frame.height, &pixels).unwrap_or_else(|| FRAME.to_vec())
}

/// Закрашивает зелёный квадрат-заглушку иконкой Niko (растягивая 48×48 -> 96×96).
fn draw_icon(pixels: &mut [u8], width: i32, height: i32, icon: &str) {
    fill_icon(pixels, width, height);
    let Some(image) = decode(facepic(icon)) else {
        return;
    };
    let channels = match image.color {
        png::ColorType::Rgb => 3,
        png::ColorType::Rgba => 4,
        _ => return,
    };
    for row in 0..ICON_SIZE {
        let y = ICON_Y + row;
        if y < 0 || y >= height {
            continue;
        }
        let source_y = row * image.height / ICON_SIZE;
        for column in 0..ICON_SIZE {
            let x = ICON_X + column;
            if x < 0 || x >= width {
                continue;
            }
            let source_x = column * image.width / ICON_SIZE;
            let source = (source_y * image.width + source_x) as usize * channels;
            if channels == 4 && image.data[source + 3] <= 128 {
                continue;
            }
            let index = (y * width + x) as usize * 3;
            pixels[index..index + 3].copy_from_slice(&image.data[source..source + 3]);
        }
    }
}

fn fill_icon(pixels: &mut [u8], width: i32, height: i32) {
    for row in 0..ICON_SIZE {
        let y = ICON_Y + row;
        if y < 0 || y >= height {
            continue;
        }
        for column in 0..ICON_SIZE {
            let x = ICON_X + column;
            if x < 0 || x >= width {
                continue;
            }
            let index = (y * width + x) as usize * 3;
            pixels[index..index + 3].copy_from_slice(&BACKGROUND);
        }
    }
}

fn decode(bytes: &[u8]) -> Option<Image> {
    let mut decoder = png::Decoder::new(std::io::Cursor::new(bytes));
    decoder.set_transformations(png::Transformations::normalize_to_color8());
    let mut reader = decoder.read_info().ok()?;
    let mut data = vec![0; reader.output_buffer_size()?];
    let info = reader.next_frame(&mut data).ok()?;
    let channels = match info.color_type {
        png::ColorType::Grayscale => 1,
        png::ColorType::GrayscaleAlpha => 2,
        png::ColorType::Rgb => 3,
        png::ColorType::Rgba => 4,
        png::ColorType::Indexed => return None,
    };
    let size = info.width as usize * info.height as usize * channels;
    if data.len() < size {
        return None;
    }
    data.truncate(size);
    Some(Image {
        width: info.width as i32,
        height: info.height as i32,
        color: info.color_type,
        data,
    })
}

fn to_rgb(image: &Image) -> Vec<u8> {
    let count = image.width as usize * image.height as usize;
    let mut out = Vec::with_capacity(count * 3);
    match image.color {
        png::ColorType::Rgb => out.extend_from_slice(&image.data),
        png::ColorType::Rgba => {
            for pixel in image.data.chunks_exact(4) {
                out.extend_from_slice(&pixel[..3]);
            }
        }
        png::ColorType::Grayscale => {
            for &value in &image.data {
                out.extend_from_slice(&[value, value, value]);
            }
        }
        png::ColorType::GrayscaleAlpha => {
            for pixel in image.data.chunks_exact(2) {
                out.extend_from_slice(&[pixel[0], pixel[0], pixel[0]]);
            }
        }
        png::ColorType::Indexed => {}
    }
    out
}

/// Читает из атласа один пиксель и говорит, закрашен ли он.
fn atlas_solid(atlas: &Image, x: i32, y: i32) -> bool {
    let index = (y * atlas.width + x) as usize;
    match atlas.color {
        png::ColorType::Rgba => atlas.data.get(index * 4 + 3).is_some_and(|&a| a > 128),
        png::ColorType::GrayscaleAlpha => atlas.data.get(index * 2 + 1).is_some_and(|&a| a > 128),
        png::ColorType::Grayscale => atlas.data.get(index).is_some_and(|&a| a > 128),
        _ => false,
    }
}

fn glyph(ch: char) -> Option<&'static (char, u8, u8, u8, u8, u8, u8)> {
    let found = GLYPHS.iter().find(|g| g.0 == ch);
    if found.is_some() || ch == '?' {
        return found;
    }
    glyph('?')
}

fn advance(ch: char) -> i32 {
    if ch == ' ' {
        return SPACE;
    }
    glyph(ch).map_or(SPACE, |g| g.6 as i32 + TRACKING)
}

fn draw_glyph(
    pixels: &mut [u8],
    width: i32,
    height: i32,
    atlas: &Image,
    pen_x: i32,
    line_y: i32,
    g: &(char, u8, u8, u8, u8, u8, u8),
) {
    let (_, gx, gy, gw, gh, crop_y, _) = *g;
    if gw <= 1 && gh <= 1 {
        return;
    }
    let top = line_y + crop_y as i32;
    for row in 0..gh as i32 {
        let y = top + row;
        if y < 0 || y >= height {
            continue;
        }
        for col in 0..gw as i32 {
            let x = pen_x + col;
            if x < 0 || x >= width {
                continue;
            }
            if atlas_solid(atlas, gx as i32 + col, gy as i32 + row) {
                let index = (y * width + x) as usize * 3;
                pixels[index..index + 3].copy_from_slice(&[255, 255, 255]);
            }
        }
    }
}

/// Рисует текст с переносом по словам (слишком длинное слово переносится по буквам).
fn draw_text(pixels: &mut [u8], width: i32, height: i32, atlas: &Image, text: &str) {
    let mut x = TEXT_LEFT;
    let mut y = TEXT_TOP;

    for (paragraph, part) in text.split('\n').enumerate() {
        if paragraph > 0 {
            x = TEXT_LEFT;
            y += LINE_HEIGHT;
        }
        for word in part.split(' ') {
            if word.is_empty() {
                continue;
            }
            if x > TEXT_LEFT {
                let word_width: i32 = word.chars().map(advance).sum();
                if x + SPACE + word_width > TEXT_RIGHT {
                    x = TEXT_LEFT;
                    y += LINE_HEIGHT;
                } else {
                    x += SPACE;
                }
            }
            for ch in word.chars() {
                let Some(g) = glyph(ch) else {
                    continue;
                };
                let step = advance(ch);
                if x > TEXT_LEFT && x + step > TEXT_RIGHT {
                    x = TEXT_LEFT;
                    y += LINE_HEIGHT;
                }
                if y + LINE_HEIGHT > height {
                    return;
                }
                draw_glyph(pixels, width, height, atlas, x, y, g);
                x += step;
            }
        }
    }
}

fn encode(width: i32, height: i32, pixels: &[u8]) -> Option<Vec<u8>> {
    let mut out = Vec::new();
    {
        let mut encoder = png::Encoder::new(&mut out, width as u32, height as u32);
        encoder.set_color(png::ColorType::Rgb);
        encoder.set_depth(png::BitDepth::Eight);
        encoder.set_compression(png::Compression::Fast);
        let mut writer = encoder.write_header().ok()?;
        writer.write_image_data(pixels).ok()?;
    }
    Some(out)
}
