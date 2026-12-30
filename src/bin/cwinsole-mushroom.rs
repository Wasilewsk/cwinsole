//! Mushroom Quest - an original, blind-accessible side-scrolling platformer for cwinsole.
//!
//! Controls: Left / Right run, Space or Up jumps (hold for a higher jump), R restarts, Escape quits.
//! Collect 12 golden mushrooms, stomp on Grumps from above, avoid pits, then go to the door.
//! Speech goes through NVDA; all sounds are short WAV effects made by tools/gen_game_sfx.py.

#[path = "../draw.rs"]
mod draw;
#[path = "../nvda.rs"]
mod nvda;

use draw::{rgb, Canvas, Text, H, W};
use minifb::{Key, Window, WindowOptions};
use nvda::Nvda;
use std::io::Cursor;
use std::time::Instant;

const S_JUMP: &[u8] = include_bytes!("../../assets/games/sfx/jump.wav");
const S_COLLECT: &[u8] = include_bytes!("../../assets/games/sfx/collect.wav");
const S_STOMP: &[u8] = include_bytes!("../../assets/games/sfx/stomp.wav");
const S_HURT: &[u8] = include_bytes!("../../assets/games/sfx/hurt.wav");
const S_FALL: &[u8] = include_bytes!("../../assets/games/sfx/fall.wav");
const S_ALERT: &[u8] = include_bytes!("../../assets/games/sfx/alert.wav");
const S_FANFARE: &[u8] = include_bytes!("../../assets/games/sfx/fanfare.wav");
const S_GAMEOVER: &[u8] = include_bytes!("../../assets/games/sfx/gameover.wav");

struct Sound {
    _stream: Option<rodio::OutputStream>,
    handle: Option<rodio::OutputStreamHandle>,
}

impl Sound {
    fn new(headless: bool) -> Sound {
        if headless {
            return Sound { _stream: None, handle: None };
        }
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

const WORLD_W: f32 = 4200.0;
const GROUND_Y: f32 = 560.0;
const GRAVITY: f32 = 1800.0;
const JUMP_V: f32 = -720.0;
const RUN_SPEED: f32 = 260.0;
const PLAYER_HW: f32 = 15.0;
const PLAYER_H: f32 = 40.0;
const TOTAL_MUSHROOMS: usize = 12;
const DOOR_X: f32 = 4070.0;
const FALL_Y: f32 = 730.0;

const GROUND_SPANS: [(f32, f32); 5] = [
    (0.0, 900.0),
    (1010.0, 1750.0),
    (1880.0, 2700.0),
    (2810.0, 3500.0),
    (3640.0, 4200.0),
];
// Pits are the gaps between the ground spans.
const PITS: [f32; 4] = [900.0, 1750.0, 2700.0, 3500.0];

#[derive(Clone, Copy)]
struct Platform {
    x: f32,
    y: f32,
    w: f32,
}

const PLATFORMS: [Platform; 8] = [
    Platform { x: 300.0, y: 440.0, w: 120.0 },
    Platform { x: 560.0, y: 380.0, w: 110.0 },
    Platform { x: 1100.0, y: 450.0, w: 130.0 },
    Platform { x: 1300.0, y: 360.0, w: 120.0 },
    Platform { x: 1980.0, y: 430.0, w: 120.0 },
    Platform { x: 2240.0, y: 350.0, w: 140.0 },
    Platform { x: 2900.0, y: 440.0, w: 130.0 },
    Platform { x: 3150.0, y: 380.0, w: 120.0 },
];

// Mushroom centers: two are low on the ground, the others sit on platforms.
const MUSHROOM_POS: [(f32, f32); TOTAL_MUSHROOMS] = [
    (250.0, 542.0),
    (360.0, 422.0),
    (615.0, 362.0),
    (800.0, 542.0),
    (1165.0, 432.0),
    (1360.0, 342.0),
    (1560.0, 542.0),
    (2040.0, 412.0),
    (2310.0, 332.0),
    (2560.0, 542.0),
    (2965.0, 422.0),
    (3210.0, 362.0),
];

#[derive(Clone, Copy)]
struct Grump {
    x: f32,
    min_x: f32,
    max_x: f32,
    dir: f32,
    alive: bool,
    squash: f32,
    warned: bool,
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Phase {
    Playing,
    Cleared,
    GameOver,
}

#[derive(Clone, Copy, Default)]
struct Input {
    left: bool,
    right: bool,
    jump_pressed: bool,
    jump_released: bool,
}

struct Game {
    // player
    x: f32,
    y: f32, // feet position
    vx: f32,
    vy: f32,
    on_ground: bool,
    jump_cut: bool,
    facing: f32,
    invuln: f32,
    last_safe_x: f32,
    // level
    grumps: Vec<Grump>,
    collected: Vec<bool>,
    mushroom_count: usize,
    hearts: u8,
    pit_warned: Vec<bool>,
    // status
    phase: Phase,
    timer: f32,
    door_cd: f32,
    step_cd: f32,
    speech: Vec<String>,
}

impl Game {
    fn new() -> Game {
        Game {
            x: 90.0,
            y: GROUND_Y,
            vx: 0.0,
            vy: 0.0,
            on_ground: true,
            jump_cut: false,
            facing: 1.0,
            invuln: 0.0,
            last_safe_x: 90.0,
            grumps: vec![
                Grump { x: 720.0, min_x: 600.0, max_x: 850.0, dir: 1.0, alive: true, squash: 0.0, warned: false },
                Grump { x: 1340.0, min_x: 1180.0, max_x: 1500.0, dir: -1.0, alive: true, squash: 0.0, warned: false },
                Grump { x: 2180.0, min_x: 1960.0, max_x: 2400.0, dir: 1.0, alive: true, squash: 0.0, warned: false },
                Grump { x: 2900.0, min_x: 2860.0, max_x: 3000.0, dir: -1.0, alive: true, squash: 0.0, warned: false },
                Grump { x: 3850.0, min_x: 3760.0, max_x: 4000.0, dir: 1.0, alive: true, squash: 0.0, warned: false },
            ],
            collected: vec![false; TOTAL_MUSHROOMS],
            mushroom_count: 0,
            hearts: 3,
            pit_warned: vec![false; PITS.len()],
            phase: Phase::Playing,
            timer: 0.0,
            door_cd: 0.0,
            step_cd: 0.0,
            speech: Vec::new(),
        }
    }

    fn say(&mut self, s: &str, out: &mut Vec<String>, speak: bool) {
        self.speech.push(s.to_string());
        if self.speech.len() > 300 {
            self.speech.remove(0);
        }
        if speak {
            out.push(s.to_string());
        }
    }

    /// Top surface under the player's x that the player just landed on this tick.
    fn landing_surface(&self, x: f32, old_y: f32, new_y: f32, vy: f32) -> Option<f32> {
        if vy < 0.0 {
            return None;
        }
        let mut best: Option<f32> = None;
        // ground
        for (a, b) in GROUND_SPANS {
            if x >= a - 4.0 && x <= b + 4.0 && old_y <= GROUND_Y + 0.6 && new_y >= GROUND_Y {
                best = Some(match best {
                    Some(v) => v.min(GROUND_Y),
                    None => GROUND_Y,
                });
            }
        }
        // floating platforms
        for p in PLATFORMS {
            if x >= p.x - 4.0 && x <= p.x + p.w + 4.0 && old_y <= p.y + 0.6 && new_y >= p.y {
                best = Some(match best {
                    Some(v) => v.min(p.y),
                    None => p.y,
                });
            }
        }
        best
    }

    fn on_ground_span(x: f32) -> Option<(f32, f32)> {
        for (a, b) in GROUND_SPANS {
            if x >= a && x <= b {
                return Some((a, b));
            }
        }
        None
    }

    fn tick(&mut self, dt: f32, input: Input, speak_out: &mut Vec<String>, speak: bool, sounds: &mut Vec<&'static str>) {
        if self.phase != Phase::Playing {
            return;
        }
        self.timer += dt;
        self.door_cd = (self.door_cd - dt).max(0.0);
        self.invuln = (self.invuln - dt).max(0.0);
        self.step_cd = (self.step_cd - dt).max(0.0);

        // ---- horizontal movement ----
        let want = (if input.right { 1.0 } else { 0.0 }) - (if input.left { 1.0 } else { 0.0 });
        if want != 0.0 {
            self.facing = want;
            self.vx += (want * RUN_SPEED - self.vx) * (dt * 12.0).min(1.0);
        } else {
            self.vx += (0.0 - self.vx) * (dt * 14.0).min(1.0);
        }

        // ---- jump ----
        if self.on_ground && input.jump_pressed {
            self.vy = JUMP_V;
            self.on_ground = false;
            self.jump_cut = false;
            sounds.push("jump");
        }
        // short hop when the jump key is let go early
        if !self.on_ground && input.jump_released && !self.jump_cut && self.vy < -260.0 {
            self.vy *= 0.55;
            self.jump_cut = true;
        }
        self.vy += GRAVITY * dt;
        if self.vy > 1400.0 {
            self.vy = 1400.0;
        }

        // ---- integrate with simple surface collision ----
        let old_y = self.y;
        let old_x = self.x;
        self.x = (self.x + self.vx * dt).clamp(PLAYER_HW, WORLD_W - PLAYER_HW);
        let _ = old_x;
        self.y += self.vy * dt;
        let was_on_ground = self.on_ground;
        let had_vy = self.vy;
        if let Some(sy) = self.landing_surface(self.x, old_y, self.y, self.vy) {
            self.y = sy;
            self.vy = 0.0;
            self.on_ground = true;
            self.jump_cut = false;
            if !was_on_ground && had_vy > 150.0 {
                sounds.push("land");
            }
        } else {
            self.on_ground = false;
        }

        // remember a safe place to come back to after a pit fall
        if self.on_ground {
            if let Some((a, b)) = Self::on_ground_span(self.x) {
                if self.x > a + 30.0 && self.x < b - 30.0 {
                    self.last_safe_x = self.x;
                }
            }
        }

        // ---- Grumps move ----
        for g in &mut self.grumps {
            if !g.alive {
                if g.squash > 0.0 {
                    g.squash -= dt;
                }
                continue;
            }
            g.x += g.dir * 55.0 * dt;
            if g.x > g.max_x {
                g.x = g.max_x;
                g.dir = -1.0;
            }
            if g.x < g.min_x {
                g.x = g.min_x;
                g.dir = 1.0;
            }
        }

        // ---- Grump collisions ----
        let mut got_stomp = false;
        let mut got_hurt = false;
        for g in &mut self.grumps {
            if !g.alive {
                continue;
            }
            let dx = (self.x - g.x).abs();
            if dx > 27.0 {
                continue;
            }
            let top = GROUND_Y - 30.0;
            // feet just crossed the top of the Grump while falling
            if self.vy > 0.0 && old_y <= top + 10.0 && self.y >= top - 2.0 && self.y <= GROUND_Y - 8.0 {
                g.alive = false;
                g.squash = 0.45;
                self.vy = -460.0;
                self.on_ground = false;
                got_stomp = true;
                break;
            }
            // side hit
            if self.y > top + 6.0 && self.y <= GROUND_Y + 2.0 && self.invuln <= 0.0 && self.phase == Phase::Playing {
                got_hurt = true;
                break;
            }
        }
        if got_stomp {
            sounds.push("stomp");
            self.say("Stomp!", speak_out, speak);
        }
        if got_hurt {
            if self.x > 0.0 {
                self.vx = -self.facing * 200.0;
            }
            self.hurt(speak_out, speak, sounds);
        }

        if self.phase != Phase::Playing {
            return;
        }

        // ---- pit fall ----
        if self.y > FALL_Y {
            let safe = self.last_safe_x;
            self.x = safe;
            self.y = GROUND_Y;
            self.vx = 0.0;
            self.vy = 0.0;
            self.on_ground = true;
            self.jump_cut = false;
            self.invuln = 1.3;
            sounds.push("fall");
            self.hearts = self.hearts.saturating_sub(1);
            if self.hearts == 0 {
                self.game_over(speak_out, speak, sounds);
                return;
            }
            let n = self.hearts;
            self.say(&format!("You fell! Back to safe ground. {} {} left.", n, if n == 1 { "heart" } else { "hearts" }), speak_out, speak);
            return;
        }

        // ---- mushroom pickups ----
        for i in 0..TOTAL_MUSHROOMS {
            if self.collected[i] {
                continue;
            }
            let (mx, my) = MUSHROOM_POS[i];
            let dx = self.x - mx;
            let dy = (self.y - PLAYER_H * 0.5) - my;
            if dx * dx + dy * dy < 34.0 * 34.0 {
                self.collected[i] = true;
                self.mushroom_count += 1;
                let n = self.mushroom_count;
                sounds.push("collect");
                if n == TOTAL_MUSHROOMS {
                    self.say("Mushroom 12 of 12. All mushrooms found! Go to the door.", speak_out, speak);
                } else {
                    self.say(&format!("Mushroom {} of {}.", n, TOTAL_MUSHROOMS), speak_out, speak);
                }
            }
        }

        // ---- warnings (short, once each) ----
        for i in 0..PITS.len() {
            if !self.pit_warned[i] {
                let edge = PITS[i];
                if self.x < edge && edge - self.x < 170.0 && self.x > edge - 190.0 && self.on_ground {
                    self.pit_warned[i] = true;
                    sounds.push("alert");
                    self.say("Pit ahead. Jump!", speak_out, speak);
                }
            }
        }
        let mut grump_warn = false;
        for g in &mut self.grumps {
            if !g.alive {
                continue;
            }
            if !g.warned && g.x - self.x > 0.0 && g.x - self.x < 200.0 {
                g.warned = true;
                grump_warn = true;
            } else if g.warned && g.x < self.x - 40.0 {
                g.warned = false;
            }
        }
        if grump_warn {
            sounds.push("alert");
            self.say("Grump ahead.", speak_out, speak);
        }

        // ---- goal door ----
        if self.x > DOOR_X - 20.0 {
            if self.mushroom_count >= TOTAL_MUSHROOMS {
                self.phase = Phase::Cleared;
                sounds.push("fanfare");
                let secs = self.timer.round() as i32;
                self.say(
                    &format!(
                        "Level clear! You found all 12 mushrooms in {} seconds with {} {} left. Press R to play again, Escape to quit.",
                        secs, self.hearts, if self.hearts == 1 { "heart" } else { "hearts" }
                    ),
                    speak_out,
                    speak,
                );
            } else if self.door_cd <= 0.0 {
                self.door_cd = 2.5;
                self.say(
                    &format!("The door is locked. {} more {} to find.", TOTAL_MUSHROOMS - self.mushroom_count, if TOTAL_MUSHROOMS - self.mushroom_count == 1 { "mushroom" } else { "mushrooms" }),
                    speak_out,
                    speak,
                );
            }
        }
    }

    fn hurt(&mut self, speak_out: &mut Vec<String>, speak: bool, sounds: &mut Vec<&'static str>) {
        self.invuln = 1.4;
        self.hearts = self.hearts.saturating_sub(1);
        sounds.push("hurt");
        if self.hearts == 0 {
            self.game_over(speak_out, speak, sounds);
            return;
        }
        let n = self.hearts;
        self.say(&format!("Ouch. {} {} left.", n, if n == 1 { "heart" } else { "hearts" }), speak_out, speak);
    }

    fn game_over(&mut self, speak_out: &mut Vec<String>, speak: bool, sounds: &mut Vec<&'static str>) {
        self.phase = Phase::GameOver;
        sounds.push("gameover");
        self.say(
            &format!("Game over. You found {} of 12 mushrooms. Press R to try again, Escape to quit.", self.mushroom_count),
            speak_out,
            speak,
        );
    }
}

// ---------------- drawing ----------------

fn draw_mushroom(c: &mut Canvas, x: i32, y: i32, r: i32) {
    c.round_rect(x - r + 1, y - r + 1, r * 2, r, r, rgb(160, 110, 20));
    c.round_rect(x - r, y - r, r * 2, r, r, rgb(255, 205, 40));
    c.round_rect(x - r + 2, y - r + 2, r, r - 4, r / 2, rgb(255, 240, 150));
    c.round_rect(x - r / 2, y, r, r, 4, rgb(245, 235, 205));
    c.round_rect(x - r / 2 - 2, y - 1, r + 4, 5, 2, rgb(200, 185, 150));
    // little shine
    c.round_rect(x - r / 2, y - r + 4, 6, 6, 3, rgb(255, 255, 230));
}

fn draw_grump(c: &mut Canvas, sx: i32, gy: i32, squash: bool, t: f32) {
    if squash {
        c.round_rect(sx - 20, gy - 12, 40, 12, 6, rgb(120, 80, 40));
        return;
    }
    let bob = ((t * 8.0).sin() * 2.0) as i32;
    c.round_rect(sx - 17, gy - 30 + bob, 34, 28, 12, rgb(150, 95, 45));
    c.round_rect(sx - 17, gy - 16 + bob, 34, 14, 8, rgb(110, 70, 30));
    c.round_rect(sx - 12, gy - 4, 12, 5, 2, rgb(70, 45, 20));
    c.round_rect(sx + 2, gy - 4, 12, 5, 2, rgb(70, 45, 20));
    // angry eyes
    c.round_rect(sx - 10, gy - 22 + bob, 8, 7, 3, rgb(255, 255, 240));
    c.round_rect(sx + 3, gy - 22 + bob, 8, 7, 3, rgb(255, 255, 240));
    c.round_rect(sx - 8, gy - 20 + bob, 4, 4, 2, rgb(20, 20, 20));
    c.round_rect(sx + 5, gy - 20 + bob, 4, 4, 2, rgb(20, 20, 20));
    c.round_rect(sx - 13, gy - 27 + bob, 9, 3, 1, rgb(70, 40, 20));
    c.round_rect(sx + 4, gy - 27 + bob, 9, 3, 1, rgb(70, 40, 20));
}

fn draw_player(c: &mut Canvas, sx: i32, gy: i32, facing: f32, on_ground: bool, invuln: f32, t: f32) {
    if invuln > 0.0 && ((t * 16.0) as i32) % 2 == 0 {
        return;
    }
    // feet
    let step = if on_ground { ((t * 14.0).sin() * 4.0) as i32 } else { 0 };
    c.round_rect(sx - 13, gy - 7, 11, 7, 3, rgb(60, 45, 35));
    c.round_rect(sx + 2, gy - 7, 11, 7, 3, rgb(60, 45, 35));
    let _ = step;
    // body (original explorer outfit: teal tunic and red scarf)
    c.round_rect(sx - 12, gy - 30, 24, 24, 8, rgb(0, 160, 150));
    c.round_rect(sx - 12, gy - 27, 24, 6, 3, rgb(230, 60, 50));
    // head
    c.round_rect(sx - 11, gy - 47, 22, 20, 9, rgb(255, 214, 170));
    // explorer hat
    c.round_rect(sx - 15, gy - 52, 30, 9, 4, rgb(40, 110, 90));
    c.round_rect(sx - 9, gy - 58, 18, 10, 5, rgb(40, 110, 90));
    c.round_rect(facing as i32 * 3 + sx - 9, gy - 57, 18, 4, 2, rgb(250, 220, 90));
    // eyes
    let ex = if facing >= 0.0 { 2 } else { -6 };
    c.round_rect(sx + ex, gy - 43, 5, 6, 2, rgb(25, 25, 30));
    c.round_rect(sx + ex + if facing >= 0.0 { -7 } else { 9 }, gy - 43, 5, 6, 2, rgb(25, 25, 30));
}

fn draw_game(c: &mut Canvas, t: &mut Text, g: &Game, banner: &str) {
    // sky
    c.gradient_v(rgb(110, 190, 250), rgb(205, 235, 255));
    // sun and clouds (slow parallax)
    let cam = (g.x - 520.0).clamp(0.0, WORLD_W - W as f32);
    c.round_rect(1010, 110, 84, 84, 42, rgb(255, 236, 150));
    c.round_rect(1024, 124, 56, 56, 28, rgb(255, 248, 200));
    let cloud = |c: &mut Canvas, x: i32, y: i32, s: i32| {
        c.round_rect(x, y, 90 * s, 30 * s, 15 * s, rgb(250, 252, 255));
        c.round_rect(x + 22 * s, y - 16 * s, 50 * s, 34 * s, 17 * s, rgb(250, 252, 255));
    };
    cloud(c, 160 - (cam * 0.25) as i32, 120, 1);
    cloud(c, 520 - (cam * 0.25) as i32, 90, 1);
    cloud(c, 900 - (cam * 0.25) as i32 + 400, 150, 1);
    // far hills (parallax)
    let off = (cam * 0.4) as i32;
    for i in 0..6 {
        let hx = i * 320 - (off % 320) - 60;
        c.round_rect(hx, 430, 260, 160, 100, rgb(96, 170, 110));
        c.round_rect(hx + 30, 410, 200, 160, 90, rgb(110, 186, 122));
    }

    // ground spans and platforms
    let sx = |wx: f32| (wx - cam) as i32;
    for (a, b) in GROUND_SPANS {
        let x0 = sx(a);
        let x1 = sx(b);
        if x1 < -20 || x0 > W as i32 + 20 {
            continue;
        }
        c.rect(x0, GROUND_Y as i32, x1 - x0, 12, rgb(80, 175, 80));
        c.rect(x0, GROUND_Y as i32 + 12, x1 - x0, H as i32, rgb(120, 82, 50));
        c.rect(x0, GROUND_Y as i32 + 12, x1 - x0, 6, rgb(96, 64, 38));
        for k in 0..20 {
            let tx = x0 + k * 36 + 8;
            if tx > x1 - 10 {
                break;
            }
            c.round_rect(tx, GROUND_Y as i32 + 26, 8, 8, 3, rgb(150, 108, 70));
        }
    }
    // pits: dark depth marks at the bottom
    for p in PITS {
        let x0 = sx(p);
        let x1 = sx(p + 110.0);
        if x1 < 0 || x0 > W as i32 {
            continue;
        }
        c.rect(x0, GROUND_Y as i32, x1 - x0, 6, rgb(60, 40, 25));
        c.rect(x0, GROUND_Y as i32 + 6, x1 - x0, H as i32, rgb(34, 26, 40));
    }
    // platforms
    for p in PLATFORMS {
        let x0 = sx(p.x);
        let w = p.w as i32;
        if x0 + w < 0 || x0 > W as i32 {
            continue;
        }
        c.rect(x0, p.y as i32, w, 10, rgb(130, 200, 90));
        c.rect(x0, p.y as i32 + 10, w, 20, rgb(120, 82, 50));
        c.rect(x0, p.y as i32 + 10, w, 5, rgb(96, 64, 38));
    }
    // door
    let dx = sx(DOOR_X);
    if dx > -60 && dx < W as i32 + 60 {
        let open = g.mushroom_count >= TOTAL_MUSHROOMS;
        c.round_rect(dx - 4, 464, 48, 96, 10, rgb(70, 46, 28));
        c.round_rect(dx, 468, 40, 92, 8, if open { rgb(255, 205, 90) } else { rgb(120, 80, 45) });
        c.round_rect(dx + 4, 474, 32, 40, 6, if open { rgb(255, 236, 160) } else { rgb(95, 62, 34) });
        c.round_rect(dx + 28, 516, 8, 8, 4, rgb(240, 210, 80));
        if open {
            c.round_rect(dx - 10, 440, 60, 26, 8, rgb(40, 140, 70));
            t.draw(c, (dx - 4) as f32, 442.0, "OPEN", 18.0, rgb(255, 255, 255));
        }
    }
    // mushrooms
    for i in 0..TOTAL_MUSHROOMS {
        if g.collected[i] {
            continue;
        }
        let (mx, my) = MUSHROOM_POS[i];
        let px = sx(mx);
        if px < -30 || px > W as i32 + 30 {
            continue;
        }
        draw_mushroom(c, px, my as i32, 15);
    }
    // grumps
    for gr in &g.grumps {
        let px = sx(gr.x);
        if px < -40 || px > W as i32 + 40 {
            continue;
        }
        if gr.alive || gr.squash > 0.0 {
            draw_grump(c, px, GROUND_Y as i32, !gr.alive, g.timer + gr.x * 0.01);
        }
    }
    // player
    let pxs = sx(g.x);
    draw_player(c, pxs, g.y as i32, g.facing, g.on_ground, g.invuln, g.timer);

    // ---- HUD ----
    c.rect(0, 0, W as i32, 70, rgb(22, 28, 44));
    c.rect(0, 70, W as i32, 3, rgb(255, 205, 40));
    draw_mushroom(c, 34, 34, 13);
    t.draw(c, 56.0, 14.0, &format!("{}/{}", g.mushroom_count, TOTAL_MUSHROOMS), 32.0, rgb(255, 226, 110));
    for h in 0..3 {
        let full = (h as u8) < g.hearts;
        let x = 210 + h * 40;
        c.round_rect(x, 20, 28, 26, 9, if full { rgb(230, 60, 70) } else { rgb(70, 76, 96) });
        c.round_rect(x, 20, 14, 12, 8, if full { rgb(230, 60, 70) } else { rgb(70, 76, 96) });
        c.round_rect(x + 14, 20, 14, 12, 8, if full { rgb(230, 60, 70) } else { rgb(70, 76, 96) });
        if full {
            c.round_rect(x + 6, 26, 6, 6, 3, rgb(255, 200, 205));
        }
    }
    // progress bar
    let bx = 360;
    let bw = 560;
    c.round_rect(bx, 28, bw, 14, 7, rgb(55, 62, 86));
    c.progress(bx, 28, bw, 14, (g.x / WORLD_W).clamp(0.0, 1.0), rgb(255, 205, 40), rgb(55, 62, 86));
    t.draw(c, (bx + bw + 16) as f32, 20.0, &format!("{}m", (g.x / 10.0) as i32), 24.0, rgb(190, 205, 230));
    let secs = g.timer as i32;
    t.draw_right(c, (W - 24) as f32, 18.0, &format!("{}:{:02}", secs / 60, secs % 60), 28.0, rgb(220, 228, 245));
    t.draw(c, 24.0, 78.0, "Mushroom Quest", 18.0, rgb(40, 90, 130));

    if g.phase == Phase::Cleared {
        c.blend_rect(0, 74, W as i32, H as i32 - 74, rgb(0, 0, 0), 0.55);
        t.draw_centered(c, W as f32 / 2.0, 240.0, "LEVEL CLEAR!", 62.0, rgb(255, 226, 110));
        t.draw_centered(c, W as f32 / 2.0, 330.0, &format!("All 12 mushrooms found in {} seconds", g.timer.round() as i32), 34.0, rgb(255, 255, 255));
        t.draw_centered(c, W as f32 / 2.0, 390.0, "Press R to play again, Escape to quit.", 28.0, rgb(215, 225, 240));
    }
    if g.phase == Phase::GameOver {
        c.blend_rect(0, 74, W as i32, H as i32 - 74, rgb(0, 0, 0), 0.6);
        t.draw_centered(c, W as f32 / 2.0, 250.0, "GAME OVER", 66.0, rgb(255, 110, 110));
        t.draw_centered(c, W as f32 / 2.0, 340.0, &format!("You found {} of 12 mushrooms", g.mushroom_count), 34.0, rgb(255, 255, 255));
        t.draw_centered(c, W as f32 / 2.0, 400.0, "Press R to try again, Escape to quit.", 28.0, rgb(215, 225, 240));
    }
    if !banner.is_empty() && g.phase == Phase::Playing {
        c.round_rect(220, H as i32 - 64, W as i32 - 440, 44, 12, rgb(18, 22, 34));
        t.draw_centered(c, W as f32 / 2.0, (H - 56) as f32, banner, 22.0, rgb(240, 240, 250));
    }
}

// ---------------- banner ----------------

fn save_banner(out: &str) -> i32 {
    let mut c = Canvas::new(520, 300);
    c.gradient_v(rgb(110, 190, 250), rgb(210, 238, 255));
    // hills
    c.round_rect(-40, 210, 300, 180, 110, rgb(100, 176, 114));
    c.round_rect(280, 230, 320, 160, 100, rgb(112, 188, 124));
    // ground
    c.rect(0, 262, 520, 12, rgb(80, 175, 80));
    c.rect(0, 274, 520, 26, rgb(120, 82, 50));
    // big mushroom
    c.round_rect(168, 130, 184, 92, 46, rgb(170, 116, 20));
    c.round_rect(170, 126, 180, 92, 46, rgb(255, 205, 40));
    c.round_rect(200, 142, 52, 40, 20, rgb(255, 240, 160));
    c.round_rect(226, 216, 68, 60, 16, rgb(245, 235, 205));
    c.round_rect(214, 212, 92, 18, 9, rgb(200, 185, 150));
    c.round_rect(196, 180, 14, 14, 7, rgb(255, 255, 235));
    // little player
    c.round_rect(404, 214, 44, 34, 12, rgb(0, 160, 150));
    c.round_rect(404, 218, 44, 9, 4, rgb(230, 60, 50));
    c.round_rect(408, 190, 36, 30, 13, rgb(255, 214, 170));
    c.round_rect(402, 180, 48, 14, 6, rgb(40, 110, 90));
    c.round_rect(414, 174, 24, 14, 6, rgb(40, 110, 90));
    c.round_rect(424, 200, 7, 8, 3, rgb(25, 25, 30));
    c.round_rect(414, 200, 7, 8, 3, rgb(25, 25, 30));
    let mut t = Text::load();
    t.draw_centered(&mut c, 260.0, 14.0, "MUSHROOM QUEST", 44.0, rgb(255, 235, 100));
    t.draw_centered(&mut c, 260.0, 68.0, "Find 12 golden mushrooms", 24.0, rgb(255, 255, 255));
    t.draw_centered(&mut c, 260.0, 280.0, "cwinsole games  -  free, spoken, accessible", 14.0, rgb(40, 70, 110));
    let rgba: Vec<u8> = c.buf.iter().flat_map(|p| [((p >> 16) & 255) as u8, ((p >> 8) & 255) as u8, (p & 255) as u8, 255u8]).collect();
    if let Some(dir) = std::path::Path::new(out).parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    match image::save_buffer_with_format(out, &rgba, c.w as u32, c.h as u32, image::ColorType::Rgba8, image::ImageFormat::Png) {
        Ok(_) => {
            println!("banner saved: {}", out);
            0
        }
        Err(e) => {
            eprintln!("banner failed: {}", e);
            1
        }
    }
}

// ---------------- selftest ----------------

fn selftest() -> i32 {
    let dt = 1.0 / 60.0;
    let mut fails = 0;
    let mut check = |name: &str, ok: bool, extra: &str| {
        println!("{} {}{}", if ok { "PASS" } else { "FAIL" }, name, if extra.is_empty() { String::new() } else { format!(" ({})", extra) });
        if !ok {
            fails += 1;
        }
    };

    // 1) jump: player leaves the ground and comes back down
    let mut g = Game::new();
    let mut sp: Vec<String> = Vec::new();
    let mut snd: Vec<&'static str> = Vec::new();
    let mut inp = Input::default();
    inp.jump_pressed = true;
    g.tick(dt, inp, &mut sp, false, &mut snd);
    let rose = g.y < GROUND_Y - 2.0 && !g.on_ground;
    let had_jump_sound = snd.contains(&"jump");
    let mut landed = false;
    for _ in 0..120 {
        g.tick(dt, Input::default(), &mut sp, false, &mut snd);
        if snd.contains(&"land") {
            landed = true;
        }
    }
    check("jump and land", rose && had_jump_sound && landed && (g.y - GROUND_Y).abs() < 0.5 && g.on_ground, &format!("y={:.1}", g.y));

    // 2) all 12 mushrooms have a surface under them
    let mut supported = true;
    for (mx, my) in MUSHROOM_POS {
        let mut best: Option<f32> = None;
        for (a, b) in GROUND_SPANS {
            if mx >= a && mx <= b {
                best = Some(GROUND_Y);
            }
        }
        for p in PLATFORMS {
            if mx >= p.x && mx <= p.x + p.w {
                let v = p.y;
                if best.map(|b: f32| v < b).unwrap_or(true) {
                    best = Some(v);
                }
            }
        }
        match best {
            Some(sy) => {
                let gap = sy - my;
                if gap < 0.0 || gap > 25.0 {
                    supported = false;
                }
            }
            None => supported = false,
        }
    }
    check("all 12 mushrooms sit on a surface", supported, "");

    // 3) every platform is reachable: lowest from the ground, the others from another surface
    let mut reach_ok = true;
    let mut problems = Vec::new();
    for p in PLATFORMS {
        let h = GROUND_Y - p.y;
        if h <= 140.0 {
            continue;
        }
        // find a lower surface within horizontal jump reach (~220 px) whose top is 20..140 px below this one
        let mut ok = false;
        for q in PLATFORMS {
            if (q.y - p.y).abs() < 1.0 && (q.x - p.x).abs() < 1.0 {
                continue;
            }
            let dy = q.y - p.y;
            if dy >= 20.0 && dy <= 140.0 {
                let gap = (q.x - (p.x + p.w)).max(p.x - (q.x + q.w));
                if gap <= 170.0 {
                    ok = true;
                }
            }
        }
        if !ok {
            reach_ok = false;
            problems.push(format!("plat at {:.0},{:.0}", p.x, p.y));
        }
    }
    check("floating platforms are reachable", reach_ok, &problems.join(" "));

    // 4) mushroom collect
    let mut g = Game::new();
    let mut sp: Vec<String> = Vec::new();
    let mut snd: Vec<&'static str> = Vec::new();
    g.x = MUSHROOM_POS[0].0;
    g.y = GROUND_Y;
    g.tick(dt, Input::default(), &mut sp, false, &mut snd);
    check("mushroom pickup speaks count", g.mushroom_count == 1 && g.speech.iter().any(|s| s == "Mushroom 1 of 12.") && snd.contains(&"collect"), "");

    // 5) stomp a Grump from above
    let mut g = Game::new();
    let mut sp: Vec<String> = Vec::new();
    let mut snd: Vec<&'static str> = Vec::new();
    g.x = g.grumps[0].x;
    g.y = GROUND_Y - 34.0;
    g.vy = 220.0;
    g.on_ground = false;
    g.tick(dt, Input::default(), &mut sp, false, &mut snd);
    check("stomp works and bounces", !g.grumps[0].alive && g.vy < 0.0 && g.speech.iter().any(|s| s == "Stomp!") && g.hearts == 3, &format!("vy={:.0}", g.vy));

    // 6) side hit loses a heart
    let mut g = Game::new();
    let mut sp: Vec<String> = Vec::new();
    let mut snd: Vec<&'static str> = Vec::new();
    g.x = g.grumps[0].x + 5.0;
    g.y = GROUND_Y;
    g.on_ground = true;
    g.tick(dt, Input::default(), &mut sp, false, &mut snd);
    check("side hit hurts and speaks hearts", g.hearts == 2 && g.speech.iter().any(|s| s == "Ouch. 2 hearts left.") && snd.contains(&"hurt"), &format!("hearts={}", g.hearts));

    // 7) pit fall: lose a heart and go back to safe ground
    let mut g = Game::new();
    let mut sp: Vec<String> = Vec::new();
    let mut snd: Vec<&'static str> = Vec::new();
    g.last_safe_x = 500.0;
    g.x = 950.0;
    g.y = FALL_Y + 5.0;
    g.vy = 300.0;
    g.on_ground = false;
    g.tick(dt, Input::default(), &mut sp, false, &mut snd);
    check("pit fall respawns and loses a heart", g.hearts == 2 && (g.x - 500.0).abs() < 1.0 && (g.y - GROUND_Y).abs() < 1.0 && g.speech.iter().any(|s| s.starts_with("You fell!")), "");

    // 8) locked door, then cleared door
    let mut g = Game::new();
    let mut sp: Vec<String> = Vec::new();
    let mut snd: Vec<&'static str> = Vec::new();
    g.x = DOOR_X + 5.0;
    g.y = GROUND_Y;
    g.invuln = 5.0;
    g.grumps.clear();
    g.tick(dt, Input::default(), &mut sp, false, &mut snd);
    let locked = g.phase == Phase::Playing && g.speech.iter().any(|s| s.starts_with("The door is locked."));
    g.mushroom_count = TOTAL_MUSHROOMS;
    g.door_cd = 0.0;
    g.tick(dt, Input::default(), &mut sp, false, &mut snd);
    check("door locked until all mushrooms, then clear", locked && g.phase == Phase::Cleared && snd.contains(&"fanfare") && g.speech.iter().any(|s| s.starts_with("Level clear!")), "");

    // 9) game over at zero hearts
    let mut g = Game::new();
    g.hearts = 1;
    let mut sp: Vec<String> = Vec::new();
    let mut snd: Vec<&'static str> = Vec::new();
    g.x = g.grumps[0].x + 5.0;
    g.y = GROUND_Y;
    g.on_ground = true;
    g.tick(dt, Input::default(), &mut sp, false, &mut snd);
    check("game over at zero hearts", g.phase == Phase::GameOver && g.speech.iter().any(|s| s.starts_with("Game over.")) && snd.contains(&"gameover"), "");

    // 10) scripted run: run right and jump the first pit
    let mut g = Game::new();
    g.x = 820.0;
    g.last_safe_x = 820.0;
    g.grumps.clear();
    let mut sp: Vec<String> = Vec::new();
    let mut snd: Vec<&'static str> = Vec::new();
    let mut cleared_pit = false;
    let mut jumped = false;
    for _ in 0..600 {
        let mut need_jump = false;
        for p in PITS {
            let dx = p - g.x;
            if dx > 4.0 && dx < 60.0 {
                need_jump = true;
            }
        }
        let jp = need_jump && g.on_ground;
        if jp {
            jumped = true;
        }
        let inp = Input { right: true, jump_pressed: jp, ..Default::default() };
        g.tick(dt, inp, &mut sp, false, &mut snd);
        if g.x > 1040.0 && g.y <= GROUND_Y + 1.0 {
            cleared_pit = true;
            break;
        }
    }
    check("scripted run jumps the first pit", jumped && cleared_pit && g.hearts == 3, &format!("x={:.0} hearts={}", g.x, g.hearts));

    if fails == 0 {
        println!("ALL MUSHROOM SELFTESTS PASSED");
        0
    } else {
        println!("MUSHROOM SELFTEST FAILURES: {}", fails);
        1
    }
}

// ---------------- main ----------------

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if let Some(i) = args.iter().position(|a| a == "--banner") {
        let out = args.get(i + 1).cloned().unwrap_or_else(|| "quest-banner.png".to_string());
        std::process::exit(save_banner(&out));
    }
    if args.iter().any(|a| a == "--selftest") {
        std::process::exit(selftest());
    }

    let mut window = match Window::new("Mushroom Quest", W, H, WindowOptions { resize: false, ..WindowOptions::default() }) {
        Ok(w) => w,
        Err(e) => {
            eprintln!("Could not open the window: {}", e);
            std::process::exit(1);
        }
    };
    window.set_target_fps(60);
    let mut canvas = Canvas::new(W, H);
    let mut text = Text::load();
    let speaker = Nvda::load("");
    let sound = Sound::new(false);
    let mut g = Game::new();
    speaker.speak("Mushroom Quest. Collect 12 golden mushrooms and go to the door. Left and Right move. Space or Up jumps. Hold Space for a higher jump. R restarts, Escape quits.");

    let mut last = Instant::now();
    let mut prev_jump = false;
    let mut prev_r = false;
    let mut banner = String::new();
    let mut banner_until = 0.0f32;
    while window.is_open() && !window.is_key_down(Key::Escape) {
        let now = Instant::now();
        let dt = (now - last).as_secs_f32().clamp(0.0, 0.05);
        last = now;

        let r_down = window.is_key_down(Key::R);
        if r_down && !prev_r {
            g = Game::new();
            speaker.speak("New game. Collect 12 golden mushrooms and go to the door.");
            banner.clear();
            banner_until = 0.0;
        }
        prev_r = r_down;

        let jump_down = window.is_key_down(Key::Space) || window.is_key_down(Key::Up) || window.is_key_down(Key::W);
        let inp = Input {
            left: window.is_key_down(Key::Left) || window.is_key_down(Key::A),
            right: window.is_key_down(Key::Right) || window.is_key_down(Key::D),
            jump_pressed: jump_down && !prev_jump,
            jump_released: !jump_down && prev_jump,
        };
        prev_jump = jump_down;

        let mut speak_out: Vec<String> = Vec::new();
        let mut cues: Vec<&'static str> = Vec::new();
        g.tick(dt, inp, &mut speak_out, false, &mut cues);
        for s in speak_out {
            speaker.speak(&s);
            banner = s;
            banner_until = g.timer + 2.6;
        }
        for key in cues {
            match key {
                "jump" => sound.play(S_JUMP, 0.5),
                "land" => sound.play(S_STOMP, 0.22),
                "stomp" => sound.play(S_STOMP, 0.6),
                "collect" => sound.play(S_COLLECT, 0.55),
                "hurt" => sound.play(S_HURT, 0.55),
                "fall" => sound.play(S_FALL, 0.55),
                "alert" => sound.play(S_ALERT, 0.4),
                "fanfare" => sound.play(S_FANFARE, 0.6),
                "gameover" => sound.play(S_GAMEOVER, 0.6),
                _ => {}
            }
        }
        if g.timer > banner_until {
            banner.clear();
        }
        draw_game(&mut canvas, &mut text, &g, &banner);
        if window.update_with_buffer(&canvas.buf, W, H).is_err() {
            break;
        }
    }
}
