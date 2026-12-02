use crate::levels::{REFERENCE_LEVELS, ReferenceLevel};
use bevy::asset::RenderAssetUsages;
use bevy::color::ColorToPacked;
use bevy::prelude::{Assets, Color, Handle, Image, Resource};
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};
use std::collections::HashMap;

const PLAYER_PIXELS: [&str; 20] = [
    "................",
    "......####......",
    ".....######.....",
    "....########....",
    "....##CCCC##....",
    "...#CCCCCCCC#...",
    "...#CHCCCCCH#...",
    "...#CCCCCCCC#...",
    "...##WW..WW##...",
    "...##WK..KW##...",
    "...#CCCCCCCC#...",
    "...#CCCCCCCC#...",
    "...#CCCCCCCC#...",
    "....########....",
    "....##CCCC##....",
    "...##C....C##...",
    "...##C....C##...",
    "...##......##...",
    "................",
    "................",
];

const KEY_PIXELS: [&str; 16] = [
    "....######......",
    "...#GGGGGG#.....",
    "..#GGGGGGGG#....",
    "..#GG....GG#....",
    "..#GG....GG#....",
    "..#GGGGGGGG#....",
    "...#GGGGGG#.....",
    "....######......",
    "......#G#.......",
    "......#G#.......",
    "......#GGG......",
    "......#G#.......",
    "......#GGG......",
    "......#G#.......",
    "......#G#.......",
    "................",
];

const HAZARD_PIXELS: [&str; 8] = [
    "......RRR.......",
    ".....RHRRR......",
    "....RRHRRRR.....",
    "...RRRRRRRRR....",
    "..RRRRRRRRRRR...",
    "RRRRRRRRRRRRRRRR",
    "RRRRRRRRRRRRRRRR",
    "DDDDDDDDDDDDDDDD",
];

const EXIT_PIXELS: [&str; 24] = [
    ".....######.....",
    "....##....##....",
    "...##......##...",
    "...##......##...",
    "..##..DDDD..##..",
    "..##..DDDD..##..",
    "..##..DDDD..##..",
    "..##..DDDD..##..",
    "..##..DDHD..##..",
    "..##..DDDD..##..",
    "..##..DDDD..##..",
    "..##..DDDD..##..",
    "..##..DDDD..##..",
    "..##..DDDD..##..",
    "..##..DDDD..##..",
    "..##..DDDD..##..",
    "..##..DDDD..##..",
    "..##..DDDD..##..",
    "..##..DDDD..##..",
    "..##..DDDD..##..",
    "..##..DDDD..##..",
    "..##..DDDD..##..",
    "################",
    "################",
];

const PLATFORM_PIXELS: [&str; 8] = [
    "HHHHHHHHHHHHHHHH",
    "HSSSSSSSSSSSSSSH",
    "SSDDSSSSDDSSSSDS",
    "SSSSSSSSSSSSSSSS",
    "DDSSSSSSDDSSSSSS",
    "SSSSSSSSSSSSSSSS",
    "DDDDDDDDDDDDDDDD",
    "DDDDDDDDDDDDDDDD",
];

#[derive(Resource, Default)]
pub(crate) struct GameSprites {
    pub players: Vec<Handle<Image>>,
    pub platform: Option<Handle<Image>>,
    pub key: Option<Handle<Image>>,
    pub hazard: Option<Handle<Image>>,
    pub exit: Option<Handle<Image>>,
    pub background: Option<Handle<Image>>,
    pub reference_levels: Vec<Handle<Image>>,
    pub reference_players: Vec<Handle<Image>>,
    pub reference_players_left: Vec<Handle<Image>>,
    pub reference_players_blink: Vec<Handle<Image>>,
    pub reference_players_blink_left: Vec<Handle<Image>>,
    pub reference_key: Option<Handle<Image>>,
    pub reference_crate: Option<Handle<Image>>,
    pub reference_buttons: HashMap<(u8, u8, bool), Handle<Image>>,
    pub reference_moving_platform_active: Option<Handle<Image>>,
    pub reference_moving_platform_inactive: Option<Handle<Image>>,
    pub reference_gate: Option<Handle<Image>>,
    pub reference_lever_on: Option<Handle<Image>>,
    pub reference_lever_off: Option<Handle<Image>>,
    pub reference_door_open: Option<Handle<Image>>,
    pub reference_door_locked: Option<Handle<Image>>,
}

pub(crate) fn build_game_sprites(images: &mut Assets<Image>) -> GameSprites {
    let palettes = [
        (Color::srgb(0.93, 0.29, 0.34), Color::srgb(1.0, 0.60, 0.55)),
        (Color::srgb(0.24, 0.67, 0.92), Color::srgb(0.62, 0.88, 1.0)),
        (Color::srgb(0.46, 0.78, 0.36), Color::srgb(0.76, 1.0, 0.56)),
        (Color::srgb(0.98, 0.71, 0.22), Color::srgb(1.0, 0.91, 0.49)),
    ];
    let players = palettes
        .into_iter()
        .map(|(body, highlight)| {
            images.add(pixel_image(&PLAYER_PIXELS, |pixel| match pixel {
                b'#' => Some(Color::srgb(0.055, 0.075, 0.12)),
                b'C' => Some(body),
                b'H' => Some(highlight),
                b'W' => Some(Color::srgb(0.96, 0.98, 1.0)),
                b'K' => Some(Color::srgb(0.055, 0.075, 0.12)),
                _ => None,
            }))
        })
        .collect();

    let key = images.add(pixel_image(&KEY_PIXELS, |pixel| match pixel {
        b'#' => Some(Color::srgb(0.43, 0.24, 0.07)),
        b'G' => Some(Color::srgb(1.0, 0.68, 0.12)),
        _ => None,
    }));
    let hazard = images.add(pixel_image(&HAZARD_PIXELS, |pixel| match pixel {
        b'R' => Some(Color::srgb(0.91, 0.20, 0.30)),
        b'H' => Some(Color::srgb(1.0, 0.75, 0.34)),
        b'D' => Some(Color::srgb(0.38, 0.12, 0.21)),
        _ => None,
    }));
    let exit = images.add(pixel_image(&EXIT_PIXELS, |pixel| match pixel {
        b'#' => Some(Color::srgb(0.075, 0.10, 0.15)),
        b'D' => Some(Color::srgb(0.92, 0.96, 1.0)),
        b'H' => Some(Color::srgb(1.0, 1.0, 1.0)),
        _ => None,
    }));
    let platform = images.add(pixel_image(&PLATFORM_PIXELS, |pixel| match pixel {
        b'H' => Some(Color::srgb(0.36, 0.91, 0.74)),
        b'S' => Some(Color::srgb(0.20, 0.34, 0.47)),
        b'D' => Some(Color::srgb(0.11, 0.20, 0.30)),
        _ => None,
    }));
    let background = images.add(background_image());
    let reference_levels = REFERENCE_LEVELS
        .iter()
        .map(|level| images.add(reference_level_image(level)))
        .collect();
    let reference_palettes = [
        Color::srgb_u8(255, 93, 93),
        Color::srgb_u8(79, 195, 247),
        Color::srgb_u8(156, 204, 101),
        Color::srgb_u8(255, 202, 40),
    ];
    let reference_players = reference_palettes
        .iter()
        .map(|&color| images.add(reference_player_image(color, 1, false)))
        .collect();
    let reference_players_left = reference_palettes
        .iter()
        .map(|&color| images.add(reference_player_image(color, -1, false)))
        .collect();
    let reference_players_blink = reference_palettes
        .iter()
        .map(|&color| images.add(reference_player_image(color, 1, true)))
        .collect();
    let reference_players_blink_left = reference_palettes
        .iter()
        .map(|&color| images.add(reference_player_image(color, -1, true)))
        .collect();
    let reference_key = images.add(reference_key_image());
    let reference_crate = images.add(reference_crate_image());
    let mut reference_buttons = HashMap::new();
    for level in REFERENCE_LEVELS {
        for button in level.buttons {
            for pressed in [false, true] {
                reference_buttons
                    .entry((button.tile_width, button.required_weight, pressed))
                    .or_insert_with(|| {
                        images.add(reference_button_image(
                            button.tile_width,
                            button.required_weight,
                            pressed,
                        ))
                    });
            }
        }
    }
    let reference_moving_platform_active = images.add(reference_moving_platform_image(true));
    let reference_moving_platform_inactive = images.add(reference_moving_platform_image(false));
    let reference_gate = images.add(reference_gate_image());
    let reference_lever_on = images.add(reference_lever_image(true));
    let reference_lever_off = images.add(reference_lever_image(false));
    let reference_door_open = images.add(reference_door_image(true));
    let reference_door_locked = images.add(reference_door_image(false));

    GameSprites {
        players,
        platform: Some(platform),
        key: Some(key),
        hazard: Some(hazard),
        exit: Some(exit),
        background: Some(background),
        reference_levels,
        reference_players,
        reference_players_left,
        reference_players_blink,
        reference_players_blink_left,
        reference_key: Some(reference_key),
        reference_crate: Some(reference_crate),
        reference_buttons,
        reference_moving_platform_active: Some(reference_moving_platform_active),
        reference_moving_platform_inactive: Some(reference_moving_platform_inactive),
        reference_gate: Some(reference_gate),
        reference_lever_on: Some(reference_lever_on),
        reference_lever_off: Some(reference_lever_off),
        reference_door_open: Some(reference_door_open),
        reference_door_locked: Some(reference_door_locked),
    }
}

fn pixel_image(rows: &[&str], color_for: impl Fn(u8) -> Option<Color>) -> Image {
    assert!(!rows.is_empty(), "pixel art must have at least one row");
    let width = rows[0].len();
    assert!(
        rows.iter().all(|row| row.len() == width),
        "pixel art rows must have equal width"
    );

    let mut pixels = vec![0; width * rows.len() * 4];
    for (y, row) in rows.iter().enumerate() {
        for (x, pixel) in row.bytes().enumerate() {
            if let Some(color) = color_for(pixel) {
                let start = (y * width + x) * 4;
                pixels[start..start + 4].copy_from_slice(&color.to_srgba().to_u8_array());
            }
        }
    }
    Image::new(
        Extent3d {
            width: width as u32,
            height: rows.len() as u32,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        pixels,
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::MAIN_WORLD | RenderAssetUsages::RENDER_WORLD,
    )
}

fn reference_level_image(level: &ReferenceLevel) -> Image {
    const TILE: usize = 16;
    let width = level.grid.first().map_or(0, |row| row.len()) * TILE;
    let height = level.grid.len() * TILE;
    let mut pixels = vec![0; width * height * 4];
    blend_rect(
        &mut pixels,
        width,
        height,
        0,
        0,
        width,
        height,
        Color::srgba(10.0 / 255.0, 13.0 / 255.0, 21.0 / 255.0, 0.55),
    );

    for (tile_y, row) in level.grid.iter().enumerate() {
        for (tile_x, tile) in row.bytes().enumerate() {
            let x = tile_x * TILE;
            let y = tile_y * TILE;
            match tile {
                b'#' => {
                    fill_rect(
                        &mut pixels,
                        width,
                        height,
                        x,
                        y,
                        TILE,
                        TILE,
                        Color::srgb_u8(40, 47, 67),
                    );
                    fill_rect(
                        &mut pixels,
                        width,
                        height,
                        x,
                        y + TILE - 2,
                        TILE,
                        2,
                        Color::srgb_u8(28, 33, 50),
                    );
                    let open_above =
                        tile_y == 0 || level.grid[tile_y - 1].as_bytes()[tile_x] != b'#';
                    if open_above {
                        fill_rect(
                            &mut pixels,
                            width,
                            height,
                            x,
                            y,
                            TILE,
                            3,
                            Color::srgb_u8(74, 86, 119),
                        );
                        blend_rect(
                            &mut pixels,
                            width,
                            height,
                            x,
                            y,
                            TILE,
                            1,
                            Color::srgba(1.0, 1.0, 1.0, 0.06),
                        );
                    }
                }
                b'-' => {
                    fill_rect(
                        &mut pixels,
                        width,
                        height,
                        x,
                        y,
                        TILE,
                        4,
                        Color::srgb_u8(77, 88, 120),
                    );
                    blend_rect(
                        &mut pixels,
                        width,
                        height,
                        x,
                        y,
                        TILE,
                        1,
                        Color::srgba(1.0, 1.0, 1.0, 0.12),
                    );
                    blend_rect(
                        &mut pixels,
                        width,
                        height,
                        x,
                        y + 4,
                        TILE,
                        1,
                        Color::srgba(0.0, 0.0, 0.0, 0.25),
                    );
                }
                b'^' => {
                    for spike in 0..3 {
                        let left = x as f32 + spike as f32 * TILE as f32 / 3.0;
                        let right = x as f32 + (spike + 1) as f32 * TILE as f32 / 3.0;
                        let middle = (left + right) / 2.0;
                        fill_triangle(
                            &mut pixels,
                            width,
                            height,
                            [
                                (left, (y + TILE) as f32),
                                (middle, (y + 3) as f32),
                                (right, (y + TILE) as f32),
                            ],
                            Color::srgb_u8(154, 163, 189),
                        );
                        fill_triangle(
                            &mut pixels,
                            width,
                            height,
                            [
                                (middle - 1.4, (y + 6) as f32),
                                (middle, (y + 3) as f32),
                                (middle + 1.4, (y + 6) as f32),
                            ],
                            Color::srgb_u8(226, 89, 107),
                        );
                    }
                }
                _ => {}
            }
        }
    }

    blend_rect(
        &mut pixels,
        width,
        height,
        0,
        0,
        width,
        1,
        Color::srgba(1.0, 1.0, 1.0, 0.07),
    );
    blend_rect(
        &mut pixels,
        width,
        height,
        0,
        height - 1,
        width,
        1,
        Color::srgba(1.0, 1.0, 1.0, 0.07),
    );
    blend_rect(
        &mut pixels,
        width,
        height,
        0,
        0,
        1,
        height,
        Color::srgba(1.0, 1.0, 1.0, 0.07),
    );
    blend_rect(
        &mut pixels,
        width,
        height,
        width - 1,
        0,
        1,
        height,
        Color::srgba(1.0, 1.0, 1.0, 0.07),
    );

    image_from_pixels(width, height, pixels)
}

#[allow(clippy::too_many_arguments)]
fn fill_rect(
    pixels: &mut [u8],
    image_width: usize,
    image_height: usize,
    x: usize,
    y: usize,
    width: usize,
    height: usize,
    color: Color,
) {
    let rgba = color.to_srgba().to_u8_array();
    for py in y.min(image_height)..y.saturating_add(height).min(image_height) {
        for px in x.min(image_width)..x.saturating_add(width).min(image_width) {
            let index = (py * image_width + px) * 4;
            pixels[index..index + 4].copy_from_slice(&rgba);
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn blend_rect(
    pixels: &mut [u8],
    image_width: usize,
    image_height: usize,
    x: usize,
    y: usize,
    width: usize,
    height: usize,
    color: Color,
) {
    for py in y.min(image_height)..y.saturating_add(height).min(image_height) {
        for px in x.min(image_width)..x.saturating_add(width).min(image_width) {
            let index = (py * image_width + px) * 4;
            blend_pixel(pixels, index, color);
        }
    }
}

fn fill_triangle(
    pixels: &mut [u8],
    image_width: usize,
    image_height: usize,
    points: [(f32, f32); 3],
    color: Color,
) {
    let min_x = points
        .iter()
        .map(|point| point.0.floor() as isize)
        .min()
        .unwrap_or(0)
        .max(0) as usize;
    let max_x = points
        .iter()
        .map(|point| point.0.ceil() as isize)
        .max()
        .unwrap_or(0)
        .max(0) as usize;
    let min_y = points
        .iter()
        .map(|point| point.1.floor() as isize)
        .min()
        .unwrap_or(0)
        .max(0) as usize;
    let max_y = points
        .iter()
        .map(|point| point.1.ceil() as isize)
        .max()
        .unwrap_or(0)
        .max(0) as usize;
    let cross = |a: (f32, f32), b: (f32, f32), p: (f32, f32)| {
        (p.0 - a.0) * (b.1 - a.1) - (p.1 - a.1) * (b.0 - a.0)
    };
    let rgba = color.to_srgba().to_u8_array();
    for y in min_y..max_y.min(image_height) {
        for x in min_x..max_x.min(image_width) {
            let point = (x as f32 + 0.5, y as f32 + 0.5);
            let a = cross(points[0], points[1], point);
            let b = cross(points[1], points[2], point);
            let c = cross(points[2], points[0], point);
            if (a >= 0.0 && b >= 0.0 && c >= 0.0) || (a <= 0.0 && b <= 0.0 && c <= 0.0) {
                let index = (y * image_width + x) * 4;
                pixels[index..index + 4].copy_from_slice(&rgba);
            }
        }
    }
}

fn image_from_pixels(width: usize, height: usize, pixels: Vec<u8>) -> Image {
    Image::new(
        Extent3d {
            width: width as u32,
            height: height as u32,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        pixels,
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::MAIN_WORLD | RenderAssetUsages::RENDER_WORLD,
    )
}

#[allow(clippy::too_many_arguments)]
fn fill_rounded_rect(
    pixels: &mut [u8],
    image_width: usize,
    image_height: usize,
    x: f32,
    y: f32,
    width: f32,
    height: f32,
    radius: f32,
    color: Color,
) {
    raster_rounded_rect(
        pixels,
        image_width,
        image_height,
        (x, y, width, height),
        radius,
        color,
        false,
    );
}

#[allow(clippy::too_many_arguments)]
fn blend_rounded_rect(
    pixels: &mut [u8],
    image_width: usize,
    image_height: usize,
    x: f32,
    y: f32,
    width: f32,
    height: f32,
    radius: f32,
    color: Color,
) {
    raster_rounded_rect(
        pixels,
        image_width,
        image_height,
        (x, y, width, height),
        radius,
        color,
        true,
    );
}

fn raster_rounded_rect(
    pixels: &mut [u8],
    image_width: usize,
    image_height: usize,
    rect: (f32, f32, f32, f32),
    radius: f32,
    color: Color,
    blend: bool,
) {
    let (x, y, width, height) = rect;
    let min_x = x.floor().max(0.0) as usize;
    let max_x = (x + width).ceil().max(0.0) as usize;
    let min_y = y.floor().max(0.0) as usize;
    let max_y = (y + height).ceil().max(0.0) as usize;
    let radius = radius.min(width / 2.0).min(height / 2.0);
    for py in min_y..max_y.min(image_height) {
        for px in min_x..max_x.min(image_width) {
            let sample_x = px as f32 + 0.5;
            let sample_y = py as f32 + 0.5;
            let nearest_x = sample_x.clamp(x + radius, x + width - radius);
            let nearest_y = sample_y.clamp(y + radius, y + height - radius);
            if (sample_x - nearest_x).powi(2) + (sample_y - nearest_y).powi(2) > radius.powi(2) {
                continue;
            }
            let index = (py * image_width + px) * 4;
            if blend {
                blend_pixel(pixels, index, color);
            } else {
                pixels[index..index + 4].copy_from_slice(&color.to_srgba().to_u8_array());
            }
        }
    }
}

fn fill_circle(
    pixels: &mut [u8],
    image_width: usize,
    image_height: usize,
    center_x: f32,
    center_y: f32,
    radius: f32,
    color: Color,
) {
    raster_circle(
        pixels,
        image_width,
        image_height,
        center_x,
        center_y,
        radius,
        color,
        false,
        0.0,
    );
}

#[allow(clippy::too_many_arguments)]
fn stroke_circle(
    pixels: &mut [u8],
    image_width: usize,
    image_height: usize,
    center_x: f32,
    center_y: f32,
    radius: f32,
    width: f32,
    color: Color,
) {
    raster_circle(
        pixels,
        image_width,
        image_height,
        center_x,
        center_y,
        radius,
        color,
        true,
        width,
    );
}

#[allow(clippy::too_many_arguments)]
fn raster_circle(
    pixels: &mut [u8],
    image_width: usize,
    image_height: usize,
    center_x: f32,
    center_y: f32,
    radius: f32,
    color: Color,
    stroke: bool,
    stroke_width: f32,
) {
    let min_x = (center_x - radius - 1.0).floor().max(0.0) as usize;
    let max_x = (center_x + radius + 1.0).ceil().max(0.0) as usize;
    let min_y = (center_y - radius - 1.0).floor().max(0.0) as usize;
    let max_y = (center_y + radius + 1.0).ceil().max(0.0) as usize;
    for y in min_y..max_y.min(image_height) {
        for x in min_x..max_x.min(image_width) {
            let distance =
                ((x as f32 + 0.5 - center_x).powi(2) + (y as f32 + 0.5 - center_y).powi(2)).sqrt();
            let inside = if stroke {
                (distance - radius).abs() <= stroke_width / 2.0
            } else {
                distance <= radius
            };
            if inside {
                let index = (y * image_width + x) * 4;
                if color.to_srgba().alpha < 1.0 {
                    blend_pixel(pixels, index, color);
                } else {
                    pixels[index..index + 4].copy_from_slice(&color.to_srgba().to_u8_array());
                }
            }
        }
    }
}

fn draw_line(
    pixels: &mut [u8],
    image_width: usize,
    image_height: usize,
    start: (f32, f32),
    end: (f32, f32),
    width: f32,
    color: Color,
) {
    let min_x = (start.0.min(end.0) - width).floor().max(0.0) as usize;
    let max_x = (start.0.max(end.0) + width).ceil().max(0.0) as usize;
    let min_y = (start.1.min(end.1) - width).floor().max(0.0) as usize;
    let max_y = (start.1.max(end.1) + width).ceil().max(0.0) as usize;
    let segment_x = end.0 - start.0;
    let segment_y = end.1 - start.1;
    let length_squared = segment_x * segment_x + segment_y * segment_y;
    for y in min_y..max_y.min(image_height) {
        for x in min_x..max_x.min(image_width) {
            let point_x = x as f32 + 0.5 - start.0;
            let point_y = y as f32 + 0.5 - start.1;
            let along =
                ((point_x * segment_x + point_y * segment_y) / length_squared).clamp(0.0, 1.0);
            let dx = start.0 + along * segment_x - (x as f32 + 0.5);
            let dy = start.1 + along * segment_y - (y as f32 + 0.5);
            if dx * dx + dy * dy <= (width / 2.0).powi(2) {
                let index = (y * image_width + x) * 4;
                pixels[index..index + 4].copy_from_slice(&color.to_srgba().to_u8_array());
            }
        }
    }
}

fn blend_pixel(pixels: &mut [u8], index: usize, color: Color) {
    let source = color.to_srgba().to_u8_array();
    let source_alpha = f32::from(source[3]) / 255.0;
    let destination_alpha = f32::from(pixels[index + 3]) / 255.0;
    let output_alpha = source_alpha + destination_alpha * (1.0 - source_alpha);
    if output_alpha <= f32::EPSILON {
        return;
    }
    for channel in 0..3 {
        let source_channel = f32::from(source[channel]);
        let destination_channel = f32::from(pixels[index + channel]);
        let output_channel = (source_channel * source_alpha
            + destination_channel * destination_alpha * (1.0 - source_alpha))
            / output_alpha;
        pixels[index + channel] = output_channel.round() as u8;
    }
    pixels[index + 3] = (output_alpha * 255.0).round() as u8;
}

fn reference_player_image(body: Color, facing: i8, blink: bool) -> Image {
    const WIDTH: usize = 12;
    const HEIGHT: usize = 14;
    let mut pixels = vec![0; WIDTH * HEIGHT * 4];
    fill_rounded_rect(
        &mut pixels,
        WIDTH,
        HEIGHT,
        0.0,
        0.0,
        WIDTH as f32,
        HEIGHT as f32,
        3.5,
        body,
    );
    blend_rounded_rect(
        &mut pixels,
        WIDTH,
        HEIGHT,
        1.0,
        1.0,
        WIDTH as f32 - 2.0,
        2.5,
        1.5,
        Color::srgba(1.0, 1.0, 1.0, 0.18),
    );
    let eye_center = WIDTH as f32 / 2.0 + f32::from(facing) * 1.6;
    if blink {
        for left in [eye_center - 3.4, eye_center + 1.2] {
            fill_rect(
                &mut pixels,
                WIDTH,
                HEIGHT,
                left.floor().max(0.0) as usize,
                4,
                3,
                1,
                Color::srgb_u8(16, 19, 28),
            );
        }
    } else {
        for eye_x in [eye_center - 2.2, eye_center + 2.2] {
            fill_circle(
                &mut pixels,
                WIDTH,
                HEIGHT,
                eye_x,
                4.76,
                1.35,
                Color::srgb_u8(16, 19, 28),
            );
            fill_circle(
                &mut pixels,
                WIDTH,
                HEIGHT,
                eye_x + f32::from(facing) * 0.4,
                4.36,
                0.5,
                Color::srgba(1.0, 1.0, 1.0, 0.9),
            );
        }
    }
    image_from_pixels(WIDTH, HEIGHT, pixels)
}

fn reference_key_image() -> Image {
    const WIDTH: usize = 16;
    const HEIGHT: usize = 16;
    let mut pixels = vec![0; WIDTH * HEIGHT * 4];
    let gold = Color::srgb_u8(255, 215, 94);
    fill_circle(
        &mut pixels,
        WIDTH,
        HEIGHT,
        8.0,
        8.0,
        8.0,
        Color::srgba(1.0, 215.0 / 255.0, 94.0 / 255.0, 0.2),
    );
    stroke_circle(&mut pixels, WIDTH, HEIGHT, 8.0, 6.0, 3.0, 1.8, gold);
    draw_line(
        &mut pixels,
        WIDTH,
        HEIGHT,
        (8.0, 9.0),
        (8.0, 14.0),
        1.8,
        gold,
    );
    draw_line(
        &mut pixels,
        WIDTH,
        HEIGHT,
        (8.0, 13.0),
        (11.0, 13.0),
        1.8,
        gold,
    );
    image_from_pixels(WIDTH, HEIGHT, pixels)
}

fn reference_crate_image() -> Image {
    const SIZE: usize = 16;
    let mut pixels = vec![0; SIZE * SIZE * 4];
    fill_rounded_rect(
        &mut pixels,
        SIZE,
        SIZE,
        0.0,
        0.0,
        SIZE as f32,
        SIZE as f32,
        2.0,
        Color::srgb_u8(154, 111, 69),
    );
    fill_rect(
        &mut pixels,
        SIZE,
        SIZE,
        1,
        1,
        SIZE - 2,
        2,
        Color::srgb_u8(185, 137, 90),
    );
    draw_line(
        &mut pixels,
        SIZE,
        SIZE,
        (2.0, 2.0),
        (14.0, 14.0),
        1.0,
        Color::srgb_u8(123, 87, 52),
    );
    draw_line(
        &mut pixels,
        SIZE,
        SIZE,
        (14.0, 2.0),
        (2.0, 14.0),
        1.0,
        Color::srgb_u8(123, 87, 52),
    );
    image_from_pixels(SIZE, SIZE, pixels)
}

fn reference_button_image(tile_width: u8, required_weight: u8, pressed: bool) -> Image {
    const TILE: usize = 16;
    const HEIGHT: usize = 10;
    let width = usize::from(tile_width) * TILE;
    let mut pixels = vec![0; width * HEIGHT * 4];
    let drop = if pressed { 3 } else { 0 };
    blend_rect(
        &mut pixels,
        width,
        HEIGHT,
        0,
        9,
        width,
        2,
        Color::srgba(0.0, 0.0, 0.0, 0.35),
    );
    fill_rounded_rect(
        &mut pixels,
        width,
        HEIGHT,
        1.0,
        (4 + drop) as f32,
        (width - 2) as f32,
        (6 - drop) as f32,
        2.0,
        if pressed {
            Color::srgb_u8(255, 178, 122)
        } else {
            Color::srgb_u8(199, 116, 63)
        },
    );
    let pip_width = 3;
    let gap = 2;
    let pips = usize::from(required_weight);
    let total = pips * pip_width + pips.saturating_sub(1) * gap;
    let mut x = width.saturating_sub(total) / 2;
    for _ in 0..pips {
        let color = if pressed {
            Color::srgb_u8(255, 243, 196)
        } else {
            Color::srgba(0.0, 0.0, 0.0, 0.4)
        };
        blend_rect(&mut pixels, width, HEIGHT, x, drop, pip_width, 2, color);
        x += pip_width + gap;
    }
    image_from_pixels(width, HEIGHT, pixels)
}

fn reference_moving_platform_image(active: bool) -> Image {
    const WIDTH: usize = 16;
    const HEIGHT: usize = 6;
    let mut pixels = vec![0; WIDTH * HEIGHT * 4];
    let body = if active {
        Color::srgb_u8(107, 123, 168)
    } else {
        Color::srgb_u8(58, 64, 84)
    };
    let highlight_alpha = if active { 0.22 } else { 0.06 };
    fill_rounded_rect(
        &mut pixels,
        WIDTH,
        HEIGHT,
        0.0,
        0.0,
        WIDTH as f32,
        HEIGHT as f32,
        2.0,
        body,
    );
    blend_rect(
        &mut pixels,
        WIDTH,
        HEIGHT,
        1,
        0,
        WIDTH - 2,
        1,
        Color::srgba(1.0, 1.0, 1.0, highlight_alpha),
    );
    image_from_pixels(WIDTH, HEIGHT, pixels)
}

fn reference_gate_image() -> Image {
    const WIDTH: usize = 16;
    const HEIGHT: usize = 48;
    let mut pixels = vec![0; WIDTH * HEIGHT * 4];
    fill_rounded_rect(
        &mut pixels,
        WIDTH,
        HEIGHT,
        1.0,
        0.0,
        14.0,
        HEIGHT as f32,
        2.0,
        Color::srgb_u8(79, 91, 128),
    );
    for y in (3..HEIGHT - 2).step_by(6) {
        blend_rect(
            &mut pixels,
            WIDTH,
            HEIGHT,
            3,
            y,
            WIDTH - 6,
            1,
            Color::srgba(1.0, 1.0, 1.0, 0.14),
        );
    }
    image_from_pixels(WIDTH, HEIGHT, pixels)
}

fn reference_lever_image(on: bool) -> Image {
    const SIZE: usize = 16;
    let mut pixels = vec![0; SIZE * SIZE * 4];
    let (tip_x, arm, bulb) = if on {
        (
            13.0,
            Color::srgb_u8(199, 179, 255),
            Color::srgb_u8(217, 198, 255),
        )
    } else {
        (
            3.0,
            Color::srgb_u8(139, 147, 171),
            Color::srgb_u8(154, 163, 189),
        )
    };
    if on {
        fill_circle(
            &mut pixels,
            SIZE,
            SIZE,
            tip_x,
            4.0,
            6.0,
            Color::srgba(199.0 / 255.0, 179.0 / 255.0, 1.0, 0.25),
        );
    }
    fill_rect(
        &mut pixels,
        SIZE,
        SIZE,
        4,
        13,
        8,
        3,
        Color::srgb_u8(58, 66, 88),
    );
    draw_line(&mut pixels, SIZE, SIZE, (8.0, 13.0), (tip_x, 4.0), 2.0, arm);
    fill_circle(&mut pixels, SIZE, SIZE, tip_x, 4.0, 2.6, bulb);
    image_from_pixels(SIZE, SIZE, pixels)
}

fn reference_door_image(open: bool) -> Image {
    const WIDTH: usize = 112;
    const HEIGHT: usize = 32;
    let mut pixels = vec![0; WIDTH * HEIGHT * 4];
    let (border, fill) = if open {
        (
            Color::srgb_u8(110, 231, 168),
            Color::srgba(110.0 / 255.0, 231.0 / 255.0, 168.0 / 255.0, 0.14),
        )
    } else {
        (
            Color::srgb_u8(89, 98, 126),
            Color::srgba(1.0, 1.0, 1.0, 0.05),
        )
    };
    fill_rounded_rect(
        &mut pixels,
        WIDTH,
        HEIGHT,
        0.0,
        0.0,
        WIDTH as f32,
        HEIGHT as f32,
        3.0,
        border,
    );
    fill_rounded_rect(
        &mut pixels,
        WIDTH,
        HEIGHT,
        1.5,
        1.5,
        WIDTH as f32 - 3.0,
        HEIGHT as f32 - 3.0,
        2.0,
        fill,
    );
    if open {
        fill_rounded_rect(
            &mut pixels,
            WIDTH,
            HEIGHT,
            2.0,
            2.0,
            WIDTH as f32 - 4.0,
            HEIGHT as f32 - 4.0,
            2.0,
            Color::srgba(110.0 / 255.0, 231.0 / 255.0, 168.0 / 255.0, 0.09),
        );
    } else {
        let center_x = WIDTH as f32 / 2.0;
        let center_y = HEIGHT as f32 / 2.0;
        stroke_circle(
            &mut pixels,
            WIDTH,
            HEIGHT,
            center_x,
            center_y - 2.0,
            3.0,
            1.4,
            Color::srgb_u8(139, 147, 171),
        );
        fill_rect(
            &mut pixels,
            WIDTH,
            HEIGHT,
            center_x as usize - 4,
            center_y as usize - 2,
            8,
            6,
            Color::srgb_u8(139, 147, 171),
        );
    }
    image_from_pixels(WIDTH, HEIGHT, pixels)
}

fn background_image() -> Image {
    const WIDTH: usize = 1400;
    const HEIGHT: usize = 1000;
    let top = [22.0, 27.0, 43.0];
    let bottom = [12.0, 15.0, 24.0];
    let mut pixels = vec![0; WIDTH * HEIGHT * 4];
    for y in 0..HEIGHT {
        let amount = y as f32 / (HEIGHT - 1) as f32;
        let color = Color::srgb_u8(
            (top[0] + (bottom[0] - top[0]) * amount) as u8,
            (top[1] + (bottom[1] - top[1]) * amount) as u8,
            (top[2] + (bottom[2] - top[2]) * amount) as u8,
        );
        for x in 0..WIDTH {
            let index = (y * WIDTH + x) * 4;
            pixels[index..index + 4].copy_from_slice(&color.to_srgba().to_u8_array());
        }
    }
    for (row, y) in (0..HEIGHT).step_by(46).enumerate() {
        let offset = if row % 2 == 0 { 0 } else { 23 };
        for x in (0..WIDTH).step_by(46) {
            let drift_y = (x as f32 / 160.0).sin() * 6.0;
            let dot_y = (y as f32 + drift_y).round().max(0.0) as usize;
            blend_rect(
                &mut pixels,
                WIDTH,
                HEIGHT,
                (x + offset).min(WIDTH - 2),
                dot_y.min(HEIGHT - 2),
                2,
                2,
                Color::srgba(1.0, 1.0, 1.0, 0.05),
            );
        }
    }
    image_from_pixels(WIDTH, HEIGHT, pixels)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn original_pixel_art_maps_have_valid_dimensions() {
        for (rows, expected_height) in [
            (&PLAYER_PIXELS[..], 20),
            (&KEY_PIXELS[..], 16),
            (&HAZARD_PIXELS[..], 8),
            (&EXIT_PIXELS[..], 24),
            (&PLATFORM_PIXELS[..], 8),
        ] {
            assert_eq!(rows.len(), expected_height);
            let width = rows[0].len();
            assert!(width > 0);
            assert!(rows.iter().all(|row| row.len() == width));
        }
    }

    #[test]
    fn pixel_image_preserves_transparency_and_palette_colors() {
        let image = pixel_image(&PLAYER_PIXELS, |pixel| match pixel {
            b'#' => Some(Color::BLACK),
            b'C' => Some(Color::srgb(0.8, 0.2, 0.2)),
            _ => None,
        });
        let pixels = image.data.as_ref().expect("generated image data");
        assert_eq!(pixels.len(), 16 * 20 * 4);
        let (pixels, remainder) = pixels.as_chunks::<4>();
        assert!(remainder.is_empty());
        assert!(pixels.iter().any(|pixel| pixel[3] == 0));
        assert!(pixels.iter().any(|pixel| pixel[3] == 255));
    }

    #[test]
    fn reference_terrain_raster_preserves_source_tile_palette_and_dimensions() {
        let image = reference_level_image(&REFERENCE_LEVELS[0]);
        assert_eq!(image.size().to_array(), [768, 256]);
        let pixels = image.data.as_ref().expect("generated terrain texture");
        let offset = ((9 * 16 + 8) * 768 + 20 * 16 + 8) * 4;
        assert_eq!(&pixels[offset..offset + 4], &[40, 47, 67, 255]);
        let empty_offset = (24 * 768 + 24) * 4;
        assert_eq!(&pixels[empty_offset..empty_offset + 4], &[10, 13, 21, 140]);
    }

    #[test]
    fn alpha_blending_preserves_transparency_and_composites_over_existing_pixels() {
        let mut pixels = [0_u8; 4];
        blend_pixel(&mut pixels, 0, Color::srgba(1.0, 0.0, 0.0, 0.5));
        assert_eq!(pixels[3], 128);
        assert_eq!(&pixels[..3], &[255, 0, 0]);
        blend_pixel(&mut pixels, 0, Color::srgba(0.0, 0.0, 1.0, 0.5));
        assert!(pixels[3] > 190);
        assert!(pixels[0] > 70 && pixels[0] < 100);
        assert!(pixels[2] > 150);
    }

    #[test]
    fn reference_player_faces_and_blink_states_have_distinct_source_rasters() {
        let right = reference_player_image(Color::srgb_u8(255, 93, 93), 1, false);
        let left = reference_player_image(Color::srgb_u8(255, 93, 93), -1, false);
        let blink = reference_player_image(Color::srgb_u8(255, 93, 93), 1, true);
        assert_ne!(right.data.as_ref(), left.data.as_ref());
        assert_ne!(right.data.as_ref(), blink.data.as_ref());
    }

    #[test]
    fn reference_mechanic_images_match_source_canvas_geometry() {
        assert_eq!(
            reference_button_image(1, 1, false).size().to_array(),
            [16, 10]
        );
        assert_eq!(
            reference_button_image(2, 2, true).size().to_array(),
            [32, 10]
        );
        assert_eq!(
            reference_moving_platform_image(true).size().to_array(),
            [16, 6]
        );
        assert_eq!(
            reference_moving_platform_image(false).size().to_array(),
            [16, 6]
        );
        assert_eq!(reference_gate_image().size().to_array(), [16, 48]);
        assert_eq!(reference_lever_image(true).size().to_array(), [16, 16]);
        assert_eq!(reference_lever_image(false).size().to_array(), [16, 16]);
        assert_eq!(reference_door_image(true).size().to_array(), [112, 32]);
        assert_eq!(reference_door_image(false).size().to_array(), [112, 32]);
    }

    #[test]
    fn game_sprite_set_builds_all_original_images() {
        let mut images = Assets::<Image>::default();
        let sprites = build_game_sprites(&mut images);
        assert_eq!(sprites.players.len(), 4);
        for player in &sprites.players {
            assert_eq!(images.get(player).unwrap().size().to_array(), [16, 20]);
        }
        assert_eq!(
            images
                .get(sprites.platform.as_ref().unwrap())
                .unwrap()
                .size()
                .to_array(),
            [16, 8]
        );
        assert_eq!(
            images
                .get(sprites.key.as_ref().unwrap())
                .unwrap()
                .size()
                .to_array(),
            [16, 16]
        );
        assert_eq!(
            images
                .get(sprites.hazard.as_ref().unwrap())
                .unwrap()
                .size()
                .to_array(),
            [16, 8]
        );
        assert_eq!(
            images
                .get(sprites.exit.as_ref().unwrap())
                .unwrap()
                .size()
                .to_array(),
            [16, 24]
        );
        assert_eq!(
            images
                .get(sprites.background.as_ref().unwrap())
                .unwrap()
                .size()
                .to_array(),
            [1400, 1000]
        );
        assert_eq!(
            images
                .get(sprites.reference_moving_platform_active.as_ref().unwrap())
                .unwrap()
                .size()
                .to_array(),
            [16, 6]
        );
        assert_eq!(
            images
                .get(sprites.reference_gate.as_ref().unwrap())
                .unwrap()
                .size()
                .to_array(),
            [16, 48]
        );
        assert_eq!(
            images
                .get(sprites.reference_door_locked.as_ref().unwrap())
                .unwrap()
                .size()
                .to_array(),
            [112, 32]
        );
        assert_eq!(sprites.reference_levels.len(), REFERENCE_LEVELS.len());
        assert_eq!(sprites.reference_players.len(), 4);
        assert_eq!(sprites.reference_players_left.len(), 4);
        assert_eq!(sprites.reference_players_blink.len(), 4);
        assert_eq!(sprites.reference_players_blink_left.len(), 4);
        assert_eq!(
            images
                .get(sprites.reference_buttons.get(&(2, 2, false)).unwrap())
                .unwrap()
                .size()
                .to_array(),
            [32, 10]
        );
        assert_eq!(
            images
                .get(&sprites.reference_players[0])
                .unwrap()
                .size()
                .to_array(),
            [12, 14]
        );
        assert_eq!(
            images
                .get(sprites.reference_key.as_ref().unwrap())
                .unwrap()
                .size()
                .to_array(),
            [16, 16]
        );
        assert_eq!(
            images
                .get(sprites.reference_crate.as_ref().unwrap())
                .unwrap()
                .size()
                .to_array(),
            [16, 16]
        );
        assert_eq!(
            images
                .get(&sprites.reference_levels[0])
                .unwrap()
                .size()
                .to_array(),
            [768, 256]
        );
    }
}
