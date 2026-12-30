//! Client for the cwinsole Cloudflare Worker API (see `worker/`).
//! Used for cwinsole Network email sign in, achievements on profiles, friends and the global chat.

use serde_json::{json, Value};
use std::time::Duration;

#[derive(Clone, Debug)]
pub struct ChatMsg {
    pub id: String,
    pub user: String,
    pub text: String,
    pub at: u64,
}

#[derive(Clone, Debug)]
pub struct FriendInfo {
    pub code: String,
    pub username: String,
    pub achievements: usize,
}

#[derive(Clone, Debug)]
pub struct AuthInfo {
    pub token: String,
    pub email: String,
    pub username: String,
    pub friend_code: String,
}

/// Events sent from cloud threads back to the app.
pub enum CloudEvent {
    Auth { mode: u8, result: Result<AuthInfo, String> },
    Chat(Vec<ChatMsg>),
    ChatErr(String),
    ChatSent(Result<ChatMsg, String>),
    Friends(Result<Vec<FriendInfo>, String>),
    Deleted(Result<(), String>),
    Msg(String),
}

pub fn agent() -> ureq::Agent {
    ureq::AgentBuilder::new()
        .timeout(Duration::from_secs(8))
        .user_agent("cwinsole/1.0")
        .build()
}

pub fn base(url: &str) -> String {
    url.trim().trim_end_matches('/').to_string()
}

fn parse_err(v: &Value) -> String {
    if let Some(arr) = v.get("messages").and_then(|m| m.as_array()) {
        if let Some(m) = arr.first() {
            if let Some(s) = m.as_str() {
                return s.to_string();
            }
        }
    }
    if let Some(s) = v.get("error").and_then(|e| e.as_str()) {
        return s.to_string();
    }
    "The cloud server returned an error.".to_string()
}

fn post(url: &str, token: Option<&str>, body: &Value) -> Result<Value, String> {
    let mut req = agent().post(url).set("Content-Type", "application/json");
    if let Some(t) = token {
        req = req.set("Authorization", &format!("Bearer {}", t));
    }
    match req.send_json(body.clone()) {
        Ok(r) => {
            let v: Value = r.into_json().map_err(|e| format!("Bad server reply: {}", e))?;
            if v.get("ok").and_then(|o| o.as_bool()).unwrap_or(false) {
                Ok(v)
            } else {
                Err(parse_err(&v))
            }
        }
        Err(ureq::Error::Status(code, r)) => {
            if code == 404 {
                return Err("The cloud server was not found. Set the right URL in Settings.".into());
            }
            let v: Value = r.into_json().unwrap_or(Value::Null);
            let e = parse_err(&v);
            Err(if e == "The cloud server returned an error." { format!("Server error ({}).", code) } else { e })
        }
        Err(e) => Err(format!("Could not reach the cloud server: {}", e)),
    }
}

fn get(url: &str, token: Option<&str>) -> Result<Value, String> {
    let mut req = agent().get(url);
    if let Some(t) = token {
        req = req.set("Authorization", &format!("Bearer {}", t));
    }
    match req.call() {
        Ok(r) => {
            let v: Value = r.into_json().map_err(|e| format!("Bad server reply: {}", e))?;
            if v.get("ok").and_then(|o| o.as_bool()).unwrap_or(false) {
                Ok(v)
            } else {
                Err(parse_err(&v))
            }
        }
        Err(ureq::Error::Status(code, r)) => {
            let v: Value = r.into_json().unwrap_or(Value::Null);
            let e = parse_err(&v);
            Err(if code == 404 { "The cloud server was not found. Set the right URL in Settings.".into() } else if e == "The cloud server returned an error." { format!("Server error ({}).", code) } else { e })
        }
        Err(e) => Err(format!("Could not reach the cloud server: {}", e)),
    }
}

fn auth_from(v: &Value) -> AuthInfo {
    AuthInfo {
        token: v.get("token").and_then(|x| x.as_str()).unwrap_or("").to_string(),
        email: v.get("email").and_then(|x| x.as_str()).unwrap_or("").to_string(),
        username: v.get("username").and_then(|x| x.as_str()).unwrap_or("").to_string(),
        friend_code: v.get("friend_code").and_then(|x| x.as_str()).unwrap_or("").to_string(),
    }
}

pub fn register(base_url: &str, email: &str, password: &str, username: &str) -> Result<AuthInfo, String> {
    if base_url.trim().is_empty() {
        return Err("No cloud server URL is set. Open Settings, Profile and Network ID, Cloud server URL.".into());
    }
    let v = post(&format!("{}/auth/register", base(base_url)), None, &json!({ "email": email, "password": password, "username": username }))?;
    Ok(auth_from(&v))
}

pub fn login(base_url: &str, email: &str, password: &str) -> Result<AuthInfo, String> {
    if base_url.trim().is_empty() {
        return Err("No cloud server URL is set. Open Settings, Profile and Network ID, Cloud server URL.".into());
    }
    let v = post(&format!("{}/auth/login", base(base_url)), None, &json!({ "email": email, "password": password }))?;
    Ok(auth_from(&v))
}

/// Used during the console setup: try to create the account, then try to sign in if it already exists.
pub fn register_or_login(base_url: &str, email: &str, password: &str, username: &str) -> Result<AuthInfo, String> {
    match register(base_url, email, password, username) {
        Ok(a) => Ok(a),
        Err(_) => login(base_url, email, password),
    }
}

pub fn push_achievement(base_url: &str, token: &str, id: &str, title: &str) -> Result<(), String> {
    if base_url.trim().is_empty() || token.trim().is_empty() {
        return Err("Not signed in.".into());
    }
    post(&format!("{}/achievements", base(base_url)), Some(token), &json!({ "id": id, "title": title }))?;
    Ok(())
}

fn friends_from(v: &Value) -> Vec<FriendInfo> {
    let mut out = Vec::new();
    if let Some(arr) = v.get("friends").and_then(|a| a.as_array()) {
        for f in arr {
            out.push(FriendInfo {
                code: f.get("friend_code").and_then(|x| x.as_str()).unwrap_or("").to_string(),
                username: f.get("username").and_then(|x| x.as_str()).unwrap_or("").to_string(),
                achievements: f.get("achievements").and_then(|a| a.as_array()).map(|a| a.len()).unwrap_or(0),
            });
        }
    }
    out
}

pub fn friends(base_url: &str, token: &str) -> Result<Vec<FriendInfo>, String> {
    let v = get(&format!("{}/friends", base(base_url)), Some(token))?;
    Ok(friends_from(&v))
}

pub fn friend_add(base_url: &str, token: &str, code: &str) -> Result<Vec<FriendInfo>, String> {
    let v = post(&format!("{}/friends/add", base(base_url)), Some(token), &json!({ "code": code }))?;
    Ok(friends_from(&v))
}

pub fn friend_remove(base_url: &str, token: &str, code: &str) -> Result<Vec<FriendInfo>, String> {
    let v = post(&format!("{}/friends/remove", base(base_url)), Some(token), &json!({ "code": code }))?;
    Ok(friends_from(&v))
}

/// Change the user name of the signed-in account.
pub fn account_username(base_url: &str, token: &str, username: &str) -> Result<String, String> {
    let v = post(&format!("{}/account/username", base(base_url)), Some(token), &json!({ "username": username }))?;
    let un = v.get("username").and_then(|x| x.as_str()).unwrap_or(username).to_string();
    Ok(format!("Your user name is now {}.", un))
}

/// Change the password of the signed-in account.
pub fn account_password(base_url: &str, token: &str, current: &str, password: &str) -> Result<String, String> {
    post(&format!("{}/account/password", base(base_url)), Some(token), &json!({ "current": current, "password": password }))?;
    Ok("Password changed.".to_string())
}

/// Delete the signed-in account from the cloud server.
pub fn account_delete(base_url: &str, token: &str) -> Result<(), String> {
    post(&format!("{}/account/delete", base(base_url)), Some(token), &json!({}))?;
    Ok(())
}

/// A plug-in in the cwinsole Plugin Store.
#[derive(Clone, Debug)]
pub struct StorePlugin {
    pub id: String,
    pub title: String,
    pub author: String,
    pub description: String,
    pub exe: String,
    pub url: String,
    pub banner: String,
    pub version: String,
}

pub fn plugin_store(base_url: &str) -> Result<Vec<StorePlugin>, String> {
    if base_url.trim().is_empty() {
        return Err("No cloud server URL is set.".into());
    }
    let v = get(&format!("{}/plugins", base(base_url)), None)?;
    let mut out = Vec::new();
    if let Some(arr) = v.get("plugins").and_then(|a| a.as_array()) {
        for p in arr {
            let g = |k: &str| p.get(k).and_then(|x| x.as_str()).unwrap_or("").to_string();
            let id = g("id");
            if id.is_empty() {
                continue;
            }
            out.push(StorePlugin {
                id,
                title: g("title"),
                author: g("author"),
                description: g("description"),
                exe: g("exe"),
                url: g("url"),
                banner: g("banner"),
                version: g("version"),
            });
        }
    }
    Ok(out)
}

#[derive(Clone, Debug)]
pub struct RoomState {
    pub code: String,
    pub game: String,
    pub host: String,
    pub guest: String,
    pub board: String,
    pub turn: String,
    pub status: String,
    pub you: String,
}

fn room_from(v: &Value) -> Option<RoomState> {
    let r = v.get("room")?;
    let g = |k: &str| r.get(k).and_then(|x| x.as_str()).unwrap_or("").to_string();
    Some(RoomState {
        code: g("code"),
        game: g("game"),
        host: g("host"),
        guest: g("guest"),
        board: g("board"),
        turn: g("turn"),
        status: g("status"),
        you: g("you"),
    })
}

pub fn room_create(base_url: &str, token: &str, game: &str, friend_code: &str) -> Result<RoomState, String> {
    let v = post(&format!("{}/rooms", base(base_url)), Some(token), &json!({ "game": game, "friend_code": friend_code }))?;
    room_from(&v).ok_or_else(|| "Bad server reply.".into())
}

pub fn room_join(base_url: &str, token: &str, code: &str) -> Result<RoomState, String> {
    let v = post(&format!("{}/rooms/join", base(base_url)), Some(token), &json!({ "code": code }))?;
    room_from(&v).ok_or_else(|| "Bad server reply.".into())
}

pub fn room_get(base_url: &str, token: &str, code: &str) -> Result<RoomState, String> {
    let v = get(&format!("{}/rooms?code={}", base(base_url), code), Some(token))?;
    room_from(&v).ok_or_else(|| "Bad server reply.".into())
}

pub fn room_move(base_url: &str, token: &str, code: &str, mv: u32) -> Result<RoomState, String> {
    let v = post(&format!("{}/rooms/move", base(base_url)), Some(token), &json!({ "code": code, "move": mv }))?;
    room_from(&v).ok_or_else(|| "Bad server reply.".into())
}

pub fn room_leave(base_url: &str, token: &str, code: &str) -> Result<(), String> {
    post(&format!("{}/rooms/leave", base(base_url)), Some(token), &json!({ "code": code }))?;
    Ok(())
}

#[derive(Clone, Debug)]
pub struct InviteInfo {
    pub code: String,
    pub game: String,
    pub host: String,
    pub started: bool,
}

pub fn online_invites(base_url: &str, token: &str) -> Result<Vec<InviteInfo>, String> {
    let v = get(&format!("{}/online/invites", base(base_url)), Some(token))?;
    let mut out = Vec::new();
    if let Some(arr) = v.get("rooms").and_then(|a| a.as_array()) {
        for r in arr {
            let g = |k: &str| r.get(k).and_then(|x| x.as_str()).unwrap_or("").to_string();
            out.push(InviteInfo {
                code: g("code"),
                game: g("game"),
                host: g("host"),
                started: r.get("started").and_then(|x| x.as_bool()).unwrap_or(false),
            });
        }
    }
    Ok(out)
}

pub fn voice_call(base_url: &str, token: &str, friend_code: &str) -> Result<(String, String), String> {
    let v = post(&format!("{}/voice/call", base(base_url)), Some(token), &json!({ "friend_code": friend_code }))?;
    let call = v.get("call").cloned().unwrap_or(Value::Null);
    let id = call.get("id").and_then(|x| x.as_str()).unwrap_or("").to_string();
    let to = call.get("to").and_then(|x| x.as_str()).unwrap_or("").to_string();
    if id.is_empty() {
        return Err("Bad server reply.".into());
    }
    Ok((id, to))
}

pub fn voice_incoming(base_url: &str, token: &str) -> Result<Option<(String, String)>, String> {
    let v = get(&format!("{}/voice/incoming", base(base_url)), Some(token))?;
    let call = match v.get("call") {
        Some(c) if !c.is_null() => c,
        _ => return Ok(None),
    };
    let id = call.get("id").and_then(|x| x.as_str()).unwrap_or("").to_string();
    let from = call.get("from").and_then(|x| x.as_str()).unwrap_or("").to_string();
    if id.is_empty() {
        return Ok(None);
    }
    Ok(Some((id, from)))
}

pub fn voice_answer(base_url: &str, token: &str, id: &str, accept: bool) -> Result<(), String> {
    post(&format!("{}/voice/answer", base(base_url)), Some(token), &json!({ "id": id, "accept": accept }))?;
    Ok(())
}

pub fn voice_hangup(base_url: &str, token: &str, id: &str) -> Result<(), String> {
    post(&format!("{}/voice/hangup", base(base_url)), Some(token), &json!({ "id": id }))?;
    Ok(())
}

pub fn voice_audio(base_url: &str, token: &str, id: &str, data: &str) -> Result<(), String> {
    post(&format!("{}/voice/audio", base(base_url)), Some(token), &json!({ "id": id, "data": data }))?;
    Ok(())
}

pub fn voice_poll(base_url: &str, token: &str, id: &str, since: usize) -> Result<(String, Vec<(usize, String)>), String> {
    let v = get(&format!("{}/voice/poll?id={}&since={}", base(base_url), id, since), Some(token))?;
    let status = v.get("status").and_then(|x| x.as_str()).unwrap_or("ended").to_string();
    let mut out = Vec::new();
    if let Some(arr) = v.get("chunks").and_then(|a| a.as_array()) {
        for c in arr {
            let seq = c.get("seq").and_then(|x| x.as_u64()).unwrap_or(0) as usize;
            let data = c.get("data").and_then(|x| x.as_str()).unwrap_or("").to_string();
            out.push((seq, data));
        }
    }
    Ok((status, out))
}

pub fn chat_fetch(base_url: &str, since: u64) -> Result<Vec<ChatMsg>, String> {
    let v = get(&format!("{}/chat?since={}", base(base_url), since), None)?;
    let mut out = Vec::new();
    if let Some(arr) = v.get("messages").and_then(|a| a.as_array()) {
        for m in arr {
            out.push(ChatMsg {
                id: m.get("id").and_then(|x| x.as_str()).unwrap_or("").to_string(),
                user: m.get("user").and_then(|x| x.as_str()).unwrap_or("").to_string(),
                text: m.get("text").and_then(|x| x.as_str()).unwrap_or("").to_string(),
                at: m.get("at").and_then(|x| x.as_u64()).unwrap_or(0),
            });
        }
    }
    Ok(out)
}

pub fn chat_send(base_url: &str, token: &str, text: &str) -> Result<ChatMsg, String> {
    let v = post(&format!("{}/chat", base(base_url)), Some(token), &json!({ "text": text }))?;
    let m = v.get("message").cloned().unwrap_or(Value::Null);
    Ok(ChatMsg {
        id: m.get("id").and_then(|x| x.as_str()).unwrap_or("").to_string(),
        user: m.get("user").and_then(|x| x.as_str()).unwrap_or("").to_string(),
        text: m.get("text").and_then(|x| x.as_str()).unwrap_or("").to_string(),
        at: m.get("at").and_then(|x| x.as_u64()).unwrap_or(0),
    })
}
