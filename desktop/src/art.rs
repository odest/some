//! The placeholder picture, prepared once in every form the screens draw it in: plain, blurred,
//! and cut to Material shapes. GPUI clips only to rounded rectangles, so a picture in any other
//! shape has the shape in its own alpha.

use std::{
    collections::HashMap,
    sync::{Arc, LazyLock, Mutex, PoisonError},
};

use gpui_kit::{prelude::*, *};
use gpui_kit_material::prelude::*;
use image::{Frame, RgbaImage, imageops};

const PLACEHOLDER: &[u8] = include_bytes!("../assets/placeholder.webp");
const LOGO: &[u8] = include_bytes!("../assets/logo.png");
const LOGO_ON_LIGHT: &[u8] = include_bytes!("../assets/logo-light.png");

/// Curves become this many straight lines when a shape is cut out.
const CURVE_STEPS: usize = 12;
/// Rows sampled per pixel along a shape's edge.
const EDGE_SAMPLES: usize = 4;

/// A form of the placeholder. Each comes at about the size it is drawn, since a picture scaled
/// down a lot while drawing looks jagged.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub enum Art {
    /// The whole 16:9 picture.
    Wide,
    /// 16:9, for rows.
    WideSmall,
    Square,
    /// Blurred, behind a page's content.
    Backdrop,
    /// Cut to a shape, for rows and avatars.
    Shape(ShapeKind),
    /// Cut to a shape, for the top of a page.
    ShapeLarge(ShapeKind),
    Logo,
    LogoOnLight,
}

static SOURCE: LazyLock<RgbaImage> = LazyLock::new(|| decode(PLACEHOLDER));
/// The middle of the picture, large and small, for the shapes to be cut from.
static LARGE: LazyLock<RgbaImage> = LazyLock::new(|| square(&SOURCE, 480));
static SMALL: LazyLock<RgbaImage> = LazyLock::new(|| square(&LARGE, 160));
static CACHE: LazyLock<Mutex<HashMap<Art, Arc<RenderImage>>>> = LazyLock::new(Mutex::default);

/// Starts making every form in the background. A page that needed several new ones would keep the
/// window from drawing until they are done.
pub fn prepare() {
    let mut forms = vec![Art::Wide, Art::WideSmall, Art::Square, Art::Backdrop];
    forms.extend(PICTURE_SHAPES.map(Art::Shape));
    forms.extend(PICTURE_SHAPES.map(Art::ShapeLarge));
    for part in forms.chunks(forms.len().div_ceil(3)) {
        let part = part.to_vec();
        std::thread::spawn(move || {
            for art in part {
                image(art);
            }
        });
    }
}

fn image(art: Art) -> Arc<RenderImage> {
    let cache = || CACHE.lock().unwrap_or_else(PoisonError::into_inner);
    if let Some(image) = cache().get(&art) {
        return image.clone();
    }
    // Not while holding the lock, or the window would wait for the background's pictures.
    let image = Arc::new(render(art));
    cache().entry(art).or_insert(image).clone()
}

fn decode(bytes: &[u8]) -> RgbaImage {
    image::load_from_memory(bytes)
        .expect("a bundled picture decodes")
        .into_rgba8()
}

/// The shapes a cover or an avatar can take, as in the mobile app.
const PICTURE_SHAPES: [ShapeKind; 16] = [
    ShapeKind::Cookie9Sided,
    ShapeKind::Pentagon,
    ShapeKind::Clover4Leaf,
    ShapeKind::Arch,
    ShapeKind::Sunny,
    ShapeKind::Slanted,
    ShapeKind::Cookie6Sided,
    ShapeKind::Gem,
    ShapeKind::Circle,
    ShapeKind::Clover8Leaf,
    ShapeKind::Cookie4Sided,
    ShapeKind::Ghostish,
    ShapeKind::VerySunny,
    ShapeKind::Square,
    ShapeKind::Cookie12Sided,
    ShapeKind::Cookie7Sided,
];

/// The shape of picture `seed`, the same wherever it shows.
pub fn shape(seed: usize) -> ShapeKind {
    PICTURE_SHAPES[seed % PICTURE_SHAPES.len()]
}

/// `art` filling the element it is placed in or sized to, cropped rather than stretched.
pub fn picture(art: Art) -> Img {
    img(image(art)).object_fit(ObjectFit::Cover)
}

/// The app's logo, which has no background, in the colour that reads on the theme's.
pub fn logo() -> Img {
    let on_light = color(ColorRole::SURFACE).g > 0.5;
    picture(if on_light {
        Art::LogoOnLight
    } else {
        Art::Logo
    })
}

fn render(art: Art) -> RenderImage {
    let mut pixels = match art {
        Art::Logo => decode(LOGO),
        Art::LogoOnLight => decode(LOGO_ON_LIGHT),
        Art::Wide => SOURCE.clone(),
        Art::WideSmall => imageops::thumbnail(&*SOURCE, 320, 180),
        Art::Backdrop => imageops::blur(&imageops::thumbnail(&*SOURCE, 160, 90), 9.),
        Art::Square => square(&SOURCE, 512),
        Art::Shape(shape) => cut(SMALL.clone(), shape),
        Art::ShapeLarge(shape) => cut(LARGE.clone(), shape),
    };
    // GPUI takes BGRA.
    for pixel in pixels.pixels_mut() {
        pixel.0.swap(0, 2);
    }
    RenderImage::new(vec![Frame::new(pixels)])
}

/// The middle of the picture, `side` pixels wide.
fn square(source: &RgbaImage, side: u32) -> RgbaImage {
    let (width, height) = source.dimensions();
    let crop = imageops::crop_imm(source, (width - height) / 2, 0, height, height).to_image();
    imageops::resize(&crop, side, side, imageops::FilterType::Triangle)
}

/// Makes everything outside `shape` transparent.
fn cut(mut pixels: RgbaImage, shape: ShapeKind) -> RgbaImage {
    let side = pixels.width() as f32;
    let outline = outline(shape, side);
    let mut coverage = vec![0f32; pixels.width() as usize];
    for y in 0..pixels.height() {
        coverage.fill(0.);
        for sample in 0..EDGE_SAMPLES {
            let line = y as f32 + (sample as f32 + 0.5) / EDGE_SAMPLES as f32;
            let mut crossings: Vec<f32> = outline
                .iter()
                .filter(|(a, b)| (a.1 <= line) != (b.1 <= line))
                .map(|(a, b)| a.0 + (line - a.1) / (b.1 - a.1) * (b.0 - a.0))
                .collect();
            crossings.sort_by(f32::total_cmp);
            for span in crossings.as_chunks::<2>().0 {
                let columns =
                    span[0].max(0.) as usize..(span[1].max(0.).ceil() as usize).min(coverage.len());
                let first = columns.start;
                for (x, covered) in coverage[columns].iter_mut().enumerate() {
                    let x = first + x;
                    let left = span[0].max(x as f32);
                    let right = span[1].min(x as f32 + 1.);
                    *covered += (right - left).max(0.) / EDGE_SAMPLES as f32;
                }
            }
        }
        for (x, covered) in coverage.iter().enumerate() {
            pixels.get_pixel_mut(x as u32, y).0[3] = (covered.min(1.) * 255.) as u8;
        }
    }
    pixels
}

type Edge = ((f32, f32), (f32, f32));

/// The edges of `shape`, centred in a square of `side` pixels.
fn outline(shape: ShapeKind, side: f32) -> Vec<Edge> {
    let mut points = Vec::new();
    for cubic in shape.polygon().cubics() {
        let [x0, y0, x1, y1, x2, y2, x3, y3] = cubic.points;
        for step in 0..CURVE_STEPS {
            let t = step as f32 / CURVE_STEPS as f32;
            let u = 1. - t;
            let (a, b, c, d) = (u * u * u, 3. * u * u * t, 3. * u * t * t, t * t * t);
            points.push((
                a * x0 + b * x1 + c * x2 + d * x3,
                a * y0 + b * y1 + c * y2 + d * y3,
            ));
        }
    }
    let range = |values: &mut dyn Iterator<Item = f32>| {
        values.fold((f32::MAX, f32::MIN), |(low, high), value| {
            (low.min(value), high.max(value))
        })
    };
    let (left, right) = range(&mut points.iter().map(|point| point.0));
    let (top, bottom) = range(&mut points.iter().map(|point| point.1));
    let place = |(x, y): (f32, f32)| {
        (
            (x - (left + right) / 2. + 0.5) * side,
            (y - (top + bottom) / 2. + 0.5) * side,
        )
    };
    (0..points.len())
        .map(|index| {
            (
                place(points[index]),
                place(points[(index + 1) % points.len()]),
            )
        })
        .collect()
}
