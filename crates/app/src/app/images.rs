//! Before and after pictures under the header of an image file's diff.
//!
//! The patch names both contents by id (`FileSummary::old_blob` and
//! `new_blob`), so the pictures follow whatever the scope diffs between
//! without this module knowing how the scope picked its sides.

mod spot;
mod zoom;

use std::cell::{Cell, RefCell};
use std::time::{Duration, Instant};

use super::*;
use gpui_kit::{
    Bounds, CursorStyle, Hitbox, HitboxBehavior, Image, ImageFormat, MouseButton, MouseDownEvent,
    MouseEvent, MouseMoveEvent, ObjectFit, PinchEvent, Point, RenderImage, SMOOTH_SVG_SCALE_FACTOR,
    ScrollEvent, StyledImage as _, SvgRenderer, canvas, img, relative,
};
use zoom::{CutKey, CutPlan, Region, Viewport};

/// Taller pictures scale down to this, so one screenshot cannot push the
/// rest of the review off screen.
const MAX_HEIGHT: f32 = 480.;

/// GPUI's sprite atlas holds no texture with a longer side.
const MAX_SIDE: i32 = 16384;

/// The divider is caught this far from its line, on either side.
const DIVIDER_REACH: f32 = 6.;

/// The divider's grip, wider than the line it sits on.
const GRIP: (f32, f32) = (22., 36.);

/// The wheel travel, in layout pixels, that zooms by one step.
const WHEEL_STEP: f32 = 20.;

/// The frames in view are painted in one draw. One whose last paint lies
/// this far before the latest has scrolled out of it.
const OUT_OF_VIEW: Duration = Duration::from_secs(1);

/// Larger files are not decoded: the bytes and their pixels would sit in
/// memory for one card.
const MAX_BYTES: usize = 64 * 1024 * 1024;

/// The map of the differences stays this long, fades included: long enough
/// to find the place, short enough to wait out.
const SPOT_SHOWN: Duration = Duration::from_millis(4500);

/// The share of that time the map takes to fade in, and again to fade out.
/// Faded, never blinked: a flashing field is hard on the eyes.
const SPOT_FADE: f32 = 0.15;

/// The most pixels a differences map holds; a larger picture gets a
/// coarser one.
const SPOT_PIXELS: usize = 4 << 20;

/// A smaller map's pixels are repeated as squares up to about this many
/// along its longer side: stretched over an enlarged sprite as it is, it
/// would be smoothed into a blur beside the sprite's hard squares.
const SPOT_SHARP: u32 = 1024;

/// A wheel or pinch zoom goes on with the frame it began on while its
/// events come closer together than this: zooming out shrinks the frame
/// away from under the pointer.
const ZOOM_HOLD: Duration = Duration::from_millis(300);

/// What a Git LFS pointer file starts with.
const LFS_POINTER: &[u8] = b"version https://git-lfs.github.com/spec/";

/// The decoded pictures, by path.
pub(super) type Pictures = HashMap<String, PictureSides>;

/// The pictures of the expanded image files. Lives on `ReviewApp`, not in
/// `PerReview`: a decoded picture owns a GPU texture that only an explicit
/// drop frees, so a wholesale swap would leak every one. Each entry names
/// the content ids it was read for; `sync_pictures` drops the ones the
/// files on screen no longer match.
pub(super) struct PictureStore {
    pub(super) shown: Arc<Pictures>,
    pub(super) views: PictureViews,
    /// What the read in flight is fetching, so a sync that wants the same
    /// lets it finish.
    reading: Vec<Wanted>,
    /// Replacing it drops the read in flight.
    _read: Task<()>,
    /// The spots on show, by path. Replacing one starts it over.
    spotting: HashMap<String, Task<()>>,
    /// Spots asked for so far: each gets its own fade.
    spots: u32,
}

impl Default for PictureStore {
    fn default() -> Self {
        Self {
            shown: Arc::default(),
            views: PictureViews::default(),
            reading: Vec::new(),
            _read: Task::ready(()),
            spotting: HashMap::new(),
            spots: 0,
        }
    }
}

/// Where a spot of the differences stands.
#[derive(Clone, Copy, Default, PartialEq)]
enum Spot {
    #[default]
    Off,
    /// On show; the number tells one spot from the next.
    Lit(u32),
    /// Asked for, and no pixel differs. Said, or the button would seem
    /// broken.
    Same,
}

#[derive(Clone, Copy)]
struct PictureView {
    /// Where the divider of the swipe frame sits, 0 (all new) to 1 (all old).
    split: f32,
    /// This file shows the swipe frame in the split layout too.
    swipe: bool,
    /// The zoom and position of the swipe frame's pictures.
    viewport: Viewport,
    spot: Spot,
}

impl Default for PictureView {
    fn default() -> Self {
        Self {
            split: 0.5,
            swipe: false,
            viewport: Viewport::default(),
            spot: Spot::Off,
        }
    }
}

/// A swipe frame as it was last painted.
#[derive(Clone)]
struct Painted {
    bounds: Bounds<Pixels>,
    at: Instant,
    /// Tells whether the pointer is over the frame with nothing in front.
    hitbox: Hitbox,
    /// The picture box's width, in layout pixels.
    width: f32,
    /// The width the pane offers the frame.
    pane: f32,
    /// The frame's width as a share of the width it opens at.
    share: f32,
}

impl Painted {
    /// The layout pixels one picture pixel takes at the fit size, which
    /// is the size of the frame as it opens, not as it was shrunk since.
    fn fit(&self) -> f32 {
        f32::from(self.bounds.size.width) / self.width / self.share
    }
}

/// By path: the cut asked for, and the task making it.
type CutsInFlight = HashMap<String, (CutKey, Task<()>)>;

/// What the held button drags in a swipe frame.
#[derive(Clone, Copy)]
enum Drag {
    Divider,
    /// The pictures, from where the pointer and they were at the press.
    Pictures {
        from: Point<Pixels>,
        start: Viewport,
    },
}

/// The divider, zoom, position and swipe choice of each picture file, by
/// path. Not tied to the content ids, so it survives a refresh of the scope.
#[derive(Clone, Default)]
pub(super) struct PictureViews {
    by_path: Arc<HashMap<String, PictureView>>,
    /// Where each swipe frame was last painted. Annotation callbacks get no
    /// layout of their own, and a drag arrives in window coordinates.
    frames: Rc<RefCell<HashMap<String, Painted>>>,
    /// The file whose frame the held button is dragging in, and what.
    /// Without it a text selection crossing a frame would move that frame's
    /// divider.
    dragging: Rc<RefCell<Option<(String, Drag)>>>,
    /// The cut each frame asked for and has not got yet, with the task
    /// making it. Paint decides what a frame needs, and must not ask for
    /// the same cut every frame; removing an entry drops its cut in flight.
    cutting: Rc<RefCell<CutsInFlight>>,
    /// The file the wheel or pinch last zoomed, and when.
    zooming: Rc<RefCell<Option<(String, Instant)>>>,
}

impl PictureViews {
    fn get(&self, path: &str) -> PictureView {
        self.by_path.get(path).copied().unwrap_or_default()
    }

    fn update(&mut self, path: &str, change: impl FnOnce(&mut PictureView)) {
        change(
            Arc::make_mut(&mut self.by_path)
                .entry(path.to_owned())
                .or_default(),
        );
    }

    fn drag(&self, path: &str) -> Option<Drag> {
        self.dragging
            .borrow()
            .as_ref()
            .filter(|(dragged, _)| dragged == path)
            .map(|(_, drag)| *drag)
    }

    fn painted(&self, path: &str) -> Option<Painted> {
        self.frames.borrow().get(path).cloned()
    }

    /// Zooms one file's frame around `around`, a window position, or
    /// around the frame's centre. Nothing before the frame's first paint.
    fn zoom(
        &self,
        path: &str,
        owner: &WeakEntity<ReviewApp>,
        factor: f32,
        around: Option<Point<Pixels>>,
        cx: &mut App,
    ) {
        let Some(painted) = self.painted(path) else {
            return;
        };
        let around = around
            .and_then(|position| fraction_at(position, painted.bounds))
            .unwrap_or((0.5, 0.5));
        let limits = Viewport::limits(painted.fit());
        let _ = owner.update(cx, |this, cx| {
            this.pictures.views.update(path, |view| {
                view.viewport = view.viewport.zoomed(factor, around, limits);
            });
            cx.notify();
        });
    }

    /// Zooms the frame under the pointer on the events for which `zoom`
    /// gives a factor and the window position to zoom around.
    fn zoom_on<E: MouseEvent>(
        &self,
        owner: &WeakEntity<ReviewApp>,
        window: &mut Window,
        zoom: impl Fn(&E, &Window, &App) -> Option<(f32, Point<Pixels>)> + 'static,
    ) {
        let (views, owner) = (self.clone(), owner.clone());
        window.on_mouse_event(move |event: &E, phase, window, cx| {
            if !phase.capture() {
                return;
            }
            let Some((factor, around)) = zoom(event, window, cx) else {
                return;
            };
            let now = Instant::now();
            let held = (views.zooming.borrow().as_ref())
                .filter(|(_, at)| now.duration_since(*at) < ZOOM_HOLD)
                .map(|(path, _)| path.clone());
            let under_pointer =
                |(_, painted): &(&String, &Painted)| painted.hitbox.should_handle_scroll(window);
            let Some(path) = held.or_else(|| {
                (views.frames.borrow().iter())
                    .find(under_pointer)
                    .map(|(path, _)| path.clone())
            }) else {
                return;
            };
            cx.stop_propagation();
            *views.zooming.borrow_mut() = Some((path.clone(), now));
            views.zoom(&path, &owner, factor, Some(around), cx);
        });
    }

    fn cut_in_flight(&self, path: &str) -> Option<CutKey> {
        self.cutting.borrow().get(path).map(|(key, _)| *key)
    }

    /// Passes on what paint found a file's pictures to need. Deferred: the
    /// owner is out of reach while the window paints.
    fn plan_cut(&self, path: &str, owner: &WeakEntity<ReviewApp>, plan: CutPlan, cx: &mut App) {
        let key = match plan {
            CutPlan::Keep => return,
            CutPlan::Make(key) => Some(key),
            CutPlan::Drop => None,
        };
        let (path, owner) = (path.to_owned(), owner.clone());
        // Noted before the deferred call runs: another paint may come first.
        let mut cutting = self.cutting.borrow_mut();
        match key {
            Some(key) => cutting.insert(path.clone(), (key, Task::ready(()))),
            None => cutting.remove(&path),
        };
        drop(cutting);
        cx.defer(move |cx| {
            let _ = owner.update(cx, |this, cx| this.cut_pictures(&path, key, cx));
        });
    }
}

#[derive(Clone)]
pub(super) struct PictureSides {
    /// The ids the sides were read for.
    old_blob: Option<Oid>,
    new_blob: Option<Oid>,
    old: PictureSide,
    new: PictureSide,
    /// The pixels in view of the swipe frame, enlarged to squares.
    cut: Option<Cut>,
    /// The map of where the pictures differ, held while a spot shows.
    spot: Option<Arc<RenderImage>>,
}

impl PictureSides {
    /// Both pictures, when both sides are drawn.
    fn both(&self) -> Option<(&Picture, &Picture)> {
        match (&self.old, &self.new) {
            (PictureSide::Shown(old), PictureSide::Shown(new)) => Some((old, new)),
            _ => None,
        }
    }

    /// Every texture the file holds, the cut's included.
    fn images(&self) -> impl Iterator<Item = Arc<RenderImage>> {
        [&self.old, &self.new]
            .into_iter()
            .filter_map(|side| match side {
                PictureSide::Shown(picture) => Some(picture.image.clone()),
                _ => None,
            })
            .chain(self.cut.iter().flat_map(Cut::images))
            .chain(self.spot.clone())
    }

    /// The map to lay over the pictures right now, under its fade.
    fn lit(&self, view: PictureView) -> Option<(Arc<RenderImage>, ElementId)> {
        let Spot::Lit(spot) = view.spot else {
            return None;
        };
        let id = SharedString::from(format!("spot-fade-{spot}"));
        Some((self.spot.clone()?, ElementId::from(id)))
    }
}

/// GPUI samples a texture linearly and `img` has no switch for it, so an
/// enlarged picture is smoothed. The cut is the region in view with every
/// pixel already a square of texels; drawn near its own size it stays
/// sharp. Rejected: a quad per visible pixel (too many near the size where
/// squares begin) and enlarging the whole picture (past the atlas's limit
/// for a large one).
#[derive(Clone)]
struct Cut {
    key: CutKey,
    /// `None` where a smaller picture has no pixels in the region.
    old: Option<Arc<RenderImage>>,
    new: Option<Arc<RenderImage>>,
}

impl Cut {
    fn images(&self) -> impl Iterator<Item = Arc<RenderImage>> {
        [&self.old, &self.new].into_iter().flatten().cloned()
    }
}

#[derive(Clone)]
enum PictureSide {
    /// The file does not exist on this side.
    Absent,
    /// Nothing to draw, and why. Said out loud: a silent gap would read
    /// as an added or removed file.
    Unreadable(&'static str),
    Shown(Picture),
}

#[derive(Clone)]
struct Picture {
    image: Arc<RenderImage>,
    /// In layout pixels.
    width: f32,
    height: f32,
    bytes: usize,
    /// Its pixels are the author's and stand still, so enlarged they may
    /// show as squares. Not an SVG, whose raster is GPUI's rendering, nor
    /// an animation, which a still cut would freeze.
    squares: bool,
}

impl Picture {
    fn pixels(&self) -> (u32, u32) {
        pixel_size(&self.image)
    }
}

/// One image file of the patch, as the background read needs it.
#[derive(Clone, PartialEq)]
struct Wanted {
    path: String,
    format: ImageFormat,
    old: Option<Oid>,
    new: Option<Oid>,
    /// The new side may be working-tree content no object holds.
    uncommitted: bool,
}

/// The formats GPUI decodes, by extension. Content sniffing was rejected:
/// it would read every binary blob of the patch just to find the images.
fn image_format(path: &str) -> Option<ImageFormat> {
    let (_, extension) = path.rsplit_once('.')?;
    Some(match extension.to_ascii_lowercase().as_str() {
        "png" => ImageFormat::Png,
        "jpg" | "jpeg" => ImageFormat::Jpeg,
        "webp" => ImageFormat::Webp,
        "gif" => ImageFormat::Gif,
        "svg" => ImageFormat::Svg,
        "bmp" => ImageFormat::Bmp,
        "tif" | "tiff" => ImageFormat::Tiff,
        "ico" => ImageFormat::Ico,
        "pbm" | "pgm" | "ppm" | "pnm" => ImageFormat::Pnm,
        _ => return None,
    })
}

impl ReviewApp {
    /// Brings the pictures in line with the files and their collapse
    /// state: drops what no longer matches, reads what an expanded image
    /// file lacks. Collapsed files are left unread - a branch full of
    /// screenshots would otherwise decode them all to show none.
    pub(super) fn sync_pictures(&mut self, cx: &mut Context<Self>) {
        let files: Vec<Wanted> = self
            .review
            .files
            .iter()
            // A ticked file with nothing new has no diff; the ids it still
            // carries are the whole branch's, not the scope's.
            .filter(|file| file.state != FileState::UnchangedSinceReview)
            .filter(|file| file.old_blob.is_some() || file.new_blob.is_some())
            .filter_map(|file| {
                Some(Wanted {
                    format: image_format(&file.path)?,
                    path: file.path.clone(),
                    old: file.old_blob.clone(),
                    new: file.new_blob.clone(),
                    uncommitted: self.review.uncommitted_paths.contains(&file.path),
                })
            })
            .collect();

        let current = |path: &str, sides: &PictureSides| {
            files.iter().any(|file| {
                file.path == path && file.old == sides.old_blob && file.new == sides.new_blob
            })
        };
        if self
            .pictures
            .shown
            .iter()
            .any(|(path, sides)| !current(path, sides))
        {
            let mut dropped = Vec::new();
            let mut cutting = self.pictures.views.cutting.borrow_mut();
            Arc::make_mut(&mut self.pictures.shown).retain(|path, sides| {
                let keep = current(path, sides);
                if !keep {
                    dropped.extend(sides.images());
                    cutting.remove(path);
                }
                keep
            });
            drop(cutting);
            release(dropped, cx);
            cx.notify();
        }

        // A collapsed file paints no frame that could give its cut back,
        // nor one that could turn down a cut still on its way.
        let diff = self.diff.read(cx);
        let views = &self.pictures.views;
        let put_away: Vec<String> = self
            .pictures
            .shown
            .iter()
            .filter(|(path, sides)| sides.cut.is_some() || views.cut_in_flight(path).is_some())
            .filter(|(path, _)| diff.is_file_collapsed(path))
            .map(|(path, _)| path.clone())
            .collect();
        let needed: Vec<Wanted> = files
            .into_iter()
            .filter(|file| {
                !diff.is_file_collapsed(&file.path) && !self.pictures.shown.contains_key(&file.path)
            })
            .collect();
        for path in put_away {
            self.set_cut(&path, None, cx);
        }
        if needed == self.pictures.reading {
            return;
        }
        self.pictures.reading = needed.clone();
        if needed.is_empty() {
            self.pictures._read = Task::ready(());
            return;
        }
        let backend = self.backend.clone();
        let renderer = cx.svg_renderer();
        self.pictures._read = cx.spawn(async move |this, cx| {
            let read = cx
                .background_spawn(async move { read_pictures(&*backend, &needed, &renderer) })
                .await;
            let _ = this.update(cx, |this, cx| {
                this.pictures.reading.clear();
                let shown = Arc::make_mut(&mut this.pictures.shown);
                let cutting = this.pictures.views.cutting.clone();
                let replaced: Vec<_> = read
                    .into_iter()
                    .filter_map(|(path, sides)| {
                        cutting.borrow_mut().remove(&path);
                        shown.insert(path, sides)
                    })
                    .flat_map(|sides| sides.images().collect::<Vec<_>>())
                    .collect();
                release(replaced, cx);
                // The files may have moved on while this read ran.
                this.sync_pictures(cx);
                cx.notify();
            });
        });
    }

    /// Gives one swipe frame the cut its paint asked for, or with `None`
    /// takes its cut away. The cut is made off the UI thread.
    fn cut_pictures(&mut self, path: &str, key: Option<CutKey>, cx: &mut Context<Self>) {
        let pictures = self.pictures.shown.get(path).and_then(PictureSides::both);
        let Some((key, (old, new))) = key.zip(pictures) else {
            self.set_cut(path, None, cx);
            return;
        };
        let (old, new) = (old.image.clone(), new.image.clone());
        let task = cx.spawn({
            let path = path.to_owned();
            async move |this, cx| {
                let cut = cx
                    .background_spawn(async move {
                        Cut {
                            key,
                            old: squares(&old, key),
                            new: squares(&new, key),
                        }
                    })
                    .await;
                let _ = this.update(cx, |this, cx| this.set_cut(&path, Some(cut), cx));
            }
        });
        let cutting = &self.pictures.views.cutting;
        cutting.borrow_mut().insert(path.to_owned(), (key, task));
    }

    /// Replaces a file's cut, frees the textures of the one it held and
    /// drops the cut in flight. A cut whose pictures went stale never gets
    /// here: whatever replaces a file's pictures forgets its cut in flight.
    fn set_cut(&mut self, path: &str, cut: Option<Cut>, cx: &mut Context<Self>) {
        self.pictures.views.cutting.borrow_mut().remove(path);
        let changes = |sides: &PictureSides| sides.cut.is_some() || cut.is_some();
        if !self.pictures.shown.get(path).is_some_and(changes) {
            return;
        }
        let Some(sides) = Arc::make_mut(&mut self.pictures.shown).get_mut(path) else {
            return;
        };
        let landed = cut.is_some();
        let replaced = std::mem::replace(&mut sides.cut, cut);
        release(replaced.iter().flat_map(Cut::images).collect(), cx);
        cx.notify();
        if landed {
            self.drop_unseen_cuts(cx);
        }
    }

    /// Shows the map of where a file's two pictures differ for a while,
    /// then takes it away again. The map is made off the UI thread.
    pub(super) fn spot_differences(&mut self, path: &str, cx: &mut Context<Self>) {
        let pictures = self.pictures.shown.get(path).and_then(PictureSides::both);
        let Some((old, new)) = pictures.map(|(old, new)| (old.image.clone(), new.image.clone()))
        else {
            return;
        };
        self.pictures.spots += 1;
        let spot = self.pictures.spots;
        let dark = cx.theme().is_dark();
        let task = cx.spawn({
            let path = path.to_owned();
            async move |this, cx| {
                let compared = (old.clone(), new.clone());
                let mask = cx
                    .background_spawn(async move { differences(&compared.0, &compared.1, dark) })
                    .await;
                let show = |spot: Spot, cx: &mut gpui_kit::AsyncApp| {
                    this.update(cx, |this, cx| {
                        this.pictures.views.update(&path, |view| view.spot = spot);
                        cx.notify();
                    })
                };
                let placed = this.update(cx, |this, cx| {
                    // The pictures may have been replaced while the mask
                    // was made; it is theirs no more.
                    let still = this
                        .pictures
                        .shown
                        .get(&path)
                        .and_then(PictureSides::both)
                        .is_some_and(|(now_old, now_new)| {
                            Arc::ptr_eq(&now_old.image, &old) && Arc::ptr_eq(&now_new.image, &new)
                        });
                    let mask = mask.filter(|_| still);
                    let found = mask.as_ref().map(|(_, found)| *found);
                    this.set_spot(&path, mask.map(|(mask, _)| mask), cx);
                    found
                });
                let shown = match placed {
                    Ok(Some(true)) => Spot::Lit(spot),
                    Ok(Some(false)) => Spot::Same,
                    _ => return,
                };
                if show(shown, cx).is_err() {
                    return;
                }
                cx.background_executor().timer(SPOT_SHOWN).await;
                let _ = show(Spot::Off, cx);
                let _ = this.update(cx, |this, cx| {
                    this.set_spot(&path, None, cx);
                    this.pictures.spotting.remove(&path);
                });
            }
        });
        self.pictures.spotting.insert(path.to_owned(), task);
    }

    /// Replaces a file's differences mask and frees the texture of the one
    /// it held.
    fn set_spot(&mut self, path: &str, mask: Option<Arc<RenderImage>>, cx: &mut Context<Self>) {
        let changes = |sides: &PictureSides| sides.spot.is_some() || mask.is_some();
        if !self.pictures.shown.get(path).is_some_and(changes) {
            return;
        }
        let Some(sides) = Arc::make_mut(&mut self.pictures.shown).get_mut(path) else {
            return;
        };
        let replaced = std::mem::replace(&mut sides.spot, mask);
        release(replaced.into_iter().collect(), cx);
        cx.notify();
    }

    /// Gives back the cuts of frames that scrolled out of view, so the
    /// cuts held stay near what one screen shows however many picture
    /// files the review scrolls past.
    fn drop_unseen_cuts(&mut self, cx: &mut Context<Self>) {
        let frames = self.pictures.views.frames.borrow();
        let Some(latest) = frames.values().map(|painted| painted.at).max() else {
            return;
        };
        let seen = |path: &String| {
            frames
                .get(path)
                .is_some_and(|painted| latest.duration_since(painted.at) <= OUT_OF_VIEW)
        };
        let unseen: Vec<String> = self
            .pictures
            .shown
            .iter()
            .filter(|(path, sides)| sides.cut.is_some() && !seen(path))
            .map(|(path, _)| path.clone())
            .collect();
        drop(frames);
        for path in unseen {
            self.set_cut(&path, None, cx);
        }
    }

    /// One file annotation per expanded picture file. A collapsed file
    /// gets none: the Diff draws file annotations under collapsed headers
    /// too, and a collapsed file is one the reviewer put away.
    pub(super) fn picture_annotations(&self, cx: &App) -> Vec<DiffAnnotation> {
        if self.pictures.shown.is_empty() {
            return Vec::new();
        }
        let diff = self.diff.read(cx);
        diff.files()
            .iter()
            .map(|file| file.path())
            .filter(|path| {
                self.pictures.shown.contains_key(path.as_str()) && !diff.is_file_collapsed(path)
            })
            .map(|path| {
                DiffAnnotation::file(SharedString::from(format!("picture-{path}")), path.clone())
            })
            .collect()
    }
}

/// The size of a decoded picture, in its own pixels.
fn pixel_size(image: &RenderImage) -> (u32, u32) {
    let size = image.size(0);
    (size.width.0 as u32, size.height.0 as u32)
}

/// One side of a cut: `None` where the picture has no pixels in the region.
fn squares(image: &RenderImage, key: CutKey) -> Option<Arc<RenderImage>> {
    let (texels, (width, height)) = zoom::enlarge(image.as_bytes(0)?, pixel_size(image), key)?;
    let texels = image::RgbaImage::from_raw(width, height, texels)?;
    Some(Arc::new(RenderImage::new(vec![image::Frame::new(texels)])))
}

/// The map of where two pictures differ, and whether they do at all.
/// `None` for pictures whose pixels cannot be read.
fn differences(
    old: &RenderImage,
    new: &RenderImage,
    dark: bool,
) -> Option<(Arc<RenderImage>, bool)> {
    let mask = spot::mask(
        old.as_bytes(0)?,
        pixel_size(old),
        new.as_bytes(0)?,
        pixel_size(new),
        SPOT_PIXELS,
        dark,
    )?;
    let whole = CutKey {
        region: Region {
            x: 0,
            y: 0,
            width: mask.size.0,
            height: mask.size.1,
        },
        block: (SPOT_SHARP / mask.size.0.max(mask.size.1)).max(1),
    };
    let (texels, size) = match whole.block {
        1 => (mask.texels, mask.size),
        _ => zoom::enlarge(&mask.texels, mask.size, whole)?,
    };
    let texels = image::RgbaImage::from_raw(size.0, size.1, texels)?;
    let mask_image = RenderImage::new(vec![image::Frame::new(texels)]);
    Some((Arc::new(mask_image), mask.found))
}

/// Frees the textures of pictures that left the store. Deferred: a window
/// in the middle of its own update is out of the app's reach until the
/// update ends.
fn release(images: Vec<Arc<RenderImage>>, cx: &mut App) {
    if images.is_empty() {
        return;
    }
    cx.defer(move |cx| {
        for image in images {
            cx.drop_image(image, None);
        }
    });
}

/// Never fails as a whole: a side that cannot be read says so on its own
/// card, and an entry per file keeps a sync from asking again.
fn read_pictures(
    backend: &dyn ReviewBackend,
    wanted: &[Wanted],
    renderer: &SvgRenderer,
) -> Pictures {
    let ids: Vec<Oid> = wanted
        .iter()
        .flat_map(|file| [&file.old, &file.new])
        .flatten()
        .cloned()
        .collect();
    let blobs = backend.blobs(&ids).unwrap_or_else(|error| {
        tracing::warn!(%error, "picture contents could not be read");
        HashMap::new()
    });
    // A new id no object holds is working-tree content - or a combined
    // tree's, gone with its scratch objects. Only the file's own hash
    // tells them apart; the dirty flag alone would show an uncommitted
    // edit above a diff that does not contain it.
    let dirty: Vec<String> = wanted
        .iter()
        .filter(|file| {
            file.uncommitted && file.new.as_ref().is_some_and(|id| !blobs.contains_key(id))
        })
        .map(|file| file.path.clone())
        .collect();
    let on_disk = backend.worktree_blob_ids(&dirty).unwrap_or_else(|error| {
        tracing::warn!(%error, "working-tree pictures could not be hashed");
        HashMap::new()
    });

    wanted
        .iter()
        .map(|file| {
            let side = |id: &Option<Oid>, new: bool| {
                let Some(id) = id else {
                    return PictureSide::Absent;
                };
                // Cloned, not taken: two paths can share one content.
                let bytes = match blobs.get(id) {
                    Some(bytes) => Some(bytes.clone()),
                    None if new && on_disk.get(&file.path) == Some(id) => {
                        backend.worktree_file(&file.path).ok().flatten()
                    }
                    None => None,
                };
                match bytes {
                    Some(bytes) => decode(file.format, bytes, renderer),
                    None => PictureSide::Unreadable("This image's content is not available"),
                }
            };
            let sides = PictureSides {
                old: side(&file.old, false),
                new: side(&file.new, true),
                old_blob: file.old.clone(),
                new_blob: file.new.clone(),
                cut: None,
                spot: None,
            };
            (file.path.clone(), sides)
        })
        .collect()
}

fn decode(format: ImageFormat, bytes: Vec<u8>, renderer: &SvgRenderer) -> PictureSide {
    const TOO_LARGE: &str = "This image is too large to show";
    if bytes.starts_with(LFS_POINTER) {
        return PictureSide::Unreadable("Stored in Git LFS: the picture is not in the repository");
    }
    let size = bytes.len();
    if size > MAX_BYTES {
        return PictureSide::Unreadable(TOO_LARGE);
    }
    let Ok(image) = Image::from_bytes(format, bytes).to_image_data(renderer.clone()) else {
        return PictureSide::Unreadable("This image cannot be decoded");
    };
    let pixels = image.size(0);
    if pixels.width.0 > MAX_SIDE || pixels.height.0 > MAX_SIDE {
        return PictureSide::Unreadable(TOO_LARGE);
    }
    if pixels.width.0 <= 0 || pixels.height.0 <= 0 {
        return PictureSide::Unreadable("This image is empty");
    }
    // GPUI rasterizes an SVG oversampled; its layout size is the smaller one.
    let scale = match format {
        ImageFormat::Svg => SMOOTH_SVG_SCALE_FACTOR,
        _ => 1.,
    };
    PictureSide::Shown(Picture {
        squares: format != ImageFormat::Svg && image.frame_count() == 1,
        image,
        width: pixels.width.0 as f32 / scale,
        height: pixels.height.0 as f32 / scale,
        bytes: size,
    })
}

/// The annotation card's content, following the diff's layout. Split: the
/// sides next to each other, before on the left and after on the right,
/// unless the file's header button chose the swipe frame. Unified: a file
/// with both pictures gets the swipe frame, one frame with a draggable
/// divider. A file with one side, or a side that cannot be drawn, keeps the
/// sides layout in both.
pub(super) fn render_pictures(
    path: &str,
    sides: &PictureSides,
    views: &PictureViews,
    owner: &WeakEntity<ReviewApp>,
    layout: DiffMode,
    window_size: gpui_kit::Size<Pixels>,
    cx: &App,
) -> AnyElement {
    if (layout == DiffMode::Unified || views.get(path).swipe)
        && let Some(swipe) = render_swipe(path, sides, views, owner, window_size, cx)
    {
        return swipe;
    }
    let lone = matches!(
        (&sides.old, &sides.new),
        (PictureSide::Absent, _) | (_, PictureSide::Absent)
    );
    let view = views.get(path);
    let pictures = render_sides(sides, lone, view, cx);
    let (cut, placed) = (sides.cut.is_some(), view.viewport != Viewport::default());
    if !cut && !placed {
        return pictures;
    }
    // The swipe frame left with its cut still held, or zoomed and moved:
    // both end with it, so the frame opens whole when it comes back. Paint
    // is the one place every way to the sides passes: the layout, the
    // header button, a narrow window.
    let (path, views, owner) = (path.to_owned(), views.clone(), owner.clone());
    div()
        .w_full()
        .child(pictures)
        .child(canvas(
            move |_, _, cx| {
                if cut {
                    views.plan_cut(&path, &owner, CutPlan::Drop, cx);
                }
                if placed {
                    cx.defer(move |cx| {
                        let _ = owner.update(cx, |this, cx| {
                            this.pictures
                                .views
                                .update(&path, |view| view.viewport = Viewport::default());
                            cx.notify();
                        });
                    });
                }
            },
            |_, _, _, _| {},
        ))
        .into_any_element()
}

fn render_sides(sides: &PictureSides, lone: bool, view: PictureView, cx: &App) -> AnyElement {
    let (before, after) = if lone {
        ("Removed", "Added")
    } else {
        ("Before", "After")
    };
    // The spot shows on the new picture alone: the old one stays as the
    // reference to compare with. The map covers the box that holds both
    // pictures, so on a smaller new picture it reaches past the frame.
    let spot = sides.both().map(|(old, new)| SideSpot {
        mask: sides.lit(view),
        reach: (
            old.width.max(new.width) / new.width,
            old.height.max(new.height) / new.height,
        ),
        same: view.spot == Spot::Same,
    });
    h_flex()
        .w_full()
        .items_start()
        .gap_3()
        .children(render_side(before, &sides.old, None, cx))
        .children(render_side(after, &sides.new, spot, cx))
        .into_any_element()
}

/// What a spot of the differences adds to the new side.
struct SideSpot {
    mask: Option<(Arc<RenderImage>, ElementId)>,
    /// The map's size in sizes of the picture it lies over.
    reach: (f32, f32),
    same: bool,
}

/// What a spot says when there is nothing to show.
const SAME: &str = "No pixel differs";

/// The file header's button that shows where the two pictures differ, for
/// the sides layout - the swipe frame has it in its own control. Icon-only,
/// so it carries a tooltip.
pub(super) fn spot_button(
    path: &str,
    pictures: &Pictures,
    views: &PictureViews,
    owner: &WeakEntity<ReviewApp>,
    layout: DiffMode,
) -> Option<Button> {
    let both = pictures
        .get(path)
        .is_some_and(|sides| sides.both().is_some());
    if layout == DiffMode::Unified || views.get(path).swipe || !both {
        return None;
    }
    let path = path.to_owned();
    let owner = owner.clone();
    Some(
        Button::new(SharedString::from(format!("spot-{path}")))
            .outline()
            .xsmall()
            .w(px(24.))
            .h(px(18.))
            .icon(ViewAction::Spot.icon())
            .tooltip(ViewAction::Spot.label())
            .on_click(move |_, _, cx| {
                let _ = owner.update(cx, |this, cx| this.spot_differences(&path, cx));
            }),
    )
}

/// The file header's button that swaps one file between the sides and the
/// swipe frame. `None` unless the split layout is on and both pictures are
/// drawn: the unified layout has no other picture layout to go back to, and
/// a file with one side has nothing to compare. Icon-only, so it carries a
/// tooltip.
pub(super) fn swipe_button(
    path: &str,
    pictures: &Pictures,
    views: &PictureViews,
    owner: &WeakEntity<ReviewApp>,
    layout: DiffMode,
) -> Option<Button> {
    let both = pictures
        .get(path)
        .is_some_and(|sides| sides.both().is_some());
    if layout == DiffMode::Unified || !both {
        return None;
    }
    let swiped = views.get(path).swipe;
    let path = path.to_owned();
    let owner = owner.clone();
    Some(
        Button::new(SharedString::from(format!("swipe-{path}")))
            .outline()
            .xsmall()
            .w(px(24.))
            .h(px(18.))
            .icon(Icon::new(Lucide::SquareSplitHorizontal))
            .selected(swiped)
            .tooltip(if swiped {
                "Show before and after side by side"
            } else {
                "Compare with a divider you drag"
            })
            .on_click(move |_, _, cx| {
                let _ = owner.update(cx, |this, cx| {
                    this.pictures
                        .views
                        .update(&path, |view| view.swipe = !view.swipe);
                    cx.notify();
                });
            }),
    )
}

/// What the handlers of one swipe frame share.
#[derive(Clone)]
struct SwipeFrame {
    path: String,
    owner: WeakEntity<ReviewApp>,
    views: PictureViews,
}

impl SwipeFrame {
    /// Where the frame was last painted; `None` before its first paint.
    fn bounds(&self) -> Option<Bounds<Pixels>> {
        self.views.painted(&self.path).map(|painted| painted.bounds)
    }

    /// The layout pixels one picture pixel takes at the fit size; `None`
    /// before the frame's first paint.
    fn fit(&self) -> Option<f32> {
        self.views.painted(&self.path).map(|painted| painted.fit())
    }

    fn change(&self, cx: &mut App, change: impl FnOnce(&mut PictureView)) {
        let _ = self.owner.update(cx, |this, cx| {
            this.pictures.views.update(&self.path, change);
            cx.notify();
        });
    }

    /// Zooms around the frame's centre.
    fn zoom(&self, factor: f32, cx: &mut App) {
        self.views.zoom(&self.path, &self.owner, factor, None, cx);
    }

    /// A press on the divider drags the divider; anywhere else it drags
    /// the pictures, when they are larger than the frame.
    fn press(&self, position: Point<Pixels>, view: PictureView, cx: &mut App) {
        let Some(bounds) = self.bounds() else {
            return;
        };
        let drag = if on_divider(position, bounds, view.split) {
            Drag::Divider
        } else if view.viewport.overflows() {
            Drag::Pictures {
                from: position,
                start: view.viewport,
            }
        } else {
            return;
        };
        *self.views.dragging.borrow_mut() = Some((self.path.clone(), drag));
        self.repaint(cx);
    }

    /// Follows the pointer with what the press took hold of. `false` when
    /// this frame is not being dragged in.
    fn drag_to(&self, position: Point<Pixels>, cx: &mut App) -> bool {
        let Some((drag, bounds)) = self.views.drag(&self.path).zip(self.bounds()) else {
            return false;
        };
        let Some(at) = fraction_at(position, bounds) else {
            return false;
        };
        match drag {
            Drag::Divider => self.change(cx, |view| view.split = at.0.clamp(0., 1.)),
            Drag::Pictures { from, start } => {
                let Some(from) = fraction_at(from, bounds) else {
                    return false;
                };
                self.change(cx, |view| {
                    view.viewport = start.moved((at.0 - from.0, at.1 - from.1));
                });
            }
        }
        true
    }

    /// Ends this frame's drag, if it has one.
    fn release(&self, cx: &mut App) {
        let released = self
            .views
            .dragging
            .borrow_mut()
            .take_if(|(path, _)| *path == self.path);
        if released.is_some() {
            self.repaint(cx);
        }
    }

    /// Carries a drag past the frame's edge, registered on the window while
    /// the frame paints: an element hears no move, and sets no pointer
    /// shape, once the pointer has left it.
    fn follow(&self, drag: Drag, window: &mut Window) {
        window.set_window_cursor_style(match drag {
            Drag::Divider => CursorStyle::ResizeColumn,
            Drag::Pictures { .. } => CursorStyle::ClosedHand,
        });
        let frame = self.clone();
        window.on_mouse_event(move |event: &MouseMoveEvent, phase, _, cx| {
            if !phase.bubble() {
                return;
            }
            if event.pressed_button != Some(MouseButton::Left) {
                // A release this window never saw leaves the drag behind.
                frame.release(cx);
            } else if frame.drag_to(event.position, cx) {
                cx.stop_propagation();
            }
        });
    }

    /// `release` as the listener of any event.
    fn releases<E>(&self) -> impl Fn(&E, &mut Window, &mut App) + 'static {
        let frame = self.clone();
        move |_, _, cx| frame.release(cx)
    }

    /// A drag is followed, and shown by the pointer, from the frame's
    /// paint, which a press or release alone does not bring about.
    fn repaint(&self, cx: &mut App) {
        let _ = self.owner.update(cx, |_, cx| cx.notify());
    }
}

/// What the hover control and the context menu of a swipe frame offer.
#[derive(Clone, Copy)]
enum ViewAction {
    ZoomIn,
    ZoomOut,
    ResetZoom,
    ResetMove,
    /// Show the map of where the two pictures differ.
    Spot,
}

impl ViewAction {
    const ALL: [Self; 5] = [
        Self::ZoomIn,
        Self::ZoomOut,
        Self::ResetZoom,
        Self::ResetMove,
        Self::Spot,
    ];

    fn label(self) -> &'static str {
        match self {
            Self::ZoomIn => "Zoom in",
            Self::ZoomOut => "Zoom out",
            Self::ResetZoom => "Reset zoom",
            Self::ResetMove => "Reset move",
            Self::Spot => "Spot the differences",
        }
    }

    fn icon(self) -> Icon {
        Icon::new(match self {
            Self::ZoomIn => Lucide::ZoomIn,
            Self::ZoomOut => Lucide::ZoomOut,
            Self::ResetZoom => Lucide::Maximize,
            Self::ResetMove => Lucide::LocateFixed,
            Self::Spot => Lucide::ScanSearch,
        })
    }

    /// Whether it would change the view. `limits` are the smallest and the
    /// largest zoom, not known before the frame's first paint.
    fn changes(self, view: Viewport, limits: Option<(f32, f32)>) -> bool {
        match self {
            Self::ZoomIn => limits.is_none_or(|(_, max)| view.zoom() < max),
            Self::ZoomOut => limits.is_none_or(|(min, _)| view.zoom() > min),
            Self::ResetZoom => !view.is_fit(),
            Self::ResetMove => !view.is_centered(),
            Self::Spot => true,
        }
    }

    fn apply(self, frame: &SwipeFrame, cx: &mut App) {
        match self {
            Self::ZoomIn => frame.zoom(zoom::STEP, cx),
            Self::ZoomOut => frame.zoom(1. / zoom::STEP, cx),
            Self::ResetZoom => frame.change(cx, |view| view.viewport = view.viewport.fit()),
            Self::ResetMove => frame.change(cx, |view| view.viewport = view.viewport.centered()),
            Self::Spot => {
                let _ = frame
                    .owner
                    .update(cx, |this, cx| this.spot_differences(&frame.path, cx));
            }
        }
    }
}

/// The wheel and the pinch that zoom the swipe frame under the pointer. An
/// element to paint before the Diff, so its listeners run ahead of the
/// Diff's scroll container. That one claims every wheel event in the
/// capture phase, whatever the modifiers, and a claim left untaken by a
/// listener further in can stay behind and switch its scrolling off.
/// A plain wheel is left to it, and so is a wheel that ends without travel:
/// the container must hear a gesture end. The pinch rides along because an
/// element's pinch listener needs hover, which a key press undoes until
/// the pointer moves again.
pub(super) fn zoom_listener(
    views: &PictureViews,
    owner: &WeakEntity<ReviewApp>,
) -> impl IntoElement {
    let (views, owner) = (views.clone(), owner.clone());
    canvas(
        |_, _, _| {},
        move |_, _, window, _| {
            views.zoom_on(&owner, window, |event: &ScrollEvent, window, cx| {
                let travel = f32::from(event.delta.pixel_delta(window.line_height()).y);
                (event.modifiers.secondary(cx) && travel != 0.)
                    .then(|| (zoom::STEP.powf(travel / WHEEL_STEP), event.position))
            });
            views.zoom_on(&owner, window, |event: &PinchEvent, _, _| {
                Some((1. + event.delta, event.position))
            });
        },
    )
    .absolute()
    .size_0()
}

/// Old on the left of the divider, new on the right, both at one scale.
/// The frame opens on the whole picture, as large as the pane's width and
/// `zoom::frame_width` allow. Pictures of different sizes share
/// the box that holds the larger of each dimension, anchored top left.
/// Zoomed, that box outgrows the frame and a drag moves it; the divider
/// belongs to the frame and stays put. `None` unless both sides are drawn.
fn render_swipe(
    path: &str,
    sides: &PictureSides,
    views: &PictureViews,
    owner: &WeakEntity<ReviewApp>,
    window_size: gpui_kit::Size<Pixels>,
    cx: &App,
) -> Option<AnyElement> {
    let (old, new) = sides.both()?;
    let theme = cx.theme();
    let muted = theme.muted_foreground;
    let view = views.get(path);
    let (split, viewport) = (view.split, view.viewport);
    let (width, height) = (old.width.max(new.width), old.height.max(new.height));
    let ratio = width / height;
    let max_height = f32::from(window_size.height) * zoom::FRAME_HEIGHT;
    // Before the first paint the window stands in for the pane: wider, so
    // at worst a picture near the bound opens cropped for one frame.
    let pane = views
        .painted(path)
        .map_or(f32::from(window_size.width), |painted| painted.pane);
    let frame_width = zoom::frame_width(max_height, ratio, pane, width);
    let measured = Rc::new(Cell::new(pane));
    let frame = SwipeFrame {
        path: path.to_owned(),
        owner: owner.clone(),
        views: views.clone(),
    };
    let drag = views.drag(path);
    let limits = frame.fit().map(Viewport::limits);
    // Zoomed out, the frame itself shrinks, from the width it really has.
    let shown_width = frame_width.min(pane) * viewport.frame();

    let squares = old.squares && new.squares;
    let (old_pixels, new_pixels) = (old.pixels(), new.pixels());
    let pixels = (
        old_pixels.0.max(new_pixels.0),
        old_pixels.1.max(new_pixels.1),
    );
    // A cut that misses part of the view would leave a hole there.
    let cut = sides
        .cut
        .as_ref()
        .filter(|cut| cut.key.holds(viewport, pixels));

    // One side's picture in the picture box: the frame's size times the
    // zoom, placed so the centre in view sits at the frame's centre.
    let origin = viewport.origin();
    let zoom = viewport.scale();
    // An image in the picture box, at the share of the box it fills.
    let place = |placed: Option<(&Arc<RenderImage>, [f32; 4])>| {
        let pictures = div()
            .absolute()
            .left(relative(origin.0))
            .top(relative(origin.1))
            .size_full()
            .children(placed.map(|(image, [left, top, width, height])| {
                // Filled, not contained: the box and the image share a shape
                // up to the rounding of the box's edges, and containing
                // would centre the image by that sliver.
                img(image.clone())
                    .object_fit(ObjectFit::Fill)
                    .absolute()
                    .left(relative(left))
                    .top(relative(top))
                    .w(relative(width))
                    .h(relative(height))
            }));
        // The box hangs from the frame's centre and takes its height from
        // its width, so neither needs the frame's height.
        div()
            .absolute()
            .left(relative(0.5))
            .top(relative(0.5))
            .w(relative(zoom))
            .aspect_ratio(ratio)
            .child(pictures)
    };
    let side = |picture: &Picture, squares: Option<&Arc<RenderImage>>| {
        place(match cut {
            None => Some((
                &picture.image,
                [0., 0., picture.width / width, picture.height / height],
            )),
            Some(cut) => {
                squares
                    .zip(cut.key.region.within(picture.pixels()))
                    .map(|(image, region)| {
                        let (across, down) = (pixels.0 as f32, pixels.1 as f32);
                        (
                            image,
                            [
                                region.x as f32 / across,
                                region.y as f32 / down,
                                region.width as f32 / across,
                                region.height as f32 / down,
                            ],
                        )
                    })
            }
        })
    };

    // One side's share of the frame, at its right or left edge. The content
    // box of a clip is the whole frame again (`1 / share` of the clip), so
    // both pictures keep their place while the clips move.
    let clip = |share: f32, right: bool, pictures: Div| {
        let edge = move |clip: Div| match right {
            true => clip.right_0(),
            false => clip.left_0(),
        };
        let content = div().absolute().top_0().h_full().w(relative(1. / share));
        div()
            .absolute()
            .top_0()
            .h_full()
            .w(relative(share))
            .overflow_hidden()
            .map(edge)
            .child(edge(content).child(pictures))
    };

    let group = SharedString::from(format!("swipe-{path}"));
    let button = |action: ViewAction| {
        let frame = frame.clone();
        Button::new(SharedString::from(format!("{}-{path}", action.label())))
            .ghost()
            .small()
            .icon(action.icon())
            .tooltip(action.label())
            .disabled(!action.changes(viewport, limits))
            .on_click(move |_, _, cx| action.apply(&frame, cx))
    };
    let control = h_flex()
        .absolute()
        .top_1()
        .right_1()
        .gap_0p5()
        .px_0p5()
        .rounded_md()
        .border_1()
        .border_color(theme.border)
        .bg(theme.background)
        .text_size(px(12.))
        .text_color(muted)
        // Over a frame as wide as the pane the frame's pointer would show
        // between the buttons.
        .cursor_default()
        .invisible()
        .group_hover(group.clone(), |control| control.visible())
        // Else a press on a button would take hold of the pictures, or
        // start a text selection in the Diff beside them.
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .child(button(ViewAction::ZoomOut))
        .children(frame.fit().map(|fit| {
            div()
                .min_w(px(40.))
                .text_center()
                .child(zoom::scale_label(fit * viewport.zoom()))
        }))
        .child(button(ViewAction::ZoomIn))
        .child(button(ViewAction::ResetZoom))
        .child(button(ViewAction::ResetMove))
        .child(button(ViewAction::Spot));

    let swipe = div()
        .id(group.clone())
        .relative()
        .w_full()
        .max_w(px(shown_width))
        .max_h(px(max_height))
        .overflow_hidden()
        // Gives the frame the pictures' height up to the cap. An aspect
        // ratio on the frame itself would narrow it along with the cap.
        .child(div().w_full().aspect_ratio(ratio))
        // Said at the fit size too, not left out: the Diff's own pointer
        // would show through.
        .map(|swipe| match viewport.overflows() {
            false => swipe.cursor_default(),
            true => swipe.cursor_grab(),
        })
        // Each side is clipped to its share of the frame: drawn whole, the
        // new picture would show through the old one's transparent pixels
        // and beside a smaller old picture.
        .when(split < 1., |swipe| {
            swipe.child(clip(
                1. - split,
                true,
                side(new, cut.and_then(|cut| cut.new.as_ref())),
            ))
        })
        .when(split > 0., |swipe| {
            swipe.child(clip(
                split,
                false,
                side(old, cut.and_then(|cut| cut.old.as_ref())),
            ))
        })
        // Over both sides, whatever the divider shows of each: the place is
        // what the spot is for.
        .children(
            sides
                .lit(view)
                .map(|(mask, fade)| faded(place(Some((&mask, [0., 0., 1., 1.]))), fade)),
        )
        // The strip is what a press catches: the line alone is too thin to
        // aim at.
        .child(
            div()
                .absolute()
                .top_0()
                .bottom_0()
                .left(relative(split))
                .w(px(2. * DIVIDER_REACH))
                .ml(px(-DIVIDER_REACH))
                .flex()
                .items_center()
                .justify_center()
                .cursor_col_resize()
                // The edges keep the line readable on light and dark
                // pictures alike.
                .child(
                    div()
                        .absolute()
                        .top_0()
                        .bottom_0()
                        .left(px(DIVIDER_REACH - 2.))
                        .w(px(4.))
                        .bg(theme.foreground)
                        .border_x_1()
                        .border_color(theme.background),
                )
                // A chunky accent grip with arrows: a bare line reads as a
                // seam in the picture, not as something to drag.
                .child(
                    div()
                        .flex_none()
                        .flex()
                        .items_center()
                        .justify_center()
                        .w(px(GRIP.0))
                        .h(px(GRIP.1))
                        .rounded_md()
                        .bg(theme.primary)
                        .border_2()
                        .border_color(theme.background)
                        .cursor_col_resize()
                        .child(
                            Icon::new(Lucide::ChevronsLeftRight)
                                .size_4()
                                .text_color(theme.primary_foreground),
                        ),
                ),
        )
        // Paint is where the frame's size is known: it is recorded for the
        // handlers, and decides whether the pixels are large enough to be
        // drawn as squares.
        .child(
            canvas(
                {
                    let frame = frame.clone();
                    let held = sides.cut.as_ref().map(|cut| cut.key);
                    let measured = measured.clone();
                    move |bounds, window, cx| {
                        let path = &frame.path;
                        let whole = f32::from(bounds.size.width) / ratio;
                        let shown = match f32::from(bounds.size.height) / whole {
                            // Whole but for the rounding of the frame's edges.
                            shown if shown > 0.995 => 1.,
                            shown => shown,
                        };
                        let painted = Painted {
                            bounds,
                            at: Instant::now(),
                            hitbox: window.insert_hitbox(bounds, HitboxBehavior::Normal),
                            width,
                            pane: measured.get(),
                            share: viewport.frame(),
                        };
                        // The frame was sized for another pane width, or
                        // the control's label and limits were worked out
                        // for another frame size.
                        if zoom::frame_width(max_height, ratio, measured.get(), width)
                            != frame_width
                            || frame.fit() != Some(painted.fit())
                        {
                            let frame = frame.clone();
                            cx.defer(move |cx| frame.repaint(cx));
                        }
                        // The handlers and the next frame work with the
                        // share painted; this frame's cut too.
                        let sized = viewport.showing(shown);
                        if sized != viewport {
                            let frame = frame.clone();
                            cx.defer(move |cx| {
                                frame
                                    .change(cx, |view| view.viewport = view.viewport.showing(shown))
                            });
                        }
                        let viewport = sized;
                        frame
                            .views
                            .frames
                            .borrow_mut()
                            .insert(path.clone(), painted);
                        let coverage = frame
                            .fit()
                            .filter(|_| squares)
                            .map(|fit| fit * viewport.zoom() * window.scale_factor());
                        let in_flight = frame.views.cut_in_flight(path);
                        let max_side = MAX_SIDE as u32;
                        let plan =
                            zoom::plan_cut(viewport, pixels, coverage, max_side, held, in_flight);
                        frame.views.plan_cut(path, &frame.owner, plan, cx);
                    }
                },
                {
                    let frame = frame.clone();
                    move |_, _, window, _| {
                        if let Some(drag) = drag {
                            frame.follow(drag, window);
                        }
                    }
                },
            )
            .absolute()
            .inset_0(),
        )
        .on_mouse_down(MouseButton::Left, {
            let frame = frame.clone();
            move |event: &MouseDownEvent, _, cx| {
                // Else the Diff underneath starts a text selection.
                cx.stop_propagation();
                frame.press(event.position, view, cx);
            }
        })
        .on_mouse_up(MouseButton::Left, frame.releases())
        .on_mouse_up_out(MouseButton::Left, frame.releases())
        .on_mouse_down_out(frame.releases())
        .context_menu(move |menu, _, _| {
            ViewAction::ALL.into_iter().fold(menu, |menu, action| {
                let frame = frame.clone();
                menu.item(
                    PopupMenuItem::new(action.label())
                        .icon(action.icon())
                        .disabled(!action.changes(viewport, limits))
                        .on_click(move |_, _, cx| action.apply(&frame, cx)),
                )
            })
        });

    let caption = |label: &str, picture: &Picture| {
        div()
            .text_size(px(11.))
            .text_color(muted)
            .child(picture_caption(label, picture))
    };
    Some(
        v_flex()
            // The whole row, not the frame: the control sits at the pane's
            // edge, and beside a narrow frame it would vanish on the way to it.
            .group(group)
            .relative()
            .w_full()
            .gap_1()
            .child(
                // One caption at each end of the row, as the divider has
                // one picture on each side.
                h_flex()
                    .w_full()
                    .justify_between()
                    .gap_3()
                    .child(h_flex().gap_3().child(caption("Before", old)).when(
                        view.spot == Spot::Same,
                        |captions| {
                            captions.child(div().text_size(px(11.)).text_color(muted).child(SAME))
                        },
                    ))
                    .child(caption("After", new)),
            )
            // Wrapped like a side picture: as a direct child of the column the
            // frame's height follows the pane's width and ignores its width cap.
            .child(
                div()
                    .relative()
                    .w_full()
                    // Ahead of the frame, which reads it in its own prepaint.
                    .child(
                        canvas(
                            move |bounds, _, _| measured.set(f32::from(bounds.size.width)),
                            |_, _, _, _| {},
                        )
                        .absolute()
                        .top_0()
                        .left_0()
                        .w_full(),
                    )
                    .child(swipe),
            )
            // Last, so it paints over the frame where the two meet.
            .child(control)
            .into_any_element(),
    )
}

/// Where a pointer at window `position` lies in a frame painted at `frame`,
/// as fractions of it: outside the frame they leave 0 to 1. `None` for a
/// frame without area, which has no fractions.
fn fraction_at(position: Point<Pixels>, frame: Bounds<Pixels>) -> Option<(f32, f32)> {
    let (across, down) = (f32::from(frame.size.width), f32::from(frame.size.height));
    (across > 0. && down > 0.).then(|| {
        (
            f32::from(position.x - frame.origin.x) / across,
            f32::from(position.y - frame.origin.y) / down,
        )
    })
}

/// Whether a press at window `position` catches the divider of a frame
/// painted at `frame`: its line with some reach either side, or its grip.
fn on_divider(position: Point<Pixels>, frame: Bounds<Pixels>, split: f32) -> bool {
    let line = frame.origin.x + frame.size.width * split;
    let across = f32::from(position.x - line).abs();
    let down = f32::from(position.y - frame.center().y).abs();
    across <= DIVIDER_REACH || (across <= GRIP.0 / 2. && down <= GRIP.1 / 2.)
}

fn picture_caption(label: &str, picture: &Picture) -> String {
    format!(
        "{label} · {}×{} · {}",
        picture.width.round(),
        picture.height.round(),
        byte_size(picture.bytes)
    )
}

/// The differences map coming and going: in, held, out, once.
fn faded(map: Div, id: ElementId) -> impl IntoElement {
    map.with_animation(id, Animation::new(SPOT_SHOWN), |map, delta| {
        map.opacity(spot_opacity(delta))
    })
}

/// How much of the map shows, `delta` of its time in.
fn spot_opacity(delta: f32) -> f32 {
    let edge = delta.min(1. - delta) / SPOT_FADE;
    let edge = edge.clamp(0., 1.);
    // Eased at both ends, so neither the start nor the full map snaps in.
    edge * edge * (3. - 2. * edge)
}

fn render_side(label: &str, side: &PictureSide, spot: Option<SideSpot>, cx: &App) -> Option<Div> {
    let muted = cx.theme().muted_foreground;
    let (caption, body) = match side {
        PictureSide::Absent => return None,
        PictureSide::Unreadable(why) => (label.to_string(), div().text_color(muted).child(*why)),
        PictureSide::Shown(picture) => {
            // Never enlarged, and scaled as a whole: the height cap turns
            // into a width cap so the frame keeps the picture's shape.
            let ratio = picture.width / picture.height;
            let width = picture.width.min(MAX_HEIGHT * ratio);
            (
                match spot.as_ref().is_some_and(|spot| spot.same) {
                    true => format!("{} · {SAME}", picture_caption(label, picture)),
                    false => picture_caption(label, picture),
                },
                // `img` sizes itself to the picture's own pixels whenever a
                // side is left to it, which would overflow a narrow column.
                // The frame carries the shape instead and the image fills it.
                div().w_full().child(
                    div()
                        .relative()
                        .w_full()
                        .max_w(px(width))
                        .aspect_ratio(ratio)
                        .overflow_hidden()
                        .child(img(picture.image.clone()).absolute().inset_0().size_full())
                        .children(spot.and_then(|spot| spot.mask.zip(Some(spot.reach))).map(
                            |((mask, fade), reach)| {
                                let map = img(mask).object_fit(ObjectFit::Fill).size_full();
                                let placed = div()
                                    .absolute()
                                    .top_0()
                                    .left_0()
                                    .w(relative(reach.0))
                                    .h(relative(reach.1))
                                    .child(map);
                                faded(placed, fade)
                            },
                        )),
                ),
            )
        }
    };
    Some(
        v_flex()
            .flex_1()
            .min_w_0()
            .gap_1()
            .child(div().text_size(px(11.)).text_color(muted).child(caption))
            .child(body),
    )
}

fn byte_size(bytes: usize) -> String {
    match bytes {
        0..1024 => format!("{bytes} B"),
        1024..1_048_576 => format!("{:.1} KB", bytes as f64 / 1024.),
        _ => format!("{:.1} MB", bytes as f64 / 1_048_576.),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui_kit::{point, size};
    use rstest::rstest;

    fn frame() -> Bounds<Pixels> {
        Bounds::new(point(px(100.), px(10.)), size(px(400.), px(200.)))
    }

    #[rstest]
    #[case::at_the_start(0., 0.)]
    #[case::half_way_in(0.075, 0.5)]
    #[case::fully_in(0.15, 1.)]
    #[case::held(0.5, 1.)]
    #[case::half_way_out(0.925, 0.5)]
    #[case::at_the_end(1., 0.)]
    fn the_differences_map_fades_in_and_out(#[case] delta: f32, #[case] opacity: f32) {
        assert!((spot_opacity(delta) - opacity).abs() < 1e-4);
    }

    #[rstest]
    #[case::top_left(100., 10., Some((0., 0.)))]
    #[case::bottom_right(500., 210., Some((1., 1.)))]
    #[case::inside(200., 160., Some((0.25, 0.75)))]
    #[case::left_of_the_frame(20., 10., Some((-0.2, 0.)))]
    #[case::below_the_frame(100., 310., Some((0., 1.5)))]
    fn a_pointer_is_placed_in_fractions_of_the_frame(
        #[case] x: f32,
        #[case] y: f32,
        #[case] at: Option<(f32, f32)>,
    ) {
        assert_eq!(fraction_at(point(px(x), px(y)), frame()), at);
    }

    #[rstest]
    #[case::no_width(0., 200.)]
    #[case::no_height(400., 0.)]
    fn a_frame_without_area_has_no_fractions(#[case] width: f32, #[case] height: f32) {
        let frame = Bounds::new(point(px(100.), px(10.)), size(px(width), px(height)));
        assert_eq!(fraction_at(point(px(100.), px(10.)), frame), None);
    }

    /// The divider of `frame()` at a quarter sits at x 200, its grip
    /// around y 110.
    #[rstest]
    #[case::on_the_line(200., 20., true)]
    #[case::within_reach(206., 200., true)]
    #[case::past_the_reach(207., 20., false)]
    #[case::on_the_grip(210., 120., true)]
    #[case::beside_the_grip(212., 110., false)]
    #[case::above_the_grip(210., 90., false)]
    #[case::on_the_picture(350., 110., false)]
    fn a_press_catches_the_divider_on_its_line_and_grip(
        #[case] x: f32,
        #[case] y: f32,
        #[case] caught: bool,
    ) {
        assert_eq!(on_divider(point(px(x), px(y)), frame(), 0.25), caught);
    }

    #[test]
    fn formats_follow_the_extension_whatever_its_case() {
        assert_eq!(image_format("docs/shot.PNG"), Some(ImageFormat::Png));
        assert_eq!(image_format("a/b.jpeg"), Some(ImageFormat::Jpeg));
        assert_eq!(image_format("logo.svg"), Some(ImageFormat::Svg));
        assert_eq!(image_format("src/main.rs"), None);
        assert_eq!(image_format("png"), None);
    }

    #[test]
    fn byte_sizes_pick_the_readable_unit() {
        assert_eq!(byte_size(512), "512 B");
        assert_eq!(byte_size(1536), "1.5 KB");
        assert_eq!(byte_size(3 * 1_048_576), "3.0 MB");
    }
}
