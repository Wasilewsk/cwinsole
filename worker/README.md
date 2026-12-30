# cwinsole-api (Cloudflare Worker)

This Worker is the backend for the cwinsole app: email/password accounts, friend codes and friends, achievements, and the global chat with a profanity filter. It uses Workers KV for storage and needs no npm packages.

## Deploy

This Worker is already deployed at `https://cwinsole-api.wasilewsk.workers.dev` (KV namespace id is in `wrangler.toml`). The steps below deploy it again or deploy your own copy.

1. Install Wrangler and log in:

   ```
   npm install -g wrangler
   wrangler login
   ```

2. Go to the `worker` folder and create the KV namespace:

   ```
   cd worker
   wrangler kv namespace create KV
   ```

   Copy the id from the output and paste it into `wrangler.toml`, replacing `REPLACE_WITH_YOUR_KV_NAMESPACE_ID`.

3. Deploy:

   ```
   wrangler deploy
   ```

   Wrangler prints your URL, like `https://cwinsole-api.<your-subdomain>.workers.dev`.

4. In cwinsole, open Settings > Profile and Network ID > Cloud server URL and type that URL (for example `https://cwinsole-api.yourname.workers.dev`, no trailing slash). The app already uses `https://cwinsole-api.wasilewsk.workers.dev` by default.

For local testing use `wrangler dev` (it prints `http://127.0.0.1:8787`). Put that URL in the app to test before you deploy.

## Test without Cloudflare

```
node worker/test.mjs
```

The test uses an in-memory KV mock and calls the Worker handler directly. It checks the profanity filter, validators, password hashing, and every API route.

## API

All responses are JSON. Send JSON bodies with `Content-Type: application/json`. Routes that need a login use the header `Authorization: Bearer <token>`.

| Method | Path | Auth | Body / query | Returns |
| --- | --- | --- | --- | --- |
| GET | `/health` | no | - | `{ ok: true, service: "cwinsole-api" }` |
| POST | `/auth/register` | no | `{ email, password, username }` | `{ ok, token, email, username, friend_code }` |
| POST | `/auth/login` | no | `{ email, password }` | `{ ok, token, email, username, friend_code }` |
| GET | `/profile` | yes | - | `{ ok, profile: { email, username, friend_code, achievements } }` |
| POST | `/achievements` | yes | `{ id, title }` | `{ ok, achievements }` |
| GET | `/achievements?code=XXXX-XXXX` | no (or Bearer) | - | `{ ok, username, friend_code, achievements }` |
| GET | `/friends` | yes | - | `{ ok, friends: [ { friend_code, username, achievements } ] }` |
| POST | `/friends/add` | yes | `{ code }` | `{ ok, friends }` |
| POST | `/friends/remove` | yes | `{ code }` | `{ ok, friends }` |
| GET | `/chat?since=<ms>` | no | - | `{ ok, messages: [ { id, user, text, at } ] }` |
| POST | `/chat` | yes | `{ text }` | `{ ok, message, messages }` |
| POST | `/account/username` | yes | `{ username }` | `{ ok, username }` |
| POST | `/account/password` | yes | `{ current, password }` | `{ ok }` |
| POST | `/account/delete` | yes | - | `{ ok }` |

Errors return `{ ok: false, error: "..." }` with status 400, 401, 404, 409 or 500.

## Storage keys (KV)

- `user:<email>`: `{ email, username, salt, hash, friend_code, achievements: [{ id, title, at }], created }`
- `session:<token>`: email (90 day expiry)
- `code:<XXXX-XXXX>`: email
- `friends:<email>`: JSON array of friend emails
- `chat:log`: JSON array of the last 200 chat messages
- `tokens:<email>`: JSON array of session tokens for that account (used to sign out all devices after a delete)

Passwords are stored as salted SHA-256 (`salt:hash`) using Web Crypto.

## Profanity filter

`filterProfanity(text)` replaces each bad word with stars, keeps the first and last letter, and keeps the text length: `fuck` -> `f**k`, `FUCK` -> `F**K`, `shit` -> `s**t`, `ass` -> `a*s`, `5h1t` -> `5**t`. Whole words only, so `class` and `hello` are not changed. You can edit the word list at the top of `src/index.js`.
