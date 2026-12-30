//! Starter accessible game for cwinsole.
//! Copy this file to `src/main.rs` in your own project.
//! Controls: Left / Right move, Enter or Space action, R restart, Escape quit.
//! The game speaks through NVDA and gives sound cues. All text is short and simple.

use minifb::{Key, KeyRepeat, Window, WindowOptions};
use rodio::{Decoder, OutputStream, OutputStreamHandle, Sink};
use std::io::Cursor;

const W: usize = 960;
const H: usize = 540;
const BEEP: &[u8] = include_bytes!("../../assets/beep.wav");

// ---------------- NVDA speech ----------------

type SpeakFn = unsafe extern "system" fn(*const u16) -> i32;
type CancelFn = unsafe extern "system" fn() -> i32;

struct Nvda {
    _lib: Option<libloading::Library>,
    speak: Option<SpeakFn>,
    cancel: Option<CancelFn>,
}

impl Nvda {
    fn load() -> Nvda {
        let mut cands: Vec<std::path::PathBuf> = Vec::new();
        if let Ok(exe) = std::env::current_exe() {
            for anc in exe.ancestors().take(6) {
                cands.push(anc.join("nvdaControllerClient64.dll"));
                cands.push(anc.join("lib").join("nvdaControllerClient64.dll"));
            }
        }
        cands.push(std::path::PathBuf::from("lib/nvdaControllerClient64.dll"));
        cands.push(std::path::PathBuf::from(r"C:\Program Files (x86)\NVDA\nvdaControllerClient64.dll"));
        cands.push(std::path::PathBuf::from(r"C:\Program Files\NVDA\nvdaControllerClient64.dll"));
        for p in cands {
            if !p.is_file() {
                continue;
            }
            let Ok(lib) = (unsafe { libloading::Library::new(&p) }) else { continue };
            unsafe {
                let speak = lib.get::<SpeakFn>(b"nvdaController_speakText\0").ok().map(|s| *s);
                let cancel = lib.get::<CancelFn>(b"nvdaController_cancelSpeech\0").ok().map(|s| *s);
                if speak.is_some() {
                    return Nvda { _lib: Some(lib), speak, cancel };
                }
            }
        }
        Nvda { _lib: None, speak: None, cancel: None }
    }

    fn say(&self, s: &str) {
        if let Some(c) = self.cancel {
            unsafe { c(); }
        }
        let Some(f) = self.speak else {
            println!("[speech] {}", s);
            return;
        };
        let w: Vec<u16> = s.encode_utf16().chain(std::iter::once(0)).collect();
        unsafe { f(w.as_ptr()); }
    }
}

// ---------------- sound ----------------

struct Sound {
    _stream: Option<OutputStream>,
    handle: Option<OutputStreamHandle>,
}

impl Sound {
    fn new() -> Sound {
        match OutputStream::try_default() {
            Ok((s, h)) => Sound { _stream: Some(s), handle: Some(h) },
            Err(_) => Sound { _stream: None, handle: None },
        }
    }

    fn beep(&self, volume: f32) {
        let Some(h) = &self.handle else { return };
        let Ok(dec) = Decoder::new(Cursor::new(BEEP)) else { return };
        if let Ok(sink) = Sink::try_new(h) {
            sink.set_volume(volume);
            sink.append(dec);
            sink.detach();
        }
    }
}

// ---------------- simple canvas ----------------

struct Canvas {
    w: usize,
    h: usize,
    buf: Vec<u32>,
}

impl Canvas {
    fn new(w: usize, h: usize) -> Canvas {
        Canvas { w, h, buf: vec![0x101820; w * h] }
    }
    fn clear(&mut self, color: u32) {
        for p in self.buf.iter_mut() {
            *p = color;
        }
    }
    fn rect(&mut self, x: i32, y: i32, w: i32, h: i32, color: u32) {
        for yy in y.max(0)..(y + h).min(self.h as i32) {
            for xx in x.max(0)..(x + w).min(self.w as i32) {
                if xx >= 0 && yy >= 0 {
                    self.buf[yy as usize * self.w + xx as usize] = color;
                }
            }
        }
    }
}

// ---------------- game ----------------

struct Game {
    x: i32,
    score: i32,
    target: i32,
    won: bool,
}

impl Game {
    fn new() -> Game {
        Game { x: W as i32 / 2, score: 0, target: 0, won: false }
    }
}

fn main() {
    let nvda = Nvda::load();
    let sound = Sound::new();
    let mut canvas = Canvas::new(W, H);
    let mut game = Game::new();

    let mut window = Window::new(
        "My Game",
        W,
        H,
        WindowOptions { resize: false, ..WindowOptions::default() },
    )
    .expect("Could not open the game window");
    window.set_target_fps(60);

    nvda.say("My Game. Left and Right to move. Collect the target. Enter to start. R to restart. Escape to quit.");

    while window.is_open() {
        // Escape quits at any time.
        for k in window.get_keys_pressed(KeyRepeat::Yes) {
            match k {
                Key::Escape => return,
                Key::R => {
                    game = Game::new();
                    nvda.say("Restarted.");
                }
                Key::Left if !game.won => game.x = (game.x - 24).max(40),
                Key::Right if !game.won => game.x = (game.x + 24).min(W as i32 - 40),
                _ => {}
            }
        }

        // Small example goal: reach the target with Enter.
        if !game.won && (window.is_key_down(Key::Enter) || window.is_key_down(Key::Space)) {
            if (game.x - game.target).abs() < 30 {
                game.score += 1;
                game.won = true;
                sound.beep(0.8);
                nvda.say("You got it! Press R to play again. Escape to quit.");
            } else {
                game.target = if game.target > W as i32 / 2 { W as i32 / 4 } else { W as i32 * 3 / 4 };
                sound.beep(0.4);
                nvda.say("Wrong side. Move Left or Right toward the target.");
            }
        }

        // Draw the scene.
        canvas.clear(0x162230);
        canvas.rect(0, H as i32 - 60, W as i32, 60, 0x2a3a4a);
        // target marker
        canvas.rect(game.target - 20, H as i32 - 160, 40, 100, 0xf5a623);
        // player
        canvas.rect(game.x - 16, H as i32 - 120, 32, 60, 0x00b8a9);
        if game.won {
            canvas.rect(W as i32 / 2 - 120, 40, 240, 60, 0x00a651);
        }
        if window.update_with_buffer(&canvas.buf, W, H).is_err() {
            break;
        }
    }
}
