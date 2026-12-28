use super::tokens::{TextStyle, Weight};
use ab_glyph::{point, Font, FontRef, OutlinedGlyph, PxScale, ScaleFont};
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

/// Places each letter from `x` on the baseline `y` and returns where the text ends.
pub fn layout(text: &str, style: TextStyle, scale: f32, x: f32, y: f32, mut draw: impl FnMut(OutlinedGlyph)) -> f32 {
    let font = font(style.weight);
    let size = style.size * scale;
    let scaled = font.as_scaled(px_scale(font, size));
    text.chars().fold(x, |pen, letter| {
        let id = scaled.glyph_id(letter);
        let glyph = id.with_scale_and_position(scaled.scale(), point(pen, y));
        if let Some(outline) = font.outline_glyph(glyph) {
            draw(outline);
        }
        pen + scaled.h_advance(id) + style.tracking * size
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
