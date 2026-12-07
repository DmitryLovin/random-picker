//! Renders an event's result as a 1200×630 PNG: the image link previews show
//! (Telegram, Slack, Discord, …) through the page's `og:image` tag.

use ab_glyph::FontRef;

use crate::spin_gif::{Canvas, FONT_BYTES, Rgb, fit};

pub struct CardInput<'a> {
    /// Small line at the top: the template name.
    pub template: &'a str,
    /// Big heading: the label, or the template name when there is none.
    pub title: &'a str,
    pub winner: &'a str,
}

const W: usize = 1200;
const H: usize = 630;
const PANEL_X: usize = 80;
const PANEL_Y: usize = 356;
const PANEL_W: usize = W - 2 * PANEL_X;
const PANEL_H: usize = 196;

const PAPER: Rgb = [250, 248, 244];
const REEL: Rgb = [246, 243, 238];
const PANEL_EDGE: Rgb = [232, 228, 221];
const ACCENT: Rgb = [232, 145, 44];
const ACCENT_DARK: Rgb = [181, 101, 29];
const INK: Rgb = [27, 26, 23];

pub fn render(input: &CardInput) -> Result<Vec<u8>, String> {
    let font = FontRef::try_from_slice(FONT_BYTES).map_err(|e| e.to_string())?;
    let mut c = Canvas::new(W, H);
    let full = c.full();
    let cx = W as f32 / 2.0;

    c.rect(0, 0, W, H, PAPER);
    // dot grid across the top, fading downwards (as on the site)
    for y in (11..300).step_by(22) {
        let fade = 1.0 - y as f32 / 300.0;
        for x in (11..W).step_by(22) {
            c.disc(x as f32, y as f32, 1.2, INK, 0.10 * fade);
        }
    }

    // brand: orange dot with a soft ring, then "whosnext"
    c.disc(92.0, 78.0, 15.0, ACCENT, 0.18);
    c.disc(92.0, 78.0, 9.0, ACCENT, 1.0);
    let brand_w = Canvas::text_width(&font, 34.0, "whosnext", -0.5);
    c.text(
        &font,
        34.0,
        "whosnext",
        116.0 + brand_w / 2.0,
        78.0,
        INK,
        -0.5,
        full,
    );

    // template name, then the title
    let max_w = (W - 160) as f32;
    let (tpl, size) = fit(
        &font,
        &input.template.to_uppercase(),
        max_w,
        24.0,
        16.0,
        5.0,
    );
    c.text(&font, size, &tpl, cx, 200.0, ACCENT_DARK, 5.0, full);
    let (title, size) = fit(&font, input.title, max_w, 64.0, 34.0, -1.0);
    c.text(&font, size, &title, cx, 272.0, INK, -1.0, full);

    // winner panel, like the winning row of the reel on the event page
    rounded_rect(
        &mut c,
        PANEL_X - 1,
        PANEL_Y - 1,
        PANEL_W + 2,
        PANEL_H + 2,
        25.0,
        PANEL_EDGE,
    );
    rounded_rect(&mut c, PANEL_X, PANEL_Y, PANEL_W, PANEL_H, 24.0, REEL);
    pointer(&mut c, PANEL_X as f32, (PANEL_Y + PANEL_H / 2) as f32, 1.0);
    pointer(
        &mut c,
        (PANEL_X + PANEL_W) as f32,
        (PANEL_Y + PANEL_H / 2) as f32,
        -1.0,
    );
    c.text(
        &font,
        20.0,
        "WINNER",
        cx,
        (PANEL_Y + 62) as f32,
        ACCENT_DARK,
        9.0,
        full,
    );
    let (winner, size) = fit(
        &font,
        input.winner,
        (PANEL_W - 140) as f32,
        76.0,
        34.0,
        -1.5,
    );
    c.text(
        &font,
        size,
        &winner,
        cx,
        (PANEL_Y + 122) as f32,
        INK,
        -1.5,
        full,
    );

    // accent strip along the bottom edge
    c.rect(0, H - 10, W, 10, ACCENT);

    encode_png(&c)
}

/// Filled rectangle with rounded corners of radius `r`.
fn rounded_rect(c: &mut Canvas, x: usize, y: usize, w: usize, h: usize, r: f32, col: Rgb) {
    let ri = r as usize;
    c.rect(x + ri, y, w - 2 * ri, h, col);
    c.rect(x, y + ri, w, h - 2 * ri, col);
    for (px, py) in [
        (x as f32 + r, y as f32 + r),
        ((x + w) as f32 - r, y as f32 + r),
        (x as f32 + r, (y + h) as f32 - r),
        ((x + w) as f32 - r, (y + h) as f32 - r),
    ] {
        c.disc(px, py, r, col, 1.0);
    }
}

/// Orange triangle on the panel edge pointing inwards (`dir` 1 = right, -1 = left).
fn pointer(c: &mut Canvas, x: f32, cy: f32, dir: f32) {
    let (len, half) = (18.0_f32, 13.0_f32);
    let full = c.full();
    for dy in -(half as i32)..=(half as i32) {
        let reach = len * (1.0 - dy.unsigned_abs() as f32 / half);
        for i in 0..reach.ceil() as i32 {
            let cov = (reach - i as f32).clamp(0.0, 1.0);
            c.blend(
                (x + dir * i as f32) as i32 - (dir < 0.0) as i32,
                (cy as i32) + dy,
                ACCENT,
                cov,
                full,
            );
        }
    }
}

fn encode_png(c: &Canvas) -> Result<Vec<u8>, String> {
    let mut out = Vec::new();
    let mut enc = png::Encoder::new(&mut out, c.w as u32, c.h as u32);
    enc.set_color(png::ColorType::Rgb);
    enc.set_depth(png::BitDepth::Eight);
    enc.set_compression(png::Compression::High);
    let mut writer = enc.write_header().map_err(|e| e.to_string())?;
    let data: Vec<u8> = c.px.iter().flatten().copied().collect();
    writer.write_image_data(&data).map_err(|e| e.to_string())?;
    writer.finish().map_err(|e| e.to_string())?;
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn renders_png() {
        let cases = [
            (
                "basic",
                "Friday cake",
                "Who brings cake this Friday",
                "@Alice Smith",
            ),
            ("cyrillic", "Дежурства", "Кто моет посуду", "Вера"),
            (
                "long",
                "Some template",
                "A very long label that will certainly not fit on one line of this card at all",
                "@Someone With An Extraordinarily Long Display Name Indeed",
            ),
            ("emoji", "Pizza night 🍕", "Pizza night 🍕", "Sushi"),
        ];
        for (tag, template, title, winner) in cases {
            let png = render(&CardInput {
                template,
                title,
                winner,
            })
            .unwrap_or_else(|e| panic!("{tag}: {e}"));
            assert_eq!(&png[..8], b"\x89PNG\r\n\x1a\n", "{tag}");
            if let Ok(dir) = std::env::var("CARD_OUT") {
                std::fs::write(format!("{dir}/{tag}.png"), &png).unwrap();
            }
        }
    }
}
