//! The pictures of videos, channels, and songs. They are fetched and prepared on threads of their own
//! once they are drawn, at the size they are drawn in: a picture scaled down a lot while drawing
//! looks jagged. GPUI clips only to rounded rectangles, so a picture in any other shape has the shape
//! in its own alpha.

use std::{
    borrow::Cow,
    collections::HashMap,
    fs,
    io::Cursor,
    path::Path,
    sync::{Arc, Condvar, LazyLock, Mutex, MutexGuard, PoisonError},
    time::{Duration, Instant},
};

use gpui_kit::{prelude::*, *};
use gpui_kit_material::prelude::*;
use image::{
    DynamicImage, Frame, ImageDecoder, ImageFormat, ImageReader, RgbaImage,
    codecs::jpeg::JpegEncoder, imageops, metadata::Orientation,
};
use some_core::{FileCache, Http, read_cover};

use crate::{
    app::SomeApp,
    local::{self, form},
    player::still,
    shell::{Shell, thumbnail},
};

/// Curves become this many straight lines when a shape is cut out.
const CURVE_STEPS: usize = 12;
/// Rows sampled per pixel along a shape's edge.
const EDGE_SAMPLES: usize = 4;
/// How many are fetched at the same time.
const WORKERS: usize = 6;
/// The most memory the prepared pictures take, in bytes. What isn't on screen goes first.
const MEMORY: usize = 128 * 1024 * 1024;
/// The most the fetched files take on the disk.
const DISK: u64 = 256 * 1024 * 1024;
/// How long after a failure a picture is tried again. One on this computer isn't.
const RETRY: Duration = Duration::from_secs(30);
/// Sizes are rounded up to this many pixels, so that a window being resized doesn't ask for a new
/// one at every step.
const STEP: u32 = 32;

/// What is done with a picture.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Form {
    Plain,
    /// The same over what shows until it is there, or if it never is
    Over,
    /// Cut to a shape, for covers in rows and for channels
    Shape(ShapeKind),
    /// Behind a page's content
    Blurred,
    /// All of it as it is, however it is drawn
    Whole,
}

/// A picture prepared for one size.
struct Made {
    image: Arc<RenderImage>,
    /// The size that was asked for. The picture is smaller where its source is.
    size: (u32, u32),
    used: Instant,
}

#[derive(Default)]
struct Entry {
    made: Vec<Made>,
    /// The sizes that are being prepared or wait for it
    asked: Vec<(u32, u32)>,
    failed: Option<Instant>,
}

type Key = (Arc<str>, Form);

#[derive(Default)]
struct Store {
    entries: HashMap<Key, Entry>,
    /// The ones asked for last are at the end, and go first: they are on screen.
    waiting: Vec<(Key, (u32, u32))>,
    workers: usize,
    bytes: usize,
    /// Tells the app that there is something new to draw.
    news: Option<async_channel::Sender<()>>,
}

static STORE: LazyLock<Mutex<Store>> = LazyLock::new(Mutex::default);
static WORK: Condvar = Condvar::new();
static FILES: LazyLock<FileCache> = LazyLock::new(|| {
    let folder = dirs::cache_dir().unwrap_or_else(std::env::temp_dir);
    FileCache::new(folder.join("Some").join("pictures"), DISK)
});
static HTTP: LazyLock<Http> = LazyLock::new(Http::default);

fn store() -> MutexGuard<'static, Store> {
    STORE.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Draws the app again whenever pictures are ready, for as long as it lives.
pub fn watch(cx: &mut Context<SomeApp>) {
    // Tests draw without pictures, and share the store: one would wake the window of another.
    if cfg!(test) {
        return;
    }
    let (sender, news) = async_channel::bounded(1);
    store().news = Some(sender);
    cx.spawn(async move |app, cx| {
        while news.recv().await.is_ok() {
            let old = store().take_old();
            let drawn = app.update(cx, |_, cx| {
                for image in old {
                    cx.drop_image(image, None);
                }
                cx.notify();
            });
            if drawn.is_err() {
                break;
            }
        }
    })
    .detach();
}

impl Store {
    /// The picture for `size`, or the nearest there is while the right one is prepared.
    fn get(&mut self, key: &Key, size: (u32, u32)) -> Option<Arc<RenderImage>> {
        let now = Instant::now();
        let entry = self.entries.entry(key.clone()).or_default();
        let fits = |made: &Made| {
            let (width, height) = made.size;
            let same_aspect = (width * size.1).abs_diff(height * size.0) * 25 < width * size.1;
            same_aspect && width >= size.0 && width < size.0 * 3 / 2 + STEP
        };
        if let Some(made) = entry.made.iter_mut().find(|made| fits(made)) {
            made.used = now;
            return Some(made.image.clone());
        }
        let wanted = (size.0.next_multiple_of(STEP), 0);
        let wanted = (
            wanted.0,
            (wanted.0 as f32 * size.1 as f32 / size.0 as f32).round() as u32,
        );
        let resting = entry
            .failed
            .is_some_and(|failed| now.duration_since(failed) < RETRY || is_local(&key.0));
        if !resting && !entry.asked.contains(&wanted) {
            entry.asked.push(wanted);
            self.waiting.push((key.clone(), wanted));
            self.hire();
        }
        let near = self
            .entries
            .get_mut(key)?
            .made
            .iter_mut()
            .min_by_key(|made| {
                let (width, height) = made.size;
                width.abs_diff(size.0) + height.abs_diff(size.1)
            })?;
        near.used = now;
        Some(near.image.clone())
    }

    fn hire(&mut self) {
        if cfg!(test) {
            return;
        }
        if self.workers < WORKERS {
            self.workers += 1;
            if self.workers == 1 {
                std::thread::spawn(|| FILES.trim());
            }
            std::thread::spawn(work);
        }
        WORK.notify_one();
    }

    /// Forgets the pictures that weren't drawn for longest, until the rest fits.
    fn take_old(&mut self) -> Vec<Arc<RenderImage>> {
        const SEEN: Duration = Duration::from_secs(2);
        let mut old = Vec::new();
        if self.bytes <= MEMORY {
            return old;
        }
        let now = Instant::now();
        let mut uses: Vec<Instant> = self
            .entries
            .values()
            .flat_map(|entry| entry.made.iter().map(|made| made.used))
            .collect();
        uses.sort();
        // Down to three quarters, so it isn't done again for each new one.
        let mut limit = uses.first().copied().unwrap_or(now);
        for quarter in 1..=4 {
            limit = uses[(uses.len() - 1) * quarter / 4].min(now - SEEN);
            let kept: usize = self
                .entries
                .values()
                .flat_map(|entry| &entry.made)
                .filter(|made| made.used > limit)
                .map(|made| bytes(&made.image))
                .sum();
            if kept <= MEMORY * 3 / 4 {
                break;
            }
        }
        for entry in self.entries.values_mut() {
            entry.made.retain(|made| {
                let keep = made.used > limit;
                if !keep {
                    self.bytes -= bytes(&made.image);
                    old.push(made.image.clone());
                }
                keep
            });
        }
        self.entries
            .retain(|_, entry| !entry.made.is_empty() || !entry.asked.is_empty());
        old
    }
}

fn bytes(image: &RenderImage) -> usize {
    let size = image.size(0);
    size.width.0 as usize * size.height.0 as usize * 4
}

/// Prepares pictures one after the other, for as long as the app runs.
fn work() {
    let _shell = Shell::enter();
    let mut store = store();
    loop {
        let Some((key, size)) = store.waiting.pop() else {
            store = WORK.wait(store).unwrap_or_else(PoisonError::into_inner);
            continue;
        };
        // Scrolled past quickly, more piles up than anyone will look at.
        if store.waiting.len() > 200 {
            for (key, size) in store.waiting.drain(..100).collect::<Vec<_>>() {
                if let Some(entry) = store.entries.get_mut(&key) {
                    entry.asked.retain(|asked| *asked != size);
                }
            }
        }
        drop(store);
        let made =
            source(&sized(&key.0, size), size).map(|source| Arc::new(render(source, key.1, size)));
        store = self::store();
        let size_in_bytes = made.as_ref().map_or(0, |image| bytes(image));
        store.bytes += size_in_bytes;
        let entry = store.entries.entry(key).or_default();
        entry.asked.retain(|asked| *asked != size);
        match made {
            Some(image) => {
                entry.failed = None;
                entry.made.push(Made {
                    image,
                    size,
                    used: Instant::now(),
                });
            }
            None => entry.failed = Some(Instant::now()),
        }
        if let Some(news) = &store.news {
            // One that waits already is as good.
            let _ = news.try_send(());
        }
    }
}

fn is_local(url: &str) -> bool {
    url.starts_with(local::PICTURE)
}

/// Where the picture at `url` is in a size that is enough for `width` and `height`. Google scales the
/// ones whose address ends with `=w120-h120` or `=s88`, which more can follow after a dash.
fn sized(url: &str, (width, height): (u32, u32)) -> Cow<'_, str> {
    if is_local(url) {
        return url.into();
    }
    /// Few sizes, so that a picture is seldom fetched twice.
    const SIDES: [u32; 4] = [120, 226, 544, 1080];
    let number = |option: Option<&str>, letter| -> Option<u32> {
        let number = option?.strip_prefix(letter)?.parse().ok()?;
        (number > 0).then_some(number)
    };
    let enough = |side: u32| {
        let known = SIDES.into_iter().find(|known| *known >= side);
        known.unwrap_or(SIDES[SIDES.len() - 1])
    };
    let Some((start, options)) = url.rsplit_once('=') else {
        return url.into();
    };
    let mut options = options.split('-');
    let first = options.next();
    let size = if number(first, 's').is_some() {
        format!("s{}", enough(width.max(height)))
    } else if let Some(across) = number(first, 'w')
        && let Some(down) = number(options.next(), 'h')
    {
        let across_for_height = (height * across).div_ceil(down);
        let side = enough(width.max(across_for_height));
        format!("w{side}-h{}", (side * down).div_ceil(across))
    } else {
        return url.into();
    };
    let rest = options.map(|option| format!("-{option}"));
    format!("{start}={size}{}", rest.collect::<String>()).into()
}

/// Where the cover at `url` is in the size a file is given.
pub fn largest(url: &str) -> Cow<'_, str> {
    sized(url, (544, 544))
}

/// The picture in or of the file at `path`, at least about `side` pixels large if it has that many.
fn local(path: &Path, side: u32) -> Option<RgbaImage> {
    /// Windows keeps those it made in these sizes.
    const SIDES: [u32; 3] = [256, 768, 1280];
    let enough = SIDES.into_iter().find(|enough| *enough >= side);
    let enough = enough.unwrap_or(SIDES[SIDES.len() - 1]);
    let by_windows = || {
        thumbnail(path, enough)
            .inspect_err(|error| log::info!("Windows has no picture for a file: {error}"))
            .ok()
    };
    match form(path)? {
        local::Form::Song => match read_cover(path) {
            Some(cover) => decode(&cover),
            None => by_windows(),
        },
        local::Form::Video => by_windows().or_else(|| {
            let still = still(path, enough)
                .inspect_err(|error| log::info!("a video has no picture: {error}"));
            decode(&still.ok()?)
        }),
        local::Form::Picture => decode(&fs::read(path).ok()?),
    }
}

/// Has the picture at `url` made anew when it is drawn next, as it isn't the same any more.
pub fn forget(url: &str, cx: &mut Context<SomeApp>) {
    let mut store = store();
    let gone = store.entries.extract_if(|(known, _), _| **known == *url);
    let gone: Vec<Made> = gone.flat_map(|(_, entry)| entry.made).collect();
    for made in gone {
        store.bytes -= bytes(&made.image);
        cx.drop_image(made.image, None);
    }
}

/// How large the cover of a song is drawn at most, in pixels.
const SHOWN_COVER: u32 = 640;

/// The cover in the file of a song, to be drawn as a square.
pub fn shown_cover(cover: &[u8]) -> Option<RenderImage> {
    let (pixels, _) = upright(cover)?;
    Some(square(&pixels.into_rgba8()))
}

/// `picture` as a file of a song can have it, and to be drawn. It stays as it is if players know its
/// kind and it is no larger than a cover has to be.
pub fn as_cover(picture: Vec<u8>) -> Option<(Vec<u8>, RenderImage)> {
    /// The most a cover adds to a file, in bytes
    const LARGEST: usize = 4 * 1024 * 1024;
    /// How large it is where it has to be written anew, in pixels
    const SIDE: u32 = 1500;
    let (mut pixels, was_turned) = upright(&picture)?;
    let format = image::guess_format(&picture);
    let is_known = matches!(format, Ok(ImageFormat::Jpeg | ImageFormat::Png));
    let is_kept = is_known && !was_turned && picture.len() <= LARGEST;
    if !is_kept && pixels.width().max(pixels.height()) > SIDE {
        pixels = pixels.resize(SIDE, SIDE, imageops::FilterType::Triangle);
    }
    let shown = square(&pixels.to_rgba8());
    let file = if is_kept {
        picture
    } else {
        encode(pixels, 90)?
    };
    Some((file, shown))
}

/// What the name of a file with this `picture` ends in.
pub fn ending(picture: &[u8]) -> &'static str {
    let format = image::guess_format(picture).ok();
    let endings = format.map_or(&[][..], |format| format.extensions_str());
    endings.first().copied().unwrap_or("jpg")
}

/// The picture in `bytes` the way up it was taken, and whether it had to be turned for that. Not
/// every player does so.
fn upright(bytes: &[u8]) -> Option<(DynamicImage, bool)> {
    let read = || {
        let reader = ImageReader::new(Cursor::new(bytes)).with_guessed_format()?;
        let mut decoder = reader.into_decoder()?;
        let turn = decoder.orientation()?;
        let mut picture = DynamicImage::from_decoder(decoder)?;
        picture.apply_orientation(turn);
        image::ImageResult::Ok((picture, turn != Orientation::NoTransforms))
    };
    read()
        .inspect_err(|error| log::warn!("couldn't read a picture: {error}"))
        .ok()
}

/// The middle of a cover, no larger than it is drawn.
fn square(pixels: &RgbaImage) -> RenderImage {
    let side = pixels.width().min(pixels.height()).clamp(1, SHOWN_COVER);
    to_image(fill(pixels, side, side))
}

/// `image` filling the element it is put in, in corners of `corner` dp.
pub fn drawn(image: Arc<RenderImage>, corner: f32) -> impl IntoElement {
    canvas(
        |_, _, _| {},
        move |bounds, _, window, _| {
            let radii = Corners::all(rem(corner).to_pixels(window.rem_size()));
            let radii = radii.clamp_radii_for_quad_size(bounds.size);
            let _ = window.paint_image(bounds, bounds, radii, image, 0, false);
        },
    )
    .size_full()
}

/// `picture` as a JPEG of `quality`, up to 100.
fn encode(picture: DynamicImage, quality: u8) -> Option<Vec<u8>> {
    let mut bytes = Vec::new();
    let encoder = JpegEncoder::new_with_quality(&mut bytes, quality);
    picture.into_rgb8().write_with_encoder(encoder).ok()?;
    Some(bytes)
}

/// The picture at `url` as a JPEG at least about `side` pixels large, if it has that many. It may have
/// to be fetched.
pub fn jpeg(url: &str, side: u32) -> Option<Vec<u8>> {
    let size = (side, side);
    encode(source(&sized(url, size), size)?.into(), 75)
}

/// The whole picture at `url`, or one that is enough for `size`.
fn source(url: &str, size: (u32, u32)) -> Option<RgbaImage> {
    if let Some(path) = url.strip_prefix(local::PICTURE) {
        return local(Path::new(path), size.0.max(size.1));
    }
    #[cfg(any(test, feature = "capture"))]
    if url == crate::sample::PICTURE {
        return Some(crate::sample::picture());
    }
    if let Some(bytes) = FILES.get(url) {
        return decode(&bytes);
    }
    let bytes = HTTP
        .bytes(url, &[])
        .inspect_err(|error| log::warn!("couldn't fetch the picture {url}: {error}"))
        .ok()?;
    let picture = decode(&bytes)?;
    FILES.put(url, &bytes);
    Some(picture)
}

pub fn decode(bytes: &[u8]) -> Option<RgbaImage> {
    image::load_from_memory(bytes)
        .inspect_err(|error| log::warn!("couldn't read a picture: {error}"))
        .ok()
        .map(DynamicImage::into_rgba8)
}

fn render(source: RgbaImage, form: Form, (width, height): (u32, u32)) -> RenderImage {
    let pixels = match form {
        Form::Plain | Form::Over => fill(&source, width, height),
        Form::Shape(shape) => cut(fill(&source, width, height), shape),
        // It is stretched back over the whole page, which a blur hides.
        Form::Blurred => imageops::blur(&fill(&source, 240, 240), 6.),
        Form::Whole => source,
    };
    to_image(pixels)
}

/// `pixels` as GPUI takes them.
pub fn to_image(mut pixels: RgbaImage) -> RenderImage {
    for pixel in pixels.pixels_mut() {
        // BGRA
        pixel.0.swap(0, 2);
    }
    RenderImage::new(vec![Frame::new(pixels)])
}

/// The middle of `source` in the proportions of `width` and `height`, scaled down to them. A smaller
/// source stays as it is: drawing scales it up as well as this would.
fn fill(source: &RgbaImage, width: u32, height: u32) -> RgbaImage {
    let (full_width, full_height) = source.dimensions();
    let (across, down) = (
        full_width as f32 / width as f32,
        full_height as f32 / height as f32,
    );
    let scale = across.min(down);
    let crop_width = ((width as f32 * scale).round() as u32).clamp(1, full_width);
    let crop_height = ((height as f32 * scale).round() as u32).clamp(1, full_height);
    let (left, top) = (
        (full_width - crop_width) / 2,
        (full_height - crop_height) / 2,
    );
    let crop = imageops::crop_imm(source, left, top, crop_width, crop_height).to_image();
    if scale <= 1. {
        return crop;
    }
    imageops::resize(
        &crop,
        width.max(1),
        height.max(1),
        imageops::FilterType::Triangle,
    )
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

/// The shapes a cover or a channel's picture can take, as in the mobile app.
const SHAPES: [ShapeKind; 16] = [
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

/// The shape of the picture of what has this ID, the same wherever it shows.
pub fn shape(id: &str) -> ShapeKind {
    let hash = id.bytes().fold(0x811c_9dc5_u32, |hash, byte| {
        (hash ^ u32::from(byte)).wrapping_mul(0x0100_0193)
    });
    SHAPES[(hash >> 8) as usize % SHAPES.len()]
}

/// The app's logo, which has no background, in the colour that reads on the theme's.
pub fn logo() -> Img {
    static LOGOS: LazyLock<[Arc<RenderImage>; 2]> = LazyLock::new(|| {
        let logo = |bytes| Arc::new(to_image(decode(bytes).expect("a bundled picture decodes")));
        [
            logo(include_bytes!("../assets/logo.png")),
            logo(include_bytes!("../assets/logo-light.png")),
        ]
    });
    let on_light = color(ColorRole::SURFACE).g > 0.5;
    img(LOGOS[usize::from(on_light)].clone())
}

/// The picture at `url` filling the element it is put in, cropped rather than stretched, in corners
/// of `corners` dp. A plain ground of the same form shows until it is there.
pub fn picture(url: Option<&str>, form: Form, corners: Corners<f32>) -> impl IntoElement + use<> {
    let key: Option<Key> = url.map(|url| (url.into(), form));
    let ground = color(ColorRole::SURFACE_CONTAINER_HIGHEST);
    canvas(
        move |bounds, window, _| {
            let scale = window.scale_factor();
            let size = (
                (f32::from(bounds.size.width) * scale).round() as u32,
                (f32::from(bounds.size.height) * scale).round() as u32,
            );
            let seen = bounds.intersect(&window.content_mask().bounds);
            let key = key.filter(|_| size.0 > 0 && size.1 > 0 && !seen.is_empty())?;
            store().get(&key, size)
        },
        move |bounds, image, window, _| {
            let radii = corners.map(|corner| rem(*corner).to_pixels(window.rem_size()));
            let radii = radii.clamp_radii_for_quad_size(bounds.size);
            match (image, form) {
                (Some(image), _) => {
                    if form == Form::Over {
                        // It can be see-through.
                        window.paint_quad(fill_quad(bounds, radii, ground));
                    }
                    let _ = window.paint_image(bounds, bounds, radii, image, 0, false);
                }
                (None, Form::Plain) => window.paint_quad(fill_quad(bounds, radii, ground)),
                (None, Form::Shape(shape)) => {
                    let mut path = PathBuilder::fill();
                    let at = |(x, y): (f32, f32)| bounds.origin + point(px(x), px(y));
                    for (index, (from, to)) in outline(shape, f32::from(bounds.size.width))
                        .into_iter()
                        .enumerate()
                    {
                        if index == 0 {
                            path.move_to(at(from));
                        }
                        path.line_to(at(to));
                    }
                    path.close();
                    if let Ok(path) = path.build() {
                        window.paint_path(path, ground);
                    }
                }
                (None, Form::Over | Form::Blurred | Form::Whole) => {}
            }
        },
    )
    .size_full()
}

fn fill_quad(bounds: Bounds<Pixels>, radii: Corners<Pixels>, ink: Rgba) -> PaintQuad {
    quad(
        bounds,
        radii,
        ink,
        px(0.),
        transparent_black(),
        BorderStyle::default(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use core::prelude::v1::test;

    fn pixels(width: u32, height: u32) -> RgbaImage {
        RgbaImage::from_fn(width, height, |x, _| image::Rgba([x as u8, 0, 0, 255]))
    }

    #[test]
    fn googles_pictures_are_asked_for_in_their_size() {
        let cover = "https://lh3.googleusercontent.com/abc=w120-h120-l90-rj";
        let base = "https://lh3.googleusercontent.com/abc=";
        assert_eq!(sized(cover, (64, 64)), cover);
        assert_eq!(sized(cover, (300, 300)), format!("{base}w544-h544-l90-rj"));
        assert_eq!(
            sized(cover, (2000, 2000)),
            format!("{base}w1080-h1080-l90-rj")
        );
        let banner = format!("{base}w540-h225-p");
        assert_eq!(sized(&banner, (200, 200)), format!("{base}w544-h227-p"));
        let avatar = "https://yt3.ggpht.com/abc=s68-c-k-c0x00ffffff-no-rj";
        assert_eq!(
            sized(avatar, (160, 160)),
            "https://yt3.ggpht.com/abc=s226-c-k-c0x00ffffff-no-rj"
        );
        let video = "https://i.ytimg.com/vi/abc/hq720.jpg?sqp=-oaymw&rs=AOn4";
        assert_eq!(sized(video, (800, 450)), video);
    }

    #[test]
    fn a_picture_is_cropped_in_the_middle_and_scaled_down() {
        let square = fill(&pixels(200, 100), 50, 50);
        assert_eq!(square.dimensions(), (50, 50));
        // From the 100 columns in the middle.
        assert!((50..54).contains(&square.get_pixel(0, 0).0[0]));
        assert!((146..150).contains(&square.get_pixel(49, 0).0[0]));
        // A smaller one is only cropped.
        assert_eq!(fill(&pixels(20, 10), 50, 50).dimensions(), (10, 10));
    }

    #[test]
    fn a_shape_is_opaque_inside_and_clear_at_its_corners() {
        let cut = cut(pixels(64, 64), ShapeKind::Circle);
        assert_eq!(cut.get_pixel(32, 32).0[3], 255);
        assert_eq!(cut.get_pixel(0, 0).0[3], 0);
    }

    #[test]
    fn the_right_size_is_taken_and_the_nearest_meanwhile() {
        let image = |side| Arc::new(to_image(pixels(side, side)));
        let (small, large) = (image(64), image(256));
        let key: Key = ("a".into(), Form::Plain);
        let mut store = Store::default();
        assert!(store.get(&key, (60, 60)).is_none());
        assert_eq!(store.waiting, [(key.clone(), (64, 64))]);
        let made = |image: &Arc<RenderImage>, side| Made {
            image: image.clone(),
            size: (side, side),
            used: Instant::now(),
        };
        store.entries.get_mut(&key).unwrap().made = vec![made(&small, 64), made(&large, 256)];
        store.waiting.clear();
        assert!(Arc::ptr_eq(&store.get(&key, (60, 60)).unwrap(), &small));
        assert!(Arc::ptr_eq(&store.get(&key, (250, 250)).unwrap(), &large));
        assert!(store.waiting.is_empty());
        // Too small to draw at this size, but better than nothing until the right one is there.
        assert!(Arc::ptr_eq(&store.get(&key, (300, 300)).unwrap(), &large));
        assert_eq!(store.waiting, [(key.clone(), (320, 320))]);
        // Asked for once.
        store.get(&key, (300, 300));
        assert_eq!(store.waiting.len(), 1);
    }

    #[test]
    fn what_is_on_screen_stays_when_memory_runs_out() {
        let image = Arc::new(to_image(pixels(64, 64)));
        let mut store = Store::default();
        for (name, age) in [("old", 60), ("seen", 0)] {
            let entry = store.entries.entry((name.into(), Form::Plain)).or_default();
            entry.made.push(Made {
                image: image.clone(),
                size: (64, 64),
                used: Instant::now() - Duration::from_secs(age),
            });
        }
        store.bytes = MEMORY + 1;
        assert_eq!(store.take_old().len(), 1);
        assert!(store.entries.keys().all(|(name, _)| &**name == "seen"));
    }

    #[test]
    fn a_cover_is_only_written_anew_where_it_has_to_be() {
        let encoded = |width, height, format| {
            let pixels = image::RgbImage::from_fn(width, height, |x, y| {
                image::Rgb([(x * y) as u8, x as u8, y as u8])
            });
            let mut bytes = Cursor::new(Vec::new());
            pixels.write_to(&mut bytes, format).unwrap();
            bytes.into_inner()
        };
        let size = |file: &[u8]| {
            let picture = image::load_from_memory(file).unwrap();
            (picture.width(), picture.height())
        };
        for format in [ImageFormat::Jpeg, ImageFormat::Png] {
            let picture = encoded(900, 700, format);
            let (file, shown) = as_cover(picture.clone()).unwrap();
            assert!(file == picture);
            assert_eq!(shown.size(0), gpui_kit::size(640.into(), 640.into()));
        }
        // Few players know this kind.
        let (file, _) = as_cover(encoded(90, 70, ImageFormat::WebP)).unwrap();
        assert_eq!(image::guess_format(&file).unwrap(), ImageFormat::Jpeg);
        assert_eq!(size(&file), (90, 70));
        let large = encoded(3000, 2000, ImageFormat::Png);
        assert!(large.len() > 4 * 1024 * 1024, "{}", large.len());
        assert_eq!(size(&as_cover(large).unwrap().0), (1500, 1000));
        // A camera held upright says so, instead of turning what it took.
        let mut turned = encoded(80, 60, ImageFormat::Jpeg);
        let exif = b"\xff\xe1\x00\x22Exif\0\0MM\0*\0\0\0\x08\0\x01\x01\x12\0\x03\0\0\0\x01\0\x06\0\0\0\0\0\0";
        turned.splice(2..2, exif.iter().copied());
        assert_eq!(size(&as_cover(turned).unwrap().0), (60, 80));
        assert!(as_cover(b"not a picture".to_vec()).is_none());
    }
}
