use serde_json::{json, Value};
use std::fs;
use std::io::{BufRead, BufReader, Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::mpsc::Sender;
use std::time::Duration;

#[derive(Clone, Debug)]
pub struct SearchItem {
    pub source: String,
    pub title: String,
    pub id: String,
    pub url: String,
    pub banner: String,
    pub detail: String,
}

#[derive(Clone, Debug, Default)]
pub struct DayInfo {
    pub name: String,
    pub hi: f32,
    pub lo: f32,
    pub desc: String,
}

#[derive(Clone, Debug, Default)]
pub struct WeatherInfo {
    pub place: String,
    pub temp: f32,
    pub desc: String,
    pub humidity: String,
    pub wind: String,
    pub feels: String,
    pub days: Vec<DayInfo>,
}

pub enum BgMsg {
    Search {
        source: String,
        query: String,
        items: Vec<SearchItem>,
        error: String,
    },
    Weather(Result<WeatherInfo, String>),
    Progress {
        id: String,
        percent: f32,
        status: String,
    },
    Banner {
        game_id: String,
        path: String,
    },
    Done {
        id: String,
        ok: bool,
        msg: String,
    },
    Log(String),
    NetTest(bool),
    NetCheck(bool),
    Cloud(crate::cloud::CloudEvent),
    Update(Result<Option<crate::update::ReleaseInfo>, String>),
    UpdateInstalling(Result<(), String>),
    YtSearch {
        query: String,
        items: Vec<crate::youtube::YtVideo>,
        error: String,
    },
    YtProgress {
        id: String,
        percent: f32,
    },
    YtDone {
        id: String,
        title: String,
        result: Result<std::path::PathBuf, String>,
    },
    PluginStore(Result<Vec<crate::cloud::StorePlugin>, String>),
    VoiceIncoming(Result<Option<(String, String)>, String>),
    VoiceEvent(String),
    VoiceAccepted(String, String),
    VoiceStarted(Result<(String, String), String>),
    OnlineInvites(Result<Vec<crate::cloud::InviteInfo>, String>),
    OnlineRoom(Result<crate::cloud::RoomState, String>),
    OnlineCreated(Result<crate::cloud::RoomState, String>),
}


/// A Windows network adapter from `netsh interface show interface`.
#[derive(Clone, Debug)]
pub struct NetAdapter {
    pub name: String,
    pub enabled: bool,
    pub connected: bool,
}

/// Parse the output of `netsh interface show interface`.
pub fn parse_adapters(text: &str) -> Vec<NetAdapter> {
    let mut out = Vec::new();
    for line in text.lines() {
        let l = line.trim();
        if l.is_empty() || l.starts_with("Admin") || l.starts_with("---") {
            continue;
        }
        let low = l.to_ascii_lowercase();
        let enabled = if low.starts_with("enabled") {
            true
        } else if low.starts_with("disabled") {
            false
        } else {
            continue;
        };
        let mut parts = l.split_whitespace();
        let _admin = parts.next();
        let state = parts.next().unwrap_or("").to_ascii_lowercase();
        let typ = parts.next().unwrap_or("").to_ascii_lowercase();
        let name = l.split_whitespace().skip(3).collect::<Vec<&str>>().join(" ");
        if name.is_empty() || typ == "loopback" {
            continue;
        }
        let connected = state.starts_with("connected");
        out.push(NetAdapter { name, enabled, connected });
    }
    out
}

/// List the real Windows network adapters (Wi-Fi, Ethernet, VPN and so on).
pub fn list_adapters() -> Vec<NetAdapter> {
    let mut cmd = Command::new("netsh");
    cmd.args(["interface", "show", "interface"]);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x08000000);
    }
    match cmd.output() {
        Ok(o) => parse_adapters(&String::from_utf8_lossy(&o.stdout)),
        Err(_) => Vec::new(),
    }
}

/// Turn a Windows network adapter on or off. Windows needs administrator rights for this.
pub fn set_adapter(name: &str, enable: bool) -> Result<String, String> {
    let mut cmd = Command::new("netsh");
    cmd.args([
        "interface",
        "set",
        "interface",
        &format!("name={}", name),
        &format!("admin={}", if enable { "enable" } else { "disable" }),
    ]);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x08000000);
    }
    match cmd.output() {
        Ok(o) => {
            let text = format!("{}{}", String::from_utf8_lossy(&o.stdout), String::from_utf8_lossy(&o.stderr));
            if o.status.success() {
                Ok(format!("{} is now {}.", name, if enable { "on" } else { "off" }))
            } else {
                let low = text.to_ascii_lowercase();
                if text.trim().is_empty() || low.contains("denied") || low.contains("administrator") || low.contains("access") {
                    Err(format!("Windows did not allow the change. Run cwinsole as administrator to turn {} on or off.", name))
                } else {
                    Err(format!("Could not change {}: {}", name, text.trim()))
                }
            }
        }
        Err(e) => Err(format!("netsh could not run: {}", e)),
    }
}

pub fn test_connection() -> bool {
    for url in [
        "https://api.open-meteo.com/v1/forecast?latitude=0&longitude=0&current=temperature_2m",
        "https://store.steampowered.com/api/storesearch/?term=test&cc=us&l=en",
    ] {
        if let Ok(r) = ureq::AgentBuilder::new()
            .timeout(Duration::from_secs(8))
            .user_agent("cwinsole/1.0")
            .build()
            .get(url)
            .call()
        {
            if r.status() == 200 {
                return true;
            }
        }
    }
    false
}

fn agent() -> ureq::Agent {
    ureq::AgentBuilder::new()
        .timeout(Duration::from_secs(25))
        .user_agent("Mozilla/5.0 (Windows NT 10.0; Win64; x64) cwinsole/1.0")
        .build()
}

pub fn urlencode(s: &str) -> String {
    let mut out = String::new();
    for b in s.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(b as char)
            }
            b' ' => out.push_str("%20"),
            _ => out.push_str(&format!("%{:02X}", b)),
        }
    }
    out
}

fn after<'a>(s: &'a str, pat: &str) -> Option<&'a str> {
    s.find(pat).map(|i| &s[i + pat.len()..])
}

fn until<'a>(s: &'a str, pat: &str) -> &'a str {
    match s.find(pat) {
        Some(i) => &s[..i],
        None => s,
    }
}

fn unescape(s: &str) -> String {
    s.replace("&amp;", "&")
        .replace("&quot;", "\"")
        .replace("&#39;", "'")
        .replace("&#039;", "'")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
}

pub fn steam_search(term: &str) -> Result<Vec<SearchItem>, String> {
    let url = format!(
        "https://store.steampowered.com/api/storesearch/?term={}&cc=us&l=en",
        urlencode(term)
    );
    let v: Value = agent()
        .get(&url)
        .call()
        .map_err(|e| format!("Steam search failed: {e}"))?
        .into_json()
        .map_err(|e| format!("Steam search reply was not valid: {e}"))?;
    let mut out = Vec::new();
    if let Some(items) = v["items"].as_array() {
        for it in items {
            if it["type"].as_str().unwrap_or("") != "app" {
                continue;
            }
            let name = it["name"].as_str().unwrap_or("").to_string();
            if name.is_empty() {
                continue;
            }
            let id = it["id"].as_u64().map(|n| n.to_string()).unwrap_or_default();
            if id.is_empty() {
                continue;
            }
            let price = if let Some(p) = it["price"].as_object() {
                let final_p = p.get("final").and_then(|x| x.as_u64()).unwrap_or(0);
                if final_p == 0 {
                    "Free".to_string()
                } else {
                    format!("${:.2}", final_p as f32 / 100.0)
                }
            } else {
                "Price not listed".to_string()
            };
            out.push(SearchItem {
                source: "steam".to_string(),
                title: name,
                id: id.clone(),
                url: format!("steam://install/{}", id),
                banner: it["tiny_image"].as_str().unwrap_or("").to_string(),
                detail: format!("Steam app {} - {}", id, price),
            });
        }
    }
    Ok(out)
}

pub fn epic_search(term: &str) -> Result<Vec<SearchItem>, String> {
    let query = "query searchStoreQuery($keywords: String!) { Catalog { searchStore(keywords: $keywords, count: 15) { elements { title id productSlug keyImages { type url } } } } }";
    let payload = json!({ "query": query, "variables": { "keywords": term } });
    let v: Value = agent()
        .post("https://store.epicgames.com/graphql")
        .send_json(payload)
        .map_err(|e| format!("Epic search failed: {e}"))?
        .into_json()
        .map_err(|e| format!("Epic search reply was not valid: {e}"))?;
    let mut out = Vec::new();
    let elements = v["data"]["Catalog"]["searchStore"]["elements"]
        .as_array()
        .cloned()
        .unwrap_or_default();
    for it in elements {
        let title = it["title"].as_str().unwrap_or("").to_string();
        if title.is_empty() {
            continue;
        }
        let slug = it["productSlug"]
            .as_str()
            .map(|s| s.to_string())
            .unwrap_or_else(|| it["id"].as_str().unwrap_or("").to_string());
        let mut banner = String::new();
        if let Some(imgs) = it["keyImages"].as_array() {
            for img in imgs {
                if let Some(u) = img["url"].as_str() {
                    if img["type"].as_str().unwrap_or("") == "Thumbnail" || banner.is_empty() {
                        banner = u.to_string();
                    }
                }
            }
        }
        out.push(SearchItem {
            source: "epic".to_string(),
            title,
            id: slug.clone(),
            url: String::new(),
            banner,
            detail: format!("Epic Games - {}", slug),
        });
    }
    Ok(out)
}

pub fn itch_search(term: &str) -> Result<Vec<SearchItem>, String> {
    let url = format!("https://itch.io/search?q={}", urlencode(term));
    let html = agent()
        .get(&url)
        .call()
        .map_err(|e| format!("itch.io search failed: {e}"))?
        .into_string()
        .map_err(|e| format!("itch.io search reply failed: {e}"))?;
    let mut out = Vec::new();
    let mut seen: Vec<String> = Vec::new();
    for block in html.split("data-game_id=\"").skip(1) {
        let id: String = block.chars().take_while(|c| c.is_ascii_digit()).collect();
        if id.is_empty() || seen.contains(&id) {
            continue;
        }
        let url = match block.find("href=\"http") {
            Some(i) => {
                let rest = &block[i + 6..];
                until(rest, "\"").to_string()
            }
            None => continue,
        };
        if !url.starts_with("http") {
            continue;
        }
        let title = match after(block, "class=\"title game_link\"") {
            Some(rest) => match after(rest, ">") {
                Some(r2) => unescape(until(r2, "</a>")).trim().to_string(),
                None => continue,
            },
            None => continue,
        };
        if title.is_empty() {
            continue;
        }
        let mut banner = String::new();
        if let Some(rest) = after(block, "data-lazy_src=\"") {
            banner = until(rest, "\"").to_string();
        } else if let Some(rest) = after(block, "<img") {
            if let Some(r2) = after(rest, "src=\"") {
                banner = until(r2, "\"").to_string();
            }
        }
        let detail = match after(block, "class=\"game_text\" title=\"") {
            Some(rest) => unescape(until(rest, "\"")),
            None => "itch.io game".to_string(),
        };
        seen.push(id.clone());
        out.push(SearchItem {
            source: "itch".to_string(),
            title,
            id,
            url,
            banner,
            detail: format!("itch.io - {}", detail),
        });
    }
    if out.is_empty() {
        return Err("No itch.io games found for that search.".to_string());
    }
    Ok(out)
}

fn wmo_desc(code: u64) -> &'static str {
    match code {
        0 => "Clear sky",
        1 => "Mainly clear",
        2 => "Partly cloudy",
        3 => "Overcast",
        45 | 48 => "Fog",
        51 | 53 | 55 => "Drizzle",
        56 | 57 => "Freezing drizzle",
        61 | 63 | 65 => "Rain",
        66 | 67 => "Freezing rain",
        71 | 73 | 75 => "Snow",
        77 => "Snow grains",
        80 | 81 | 82 => "Rain showers",
        85 | 86 => "Snow showers",
        95 => "Thunderstorm",
        96 | 99 => "Thunderstorm with hail",
        _ => "Unknown",
    }
}

pub fn fetch_weather(city: &str, provider: &str, api_key: &str) -> Result<WeatherInfo, String> {
    let city = city.trim();
    if city.is_empty() {
        return Err("No city is set. Open Settings and set your city.".to_string());
    }
    if provider == "openweathermap" && !api_key.trim().is_empty() {
        return fetch_weather_owm(city, api_key.trim());
    }
    fetch_weather_open_meteo(city)
}

fn fetch_weather_open_meteo(city: &str) -> Result<WeatherInfo, String> {
    let geo_url = format!(
        "https://geocoding-api.open-meteo.com/v1/search?name={}&count=1&language=en&format=json",
        urlencode(city)
    );
    let g: Value = agent()
        .get(&geo_url)
        .call()
        .map_err(|e| format!("Weather location lookup failed: {e}"))?
        .into_json()
        .map_err(|e| format!("Weather location reply failed: {e}"))?;
    let res = g["results"]
        .as_array()
        .and_then(|a| a.first())
        .ok_or_else(|| format!("City not found: {}", city))?;
    let lat = res["latitude"].as_f64().unwrap_or(0.0);
    let lon = res["longitude"].as_f64().unwrap_or(0.0);
    let name = res["name"].as_str().unwrap_or(city).to_string();
    let country = res["country"].as_str().unwrap_or("").to_string();
    let place = if country.is_empty() {
        name
    } else {
        format!("{}, {}", name, country)
    };
    let f_url = format!(
        "https://api.open-meteo.com/v1/forecast?latitude={lat}&longitude={lon}&current=temperature_2m,apparent_temperature,relative_humidity_2m,weather_code,wind_speed_10m&daily=weather_code,temperature_2m_max,temperature_2m_min&timezone=auto&forecast_days=4"
    );
    let f: Value = agent()
        .get(&f_url)
        .call()
        .map_err(|e| format!("Weather request failed: {e}"))?
        .into_json()
        .map_err(|e| format!("Weather reply failed: {e}"))?;
    let cur = &f["current"];
    let temp = cur["temperature_2m"].as_f64().unwrap_or(0.0) as f32;
    let feels = cur["apparent_temperature"].as_f64().unwrap_or(0.0) as f32;
    let humidity = cur["relative_humidity_2m"].as_f64().unwrap_or(0.0);
    let wind = cur["wind_speed_10m"].as_f64().unwrap_or(0.0);
    let code = cur["weather_code"].as_u64().unwrap_or(0);
    let mut days = Vec::new();
    let daily = &f["daily"];
    if let (Some(times), Some(hi), Some(lo), Some(codes)) = (
        daily["time"].as_array(),
        daily["temperature_2m_max"].as_array(),
        daily["temperature_2m_min"].as_array(),
        daily["weather_code"].as_array(),
    ) {
        for i in 0..times.len().min(hi.len()).min(lo.len()).min(codes.len()) {
            let date = times[i].as_str().unwrap_or("");
            let label = if i == 0 {
                "Today".to_string()
            } else if i == 1 {
                "Tomorrow".to_string()
            } else {
                date.to_string()
            };
            days.push(DayInfo {
                name: label,
                hi: hi[i].as_f64().unwrap_or(0.0) as f32,
                lo: lo[i].as_f64().unwrap_or(0.0) as f32,
                desc: wmo_desc(codes[i].as_u64().unwrap_or(0)).to_string(),
            });
        }
    }
    Ok(WeatherInfo {
        place,
        temp,
        desc: wmo_desc(code).to_string(),
        humidity: format!("{:.0}%", humidity),
        wind: format!("{:.0} km/h", wind),
        feels: format!("{:.0} degrees", feels),
        days,
    })
}

fn fetch_weather_owm(city: &str, key: &str) -> Result<WeatherInfo, String> {
    let url = format!(
        "https://api.openweathermap.org/data/2.5/weather?q={}&appid={}&units=metric",
        urlencode(city),
        urlencode(key)
    );
    let v: Value = agent()
        .get(&url)
        .call()
        .map_err(|e| format!("OpenWeatherMap request failed: {e}"))?
        .into_json()
        .map_err(|e| format!("OpenWeatherMap reply failed: {e}"))?;
    let temp = v["main"]["temp"].as_f64().unwrap_or(0.0) as f32;
    let feels = v["main"]["feels_like"].as_f64().unwrap_or(0.0) as f32;
    let humidity = v["main"]["humidity"].as_f64().unwrap_or(0.0);
    let wind_ms = v["wind"]["speed"].as_f64().unwrap_or(0.0);
    let desc = v["weather"][0]["description"]
        .as_str()
        .unwrap_or("Unknown")
        .to_string();
    let name = v["name"].as_str().unwrap_or(city).to_string();
    let country = v["sys"]["country"].as_str().unwrap_or("");
    Ok(WeatherInfo {
        place: if country.is_empty() {
            name
        } else {
            format!("{}, {}", name, country)
        },
        temp,
        desc,
        humidity: format!("{:.0}%", humidity),
        wind: format!("{:.0} km/h", wind_ms * 3.6),
        feels: format!("{:.0} degrees", feels),
        days: Vec::new(),
    })
}

pub fn download_image(url: &str, dest: &Path) -> Result<(), String> {
    if url.trim().is_empty() {
        return Err("No image address".to_string());
    }
    let resp = agent()
        .get(url)
        .call()
        .map_err(|e| format!("Image download failed: {e}"))?;
    let mut bytes: Vec<u8> = Vec::new();
    resp.into_reader()
        .take(12 * 1024 * 1024)
        .read_to_end(&mut bytes)
        .map_err(|e| format!("Image read failed: {e}"))?;
    let im = image::load_from_memory(&bytes).map_err(|e| format!("Image decode failed: {e}"))?;
    if let Some(d) = dest.parent() {
        let _ = fs::create_dir_all(d);
    }
    im.save(dest)
        .map_err(|e| format!("Image save failed: {e}"))?;
    Ok(())
}

pub fn spawn_banner_download(url: String, dest: PathBuf, game_id: String, tx: Sender<BgMsg>) {
    std::thread::spawn(move || {
        if url.trim().is_empty() {
            return;
        }
        if download_image(&url, &dest).is_ok() {
            let _ = tx.send(BgMsg::Banner {
                game_id,
                path: dest.to_string_lossy().to_string(),
            });
        }
    });
}

/// Download a game exe for the cwinsole eShop. It tries `url` first (for example a GitHub
/// release link) and falls back to `local` (for example the project's `games` folder).
/// Sends Progress messages and one Done message.
pub fn spawn_file_install(
    url: String,
    local: Option<PathBuf>,
    dest: PathBuf,
    tx: Sender<BgMsg>,
    id: String,
    title: String,
) {
    std::thread::spawn(move || {
        if let Some(d) = dest.parent() {
            let _ = fs::create_dir_all(d);
        }
        let part = dest.with_extension("part");
        let mut done = false;
        let mut err = String::new();
        if url.starts_with("http://") || url.starts_with("https://") {
            match agent().get(&url).call() {
                Ok(resp) => {
                    let total = resp
                        .header("Content-Length")
                        .and_then(|s| s.trim().parse::<u64>().ok())
                        .unwrap_or(0);
                    let mut reader = resp.into_reader();
                    match fs::File::create(&part) {
                        Ok(mut f) => {
                            let mut buf = [0u8; 32768];
                            let mut got: u64 = 0;
                            let mut last = 0u64;
                            let mut io_err = false;
                            loop {
                                match reader.read(&mut buf) {
                                    Ok(0) => break,
                                    Ok(n) => {
                                        if f.write_all(&buf[..n]).is_err() {
                                            io_err = true;
                                            break;
                                        }
                                        got += n as u64;
                                        if total > 0 && got.saturating_sub(last) > 65536 {
                                            last = got;
                                            let pct = (got as f32 / total as f32 * 100.0).min(100.0);
                                            let _ = tx.send(BgMsg::Progress {
                                                id: id.clone(),
                                                percent: pct,
                                                status: format!("Downloading {}...", title),
                                            });
                                        }
                                    }
                                    Err(e) => {
                                        err = e.to_string();
                                        io_err = true;
                                        break;
                                    }
                                }
                            }
                            if !io_err && got > 1024 {
                                match fs::rename(&part, &dest) {
                                    Ok(_) => done = true,
                                    Err(e) => err = e.to_string(),
                                }
                            } else if err.is_empty() {
                                err = "the download was empty".to_string();
                            }
                        }
                        Err(e) => err = e.to_string(),
                    }
                }
                Err(e) => err = e.to_string(),
            }
        } else {
            err = "no download address".to_string();
        }
        let _ = fs::remove_file(&part);
        if !done {
            if let Some(src) = local {
                if src.is_file() && fs::copy(&src, &dest).is_ok() {
                    let _ = tx.send(BgMsg::Progress {
                        id: id.clone(),
                        percent: 100.0,
                        status: format!("Installed {} from the local copy.", title),
                    });
                    done = true;
                }
            }
        }
        if done {
            let _ = tx.send(BgMsg::Done {
                id,
                ok: true,
                msg: format!("{} installed.", title),
            });
        } else {
            let _ = tx.send(BgMsg::Done {
                id,
                ok: false,
                msg: format!(
                    "Could not download {}: {}",
                    title,
                    if err.is_empty() { "file not found".to_string() } else { err }
                ),
            });
        }
    });
}

pub fn acf_field(text: &str, key: &str) -> Option<String> {
    let pat = format!("\"{}\"", key);
    let idx = text.find(&pat)?;
    let rest = text[idx + pat.len()..].trim_start();
    let rest = rest.strip_prefix('"')?;
    let rest = rest.strip_prefix('"').unwrap_or(rest);
    Some(until(rest, "\"").to_string())
}

pub struct SteamProgress {
    pub state_flags: u64,
    pub bytes_to_download: u64,
    pub bytes_downloaded: u64,
    pub size_on_disk: u64,
}

pub fn read_steam_manifest(acf: &Path) -> Option<SteamProgress> {
    let text = fs::read_to_string(acf).ok()?;
    let num = |k: &str| -> u64 {
        acf_field(&text, k)
            .and_then(|v| v.parse::<u64>().ok())
            .unwrap_or(0)
    };
    Some(SteamProgress {
        state_flags: num("StateFlags"),
        bytes_to_download: num("BytesToDownload"),
        bytes_downloaded: num("BytesDownloaded"),
        size_on_disk: num("SizeOnDisk"),
    })
}

pub fn steam_install(appid: &str, tx: Sender<BgMsg>, id: String) {
    let url = format!("steam://install/{}", appid);
    let res = open::that(&url);
    if let Err(e) = res {
        let _ = tx.send(BgMsg::Log(format!(
            "Could not open Steam. Is Steam installed? {}",
            e
        )));
        let _ = tx.send(BgMsg::Done {
            id,
            ok: false,
            msg: "Could not open Steam.".to_string(),
        });
    } else {
        let _ = tx.send(BgMsg::Log(format!(
            "Asked Steam to install app {}. Progress is read from the Steam download files.",
            appid
        )));
    }
}

fn parse_percent(line: &str) -> Option<f32> {
    let idx = line.find('%')?;
    let before = &line[..idx];
    let mut start = before.len();
    let bytes = before.as_bytes();
    while start > 0 {
        let c = bytes[start - 1];
        if c.is_ascii_digit() || c == b'.' {
            start -= 1;
        } else {
            break;
        }
    }
    before[start..].parse::<f32>().ok()
}

pub fn spawn_legendary_install(
    legendary: String,
    slug: String,
    title: String,
    dest: PathBuf,
    tx: Sender<BgMsg>,
    id: String,
) {
    std::thread::spawn(move || {
        let _ = fs::create_dir_all(&dest);
        let mut cmd = Command::new(&legendary);
        cmd.args(["install", &slug, "--yes", "--base-path"])
            .arg(&dest)
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        let mut child = match cmd.spawn() {
            Ok(c) => c,
            Err(e) => {
                let _ = tx.send(BgMsg::Done {
                    id,
                    ok: false,
                    msg: format!("Could not start Legendary: {}", e),
                });
                return;
            }
        };
        let _ = tx.send(BgMsg::Progress {
            id: id.clone(),
            percent: 0.0,
            status: format!("Installing {} with Legendary...", title),
        });
        let mut handles = Vec::new();
        if let Some(out) = child.stdout.take() {
            let tx2 = tx.clone();
            let id2 = id.clone();
            handles.push(std::thread::spawn(move || {
                let reader = BufReader::new(out);
                for line in reader.lines().map_while(Result::ok) {
                    let clean = line.trim().to_string();
                    if clean.is_empty() {
                        continue;
                    }
                    if let Some(p) = parse_percent(&clean) {
                        let status = clean
                            .rsplit_once(']')
                            .map(|(_, s)| s.trim().to_string())
                            .unwrap_or_else(|| clean.clone());
                        let _ = tx2.send(BgMsg::Progress {
                            id: id2.clone(),
                            percent: p,
                            status,
                        });
                    }
                }
            }));
        }
        if let Some(err) = child.stderr.take() {
            let tx2 = tx.clone();
            handles.push(std::thread::spawn(move || {
                let reader = BufReader::new(err);
                for line in reader.lines().map_while(Result::ok) {
                    let clean = line.trim().to_string();
                    if !clean.is_empty() {
                        let _ = tx2.send(BgMsg::Log(clean));
                    }
                }
            }));
        }
        for h in handles {
            let _ = h.join();
        }
        let status = child.wait();
        match status {
            Ok(s) if s.success() => {
                let _ = tx.send(BgMsg::Done {
                    id,
                    ok: true,
                    msg: format!("{} installed with Legendary.", title),
                });
            }
            Ok(s) => {
                let _ = tx.send(BgMsg::Done {
                    id,
                    ok: false,
                    msg: format!(
                        "Legendary exited with code {}. Log in to Epic first with legendary auth.",
                        s.code().unwrap_or(-1)
                    ),
                });
            }
            Err(e) => {
                let _ = tx.send(BgMsg::Done {
                    id,
                    ok: false,
                    msg: format!("Legendary failed: {}", e),
                });
            }
        }
    });
}

pub fn spawn_itch_download(
    game_id: String,
    title: String,
    api_key: String,
    dest: PathBuf,
    tx: Sender<BgMsg>,
    id: String,
) {
    std::thread::spawn(move || {
        if api_key.trim().is_empty() {
            let _ = tx.send(BgMsg::Done {
                id,
                ok: false,
                msg: "itch.io API key is not set. Add it in Settings.".to_string(),
            });
            return;
        }
        let _ = tx.send(BgMsg::Progress {
            id: id.clone(),
            percent: 0.0,
            status: format!("Looking up {} on itch.io...", title),
        });
        let url = format!(
            "https://itch.io/api/1/{}/game/{}/uploads",
            api_key.trim(),
            game_id
        );
        let v: Value = match agent().get(&url).call().map_err(|e| e.to_string()).and_then(|r| r.into_json::<Value>().map_err(|e| e.to_string())) {
            Ok(v) => v,
            Err(e) => {
                let _ = tx.send(BgMsg::Done {
                    id,
                    ok: false,
                    msg: format!("itch.io upload lookup failed: {}", e),
                });
                return;
            }
        };
        let uploads = v["uploads"].as_array().cloned().unwrap_or_default();
        if uploads.is_empty() {
            let _ = tx.send(BgMsg::Done {
                id,
                ok: false,
                msg: format!("No downloadable uploads found for {}.", title),
            });
            return;
        }
        let mut chosen = &uploads[0];
        for u in &uploads {
            if u["filename"]
                .as_str()
                .map(|f| f.to_lowercase().contains("win"))
                .unwrap_or(false)
            {
                chosen = u;
                break;
            }
        }
        let Some(dl_url) = chosen["url"].as_str() else {
            let _ = tx.send(BgMsg::Done {
                id,
                ok: false,
                msg: "itch.io upload has no download address.".to_string(),
            });
            return;
        };
        let fname = chosen["filename"]
            .as_str()
            .map(|f| f.to_string())
            .unwrap_or_else(|| format!("{}.zip", game_id));
        let safe: String = fname
            .chars()
            .map(|c| {
                if c.is_ascii_alphanumeric() || c == '.' || c == '-' || c == '_' || c == ' ' {
                    c
                } else {
                    '_'
                }
            })
            .collect();
        let out_path = dest.join(safe);
        if let Some(d) = out_path.parent() {
            let _ = fs::create_dir_all(d);
        }
        let resp = match agent().get(dl_url).call() {
            Ok(r) => r,
            Err(e) => {
                let _ = tx.send(BgMsg::Done {
                    id,
                    ok: false,
                    msg: format!("itch.io download failed: {}", e),
                });
                return;
            }
        };
        let total: u64 = resp
            .header("content-length")
            .and_then(|s| s.parse().ok())
            .unwrap_or(0);
        let mut reader = resp.into_reader();
        let mut file = match fs::File::create(&out_path) {
            Ok(f) => f,
            Err(e) => {
                let _ = tx.send(BgMsg::Done {
                    id,
                    ok: false,
                    msg: format!("Could not write download: {}", e),
                });
                return;
            }
        };
        let mut done: u64 = 0;
        let mut last_report: u64 = 0;
        let mut buf = [0u8; 65536];
        loop {
            match reader.read(&mut buf) {
                Ok(0) => break,
                Ok(n) => {
                    if file.write_all(&buf[..n]).is_err() {
                        break;
                    }
                    done += n as u64;
                    if done - last_report > 262144 {
                        last_report = done;
                        let pct = if total > 0 {
                            done as f32 / total as f32 * 100.0
                        } else {
                            0.0
                        };
                        let _ = tx.send(BgMsg::Progress {
                            id: id.clone(),
                            percent: pct,
                            status: format!(
                                "Downloading {} - {:.1} MB",
                                title,
                                done as f32 / 1048576.0
                            ),
                        });
                    }
                }
                Err(e) => {
                    let _ = tx.send(BgMsg::Done {
                        id,
                        ok: false,
                        msg: format!("itch.io download stopped: {}", e),
                    });
                    return;
                }
            }
        }
        let _ = tx.send(BgMsg::Done {
            id,
            ok: true,
            msg: format!("Downloaded {} to {}", title, out_path.display()),
        });
    });
}
