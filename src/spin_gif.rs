//! Renders an event as an animated spinning-reel GIF, styled like the event page.
//!
//! The animation is deterministic: the reel order is seeded from the event id,
//! so the same event always gives the same GIF.

use ab_glyph::{Font, FontRef, PxScale, ScaleFont, point};
use color_quant::NeuQuant;
use gif::{DisposalMethod, Encoder, Frame, Repeat};
use uuid::Uuid;

pub(crate) static FONT_BYTES: &[u8] = include_bytes!("../assets/fonts/DejaVuSans-Bold.ttf");

pub struct SpinInput<'a> {
    pub id: Uuid,
    /// Big heading: the label, or the template name when there is none.
    pub title: &'a str,
    /// Small line under the heading (template name when a label is shown).
    pub subtitle: Option<&'a str>,
    pub participants: &'a [String],
    pub winner: &'a str,
}

// ---------- layout ----------

const W: usize = 480;
const H: usize = 330;
const BORDER: usize = 5;
const REEL_X: usize = 26;
const REEL_Y: usize = 82;
const REEL_W: usize = W - 2 * REEL_X;
const ROW_H: usize = 56;
const REEL_H: usize = ROW_H * 3;
const FRAME_PAD: usize = 2; // accent frame around the reel

const SPIN_FRAMES: usize = 60;
const SPIN_DELAY_CS: u16 = 5; // 60 × 50 ms = 3 s
const HOLD_DELAY_CS: u16 = 400; // result stays 4 s, then the GIF loops

pub(crate) type Rgb = [u8; 3];
// Flat background: a gradient this light bands visibly in a 256-colour GIF.
const BG: Rgb = [250, 248, 244]; // paper
const ACCENT: Rgb = [232, 145, 44]; // #e8912c
const ACCENT_DARK: Rgb = [181, 101, 29]; // #b5651d
const INK: Rgb = [27, 26, 23]; // #1b1a17
const MUTED: Rgb = [107, 102, 93]; // #6b665d
const REEL_BG: Rgb = [246, 243, 238]; // reel
const TEXT_DIM: Rgb = [168, 162, 154]; // faint

// ---------- tiny RGB canvas ----------

#[derive(Clone)]
pub(crate) struct Canvas {
    pub(crate) w: usize,
    pub(crate) h: usize,
    pub(crate) px: Vec<Rgb>,
}

#[derive(Clone, Copy)]
pub(crate) struct Clip {
    pub(crate) x0: i32,
    pub(crate) y0: i32,
    pub(crate) x1: i32,
    pub(crate) y1: i32,
}

const FULL: Clip = Clip {
    x0: 0,
    y0: 0,
    x1: W as i32,
    y1: H as i32,
};
const REEL_CLIP: Clip = Clip {
    x0: REEL_X as i32,
    y0: REEL_Y as i32,
    x1: (REEL_X + REEL_W) as i32,
    y1: (REEL_Y + REEL_H) as i32,
};

pub(crate) fn mix(a: Rgb, b: Rgb, t: f32) -> Rgb {
    let t = t.clamp(0.0, 1.0);
    [0, 1, 2].map(|i| (a[i] as f32 + (b[i] as f32 - a[i] as f32) * t).round() as u8)
}

impl Canvas {
    pub(crate) fn new(w: usize, h: usize) -> Self {
        Canvas {
            w,
            h,
            px: vec![[0; 3]; w * h],
        }
    }

    /// The whole canvas as a clip rectangle.
    pub(crate) fn full(&self) -> Clip {
        Clip {
            x0: 0,
            y0: 0,
            x1: self.w as i32,
            y1: self.h as i32,
        }
    }

    pub(crate) fn rect(&mut self, x: usize, y: usize, w: usize, h: usize, c: Rgb) {
        let (cw, ch) = (self.w, self.h);
        for yy in y..(y + h).min(ch) {
            self.px[yy * cw + x..yy * cw + (x + w).min(cw)].fill(c);
        }
    }

    pub(crate) fn blend(&mut self, x: i32, y: i32, c: Rgb, a: f32, clip: Clip) {
        if x < clip.x0.max(0)
            || y < clip.y0.max(0)
            || x >= clip.x1.min(self.w as i32)
            || y >= clip.y1.min(self.h as i32)
        {
            return;
        }
        let p = &mut self.px[y as usize * self.w + x as usize];
        *p = mix(*p, c, a);
    }

    /// Anti-aliased filled circle.
    pub(crate) fn disc(&mut self, cx: f32, cy: f32, r: f32, c: Rgb, alpha: f32) {
        let clip = self.full();
        for y in (cy - r - 1.0).floor() as i32..=(cy + r + 1.0).ceil() as i32 {
            for x in (cx - r - 1.0).floor() as i32..=(cx + r + 1.0).ceil() as i32 {
                let d = ((x as f32 + 0.5 - cx).powi(2) + (y as f32 + 0.5 - cy).powi(2)).sqrt();
                let cov = (r + 0.5 - d).clamp(0.0, 1.0);
                if cov > 0.0 {
                    self.blend(x, y, c, cov * alpha, clip);
                }
            }
        }
    }

    pub(crate) fn text_width(font: &FontRef, size: f32, s: &str, spacing: f32) -> f32 {
        let f = font.as_scaled(PxScale::from(size));
        let mut w = 0.0;
        let mut prev = None;
        for ch in s.chars() {
            let id = f.glyph_id(ch);
            if let Some(p) = prev {
                w += f.kern(p, id);
            }
            w += f.h_advance(id) + spacing;
            prev = Some(id);
        }
        (w - spacing).max(0.0)
    }

    /// Draws `s` centred on (cx, cy).
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn text(
        &mut self,
        font: &FontRef,
        size: f32,
        s: &str,
        cx: f32,
        cy: f32,
        c: Rgb,
        spacing: f32,
        clip: Clip,
    ) {
        let scale = PxScale::from(size);
        let f = font.as_scaled(scale);
        let width = Self::text_width(font, size, s, spacing);
        let baseline = cy + (f.ascent() + f.descent()) / 2.0;
        let mut x = cx - width / 2.0;
        let mut prev = None;
        for ch in s.chars() {
            let id = f.glyph_id(ch);
            if let Some(p) = prev {
                x += f.kern(p, id);
            }
            let glyph = id.with_scale_and_position(scale, point(x, baseline));
            if let Some(outline) = font.outline_glyph(glyph) {
                let b = outline.px_bounds();
                outline.draw(|gx, gy, cov| {
                    self.blend(
                        b.min.x as i32 + gx as i32,
                        b.min.y as i32 + gy as i32,
                        c,
                        cov,
                        clip,
                    );
                });
            }
            x += f.h_advance(id) + spacing;
            prev = Some(id);
        }
    }
}

/// Drops characters the font can't draw (emoji, mostly) and the spaces they leave behind.
fn drawable(font: &FontRef, s: &str) -> String {
    let kept: String = s
        .chars()
        .filter(|&c| c.is_whitespace() || font.glyph_id(c).0 != 0)
        .collect();
    kept.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Largest font size (down to `min`) at which `s` fits, shortening it with "…" if needed.
pub(crate) fn fit(
    font: &FontRef,
    s: &str,
    max_w: f32,
    size: f32,
    min: f32,
    spacing: f32,
) -> (String, f32) {
    let s = &drawable(font, s);
    let mut sz = size;
    while sz > min && Canvas::text_width(font, sz, s, spacing) > max_w {
        sz -= 1.0;
    }
    if Canvas::text_width(font, sz, s, spacing) <= max_w {
        return (s.to_owned(), sz);
    }
    let mut chars: Vec<char> = s.chars().collect();
    while !chars.is_empty() {
        chars.pop();
        let t = format!("{}…", chars.iter().collect::<String>().trim_end());
        if Canvas::text_width(font, sz, &t, spacing) <= max_w {
            return (t, sz);
        }
    }
    ("…".into(), sz)
}

// ---------- deterministic shuffle ----------

struct SplitMix(u64);
impl SplitMix {
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }
    fn below(&mut self, n: usize) -> usize {
        (self.next() % n as u64) as usize
    }
}

/// Reel contents: shuffled rounds of participants, then the winner, then one more.
fn strip(input: &SpinInput) -> (Vec<String>, usize) {
    let (hi, lo) = input.id.as_u64_pair();
    let mut rng = SplitMix(hi ^ lo.rotate_left(17));
    let people = input.participants;
    let mut items = Vec::new();
    while items.len() < 24.max(people.len() * 3) {
        let mut round: Vec<&String> = people.iter().collect();
        for i in (1..round.len()).rev() {
            round.swap(i, rng.below(i + 1));
        }
        // no name twice in a row where two rounds meet
        if round.len() > 1 && items.last() == Some(round[0]) {
            round.swap(0, 1);
        }
        items.extend(round.into_iter().cloned());
    }
    // the row above the winner: not the winner either
    if people.len() > 1 && items.last().map(String::as_str) == Some(input.winner) {
        items.pop();
    }
    let winner_idx = items.len();
    items.push(input.winner.to_owned());
    // the row under the winner: someone else, when there is anyone else
    let others: Vec<&String> = people.iter().filter(|p| *p != input.winner).collect();
    let after = if others.is_empty() {
        input.winner.to_owned()
    } else {
        others[rng.below(others.len())].clone()
    };
    items.push(after);
    (items, winner_idx)
}

// ---------- drawing ----------

struct Scene<'a> {
    font: FontRef<'static>,
    input: &'a SpinInput<'a>,
    winner_idx: usize,
    /// Font size per strip item so every name fits the reel.
    item_text: Vec<(String, f32)>,
}

impl Scene<'_> {
    fn background(&self) -> Canvas {
        let mut c = Canvas::new(W, H);
        c.rect(0, 0, W, H, BG);
        // accent border
        c.rect(0, 0, W, BORDER, ACCENT);
        c.rect(0, H - BORDER, W, BORDER, ACCENT);
        c.rect(0, 0, BORDER, H, ACCENT);
        c.rect(W - BORDER, 0, BORDER, H, ACCENT);

        let max_w = (W - 2 * REEL_X) as f32;
        let (title, size) = fit(&self.font, self.input.title, max_w, 24.0, 14.0, 0.0);
        c.text(
            &self.font,
            size,
            &title,
            W as f32 / 2.0,
            38.0,
            INK,
            0.0,
            FULL,
        );
        if let Some(sub) = self.input.subtitle {
            let (sub, size) = fit(&self.font, sub, max_w, 13.0, 11.0, 0.0);
            c.text(
                &self.font,
                size,
                &sub,
                W as f32 / 2.0,
                63.0,
                MUTED,
                0.0,
                FULL,
            );
        }
        c.rect(
            REEL_X - FRAME_PAD,
            REEL_Y - FRAME_PAD,
            REEL_W + 2 * FRAME_PAD,
            REEL_H + 2 * FRAME_PAD,
            ACCENT,
        );
        c
    }

    /// Reel at scroll position `pos` (in rows; `pos = k` puts item k+1 on the payline).
    fn reel(&self, c: &mut Canvas, pos: f32, finished: bool) {
        c.rect(REEL_X, REEL_Y, REEL_W, REEL_H, REEL_BG);
        let first = pos.floor() as usize;
        let frac = pos - pos.floor();
        for k in 0..4 {
            let idx = first + k;
            let Some((name, size)) = self.item_text.get(idx) else {
                break;
            };
            let cy = REEL_Y as f32 + (k as f32 - frac + 0.5) * ROW_H as f32;
            let color = match (finished, idx == self.winner_idx) {
                (false, _) => INK,
                (true, true) => ACCENT_DARK,
                (true, false) => TEXT_DIM,
            };
            c.text(
                &self.font,
                *size,
                name,
                (REEL_X + REEL_W / 2) as f32,
                cy,
                color,
                0.0,
                REEL_CLIP,
            );
        }
        // fades towards the top and bottom edges, like a drum
        for y in 0..REEL_H {
            let d = (y as f32 + 0.5 - REEL_H as f32 / 2.0).abs() / (REEL_H as f32 / 2.0);
            let a = 0.75 * d * d;
            for x in REEL_X..REEL_X + REEL_W {
                c.blend(x as i32, (REEL_Y + y) as i32, REEL_BG, a, FULL);
            }
        }
        // payline
        for y in [REEL_Y + ROW_H - 1, REEL_Y + 2 * ROW_H] {
            c.rect(REEL_X, y, REEL_W, 2, ACCENT);
        }
    }

    fn result(&self, c: &mut Canvas, finished: bool) {
        let cx = W as f32 / 2.0;
        if finished {
            c.text(
                &self.font,
                11.0,
                "WINNER",
                cx,
                274.0,
                ACCENT_DARK,
                4.0,
                FULL,
            );
            let (name, size) = fit(
                &self.font,
                self.input.winner,
                (W - 40) as f32,
                26.0,
                14.0,
                0.0,
            );
            c.text(&self.font, size, &name, cx, 302.0, INK, 0.0, FULL);
        } else {
            c.text(&self.font, 15.0, "spinning…", cx, 288.0, MUTED, 0.0, FULL);
        }
    }
}

fn ease_out(t: f32) -> f32 {
    1.0 - (1.0 - t).powi(4)
}

/// Maps colours to palette indices, remembering each colour once looked up.
struct Mapper<'a> {
    nq: &'a NeuQuant,
    cache: Vec<u16>, // 15-bit RGB -> palette index + 1 (0 = unknown)
}

impl Mapper<'_> {
    fn index(&mut self, p: Rgb) -> u8 {
        let key = ((p[0] as usize >> 3) << 10) | ((p[1] as usize >> 3) << 5) | (p[2] as usize >> 3);
        if self.cache[key] == 0 {
            self.cache[key] = self.nq.index_of(&[p[0], p[1], p[2], 255]) as u16 + 1;
        }
        (self.cache[key] - 1) as u8
    }

    fn region(&mut self, c: &Canvas, x: usize, y: usize, w: usize, h: usize) -> Vec<u8> {
        let mut out = Vec::with_capacity(w * h);
        for yy in y..y + h {
            for xx in x..x + w {
                out.push(self.index(c.px[yy * W + xx]));
            }
        }
        out
    }
}

pub fn render(input: &SpinInput) -> Result<Vec<u8>, String> {
    if input.participants.is_empty() {
        return Err("event has no participants".into());
    }
    let font = FontRef::try_from_slice(FONT_BYTES).map_err(|e| e.to_string())?;
    let (items, winner_idx) = strip(input);
    let max_w = (REEL_W - 24) as f32;
    let item_text = items
        .iter()
        .map(|s| fit(&font, s, max_w, 24.0, 13.0, 0.0))
        .collect();
    let scene = Scene {
        font,
        input,
        winner_idx,
        item_text,
    };

    let end_pos = (scene.winner_idx - 1) as f32;
    let base = scene.background();

    // First frame (full), spin frames (reel only), final frame (full).
    let mut first = base.clone();
    scene.reel(&mut first, 0.0, false);
    scene.result(&mut first, false);

    let spin: Vec<Canvas> = (1..SPIN_FRAMES)
        .map(|i| {
            let t = i as f32 / (SPIN_FRAMES - 1) as f32;
            let mut c = base.clone();
            scene.reel(&mut c, end_pos * ease_out(t), false);
            c
        })
        .collect();

    let mut last = base.clone();
    scene.reel(&mut last, end_pos, true);
    scene.result(&mut last, true);

    // One palette for the whole GIF, learned from representative frames.
    let mut sample = Vec::with_capacity(W * H * 4 * 3);
    for c in [&first, &spin[SPIN_FRAMES / 2], &last] {
        for p in &c.px {
            sample.extend_from_slice(&[p[0], p[1], p[2], 255]);
        }
    }
    let nq = NeuQuant::new(10, 256, &sample);
    let palette = nq.color_map_rgb();
    let mut map = Mapper {
        nq: &nq,
        cache: vec![0; 1 << 15],
    };

    let mut out = Vec::new();
    {
        let mut enc =
            Encoder::new(&mut out, W as u16, H as u16, &palette).map_err(|e| e.to_string())?;
        enc.set_repeat(Repeat::Infinite)
            .map_err(|e| e.to_string())?;
        let full = |buf: Vec<u8>, delay| Frame {
            width: W as u16,
            height: H as u16,
            buffer: buf.into(),
            delay,
            dispose: DisposalMethod::Keep,
            ..Frame::default()
        };
        enc.write_frame(&full(map.region(&first, 0, 0, W, H), SPIN_DELAY_CS))
            .map_err(|e| e.to_string())?;
        for c in &spin {
            // only the reel changes while spinning
            let f = Frame {
                left: REEL_X as u16,
                top: REEL_Y as u16,
                width: REEL_W as u16,
                height: REEL_H as u16,
                buffer: map.region(c, REEL_X, REEL_Y, REEL_W, REEL_H).into(),
                delay: SPIN_DELAY_CS,
                dispose: DisposalMethod::Keep,
                ..Frame::default()
            };
            enc.write_frame(&f).map_err(|e| e.to_string())?;
        }
        enc.write_frame(&full(map.region(&last, 0, 0, W, H), HOLD_DELAY_CS))
            .map_err(|e| e.to_string())?;
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn names(v: &[&str]) -> Vec<String> {
        v.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn renders_edge_cases() {
        let cases = [
            (
                "cyrillic",
                "Кто моет посуду",
                Some("Дежурства"),
                names(&["Алиса", "Борис", "Вера"]),
                "Вера",
            ),
            (
                "long",
                "A very long label that will certainly not fit on one line of this small GIF",
                Some("Some template"),
                names(&[
                    "@Someone With An Extraordinarily Long Display Name Indeed",
                    "@Bob",
                ]),
                "@Someone With An Extraordinarily Long Display Name Indeed",
            ),
            (
                "emoji",
                "Pizza night 🍕",
                None,
                names(&["Pizza", "Sushi"]),
                "Sushi",
            ),
            ("single", "Solo", None, names(&["@Only"]), "@Only"),
        ];
        for (tag, title, subtitle, participants, winner) in cases {
            let gif = render(&SpinInput {
                id: Uuid::new_v4(),
                title,
                subtitle,
                participants: &participants,
                winner,
            })
            .unwrap_or_else(|e| panic!("{tag}: {e}"));
            // decodes, and has the 1 + 59 + 1 frames
            let mut dec = gif::DecodeOptions::new().read_info(gif.as_slice()).unwrap();
            let mut frames = 0;
            while dec.read_next_frame().unwrap().is_some() {
                frames += 1;
            }
            assert_eq!(frames, SPIN_FRAMES + 1, "{tag}");
            if let Ok(dir) = std::env::var("SPIN_GIF_OUT") {
                std::fs::write(format!("{dir}/{tag}.gif"), &gif).unwrap();
            }
        }
    }

    #[test]
    fn same_event_same_gif() {
        let p = names(&["a", "b", "c"]);
        let input = SpinInput {
            id: Uuid::new_v4(),
            title: "t",
            subtitle: None,
            participants: &p,
            winner: "b",
        };
        assert_eq!(render(&input).unwrap(), render(&input).unwrap());
    }

    #[test]
    fn reel_never_shows_a_name_twice_in_a_row() {
        for n in 2..6 {
            let p: Vec<String> = (0..n).map(|i| format!("p{i}")).collect();
            for _ in 0..500 {
                let winner = &p[0];
                let input = SpinInput {
                    id: Uuid::new_v4(),
                    title: "t",
                    subtitle: None,
                    participants: &p,
                    winner,
                };
                let (items, w) = strip(&input);
                assert_eq!(&items[w], winner);
                assert!(items.windows(2).all(|x| x[0] != x[1]), "{items:?}");
            }
        }
    }

    #[test]
    fn no_participants_is_an_error() {
        let input = SpinInput {
            id: Uuid::new_v4(),
            title: "t",
            subtitle: None,
            participants: &[],
            winner: "x",
        };
        assert!(render(&input).is_err());
    }
}
