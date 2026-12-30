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
