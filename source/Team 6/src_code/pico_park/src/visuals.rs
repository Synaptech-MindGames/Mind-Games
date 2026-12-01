use bevy::asset::RenderAssetUsages;
use bevy::color::ColorToPacked;
use bevy::prelude::{Assets, Color, Handle, Image, Resource};
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};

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

    GameSprites {
        players,
        platform: Some(platform),
        key: Some(key),
        hazard: Some(hazard),
        exit: Some(exit),
        background: Some(background),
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

fn background_image() -> Image {
    const WIDTH: usize = 160;
    const HEIGHT: usize = 96;
    const STARS: &[(usize, usize)] = &[
        (11, 10),
        (27, 21),
        (39, 8),
        (58, 15),
        (72, 6),
        (89, 24),
        (106, 11),
        (124, 18),
        (146, 7),
        (151, 31),
        (21, 35),
        (67, 31),
        (117, 39),
        (138, 34),
    ];

    let mut pixels = vec![0; WIDTH * HEIGHT * 4];
    for y in 0..HEIGHT {
        for x in 0..WIDTH {
            let sky_height = y as f32;
            let far_ridge = 59.0 + (x as f32 * 0.055).sin() * 7.0;
            let near_ridge = 73.0 + (x as f32 * 0.042 + 0.8).sin() * 6.0;
            let gradient = 1.0 - y as f32 / (HEIGHT - 1) as f32;
            let mut color = if sky_height > near_ridge {
                Color::srgb(0.055, 0.13, 0.20)
            } else if sky_height > far_ridge {
                Color::srgb(0.075, 0.19, 0.28)
            } else {
                Color::srgb(
                    0.035 + gradient * 0.045,
                    0.065 + gradient * 0.055,
                    0.12 + gradient * 0.075,
                )
            };
            if STARS.contains(&(x, y)) {
                color = Color::srgb(0.70, 0.92, 0.92);
            }
            let start = (y * WIDTH + x) * 4;
            pixels[start..start + 4].copy_from_slice(&color.to_srgba().to_u8_array());
        }
    }
    Image::new(
        Extent3d {
            width: WIDTH as u32,
            height: HEIGHT as u32,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        pixels,
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::MAIN_WORLD | RenderAssetUsages::RENDER_WORLD,
    )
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
            [160, 96]
        );
    }
}
