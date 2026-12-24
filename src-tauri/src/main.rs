// ATM App - overlay League of Legends perso (version Tauri / Rust de DPMapp).
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod collector;
mod gamedata;
mod keys;
mod lcu;
mod record;
mod riot;
mod util;
mod win;

use serde_json::{json, Map, Value};
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tauri::menu::{Menu, MenuItem, PredefinedMenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Emitter, LogicalPosition, LogicalSize, Manager, State, WebviewUrl, WebviewWindow, WebviewWindowBuilder};
use util::*;

const POLL_MS: u64 = 1000; // rafraichissement des donnees de la partie (le temps est interpole entre deux lectures)

struct Ov {
    click_through: bool,
    visible: bool,
    cap_held: bool,
    wheel_want: bool,
    can_scroll: bool,
    ctrl_held: bool,
    drag_origin: (f64, f64),
    last_fire: HashMap<&'static str, Instant>,
    cursor_in: bool,
    last_cursor: (i64, i64),
}

pub struct St {
    demo: &'static str, // "", "normal" ou "arena"
    ov: Mutex<Ov>,
    game_live: AtomicBool,
    builds_key: Mutex<String>,
    lobby_key: Mutex<String>,
    riot: Arc<riot::Riot>,
    collector: Arc<collector::Collector>,
    lcu: lcu::Lcu,
    rec: Arc<record::Recorder>,
    last_game: Mutex<Option<Value>>,
}
type S<'a> = State<'a, Arc<St>>;

fn main_win(app: &AppHandle) -> Option<WebviewWindow> {
    app.get_webview_window("main")
}

// ---------- ecrans, taille et position (coordonnees logiques, comme Electron) ----------
#[derive(Clone, Copy)]
struct Area {
    x: f64,
    y: f64,
    w: f64,
    h: f64,
}
fn areas(app: &AppHandle) -> Vec<Area> {
    app.available_monitors()
        .unwrap_or_default()
        .iter()
        .map(|m| {
            let s = m.scale_factor();
            let wa = m.work_area();
            Area {
                x: wa.position.x as f64 / s,
                y: wa.position.y as f64 / s,
                w: wa.size.width as f64 / s,
                h: wa.size.height as f64 / s,
            }
        })
        .collect()
}
fn nearest(app: &AppHandle, x: f64, y: f64) -> Area {
    let all = areas(app);
    let dist = |a: &Area| {
        let dx = if x < a.x {
            a.x - x
        } else if x > a.x + a.w {
            x - a.x - a.w
        } else {
            0.0
        };
        let dy = if y < a.y {
            a.y - y
        } else if y > a.y + a.h {
            y - a.y - a.h
        } else {
            0.0
        };
        dx * dx + dy * dy
    };
    all.into_iter().min_by(|a, b| dist(a).partial_cmp(&dist(b)).unwrap()).unwrap_or(Area {
        x: 0.0,
        y: 0.0,
        w: 1920.0,
        h: 1040.0,
    })
}
/// Mode facon DPM (par defaut) : la fenetre de l'overlay couvre tout l'ecran du jeu, transparente et
/// traversee par la souris, et chaque widget est place a son endroit (positions reglables avec Ctrl+P).
fn hud_on() -> bool {
    load_config().get("features").and_then(|f| f.get("hud")).and_then(|v| v.as_bool()).unwrap_or(true)
}
/// Ecran complet (barre des taches comprise) le plus proche d'un point.
fn monitor_full(app: &AppHandle, x: f64, y: f64) -> Area {
    let all: Vec<Area> = app
        .available_monitors()
        .unwrap_or_default()
        .iter()
        .map(|m| {
            let s = m.scale_factor();
            Area { x: m.position().x as f64 / s, y: m.position().y as f64 / s, w: m.size().width as f64 / s, h: m.size().height as f64 / s }
        })
        .collect();
    all.iter()
        .copied()
        .find(|a| x >= a.x && x < a.x + a.w && y >= a.y && y < a.y + a.h)
        .or_else(|| all.first().copied())
        .unwrap_or(Area { x: 0.0, y: 0.0, w: 1920.0, h: 1080.0 })
}
/// Taille et position de la fenetre de l'overlay.
fn geometry(app: &AppHandle, view: &str, scale: f64, x: f64, y: f64) -> ((f64, f64), (f64, f64)) {
    if hud_on() {
        let m = monitor_full(app, x + 1.0, y + 1.0);
        return ((m.x, m.y), (m.w, m.h));
    }
    let a = nearest(app, x, y);
    let sz = fit_size(dims(view), scale, a);
    (clamp_pos(x, y, sz.0, sz.1, a), sz)
}
fn dims(view: &str) -> (f64, f64) {
    if view == "table" {
        (960.0, 840.0)
    } else {
        (1260.0, 1100.0)
    }
}
// La fenetre ne depasse jamais l'ecran (sinon le bas serait coupe) : au-dela, on defile
fn fit_size(d: (f64, f64), sc: f64, a: Area) -> (f64, f64) {
    ((d.0 * sc).round().min(a.w - 8.0).max(480.0), (d.1 * sc).round().min(a.h - 8.0).max(360.0))
}
fn clamp_pos(x: f64, y: f64, w: f64, h: f64, a: Area) -> (f64, f64) {
    (x.max(a.x).min((a.x + a.w - w).max(a.x)), y.max(a.y).min((a.y + a.h - h).max(a.y)))
}
fn win_pos(w: &WebviewWindow) -> (f64, f64) {
    let s = w.scale_factor().unwrap_or(1.0);
    w.outer_position().map(|p| (p.x as f64 / s, p.y as f64 / s)).unwrap_or((0.0, 0.0))
}
fn save_pos(app: &AppHandle) {
    if let Some(w) = main_win(app) {
        let (x, y) = win_pos(&w);
        let mut m = Map::new();
        m.insert("x".into(), json!(x.round()));
        m.insert("y".into(), json!(y.round()));
        merge_config(m);
    }
}
fn start_position(app: &AppHandle) -> (f64, f64) {
    let c = load_config();
    let (x, y) = (c.get("x").and_then(|v| v.as_f64()), c.get("y").and_then(|v| v.as_f64()));
    if let (Some(x), Some(y)) = (x, y) {
        if areas(app)
            .iter()
            .any(|d| x >= d.x && x < d.x + d.w - 100.0 && y >= d.y && y < d.y + d.h - 100.0)
        {
            return (x, y);
        }
    }
    (80.0, 110.0)
}
fn scale_of(c: &Map<String, Value>) -> f64 {
    let s = c.get("scale").map(num).unwrap_or(1.0);
    (if s == 0.0 { 1.0 } else { s }).clamp(0.6, 1.4)
}

// ---------- modes de la fenetre ----------
fn apply_ignore(app: &AppHandle, ov: &Ov) {
    if ov.click_through {
        if let Some(w) = main_win(app) {
            win::set_ignore(&w, !(ov.cap_held || ov.wheel_want));
        }
    }
}
fn set_click_through(app: &AppHandle, st: &St, on: bool) {
    {
        let mut ov = st.ov.lock().unwrap();
        ov.click_through = on;
    }
    if let Some(w) = main_win(app) {
        win::set_ignore(&w, on);
        win::set_focusable(&w, !on);
    }
    let _ = app.emit("mode", if on { "jeu" } else { "deplacement" });
    if on {
        save_pos(app);
    }
}
fn show(app: &AppHandle, st: &St, on: bool) {
    st.ov.lock().unwrap().visible = on;
    let _ = app.emit("visible", on);
    if let Some(w) = main_win(app) {
        win::set_shown(&w, on);
    }
}
fn toggle_visible(app: &AppHandle, st: &St) {
    let v = st.ov.lock().unwrap().visible;
    log(if v { "Overlay : masque" } else { "Overlay : affiche" });
    show(app, st, !v);
}
fn toggle_move(app: &AppHandle, st: &St) {
    let (v, ct) = {
        let o = st.ov.lock().unwrap();
        (o.visible, o.click_through)
    };
    if !v {
        show(app, st, true);
    }
    set_click_through(app, st, !ct);
}
fn quit(app: &AppHandle, st: &St) {
    let last = st.last_game.lock().unwrap().clone();
    st.rec.stop(last.as_ref());
    log("Fermeture demandee.");
    st.collector.stop();
    app.exit(0);
}
// Evite qu'une meme pression soit comptee deux fois
fn fire(app: &AppHandle, st: &St, name: &'static str, f: fn(&AppHandle, &St)) {
    {
        let mut ov = st.ov.lock().unwrap();
        let now = Instant::now();
        if ov
            .last_fire
            .get(name)
            .map(|t| now.duration_since(*t) < Duration::from_millis(350))
            .unwrap_or(false)
        {
            return;
        }
        ov.last_fire.insert(name, now);
    }
    log(&format!("{name} declenche"));
    f(app, st);
}

// ---------- commandes appelees par l'interface (ex-preload.js) ----------
#[tauri::command]
fn is_demo(st: S) -> bool {
    !st.demo.is_empty()
}
#[tauri::command]
fn demo_mode(st: S) -> &'static str {
    st.demo
}
#[tauri::command]
async fn ddragon() -> Value {
    gamedata::ddragon().await
}
#[tauri::command]
async fn augments() -> Value {
    gamedata::augments().await
}
#[tauri::command]
fn collect_status(st: S) -> Value {
    st.collector.status()
}
/// Selection : build de mon champion, suggestions pour mon role, probabilite du draft
#[tauri::command]
fn draft(st: S, me: String, role: String, allies: Vec<String>, enemies: Vec<String>, owned: Vec<String>) -> Value {
    st.collector.draft(&me, &role, &allies, &enemies, &owned)
}
/// Champions possedes (numeros), lus dans le client
#[tauri::command]
async fn owned(st: S<'_>) -> Result<Vec<i64>, ()> {
    Ok(st.lcu.owned().await)
}
/// Envoie runes, sorts et set d'objets dans le client League
#[tauri::command]
async fn import_build(st: S<'_>, champ_key: i64, champ_name: String, page: Option<Value>, spells: Option<(i64, i64)>, blocks: Vec<Value>) -> Result<Value, ()> {
    log(&format!("Import du build {champ_name} dans le client."));
    Ok(st.lcu.import(champ_key, &champ_name, page, spells, blocks).await)
}
#[tauri::command]
async fn ladder(st: S<'_>) -> Result<Value, ()> {
    if collector::REMOTE.load(Ordering::Relaxed) {
        // joueur : classement de sa region lu sur le serveur (null = serveur injoignable)
        return Ok(st.riot.ladder().await.unwrap_or(Value::Null));
    }
    Ok(st.collector.ladder())
}
/// « Reessayer » dans l'overlay (serveur ATMapp injoignable) : profils, selection et statistiques
#[tauri::command]
fn retry_server(st: S) {
    st.riot.retry();
    collector::WAKE.notify_one();
}
/// Langue du client League ("fr" / "en"), None si le client n'est pas ouvert
#[tauri::command]
async fn client_lang(st: S<'_>) -> Result<Option<&'static str>, ()> {
    let (code, v) = st.lcu.send("GET", "/riotclient/region-locale", None).await;
    if code != 200 {
        return Ok(None);
    }
    Ok(vs(&v, "locale").get(..2).map(|l| if l.eq_ignore_ascii_case("fr") { "fr" } else { "en" }))
}
#[tauri::command]
fn js_log(m: String) {
    log(&format!("Overlay JS : {m}"));
}
#[tauri::command]
fn ready(app: AppHandle, st: S) {
    if let Some(w) = main_win(&app) {
        let p = w.outer_position().map(|p| (p.x, p.y)).unwrap_or((0, 0));
        let z = w.outer_size().map(|z| (z.width, z.height)).unwrap_or((0, 0));
        log(&format!("Overlay pret : position {:?}, taille {:?}", p, z));
    } else {
        log("Overlay pret, mais fenetre introuvable");
    }
    show(&app, &st, true);
    set_click_through(&app, &st, true);
    let _ = app.emit("shortcuts", json!({ "toggle": "Control+X", "move": "Control+P", "quit": "Control+Shift+Q" }));
    let c = load_config();
    let opacity = c.get("opacity").map(num).filter(|x| *x != 0.0).unwrap_or(1.0);
    let view = if c.get("view").and_then(|v| v.as_str()) == Some("table") {
        "table"
    } else {
        "cards"
    };
    let _ = app.emit(
        "prefs",
        json!({ "scale": scale_of(&c), "opacity": opacity, "view": view, "features": c.get("features").cloned().unwrap_or(json!({})) }),
    );
}
#[tauri::command]
fn set_prefs(app: AppHandle, p: Value) {
    let scale = {
        let s = vf(&p, "scale");
        (if s == 0.0 { 1.0 } else { s }).clamp(0.6, 1.4)
    };
    let opacity = {
        let o = vf(&p, "opacity");
        (if o == 0.0 { 1.0 } else { o }).clamp(0.4, 1.0)
    };
    let view = if vs(&p, "view") == "table" { "table" } else { "cards" };
    if let Some(w) = main_win(&app) {
        let (cx, cy) = win_pos(&w);
        let (cp, sz) = geometry(&app, view, scale, cx, cy);
        let _ = w.set_size(LogicalSize::new(sz.0, sz.1));
        let _ = w.set_position(LogicalPosition::new(cp.0, cp.1));
    }
    let mut m = Map::new();
    m.insert("scale".into(), json!(scale));
    m.insert("opacity".into(), json!(opacity));
    m.insert("view".into(), json!(view));
    // fusion : l'overlay ne doit pas effacer un reglage change entre-temps dans la fenetre ATM
    let feats = if let Some(newf) = p["features"].as_object() {
        let mut base = load_config().get("features").and_then(|v| v.as_object().cloned()).unwrap_or_default();
        for (k, v) in newf {
            base.insert(k.clone(), v.clone());
        }
        Value::Object(base)
    } else {
        load_config().get("features").cloned().unwrap_or(json!({}))
    };
    // capture d'ecran : protection active sauf si "protect" est decoche dans les reglages
    let protect = feats.get("protect") != Some(&json!(false));
    if let Some(w) = main_win(&app) {
        let _ = w.set_content_protected(protect);
    }
    m.insert("features".into(), feats);
    merge_config(m);
}
// ---------------------------------------------------------------- fenetre principale (client ATM)
/// Compte connecte au client League (pour le tableau de bord).
#[tauri::command]
async fn me(st: S<'_>) -> Result<Value, ()> {
    let (code, v) = st.lcu.send("GET", "/lol-summoner/v1/current-summoner", None).await;
    if code != 200 {
        return Ok(Value::Null);
    }
    let (_, reg) = st.lcu.send("GET", "/riotclient/region-locale", None).await;
    let plat = load_config().get("region").and_then(|v| v.as_str()).unwrap_or("euw1").to_lowercase();
    let region = reg["webRegion"].as_str().map(|r| r.to_lowercase()).filter(|r| !r.is_empty()).map(|r| match r.as_str() {
        "euw" => "euw1".to_string(), "eune" => "eun1".to_string(), "na" => "na1".to_string(), "br" => "br1".to_string(), "lan" => "la1".to_string(),
        "las" => "la2".to_string(), "oce" => "oc1".to_string(), "tr" => "tr1".to_string(), "jp" => "jp1".to_string(), x => x.to_string(),
    }).unwrap_or(plat);
    Ok(json!({ "name": v["gameName"], "tag": v["tagLine"], "icon": v["profileIconId"], "level": v["summonerLevel"], "region": region }))
}
/// Reglages des overlays (fenetre principale -> overlay).
#[tauri::command]
fn overlay_prefs() -> Value {
    let c = load_config();
    json!({ "features": c.get("features").cloned().unwrap_or(json!({})), "scale": scale_of(&c), "opacity": c.get("opacity").map(num).filter(|x| *x != 0.0).unwrap_or(1.0), "view": c.get("view").cloned().unwrap_or(json!("cards")) })
}
#[tauri::command]
fn set_feature(app: AppHandle, key: String, on: bool) -> Value {
    let mut c = load_config();
    let mut f = c.get("features").cloned().unwrap_or(json!({}));
    f[key.as_str()] = json!(on);
    c.insert("features".into(), f.clone());
    let mut m = Map::new();
    m.insert("features".into(), f);
    merge_config(m);
    let _ = c;
    let p = overlay_prefs();
    if key == "protect" {
        if let Some(w) = main_win(&app) {
            let _ = w.set_content_protected(on);
        }
    }
    let _ = app.emit("prefs", p.clone());
    p
}
/// Reglage qui n'est pas un simple oui / non (pool de champions, liste de bans, position du Saut eclair).
#[tauri::command]
fn set_feature_value(app: AppHandle, key: String, value: Value) -> Value {
    if key == "lanes_key" {
        if let Some(k) = value.as_u64().filter(|k| *k > 0 && *k < 256) {
            keys::LANES_KEY.store(k as u32, std::sync::atomic::Ordering::Relaxed);
        }
    }
    let c = load_config();
    let mut f = c.get("features").cloned().unwrap_or(json!({}));
    f[key.as_str()] = value;
    let mut m = Map::new();
    m.insert("features".into(), f);
    merge_config(m);
    let p = overlay_prefs();
    let _ = app.emit("prefs", p.clone());
    p
}
/// « Regarder » : lance le mode spectateur du client League sur la partie d'un joueur.
#[tauri::command]
async fn spectate(st: S<'_>, puuid: String, name: String) -> Result<bool, ()> {
    let body = json!({ "allowObserveMode": "ALL", "dropInSpectateGameId": name, "gameQueueType": "", "puuid": puuid });
    let (code, _) = st.lcu.send("POST", "/lol-spectator/v1/spectate/launch", Some(body)).await;
    Ok((200..300).contains(&code))
}
/// Collections : skins (possedes ou non) par champion, et skins de balise, lus dans le client League.
#[tauri::command]
async fn collection(st: S<'_>) -> Result<Value, ()> {
    let (code, me) = st.lcu.send("GET", "/lol-summoner/v1/current-summoner", None).await;
    if code != 200 {
        log(&format!("Collections : client League injoignable (code {code})"));
        return Ok(Value::Null);
    }
    let sid = me["summonerId"].as_i64().unwrap_or(0);
    let (_, champs) = st.lcu.send("GET", &format!("/lol-champions/v1/inventories/{sid}/champions"), None).await;
    let (_, wards) = st.lcu.send("GET", &format!("/lol-collections/v1/inventories/{sid}/ward-skins"), None).await;
    let champs: Vec<Value> = champs
        .as_array()
        .map(|a| a.as_slice())
        .unwrap_or(&[])
        .iter()
        .filter(|c| c["id"].as_i64().unwrap_or(-1) > 0)
        .map(|c| {
            let skins: Vec<Value> = c["skins"]
                .as_array()
                .map(|a| a.as_slice())
                .unwrap_or(&[])
                .iter()
                .filter(|k| !k["isBase"].as_bool().unwrap_or(false))
                .map(|k| json!({ "id": k["id"], "name": k["name"], "owned": k["ownership"]["owned"].as_bool().unwrap_or(false), "rarity": k["rarity"] }))
                .collect();
            json!({ "id": c["id"], "name": c["name"], "alias": c["alias"], "owned": c["ownership"]["owned"].as_bool().unwrap_or(false), "skins": skins })
        })
        .collect();
    let wards: Vec<Value> = wards
        .as_array()
        .map(|a| a.as_slice())
        .unwrap_or(&[])
        .iter()
        .map(|w| json!({ "id": w["id"], "name": w["name"], "owned": w["ownership"]["owned"].as_bool().unwrap_or(false) }))
        .collect();
    Ok(json!({ "champs": champs, "wards": wards }))
}
#[tauri::command]
fn rec_info(st: S) -> Value {
    json!({ "ffmpeg": record::find_ffmpeg().map(|p| p.display().to_string()), "dir": record::dir().display().to_string(), "active": st.rec.active() })
}
/// Supprime une video et ses moments forts (nom de fichier seul, dans Videos\ATM).
#[tauri::command]
fn rec_delete(name: String) -> bool {
    if name.contains('/') || name.contains('\\') || name.contains("..") || !name.ends_with(".mp4") {
        return false;
    }
    let f = record::dir().join(&name);
    let ok = std::fs::remove_file(&f).is_ok();
    let _ = std::fs::remove_file(f.with_extension("json"));
    ok
}
#[tauri::command]
fn rec_open_dir() {
    let _ = std::process::Command::new("explorer").arg(record::dir()).spawn();
}
/// Demarrage avec Windows (cle « Run » de l'utilisateur), dans la zone de notification.
#[tauri::command]
fn autostart(set: Option<bool>) -> bool {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        let key = r"HKCU\Software\Microsoft\Windows\CurrentVersion\Run";
        if let Some(on) = set {
            let mut c = std::process::Command::new("reg");
            if on {
                let exe = std::env::current_exe().map(|p| p.display().to_string()).unwrap_or_default();
                let val = format!("\"{exe}\" --tray");
                c.args(["add", key, "/v", "ATM App", "/t", "REG_SZ", "/d", val.as_str(), "/f"]);
            } else {
                c.args(["delete", key, "/v", "ATM App", "/f"]);
            }
            let _ = c.creation_flags(0x0800_0000).status();
        }
        std::process::Command::new("reg").args(["query", key, "/v", "ATM App"]).creation_flags(0x0800_0000).status().map(|s| s.success()).unwrap_or(false)
    }
    #[cfg(not(windows))]
    {
        let _ = set;
        false
    }
}
#[tauri::command]
fn overlay_cmd(app: AppHandle, st: S, what: String) {
    match what.as_str() {
        "toggle" => toggle_visible(&app, &st),
        "move" => toggle_move(&app, &st),
        "reset" => reset_pos(app.clone()),
        _ => {}
    }
}
/// Debut de partie : la fenetre ATMapp montre « Partie en direct » (les 10 joueurs), sur son ecran,
/// sans prendre le focus du jeu. Reglage « live_open » (active par defaut).
fn open_live(app: &AppHandle) {
    if !feat_on("live_open") {
        return;
    }
    let show = |w: &WebviewWindow| {
        let _ = w.set_focusable(false); // s'affiche sans voler le clavier au jeu
        let _ = w.unminimize();
        to_second_screen(app, w);
        let _ = w.show();
        let w2 = w.clone();
        tauri::async_runtime::spawn(async move {
            tokio::time::sleep(Duration::from_millis(1500)).await;
            let _ = w2.set_focusable(true);
        });
    };
    if let Some(w) = app.get_webview_window("client") {
        let _ = w.emit("game-start", ());
        show(&w);
    } else {
        make_client_at(app, false, "#/live/local");
        if let Some(w) = app.get_webview_window("client") {
            show(&w);
        }
    }
    log("Debut de partie : fenetre « Partie en direct » ouverte.");
}
/// Met la fenetre ATM sur le deuxieme ecran (celui ou le jeu n'est pas), agrandie. Rien a faire avec un seul ecran
/// ou si elle y est deja.
fn to_second_screen(app: &AppHandle, w: &WebviewWindow) {
    let (Ok(all), Ok(Some(main))) = (app.available_monitors(), app.primary_monitor()) else { return };
    let Some(m) = all.iter().find(|m| m.position() != main.position()) else { return };
    if let Ok(Some(cur)) = w.current_monitor() {
        if cur.position() == m.position() {
            let _ = w.maximize();
            return;
        }
    }
    let _ = w.unmaximize();
    let _ = w.set_position(tauri::PhysicalPosition::new(m.position().x + 40, m.position().y + 40));
    let _ = w.maximize();
    log(&format!("Debut de partie : fenetre ATM deplacee sur l'ecran « {} ».", m.name().cloned().unwrap_or_default()));
}
fn open_client(app: &AppHandle) {
    if let Some(w) = app.get_webview_window("client") {
        let _ = w.unminimize();
        let _ = w.show();
        let _ = w.set_focus();
    } else {
        make_client(app, true);
    }
}
/// Fenetre principale (servie par le serveur integre). Fermer = cacher ; en partie, une fenetre cachee est
/// detruite pour liberer la memoire de WebView2 (elle revient au prochain « Ouvrir ATM »).
fn make_client(app: &AppHandle, visible: bool) {
    make_client_at(app, visible, "#/");
}
fn make_client_at(app: &AppHandle, visible: bool, page: &str) {
    let url = tauri::Url::parse(&format!("http://127.0.0.1:7777/{page}")).unwrap();
    match WebviewWindowBuilder::new(app, "client", WebviewUrl::External(url))
        .title("ATMapp")
        .inner_size(1380.0, 860.0)
        .min_inner_size(1020.0, 640.0)
        .center()
        .visible(visible)
        .build()
    {
        Ok(w) => {
            // la fenetre ATM s'ouvre sur le deuxieme ecran (celui ou le jeu n'est pas) ; avec un seul ecran, au centre de celui-ci
            if let (Ok(all), Ok(Some(main))) = (app.available_monitors(), app.primary_monitor()) {
                if let Some(m) = all.iter().find(|m| m.position() != main.position()) {
                    let s = m.scale_factor();
                    let (ww, wh) = ((1380.0 * s) as i32, (860.0 * s) as i32);
                    let (mw, mh) = (m.size().width as i32, m.size().height as i32);
                    let x = m.position().x + ((mw - ww) / 2).max(0);
                    let y = m.position().y + ((mh - wh) / 2).max(0);
                    let _ = w.set_position(tauri::PhysicalPosition::new(x, y));
                    log(&format!("Fenetre ATM placee sur l'ecran « {} ».", m.name().cloned().unwrap_or_default()));
                }
            }
            // ouverte en plein ecran (agrandie) sur cet ecran ; le bouton du milieu en haut a droite la reduit
            let _ = w.maximize();
            let w2 = w.clone();
            let app2 = app.clone();
            w.on_window_event(move |e| {
                if let tauri::WindowEvent::CloseRequested { api, .. } = e {
                    api.prevent_close();
                    // par defaut, fermer la fenetre ferme tout ATM (overlays compris) ;
                    // option « continuer en arriere-plan » : la fenetre se range pres de l'horloge
                    let bg = load_config().get("features").and_then(|f| f.get("background")).and_then(|v| v.as_bool()).unwrap_or(false);
                    if bg {
                        let _ = w2.hide();
                    } else {
                        let st = app2.state::<Arc<St>>();
                        quit(&app2, &st);
                    }
                }
            });
            log("Fenetre principale ouverte.");
        }
        Err(e) => log(&format!("Fenetre principale impossible : {e}")),
    }
}

#[tauri::command]
fn can_scroll(st: S, v: bool) {
    st.ov.lock().unwrap().can_scroll = v;
}
#[tauri::command]
fn capture(app: AppHandle, st: S, on: bool) {
    let mut ov = st.ov.lock().unwrap();
    ov.cap_held = on;
    apply_ignore(&app, &ov);
}
// Deplacement a la souris (le glisser natif ne marche pas sur une fenetre transparente)
#[tauri::command]
fn drag_start(app: AppHandle, st: S) {
    if let Some(w) = main_win(&app) {
        st.ov.lock().unwrap().drag_origin = win_pos(&w);
    }
}
#[tauri::command]
fn drag_move(app: AppHandle, st: S, dx: f64, dy: f64) {
    let o = st.ov.lock().unwrap().drag_origin;
    if let Some(w) = main_win(&app) {
        let _ = w.set_position(LogicalPosition::new((o.0 + dx).round(), (o.1 + dy).round()));
    }
}
#[tauri::command]
fn drag_end(app: AppHandle) {
    save_pos(&app);
}
#[tauri::command]
fn lock(app: AppHandle, st: S) {
    set_click_through(&app, &st, true);
}
#[tauri::command]
fn toggle_move_cmd(app: AppHandle, st: S) {
    toggle_move(&app, &st);
}
#[tauri::command]
fn hide(app: AppHandle, st: S) {
    show(&app, &st, false);
}
#[tauri::command]
fn quit_cmd(app: AppHandle, st: S) {
    quit(&app, &st);
}
#[tauri::command]
fn reset_pos(app: AppHandle) {
    if hud_on() {
        // facon DPM : les widgets reviennent a leur place par defaut
        let _ = app.emit("hud-reset", true);
        return;
    }
    if let Some(w) = main_win(&app) {
        let (x, y) = win_pos(&w);
        let a = nearest(&app, x, y);
        let _ = w.set_position(LogicalPosition::new(a.x + 20.0, a.y + 20.0));
        save_pos(&app);
    }
}
/// Nombre d'ecrans branches (le bouton "ecran suivant" n'est affiche qu'a partir de 2)
#[tauri::command]
fn display_count(app: AppHandle) -> usize {
    areas(&app).len()
}
#[tauri::command]
fn next_display(app: AppHandle) {
    if let Some(w) = main_win(&app) {
        let (x, y) = win_pos(&w);
        let all = areas(&app);
        if all.is_empty() {
            return;
        }
        let cur = nearest(&app, x, y);
        let i = all.iter().position(|a| a.x == cur.x && a.y == cur.y).unwrap_or(0);
        let nx = all[(i + 1) % all.len()];
        if hud_on() {
            let m = monitor_full(&app, nx.x + 1.0, nx.y + 1.0);
            let _ = w.set_size(LogicalSize::new(m.w, m.h));
            let _ = w.set_position(LogicalPosition::new(m.x, m.y));
        } else {
            let _ = w.set_position(LogicalPosition::new(nx.x + 20.0, nx.y + 20.0));
        }
        save_pos(&app);
    }
}

// ---------- historique des parties (donnees/history.json) ----------
fn read_hist() -> Vec<Value> {
    match read_json(&path("history.json")) {
        Value::Array(a) => a,
        _ => vec![],
    }
}
fn write_hist(h: &[Value]) -> bool {
    std::fs::write(path("history.json"), Value::Array(h.to_vec()).to_string()).is_ok()
}
#[tauri::command]
fn history() -> Value {
    let h = read_hist();
    Value::Array(h.into_iter().rev().take(40).collect())
}
#[tauri::command]
fn save_game(app: AppHandle, st: S, s: Value) {
    let champ = vs(&s, "champ").to_string();
    if champ.is_empty() || !(vf(&s, "dur") > 120.0) {
        return;
    }
    let t = now_ms();
    let mut entry = Map::new();
    entry.insert("t".into(), json!(t));
    if let Some(o) = s.as_object() {
        for (k, v) in o {
            entry.insert(k.clone(), v.clone());
        }
    }
    let mut h = read_hist();
    h.push(Value::Object(entry));
    let start = h.len().saturating_sub(300);
    if !write_hist(&h[start..]) {
        return;
    }
    // une minute plus tard, on va chercher le vrai resultat (victoire, degats, place en Arena) aupres de Riot
    let riot = st.riot.clone();
    tauri::async_runtime::spawn(async move {
        tokio::time::sleep(Duration::from_secs(60)).await;
        let me = riot.my_puuid();
        if me.is_empty() {
            return;
        }
        let Some(r) = riot.latest_match(&me).await else { return };
        let c = vs(&r, "c");
        if c != letters(&champ) && c != champ {
            return;
        }
        let mut h2 = read_hist();
        if let Some(e) = h2.iter_mut().find(|x| vi(x, "t") == t) {
            e["res"] = r;
            write_hist(&h2);
            let _ = app.emit("history-updated", ());
        }
    });
}

// ---------- partie en cours (API locale de League, port 2999) ----------
fn champ_key(p: &Value) -> String {
    let raw = vs(p, "rawChampionName");
    let last = raw.rsplit('_').next().unwrap_or("");
    if !last.is_empty() {
        last.to_string()
    } else {
        letters(vs(p, "championName"))
    }
}
fn send_builds(app: &AppHandle, st: &St, g: &Value) {
    let players = arr(&g["allPlayers"]);
    let names: Vec<String> = players.iter().map(champ_key).collect();
    let gm = vs(&g["gameData"], "gameMode");
    let id = format!("{}|{}|{}", names.join(","), gm, st.collector.matches());
    {
        let mut k = st.builds_key.lock().unwrap();
        if *k == id {
            return;
        }
        *k = id;
    }
    if collector::REMOTE.load(Ordering::Relaxed) && st.collector.matches() == 0 {
        // statistiques du serveur pas encore recues : l'overlay montre « serveur injoignable » (renvoye des leur arrivee)
        let _ = app.emit("builds", json!({ "down": collector::DOWN.load(Ordering::Relaxed) }));
        return;
    }
    let mut out = st.collector.digest(&names, &names);
    let mode = match gm {
        "CHERRY" => Some("arena"),
        "KIWI" => Some("mayhem"),
        _ => None,
    };
    if let Some(mode) = mode {
        let ap = &g["activePlayer"];
        let me = or(vs(ap, "riotIdGameName"), vs(ap, "summonerName"));
        let mine = players.iter().find(|p| or(vs(p, "riotIdGameName"), vs(p, "summonerName")) == me);
        out["arena"] = match mine {
            Some(p) => st.collector.arena_digest(mode, &champ_key(p)),
            None => Value::Null,
        };
    }
    let _ = app.emit("builds", out);
}

fn feat_on(k: &str) -> bool {
    load_config().get("features").and_then(|f| f.get(k)).map(|v| v != &json!(false)).unwrap_or(true)
}

// ---------- icone de notification ----------
fn tray_icon() -> tauri::image::Image<'static> {
    // logo ATM (version simplifiee lisible en petit) : anneau bleu
    tauri::image::Image::from_bytes(include_bytes!("../icons/tray.png")).expect("icone")
}
/// Icone de Collector : meme logo, anneau vert, pour la distinguer d'ATMapp
fn collector_icon() -> tauri::image::Image<'static> {
    tauri::image::Image::from_bytes(include_bytes!("../icons/tray-collector.png")).expect("icone")
}

// Une seule instance : la nouvelle remplace l'ancienne (l'ancienne se ferme proprement en voyant le fichier).
fn take_over(pid_file: &str) {
    let me = std::process::id();
    let _ = std::fs::write(path(pid_file), me.to_string());
    use sysinfo::{ProcessRefreshKind, ProcessesToUpdate, System};
    let exe = std::env::current_exe()
        .ok()
        .and_then(|p| p.file_name().map(|n| n.to_string_lossy().to_string()))
        .unwrap_or_default();
    let start = Instant::now();
    loop {
        let mut sys = System::new();
        sys.refresh_processes_specifics(ProcessesToUpdate::All, true, ProcessRefreshKind::nothing());
        let others: Vec<_> = sys
            .processes()
            .values()
            .filter(|p| p.pid().as_u32() != me && p.name().to_string_lossy().eq_ignore_ascii_case(&exe))
            .collect();
        if others.is_empty() {
            return;
        }
        if start.elapsed() > Duration::from_secs(4) {
            for p in others {
                p.kill();
            }
            return;
        }
        std::thread::sleep(Duration::from_millis(200));
    }
}

/// Collector : programme a part (Collector.exe --collector), sans fenetre, qui ne fait que collecter des parties
/// dans donnees/stats.json. Icone pres de l'horloge : nombre de parties, ouvrir le journal, quitter.
fn collector_main() {
    let _ = LOG_NAME.set("collector.log");
    log(&format!("--- Collector demarre --- donnees : {}", dir().display()));
    take_over("collector.pid");
    tauri::Builder::default()
        .setup(|app| {
            let handle = app.handle().clone();
            let platform = load_config().get("region").and_then(|v| v.as_str()).unwrap_or("euw1").to_lowercase();
            let riot = riot::Riot::new(handle.clone(), &platform, None); // Collector : sur le serveur, avec la cle
            let collector = collector::Collector::new(riot.clone(), handle.clone());
            let _ = riot.collector.set(collector.clone());
            collector.start();
            log(if riot.has_key() { "Collector : cle Riot trouvee, collecte lancee." } else { "Collector : pas de cle Riot (lance cle-riot.bat)." });

            let m_state = MenuItem::with_id(app, "state", "Collector : demarrage...", false, None::<&str>)?;
            let m_log = MenuItem::with_id(app, "log", "Ouvrir le journal de la collecte", true, None::<&str>)?;
            let m_sep = PredefinedMenuItem::separator(app)?;
            let m_quit = MenuItem::with_id(app, "quit", "Quitter Collector", true, None::<&str>)?;
            let menu = Menu::with_items(app, &[&m_state, &m_log, &m_sep, &m_quit])?;
            let c2 = collector.clone();
            let tray = TrayIconBuilder::new()
                .icon(collector_icon())
                .tooltip("Collector - collecte de parties pour ATMapp")
                .menu(&menu)
                .on_menu_event(move |app, e| match e.id().as_ref() {
                    "log" => {
                        let _ = std::process::Command::new("notepad").arg(path("collector.log")).spawn();
                    }
                    "quit" => {
                        c2.stop();
                        log("Collector : ferme.");
                        app.exit(0);
                    }
                    _ => {}
                })
                .build(app)?;
            // nombre de parties dans le menu et l'infobulle, toutes les 5 s
            let c3 = collector.clone();
            tauri::async_runtime::spawn(async move {
                loop {
                    let s = c3.status();
                    let n = s["matches"].as_i64().unwrap_or(0);
                    let txt = format!("Collector : {} parties{}", n, if s["active"].as_bool().unwrap_or(false) { "" } else { " (en pause)" });
                    let _ = m_state.set_text(&txt);
                    let _ = tray.set_tooltip(Some(&txt));
                    tokio::time::sleep(Duration::from_secs(5)).await;
                }
            });
            // un nouveau Collector remplace l'ancien
            let h2 = handle.clone();
            let c4 = collector.clone();
            tauri::async_runtime::spawn(async move {
                let me = std::process::id().to_string();
                loop {
                    tokio::time::sleep(Duration::from_secs(1)).await;
                    if let Ok(p) = std::fs::read_to_string(path("collector.pid")) {
                        if p.trim() != me && !p.trim().is_empty() {
                            c4.stop();
                            log("Collector : nouvelle instance detectee, fermeture de celle-ci.");
                            h2.exit(0);
                        }
                    }
                }
            });
            Ok(())
        })
        .build(tauri::generate_context!())
        .expect("Collector")
        .run(|_, e| {
            if let tauri::RunEvent::ExitRequested { api, code, .. } = e {
                if code.is_none() {
                    api.prevent_exit(); // aucune fenetre : on reste dans la zone de notification
                }
            }
        });
}

/// Serveur ATMapp qui detient la cle Riot : https://atmapp.lol, ou la variable ATM_SERVER (tests : http://lvh.me:7820)
fn server_base() -> String {
    std::env::var("ATM_SERVER").ok().map(|s| s.trim().trim_end_matches('/').to_string()).filter(|s| !s.is_empty()).unwrap_or_else(|| "https://atmapp.lol".into())
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.iter().any(|a| a == "--collector") {
        return collector_main();
    }
    let demo: &'static str = if args.iter().any(|a| a == "--demo-arena") {
        "arena"
    } else if args.iter().any(|a| a == "--demo") {
        "normal"
    } else {
        ""
    };
    log(&format!(
        "--- demarrage ({}) --- donnees : {}",
        if demo.is_empty() { "jeu" } else { "demo" },
        dir().display()
    ));
    take_over("instance.pid");

    tauri::Builder::default()
        .invoke_handler(tauri::generate_handler![
            is_demo,
            js_log,
            demo_mode,
            ddragon,
            augments,
            collect_status,
            ladder,
            draft,
            owned,
            import_build,
            ready,
            set_prefs,
            can_scroll,
            capture,
            drag_start,
            drag_move,
            drag_end,
            lock,
            toggle_move_cmd,
            hide,
            quit_cmd,
            reset_pos,
            next_display,
            display_count,
            history,
            save_game,
            me,
            overlay_prefs,
            set_feature,
            set_feature_value,
            spectate,
            rec_info,
            rec_delete,
            rec_open_dir,
            autostart,
            collection,
            overlay_cmd,
            retry_server,
            client_lang
        ])
        .setup(move |app| {
            let handle = app.handle().clone();
            let platform = load_config().get("region").and_then(|v| v.as_str()).unwrap_or("euw1").to_lowercase();
            let riot = riot::Riot::new(handle.clone(), &platform, Some(server_base())); // aucune cle : tout passe par le serveur ATMapp
            // ATMapp ne collecte pas : il lit les statistiques ecrites par Collector
            collector::READONLY.store(true, std::sync::atomic::Ordering::Relaxed);
            let collector = collector::Collector::new(riot.clone(), handle.clone());
            let _ = riot.collector.set(collector.clone());
            let st = Arc::new(St {
                demo,
                ov: Mutex::new(Ov {
                    click_through: true,
                    visible: false,
                    cap_held: false,
                    wheel_want: false,
                    can_scroll: false,
                    ctrl_held: false,
                    drag_origin: (0.0, 0.0),
                    last_fire: HashMap::new(),
                    cursor_in: false,
                    last_cursor: (-1, -1),
                }),
                game_live: AtomicBool::new(false),
                builds_key: Mutex::new(String::new()),
                lobby_key: Mutex::new(String::new()),
                riot: riot.clone(),
                collector: collector.clone(),
                lcu: lcu::Lcu::new(),
                rec: Arc::new(record::Recorder::new()),
                last_game: Mutex::new(None),
            });
            app.manage(st.clone());

            // fenetre : sans bordure, transparente, toujours devant, jamais active (League garde le focus)
            let c = load_config();
            let (px, py) = start_position(&handle);
            let view = if c.get("view").and_then(|v| v.as_str()) == Some("table") {
                "table"
            } else {
                "cards"
            };
            let (cp, sz) = geometry(&handle, view, scale_of(&c), px, py);
            let w = WebviewWindowBuilder::new(app, "main", WebviewUrl::App("index.html".into()))
                .title("ATM App")
                .inner_size(sz.0, sz.1)
                .position(cp.0, cp.1)
                .decorations(false)
                .transparent(true)
                .resizable(false)
                .shadow(false)
                .always_on_top(true)
                .skip_taskbar(true)
                .focusable(false)
                .focused(false)
                .visible(true)
                .content_protected(feat_on("protect"))
                .build()?;
            win::init(&w);
            win::set_ignore(&w, true); // la fenetre vide laisse passer la souris des sa creation
            win::set_shown(&w, false); // affichee quand l'interface est prete (commande "ready")

            // serveur ATM integre (profils, tierlist, classements...) et fenetre principale facon DPM
            {
                let h = handle.clone();
                let demo_site = !demo.is_empty();
                tauri::async_runtime::spawn(async move {
                    let srv = tauri::async_runtime::spawn(atm_site::serve(atm_site::Opts { port: 7777, demo: demo_site, open_browser: false, quiet: true, upstream: if demo_site { None } else { Some(server_base()) }, dir: if demo_site { None } else { Some(dir().clone()) } }));
                    // attend que le serveur reponde (ou qu'un autre ATM l'ait deja lance)
                    for _ in 0..50 {
                        if tokio::net::TcpStream::connect(("127.0.0.1", 7777)).await.is_ok() {
                            break;
                        }
                        tokio::time::sleep(Duration::from_millis(100)).await;
                    }
                    let hidden = load_config().get("start_hidden").and_then(|v| v.as_bool()).unwrap_or(false)
                        || load_config().get("features").and_then(|f| f.get("start_hidden_ui")).and_then(|v| v.as_bool()).unwrap_or(false)
                        || std::env::args().any(|a| a == "--tray");
                    let h2 = h.clone();
                    let _ = h.run_on_main_thread(move || make_client(&h2, !hidden));
                    let _ = srv.await;
                });
            }

            // icone dans la zone de notification : deplacer / fermer sans clavier
            let m_open = MenuItem::with_id(app, "open", "Ouvrir ATMapp", true, None::<&str>)?;
            let m_toggle = MenuItem::with_id(app, "toggle", "Afficher / masquer l'overlay", true, None::<&str>)?;
            let m_move = MenuItem::with_id(app, "move", "Déplacer l'overlay (puis « Verrouiller »)", true, None::<&str>)?;
            let m_sep = PredefinedMenuItem::separator(app)?;
            let m_quit = MenuItem::with_id(app, "quit", "Quitter ATMapp", true, None::<&str>)?;
            let menu = Menu::with_items(app, &[&m_open, &m_toggle, &m_move, &m_sep, &m_quit])?;
            let st_m = st.clone();
            let st_c = st.clone();
            let tray = TrayIconBuilder::new()
                .icon(tray_icon())
                .tooltip("ATMapp")
                .menu(&menu)
                .show_menu_on_left_click(false)
                .on_menu_event(move |app, e| match e.id().as_ref() {
                    "open" => open_client(app),
                    "toggle" => toggle_visible(app, &st_m),
                    "move" => toggle_move(app, &st_m),
                    "quit" => quit(app, &st_m),
                    _ => {}
                })
                .on_tray_icon_event(move |t, e| {
                    if let TrayIconEvent::Click {
                        button: MouseButton::Left,
                        button_state: MouseButtonState::Up,
                        ..
                    } = e
                    {
                        let _ = &st_c;
                        open_client(t.app_handle());
                    }
                })
                .build(app);
            match tray {
                Ok(t) => {
                    log("Icone de notification creee.");
                    std::mem::forget(t);
                }
                Err(e) => log(&format!("Icone de notification impossible : {e}")),
            }

            // lecteur de touches (Ctrl+X, Ctrl+P, Ctrl+Maj+Q, F6/F7, F9, F10, PgUp/PgDn ou Ctrl+haut/bas)
            {
                let app2 = handle.clone();
                let st2 = st.clone();
                if let Some(k) = load_config().get("features").and_then(|f| f.get("lanes_key")).and_then(|v| v.as_u64()).filter(|k| *k > 0 && *k < 256) {
                    keys::LANES_KEY.store(k as u32, std::sync::atomic::Ordering::Relaxed);
                }
                // reglages enregistres depuis la fenetre ATM (bouton « Enregistrer ») : l'overlay les recoit tout de suite
                {
                    let app3 = handle.clone();
                    std::thread::spawn(move || {
                        let mut last = load_config().get("features").cloned();
                        loop {
                            std::thread::sleep(Duration::from_millis(700));
                            let f = load_config().get("features").cloned();
                            if f.is_some() && f != last {
                                if let Some(k) = f.as_ref().and_then(|f| f.get("lanes_key")).and_then(|v| v.as_u64()).filter(|k| *k > 0 && *k < 256) {
                                    keys::LANES_KEY.store(k as u32, std::sync::atomic::Ordering::Relaxed);
                                }
                                let _ = app3.emit("prefs", overlay_prefs());
                                last = f;
                            }
                        }
                    });
                }
                keys::start(move |l| match l {
                    "X" => fire(&app2, &st2, "Masquer/afficher", toggle_visible),
                    "P" => fire(&app2, &st2, "Deplacer", toggle_move),
                    "Q" => fire(&app2, &st2, "Quitter", quit),
                    "F6" => {
                        let _ = app2.emit("hotspell", 1);
                    }
                    "F7" => {
                        let _ = app2.emit("hotspell", 2);
                    }
                    "F9" => {
                        let _ = app2.emit("hotspell", 9);
                    }
                    "F10" => {
                        let _ = app2.emit("hotspell", 10);
                    }
                    "TD" => {
                        let _ = app2.emit("tab", true);
                    }
                    "TU" => {
                        let _ = app2.emit("tab", false);
                    }
                    "AI" => {
                        let _ = app2.emit("hotkey", "item");
                    }
                    "CD" => st2.ov.lock().unwrap().ctrl_held = true,
                    "CU" => st2.ov.lock().unwrap().ctrl_held = false,
                    "SU" => {
                        let _ = app2.emit("scroll", -1);
                    }
                    "SD" => {
                        let _ = app2.emit("scroll", 1);
                    }
                    _ => {}
                });
                log("Lecteur de touches : actif (Ctrl+X, Ctrl+P, Ctrl+Maj+Q, F6/F7, F9, F10, PgUp/PgDn ou Ctrl+haut/bas).");
            }

            // souris : molette (Ctrl ou bande de droite) + survol transmis a l'interface pendant que la souris traverse
            {
                let app2 = handle.clone();
                let st2 = st.clone();
                std::thread::spawn(move || {
                    let mut n = 0u32;
                    loop {
                        std::thread::sleep(Duration::from_millis(60));
                        n += 1;
                        let Some(w) = main_win(&app2) else { continue };
                        let (ct, vis, can, ctrl, cap) = {
                            let o = st2.ov.lock().unwrap();
                            (o.click_through, o.visible, o.can_scroll, o.ctrl_held, o.cap_held)
                        };
                        if n % 50 == 0 && vis {
                            win::top(&w); // toutes les 3 s
                        }
                        if !ct || !vis {
                            let mut o = st2.ov.lock().unwrap();
                            if o.cursor_in {
                                o.cursor_in = false;
                                let _ = app2.emit("cursor", Value::Null);
                            }
                            continue;
                        }
                        let (Ok(cur), Ok(pos), Ok(size)) = (app2.cursor_position(), w.outer_position(), w.outer_size()) else {
                            continue;
                        };
                        let s = w.scale_factor().unwrap_or(1.0);
                        let inside = cur.x >= pos.x as f64
                            && cur.x < pos.x as f64 + size.width as f64
                            && cur.y >= pos.y as f64
                            && cur.y < pos.y as f64 + size.height as f64;
                        let want = can && inside && (ctrl || cur.x >= pos.x as f64 + size.width as f64 - 28.0 * s);
                        let mut o = st2.ov.lock().unwrap();
                        if want != o.wheel_want {
                            o.wheel_want = want;
                            apply_ignore(&app2, &o);
                        }
                        if inside && !cap && !want {
                            let rel = ((cur.x - pos.x as f64) as i64, (cur.y - pos.y as f64) as i64);
                            if !o.cursor_in || rel != o.last_cursor {
                                o.cursor_in = true;
                                o.last_cursor = rel;
                                let _ = app2.emit("cursor", json!({ "x": rel.0, "y": rel.1 }));
                            }
                        } else if !inside && o.cursor_in {
                            o.cursor_in = false;
                            let _ = app2.emit("cursor", Value::Null);
                        }
                    }
                });
            }

            // l'ancienne instance se ferme si une nouvelle a pris la main
            let app2 = handle.clone();
            let st2 = st.clone();
            tauri::async_runtime::spawn(async move {
                let me = std::process::id().to_string();
                loop {
                    tokio::time::sleep(Duration::from_secs(1)).await;
                    if let Ok(p) = std::fs::read_to_string(path("instance.pid")) {
                        if p.trim() != me && !p.trim().is_empty() {
                            log("Nouvelle instance detectee : fermeture de celle-ci.");
                            quit(&app2, &st2);
                        }
                    }
                }
            });

            if demo.is_empty() {
                collector.start();
                log(&format!("Donnees Riot via le serveur {}", server_base()));

                // partie en cours
                let app2 = handle.clone();
                let st2 = st.clone();
                tauri::async_runtime::spawn(async move {
                    let local = reqwest::Client::builder()
                        .danger_accept_invalid_certs(true) // certificat local de League (auto-signe)
                        .no_proxy()
                        .timeout(Duration::from_millis(1500))
                        .build()
                        .expect("client local");
                    let mut iv = tokio::time::interval(Duration::from_millis(POLL_MS));
                    iv.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
                    let mut since_reset = Instant::now();
                    let mut misses = 0u32; // reponses vides de suite (pas de partie)
                    loop {
                        iv.tick().await;
                        // hors partie : une interrogation toutes les 2 s suffit (au lieu de 4 par 2 s)
                        if misses > 12 && misses % 4 != 0 {
                            misses += 1;
                            continue;
                        }
                        if since_reset.elapsed() > Duration::from_secs(600) {
                            st2.builds_key.lock().unwrap().clear();
                            since_reset = Instant::now();
                        }
                        let g = match local.get("https://127.0.0.1:2999/liveclientdata/allgamedata").send().await {
                            Ok(r) => r.json::<Value>().await.ok(),
                            Err(_) => None,
                        };
                        let g = g.filter(|v| v.is_object());
                        misses = if g.is_some() { 0 } else { misses.saturating_add(1) };
                        let was_live = st2.game_live.swap(g.is_some(), Ordering::SeqCst);
                        if !was_live && g.is_some() && st2.demo.is_empty() {
                            let gm = g.as_ref().and_then(|v| v["gameData"]["gameMode"].as_str()).unwrap_or("").to_string();
                            let t = g.as_ref().and_then(|v| v["gameData"]["gameTime"].as_f64()).unwrap_or(0.0);
                            // seulement au vrai debut (pas en relancant ATMapp en pleine partie) et pas en tutoriel
                            if gm != "TUTORIAL" && t < 120.0 {
                                let h = app2.clone();
                                let _ = app2.run_on_main_thread(move || open_live(&h));
                            }
                        }
                        // enregistrement (option, desactive par defaut) : debut et fin de partie
                        let want_rec = load_config().get("features").and_then(|f| f.get("record")).and_then(|v| v.as_bool()).unwrap_or(false);
                        match &g {
                            Some(gv) => {
                                if want_rec && !st2.rec.active() && misses == 0 {
                                    let gm = gv["gameData"]["gameMode"].as_str().unwrap_or("");
                                    if gm != "TUTORIAL" && gm != "PRACTICETOOL" {
                                        let rec = st2.rec.clone();
                                        let t = gv["gameData"]["gameTime"].as_f64().unwrap_or(0.0);
                                        let me = gv["activePlayer"]["riotIdGameName"].as_str().unwrap_or("").to_string();
                                        let champ = gv["allPlayers"].as_array().and_then(|a| a.iter().find(|p| p["riotIdGameName"].as_str() == Some(me.as_str()) || p["summonerName"].as_str() == Some(me.as_str()))).map(|p| p["championName"].clone()).unwrap_or(Value::Null);
                                        let meta = json!({ "mode": gm, "champ": champ, "me": me, "date": chrono::Local::now().to_rfc3339() });
                                        let fps = load_config().get("rec_fps").and_then(|v| v.as_u64()).unwrap_or(30) as u32;
                                        let a3 = app2.clone();
                                        tauri::async_runtime::spawn_blocking(move || match rec.start(t, fps, meta) {
                                            Ok(f) => { let _ = a3.emit("rec", json!({ "on": true, "file": f })); }
                                            Err(e) if e.is_empty() => {}
                                            Err(e) => { log(&format!("Enregistrement impossible : {e}")); let code = if e.starts_with("FFmpeg introuvable") { "noffmpeg" } else { "capture" }; let _ = a3.emit("rec", json!({ "on": false, "error": code })); }
                                        });
                                    }
                                }
                                // fenetre principale cachee pendant la partie : on la detruit (memoire rendue a Windows)
                                if misses == 0 && st2.last_game.lock().unwrap().is_none() {
                                    if let Some(w) = app2.get_webview_window("client") {
                                        if !w.is_visible().unwrap_or(true) {
                                            let _ = w.destroy();
                                            log("Fenetre principale liberee pendant la partie.");
                                        }
                                    }
                                }
                                *st2.last_game.lock().unwrap() = Some(gv.clone());
                            }
                            None => {
                                let last = if misses >= 6 { st2.last_game.lock().unwrap().take() } else { None };
                                if st2.rec.active() && misses >= 6 {
                                    let rec = st2.rec.clone();
                                    let a3 = app2.clone();
                                    tauri::async_runtime::spawn_blocking(move || { rec.stop(last.as_ref()); let _ = a3.emit("rec", json!({ "on": false })); });
                                }
                            }
                        }
                        if let Some(g) = &g {
                            st2.riot.ensure(g);
                            send_builds(&app2, &st2, g);
                        }
                        let _ = app2.emit("game", g.unwrap_or(Value::Null));
                    }
                });

                // selection des champions : allies, rang et stats (lecture seule du client)
                let app2 = handle.clone();
                let st2 = st.clone();
                tauri::async_runtime::spawn(async move {
                    let clear = |app: &AppHandle, st: &St| {
                        let mut k = st.lobby_key.lock().unwrap();
                        if !k.is_empty() {
                            k.clear();
                            st.riot.reset_lobby();
                            let _ = app.emit("lobby-state", json!({ "active": false }));
                        }
                    };
                    loop {
                        tokio::time::sleep(Duration::from_millis(2500)).await;
                        if !feat_on("lobby") {
                            continue;
                        }
                        if st2.game_live.load(Ordering::SeqCst) {
                            clear(&app2, &st2);
                            continue;
                        }
                        let Some(s) = st2.lcu.session().await else {
                            // ecran de chargement : rang et stats des 10 joueurs avant le debut de la partie
                            if feat_on("loading") {
                                if let Some(l) = st2.lcu.loading().await {
                                    let key = format!("LOADING{}", l["players"]);
                                    let changed = {
                                        let mut k = st2.lobby_key.lock().unwrap();
                                        let c = *k != key;
                                        *k = key;
                                        c
                                    };
                                    if changed {
                                        let _ = app2.emit("lobby-state", json!({ "active": true, "phase": "LOADING", "players": l["players"], "me": -1, "enemies": [], "bans": [] }));
                                        let list: Vec<Value> = l["players"].as_array().cloned().unwrap_or_default();
                                        let riot = st2.riot.clone();
                                        tauri::async_runtime::spawn(async move { riot.lobby(list).await });
                                    }
                                    continue;
                                }
                            }
                            clear(&app2, &st2);
                            continue;
                        };
                        let key = Value::Array(
                            s.players
                                .iter()
                                .map(|p| json!([p["puuid"], p["championId"], p["pos"], p["locked"], p["s1"], p["s2"]]))
                                .collect(),
                        )
                        .to_string()
                            + &s.phase
                            + &json!(s.enemies).to_string()
                            + &json!(s.bans).to_string();
                        let (changed, fresh) = {
                            let mut k = st2.lobby_key.lock().unwrap();
                            let fresh = k.is_empty() || k.starts_with("LOADING");
                            if *k != key {
                                *k = key;
                                (true, fresh)
                            } else {
                                (false, false)
                            }
                        };
                        // option facon DPM : la fenetre ATM passe devant au debut de la selection
                        if fresh && load_config().get("features").and_then(|f| f.get("cs_focus")).and_then(|v| v.as_bool()).unwrap_or(false) {
                            let a3 = app2.clone();
                            let _ = app2.run_on_main_thread(move || {
                                open_client(&a3);
                                let _ = a3.emit_to("client", "goto", "#/champselect");
                            });
                        }
                        if changed {
                            let _ = app2.emit(
                                "lobby-state",
                                json!({ "active": true, "phase": s.phase, "players": s.players, "me": s.me, "enemies": s.enemies, "bans": s.bans }),
                            );
                        }
                        let list: Vec<Value> = s
                            .players
                            .iter()
                            .map(|p| json!({ "puuid": p["puuid"], "visible": p["visible"], "name": p["name"], "tag": p["tag"], "championId": p["championId"], "pos": p["pos"] }))
                            .collect();
                        let riot = st2.riot.clone();
                        tauri::async_runtime::spawn(async move { riot.lobby(list).await });
                    }
                });
            }
            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("erreur au lancement d'ATM App");
}
