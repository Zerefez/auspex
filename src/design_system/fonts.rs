use super::tokens::{TextStyle, Weight};
use ab_glyph::{point, Font, FontRef, Glyph, PxScale, ScaleFont};
use std::cell::RefCell;
use std::collections::HashMap;
use std::sync::LazyLock;

static FONTS: LazyLock<[FontRef<'static>; 3]> = LazyLock::new(|| {
    let load = |bytes| FontRef::try_from_slice(bytes).expect("the built-in font is valid");
    [
        load(include_bytes!("../../assets/Geist-Regular.ttf")),
        load(include_bytes!("../../assets/Geist-Medium.ttf")),
        load(include_bytes!("../../assets/Geist-SemiBold.ttf")),
    ]
});

fn font(weight: Weight) -> &'static FontRef<'static> {
    &FONTS[weight as usize]
}

/// ab_glyph measures a font from ascent to descent; designs use the em size.
fn px_scale(font: &FontRef<'_>, size: f32) -> PxScale {
    PxScale::from(size * font.height_unscaled() / font.units_per_em().unwrap_or(1000.0))
}

/// A letter in pixels. Most letters look the same in the next picture, and turning their
/// curves into pixels is the most work in drawing text.
#[derive(Default)]
struct Stamp {
    /// From where the letter begins to the corner of its pixels.
    corner: (i32, i32),
    width: usize,
    /// How much of each pixel the letter covers, row by row.
    covers: Vec<f32>,
}

impl Stamp {
    /// Empty for a space.
    fn new(font: &FontRef<'_>, glyph: Glyph) -> Self {
        let Some(outline) = font.outline_glyph(glyph) else { return Stamp::default() };
        let bounds = outline.px_bounds();
        let (width, height) = (bounds.width() as usize, bounds.height() as usize);
        let mut covers = vec![0.0; width * height];
        outline.draw(|x, y, cover| covers[y as usize * width + x as usize] = cover);
        Stamp { corner: (bounds.min.x as i32, bounds.min.y as i32), width, covers }
    }
}

/// What a stamp depends on: the font, the letter, its size, and where between two pixels it
/// begins.
type Look = (usize, u16, u32, u32);

#[derive(Default)]
struct Stamps {
    all: HashMap<Look, Stamp>,
    /// About how much memory they take.
    bytes: usize,
}

impl Stamps {
    /// Enough for a whole page on a display at 400 %. At 150 % a page takes a third of it.
    const MOST_BYTES: usize = 1_500_000;

    fn get(&mut self, look: Look, make: impl FnOnce() -> Stamp) -> &Stamp {
        if self.bytes > Self::MOST_BYTES {
            *self = Self::default();
        }
        self.all.entry(look).or_insert_with(|| {
            let stamp = make();
            self.bytes += size_of::<(Look, Stamp)>() + size_of_val(&stamp.covers[..]);
            stamp
        })
    }
}

thread_local! {
    static STAMPS: RefCell<Stamps> = RefCell::default();
}

/// Frees the memory for the letters that were drawn so far.
pub fn forget_stamps() {
    STAMPS.take();
}

/// Draws each letter from `x` on the baseline `y`, a whole pixel, and returns where the text
/// ends. `draw` gets the place of each pixel and how much of it is covered.
pub fn layout(text: &str, style: TextStyle, scale: f32, x: f32, y: i32, mut draw: impl FnMut(i32, i32, f32)) -> f32 {
    let font = font(style.weight);
    let size = style.size * scale;
    let scaled = font.as_scaled(px_scale(font, size));
    STAMPS.with_borrow_mut(|stamps| {
        text.chars().fold(x, |pen, letter| {
            let id = scaled.glyph_id(letter);
            let look = (style.weight as usize, id.0, size.to_bits(), pen.fract().to_bits());
            let glyph = id.with_scale_and_position(scaled.scale(), point(pen.fract(), 0.0));
            let stamp = stamps.get(look, || Stamp::new(font, glyph));
            let (left, top) = (pen.trunc() as i32 + stamp.corner.0, y + stamp.corner.1);
            for (row, covers) in (top..).zip(stamp.covers.chunks(stamp.width.max(1))) {
                (left..).zip(covers).for_each(|(column, cover)| draw(column, row, *cover));
            }
            pen + scaled.h_advance(id) + style.tracking * size
        })
    })
}

pub fn width(text: &str, style: TextStyle) -> f32 {
    let font = font(style.weight);
    let scaled = font.as_scaled(px_scale(font, style.size));
    text.chars().map(|c| scaled.h_advance(scaled.glyph_id(c)) + style.tracking * style.size).sum()
}

/// Whether there is a shape for every letter. The built-in fonts only have the usual ones.
pub fn has_all(text: &str) -> bool {
    text.chars().all(|letter| font(Weight::Regular).glyph_id(letter).0 != 0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn kept_letters_stay_within_their_memory() {
        let mut stamps = Stamps::default();
        for place in 0..1000 {
            let make = || Stamp { covers: vec![1.0; 10_000], ..Default::default() };
            assert_eq!(stamps.get((0, 0, 0, place), make).covers.len(), 10_000);
            assert!(stamps.bytes < Stamps::MOST_BYTES + 50_000);
        }
        let bytes = stamps.bytes;
        stamps.get((0, 0, 0, 999), || unreachable!("it is kept"));
        assert_eq!(stamps.bytes, bytes);
    }
}
