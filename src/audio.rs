use rodio::{Decoder, OutputStream, OutputStreamHandle, Sink};
use std::fs::File;
use std::io::BufReader;
use std::path::{Path, PathBuf};

/// Audio output: short sound effects plus a background music playlist.
/// The playlist plays every track in order, one after another, then wraps.
pub struct Audio {
    _stream: Option<OutputStream>,
    handle: Option<OutputStreamHandle>,
    bgm: Option<Sink>,
    pub enabled: bool,
    pub music: bool,
    pub volume: f32,
    pub playlist: Vec<PathBuf>,
    pub index: usize,
    pub now_playing: String,
    /// Why audio could not start (empty when audio works).
    pub err: String,
}

impl Audio {
    pub fn new() -> Audio {
        match OutputStream::try_default() {
            Ok((stream, handle)) => Audio {
                _stream: Some(stream),
                handle: Some(handle),
                bgm: None,
                enabled: true,
                music: true,
                volume: 0.6,
                playlist: Vec::new(),
                index: 0,
                now_playing: String::new(),
                err: String::new(),
            },
            Err(e) => {
                eprintln!("audio unavailable: {e}");
                Audio {
                    _stream: None,
                    handle: None,
                    bgm: None,
                    enabled: true,
                    music: true,
                    volume: 0.6,
                    playlist: Vec::new(),
                    index: 0,
                    now_playing: String::new(),
                    err: e.to_string(),
                }
            }
        }
    }

    pub fn available(&self) -> bool {
        self.handle.is_some()
    }

    pub fn play_sfx(&self, path: &Path) {
        if !self.enabled {
            return;
        }
        let Some(h) = &self.handle else { return };
        let Ok(f) = File::open(path) else { return };
        let Ok(dec) = Decoder::new(BufReader::new(f)) else {
            return;
        };
        if let Ok(sink) = Sink::try_new(h) {
            sink.set_volume(self.volume);
            sink.append(dec);
            sink.detach();
        }
    }

    /// Set a new playlist. `start` is the track index to begin with.
    pub fn set_playlist(&mut self, tracks: Vec<PathBuf>, start: usize) {
        self.stop_bgm();
        self.playlist = tracks;
        self.index = if self.playlist.is_empty() { 0 } else { start % self.playlist.len() };
        self.now_playing.clear();
    }

    pub fn stop_bgm(&mut self) {
        if let Some(s) = self.bgm.take() {
            s.stop();
        }
    }

    fn track_label(&self) -> String {
        let Some(p) = self.playlist.get(self.index) else { return String::new() };
        let name = p.file_name().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
        let stem = name.rsplit_once('.').map(|(a, _)| a.to_string()).unwrap_or(name);
        format!("{} / {}  {}", self.index + 1, self.playlist.len(), stem)
    }

    /// Start the track at `self.index`. Returns false if the file cannot be opened or decoded.
    fn start_current(&mut self) -> bool {
        let Some(h) = &self.handle else { return false };
        let Some(path) = self.playlist.get(self.index).cloned() else { return false };
        let Ok(f) = File::open(&path) else { return false };
        let Ok(dec) = Decoder::new(BufReader::new(f)) else { return false };
        let Ok(sink) = Sink::try_new(h) else { return false };
        sink.set_volume(self.volume * 0.45);
        sink.append(dec);
        sink.play();
        self.bgm = Some(sink);
        self.now_playing = self.track_label();
        true
    }

    /// Call often (for example every frame). Starts the first track, then moves to the next
    /// track when the current one ends, until every track in the playlist has played.
    pub fn tick(&mut self) {
        if !self.music || self.playlist.is_empty() {
            if self.bgm.is_some() || !self.now_playing.is_empty() {
                self.stop_bgm();
                self.now_playing.clear();
            }
            return;
        }
        if let Some(s) = &self.bgm {
            s.set_volume(self.volume * 0.45);
            if !s.empty() {
                return;
            }
            self.bgm = None;
            self.index = (self.index + 1) % self.playlist.len();
        }
        if self.handle.is_none() {
            self.now_playing = self.track_label();
            return;
        }
        let len = self.playlist.len();
        for _ in 0..len {
            if self.start_current() {
                return;
            }
            // skip a broken file and try the next one
            self.index = (self.index + 1) % len;
        }
    }

    /// Jump forward or backward in the playlist. Returns the new track label.
    pub fn next_track(&mut self, delta: i32) -> String {
        if self.playlist.is_empty() {
            return "No music tracks.".to_string();
        }
        let len = self.playlist.len();
        self.index = ((self.index as i32 + delta).rem_euclid(len as i32)) as usize;
        self.stop_bgm();
        self.bgm = None;
        if self.music {
            for _ in 0..len {
                if self.start_current() {
                    break;
                }
                self.index = (self.index + 1) % len;
            }
        }
        if self.now_playing.is_empty() {
            self.now_playing = self.track_label();
        }
        self.now_playing.clone()
    }
}
