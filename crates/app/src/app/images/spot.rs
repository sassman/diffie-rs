//! The heat map of where two pictures differ: a texture to lay over them,
//! the theme's plain field where nothing changed and warmer the more a
//! pixel changed. Pixel by pixel, with no halo to point at a lone change:
//! around the edges of changed text it buried the map, and zooming in
//! finds the pixel. Byte arithmetic only, so all of it is
//! tested without a window.

const PIXEL: usize = 4;

/// The glow of the largest change, as the texture's bytes: blue, green,
/// red, alpha. One hue for every change: a second one for the small ones
/// read as the pictures' own colours showing through.
const FULL: [u8; PIXEL] = [30, 40, 255, 255];

/// Where nothing changed, in a dark and in a light theme. Opaque: the
/// pictures under the map would read as differences themselves.
const DARK: [u8; PIXEL] = [0, 0, 0, 255];
const LIGHT: [u8; PIXEL] = [255, 255, 255, 255];

pub(super) struct Mask {
    pub(super) texels: Vec<u8>,
    pub(super) size: (u32, u32),
    /// Whether any pixel differs.
    pub(super) found: bool,
}

/// The colour of a changed pixel on `field`: `delta` is its largest
/// difference in one channel, alpha included, and never 0. Only how much
/// a pixel changed counts, not what colour it had: the smaller the change
/// the more of the field shows through the glow - by the root of the
/// change, not the change itself, which would leave all but the largest
/// ones too dim to see. A change of a step or two stays close to the
/// field: it is the noise of a re-encoded picture far more often than an
/// edit.
fn heat(delta: u8, field: [u8; PIXEL]) -> [u8; PIXEL] {
    let strength = (f32::from(delta) / 255.).sqrt();
    std::array::from_fn(|channel| {
        let (field, full) = (f32::from(field[channel]), f32::from(FULL[channel]));
        (field + (full - field) * strength).round() as u8
    })
}

/// The map over the box that holds both pictures, anchored top left, on a
/// black field when `dark` and a white one otherwise. `old` and `new` hold
/// four-byte pixels row by row. A picture has nothing outside its own
/// size, which is the same as transparent there. A box of more than
/// `limit` pixels gets a coarser map, one pixel for a square of the box's,
/// as warm as the square's largest change: it only has to point at the
/// place. `None` for pictures without area or short pixel data.
pub(super) fn mask(
    old: &[u8],
    old_size: (u32, u32),
    new: &[u8],
    new_size: (u32, u32),
    limit: usize,
    dark: bool,
) -> Option<Mask> {
    let size = |size: (u32, u32)| (size.0 as usize, size.1 as usize);
    let (old_size, new_size) = (size(old_size), size(new_size));
    let holds = |pixels: &[u8], size: (usize, usize)| pixels.len() >= size.0 * size.1 * PIXEL;
    let (width, height) = (old_size.0.max(new_size.0), old_size.1.max(new_size.1));
    if width == 0 || height == 0 || !holds(old, old_size) || !holds(new, new_size) {
        return None;
    }

    let mut block = 1;
    while width.div_ceil(block) * height.div_ceil(block) > limit.max(1) {
        block += 1;
    }
    let (across, down) = (width.div_ceil(block), height.div_ceil(block));

    // Every invisible pixel is the same pixel, whatever colour it hides.
    let pixel = |pixels: &[u8], size: (usize, usize), x: usize, y: usize| {
        let at = (y * size.0 + x) * PIXEL;
        match x < size.0 && y < size.1 {
            true if pixels[at + 3] != 0 => {
                [pixels[at], pixels[at + 1], pixels[at + 2], pixels[at + 3]]
            }
            _ => [0; PIXEL],
        }
    };
    let mut deltas = vec![0u8; across * down];
    for y in 0..height {
        for x in 0..width {
            let (old, new) = (pixel(old, old_size, x, y), pixel(new, new_size, x, y));
            let delta = old
                .iter()
                .zip(new)
                .map(|(old, new)| old.abs_diff(new))
                .max();
            let cell = &mut deltas[(y / block) * across + x / block];
            *cell = (*cell).max(delta.unwrap_or(0));
        }
    }

    let field = if dark { DARK } else { LIGHT };
    let texels = deltas
        .iter()
        .flat_map(|delta| match delta {
            0 => field,
            delta => heat(*delta, field),
        })
        .collect();
    Some(Mask {
        texels,
        size: (across as u32, down as u32),
        found: deltas.iter().any(|delta| *delta > 0),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use rstest::rstest;

    const LIMIT: usize = 1 << 20;
    const INK: [u8; PIXEL] = [10, 20, 30, 255];
    /// As far from `INK` as a channel goes.
    const OTHER: [u8; PIXEL] = [10, 20, 30, 0];

    /// A picture of `size` in one colour, with `other` at the given pixels.
    fn picture(
        size: (u32, u32),
        fill: [u8; PIXEL],
        other: [u8; PIXEL],
        at: &[(u32, u32)],
    ) -> Vec<u8> {
        let mut pixels = fill.repeat((size.0 * size.1) as usize);
        for (x, y) in at {
            let at = ((y * size.0 + x) as usize) * PIXEL;
            pixels[at..at + PIXEL].copy_from_slice(&other);
        }
        pixels
    }

    fn texel(mask: &Mask, x: u32, y: u32) -> [u8; PIXEL] {
        let at = ((y * mask.size.0 + x) as usize) * PIXEL;
        mask.texels[at..at + PIXEL].try_into().unwrap()
    }

    #[rstest]
    #[case::dark(true, DARK)]
    #[case::light(false, LIGHT)]
    fn equal_pictures_leave_the_plain_field(#[case] dark: bool, #[case] field: [u8; PIXEL]) {
        let sheet = picture((8, 4), INK, OTHER, &[(3, 1)]);
        let mask = mask(&sheet, (8, 4), &sheet, (8, 4), LIMIT, dark).unwrap();
        assert!(!mask.found);
        assert!(mask.texels.chunks(PIXEL).all(|texel| texel == field));
    }

    #[rstest]
    #[case::the_changed_pixel(5, 5, FULL)]
    #[case::beside_it(6, 5, DARK)]
    #[case::across_the_corner(4, 4, DARK)]
    #[case::far_off(0, 9, DARK)]
    fn only_the_changed_pixel_is_marked(
        #[case] x: u32,
        #[case] y: u32,
        #[case] texel_there: [u8; PIXEL],
    ) {
        let size = (10, 10);
        let old = picture(size, INK, OTHER, &[]);
        let new = picture(size, INK, OTHER, &[(5, 5)]);
        let mask = mask(&old, size, &new, size, LIMIT, true).unwrap();
        assert!(mask.found && mask.size == size);
        assert_eq!(texel(&mask, x, y), texel_there);
    }

    #[rstest]
    #[case::one_step([10, 21, 30, 255], heat(1, LIGHT))]
    #[case::one_step_of_alpha([10, 20, 30, 254], heat(1, LIGHT))]
    #[case::half_way([10, 20, 158, 255], heat(128, LIGHT))]
    #[case::all_the_way([10, 20, 30, 0], FULL)]
    #[case::the_largest_channel_counts([11, 20, 158, 255], heat(128, LIGHT))]
    fn a_pixel_is_as_warm_as_its_largest_change(
        #[case] other: [u8; PIXEL],
        #[case] texel_there: [u8; PIXEL],
    ) {
        let size = (3, 3);
        let old = picture(size, INK, other, &[]);
        let new = picture(size, INK, other, &[(1, 1)]);
        let mask = mask(&old, size, &new, size, LIMIT, false).unwrap();
        assert_eq!(texel(&mask, 1, 1), texel_there);
    }

    #[rstest]
    #[case::dark(DARK)]
    #[case::light(LIGHT)]
    fn the_heat_grows_out_of_the_field(#[case] field: [u8; PIXEL]) {
        // How far a colour is from the field, over its channels.
        let off = |colour: [u8; PIXEL]| -> u32 {
            (colour.iter().zip(field))
                .map(|(colour, field)| u32::from(colour.abs_diff(field)))
                .sum()
        };
        assert_eq!(heat(255, field), FULL);
        // A single step shows, but as a trace of what a full change is.
        assert!(off(heat(1, field)) > 0 && off(heat(1, field)) * 8 < off(FULL));
        assert!((1..255).all(|delta| off(heat(delta, field)) <= off(heat(delta + 1, field))));
    }

    #[rstest]
    #[case::painted_where_the_other_ends(INK, true)]
    #[case::invisible_where_the_other_ends([9, 9, 9, 0], false)]
    fn a_larger_picture_differs_where_it_shows_something(
        #[case] fill: [u8; PIXEL],
        #[case] found: bool,
    ) {
        let (old, new) = (
            picture((2, 2), fill, OTHER, &[]),
            picture((6, 2), fill, OTHER, &[]),
        );
        let mask = mask(&old, (2, 2), &new, (6, 2), LIMIT, true).unwrap();
        assert_eq!(mask.size, (6, 2));
        assert_eq!(mask.found, found);
        assert_eq!(texel(&mask, 5, 0) == FULL, found);
        assert_ne!(texel(&mask, 0, 0), FULL);
    }

    #[test]
    fn a_box_past_the_limit_gets_a_coarser_map_of_the_largest_changes() {
        let size = (100, 60);
        let old = picture(size, INK, OTHER, &[]);
        let mut new = picture(size, INK, OTHER, &[(99, 59)]);
        // A fainter change in the same square.
        new[(58 * 100 + 98) * PIXEL] += 1;
        let mask = mask(&old, size, &new, size, 1500, true).unwrap();
        assert_eq!(mask.size, (50, 30));
        assert_eq!(texel(&mask, 49, 29), FULL);
        assert_eq!(texel(&mask, 0, 0), DARK);
    }

    #[rstest]
    #[case::no_area((0, 4), 0)]
    #[case::short_pixel_data((4, 4), 8)]
    fn pictures_that_cannot_be_compared_give_no_mask(
        #[case] size: (u32, u32),
        #[case] bytes: usize,
    ) {
        let pixels = vec![0; bytes];
        assert!(mask(&pixels, size, &pixels, size, LIMIT, true).is_none());
    }
}
