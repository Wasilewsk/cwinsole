// Plain Node test for the cwinsole-api worker. Run with: node worker/test.mjs
// No dependencies. Uses a small in-memory KV mock and calls the worker fetch handler directly.
import worker, {
  filterProfanity,
  normalizeEmail,
  validEmail,
  validPassword,
  validUsername,
  normalizeCode,
  makeFriendCode,
  hashPassword,
  verifyPassword,
  achievementList,
  addAchievement,
} from "./src/index.js";

let fails = 0;
function check(name, ok, extra = "") {
  console.log((ok ? "PASS " : "FAIL ") + name + (extra ? " " + extra : ""));
  if (!ok) fails++;
}

// ---------- pure helpers ----------
check("profanity: fuck you", filterProfanity("fuck you") === "f**k you", filterProfanity("fuck you"));
check("profanity: FUCK", filterProfanity("FUCK") === "F**K", filterProfanity("FUCK"));
check("profanity: shit happens", filterProfanity("shit happens") === "s**t happens", filterProfanity("shit happens"));
check("profanity: ass", filterProfanity("ass") === "a*s", filterProfanity("ass"));
check("profanity: class is safe", filterProfanity("class") === "class", filterProfanity("class"));
check("profanity: hello is safe", filterProfanity("hello world") === "hello world", filterProfanity("hello world"));
check("profanity: leet 5h1t", filterProfanity("5h1t") === "5**t", filterProfanity("5h1t"));
check("profanity: punctuation kept", filterProfanity("fuck!") === "f**k!", filterProfanity("fuck!"));
check("profanity: mixed case", filterProfanity("FuCk") === "F**k", filterProfanity("FuCk"));

check("makeFriendCode shape", /^[A-HJ-NP-Z2-9]{4}-[A-HJ-NP-Z2-9]{4}$/.test(makeFriendCode()));
check("normalizeCode", normalizeCode(" abcd-2345 ") === "ABCD-2345" && normalizeCode("short") === null);
check("validEmail", validEmail("a@b.co") && validEmail("User@Example.COM") && !validEmail("nope") && !validEmail("a@b") && !validEmail("@b.co"));
check("normalizeEmail", normalizeEmail(" User@Example.COM ") === "user@example.com");
check("validPassword", validPassword("secret1") && !validPassword("12345"));
check("validUsername", validUsername("Player_1") && !validUsername("a") && !validUsername("has space") && !validUsername("x".repeat(17)));
check("achievementList filters", achievementList([{ id: "a", title: "A", at: 1 }, { id: "bad" }, null]).length === 1);
check("addAchievement unique", addAchievement(addAchievement([], "a", "A", 1), "a", "A2", 2).length === 1);

const stamp = await hashPassword("secret1", "abcd");
check("hashPassword 64 hex", /^[0-9a-f]{64}$/.test(stamp), stamp);
check("verifyPassword good", await verifyPassword("secret1", "abcd", stamp));
check("verifyPassword bad", !(await verifyPassword("secret2", "abcd", stamp)));

// ---------- API flow with a KV mock ----------
class MemKV {
  constructor() {
    this.map = new Map();
  }
  async get(key, type) {
    const v = this.map.get(key);
    if (v === undefined) return null;
    if (type === "json") {
      try {
        return JSON.parse(v);
      } catch {
        return null;
      }
    }
    return v;
  }
  async put(key, value, opts = {}) {
    this.map.set(key, String(value));
    if (opts.expirationTtl) this.ttl = opts.expirationTtl;
  }
  async delete(key) {
    this.map.delete(key);
  }
}

const env = { KV: new MemKV(), ALLOWED_ORIGIN: "*" };

async function call(method, path, { token = "", body = null } = {}) {
  const headers = {};
  if (token) headers.Authorization = "Bearer " + token;
  if (body !== null) headers["Content-Type"] = "application/json";
  const req = new Request("https://cwinsole-api.example.workers.dev" + path, {
    method,
    headers,
    body: body !== null ? JSON.stringify(body) : undefined,
  });
  const res = await worker.fetch(req, env);
  const text = await res.text();
  let data = null;
  try {
    data = JSON.parse(text);
  } catch {
    data = null;
  }
  return { status: res.status, data };
}

let r = await call("GET", "/health");
check("GET /health", r.status === 200 && r.data && r.data.ok === true && r.data.service === "cwinsole-api");

r = await call("POST", "/auth/register", { body: { email: "alice@example.com", password: "secret1", username: "Alice" } });
check("register alice", r.status === 200 && r.data.ok && r.data.friend_code && r.data.token, JSON.stringify(r.data));
const alice = r.data;

r = await call("POST", "/auth/register", { body: { email: "alice@example.com", password: "secret1", username: "Alice2" } });
check("register duplicate email 409", r.status === 409 && r.data.ok === false);

r = await call("POST", "/auth/register", { body: { email: "bad", password: "secret1", username: "Bob" } });
check("register bad email 400", r.status === 400);

r = await call("POST", "/auth/register", { body: { email: "bob@example.com", password: "secret2", username: "Bob" } });
const bob = r.data;
check("register bob", r.status === 200 && bob.ok);

r = await call("POST", "/auth/login", { body: { email: "alice@example.com", password: "secret1" } });
check("login alice", r.status === 200 && r.data.ok && r.data.friend_code === alice.friend_code);
r = await call("POST", "/auth/login", { body: { email: "alice@example.com", password: "wrongpw" } });
check("login wrong password 401", r.status === 401);

r = await call("GET", "/profile", { token: alice.token });
check("profile", r.status === 200 && r.data.profile.email === "alice@example.com" && r.data.profile.friend_code === alice.friend_code);

r = await call("POST", "/achievements", { token: alice.token, body: { id: "first-setup", title: "First setup" } });
check("add achievement", r.status === 200 && r.data.achievements.length === 1);
r = await call("POST", "/achievements", { token: alice.token, body: { id: "first-setup", title: "First setup" } });
check("achievement is unique", r.status === 200 && r.data.achievements.length === 1);
r = await call("GET", "/achievements?code=" + bob.friend_code);
check("public achievements by friend code", r.status === 200 && r.data.username === "Bob" && Array.isArray(r.data.achievements));

r = await call("POST", "/friends/add", { token: alice.token, body: { code: alice.friend_code } });
check("cannot add self", r.status === 400);
r = await call("POST", "/friends/add", { token: alice.token, body: { code: "ZZZZ-ZZZZ" } });
check("unknown friend code 404", r.status === 404);
r = await call("POST", "/friends/add", { token: alice.token, body: { code: bob.friend_code } });
check("alice adds bob", r.status === 200 && r.data.friends.length === 1 && r.data.friends[0].username === "Bob");
r = await call("GET", "/friends", { token: bob.token });
check("friends are mutual", r.status === 200 && r.data.friends.length === 1 && r.data.friends[0].username === "Alice");
r = await call("POST", "/friends/remove", { token: bob.token, body: { code: alice.friend_code } });
check("remove friend", r.status === 200 && r.data.friends.length === 0);
r = await call("GET", "/friends", { token: alice.token });
check("friend removed both ways", r.status === 200 && r.data.friends.length === 0);

r = await call("POST", "/chat", { token: alice.token, body: { text: "hello everyone" } });
check("chat send", r.status === 200 && r.data.ok && r.data.message.user === "Alice" && r.data.message.text === "hello everyone");
r = await call("POST", "/chat", { token: bob.token, body: { text: "fuck you all" } });
check("chat filters profanity", r.status === 200 && r.data.message.text === "f**k you all", r.data.message && r.data.message.text);
r = await call("POST", "/chat", { body: { text: "not signed in" } });
check("chat needs sign in", r.status === 401);
r = await call("POST", "/chat", { token: alice.token, body: { text: "   " } });
check("chat rejects empty", r.status === 400);
r = await call("POST", "/chat", { token: alice.token, body: { text: "x".repeat(201) } });
check("chat rejects too long", r.status === 400);
r = await call("GET", "/chat");
check("chat get", r.status === 200 && r.data.messages.length === 2 && r.data.messages[1].text === "f**k you all");
const since = r.data.messages[1].at;
r = await call("GET", "/chat?since=" + since);
check("chat since filter", r.status === 200 && r.data.messages.length === 0);
r = await call("POST", "/account/username", { token: alice.token, body: { username: "AliceNew" } });
check("account change username", r.status === 200 && r.data.ok && r.data.username === "AliceNew", JSON.stringify(r.data));
r = await call("POST", "/account/username", { token: alice.token, body: { username: "a" } });
check("account bad username 400", r.status === 400);
r = await call("POST", "/account/password", { token: alice.token, body: { current: "wrong", password: "newpass1" } });
check("account password wrong current 403", r.status === 403);
r = await call("POST", "/account/password", { token: alice.token, body: { current: "secret1", password: "newpass1" } });
check("account change password", r.status === 200 && r.data.ok);
r = await call("POST", "/auth/login", { body: { email: "alice@example.com", password: "newpass1" } });
check("login with new password", r.status === 200 && r.data.ok && r.data.username === "AliceNew");
const aliceOldToken = alice.token;
r = await call("POST", "/friends/add", { token: bob.token, body: { code: alice.friend_code } });
check("bob adds alice before delete", r.status === 200 && r.data.friends.length === 1);
r = await call("POST", "/account/delete", { body: {} });
check("account delete needs sign in", r.status === 401);
r = await call("POST", "/account/delete", { token: aliceOldToken, body: {} });
check("account delete", r.status === 200 && r.data.ok && r.data.deleted === true, JSON.stringify(r.data));
r = await call("GET", "/profile", { token: aliceOldToken });
check("deleted account token is dead", r.status === 401);
r = await call("POST", "/auth/login", { body: { email: "alice@example.com", password: "newpass1" } });
check("deleted account cannot login", r.status === 401);
r = await call("GET", "/friends", { token: bob.token });
check("deleted account removed from friends", r.status === 200 && r.data.friends.length === 0);
r = await call("GET", "/achievements?code=" + alice.friend_code);
check("deleted friend code is gone", r.status === 404);
r = await call("POST", "/account/delete", { token: bob.token, body: {} });
check("bob deletes his account", r.status === 200 && r.data.ok);
r = await call("POST", "/account/delete", { token: bob.token, body: {} });
check("delete with dead token 401", r.status === 401);

r = await call("GET", "/nope");
check("404 unknown route", r.status === 404 && r.data.ok === false);

console.log(fails === 0 ? "ALL WORKER TESTS PASSED" : "WORKER TEST FAILURES: " + fails);
process.exit(fails === 0 ? 0 : 1);
