// cwinsole-api: Cloudflare Worker backend for cwinsole.
// Accounts (email + password), friend codes + friends, achievements, global chat.
// Storage: Workers KV binding named KV (see wrangler.toml).
// Pure JS, no npm dependencies. Web Crypto API is used for hashing.

const BAD_WORDS = [
  "motherfucker",
  "bullshit",
  "fucking",
  "faggot",
  "asshole",
  "bastard",
  "nigger",
  "nigga",
  "bitch",
  "whore",
  "cunt",
  "pussy",
  "dick",
  "slut",
  "shit",
  "fuck",
  "crap",
  "ass",
  "damn",
  "piss",
  "twat",
  "wank",
  "penis",
  "vagina",
  "boobs",
  "cock",
  "prick",
  "douche",
  "retard",
];

const BAD_SET = new Set(BAD_WORDS);
const LEET = { "0": "o", "1": "i", "@": "a", "$": "s", "3": "e", "5": "s", "7": "t" };
const FRIEND_ALPHABET = "ABCDEFGHJKLMNPQRSTUVWXYZ23456789";
const SESSION_TTL = 60 * 60 * 24 * 90; // 90 days

const PLUGIN_BASE = "https://github.com/Wasilewsk/cwinsole/releases/latest/download";
const ROOM_ALPHABET = "ABCDEFGHJKLMNPQRSTUVWXYZ23456789";

/// Plug-ins on the cwinsole Plugin Store. Signed-in users can also publish more with POST /plugins.
export const DEFAULT_PLUGINS = [
  {
    id: "dsbook",
    title: "DS Book",
    author: "Sega",
    description: "A story book reader for Nintendo DS and Nintendo 3DS. Left and Right turn the page, Enter reads the page, R starts again, Escape quits.",
    exe: "cwinsole-dsbook.exe",
    url: PLUGIN_BASE + "/cwinsole-dsbook.exe",
    banner: "",
    version: "1.0.0",
  },
  {
    id: "dice-coin",
    title: "Dice and Coin",
    author: "cwinsole",
    description: "Roll a six-sided die or flip a coin. Left and Right choose the game, Enter rolls or flips, R resets, Escape quits.",
    exe: "cwinsole-dice.exe",
    url: PLUGIN_BASE + "/cwinsole-dice.exe",
    banner: "",
    version: "1.0.0",
  },
  {
    id: "notepad",
    title: "Note Pad",
    author: "cwinsole",
    description: "A talking note pad. Type a note and press Enter to save it. Up and Down read your notes, Delete removes one, Escape quits.",
    exe: "cwinsole-notepad.exe",
    url: PLUGIN_BASE + "/cwinsole-notepad.exe",
    banner: "",
    version: "1.0.0",
  },
];

// ---------------- pure helpers (exported for tests) ----------------

export function normalizeEmail(email) {
  return String(email || "").trim().toLowerCase();
}

export function validEmail(email) {
  const e = normalizeEmail(email);
  if (e.length < 5 || e.length > 120) return false;
  if (/\s/.test(e)) return false;
  const at = e.indexOf("@");
  if (at <= 0 || at !== e.lastIndexOf("@")) return false;
  const domain = e.slice(at + 1);
  return domain.includes(".") && !domain.startsWith(".") && !domain.endsWith(".") && domain.length >= 3;
}

export function validPassword(password) {
  return typeof password === "string" && password.length >= 6 && password.length <= 200;
}

export function validUsername(name) {
  return typeof name === "string" && /^[A-Za-z0-9_]{2,16}$/.test(name.trim());
}

export function normalizeCode(code) {
  const raw = String(code || "").toUpperCase().replace(/[^A-Z0-9]/g, "");
  if (raw.length !== 8) return null;
  return raw.slice(0, 4) + "-" + raw.slice(4);
}

export function makeFriendCode(randomFn = Math.random) {
  let raw = "";
  for (let i = 0; i < 8; i++) {
    raw += FRIEND_ALPHABET[Math.floor(randomFn() * FRIEND_ALPHABET.length) % FRIEND_ALPHABET.length];
  }
  return raw.slice(0, 4) + "-" + raw.slice(4);
}

/// Replace bad words with stars, keeping the first and last letter.
/// "fuck" -> "f**k", "shit" -> "s**t", "ass" -> "a*s", "FUCK" -> "F**K".
/// Leetspeak is matched too: "5h1t" -> "5**t".
export function filterProfanity(text) {
  const s = String(text ?? "");
  return s.replace(/[A-Za-z0-9@$]+/g, (tok) => {
    if (tok.length < 2) return tok;
    const lower = tok.toLowerCase();
    let normalized = "";
    for (const ch of lower) normalized += LEET[ch] || ch;
    const bad = BAD_SET.has(lower) || BAD_SET.has(normalized);
    if (!bad) return tok;
    if (tok.length === 2) return tok[0] + "*";
    return tok[0] + "*".repeat(tok.length - 2) + tok[tok.length - 1];
  });
}

export function randomHex(bytes = 32, cryptoObj = globalThis.crypto) {
  const arr = new Uint8Array(bytes);
  cryptoObj.getRandomValues(arr);
  let out = "";
  for (const b of arr) out += b.toString(16).padStart(2, "0");
  return out;
}

export async function sha256Hex(text) {
  const data = new TextEncoder().encode(text);
  const digest = await crypto.subtle.digest("SHA-256", data);
  const arr = new Uint8Array(digest);
  let out = "";
  for (const b of arr) out += b.toString(16).padStart(2, "0");
  return out;
}

export async function hashPassword(password, salt) {
  return sha256Hex(salt + ":" + password);
}

export async function verifyPassword(password, salt, hash) {
  const got = await hashPassword(password, salt);
  if (got.length !== hash.length) return false;
  let diff = 0;
  for (let i = 0; i < got.length; i++) diff |= got.charCodeAt(i) ^ hash.charCodeAt(i);
  return diff === 0;
}

export function achievementList(list) {
  if (!Array.isArray(list)) return [];
  return list.filter((a) => a && typeof a.id === "string" && typeof a.title === "string" && typeof a.at === "number");
}

export function addAchievement(list, id, title, at = Date.now()) {
  const cur = achievementList(list).slice();
  if (!cur.some((a) => a.id === id)) {
    cur.push({ id, title, at });
  }
  return cur;
}

// ---------------- worker plumbing ----------------

function corsHeaders(env) {
  const origin = (env && env.ALLOWED_ORIGIN) || "*";
  return {
    "Access-Control-Allow-Origin": origin,
    "Access-Control-Allow-Methods": "GET,POST,OPTIONS",
    "Access-Control-Allow-Headers": "Content-Type,Authorization",
    "Access-Control-Max-Age": "86400",
  };
}

function json(env, data, status = 200) {
  return new Response(JSON.stringify(data), {
    status,
    headers: {
      "Content-Type": "application/json; charset=utf-8",
      "Cache-Control": "no-store",
      ...corsHeaders(env),
    },
  });
}

function err(env, status, message) {
  return json(env, { ok: false, error: message }, status);
}

async function readJson(request) {
  try {
    const v = await request.json();
    return v && typeof v === "object" ? v : {};
  } catch {
    return null;
  }
}

function bearer(request) {
  const h = request.headers.get("Authorization") || "";
  const m = /^Bearer\s+(.+)$/i.exec(h.trim());
  return m ? m[1].trim() : "";
}

async function getUser(env, email) {
  if (!email) return null;
  return env.KV.get("user:" + email, "json");
}

async function putUser(env, user) {
  await env.KV.put("user:" + user.email, JSON.stringify(user));
}

async function authUser(env, request) {
  const token = bearer(request);
  if (!token) return null;
  const email = await env.KV.get("session:" + token);
  if (!email) return null;
  return getUser(env, email);
}

async function newSession(env, email) {
  const token = randomHex(32);
  await env.KV.put("session:" + token, email, { expirationTtl: SESSION_TTL });
  const key = "tokens:" + email;
  let list = (await env.KV.get(key, "json")) || [];
  if (!Array.isArray(list)) list = [];
  list.push(token);
  if (list.length > 50) list = list.slice(-50);
  await env.KV.put(key, JSON.stringify(list));
  return token;
}

function publicProfile(user) {
  return {
    email: user.email,
    username: user.username,
    friend_code: user.friend_code,
    achievements: achievementList(user.achievements),
  };
}

async function friendList(env, user) {
  const emails = (await env.KV.get("friends:" + user.email, "json")) || [];
  const out = [];
  for (const em of emails) {
    const u = await getUser(env, em);
    if (!u) continue;
    out.push({
      friend_code: u.friend_code,
      username: u.username,
      achievements: achievementList(u.achievements),
    });
  }
  return out;
}

async function chatLog(env) {
  const log = await env.KV.get("chat:log", "json");
  return Array.isArray(log) ? log : [];
}


function validPluginId(id) {
  return typeof id === "string" && /^[a-z0-9-]{2,32}$/.test(id);
}

async function pluginList(env) {
  const custom = (await env.KV.get("plugins:catalog", "json")) || [];
  const map = new Map();
  for (const p of DEFAULT_PLUGINS) map.set(p.id, p);
  if (Array.isArray(custom)) {
    for (const p of custom) {
      if (p && validPluginId(p.id)) map.set(p.id, p);
    }
  }
  return [...map.values()];
}

function makeRoomCode(randomFn = Math.random) {
  let raw = "";
  for (let i = 0; i < 6; i++) {
    raw += ROOM_ALPHABET[Math.floor(randomFn() * ROOM_ALPHABET.length) % ROOM_ALPHABET.length];
  }
  return raw;
}

function normalizeRoomCode(code) {
  const raw = String(code || "").toUpperCase().replace(/[^A-Z0-9]/g, "");
  return raw.length === 6 ? raw : null;
}

function roomBoard(game) {
  return game === "c4" ? ".".repeat(42) : " ".repeat(9);
}

function tttWinner(b) {
  const lines = [[0,1,2],[3,4,5],[6,7,8],[0,3,6],[1,4,7],[2,5,8],[0,4,8],[2,4,6]];
  for (const [a, c, d] of lines) {
    if (b[a] !== " " && b[a] === b[c] && b[a] === b[d]) return b[a];
  }
  return b.includes(" ") ? "" : "draw";
}

function c4Winner(b) {
  const at = (r, c) => (r < 0 || r > 5 || c < 0 || c > 6 ? "." : b[r * 7 + c]);
  const dirs = [[0,1],[1,0],[1,1],[1,-1]];
  for (let r = 0; r < 6; r++) {
    for (let c = 0; c < 7; c++) {
      const ch = at(r, c);
      if (ch === ".") continue;
      for (const [dr, dc] of dirs) {
        if (at(r+dr, c+dc) === ch && at(r+2*dr, c+2*dc) === ch && at(r+3*dr, c+3*dc) === ch) return ch;
      }
    }
  }
  return b.includes(".") ? "" : "draw";
}

function applyMove(room, byHost, move) {
  const b = room.board.split("");
  const mark = byHost ? "X" : "O";
  if (room.game === "c4") {
    const col = Number(move);
    if (!Number.isInteger(col) || col < 0 || col > 6) return "bad column";
    let row = -1;
    for (let r = 5; r >= 0; r--) {
      if (b[r * 7 + col] === ".") { row = r; break; }
    }
    if (row < 0) return "that column is full";
    b[row * 7 + col] = mark;
    room.board = b.join("");
  } else {
    const cell = Number(move);
    if (!Number.isInteger(cell) || cell < 0 || cell > 8) return "bad cell";
    if (b[cell] !== " ") return "that cell is taken";
    b[cell] = mark;
    room.board = b.join("");
  }
  const res = room.game === "c4" ? c4Winner(room.board) : tttWinner(room.board);
  if (res === "draw") room.status = "draw";
  else if (res === "X") room.status = "host_won";
  else if (res === "O") room.status = "guest_won";
  else room.turn = byHost ? "guest" : "host";
  room.updated = Date.now();
  return "";
}

function publicRoom(room, user) {
  const you = room.host_email === user.email ? "host" : room.guest_email === user.email ? "guest" : "none";
  return {
    code: room.code,
    game: room.game,
    host: room.host_name,
    guest: room.guest_name || "",
    board: room.board,
    turn: room.status === "playing" ? room.turn : "",
    status: room.status,
    you,
  };
}

async function putKv(env, key, value, ttl) {
  await env.KV.put(key, JSON.stringify(value), { expirationTtl: ttl });
}

async function inviteList(env, email) {
  const list = (await env.KV.get("invites:" + email, "json")) || [];
  return Array.isArray(list) ? list : [];
}

function base64ToHex(b64) {
  const bin = atob(String(b64 || ""));
  let out = "";
  for (let i = 0; i < bin.length; i++) out += bin.charCodeAt(i).toString(16).padStart(2, "0");
  return out;
}

function hexToBase64(hex) {
  const h = String(hex || "");
  let bin = "";
  for (let i = 0; i + 1 < h.length; i += 2) bin += String.fromCharCode(parseInt(h.slice(i, i + 2), 16));
  return btoa(bin);
}

async function handle(request, env) {
  if (request.method === "OPTIONS") {
    return new Response(null, { status: 204, headers: corsHeaders(env) });
  }
  const url = new URL(request.url);
  const path = url.pathname.replace(/\/+$/, "") || "/";
  const method = request.method.toUpperCase();
  const get = method === "GET";
  const post = method === "POST";

  if (path === "/health" && get) {
    return json(env, { ok: true, service: "cwinsole-api" });
  }

  if (path === "/auth/register" && post) {
    const body = await readJson(request);
    if (!body) return err(env, 400, "bad JSON");
    const email = normalizeEmail(body.email);
    const username = String(body.username || "").trim();
    const password = body.password;
    if (!validEmail(email)) return err(env, 400, "bad email");
    if (!validPassword(password)) return err(env, 400, "password needs at least 6 characters");
    if (!validUsername(username)) return err(env, 400, "username must be 2 to 16 letters, digits or _");
    if (await getUser(env, email)) return err(env, 409, "email already registered");
    let code = "";
    for (let i = 0; i < 12; i++) {
      code = makeFriendCode();
      if (!(await env.KV.get("code:" + code))) break;
      code = "";
    }
    if (!code) return err(env, 500, "could not make a friend code, try again");
    const salt = randomHex(16);
    const hash = await hashPassword(password, salt);
    const user = {
      email,
      username,
      salt,
      hash,
      friend_code: code,
      achievements: [],
      created: Date.now(),
    };
    await putUser(env, user);
    await env.KV.put("code:" + code, email);
    const token = await newSession(env, email);
    return json(env, { ok: true, token, email, username, friend_code: code });
  }

  if (path === "/auth/login" && post) {
    const body = await readJson(request);
    if (!body) return err(env, 400, "bad JSON");
    const email = normalizeEmail(body.email);
    const password = body.password;
    const user = await getUser(env, email);
    if (!user || !(await verifyPassword(String(password || ""), user.salt, user.hash))) {
      return err(env, 401, "wrong email or password");
    }
    const token = await newSession(env, email);
    return json(env, { ok: true, token, email, username: user.username, friend_code: user.friend_code });
  }

  if (path === "/profile" && get) {
    const user = await authUser(env, request);
    if (!user) return err(env, 401, "not signed in");
    return json(env, { ok: true, profile: publicProfile(user) });
  }

  if (path === "/achievements" && post) {
    const user = await authUser(env, request);
    if (!user) return err(env, 401, "not signed in");
    const body = await readJson(request);
    if (!body) return err(env, 400, "bad JSON");
    const id = String(body.id || "").trim();
    const title = String(body.title || "").trim();
    if (!id || id.length > 64) return err(env, 400, "bad achievement id");
    if (!title || title.length > 120) return err(env, 400, "bad achievement title");
    user.achievements = addAchievement(user.achievements, id, title);
    await putUser(env, user);
    return json(env, { ok: true, achievements: user.achievements });
  }

  if (path === "/achievements" && get) {
    const rawCode = url.searchParams.get("code");
    let user = null;
    if (rawCode) {
      const code = normalizeCode(rawCode);
      if (!code) return err(env, 404, "friend code not found");
      const email = await env.KV.get("code:" + code);
      if (!email) return err(env, 404, "friend code not found");
      user = await getUser(env, email);
    } else {
      user = await authUser(env, request);
      if (!user) return err(env, 401, "not signed in");
    }
    if (!user) return err(env, 404, "user not found");
    return json(env, {
      ok: true,
      username: user.username,
      friend_code: user.friend_code,
      achievements: achievementList(user.achievements),
    });
  }

  if (path === "/friends" && get) {
    const user = await authUser(env, request);
    if (!user) return err(env, 401, "not signed in");
    return json(env, { ok: true, friends: await friendList(env, user) });
  }

  if ((path === "/friends/add" || path === "/friends/remove") && post) {
    const user = await authUser(env, request);
    if (!user) return err(env, 401, "not signed in");
    const body = await readJson(request);
    if (!body) return err(env, 400, "bad JSON");
    const code = normalizeCode(body.code);
    if (!code) return err(env, 400, "bad friend code");
    if (code === user.friend_code) return err(env, 400, "you cannot add yourself");
    const otherEmail = await env.KV.get("code:" + code);
    if (!otherEmail) return err(env, 404, "friend code not found");
    const other = await getUser(env, otherEmail);
    if (!other) return err(env, 404, "friend code not found");
    const mineKey = "friends:" + user.email;
    const theirsKey = "friends:" + other.email;
    let mine = (await env.KV.get(mineKey, "json")) || [];
    let theirs = (await env.KV.get(theirsKey, "json")) || [];
    if (!Array.isArray(mine)) mine = [];
    if (!Array.isArray(theirs)) theirs = [];
    if (path === "/friends/add") {
      if (!mine.includes(other.email)) mine.push(other.email);
      if (!theirs.includes(user.email)) theirs.push(user.email);
    } else {
      mine = mine.filter((e) => e !== other.email);
      theirs = theirs.filter((e) => e !== user.email);
    }
    await env.KV.put(mineKey, JSON.stringify(mine));
    await env.KV.put(theirsKey, JSON.stringify(theirs));
    return json(env, { ok: true, friends: await friendList(env, user) });
  }

  if (path === "/account/username" && post) {
    const user = await authUser(env, request);
    if (!user) return err(env, 401, "not signed in");
    const body = await readJson(request);
    if (!body) return err(env, 400, "bad JSON");
    const username = String(body.username || "").trim();
    if (!validUsername(username)) return err(env, 400, "username must be 2 to 16 letters, digits or _");
    user.username = username;
    await putUser(env, user);
    return json(env, { ok: true, username });
  }

  if (path === "/account/password" && post) {
    const user = await authUser(env, request);
    if (!user) return err(env, 401, "not signed in");
    const body = await readJson(request);
    if (!body) return err(env, 400, "bad JSON");
    if (!(await verifyPassword(String(body.current || ""), user.salt, user.hash))) {
      return err(env, 403, "current password is wrong");
    }
    if (!validPassword(body.password)) return err(env, 400, "password needs at least 6 characters");
    user.salt = randomHex(16);
    user.hash = await hashPassword(body.password, user.salt);
    await putUser(env, user);
    return json(env, { ok: true });
  }

  if (path === "/account/delete" && post) {
    const user = await authUser(env, request);
    if (!user) return err(env, 401, "not signed in");
    // Remove this account from every friend's list.
    const mine = (await env.KV.get("friends:" + user.email, "json")) || [];
    if (Array.isArray(mine)) {
      for (const em of mine) {
        let list = (await env.KV.get("friends:" + em, "json")) || [];
        if (Array.isArray(list)) {
          list = list.filter((e) => e !== user.email);
          await env.KV.put("friends:" + em, JSON.stringify(list));
        }
      }
    }
    // End every session for this account.
    const tokens = (await env.KV.get("tokens:" + user.email, "json")) || [];
    if (Array.isArray(tokens)) {
      for (const t of tokens) await env.KV.delete("session:" + t);
    }
    await env.KV.delete("tokens:" + user.email);
    await env.KV.delete("friends:" + user.email);
    await env.KV.delete("code:" + user.friend_code);
    await env.KV.delete("user:" + user.email);
    return json(env, { ok: true, deleted: true });
  }

  if (path === "/chat" && get) {
    const sinceRaw = url.searchParams.get("since");
    const since = sinceRaw ? Number(sinceRaw) : 0;
    let log = await chatLog(env);
    if (Number.isFinite(since) && since > 0) {
      log = log.filter((m) => m && typeof m.at === "number" && m.at > since);
    }
    return json(env, { ok: true, messages: log.slice(-100) });
  }

  if (path === "/chat" && post) {
    const user = await authUser(env, request);
    if (!user) return err(env, 401, "not signed in");
    const body = await readJson(request);
    if (!body) return err(env, 400, "bad JSON");
    const text = String(body.text ?? "").trim();
    if (text.length < 1 || text.length > 200) return err(env, 400, "message must be 1 to 200 characters");
    const filtered = filterProfanity(text);
    const msg = { id: randomHex(8), user: user.username, text: filtered, at: Date.now() };
    let log = await chatLog(env);
    log.push(msg);
    if (log.length > 200) log = log.slice(-200);
    await env.KV.put("chat:log", JSON.stringify(log));
    return json(env, { ok: true, message: msg, messages: log.slice(-100) });
  }

  // ---------------- plugin store ----------------
  if (path === "/plugins" && get) {
    return json(env, { ok: true, plugins: await pluginList(env) });
  }

  if (path === "/plugins" && post) {
    const user = await authUser(env, request);
    if (!user) return err(env, 401, "not signed in");
    const body = await readJson(request);
    if (!body) return err(env, 400, "bad JSON");
    const id = String(body.id || "").trim().toLowerCase();
    const title = String(body.title || "").trim();
    const exe = String(body.exe || "").trim();
    if (!validPluginId(id)) return err(env, 400, "id must be 2 to 32 lowercase letters, digits or -");
    if (title.length < 2 || title.length > 60) return err(env, 400, "title must be 2 to 60 characters");
    if (!exe || exe.length > 80 || /[\\/]/.test(exe)) return err(env, 400, "bad exe name");
    const entry = {
      id,
      title,
      author: String(body.author || user.username).trim().slice(0, 40) || user.username,
      description: String(body.description || "").trim().slice(0, 300),
      exe,
      url: String(body.url || "").trim().slice(0, 300),
      banner: String(body.banner || "").trim().slice(0, 80),
      version: String(body.version || "1.0.0").trim().slice(0, 20),
    };
    let custom = (await env.KV.get("plugins:catalog", "json")) || [];
    if (!Array.isArray(custom)) custom = [];
    custom = custom.filter((p) => p && p.id !== id);
    custom.push(entry);
    await env.KV.put("plugins:catalog", JSON.stringify(custom));
    return json(env, { ok: true, plugin: entry, plugins: await pluginList(env) });
  }

  // ---------------- online games (rooms) ----------------
  if (path === "/rooms" && post) {
    const user = await authUser(env, request);
    if (!user) return err(env, 401, "not signed in");
    const body = await readJson(request);
    if (!body) return err(env, 400, "bad JSON");
    const game = String(body.game || "ttt");
    if (game !== "ttt" && game !== "c4") return err(env, 400, "game must be ttt or c4");
    const code = normalizeCode(body.friend_code);
    if (!code) return err(env, 400, "bad friend code");
    const otherEmail = await env.KV.get("code:" + code);
    if (!otherEmail) return err(env, 404, "friend code not found");
    if (otherEmail === user.email) return err(env, 400, "you cannot invite yourself");
    const friends = (await env.KV.get("friends:" + user.email, "json")) || [];
    if (!Array.isArray(friends) || !friends.includes(otherEmail)) return err(env, 400, "add this player as a friend first");
    const other = await getUser(env, otherEmail);
    if (!other) return err(env, 404, "friend code not found");
    let roomCode = "";
    for (let i = 0; i < 10; i++) {
      roomCode = makeRoomCode();
      if (!(await env.KV.get("room:" + roomCode))) break;
      roomCode = "";
    }
    if (!roomCode) return err(env, 500, "could not make a room code, try again");
    const room = {
      code: roomCode,
      game,
      invitee_email: other.email,
      invitee_name: other.username,
      host_email: user.email,
      host_name: user.username,
      guest_email: "",
      guest_name: "",
      board: roomBoard(game),
      turn: "host",
      status: "waiting",
      updated: Date.now(),
    };
    await putKv(env, "room:" + roomCode, room, 3600);
    let inv = await inviteList(env, other.email);
    inv = inv.filter((c) => c !== roomCode);
    inv.unshift(roomCode);
    await env.KV.put("invites:" + other.email, JSON.stringify(inv.slice(0, 10)));
    return json(env, { ok: true, room: publicRoom(room, user) });
  }

  if (path === "/rooms" && get) {
    const user = await authUser(env, request);
    if (!user) return err(env, 401, "not signed in");
    const code = normalizeRoomCode(url.searchParams.get("code"));
    if (!code) return err(env, 400, "bad room code");
    const room = await env.KV.get("room:" + code, "json");
    if (!room) return err(env, 404, "room not found or closed");
    if (room.host_email !== user.email && room.guest_email !== user.email) return err(env, 403, "not in this room");
    return json(env, { ok: true, room: publicRoom(room, user) });
  }

  if (path === "/online/invites" && get) {
    const user = await authUser(env, request);
    if (!user) return err(env, 401, "not signed in");
    const codes = await inviteList(env, user.email);
    const rooms = [];
    const keep = [];
    for (const code of codes) {
      const room = await env.KV.get("room:" + code, "json");
      if (!room) continue;
      if (room.status === "waiting" && room.invitee_email === user.email) {
        rooms.push({ code: room.code, game: room.game, host: room.host_name });
        keep.push(code);
      } else if (room.guest_email === user.email && room.status === "playing") {
        rooms.push({ code: room.code, game: room.game, host: room.host_name, started: true });
        keep.push(code);
      }
    }
    if (keep.length !== codes.length) await env.KV.put("invites:" + user.email, JSON.stringify(keep));
    return json(env, { ok: true, rooms });
  }

  if (path === "/rooms/join" && post) {
    const user = await authUser(env, request);
    if (!user) return err(env, 401, "not signed in");
    const body = await readJson(request);
    if (!body) return err(env, 400, "bad JSON");
    const code = normalizeRoomCode(body.code);
    if (!code) return err(env, 400, "type the 6 character room code");
    const room = await env.KV.get("room:" + code, "json");
    if (!room) return err(env, 404, "room not found or closed");
    if (room.host_email === user.email) return json(env, { ok: true, room: publicRoom(room, user) });
    if (!room.guest_email) {
      if (room.invitee_email && room.invitee_email !== user.email) return err(env, 403, "this room is for another player");
      room.guest_email = user.email;
      room.guest_name = user.username;
      room.status = "playing";
      room.updated = Date.now();
      await putKv(env, "room:" + code, room, 3600);
      const inv = (await inviteList(env, user.email)).filter((c) => c !== code);
      await env.KV.put("invites:" + user.email, JSON.stringify(inv));
      const hostInv = (await inviteList(env, room.host_email)).filter((c) => c !== code);
      await env.KV.put("invites:" + room.host_email, JSON.stringify(hostInv));
    }
    if (room.guest_email !== user.email) return err(env, 403, "this room is full");
    return json(env, { ok: true, room: publicRoom(room, user) });
  }

  if (path === "/rooms/move" && post) {
    const user = await authUser(env, request);
    if (!user) return err(env, 401, "not signed in");
    const body = await readJson(request);
    if (!body) return err(env, 400, "bad JSON");
    const code = normalizeRoomCode(body.code);
    if (!code) return err(env, 400, "bad room code");
    const room = await env.KV.get("room:" + code, "json");
    if (!room) return err(env, 404, "room not found or closed");
    if (room.status !== "playing") return err(env, 409, "the game is not running");
    const you = room.host_email === user.email ? "host" : room.guest_email === user.email ? "guest" : "";
    if (!you) return err(env, 403, "not in this room");
    if (you !== room.turn) return err(env, 409, "wait for your turn");
    const bad = applyMove(room, you === "host", body.move);
    if (bad) return err(env, 400, bad);
    await putKv(env, "room:" + code, room, 3600);
    return json(env, { ok: true, room: publicRoom(room, user) });
  }

  if (path === "/rooms/leave" && post) {
    const user = await authUser(env, request);
    if (!user) return err(env, 401, "not signed in");
    const body = await readJson(request);
    const code = normalizeRoomCode(body && body.code);
    if (!code) return err(env, 400, "bad room code");
    const room = await env.KV.get("room:" + code, "json");
    if (room) {
      if (room.host_email !== user.email && room.guest_email !== user.email) return err(env, 403, "not in this room");
      await env.KV.delete("room:" + code);
      for (const em of [room.invitee_email, room.host_email, room.guest_email]) {
        if (!em) continue;
        const inv = (await inviteList(env, em)).filter((c) => c !== code);
        await env.KV.put("invites:" + em, JSON.stringify(inv));
      }
    }
    return json(env, { ok: true });
  }

  // ---------------- voice calls ----------------
  if (path === "/voice/call" && post) {
    const user = await authUser(env, request);
    if (!user) return err(env, 401, "not signed in");
    const body = await readJson(request);
    if (!body) return err(env, 400, "bad JSON");
    const code = normalizeCode(body.friend_code);
    if (!code) return err(env, 400, "bad friend code");
    const otherEmail = await env.KV.get("code:" + code);
    if (!otherEmail) return err(env, 404, "friend code not found");
    if (otherEmail === user.email) return err(env, 400, "you cannot call yourself");
    const friends = (await env.KV.get("friends:" + user.email, "json")) || [];
    if (!Array.isArray(friends) || !friends.includes(otherEmail)) return err(env, 400, "add this player as a friend first");
    const other = await getUser(env, otherEmail);
    if (!other) return err(env, 404, "friend code not found");
    const id = randomHex(6);
    const call = {
      id,
      from_email: user.email,
      from_name: user.username,
      to_email: other.email,
      to_name: other.username,
      status: "ringing",
      a: [],
      b: [],
      created: Date.now(),
    };
    await putKv(env, "call:" + id, call, 1800);
    let calls = (await env.KV.get("calls:" + other.email, "json")) || [];
    if (!Array.isArray(calls)) calls = [];
    calls = calls.filter((c) => c !== id);
    calls.unshift(id);
    await env.KV.put("calls:" + other.email, JSON.stringify(calls.slice(0, 10)));
    return json(env, { ok: true, call: { id, to: other.username, status: "ringing" } });
  }

  if (path === "/voice/incoming" && get) {
    const user = await authUser(env, request);
    if (!user) return err(env, 401, "not signed in");
    const ids = (await env.KV.get("calls:" + user.email, "json")) || [];
    let found = null;
    const keep = [];
    for (const id of Array.isArray(ids) ? ids : []) {
      const call = await env.KV.get("call:" + id, "json");
      if (!call) continue;
      if (call.to_email !== user.email) continue;
      if (call.status === "ringing") {
        if (!found) found = { id: call.id, from: call.from_name, from_email: call.from_email, status: call.status };
        keep.push(id);
      } else if (call.status === "accepted") {
        keep.push(id);
      } else if (Date.now() - call.created < 60000) {
        keep.push(id);
      }
    }
    if (keep.length !== ids.length) await env.KV.put("calls:" + user.email, JSON.stringify(keep));
    return json(env, { ok: true, call: found });
  }

  if (path === "/voice/answer" && post) {
    const user = await authUser(env, request);
    if (!user) return err(env, 401, "not signed in");
    const body = await readJson(request);
    const call = body && body.id ? await env.KV.get("call:" + String(body.id), "json") : null;
    if (!call) return err(env, 404, "call not found or ended");
    if (call.to_email !== user.email) return err(env, 403, "not your call");
    if (call.status !== "ringing") return err(env, 409, "call is not ringing");
    call.status = body.accept ? "accepted" : "declined";
    await putKv(env, "call:" + call.id, call, 1800);
    return json(env, { ok: true, status: call.status });
  }

  if (path === "/voice/hangup" && post) {
    const user = await authUser(env, request);
    if (!user) return err(env, 401, "not signed in");
    const body = await readJson(request);
    const call = body && body.id ? await env.KV.get("call:" + String(body.id), "json") : null;
    if (!call) return json(env, { ok: true });
    if (call.from_email !== user.email && call.to_email !== user.email) return err(env, 403, "not your call");
    call.status = "ended";
    await putKv(env, "call:" + call.id, call, 60);
    return json(env, { ok: true });
  }

  if (path === "/voice/audio" && post) {
    const user = await authUser(env, request);
    if (!user) return err(env, 401, "not signed in");
    const body = await readJson(request);
    if (!body) return err(env, 400, "bad JSON");
    const call = body.id ? await env.KV.get("call:" + String(body.id), "json") : null;
    if (!call) return err(env, 404, "call not found or ended");
    if (call.from_email !== user.email && call.to_email !== user.email) return err(env, 403, "not your call");
    if (call.status !== "accepted") return err(env, 409, "call is not active");
    const data = String(body.data || "");
    if (!data || data.length > 8000) return err(env, 400, "bad audio chunk");
    let arr = call.from_email === user.email ? call.a : call.b;
    if (!Array.isArray(arr)) arr = [];
    arr.push(data);
    while (arr.length > 12) arr.shift();
    if (call.from_email === user.email) call.a = arr; else call.b = arr;
    call.updated = Date.now();
    await putKv(env, "call:" + call.id, call, 1800);
    return json(env, { ok: true });
  }

  if (path === "/voice/poll" && get) {
    const user = await authUser(env, request);
    if (!user) return err(env, 401, "not signed in");
    const id = url.searchParams.get("id") || "";
    const since = Math.max(0, Number(url.searchParams.get("since") || 0));
    const call = id ? await env.KV.get("call:" + id, "json") : null;
    if (!call) return json(env, { ok: true, status: "ended", chunks: [] });
    if (call.from_email !== user.email && call.to_email !== user.email) return err(env, 403, "not your call");
    const mine = call.from_email === user.email ? call.b : call.a;
    const arr = Array.isArray(mine) ? mine : [];
    const chunks = arr.slice(since).map((data, i) => ({ seq: since + i, data }));
    return json(env, { ok: true, status: call.status, chunks });
  }

  return err(env, 404, "not found");
}

export default {
  async fetch(request, env) {
    try {
      return await handle(request, env);
    } catch (e) {
      try {
        return json(env, { ok: false, error: "server error: " + String((e && e.message) || e) }, 500);
      } catch {
        return new Response(JSON.stringify({ ok: false, error: "server error" }), {
          status: 500,
          headers: { "Content-Type": "application/json; charset=utf-8" },
        });
      }
    }
  },
};
