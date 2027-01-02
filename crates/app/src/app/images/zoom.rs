//! Where the pictures of a swipe frame sit when zoomed and moved, and the
//! enlarged cut that shows their pixels as squares. Arithmetic on fractions
//! and pixel counts only, so all of it is tested without a window.

/// One zoom step of the buttons and the menu.
pub(super) const STEP: f32 = 1.1;

/// A picture pixel grows no larger than this many layout pixels.
pub(super) const MAX_PIXEL: f32 = 32.;

/// The frame shrinks no further than to this share of its opening width,
/// unless one layout pixel per picture pixel is smaller still.
const MIN_ZOOM: f32 = 0.1;

/// From this many device pixels per picture pixel on, pixels are drawn as
/// squares. Below it a smoothed picture reads better than uneven blocks.
const SQUARES_FROM: f32 = 2.;

/// How far a cut reaches past what is in view, as a share of the view, so a
/// small move needs no new cut.
const MARGIN: f32 = 0.25;

/// The frame's height stops at this share of the window's, which leaves
/// the file's header and the start of the next file in sight.
pub(super) const FRAME_HEIGHT: f32 = 0.8;

/// A picture that would open narrower than this share of the pane is a
/// sliver too small to read: it fills the pane's width instead and is
/// moved through.
const SLIVER: f32 = 1. / 3.;

/// The widest a frame gets for pictures of `ratio` (width by height) and
/// `picture_width`, in a pane of `pane` width under a height cap of
/// `max_height`: the width at which the whole picture still fits under the
/// cap, the pane's for a sliver, and never past the largest zoom - a
/// sprite is not blown up beyond it.
pub(super) fn frame_width(max_height: f32, ratio: f32, pane: f32, picture_width: f32) -> f32 {
    let whole = max_height * ratio;
    let widest = if whole < pane * SLIVER { pane } else { whole };
    widest.min(picture_width * MAX_PIXEL)
}

/// Zoom steps multiply, so stepping away and back again misses 1 by a
/// rounding error. Closer than this, from either side, is the fit size.
const FIT_SNAP: f32 = 1.001;

/// The zoom and position of a swipe frame's pictures.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Viewport {
    /// 1 is the size the frame opens at, filled by the pictures. Above it
    /// the pictures grow inside the frame; below it the frame shrinks with
    /// them, so a picture can be made to take less of the review.
    zoom: f32,
    /// The share of the picture box's height the frame shows at zoom 1:
    /// below 1 for pictures taller than the frame's capped height.
    shown: f32,
    /// The picture point at the frame's centre, as fractions of the picture
    /// box. Fractions, not pixels: they survive a resize of the frame.
    center: (f32, f32),
}

impl Default for Viewport {
    fn default() -> Self {
        Self {
            zoom: 1.,
            shown: 1.,
            center: (0.5, 0.5),
        }
    }
}

impl Viewport {
    /// The largest zoom for pictures that `fit` layout pixels show per
    /// picture pixel at the fit size.
    pub(super) fn max_zoom(fit: f32) -> f32 {
        (MAX_PIXEL / fit).max(1.)
    }

    /// The smallest zoom for the same pictures.
    pub(super) fn min_zoom(fit: f32) -> f32 {
        (1. / fit).min(MIN_ZOOM)
    }

    /// The smallest and the largest zoom.
    pub(super) fn limits(fit: f32) -> (f32, f32) {
        (Self::min_zoom(fit), Self::max_zoom(fit))
    }

    pub(super) fn zoom(self) -> f32 {
        self.zoom
    }

    pub(super) fn is_fit(self) -> bool {
        self.zoom == 1.
    }

    /// How large the pictures are in sizes of the frame.
    pub(super) fn scale(self) -> f32 {
        self.zoom.max(1.)
    }

    /// The frame's width as a share of the width it opens at.
    pub(super) fn frame(self) -> f32 {
        self.zoom.min(1.)
    }

    /// Whether part of the pictures lies outside the frame.
    pub(super) fn overflows(self) -> bool {
        self.zoom > 1. || self.shown < 1.
    }

    /// For a frame that shows `shown` of the picture box's height at zoom 1.
    pub(super) fn showing(self, shown: f32) -> Self {
        Self { shown, ..self }.held()
    }

    pub(super) fn is_centered(self) -> bool {
        self.center == Self::default().center
    }

    /// Zoomed by `factor` within `limits`, keeping the picture point under
    /// `around` (a frame fraction) where it is. A shrinking frame keeps
    /// its own corner instead: it has no room to follow the pointer.
    pub(super) fn zoomed(self, factor: f32, around: (f32, f32), limits: (f32, f32)) -> Self {
        // A frame that grew since can leave the zoom outside the limits:
        // zooming further out of them then holds it, and only zooming
        // back brings it in.
        let (min, max) = match factor > 1. {
            true => (limits.0, limits.1.max(self.zoom)),
            false => (limits.0.min(self.zoom), limits.1),
        };
        let zoom = (self.zoom * factor).clamp(min.min(1.), max.max(1.));
        let zoom = match (1. / FIT_SNAP..FIT_SNAP).contains(&zoom) {
            true => 1.,
            false => zoom,
        };
        let scaled = Self { zoom, ..self };
        let keep = |center: f32, around: f32| {
            let offset = around - 0.5;
            center + offset / self.scale() - offset / scaled.scale()
        };
        Self {
            zoom,
            center: (
                keep(self.center.0, around.0),
                // Scaled by `shown`, as every frame height in box heights.
                keep(self.center.1, 0.5 + (around.1 - 0.5) * self.shown),
            ),
            ..self
        }
        .held()
    }

    pub(super) fn fit(self) -> Self {
        Self { zoom: 1., ..self }.held()
    }

    pub(super) fn centered(self) -> Self {
        Self {
            center: Self::default().center,
            ..self
        }
    }

    /// The pictures dragged along by `by`, a distance in frame fractions.
    pub(super) fn moved(self, by: (f32, f32)) -> Self {
        Self {
            center: (
                self.center.0 - by.0 / self.scale(),
                self.center.1 - by.1 * self.shown / self.scale(),
            ),
            ..self
        }
        .held()
    }

    /// The picture box's top left corner from the frame's centre, in box
    /// sizes. Not in frame sizes: the frame's height is only known once it
    /// is painted, and the box would jump on its first frame.
    pub(super) fn origin(self) -> (f32, f32) {
        (-self.center.0, -self.center.1)
    }

    /// With the centre pulled back so the pictures cover the frame.
    fn held(self) -> Self {
        let reach = 0.5 / self.scale();
        let hold = |center: f32, reach: f32| center.clamp(reach, 1. - reach);
        Self {
            center: (
                hold(self.center.0, reach),
                hold(self.center.1, reach * self.shown),
            ),
            ..self
        }
    }

    /// The pixels in view of a picture box of `size`, reaching `margin` of
    /// the view further on each side.
    pub(super) fn in_view(self, size: (u32, u32), margin: f32) -> Region {
        let reach = (0.5 + margin) / self.scale();
        let span = |center: f32, reach: f32, pixels: u32| {
            let start = ((center - reach) * pixels as f32).floor().max(0.) as u32;
            let end = (((center + reach) * pixels as f32).ceil() as u32).min(pixels);
            (start.min(end), end - start.min(end))
        };
        let (x, width) = span(self.center.0, reach, size.0);
        let (y, height) = span(self.center.1, reach * self.shown, size.1);
        Region {
            x,
            y,
            width,
            height,
        }
    }
}

/// What the scale control shows: 100% is one picture pixel on one layout
/// pixel.
pub(super) fn scale_label(scale: f32) -> String {
    format!("{}%", (scale * 100.).round())
}

/// A rectangle of picture pixels.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Region {
    pub(super) x: u32,
    pub(super) y: u32,
    pub(super) width: u32,
    pub(super) height: u32,
}

impl Region {
    pub(super) fn contains(self, other: Region) -> bool {
        self.x <= other.x
            && self.y <= other.y
            && other.x + other.width <= self.x + self.width
            && other.y + other.height <= self.y + self.height
    }

    /// The part inside a picture of `size` anchored top left, if any.
    pub(super) fn within(self, size: (u32, u32)) -> Option<Region> {
        let width = size.0.saturating_sub(self.x).min(self.width);
        let height = size.1.saturating_sub(self.y).min(self.height);
        (width > 0 && height > 0).then_some(Region {
            width,
            height,
            ..self
        })
    }
}

/// An enlarged cut: a region of the picture box, each pixel repeated as a
/// `block` by `block` square of texels.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct CutKey {
    pub(super) region: Region,
    pub(super) block: u32,
}

impl CutKey {
    /// Whether the cut holds all that `view` shows of a picture box of
    /// `size`. One that misses part of it would leave a hole there.
    pub(super) fn holds(self, view: Viewport, size: (u32, u32)) -> bool {
        self.region.contains(view.in_view(size, 0.))
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum CutPlan {
    /// The cut held or on its way serves the view, or none is needed.
    Keep,
    Make(CutKey),
    /// The view is back to a smoothed picture.
    Drop,
}

/// What to do about the cut of a frame showing `view` of a picture box of
/// `size`. `coverage` is the device pixels one picture pixel covers, `None`
/// for pictures that never show squares. `max_side` is the longest texture
/// side.
///
/// A cut serves while it holds everything in view and its blocks are at
/// least the coverage - smaller ones would be smoothed up again - and at
/// most half as large again, which keeps the texture near the frame's size.
pub(super) fn plan_cut(
    view: Viewport,
    size: (u32, u32),
    coverage: Option<f32>,
    max_side: u32,
    held: Option<CutKey>,
    in_flight: Option<CutKey>,
) -> CutPlan {
    let Some(coverage) = coverage.filter(|coverage| *coverage >= SQUARES_FROM) else {
        return if held.or(in_flight).is_some() {
            CutPlan::Drop
        } else {
            CutPlan::Keep
        };
    };
    let region = view.in_view(size, MARGIN);
    let longest = region.width.max(region.height).max(1);
    let block = (coverage.ceil() as u32).min(max_side / longest).max(1);
    let serves =
        |key: &CutKey| key.holds(view, size) && (block..=block + block / 2).contains(&key.block);
    if held.iter().chain(&in_flight).any(serves) {
        CutPlan::Keep
    } else {
        CutPlan::Make(CutKey { region, block })
    }
}

/// The cut `key` of a picture: `pixels` holds `size` four-byte pixels row
/// by row. Returns the texels and their size, or `None` when the region
/// misses the picture or `pixels` is short.
pub(super) fn enlarge(
    pixels: &[u8],
    size: (u32, u32),
    key: CutKey,
) -> Option<(Vec<u8>, (u32, u32))> {
    const PIXEL: usize = 4;
    let region = key.region.within(size)?;
    let block = key.block as usize;
    let (width, height) = (region.width as usize, region.height as usize);
    let row_bytes = width * block * PIXEL;
    let mut texels = Vec::with_capacity(row_bytes * height * block);
    for row in 0..height {
        let start = ((region.y as usize + row) * size.0 as usize + region.x as usize) * PIXEL;
        let source = pixels.get(start..start + width * PIXEL)?;
        let first = texels.len();
        for pixel in source.as_chunks::<PIXEL>().0 {
            for _ in 0..block {
                texels.extend_from_slice(pixel);
            }
        }
        for _ in 1..block {
            texels.extend_from_within(first..first + row_bytes);
        }
    }
    Some((
        texels,
        (region.width * key.block, region.height * key.block),
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use rstest::rstest;

    const MAX_SIDE: u32 = 16384;

    fn view(zoom: f32, center: (f32, f32)) -> Viewport {
        Viewport {
            zoom,
            center,
            shown: 1.,
        }
    }

    fn region(x: u32, y: u32, width: u32, height: u32) -> Region {
        Region {
            x,
            y,
            width,
            height,
        }
    }

    fn close(a: (f32, f32), b: (f32, f32)) -> bool {
        (a.0 - b.0).abs() < 1e-5 && (a.1 - b.1).abs() < 1e-5
    }

    #[rstest]
    #[case::shrunk_sheet(0.25, 128.)]
    #[case::one_to_one(1., 32.)]
    #[case::enlarged_sprite(8., 4.)]
    #[case::already_past_the_bound(64., 1.)]
    fn the_zoom_ends_where_a_pixel_is_large_enough(#[case] fit: f32, #[case] max: f32) {
        assert_eq!(Viewport::max_zoom(fit), max);
    }

    #[rstest]
    #[case::shrunk_sheet(0.25, 0.1)]
    #[case::one_to_one(1., 0.1)]
    #[case::enlarged_sprite(32., 1. / 32.)]
    fn the_zoom_starts_at_a_tenth_or_at_one_pixel_a_pixel(#[case] fit: f32, #[case] min: f32) {
        assert_eq!(Viewport::min_zoom(fit), min);
    }

    #[rstest]
    #[case::a_step_in(1., STEP, (0.1, 8.), 1.1)]
    #[case::held_at_the_largest(7.9, STEP, (0.1, 8.), 8.)]
    #[case::a_step_out_below_fit(1., 0.5, (0.1, 8.), 0.5)]
    #[case::held_at_the_smallest(0.12, 0.5, (0.1, 8.), 0.1)]
    #[case::in_and_out_again_is_fit(STEP, 1. / STEP, (0.1, 8.), 1.)]
    #[case::out_and_in_again_is_fit(1. / STEP, STEP, (0.1, 8.), 1.)]
    #[case::nothing_to_zoom_in(1., STEP, (0.1, 1.), 1.)]
    #[case::past_a_bound_that_shrank_zooming_in_holds(8., STEP, (0.1, 4.), 8.)]
    #[case::past_a_bound_that_shrank_zooming_out_returns(8., 1. / STEP, (0.1, 4.), 4.)]
    #[case::below_a_bound_that_grew_zooming_out_holds(0.1, 0.5, (0.2, 8.), 0.1)]
    #[case::below_a_bound_that_grew_zooming_in_returns(0.1, STEP, (0.2, 8.), 0.2)]
    fn zoom_steps_stay_within_the_limits(
        #[case] from: f32,
        #[case] factor: f32,
        #[case] limits: (f32, f32),
        #[case] zoom: f32,
    ) {
        let zoomed = view(from, (0.5, 0.5)).zoomed(factor, (0.5, 0.5), limits);
        assert_eq!(zoomed.zoom(), zoom);
    }

    #[rstest]
    #[case::shrunk(0.5, 1., 0.5)]
    #[case::fit(1., 1., 1.)]
    #[case::enlarged(4., 4., 1.)]
    fn below_fit_the_frame_shrinks_and_above_it_the_pictures_grow(
        #[case] zoom: f32,
        #[case] scale: f32,
        #[case] frame: f32,
    ) {
        let view = view(zoom, (0.5, 0.5));
        assert_eq!((view.scale(), view.frame()), (scale, frame));
        assert_eq!(view.is_fit(), zoom == 1.);
    }

    #[test]
    fn a_shrunk_frame_stays_filled_whatever_the_pointer_is_over() {
        let shrunk = view(1., (0.5, 0.5)).zoomed(0.5, (0.9, 0.1), (0.1, 8.));
        assert!(shrunk.is_centered() && !shrunk.overflows());
        assert_eq!(shrunk.moved((0.3, 0.3)), shrunk);
        assert_eq!(
            shrunk.in_view((100, 50), 0.),
            view(1., (0.5, 0.5)).in_view((100, 50), 0.)
        );
    }

    #[rstest]
    #[case::centre((0.5, 0.5))]
    #[case::off_centre((0.3, 0.6))]
    #[case::corner((0.9, 0.1))]
    fn zooming_keeps_the_point_under_the_pointer(#[case] around: (f32, f32)) {
        let before = view(2., (0.5, 0.5));
        let after = before.zoomed(2., around, (0.1, 32.));
        // The picture point under a frame fraction.
        let under = |view: Viewport| {
            (
                view.center.0 + (around.0 - 0.5) / view.zoom,
                view.center.1 + (around.1 - 0.5) / view.zoom,
            )
        };
        assert!(close(under(before), under(after)));
    }

    #[rstest]
    #[case::follows_the_pointer(4., (0.5, 0.5), (0.4, -0.2), (0.4, 0.55))]
    #[case::stops_at_the_left_edge(2., (0.5, 0.5), (0.9, 0.), (0.25, 0.5))]
    #[case::stops_at_the_bottom_edge(2., (0.5, 0.5), (0., -0.9), (0.5, 0.75))]
    #[case::nothing_to_move_at_fit(1., (0.5, 0.5), (0.3, 0.3), (0.5, 0.5))]
    fn a_move_drags_the_pictures_and_keeps_the_frame_covered(
        #[case] zoom: f32,
        #[case] from: (f32, f32),
        #[case] by: (f32, f32),
        #[case] center: (f32, f32),
    ) {
        assert!(close(view(zoom, from).moved(by).center, center));
    }

    #[test]
    fn zooming_out_pulls_the_pictures_back_over_the_frame() {
        let corner = view(4., (0.125, 0.875));
        assert!(close(
            corner.zoomed(0.5, (0.5, 0.5), (0.1, 32.)).center,
            (0.25, 0.75)
        ));
        assert!(corner.fit().is_centered());
    }

    #[test]
    fn each_reset_leaves_the_other_alone() {
        let moved = view(4., (0.2, 0.7));
        assert_eq!(moved.centered(), view(4., (0.5, 0.5)));
        assert!(!moved.is_centered() && moved.centered().is_centered());
        assert!(moved.fit().is_fit());
    }

    #[rstest]
    #[case::wide_sheet_takes_what_the_pane_gives(2., 1024., 1400.)]
    #[case::portrait_opens_whole_under_the_cap(0.75, 1024., 525.)]
    #[case::long_page_fills_the_pane(0.1, 1024., 1200.)]
    #[case::sprite_stops_at_the_largest_zoom(1., 16., 512.)]
    #[case::sprite_strip_stops_there_too(0.1, 8., 256.)]
    fn the_frame_opens_on_the_whole_picture_unless_it_is_a_sliver(
        #[case] ratio: f32,
        #[case] picture_width: f32,
        #[case] widest: f32,
    ) {
        assert_eq!(frame_width(700., ratio, 1200., picture_width), widest);
    }

    #[rstest]
    #[case::follows_the_pointer((0., -1.), (0.5, 0.75))]
    #[case::stops_at_the_bottom_edge((0., -3.), (0.5, 0.875))]
    #[case::no_move_across_at_full_width((0.5, 0.), (0.5, 0.5))]
    fn a_picture_taller_than_the_frame_moves_at_zoom_1(
        #[case] by: (f32, f32),
        #[case] center: (f32, f32),
    ) {
        let tall = Viewport::default().showing(0.25);
        assert!(tall.overflows() && tall.is_fit());
        assert!(close(tall.moved(by).center, center));
    }

    #[test]
    fn a_taller_frame_pulls_the_pictures_back_over_it() {
        let bottom = Viewport::default().showing(0.25).moved((0., -3.));
        assert!(close(bottom.showing(0.5).center, (0.5, 0.75)));
        assert!(!bottom.showing(1.).overflows());
    }

    #[test]
    fn a_capped_frame_sees_its_share_of_the_rows() {
        let tall = Viewport::default().showing(0.25);
        assert_eq!(tall.in_view((100, 40), 0.), region(0, 15, 100, 10));
    }

    #[rstest]
    #[case::whole_picture_at_fit(1., (0.5, 0.5), 0., region(0, 0, 100, 40))]
    #[case::the_middle(2., (0.5, 0.5), 0., region(25, 10, 50, 20))]
    #[case::a_corner(4., (0.125, 0.875), 0., region(0, 30, 25, 10))]
    #[case::whole_pixels_around_a_fraction(8., (0.5, 0.5), 0., region(43, 17, 14, 6))]
    #[case::with_a_margin(4., (0.5, 0.5), 0.25, region(31, 12, 38, 16))]
    #[case::a_margin_ends_at_the_picture(2., (0.25, 0.25), 0.25, region(0, 0, 63, 25))]
    fn the_region_in_view_follows_zoom_and_centre(
        #[case] zoom: f32,
        #[case] center: (f32, f32),
        #[case] margin: f32,
        #[case] seen: Region,
    ) {
        assert_eq!(view(zoom, center).in_view((100, 40), margin), seen);
    }

    #[rstest]
    #[case::shrunk(0.25, "25%")]
    #[case::one_to_one(1., "100%")]
    #[case::rounded(2.749, "275%")]
    #[case::deep(32., "3200%")]
    fn the_label_is_the_real_scale(#[case] scale: f32, #[case] label: &str) {
        assert_eq!(scale_label(scale), label);
    }

    #[rstest]
    #[case::inside(region(2, 2, 4, 4), true)]
    #[case::itself(region(0, 0, 10, 10), true)]
    #[case::past_the_right(region(8, 0, 4, 4), false)]
    #[case::past_the_bottom(region(0, 8, 4, 4), false)]
    fn a_region_contains_what_lies_inside(#[case] other: Region, #[case] inside: bool) {
        assert_eq!(region(0, 0, 10, 10).contains(other), inside);
    }

    #[rstest]
    #[case::all_inside(region(1, 1, 4, 4), Some(region(1, 1, 4, 4)))]
    #[case::cut_by_the_edges(region(6, 2, 8, 8), Some(region(6, 2, 2, 3)))]
    #[case::right_of_the_picture(region(8, 0, 4, 4), None)]
    #[case::below_the_picture(region(0, 5, 4, 4), None)]
    fn a_smaller_picture_holds_part_of_a_region(
        #[case] wanted: Region,
        #[case] part: Option<Region>,
    ) {
        assert_eq!(wanted.within((8, 5)), part);
    }

    /// A frame showing the middle of a 100 x 40 box at zoom 2.
    const SEEN: Viewport = Viewport {
        zoom: 2.,
        center: (0.5, 0.5),
        shown: 1.,
    };

    fn key(region: Region, block: u32) -> CutKey {
        CutKey { region, block }
    }

    #[rstest]
    #[case::smoothed_and_nothing_held(Some(1.5), None, None, CutPlan::Keep)]
    #[case::never_squares(None, None, None, CutPlan::Keep)]
    #[case::back_to_smoothed(Some(1.5), Some(key(region(0, 0, 100, 40), 4)), None, CutPlan::Drop)]
    #[case::smoothed_with_a_cut_on_its_way(
        Some(1.5),
        None,
        Some(key(region(0, 0, 100, 40), 4)),
        CutPlan::Drop
    )]
    #[case::first_squares(Some(3.2), None, None, CutPlan::Make(key(region(12, 5, 76, 30), 4)))]
    #[case::held_cut_serves(Some(3.2), Some(key(region(20, 5, 60, 30), 4)), None, CutPlan::Keep)]
    #[case::larger_blocks_serve(
        Some(3.2),
        Some(key(region(20, 5, 60, 30), 6)),
        None,
        CutPlan::Keep
    )]
    #[case::cut_on_its_way_serves(
        Some(3.2),
        None,
        Some(key(region(20, 5, 60, 30), 4)),
        CutPlan::Keep
    )]
    #[case::blocks_too_small(
        Some(3.2),
        Some(key(region(20, 5, 60, 30), 3)),
        None,
        CutPlan::Make(key(region(12, 5, 76, 30), 4))
    )]
    #[case::blocks_too_large(
        Some(3.2),
        Some(key(region(20, 5, 60, 30), 7)),
        None,
        CutPlan::Make(key(region(12, 5, 76, 30), 4))
    )]
    #[case::moved_out_of_the_cut(
        Some(3.2),
        Some(key(region(30, 5, 60, 30), 4)),
        None,
        CutPlan::Make(key(region(12, 5, 76, 30), 4))
    )]
    fn a_cut_is_made_when_none_serves_the_view(
        #[case] coverage: Option<f32>,
        #[case] held: Option<CutKey>,
        #[case] in_flight: Option<CutKey>,
        #[case] plan: CutPlan,
    ) {
        assert_eq!(
            plan_cut(SEEN, (100, 40), coverage, MAX_SIDE, held, in_flight),
            plan
        );
    }

    #[test]
    fn blocks_shrink_to_keep_the_texture_within_its_longest_side() {
        let plan = plan_cut(SEEN, (100, 40), Some(30.), 200, None, None);
        assert_eq!(plan, CutPlan::Make(key(region(12, 5, 76, 30), 2)));
    }

    /// A 3 x 2 picture whose pixels are numbered row by row.
    fn numbered() -> Vec<u8> {
        (0..6u8).flat_map(|pixel| [pixel; 4]).collect()
    }

    fn pixels(texels: &[u8]) -> Vec<u8> {
        texels
            .as_chunks::<4>()
            .0
            .iter()
            .map(|pixel| pixel[0])
            .collect()
    }

    #[test]
    fn every_pixel_becomes_a_square() {
        let (texels, size) = enlarge(&numbered(), (3, 2), key(region(1, 0, 2, 2), 2)).unwrap();
        assert_eq!(size, (4, 4));
        assert_eq!(
            pixels(&texels),
            [1, 1, 2, 2, 1, 1, 2, 2, 4, 4, 5, 5, 4, 4, 5, 5]
        );
    }

    #[rstest]
    #[case::the_part_the_picture_has(region(2, 1, 5, 5), Some((1, 1)))]
    #[case::beside_the_picture(region(3, 0, 2, 2), None)]
    fn a_cut_ends_where_the_picture_ends(#[case] wanted: Region, #[case] size: Option<(u32, u32)>) {
        let cut = enlarge(&numbered(), (3, 2), key(wanted, 1));
        assert_eq!(cut.map(|(_, size)| size), size);
    }

    #[test]
    fn short_pixel_data_gives_no_cut() {
        assert_eq!(enlarge(&[0; 8], (3, 2), key(region(0, 0, 3, 2), 1)), None);
    }
}
