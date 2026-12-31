//! Before and after pictures under the header of an image file's diff.
//!
//! The patch names both contents by id (`FileSummary::old_blob` and
//! `new_blob`), so the pictures follow whatever the scope diffs between
//! without this module knowing how the scope picked its sides.

use std::cell::RefCell;

use super::*;
use gpui_kit::{
    Bounds, Image, ImageFormat, MouseButton, MouseDownEvent, MouseMoveEvent, RenderImage,
    SMOOTH_SVG_SCALE_FACTOR, SvgRenderer, canvas, img, relative,
};

/// Taller pictures scale down to this, so one screenshot cannot push the
/// rest of the review off screen.
const MAX_HEIGHT: f32 = 480.;

/// GPUI's sprite atlas holds no texture with a longer side.
const MAX_SIDE: i32 = 16384;

/// Larger files are not decoded: the bytes and their pixels would sit in
/// memory for one card.
const MAX_BYTES: usize = 64 * 1024 * 1024;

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
}

impl Default for PictureStore {
    fn default() -> Self {
        Self {
            shown: Arc::default(),
            views: PictureViews::default(),
            reading: Vec::new(),
            _read: Task::ready(()),
        }
    }
}

#[derive(Clone, Copy)]
struct PictureView {
    /// Where the divider of the swipe frame sits, 0 (all new) to 1 (all old).
    split: f32,
    /// This file shows the swipe frame in the split layout too.
    swipe: bool,
}

impl Default for PictureView {
    fn default() -> Self {
        Self {
            split: 0.5,
            swipe: false,
        }
    }
}

/// The divider and swipe choice of each picture file, by path. Not tied to the content ids,
/// so it survives a refresh of the scope.
#[derive(Clone, Default)]
pub(super) struct PictureViews {
    by_path: Arc<HashMap<String, PictureView>>,
    /// Where each swipe frame was last painted. Annotation callbacks get no
    /// layout of their own, and a drag arrives in window coordinates.
    frames: Rc<RefCell<HashMap<String, Bounds<Pixels>>>>,
    /// The file whose divider the held button is dragging. Without it a
    /// text selection crossing a frame would move that frame's divider.
    dragging: Rc<RefCell<Option<String>>>,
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
}

#[derive(Clone)]
pub(super) struct PictureSides {
    /// The ids the sides were read for.
    old_blob: Option<Oid>,
    new_blob: Option<Oid>,
    old: PictureSide,
    new: PictureSide,
}

impl PictureSides {
    fn images(&self) -> impl Iterator<Item = Arc<RenderImage>> {
        [&self.old, &self.new]
            .into_iter()
            .filter_map(|side| match side {
                PictureSide::Shown(picture) => Some(picture.image.clone()),
                _ => None,
            })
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
            Arc::make_mut(&mut self.pictures.shown).retain(|path, sides| {
                let keep = current(path, sides);
                if !keep {
                    dropped.extend(sides.images());
                }
                keep
            });
            release(dropped, cx);
            cx.notify();
        }

        let diff = self.diff.read(cx);
        let needed: Vec<Wanted> = files
            .into_iter()
            .filter(|file| {
                !diff.is_file_collapsed(&file.path) && !self.pictures.shown.contains_key(&file.path)
            })
            .collect();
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
                let replaced: Vec<_> = read
                    .into_iter()
                    .filter_map(|(path, sides)| shown.insert(path, sides))
                    .flat_map(|sides| sides.images().collect::<Vec<_>>())
                    .collect();
                release(replaced, cx);
                // The files may have moved on while this read ran.
                this.sync_pictures(cx);
                cx.notify();
            });
        });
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
    max_height: Pixels,
    cx: &App,
) -> AnyElement {
    if let (PictureSide::Shown(old), PictureSide::Shown(new)) = (&sides.old, &sides.new)
        && (layout == DiffMode::Unified || views.get(path).swipe)
    {
        return render_swipe(path, old, new, views, owner, max_height, cx);
    }
    let lone = matches!(
        (&sides.old, &sides.new),
        (PictureSide::Absent, _) | (_, PictureSide::Absent)
    );
    render_sides(sides, lone, cx)
}

fn render_sides(sides: &PictureSides, lone: bool, cx: &App) -> AnyElement {
    let (before, after) = if lone {
        ("Removed", "Added")
    } else {
        ("Before", "After")
    };
    h_flex()
        .w_full()
        .items_start()
        .gap_3()
        .children(render_side(before, &sides.old, cx))
        .children(render_side(after, &sides.new, cx))
        .into_any_element()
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
    let both = pictures.get(path).is_some_and(|sides| {
        matches!(
            (&sides.old, &sides.new),
            (PictureSide::Shown(_), PictureSide::Shown(_))
        )
    });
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

/// Old on the left of the divider, new on the right, both at one scale.
/// The frame takes the width the card offers - pictures are enlarged for
/// it - until it reaches `max_height`. Pictures of different sizes share
/// the frame that holds the larger of each dimension, anchored top left.
fn render_swipe(
    path: &str,
    old: &Picture,
    new: &Picture,
    views: &PictureViews,
    owner: &WeakEntity<ReviewApp>,
    max_height: Pixels,
    cx: &App,
) -> AnyElement {
    let theme = cx.theme();
    let muted = theme.muted_foreground;
    let split = views.get(path).split;
    let (width, height) = (old.width.max(new.width), old.height.max(new.height));
    let ratio = width / height;
    let frame_width = f32::from(max_height) * ratio;
    let layer = |picture: &Picture| {
        img(picture.image.clone())
            .absolute()
            .top_0()
            .left_0()
            .w(relative(picture.width / width))
            .h(relative(picture.height / height))
    };

    // Every drag position goes through here, from the press and from moves
    // with the button held.
    let set = {
        let (path, owner, frames) = (path.to_owned(), owner.clone(), views.frames.clone());
        Rc::new(move |x: Pixels, cx: &mut App| {
            let Some(split) = frames
                .borrow()
                .get(&path)
                .and_then(|frame| split_at(x, *frame))
            else {
                return;
            };
            let _ = owner.update(cx, |this, cx| {
                this.pictures.views.update(&path, |view| view.split = split);
                cx.notify();
            });
        })
    };
    let (on_down, on_move) = (set.clone(), set);
    let frames = views.frames.clone();
    let key = path.to_owned();
    let (grab, held) = (views.dragging.clone(), views.dragging.clone());
    let (release, release_out, press_out) = (
        views.dragging.clone(),
        views.dragging.clone(),
        views.dragging.clone(),
    );
    let (grab_path, held_path) = (path.to_owned(), path.to_owned());

    let frame = div()
        .relative()
        .w_full()
        .max_w(px(frame_width))
        .aspect_ratio(ratio)
        .overflow_hidden()
        .cursor_col_resize()
        // Each layer is clipped to its side of the divider: drawn whole, the
        // new picture would show through the old one's transparent pixels
        // and beside a smaller old picture. The content box of a clip is
        // the whole frame again (`1 / share` of the clip), so both pictures
        // keep their place while the clips move.
        .when(split < 1., |frame| {
            frame.child(
                div()
                    .absolute()
                    .top_0()
                    .right_0()
                    .h_full()
                    .w(relative(1. - split))
                    .overflow_hidden()
                    .child(
                        div()
                            .absolute()
                            .top_0()
                            .right_0()
                            .h_full()
                            .w(relative(1. / (1. - split)))
                            .child(layer(new)),
                    ),
            )
        })
        .when(split > 0., |frame| {
            frame.child(
                div()
                    .absolute()
                    .top_0()
                    .left_0()
                    .h_full()
                    .w(relative(split))
                    .overflow_hidden()
                    .child(
                        div()
                            .relative()
                            .h_full()
                            .w(relative(1. / split))
                            .child(layer(old)),
                    ),
            )
        })
        // The edges keep the line readable on light and dark pictures alike.
        .child(
            div()
                .absolute()
                .top_0()
                .bottom_0()
                .left(relative(split))
                .w(px(4.))
                .ml(px(-2.))
                .flex()
                .items_center()
                .justify_center()
                .bg(theme.foreground)
                .border_x_1()
                .border_color(theme.background)
                // A chunky accent grip with arrows: a bare line reads as a
                // seam in the picture, not as something to drag.
                .child(
                    div()
                        .flex_none()
                        .flex()
                        .items_center()
                        .justify_center()
                        .w(px(22.))
                        .h(px(36.))
                        .rounded_md()
                        .bg(theme.primary)
                        .border_2()
                        .border_color(theme.background)
                        .child(
                            Icon::new(Lucide::ChevronsLeftRight)
                                .size_4()
                                .text_color(theme.primary_foreground),
                        ),
                ),
        )
        .child(
            canvas(
                move |bounds, _, _| {
                    frames.borrow_mut().insert(key.clone(), bounds);
                },
                |_, _, _, _| {},
            )
            .absolute()
            .inset_0(),
        )
        // Else the Diff underneath starts a text selection from the press.
        .on_mouse_down(MouseButton::Left, move |event: &MouseDownEvent, _, cx| {
            cx.stop_propagation();
            *grab.borrow_mut() = Some(grab_path.clone());
            on_down(event.position.x, cx);
        })
        .on_mouse_move(move |event: &MouseMoveEvent, _, cx| {
            if event.pressed_button != Some(MouseButton::Left) {
                // A release this window never saw leaves the drag behind.
                held.borrow_mut().take_if(|path| *path == held_path);
            } else if held.borrow().as_deref() == Some(held_path.as_str()) {
                cx.stop_propagation();
                on_move(event.position.x, cx);
            }
        })
        .on_mouse_up(MouseButton::Left, move |_, _, _| {
            release.borrow_mut().take();
        })
        .on_mouse_up_out(MouseButton::Left, move |_, _, _| {
            release_out.borrow_mut().take();
        })
        .on_mouse_down_out(move |_, _, _| {
            press_out.borrow_mut().take();
        });

    let caption = |label: &str, picture: &Picture| {
        div()
            .text_size(px(11.))
            .text_color(muted)
            .child(picture_caption(label, picture))
    };
    v_flex()
        .w_full()
        .gap_1()
        .child(
            h_flex()
                .w_full()
                .max_w(px(frame_width))
                .justify_between()
                .gap_3()
                .child(caption("Before", old))
                .child(caption("After", new)),
        )
        // Wrapped like a side picture: as a direct child of the column the
        // frame's height follows the pane's width and ignores its width cap.
        .child(div().w_full().child(frame))
        .into_any_element()
}

/// The divider position for a pointer at window `x` over a frame painted at
/// `frame`: the fraction of the frame left of the pointer, held to the
/// frame's edges. `None` for a frame without width, which has no fraction.
fn split_at(x: Pixels, frame: Bounds<Pixels>) -> Option<f32> {
    let across = f32::from(frame.size.width);
    (across > 0.).then(|| (f32::from(x - frame.origin.x) / across).clamp(0., 1.))
}

fn picture_caption(label: &str, picture: &Picture) -> String {
    format!(
        "{label} · {}×{} · {}",
        picture.width.round(),
        picture.height.round(),
        byte_size(picture.bytes)
    )
}

fn render_side(label: &str, side: &PictureSide, cx: &App) -> Option<Div> {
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
                picture_caption(label, picture),
                // `img` sizes itself to the picture's own pixels whenever a
                // side is left to it, which would overflow a narrow column.
                // The frame carries the shape instead and the image fills it.
                div().w_full().child(
                    div()
                        .relative()
                        .w_full()
                        .max_w(px(width))
                        .aspect_ratio(ratio)
                        .child(img(picture.image.clone()).absolute().inset_0().size_full()),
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

    #[rstest]
    #[case::left_edge(100., 400., 100., Some(0.))]
    #[case::right_edge(100., 400., 500., Some(1.))]
    #[case::middle(100., 400., 300., Some(0.5))]
    #[case::quarter_of_a_narrow_frame(40., 8., 42., Some(0.25))]
    #[case::left_of_the_frame(100., 400., 20., Some(0.))]
    #[case::right_of_the_frame(100., 400., 900., Some(1.))]
    #[case::frame_without_width(100., 0., 100., None)]
    fn the_divider_follows_the_pointer_within_the_frame(
        #[case] origin: f32,
        #[case] width: f32,
        #[case] x: f32,
        #[case] split: Option<f32>,
    ) {
        let frame = Bounds::new(point(px(origin), px(10.)), size(px(width), px(200.)));
        assert_eq!(split_at(px(x), frame), split);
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
