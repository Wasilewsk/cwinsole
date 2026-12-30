use fontdue::{Font, FontSettings};
use std::collections::HashMap;
use std::path::Path;

pub const W: usize = 1280;
pub const H: usize = 720;

pub fn rgb(r: u32, g: u32, b: u32) -> u32 {
    ((r & 255) << 16) | ((g & 255) << 8) | (b & 255)
}

pub fn lerp_color(a: u32, b: u32, t: f32) -> u32 {
    let t = t.clamp(0.0, 1.0);
    let ar = ((a >> 16) & 255) as f32;
    let ag = ((a >> 8) & 255) as f32;
    let ab = (a & 255) as f32;
    let br = ((b >> 16) & 255) as f32;
    let bg = ((b >> 8) & 255) as f32;
    let bb = (b & 255) as f32;
    rgb(
        (ar + (br - ar) * t) as u32,
        (ag + (bg - ag) * t) as u32,
        (ab + (bb - ab) * t) as u32,
    )
}

pub struct Canvas {
    pub w: usize,
    pub h: usize,
    pub buf: Vec<u32>,
}

impl Canvas {
    pub fn new(w: usize, h: usize) -> Canvas {
        Canvas {
            w,
            h,
            buf: vec![0; w * h],
        }
    }

    pub fn clear(&mut self, c: u32) {
        self.buf.fill(c);
    }

    pub fn rect(&mut self, x: i32, y: i32, w: i32, h: i32, c: u32) {
        let x0 = x.max(0) as usize;
        let y0 = y.max(0) as usize;
        let x1 = ((x + w).max(0) as usize).min(self.w);
        let y1 = ((y + h).max(0) as usize).min(self.h);
        if x0 >= x1 || y0 >= y1 {
            return;
        }
        for yy in y0..y1 {
            let row = yy * self.w;
            for xx in x0..x1 {
                self.buf[row + xx] = c;
            }
        }
    }

    pub fn blend_rect(&mut self, x: i32, y: i32, w: i32, h: i32, c: u32, alpha: f32) {
        let a = alpha.clamp(0.0, 1.0);
        let x0 = x.max(0) as usize;
        let y0 = y.max(0) as usize;
        let x1 = ((x + w).max(0) as usize).min(self.w);
        let y1 = ((y + h).max(0) as usize).min(self.h);
        if x0 >= x1 || y0 >= y1 {
            return;
        }
        for yy in y0..y1 {
            let row = yy * self.w;
            for xx in x0..x1 {
                self.buf[row + xx] = lerp_color(self.buf[row + xx], c, a);
            }
        }
    }

    pub fn frame(&mut self, x: i32, y: i32, w: i32, h: i32, thickness: i32, c: u32) {
        if w <= 0 || h <= 0 || thickness <= 0 {
            return;
        }
        self.rect(x, y, w, thickness, c);
        self.rect(x, y + h - thickness, w, thickness, c);
        self.rect(x, y, thickness, h, c);
        self.rect(x + w - thickness, y, thickness, h, c);
    }

    pub fn gradient_v(&mut self, top: u32, bottom: u32) {
        for y in 0..self.h {
            let t = y as f32 / (self.h.max(2) - 1) as f32;
            let c = lerp_color(top, bottom, t);
            let row = y * self.w;
            for x in 0..self.w {
                self.buf[row + x] = c;
            }
        }
    }

    pub fn round_rect(&mut self, x: i32, y: i32, w: i32, h: i32, r: i32, c: u32) {
        if w <= 0 || h <= 0 {
            return;
        }
        let r = r.min(w / 2).min(h / 2).max(0);
        for yy in 0..h {
            for xx in 0..w {
                if r > 0 {
                    let cx = if xx < r {
                        r - xx
                    } else if xx >= w - r {
                        xx - (w - r - 1)
                    } else {
                        0
                    };
                    let cy = if yy < r {
                        r - yy
                    } else if yy >= h - r {
                        yy - (h - r - 1)
                    } else {
                        0
                    };
                    if cx > 0 && cy > 0 && cx * cx + cy * cy > r * r {
                        continue;
                    }
                }
                let px = x + xx;
                let py = y + yy;
                if px >= 0 && py >= 0 && (px as usize) < self.w && (py as usize) < self.h {
                    self.buf[py as usize * self.w + px as usize] = c;
                }
            }
        }
    }

    pub fn round_frame(&mut self, x: i32, y: i32, w: i32, h: i32, r: i32, c: u32, t: i32) {
        if w <= 0 || h <= 0 || t <= 0 {
            return;
        }
        let r = r.min(w / 2).min(h / 2).max(0);
        let iw = w - 2 * t;
        let ih = h - 2 * t;
        let ir = (r - t).max(0);
        for yy in 0..h {
            for xx in 0..w {
                // outer rounded rect test
                if r > 0 {
                    let cx = if xx < r { r - xx } else if xx >= w - r { xx - (w - r - 1) } else { 0 };
                    let cy = if yy < r { r - yy } else if yy >= h - r { yy - (h - r - 1) } else { 0 };
                    if cx > 0 && cy > 0 && cx * cx + cy * cy > r * r {
                        continue;
                    }
                }
                // inside the hole -> skip
                if iw > 0 && ih > 0 {
                    let ix = xx - t;
                    let iy = yy - t;
                    if ix >= 0 && iy >= 0 && ix < iw && iy < ih {
                        let mut inside = true;
                        if ir > 0 {
                            let cx = if ix < ir { ir - ix } else if ix >= iw - ir { ix - (iw - ir - 1) } else { 0 };
                            let cy = if iy < ir { ir - iy } else if iy >= ih - ir { iy - (ih - ir - 1) } else { 0 };
                            if cx > 0 && cy > 0 && cx * cx + cy * cy > ir * ir {
                                inside = false;
                            }
                        }
                        if inside {
                            continue;
                        }
                    }
                }
                let px = x + xx;
                let py = y + yy;
                if px >= 0 && py >= 0 && (px as usize) < self.w && (py as usize) < self.h {
                    self.buf[py as usize * self.w + px as usize] = c;
                }
            }
        }
    }

    pub fn progress(&mut self, x: i32, y: i32, w: i32, h: i32, frac: f32, fg: u32, bg: u32) {
        self.round_rect(x, y, w, h, h / 2, bg);
        let fw = ((w as f32) * frac.clamp(0.0, 1.0)) as i32;
        if fw > 0 {
            self.round_rect(x, y, fw.max(h), h, h / 2, fg);
        }
    }
}

pub struct Img {
    pub w: usize,
    pub h: usize,
    pub px: Vec<u32>,
}

pub fn load_image(path: &Path, max_w: u32, max_h: u32) -> Option<Img> {
    let im = image::open(path).ok()?;
    let rgba = im.to_rgba8();
    let (w, h) = rgba.dimensions();
    if w == 0 || h == 0 {
        return None;
    }
    let scale = (max_w as f32 / w as f32)
        .min(max_h as f32 / h as f32)
        .max(0.01);
    let nw = ((w as f32 * scale).round() as u32).max(1).min(max_w);
    let nh = ((h as f32 * scale).round() as u32).max(1).min(max_h);
    let resized = image::imageops::resize(&rgba, nw, nh, image::imageops::FilterType::Triangle);
    let mut px = Vec::with_capacity((nw * nh) as usize);
    for p in resized.pixels() {
        px.push(rgb(p[0] as u32, p[1] as u32, p[2] as u32));
    }
    Some(Img {
        w: nw as usize,
        h: nh as usize,
        px,
    })
}

pub fn blit(c: &mut Canvas, img: &Img, dx: i32, dy: i32) {
    for y in 0..img.h {
        let py = dy + y as i32;
        if py < 0 || py as usize >= c.h {
            continue;
        }
        for x in 0..img.w {
            let px = dx + x as i32;
            if px < 0 || px as usize >= c.w {
                continue;
            }
            let src = img.px[y * img.w + x];
            c.buf[py as usize * c.w + px as usize] = src;
        }
    }
}

pub fn blit_fit(c: &mut Canvas, img: &Img, x: i32, y: i32, w: i32, h: i32) {
    let iw = img.w as i32;
    let ih = img.h as i32;
    if iw <= 0 || ih <= 0 || w <= 0 || h <= 0 {
        return;
    }
    let scale = (w as f32 / iw as f32).min(h as f32 / ih as f32);
    let dw = ((iw as f32 * scale) as i32).max(1);
    let dh = ((ih as f32 * scale) as i32).max(1);
    let ox = x + (w - dw) / 2;
    let oy = y + (h - dh) / 2;
    for yy in 0..dh {
        let py = oy + yy;
        if py < 0 || py as usize >= c.h {
            continue;
        }
        let sy = ((yy as f32 / dh as f32) * ih as f32) as usize;
        let sy = sy.min(img.h - 1);
        for xx in 0..dw {
            let px = ox + xx;
            if px < 0 || px as usize >= c.w {
                continue;
            }
            let sx = ((xx as f32 / dw as f32) * iw as f32) as usize;
            let sx = sx.min(img.w - 1);
            c.buf[py as usize * c.w + px as usize] = img.px[sy * img.w + sx];
        }
    }
}

pub struct Text {
    font: Font,
    cache: HashMap<(char, u32), (fontdue::Metrics, Vec<u8>)>,
}

impl Text {
    pub fn load() -> Text {
        let candidates = [
            r"C:\Windows\Fonts\segoeui.ttf",
            r"C:\Windows\Fonts\arial.ttf",
            r"C:\Windows\Fonts\seguisb.ttf",
        ];
        for c in candidates {
            if let Ok(bytes) = std::fs::read(c) {
                if let Ok(font) = Font::from_bytes(bytes, FontSettings::default()) {
                    return Text {
                        font,
                        cache: HashMap::new(),
                    };
                }
            }
        }
        panic!("No usable font found in C:\\Windows\\Fonts");
    }

    pub fn measure(&self, s: &str, size: f32) -> f32 {
        let mut w = 0.0;
        for ch in s.chars() {
            w += self.font.metrics(ch, size).advance_width;
        }
        w
    }

    pub fn draw(
        &mut self,
        c: &mut Canvas,
        x: f32,
        y: f32,
        s: &str,
        size: f32,
        color: u32,
    ) -> f32 {
        let px = size.round().max(1.0) as u32;
        let ascent = self
            .font
            .horizontal_line_metrics(size)
            .map(|m| m.ascent)
            .unwrap_or(size * 0.8);
        let mut pen = x;
        for ch in s.chars() {
            let key = (ch, px);
            if !self.cache.contains_key(&key) {
                let (m, b) = self.font.rasterize(ch, size);
                self.cache.insert(key, (m, b));
            }
            let (m, b) = self.cache.get(&key).unwrap();
            let gx = pen + m.xmin as f32;
            let gy = y + ascent - m.ymin as f32 - m.height as f32;
            let gx0 = gx.round() as i32;
            let gy0 = gy.round() as i32;
            let cr = ((color >> 16) & 255) as u32;
            let cg = ((color >> 8) & 255) as u32;
            let cb = (color & 255) as u32;
            for yy in 0..m.height {
                let py = gy0 + yy as i32;
                if py < 0 || py as usize >= c.h {
                    continue;
                }
                let row = py as usize * c.w;
                for xx in 0..m.width {
                    let a = b[yy * m.width + xx] as u32;
                    if a == 0 {
                        continue;
                    }
                    let pxx = gx0 + xx as i32;
                    if pxx < 0 || pxx as usize >= c.w {
                        continue;
                    }
                    let dst = c.buf[row + pxx as usize];
                    let dr = (dst >> 16) & 255;
                    let dg = (dst >> 8) & 255;
                    let db = dst & 255;
                    let nr = (dr * (255 - a) + cr * a) / 255;
                    let ng = (dg * (255 - a) + cg * a) / 255;
                    let nb = (db * (255 - a) + cb * a) / 255;
                    c.buf[row + pxx as usize] = rgb(nr, ng, nb);
                }
            }
            pen += m.advance_width;
        }
        pen - x
    }

    pub fn draw_centered(
        &mut self,
        c: &mut Canvas,
        cx: f32,
        y: f32,
        s: &str,
        size: f32,
        color: u32,
    ) {
        let w = self.measure(s, size);
        self.draw(c, cx - w / 2.0, y, s, size, color);
    }

    pub fn draw_right(
        &mut self,
        c: &mut Canvas,
        rx: f32,
        y: f32,
        s: &str,
        size: f32,
        color: u32,
    ) {
        let w = self.measure(s, size);
        self.draw(c, rx - w, y, s, size, color);
    }

    pub fn wrap(&self, s: &str, size: f32, max_w: f32) -> Vec<String> {
        let mut lines: Vec<String> = Vec::new();
        let mut cur = String::new();
        let mut cur_w = 0.0;
        for word in s.split_whitespace() {
            let ww = self.measure(word, size);
            let sp = if cur.is_empty() {
                0.0
            } else {
                self.measure(" ", size)
            };
            if !cur.is_empty() && cur_w + sp + ww > max_w {
                lines.push(cur.clone());
                cur.clear();
                cur_w = 0.0;
            }
            if !cur.is_empty() {
                cur.push(' ');
                cur_w += sp;
            }
            cur.push_str(word);
            cur_w += ww;
        }
        if !cur.is_empty() {
            lines.push(cur);
        }
        lines
    }

    pub fn draw_wrapped(
        &mut self,
        c: &mut Canvas,
        x: f32,
        y: f32,
        s: &str,
        size: f32,
        color: u32,
        max_w: f32,
        line_h: f32,
        max_lines: usize,
    ) -> f32 {
        let lines = self.wrap(s, size, max_w);
        let mut cy = y;
        for (i, line) in lines.iter().enumerate() {
            if i >= max_lines {
                break;
            }
            self.draw(c, x, cy, line, size, color);
            cy += line_h;
        }
        cy - y
    }
}
