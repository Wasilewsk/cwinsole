//! Voice calling for cwinsole Network: records the microphone, sends short audio chunks
//! through the Cloudflare Worker (8 kHz mono PCM), and plays chunks from the other player.
//! It is a simple push-to-talk style stream (no echo cancel) for calls between friends.

use crate::cloud;
use crate::net::BgMsg;
use std::io::Cursor;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::Sender;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

pub struct VoiceHandle {
    pub id: String,
    pub stop: Arc<AtomicBool>,
}

const B64: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

pub fn b64_encode(data: &[u8]) -> String {
    let mut out = String::with_capacity((data.len() + 2) / 3 * 4);
    for chunk in data.chunks(3) {
        let b = [chunk[0], *chunk.get(1).unwrap_or(&0), *chunk.get(2).unwrap_or(&0)];
        let n = ((b[0] as u32) << 16) | ((b[1] as u32) << 8) | b[2] as u32;
        out.push(B64[(n >> 18) as usize & 63] as char);
        out.push(B64[(n >> 12) as usize & 63] as char);
        out.push(if chunk.len() > 1 { B64[(n >> 6) as usize & 63] as char } else { '=' });
        out.push(if chunk.len() > 2 { B64[n as usize & 63] as char } else { '=' });
    }
    out
}

pub fn b64_decode(s: &str) -> Vec<u8> {
    let mut out = Vec::new();
    let mut buf = 0u32;
    let mut bits = 0u32;
    for c in s.bytes() {
        let v = match c {
            b'A'..=b'Z' => c - b'A',
            b'a'..=b'z' => c - b'a' + 26,
            b'0'..=b'9' => c - b'0' + 52,
            b'+' => 62,
            b'/' => 63,
            b'=' => break,
            _ => continue,
        };
        buf = (buf << 6) | v as u32;
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push(((buf >> bits) & 0xFF) as u8);
        }
    }
    out
}

fn downsample(samples: &[i16], rate: u32) -> Vec<i16> {
    let step = ((rate / 8000).max(1)) as usize;
    samples.iter().step_by(step).copied().collect()
}

/// Start a call. `is_caller` is true for the player who made the call.
pub fn start(base: String, token: String, id: String, is_caller: bool, tx: Sender<BgMsg>) -> VoiceHandle {
    let stop = Arc::new(AtomicBool::new(false));
    let stop2 = stop.clone();
    let call_id = id.clone();
    std::thread::spawn(move || {
        let _ = is_caller;
        // Microphone
        let mic: Arc<Mutex<Vec<i16>>> = Arc::new(Mutex::new(Vec::new()));
        let mut rate: u32 = 48000;
        let _mic_stream = start_mic(mic.clone(), &mut rate);
        // Speaker
        let output = rodio::OutputStream::try_default().ok();
        let (out_stream, out_handle) = match output {
            Some((s, h)) => (Some(s), Some(h)),
            None => (None, None),
        };
        let mut since = 0usize;
        let mut accepted = false;
        let mut was_ringing = true;
        let mut next_send = Instant::now();
        let mut last_poll = Instant::now() - Duration::from_secs(1);
        let mut finish: Option<String> = None;
        while !stop2.load(Ordering::Relaxed) {
            if finish.is_none() && last_poll.elapsed() >= Duration::from_millis(120) {
                last_poll = Instant::now();
                match cloud::voice_poll(&base, &token, &id, since) {
                    Ok((status, chunks)) => {
                        for (seq, data) in chunks {
                            since = since.max(seq + 1);
                            play_chunk(&out_handle, &data, &out_stream);
                        }
                        if status == "accepted" {
                            if was_ringing {
                                was_ringing = false;
                                let _ = tx.send(BgMsg::VoiceEvent("Call connected.".into()));
                            }
                            accepted = true;
                        } else if status == "declined" {
                            finish = Some("Call declined.".into());
                        } else if status == "ended" {
                            finish = Some("Call ended.".into());
                        }
                    }
                    Err(e) => {
                        if !accepted {
                            finish = Some(format!("Call failed. {}", e));
                        }
                    }
                }
            }
            // Send microphone audio as 8 kHz mono chunks (about 350 ms each).
            if finish.is_none() && accepted && next_send <= Instant::now() {
                next_send = Instant::now() + Duration::from_millis(350);
                let taken: Vec<i16> = {
                    let mut b = mic.lock().unwrap();
                    std::mem::take(&mut *b)
                };
                let low = downsample(&taken, rate);
                if !low.is_empty() {
                    let mut bytes = Vec::with_capacity(low.len() * 2);
                    for s in low {
                        bytes.extend_from_slice(&s.to_le_bytes());
                    }
                    let _ = cloud::voice_audio(&base, &token, &id, &b64_encode(&bytes));
                }
            }
            if let Some(reason) = finish.take() {
                let _ = cloud::voice_hangup(&base, &token, &id);
                let _ = tx.send(BgMsg::VoiceEvent(format!("CALL_ENDED:{}", reason)));
                break;
            }
            std::thread::sleep(Duration::from_millis(40));
        }
        if stop2.load(Ordering::Relaxed) {
            let _ = cloud::voice_hangup(&base, &token, &id);
            let _ = tx.send(BgMsg::VoiceEvent("CALL_ENDED:Call ended.".into()));
        }
    });
    VoiceHandle { id: call_id, stop }
}

fn play_chunk(handle: &Option<rodio::OutputStreamHandle>, b64: &str, _stream: &Option<rodio::OutputStream>) {
    let Some(h) = handle else { return };
    let bytes = b64_decode(b64);
    if bytes.len() < 4 {
        return;
    }
    let samples: Vec<i16> = bytes
        .chunks_exact(2)
        .map(|c| i16::from_le_bytes([c[0], c[1]]))
        .collect();
    let src = rodio::buffer::SamplesBuffer::new(1, 8000, samples);
    if let Ok(sink) = rodio::Sink::try_new(h) {
        sink.set_volume(1.0);
        sink.append(src);
        sink.detach();
    }
}

fn start_mic(buf: Arc<Mutex<Vec<i16>>>, rate_out: &mut u32) -> Option<cpal::Stream> {
    use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
    use cpal::SampleFormat;
    let host = cpal::default_host();
    let dev = host.default_input_device()?;
    let cfg = dev.default_input_config().ok()?;
    *rate_out = cfg.sample_rate().0;
    let channels = cfg.channels().max(1) as usize;
    let err_fn = |_e| {};
    let stream = match cfg.sample_format() {
        SampleFormat::F32 => {
            let b = buf.clone();
            dev.build_input_stream(
                &cfg.into(),
                move |data: &[f32], _| {
                    let mut out = b.lock().unwrap();
                    for frame in data.chunks(channels) {
                        let s: f32 = frame.iter().sum::<f32>() / channels as f32;
                        out.push((s.clamp(-1.0, 1.0) * 32000.0) as i16);
                    }
                },
                err_fn,
                None,
            )
            .ok()?
        }
        SampleFormat::I16 => {
            let b = buf.clone();
            dev.build_input_stream(
                &cfg.into(),
                move |data: &[i16], _| {
                    let mut out = b.lock().unwrap();
                    for frame in data.chunks(channels) {
                        let s: i32 = frame.iter().map(|x| *x as i32).sum::<i32>() / channels as i32;
                        out.push(s as i16);
                    }
                },
                err_fn,
                None,
            )
            .ok()?
        }
        SampleFormat::U16 => {
            let b = buf.clone();
            dev.build_input_stream(
                &cfg.into(),
                move |data: &[u16], _| {
                    let mut out = b.lock().unwrap();
                    for frame in data.chunks(channels) {
                        let s: i32 = frame.iter().map(|x| (*x as i32 - 32768)).sum::<i32>() / channels as i32;
                        out.push(s as i16);
                    }
                },
                err_fn,
                None,
            )
            .ok()?
        }
        _ => return None,
    };
    let _ = stream.play();
    Some(stream)
}

/// Make and decode a 0.5 second test tone (used by --selftest for the voice audio codec).
pub fn wav_tone_b64() -> String {
    let mut bytes = Vec::new();
    for i in 0..4000u32 {
        let s = ((i as f32 * 0.3).sin() * 8000.0) as i16;
        bytes.extend_from_slice(&s.to_le_bytes());
    }
    let enc = b64_encode(&bytes);
    let dec = b64_decode(&enc);
    let _ = Cursor::new(&dec);
    enc
}
