//! Note Pad - a simple talking note pad plug-in for cwinsole.
//! Type a note, press Enter to save it. Up and Down read saved notes. Delete removes a note. Escape quits.

#[path = "../draw.rs"]
mod draw;
#[path = "../nvda.rs"]
mod nvda;

use draw::{rgb, Canvas, Text, H, W};
use minifb::{Key, KeyRepeat, Window, WindowOptions};
use nvda::Nvda;
use std::fs;
use std::io::Cursor;
use std::path::PathBuf;
use std::time::Duration;

const S_SAVE: &[u8] = include_bytes!("../../assets/games/sfx/collect.wav");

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

fn notes_path() -> PathBuf {
    std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(|d| d.join("cwinsole-notes.txt")))
        .unwrap_or_else(|| PathBuf::from("cwinsole-notes.txt"))
}

fn load_notes() -> Vec<String> {
    fs::read_to_string(notes_path())
        .map(|s| s.lines().filter(|l| !l.trim().is_empty()).map(|l| l.to_string()).collect())
        .unwrap_or_default()
}

fn save_notes(notes: &[String]) {
    let _ = fs::write(notes_path(), notes.join("\n"));
}

fn key_char(k: Key, shift: bool) -> Option<char> {
    let c = match k {
        Key::A => 'a', Key::B => 'b', Key::C => 'c', Key::D => 'd', Key::E => 'e', Key::F => 'f',
        Key::G => 'g', Key::H => 'h', Key::I => 'i', Key::J => 'j', Key::K => 'k', Key::L => 'l',
        Key::M => 'm', Key::N => 'n', Key::O => 'o', Key::P => 'p', Key::Q => 'q', Key::R => 'r',
        Key::S => 's', Key::T => 't', Key::U => 'u', Key::V => 'v', Key::W => 'w', Key::X => 'x',
        Key::Y => 'y', Key::Z => 'z', Key::Key0 => '0', Key::Key1 => '1', Key::Key2 => '2',
        Key::Key3 => '3', Key::Key4 => '4', Key::Key5 => '5', Key::Key6 => '6', Key::Key7 => '7',
        Key::Key8 => '8', Key::Key9 => '9', Key::Space => ' ', Key::Minus => '-', Key::Period => '.',
        Key::Comma => ',', Key::Apostrophe => '\'', Key::Semicolon => ';', Key::Slash => '/',
        _ => return None,
    };
    Some(if shift { c.to_ascii_uppercase() } else { c })
}

fn draw_screen(c: &mut Canvas, t: &mut Text, input: &str, notes: &[String], sel: usize, msg: &str) {
    c.rect(0, 0, W as i32, H as i32, rgb(44, 52, 78));
    c.rect(80, 60, W as i32 - 160, H as i32 - 150, rgb(248, 247, 240));
    c.rect(80, 60, W as i32 - 160, 12, rgb(240, 196, 60));
    t.draw(c, 116.0, 84.0, "Note Pad", 32.0, rgb(44, 52, 78));
    t.draw(c, 116.0, 136.0, "Saved notes", 20.0, rgb(100, 108, 124));
    if notes.is_empty() {
        t.draw(c, 116.0, 170.0, "No notes yet. Type a note below and press Enter.", 22.0, rgb(130, 136, 148));
    }
    let top = if sel >= 5 { sel + 1 - 5 } else { 0 };
    for (row, i) in (top..notes.len().min(top + 5)).enumerate() {
        let y = 170 + row as i32 * 40;
        let selrow = i == sel;
        if selrow {
            c.rect(108, y - 4, W as i32 - 216, 34, rgb(255, 240, 190));
        }
        let line: String = if notes[i].chars().count() > 96 { notes[i].chars().take(93).collect::<String>() + "..." } else { notes[i].clone() };
        t.draw(c, 120.0, y as f32, &format!("{}. {}", i + 1, line), 22.0, rgb(44, 52, 78));
    }
    c.rect(108, 380, W as i32 - 216, 52, rgb(255, 255, 255));
    c.rect(108, 380, 3, 52, rgb(240, 196, 60));
    let shown = if input.is_empty() { "Type your note here, then press Enter to save".to_string() } else { input.to_string() };
    t.draw(c, 126.0, 394.0, &shown, 24.0, if input.is_empty() { rgb(150, 156, 168) } else { rgb(40, 46, 60) });
    if !msg.is_empty() {
        t.draw(c, 116.0, 444.0, msg, 19.0, rgb(20, 120, 90));
    }
    t.draw_centered(
        c,
        W as f32 / 2.0,
        H as f32 - 42.0,
        "Type: note   Enter: save   Up / Down: choose note   Delete: remove   Esc: quit",
        17.0,
        rgb(230, 234, 244),
    );
}

fn main() {
    let nvda = Nvda::load("");
    let sound = Sound::new();
    let mut t = Text::load();
    let mut c = Canvas::new(W, H);
    let mut notes = load_notes();
    let mut input = String::new();
    let mut sel = 0usize;
    let mut msg = String::new();
    let mut window = Window::new(
        "Note Pad",
        W,
        H,
        WindowOptions { resize: false, ..WindowOptions::default() },
    )
    .expect("Could not open the Note Pad window");
    window.set_target_fps(30);
    nvda.speak("Note Pad. Type a note, then press Enter to save it. Up and Down read your notes. Escape quits.");
    while window.is_open() {
        if window.is_key_down(Key::LeftCtrl) && window.is_key_down(Key::Q) {
            break;
        }
        let shift = window.is_key_down(Key::LeftShift) || window.is_key_down(Key::RightShift);
        for k in window.get_keys_pressed(KeyRepeat::Yes) {
            match k {
                Key::Escape => return,
                Key::Enter => {
                    let n = input.trim().to_string();
                    if n.is_empty() {
                        nvda.speak("Type a note first.");
                    } else {
                        notes.push(n);
                        input.clear();
                        save_notes(&notes);
                        sel = notes.len() - 1;
                        msg = format!("Saved. You have {} notes.", notes.len());
                        sound.play(S_SAVE, 0.5);
                        nvda.speak("Note saved.");
                    }
                }
                Key::Up => {
                    if sel > 0 {
                        sel -= 1;
                        nvda.speak(&format!("Note {} of {}. {}", sel + 1, notes.len(), notes[sel]));
                    }
                }
                Key::Down => {
                    if sel + 1 < notes.len() {
                        sel += 1;
                        nvda.speak(&format!("Note {} of {}. {}", sel + 1, notes.len(), notes[sel]));
                    }
                }
                Key::Delete => {
                    if let Some(n) = notes.get(sel).cloned() {
                        notes.remove(sel);
                        save_notes(&notes);
                        if sel >= notes.len() && sel > 0 {
                            sel = notes.len() - 1;
                        }
                        msg = "Note removed.".to_string();
                        nvda.speak(&format!("Removed. {}", n));
                    }
                }
                Key::Backspace => {
                    input.pop();
                }
                _ => {
                    if let Some(ch) = key_char(k, shift) {
                        if input.len() < 120 {
                            input.push(ch);
                        }
                    }
                }
            }
        }
        draw_screen(&mut c, &mut t, &input, &notes, sel, &msg);
        if window.update_with_buffer(&c.buf, W, H).is_err() {
            break;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
}
