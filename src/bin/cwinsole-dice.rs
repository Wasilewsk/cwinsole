//! Dice and Coin - a small table game plug-in for cwinsole.
//! Controls: Left and Right choose dice or coin, Enter rolls or flips, R resets, Escape quits.

#[path = "../draw.rs"]
mod draw;
#[path = "../nvda.rs"]
mod nvda;

use draw::{rgb, Canvas, Text, H, W};
use minifb::{Key, KeyRepeat, Window, WindowOptions};
use nvda::Nvda;
use std::io::Cursor;
use std::time::Duration;

const S_ROLL: &[u8] = include_bytes!("../../assets/games/sfx/item_box.wav");
const S_WIN: &[u8] = include_bytes!("../../assets/games/sfx/fanfare.wav");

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

fn draw_screen(c: &mut Canvas, t: &mut Text, mode: usize, die: u8, coin: bool, rolls: u32) {
    c.rect(0, 0, W as i32, H as i32, rgb(32, 70, 60));
    c.rect(120, 70, W as i32 - 240, H as i32 - 170, rgb(244, 248, 246));
    c.rect(120, 70, W as i32 - 240, 12, rgb(20, 150, 100));
    t.draw_centered(c, W as f32 / 2.0, 100.0, "Dice and Coin", 40.0, rgb(24, 52, 44));
    t.draw_centered(
        c,
        W as f32 / 2.0,
        152.0,
        if mode == 0 { "Dice   (Left / Right change game)" } else { "Coin   (Left / Right change game)" },
        22.0,
        rgb(20, 130, 96),
    );
    if mode == 0 {
        let dots: [(i32, i32); 9] = [(-1, -1), (0, -1), (1, -1), (-1, 0), (0, 0), (1, 0), (-1, 1), (0, 1), (1, 1)];
        let map: [&[usize]; 7] = [&[], &[4], &[0, 8], &[0, 4, 8], &[0, 2, 6, 8], &[0, 2, 4, 6, 8], &[0, 1, 2, 3, 5, 6, 7, 8]];
        c.rect(W as i32 / 2 - 90, 210, 180, 180, rgb(255, 255, 255));
        for &i in map[(die as usize).clamp(1, 6)] {
            let (dx, dy) = dots[i];
            c.rect(W as i32 / 2 + dx * 46 - 14, 300 + dy * 46 - 14, 28, 28, rgb(30, 40, 50));
        }
        t.draw_centered(c, W as f32 / 2.0, 420.0, &format!("You rolled {}", die), 30.0, rgb(30, 48, 56));
    } else {
        let r = 80;
        for yy in -r..=r {
            for xx in -r..=r {
                if xx * xx + yy * yy <= r * r {
                    c.buf[(300 + yy) as usize * W + (W as i32 / 2 + xx) as usize] =
                        if coin { rgb(245, 190, 50) } else { rgb(190, 196, 204) };
                }
            }
        }
        t.draw_centered(c, W as f32 / 2.0, 282.0, if coin { "HEADS" } else { "TAILS" }, 34.0, rgb(40, 44, 52));
        t.draw_centered(c, W as f32 / 2.0, 420.0, if coin { "Heads" } else { "Tails" }, 30.0, rgb(30, 48, 56));
    }
    t.draw_centered(c, W as f32 / 2.0, 474.0, &format!("Rolls and flips: {}", rolls), 20.0, rgb(90, 110, 104));
    t.draw_centered(
        c,
        W as f32 / 2.0,
        H as f32 - 38.0,
        "Left / Right: game   Enter: roll or flip   R: reset   Esc: quit",
        17.0,
        rgb(228, 240, 234),
    );
}

fn main() {
    let nvda = Nvda::load("");
    let sound = Sound::new();
    let mut t = Text::load();
    let mut c = Canvas::new(W, H);
    let mut mode = 0usize;
    let mut die = 6u8;
    let mut coin = true;
    let mut rolls = 0u32;
    let mut seed = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.subsec_nanos() ^ d.as_secs() as u32)
        .unwrap_or(7)
        | 1;
    let mut next = move || {
        seed ^= seed << 13;
        seed ^= seed >> 17;
        seed ^= seed << 5;
        seed
    };
    let mut window = Window::new(
        "Dice and Coin",
        W,
        H,
        WindowOptions { resize: false, ..WindowOptions::default() },
    )
    .expect("Could not open the Dice and Coin window");
    window.set_target_fps(30);
    nvda.speak("Dice and Coin. Left and Right choose dice or coin. Enter rolls or flips. R resets. Escape quits.");
    draw_screen(&mut c, &mut t, mode, die, coin, rolls);
    while window.is_open() {
        if window.is_key_down(Key::LeftCtrl) && window.is_key_down(Key::Q) {
            break;
        }
        for k in window.get_keys_pressed(KeyRepeat::Yes) {
            match k {
                Key::Escape => return,
                Key::Left | Key::Right => {
                    mode = 1 - mode;
                    nvda.speak(if mode == 0 { "Dice. Press Enter to roll." } else { "Coin. Press Enter to flip." });
                }
                Key::R => {
                    die = 6;
                    coin = true;
                    rolls = 0;
                    nvda.speak("Reset.");
                }
                Key::Enter => {
                    rolls += 1;
                    if mode == 0 {
                        die = (next() % 6) as u8 + 1;
                        if die == 6 {
                            sound.play(S_WIN, 0.6);
                            nvda.speak(&format!("Six! You rolled {}.", die));
                        } else {
                            sound.play(S_ROLL, 0.5);
                            nvda.speak(&format!("You rolled {}.", die));
                        }
                    } else {
                        coin = next() % 2 == 0;
                        sound.play(S_ROLL, 0.5);
                        nvda.speak(if coin { "Heads." } else { "Tails." });
                    }
                }
                _ => {}
            }
        }
        draw_screen(&mut c, &mut t, mode, die, coin, rolls);
        if window.update_with_buffer(&c.buf, W, H).is_err() {
            break;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
}
