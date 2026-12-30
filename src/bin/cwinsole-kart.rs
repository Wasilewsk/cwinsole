//! Turbo Kart: Mushroom Rally - an original, blind-accessible kart racer for cwinsole.
//!
//! Controls: Left / Right steer, Space or Enter uses your item, R restarts, Escape quits.
//! You auto-accelerate. Stay on the road for 3 laps against 3 rivals.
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

const S_COUNT: &[u8] = include_bytes!("../../assets/games/sfx/countdown.wav");
const S_ITEM_BOX: &[u8] = include_bytes!("../../assets/games/sfx/item_box.wav");
const S_ITEM_USE: &[u8] = include_bytes!("../../assets/games/sfx/item_use.wav");
const S_BOOST: &[u8] = include_bytes!("../../assets/games/sfx/boost.wav");
const S_HIT: &[u8] = include_bytes!("../../assets/games/sfx/hit.wav");
const S_LAP: &[u8] = include_bytes!("../../assets/games/sfx/lap.wav");
const S_OFFROAD: &[u8] = include_bytes!("../../assets/games/sfx/offroad.wav");
const S_FANFARE: &[u8] = include_bytes!("../../assets/games/sfx/fanfare.wav");
const S_ENGINE: &[u8] = include_bytes!("../../assets/games/sfx/engine.wav");

// ---------------- sound ----------------

struct Sound {
    _stream: Option<rodio::OutputStream>,
    handle: Option<rodio::OutputStreamHandle>,
    engine: Option<rodio::Sink>,
}

impl Sound {
    fn new(headless: bool) -> Sound {
        if headless {
            return Sound { _stream: None, handle: None, engine: None };
        }
        match rodio::OutputStream::try_default() {
            Ok((s, h)) => Sound { _stream: Some(s), handle: Some(h), engine: None },
            Err(_) => Sound { _stream: None, handle: None, engine: None },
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

    fn engine(&mut self, drive: bool, speed: f32) {
        use rodio::Source;
        if drive {
            if self.engine.is_none() {
                if let Some(h) = &self.handle {
                    if let Ok(sink) = rodio::Sink::try_new(h) {
                        if let Ok(dec) = rodio::Decoder::new(Cursor::new(S_ENGINE)) {
                            sink.append(dec.repeat_infinite());
                            sink.play();
                            self.engine = Some(sink);
                        }
                    }
                }
            }
            if let Some(s) = &self.engine {
                s.set_volume((0.03 + speed * 0.00016).clamp(0.02, 0.11));
            }
        } else if let Some(s) = self.engine.take() {
            s.stop();
        }
    }
}

// ---------------- track ----------------

const HALF_W: f32 = 80.0; // road half width in world pixels
const TOTAL_LAPS: u32 = 3;

struct Track {
    pts: Vec<(f32, f32)>,
    cum: Vec<f32>,
    len: f32,
    curv: Vec<f32>,
}

impl Track {
    fn new() -> Track {
        // Closed circuit, clockwise on screen. A mix of fast straights and sharp turns.
        let pts: Vec<(f32, f32)> = vec![
            (330.0, 330.0),
            (700.0, 250.0),
            (1080.0, 280.0),
            (1300.0, 420.0),
            (1330.0, 620.0),
            (1180.0, 780.0),
            (930.0, 790.0),
            (800.0, 660.0),
            (650.0, 560.0),
            (430.0, 660.0),
            (220.0, 640.0),
            (170.0, 470.0),
        ];
        let n = pts.len();
        let mut cum = vec![0.0f32; n + 1];
        for i in 0..n {
            let a = pts[i];
            let b = pts[(i + 1) % n];
            let d = ((b.0 - a.0).powi(2) + (b.1 - a.1).powi(2)).sqrt();
            cum[i + 1] = cum[i] + d;
        }
        let len = cum[n];
        // Signed curvature at each node: positive = right turn (clockwise on screen).
        let mut curv = vec![0.0f32; n];
        for i in 0..n {
            let p = pts[(i + n - 1) % n];
            let c = pts[i];
            let q = pts[(i + 1) % n];
            let a1 = (c.1 - p.1).atan2(c.0 - p.0);
            let a2 = (q.1 - c.1).atan2(q.0 - c.0);
            let mut da = a2 - a1;
            while da > std::f32::consts::PI {
                da -= 2.0 * std::f32::consts::PI;
            }
            while da < -std::f32::consts::PI {
                da += 2.0 * std::f32::consts::PI;
            }
            let d1 = ((c.0 - p.0).powi(2) + (c.1 - p.1).powi(2)).sqrt();
            let d2 = ((q.0 - c.0).powi(2) + (q.1 - c.1).powi(2)).sqrt();
            curv[i] = da / ((d1 + d2) * 0.5).max(1.0);
        }
        Track { pts, cum, len, curv }
    }

    /// Position, heading and curvature at distance `d` along the track (wraps).
    fn sample(&self, d: f32) -> (f32, f32, f32, f32) {
        let len = self.len;
        let mut dd = d % len;
        if dd < 0.0 {
            dd += len;
        }
        let n = self.pts.len();
        let mut seg = 0usize;
        for i in 0..n {
            if dd >= self.cum[i] && dd < self.cum[i + 1] {
                seg = i;
                break;
            }
        }
        let a = self.pts[seg];
        let b = self.pts[(seg + 1) % n];
        let seg_len = (self.cum[seg + 1] - self.cum[seg]).max(0.001);
        let t = ((dd - self.cum[seg]) / seg_len).clamp(0.0, 1.0);
        let x = a.0 + (b.0 - a.0) * t;
        let y = a.1 + (b.1 - a.1) * t;
        let ang = (b.1 - a.1).atan2(b.0 - a.0);
        // Smooth curvature between the two nodes of the segment.
        let c1 = self.curv[seg];
        let c2 = self.curv[(seg + 1) % n];
        let cv = c1 + (c2 - c1) * t;
        (x, y, ang, cv)
    }

    /// World position of a point at distance `d` and lateral offset `lat` (right of center is positive).
    fn point(&self, d: f32, lat: f32) -> (f32, f32, f32) {
        let (x, y, ang, _) = self.sample(d);
        let nx = -ang.sin();
        let ny = ang.cos();
        (x + nx * lat, y + ny * lat, ang)
    }

}

fn wrap_delta(a: f32, b: f32, len: f32) -> f32 {
    let mut x = (a - b) % len;
    if x > len * 0.5 {
        x -= len;
    }
    if x < -len * 0.5 {
        x += len;
    }
    x
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Item {
    None,
    Mushroom,
    Banana,
    Shell,
}

impl Item {
    fn name(self) -> &'static str {
        match self {
            Item::None => "none",
            Item::Mushroom => "mushroom",
            Item::Banana => "banana",
            Item::Shell => "shell",
        }
    }
}

struct Rng {
    s: u64,
}

impl Rng {
    fn new(seed: u64) -> Rng {
        Rng { s: seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407) }
    }
    fn next(&mut self) -> u32 {
        self.s = self.s.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        (self.s >> 33) as u32
    }
    fn range(&mut self, n: u32) -> u32 {
        self.next() % n.max(1)
    }
}

struct Racer {
    name: &'static str,
    color: u32,
    d: f32,
    lat: f32,
    speed: f32,
    lap: u32,
    base_speed: f32,
    boost: f32,
    stun: f32,
    phase: f32,
    ai: bool,
}

impl Racer {
    fn total(&self, len: f32) -> f32 {
        self.lap as f32 * len + self.d
    }
}

struct BoxEnt {
    d: f32,
    lat: f32,
    timer: f32,
}

struct Shell {
    d: f32,
    lat: f32,
    life: f32,
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Phase {
    Countdown,
    Racing,
    Finished,
}

struct Game {
    track: Track,
    racers: Vec<Racer>,
    boxes: Vec<BoxEnt>,
    bananas: Vec<(f32, f32, f32)>,
    shells: Vec<Shell>,
    player_item: Item,
    phase: Phase,
    countdown: f32,
    last_count: i32,
    clock: f32,
    race_time: f32,
    finish_pos: usize,
    rng: Rng,
    // speech / feedback bookkeeping
    speech: Vec<String>,
    last_pos: usize,
    pos_cd: f32,
    offroad: bool,
    offroad_cd: f32,
    offroad_say_cd: f32,
    warn_cd: f32,
    bump_cd: f32,
    bump_say_cd: f32,
    lap_cd: f32,
    last_box_picked: bool,
    last_item_used: bool,
}

const AI_NAMES: [&str; 3] = ["Rex", "Pip", "Zig"];
const AI_COLORS: [u32; 3] = [0x2E86DE, 0xF39C12, 0x8E44AD];

impl Game {
    fn new(seed: u64) -> Game {
        let track = Track::new();
        let len = track.len;
        let mut racers = vec![Racer {
            name: "You",
            color: 0xE60012,
            d: 0.0,
            lat: 0.0,
            speed: 0.0,
            lap: 0,
            base_speed: 300.0,
            boost: 0.0,
            stun: 0.0,
            phase: 0.0,
            ai: false,
        }];
        for i in 0..3 {
            racers.push(Racer {
                name: AI_NAMES[i],
                color: AI_COLORS[i],
                d: 0.0,
                lat: if i == 0 { -46.0 } else if i == 1 { 46.0 } else { -18.0 },
                speed: 0.0,
                lap: 0,
                base_speed: 292.0 - i as f32 * 9.0,
                boost: 0.0,
                stun: 0.0,
                phase: i as f32 * 1.7,
                ai: true,
            });
        }
        // Item boxes along the road (distance, lateral offset).
        let mut boxes = Vec::new();
        let spacing = len / 7.0;
        let lats = [-35.0, 35.0, 0.0, -30.0, 30.0, 0.0, 25.0];
        for i in 0..7 {
            boxes.push(BoxEnt { d: 170.0 + spacing * i as f32 + 60.0, lat: lats[i], timer: 0.0 });
        }
        Game {
            track,
            racers,
            boxes,
            bananas: Vec::new(),
            shells: Vec::new(),
            player_item: Item::None,
            phase: Phase::Countdown,
            countdown: 3.0,
            last_count: 4,
            clock: 0.0,
            race_time: 0.0,
            finish_pos: 0,
            rng: Rng::new(seed),
            speech: Vec::new(),
            last_pos: 1,
            pos_cd: 0.0,
            offroad: false,
            offroad_cd: 0.0,
            offroad_say_cd: 0.0,
            warn_cd: 0.0,
            bump_cd: 0.0,
            bump_say_cd: 0.0,
            lap_cd: 0.0,
            last_box_picked: false,
            last_item_used: false,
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

    fn rank_of_player(&self) -> usize {
        let len = self.track.len;
        let me = self.racers[0].total(len);
        let mut rank = 1;
        for r in &self.racers[1..] {
            if r.total(len) > me {
                rank += 1;
            }
        }
        rank
    }

    fn ord(n: usize) -> String {
        match n {
            1 => "1st".into(),
            2 => "2nd".into(),
            3 => "3rd".into(),
            _ => format!("{}th", n),
        }
    }

    /// Advance the race by `dt` seconds. `steer` in [-1, 1] (-1 left, +1 right), `use_item` true to fire.
    /// Returns sound cues to play: list of &'static [u8] keys, handled by the caller via `drain_sounds`.
    fn tick(&mut self, dt: f32, steer: f32, use_item: bool, speak_out: &mut Vec<String>, speak: bool, sounds: &mut Vec<&'static str>) {
        self.clock += dt;
        let len = self.track.len;
        match self.phase {
            Phase::Countdown => {
                self.countdown -= dt;
                let c = self.countdown.ceil() as i32;
                if c != self.last_count && c >= 1 && c <= 3 {
                    self.last_count = c;
                    sounds.push("count");
                    self.say(&format!("{}", c), speak_out, speak);
                }
                if self.countdown <= 0.0 {
                    self.phase = Phase::Racing;
                    self.race_time = 0.0;
                    sounds.push("count");
                    self.say("Go!", speak_out, speak);
                }
                return;
            }
            Phase::Finished => return,
            Phase::Racing => {}
        }
        self.race_time += dt;
        self.pos_cd = (self.pos_cd - dt).max(0.0);
        self.offroad_say_cd = (self.offroad_say_cd - dt).max(0.0);
        self.warn_cd = (self.warn_cd - dt).max(0.0);
        self.bump_cd = (self.bump_cd - dt).max(0.0);
        self.bump_say_cd = (self.bump_say_cd - dt).max(0.0);
        self.lap_cd = (self.lap_cd - dt).max(0.0);

        // ---- Player ----
        let (_, _, _, curv) = self.track.sample(self.racers[0].d);
        let mut wrapped = false;
        let mut offroad_msg = false;
        {
            let p = &mut self.racers[0];
            let boosting = p.boost > 0.0;
            if boosting {
                p.boost -= dt;
            }
            if p.stun > 0.0 {
                p.stun -= dt;
            }
            // lateral movement: player steering + centrifugal drift to the outside of the turn
            let steer_rate = 170.0;
            p.lat += steer * steer_rate * dt;
            p.lat -= curv * p.speed * dt * 52.0;
            // walls at the far edge of the grass
            let limit = HALF_W + 46.0;
            if p.lat > limit {
                p.lat = limit;
                p.speed *= 0.985;
            }
            if p.lat < -limit {
                p.lat = -limit;
                p.speed *= 0.985;
            }
            let on_road = p.lat.abs() <= HALF_W;
            let target = if p.stun > 0.0 {
                60.0
            } else if boosting && on_road {
                470.0
            } else if on_road {
                300.0
            } else {
                150.0
            };
            let rate = if target > p.speed { 3.4 } else { 4.5 };
            p.speed += (target - p.speed) * (dt * rate).min(1.0);
            let step = p.speed * dt;
            p.d += step;
            if p.d >= len {
                p.d -= len;
                p.lap += 1;
                wrapped = true;
            }
            // off-road feedback
            if !on_road {
                if !self.offroad {
                    self.offroad = true;
                }
                self.offroad_cd -= dt;
                if self.offroad_cd <= 0.0 {
                    self.offroad_cd = 0.42;
                    sounds.push("offroad");
                }
                if self.offroad_say_cd <= 0.0 {
                    self.offroad_say_cd = 1.8;
                    offroad_msg = true;
                }
            } else {
                self.offroad = false;
                self.offroad_cd = 0.0;
            }
        }
        if offroad_msg {
            self.say("Off road.", speak_out, speak);
        }
        if wrapped {
            let lap = self.racers[0].lap;
            if lap >= TOTAL_LAPS {
                self.phase = Phase::Finished;
                self.finish_pos = self.rank_of_player().max(1);
                let pos = self.finish_pos;
                sounds.push("fanfare");
                let secs = self.race_time.round() as i32;
                self.say(
                    &format!(
                        "You finished {} of 4 in {} seconds! Press R to race again, Escape to quit.",
                        Self::ord(pos),
                        secs
                    ),
                    speak_out,
                    speak,
                );
                return;
            } else if self.lap_cd <= 0.0 {
                self.lap_cd = 1.0;
                sounds.push("lap");
                self.say(&format!("Lap {} of {}.", lap + 1, TOTAL_LAPS), speak_out, speak);
            }
        }
        // sharp turn warning
        if self.warn_cd <= 0.0 && curv.abs() > 0.0032 {
            self.warn_cd = 1.5;
            let dir = if curv > 0.0 { "right" } else { "left" };
            self.say(&format!("Sharp {} turn.", dir), speak_out, speak);
            sounds.push("alert");
        }

        // ---- Item boxes ----
        for b in &mut self.boxes {
            if b.timer > 0.0 {
                b.timer -= dt;
            }
        }
        if self.player_item == Item::None {
            let pd = self.racers[0].d;
            let plat = self.racers[0].lat;
            for b in &mut self.boxes {
                if b.timer <= 0.0 && wrap_delta(b.d, pd, len).abs() < 26.0 && (b.lat - plat).abs() < 32.0 {
                    b.timer = 6.0;
                    let pick = self.rng.range(3);
                    self.player_item = match pick {
                        0 => Item::Mushroom,
                        1 => Item::Banana,
                        _ => Item::Shell,
                    };
                    self.last_box_picked = true;
                    sounds.push("box");
                    self.say(
                        &format!("Item box. You got a {}. Press Space to use it.", self.player_item.name()),
                        speak_out,
                        speak,
                    );
                    break;
                }
            }
        }

        // ---- Use item ----
        if use_item && self.player_item != Item::None {
            let item = self.player_item;
            self.player_item = Item::None;
            self.last_item_used = true;
            let pd = self.racers[0].d;
            let plat = self.racers[0].lat;
            match item {
                Item::Mushroom => {
                    self.racers[0].boost = 1.6;
                    sounds.push("boost");
                    self.say("Mushroom boost!", speak_out, speak);
                }
                Item::Banana => {
                    self.bananas.push((pd - 34.0, plat, 30.0));
                    sounds.push("use");
                    self.say("Banana dropped behind you.", speak_out, speak);
                }
                Item::Shell => {
                    self.shells.push(Shell { d: pd + 24.0, lat: plat, life: 2.6 });
                    sounds.push("use");
                    self.say("Green shell fired ahead!", speak_out, speak);
                }
                Item::None => {}
            }
        }

        // ---- AI racers ----
        let player_total = self.racers[0].total(len);
        for i in 1..self.racers.len() {
            let (_, _, _, c) = self.track.sample(self.racers[i].d);
            let r = &mut self.racers[i];
            if r.boost > 0.0 {
                r.boost -= dt;
            }
            let target = if r.stun > 0.0 {
                r.stun -= dt;
                55.0
            } else {
                // slow a little in sharp turns, add a gentle wobble so they feel alive,
                // and a light rubber band so races stay close.
                let curve_pen = (1.0 - c.abs() * 28.0).clamp(0.72, 1.0);
                let wobble = 1.0 + 0.05 * (self.clock * 0.7 + r.phase).sin();
                let gap = r.total(len) - player_total;
                let rubber = (1.0 - gap / 2600.0).clamp(0.94, 1.08);
                r.base_speed * curve_pen * wobble * rubber
            };
            r.speed += (target - r.speed) * (dt * 2.6).min(1.0);
            let lane = 38.0 * (r.d * 0.006 + r.phase).sin();
            r.lat += ((lane - r.lat) * dt * 1.4).clamp(-120.0 * dt, 120.0 * dt);
            r.d += r.speed * dt;
            if r.d >= len {
                r.d -= len;
                r.lap += 1;
            }
            if r.d < 0.0 {
                r.d += len;
            }
        }

        // ---- Shells hit AI ahead ----
        let mut shell_idx = 0;
        while shell_idx < self.shells.len() {
            let mut remove = false;
            let s = &mut self.shells[shell_idx];
            s.d += 520.0 * dt;
            s.life -= dt;
            if s.life <= 0.0 {
                remove = true;
            }
            if !remove {
                for i in 1..self.racers.len() {
                    let delta = wrap_delta(self.racers[i].d, s.d, len);
                    if delta > -18.0 && delta < 34.0 && (self.racers[i].lat - s.lat).abs() < 52.0 {
                        self.racers[i].stun = 1.4;
                        let name = self.racers[i].name;
                        sounds.push("hit");
                        self.say(&format!("Your shell hit {}!", name), speak_out, speak);
                        remove = true;
                        break;
                    }
                }
            }
            if remove {
                self.shells.remove(shell_idx);
            } else {
                shell_idx += 1;
            }
        }

        // ---- Bananas hit AI behind ----
        let mut b_idx = 0;
        while b_idx < self.bananas.len() {
            let mut remove = false;
            self.bananas[b_idx].2 -= dt;
            if self.bananas[b_idx].2 <= 0.0 {
                remove = true;
            }
            if !remove {
                let bd = self.bananas[b_idx].0;
                let blat = self.bananas[b_idx].1;
                for i in 1..self.racers.len() {
                    if wrap_delta(self.racers[i].d, bd, len).abs() < 22.0 && (self.racers[i].lat - blat).abs() < 42.0 && self.racers[i].stun <= 0.0 {
                        self.racers[i].stun = 1.3;
                        let name = self.racers[i].name;
                        sounds.push("hit");
                        self.say(&format!("{} hit your banana!", name), speak_out, speak);
                        remove = true;
                        break;
                    }
                }
            }
            if remove {
                self.bananas.remove(b_idx);
            } else {
                b_idx += 1;
            }
        }

        // ---- Rival bump ----
        {
            let pd = self.racers[0].d;
            let plat = self.racers[0].lat;
            let psp = self.racers[0].speed;
            let mut bump = false;
            for i in 1..self.racers.len() {
                let r = &self.racers[i];
                if wrap_delta(r.d, pd, len).abs() < 24.0 && (r.lat - plat).abs() < 40.0 {
                    bump = true;
                    break;
                }
            }
            if bump && self.bump_cd <= 0.0 {
                self.bump_cd = 1.1;
                let p = &mut self.racers[0];
                p.speed = (psp * 0.86).max(60.0);
                p.lat += if p.lat >= 0.0 { 18.0 } else { -18.0 };
                sounds.push("bump");
                if self.bump_say_cd <= 0.0 && self.pos_cd <= 0.0 {
                    self.bump_say_cd = 3.0;
                    self.say("Bump with a rival.", speak_out, speak);
                }
            }
        }

        // ---- Position changes ----
        let rank = self.rank_of_player();
        if rank != self.last_pos && self.pos_cd <= 0.0 {
            let msg = if rank < self.last_pos {
                format!("You moved up to {} place.", Self::ord(rank))
            } else {
                format!("You dropped to {} place.", Self::ord(rank))
            };
            self.last_pos = rank;
            self.pos_cd = 1.4;
            self.say(&msg, speak_out, speak);
        }
    }
}

// ---------------- drawing ----------------

fn draw_racer(c: &mut Canvas, x: i32, y: i32, ang: f32, color: u32, you: bool) {
    // shadow
    c.round_rect(x - 13, y - 8, 30, 20, 8, rgb(20, 40, 20));
    // body
    c.round_rect(x - 11, y - 9, 22, 18, 6, color);
    // nose wedge pointing along heading
    let (dx, dy) = (ang.cos(), ang.sin());
    for k in 0..14 {
        let t = k as f32 * 0.7;
        let px = x + (dx * (10.0 + t)) as i32;
        let py = y + (dy * (10.0 + t)) as i32;
        c.round_rect(px - 2, py - 2, 5, 5, 2, color);
    }
    if you {
        c.round_rect(x - 5, y - 5, 10, 10, 3, rgb(255, 230, 80));
        c.frame(x - 16, y - 14, 32, 28, 2, rgb(255, 255, 255));
    }
}

struct View {
    ox: f32,
    oy: f32,
    scale: f32,
}

impl View {
    fn new() -> View {
        // World bounds: x 100..1410, y 180..860
        let sx = (W as f32 - 60.0) / 1330.0;
        let sy = (H as f32 - 104.0) / 700.0;
        let scale = sx.min(sy);
        let ox = (W as f32 - 1330.0 * scale) * 0.5 - 90.0 * scale;
        let oy = 88.0 + ((H as f32 - 92.0) - 700.0 * scale) * 0.5 - 170.0 * scale;
        View { ox, oy, scale }
    }
    fn pt(&self, x: f32, y: f32) -> (i32, i32) {
        ((self.ox + x * self.scale) as i32, (self.oy + y * self.scale) as i32)
    }
    fn s(&self, v: f32) -> i32 {
        (v * self.scale).max(1.0) as i32
    }
}

fn draw_game(c: &mut Canvas, t: &mut Text, g: &Game, banner: &str) {
    c.gradient_v(rgb(36, 120, 54), rgb(24, 86, 40));
    let v = View::new();
    // road: thick discs along the center line
    let n = g.track.pts.len();
    for i in 0..n {
        let a = g.track.pts[i];
        let b = g.track.pts[(i + 1) % n];
        let d = ((b.0 - a.0).powi(2) + (b.1 - a.1).powi(2)).sqrt();
        let steps = (d / 12.0).max(1.0) as i32;
        for s in 0..=steps {
            let f = s as f32 / steps as f32;
            let (px, py) = v.pt(a.0 + (b.0 - a.0) * f, a.1 + (b.1 - a.1) * f);
            let r = v.s(HALF_W + 6.0);
            c.round_rect(px - r, py - r, r * 2, r * 2, r, rgb(52, 56, 64));
        }
    }
    for i in 0..n {
        let a = g.track.pts[i];
        let b = g.track.pts[(i + 1) % n];
        let d = ((b.0 - a.0).powi(2) + (b.1 - a.1).powi(2)).sqrt();
        let steps = (d / 12.0).max(1.0) as i32;
        for s in 0..=steps {
            let f = s as f32 / steps as f32;
            let (px, py) = v.pt(a.0 + (b.0 - a.0) * f, a.1 + (b.1 - a.1) * f);
            let r = v.s(HALF_W - 4.0);
            c.round_rect(px - r, py - r, r * 2, r * 2, r, rgb(92, 96, 104));
        }
    }
    // start / finish line at distance 0
    {
        let (sx, sy, _) = g.track.point(0.0, 0.0);
        let (px, py) = v.pt(sx, sy);
        let (_, _, ang, _) = g.track.sample(0.0);
        for k in -8..=8 {
            let off = k as f32 * 9.0;
            let nx = -ang.sin();
            let ny = ang.cos();
            let (qx, qy) = v.pt(sx + nx * off, sy + ny * off);
            let col = if k % 2 == 0 { rgb(245, 245, 245) } else { rgb(20, 20, 20) };
            let rr = v.s(6.0);
            c.round_rect(qx - rr, qy - rr, rr * 2, rr * 2, 2, col);
        }
        let _ = (px, py);
        t.draw(c, (px as f32) - 16.0, (py as f32) - 90.0, "START", 16.0, rgb(255, 255, 255));
    }
    // center dashes
    let mut d = 0.0;
    while d < g.track.len {
        let (x, y, _, _) = g.track.sample(d);
        let (px, py) = v.pt(x, y);
        let r = v.s(3.0);
        c.round_rect(px - r, py - r, r * 2, r * 2, r, rgb(230, 220, 140));
        d += 70.0;
    }
    // item boxes
    for b in &g.boxes {
        if b.timer > 0.0 {
            continue;
        }
        let (x, y, _) = g.track.point(b.d, b.lat);
        let (px, py) = v.pt(x, y);
        let r = v.s(13.0);
        c.round_rect(px - r, py - r, r * 2, r * 2, 4, rgb(250, 204, 21));
        c.round_frame(px - r, py - r, r * 2, r * 2, 4, rgb(160, 100, 10), 2);
        t.draw(c, (px - 9) as f32, (py - 12) as f32, "?", 20.0, rgb(80, 40, 0));
    }
    // bananas
    for b in &g.bananas {
        let (x, y, _) = g.track.point(b.0, b.1);
        let (px, py) = v.pt(x, y);
        let r = v.s(9.0);
        c.round_rect(px - r, py - r + 2, r * 2, r, 4, rgb(250, 220, 60));
        c.round_rect(px - r / 2, py - r, r, r, 3, rgb(250, 220, 60));
    }
    // shells
    for s in &g.shells {
        let (x, y, _) = g.track.point(s.d, s.lat);
        let (px, py) = v.pt(x, y);
        let r = v.s(9.0);
        c.round_rect(px - r, py - r, r * 2, r * 2, r, rgb(46, 204, 113));
    }
    // racers (draw AI first, player last)
    for i in (1..g.racers.len()).chain(std::iter::once(0)) {
        let r = &g.racers[i];
        let (x, y, ang) = g.track.point(r.d, r.lat);
        let (px, py) = v.pt(x, y);
        draw_racer(c, px, py, ang, r.color, i == 0);
    }
    // ---- HUD ----
    c.rect(0, 0, W as i32, 78, rgb(18, 22, 34));
    c.rect(0, 78, W as i32, 3, rgb(230, 0, 18));
    let lap = (g.racers[0].lap + 1).min(TOTAL_LAPS);
    t.draw(c, 26.0, 14.0, &format!("LAP {}/{}", lap, TOTAL_LAPS), 30.0, rgb(255, 255, 255));
    let pos = g.rank_of_player();
    t.draw(c, 250.0, 14.0, &format!("POS {}/4", pos), 30.0, rgb(255, 224, 102));
    t.draw(c, 440.0, 14.0, &format!("SPEED {}", g.racers[0].speed as i32), 30.0, rgb(180, 230, 255));
    let item = if g.player_item == Item::None {
        "ITEM: none".to_string()
    } else {
        format!("ITEM: {}  (Space)", g.player_item.name().to_uppercase())
    };
    t.draw(c, 700.0, 14.0, &item, 30.0, rgb(255, 255, 255));
    let secs = g.race_time as i32;
    t.draw_right(c, (W - 26) as f32, 18.0, &format!("{}:{:02}", secs / 60, secs % 60), 26.0, rgb(200, 210, 230));
    t.draw(c, 26.0, 50.0, "Turbo Kart: Mushroom Rally", 18.0, rgb(150, 165, 190));

    if g.phase == Phase::Countdown {
        c.blend_rect(0, 88, W as i32, H as i32 - 88, rgb(0, 0, 0), 0.35);
        let n = g.countdown.ceil().max(1.0) as i32;
        let label = if n > 3 { 3 } else { n };
        t.draw_centered(c, W as f32 / 2.0, 300.0, &format!("{}", label), 140.0, rgb(255, 230, 90));
    }
    if g.phase == Phase::Finished {
        c.blend_rect(0, 88, W as i32, H as i32 - 88, rgb(0, 0, 0), 0.55);
        t.draw_centered(c, W as f32 / 2.0, 250.0, &format!("FINISH!  {} of 4", Game::ord(g.finish_pos)), 56.0, rgb(255, 230, 90));
        t.draw_centered(c, W as f32 / 2.0, 340.0, &format!("Time {}:{:02}", (g.race_time as i32) / 60, (g.race_time as i32) % 60), 34.0, rgb(255, 255, 255));
        t.draw_centered(c, W as f32 / 2.0, 400.0, "Press R to race again, Escape to quit.", 28.0, rgb(210, 220, 235));
    }
    if !banner.is_empty() {
        c.round_rect(200, H as i32 - 64, W as i32 - 400, 44, 12, rgb(18, 22, 34));
        t.draw_centered(c, W as f32 / 2.0, (H - 56) as f32, banner, 22.0, rgb(240, 240, 250));
    }
}

// ---------------- banner ----------------

fn save_banner(out: &str) -> i32 {
    let mut c = Canvas::new(520, 300);
    c.gradient_v(rgb(28, 110, 210), rgb(10, 40, 96));
    // road ribbon
    for i in 0..160 {
        let f = i as f32 / 159.0;
        let x = 40.0 + f * 440.0;
        let y = 230.0 + (f * 6.0).sin() * 18.0;
        c.round_rect(x as i32 - 20, y as i32 - 16, 40, 32, 14, rgb(60, 64, 74));
        c.round_rect(x as i32 - 12, y as i32 - 8, 24, 16, 8, rgb(100, 104, 114));
    }
    // kart
    c.round_rect(190, 190, 116, 64, 22, rgb(230, 0, 18));
    c.round_rect(216, 204, 64, 36, 12, rgb(255, 230, 80));
    c.round_rect(226, 210, 18, 24, 8, rgb(30, 30, 34));
    c.round_rect(252, 210, 18, 24, 8, rgb(30, 30, 34));
    // mushroom
    c.round_rect(392, 96, 64, 34, 18, rgb(230, 40, 40));
    c.round_rect(412, 130, 24, 34, 8, rgb(250, 240, 220));
    c.round_rect(400, 104, 14, 14, 7, rgb(255, 255, 255));
    c.round_rect(432, 112, 12, 12, 6, rgb(255, 255, 255));
    let mut t = Text::load();
    t.draw_centered(&mut c, 260.0, 24.0, "TURBO KART", 50.0, rgb(255, 235, 90));
    t.draw_centered(&mut c, 260.0, 82.0, "Mushroom Rally", 30.0, rgb(255, 255, 255));
    t.draw_centered(&mut c, 260.0, 266.0, "cwinsole games  -  free, spoken, accessible", 15.0, rgb(200, 220, 250));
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
    let mut g = Game::new(42);
    let mut speak_out: Vec<String> = Vec::new();
    let mut sounds: Vec<&'static str> = Vec::new();
    let dt = 1.0 / 60.0;
    let mut fails = 0;
    let mut check = |name: &str, ok: bool, extra: &str| {
        println!("{} {}{}", if ok { "PASS" } else { "FAIL" }, name, if extra.is_empty() { String::new() } else { format!(" ({})", extra) });
        if !ok {
            fails += 1;
        }
    };

    // 1) countdown ends and race starts with "Go!"
    for _ in 0..200 {
        g.tick(dt, 0.0, false, &mut speak_out, false, &mut sounds);
    }
    check("countdown ends and race starts", g.phase == Phase::Racing && g.speech.iter().any(|s| s == "Go!"), &format!("phase={:?}", g.phase));

    // 2) off-road: steer hard right for a while, must slow down and warn
    let mut saw_offroad = false;
    for _ in 0..90 {
        g.tick(dt, 1.0, false, &mut speak_out, false, &mut sounds);
        if g.offroad {
            saw_offroad = true;
        }
    }
    let speed_off = g.racers[0].speed;
    check("off-road works and warns", saw_offroad && g.speech.iter().any(|s| s == "Off road.") && speed_off < 290.0, &format!("speed={:.0}", speed_off));

    // 3) drive the race with a simple autopilot: steer to center, use items right away
    let mut used_item = false;
    let mut max_lat = 0.0f32;
    let mut ticks = 0;
    while g.phase == Phase::Racing && ticks < 60 * 240 {
        let (_, _, _, curv) = g.track.sample(g.racers[0].d);
        // predict drift slightly: aim a little to the inside of the turn
        let target = (curv * g.racers[0].speed * 22.0).clamp(-40.0, 40.0);
        let err = target - g.racers[0].lat;
        let steer = (err / 30.0).clamp(-1.0, 1.0);
        let use_it = g.player_item != Item::None;
        if use_it {
            used_item = true;
        }
        g.tick(dt, steer, use_it, &mut speak_out, false, &mut sounds);
        max_lat = max_lat.max(g.racers[0].lat.abs());
        ticks += 1;
    }
    check("item box pickup happened", g.last_box_picked, "");
    check("item use happened", used_item || g.last_item_used, "");
    check("laps advance", g.racers[0].lap >= TOTAL_LAPS || g.racers[0].lap >= 1, &format!("lap={} max_lat={:.0}", g.racers[0].lap, max_lat));
    check("race finishes", g.phase == Phase::Finished && g.finish_pos >= 1 && g.finish_pos <= 4, &format!("pos={} time={:.1}s ticks={}", g.finish_pos, g.race_time, ticks));
    check("result is spoken", g.speech.iter().any(|s| s.starts_with("You finished")), "");
    check("speech log has messages", g.speech.len() >= 5, &format!("{} messages", g.speech.len()));
    check("sharp turn or position feedback exists", g.speech.iter().any(|s| s.starts_with("Sharp") || s.starts_with("You moved")), "");

    // 4) restart gives a fresh race
    let g2 = Game::new(7);
    check("restart resets race", g2.phase == Phase::Countdown && g2.racers[0].lap == 0 && g2.player_item == Item::None, "");

    if fails == 0 {
        println!("ALL KART SELFTESTS PASSED");
        0
    } else {
        println!("KART SELFTEST FAILURES: {}", fails);
        1
    }
}

// ---------------- main ----------------

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if let Some(i) = args.iter().position(|a| a == "--banner") {
        let out = args.get(i + 1).cloned().unwrap_or_else(|| "kart-banner.png".to_string());
        std::process::exit(save_banner(&out));
    }
    if args.iter().any(|a| a == "--selftest") {
        std::process::exit(selftest());
    }

    let mut window = match Window::new("Turbo Kart: Mushroom Rally", W, H, WindowOptions { resize: false, ..WindowOptions::default() }) {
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
    let mut sound = Sound::new(false);
    let mut g = Game::new(chrono_seed());
    speaker.speak("Turbo Kart: Mushroom Rally. Three laps. Left and Right steer. Space uses your item. R restarts, Escape quits. You accelerate by yourself. Stay on the road.");

    let mut last = Instant::now();
    let mut banner = String::new();
    let mut banner_until = 0.0f32;
    let mut prev_use = false;
    let mut prev_r = false;
    while window.is_open() && !window.is_key_down(Key::Escape) {
        let now = Instant::now();
        let dt = (now - last).as_secs_f32().clamp(0.0, 0.05);
        last = now;

        let r_down = window.is_key_down(Key::R);
        if r_down && !prev_r {
            g = Game::new(chrono_seed());
            speaker.speak("New race. Three laps. Get ready.");
            banner.clear();
            banner_until = 0.0;
        }
        prev_r = r_down;
        let mut steer = 0.0;
        if window.is_key_down(Key::Left) || window.is_key_down(Key::A) {
            steer -= 1.0;
        }
        if window.is_key_down(Key::Right) || window.is_key_down(Key::D) {
            steer += 1.0;
        }
        let use_down = window.is_key_down(Key::Space) || window.is_key_down(Key::Enter);
        let use_item = use_down && !prev_use;
        prev_use = use_down;
        let mut speak_out: Vec<String> = Vec::new();
        let mut cues: Vec<&'static str> = Vec::new();
        let prev_phase = g.phase;
        g.tick(dt, steer, use_item, &mut speak_out, false, &mut cues);
        for s in speak_out {
            speaker.speak(&s);
            banner = s;
            banner_until = g.clock + 2.6;
        }
        for key in cues {
            match key {
                "count" => sound.play(S_COUNT, 0.6),
                "alert" => sound.play(S_COUNT, 0.35),
                "box" => sound.play(S_ITEM_BOX, 0.55),
                "use" => sound.play(S_ITEM_USE, 0.5),
                "boost" => sound.play(S_BOOST, 0.55),
                "hit" => sound.play(S_HIT, 0.55),
                "lap" => sound.play(S_LAP, 0.55),
                "offroad" => sound.play(S_OFFROAD, 0.45),
                "fanfare" => sound.play(S_FANFARE, 0.6),
                "bump" => sound.play(S_HIT, 0.4),
                _ => {}
            }
        }
        let _ = prev_phase;
        let driving = g.phase == Phase::Racing;
        sound.engine(driving, g.racers[0].speed);
        if g.phase == Phase::Finished && prev_phase != Phase::Finished {
            // nothing extra: fanfare and speech were scheduled above
        }
        if g.clock > banner_until {
            banner.clear();
        }
        draw_game(&mut canvas, &mut text, &g, &banner);
        if window.update_with_buffer(&canvas.buf, W, H).is_err() {
            break;
        }
    }
    sound.engine(false, 0.0);
}

fn chrono_seed() -> u64 {
    use std::time::{SystemTime, UNIX_EPOCH};
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_nanos() as u64).unwrap_or(12345)
}
