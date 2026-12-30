//! DS Book - a story book reader plug-in for cwinsole, made by Sega.
//! Controls: Left and Right turn the page, Enter reads the page, R starts again, Escape quits.

#[path = "../draw.rs"]
mod draw;
#[path = "../nvda.rs"]
mod nvda;

use draw::{rgb, Canvas, Text, H, W};
use minifb::{Key, KeyRepeat, Window, WindowOptions};
use nvda::Nvda;
use std::io::Cursor;
use std::time::Duration;

const S_PAGE: &[u8] = include_bytes!("../../assets/games/sfx/collect.wav");
const S_OPEN: &[u8] = include_bytes!("../../assets/games/sfx/fanfare.wav");

struct Sound {
    _stream: Option<rodio::OutputStream>,
    handle: Option<rodio::OutputStreamHandle>,
}

impl Sound {
    fn new() -> Sound {
        match rodio::OutputStream::try_default() {
            Ok((s, h)) => Sound { _stream: Some(s), handle: Some(h) },
            Err(_) => Sound { _stream: None, handle: None },
        }
    }
    fn play(&self, bytes: &'static [u8], vol: f32) {
        let Some(h) = &self.handle else { return };
        let Ok(dec) = rodio::Decoder::new(Cursor::new(bytes)) else { return };
        if let Ok(sink) = rodio::Sink::try_new(h) {
            sink.set_volume(vol);
            sink.append(dec);
            sink.detach();
        }
    }
}

const PAGES: [(&str, &str); 6] = [
    ("The Little Lantern", "Once there was a small lantern that lived at the edge of a quiet village. Every night it lit the road for people who walked home late."),
    ("A New Friend", "One cold evening a lost fox came down the road. The lantern shone its warm light so the fox could find the way."),
    ("The Storm", "Then the wind blew hard and the rain fell fast. The little lantern shook, but it did not go out."),
    ("The Morning", "When the sun came up, the fox led the lantern to a hill with a wide view of the village and the sea."),
    ("A Promise", "From that day on, the fox and the lantern met every night. The road was never dark again."),
    ("The End", "Thank you for reading DS Book. Press R to start again, or Escape to leave the book."),
];

fn draw_page(c: &mut Canvas, t: &mut Text, page: usize) {
    c.rect(0, 0, W as i32, H as i32, rgb(34, 62, 92));
    c.rect(90, 60, W as i32 - 180, H as i32 - 150, rgb(247, 241, 225));
    c.rect(90, 60, W as i32 - 180, 12, rgb(214, 150, 70));
    // book spine
    c.rect(W as i32 / 2 - 6, 60, 12, H as i32 - 150, rgb(214, 196, 160));
    let (title, body) = PAGES[page.min(PAGES.len() - 1)];
    t.draw(c, 130.0, 100.0, "DS Book", 24.0, rgb(120, 90, 50));
    t.draw(c, 130.0, 140.0, title, 38.0, rgb(40, 50, 66));
    t.draw_wrapped(c, 130.0, 210.0, body, 26.0, rgb(50, 58, 70), W as f32 - 290.0, 38.0, 8);
    // page number dots
    let total = PAGES.len();
    for i in 0..total {
        let x = W as i32 / 2 - (total as i32 * 26) / 2 + i as i32 * 26;
        c.rect(x, H as i32 - 70, 16, 16, if i == page { rgb(214, 150, 70) } else { rgb(170, 176, 186) });
    }
    t.draw_centered(
        c,
        W as f32 / 2.0,
        H as f32 - 40.0,
        &format!("Page {} of {}   Left / Right: turn page   Enter: read page   R: start again   Esc: quit", page + 1, total),
        17.0,
        rgb(230, 236, 244),
    );
}

fn main() {
    let nvda = Nvda::load("");
    let sound = Sound::new();
    let mut t = Text::load();
    let mut c = Canvas::new(W, H);
    let mut page = 0usize;
    let mut window = Window::new(
        "DS Book",
        W,
        H,
        WindowOptions { resize: false, ..WindowOptions::default() },
    )
    .expect("Could not open the DS Book window");
    window.set_target_fps(30);
    sound.play(S_OPEN, 0.5);
    nvda.speak("DS Book, made by Sega. Left and Right turn the page. Enter reads the page. R starts again. Escape quits.");
    let mut last = usize::MAX;
    while window.is_open() {
        if window.is_key_down(Key::LeftCtrl) && window.is_key_down(Key::Q) {
            break;
        }
        for k in window.get_keys_pressed(KeyRepeat::Yes) {
            match k {
                Key::Escape => return,
                Key::Right => {
                    if page + 1 < PAGES.len() {
                        page += 1;
                        sound.play(S_PAGE, 0.5);
                        nvda.speak(&format!("Page {}. {}. {}", page + 1, PAGES[page].0, PAGES[page].1));
                    } else {
                        nvda.speak("This is the last page.");
                    }
                }
                Key::Left => {
                    if page > 0 {
                        page -= 1;
                        sound.play(S_PAGE, 0.5);
                        nvda.speak(&format!("Page {}. {}. {}", page + 1, PAGES[page].0, PAGES[page].1));
                    } else {
                        nvda.speak("This is the first page.");
                    }
                }
                Key::Enter => {
                    nvda.speak(&format!("{}. {}", PAGES[page].0, PAGES[page].1));
                }
                Key::R => {
                    page = 0;
                    sound.play(S_OPEN, 0.5);
                    nvda.speak("DS Book. Page 1. Left and Right turn the page.");
                }
                _ => {}
            }
        }
        if last != page {
            last = page;
            draw_page(&mut c, &mut t, page);
        }
        if window.update_with_buffer(&c.buf, W, H).is_err() {
            break;
        }
        std::thread::sleep(Duration::from_millis(8));
    }
}
