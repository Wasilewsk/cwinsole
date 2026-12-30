#!/usr/bin/env python3
"""Generate the retro WAV sound effects for the cwinsole mini games.

Run from the project folder:  python tools/gen_game_sfx.py
Output: assets/games/sfx/*.wav  (16-bit mono, 44100 Hz)
Only the Python standard library is used.
"""
import math
import os
import random
import struct
import wave

SR = 44100
OUT = os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "assets", "games", "sfx")


def write_wav(name, samples):
    os.makedirs(OUT, exist_ok=True)
    path = os.path.join(OUT, name)
    peak = max(1e-9, max(abs(s) for s in samples))
    # normalize softly so effects are clear but not clipping
    scale = 0.82 / peak
    with wave.open(path, "wb") as w:
        w.setnchannels(1)
        w.setsampwidth(2)
        w.setframerate(SR)
        frames = bytearray()
        for s in samples:
            v = int(max(-1.0, min(1.0, s * scale)) * 32767)
            frames += struct.pack("<h", v)
        w.writeframes(bytes(frames))
    print("wrote", os.path.relpath(path))


def env(i, n, attack=0.01, release=0.08):
    t = i / SR
    dur = n / SR
    a = max(1e-6, attack)
    r = max(1e-6, release)
    if t < a:
        return t / a
    if t > dur - r:
        return max(0.0, (dur - t) / r)
    return 1.0


def tone(freq_fn, dur, wave_type="square", attack=0.01, release=0.06, vib=0.0, vib_hz=6.0, vol=0.6):
    n = int(SR * dur)
    out = []
    phase = 0.0
    for i in range(n):
        t = i / SR
        f = freq_fn(t)
        if vib:
            f *= 1.0 + vib * math.sin(2 * math.pi * vib_hz * t)
        phase += 2 * math.pi * f / SR
        if wave_type == "square":
            s = 1.0 if math.sin(phase) >= 0 else -1.0
            s *= 0.6
        elif wave_type == "triangle":
            s = 2.0 / math.pi * math.asin(math.sin(phase))
        elif wave_type == "saw":
            s = 2.0 * ((phase / (2 * math.pi)) % 1.0) - 1.0
        else:
            s = math.sin(phase)
        out.append(s * vol * env(i, n, attack, release))
    return out


def noise(dur, vol=0.5, decay=True, lowpass=0.0, seed=1):
    rnd = random.Random(seed)
    n = int(SR * dur)
    out = []
    prev = 0.0
    for i in range(n):
        x = rnd.uniform(-1, 1)
        if lowpass > 0:
            prev = prev + lowpass * (x - prev)
            x = prev
        e = (1.0 - i / n) if decay else 1.0
        out.append(x * vol * e)
    return out


def seq(notes, wave_type="square", gap=0.0, release=0.05, vol=0.6):
    """notes: list of (freq, dur)"""
    out = []
    for f, d in notes:
        out += tone(lambda t, f=f: f, d, wave_type, 0.005, release, vol=vol)
        if gap > 0:
            out += [0.0] * int(SR * gap)
    return out


def mix(*tracks):
    n = max(len(t) for t in tracks)
    out = [0.0] * n
    for t in tracks:
        for i, s in enumerate(t):
            out[i] += s
    return out


def main():
    # jump: quick rising blip
    write_wav("jump.wav", tone(lambda t: 280 + 520 * min(1.0, t / 0.16), 0.20, "square", release=0.05, vol=0.55))
    # collect: two nice chimes
    write_wav("collect.wav", seq([(988, 0.07), (1319, 0.14)], "triangle", release=0.05, vol=0.7))
    # stomp: low thump + short noise
    write_wav("stomp.wav", mix(tone(lambda t: 180 - 90 * min(1.0, t / 0.12), 0.16, "square", release=0.06, vol=0.6),
                               noise(0.10, 0.35, seed=3)))
    # hurt: descending buzz
    write_wav("hurt.wav", tone(lambda t: 440 - 300 * min(1.0, t / 0.30), 0.34, "saw", release=0.10, vib=0.05, vib_hz=22, vol=0.55))
    # fall: long descending slide
    write_wav("fall.wav", tone(lambda t: 520 * (1.0 - 0.85 * min(1.0, t / 0.45)), 0.48, "triangle", release=0.10, vol=0.6))
    # alert: two short high beeps
    write_wav("alert.wav", seq([(880, 0.07), (880, 0.07)], "square", gap=0.05, release=0.02, vol=0.5))
    # fanfare: bright arpeggio
    write_wav("fanfare.wav", seq([(523, 0.10), (659, 0.10), (784, 0.10), (1047, 0.32)], "square", release=0.06, vol=0.55))
    # gameover: sad descending notes
    write_wav("gameover.wav", seq([(523, 0.16), (392, 0.16), (330, 0.16), (262, 0.42)], "triangle", release=0.08, vol=0.6))
    # item box: sparkle up
    write_wav("item_box.wav", seq([(784, 0.05), (988, 0.05), (1175, 0.05), (1568, 0.12)], "triangle", release=0.03, vol=0.6))
    # item use: short whoosh
    write_wav("item_use.wav", mix(tone(lambda t: 220 + 700 * (t / 0.2), 0.22, "triangle", release=0.05, vol=0.5),
                                  noise(0.18, 0.2, seed=7)))
    # boost: long rising whoosh
    write_wav("boost.wav", mix(tone(lambda t: 180 + 780 * (t / 0.45), 0.46, "saw", release=0.12, vib=0.06, vib_hz=16, vol=0.45),
                               noise(0.42, 0.28, lowpass=0.25, seed=11)))
    # hit: crash thump
    write_wav("hit.wav", mix(tone(lambda t: 150 - 100 * min(1.0, t / 0.2), 0.28, "square", release=0.08, vol=0.55),
                             noise(0.30, 0.5, lowpass=0.35, seed=5)))
    # lap: short two note chime
    write_wav("lap.wav", seq([(784, 0.10), (1047, 0.22)], "triangle", release=0.08, vol=0.65))
    # offroad: low rumble
    write_wav("offroad.wav", noise(0.26, 0.45, lowpass=0.10, seed=13))
    # countdown: short beep
    write_wav("countdown.wav", tone(lambda t: 660, 0.16, "square", attack=0.005, release=0.04, vol=0.55))
    # engine loop: low saw ~80 Hz wobble, exact 0.5 s loop
    write_wav("engine.wav", tone(lambda t: 82 + 6 * math.sin(2 * math.pi * 4 * t), 0.5, "saw", attack=0.001, release=0.001, vol=0.5))


if __name__ == "__main__":
    main()
