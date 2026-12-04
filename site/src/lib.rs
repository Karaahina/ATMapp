#![recursion_limit = "512"]
// ATM - site d'analyse de joueurs League of Legends. Serveur local : http://localhost:7777
// Lancer avec --demo pour des donnees fabriquees (aucune cle Riot necessaire).
mod analyse;
mod ddragon;
mod detail;
mod fake;
mod matches;
mod players;
mod pros;
mod riot;
mod tier;

use axum::extract::{Path, Query, State};
use axum::http::{header, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::routing::get;
use axum::{Json, Router};
use futures::stream::{self, StreamExt};
use riot::{regional, RErr, Riot, PLATFORMS};
use serde::Deserialize;
use serde_json::{json, Value};
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

struct App {
    riot: Riot,
    dd: ddragon::Dd,
    store: matches::Store,
    tier: tier::Tier,
    players: players::Players,
    details: detail::Details,
    pros: pros::Pros,
    busy: PathBuf,
    fresh: Mutex<HashMap<String, Instant>>,
    profiles: Mutex<HashMap<String, (Instant, Value)>>,
}
type St = State<Arc<App>>;

fn err(e: RErr) -> Response {
    (StatusCode::from_u16(e.status()).unwrap_or(StatusCode::BAD_GATEWAY), Json(json!({ "error": e.message() }))).into_response()
}
fn bad(msg: &str) -> Response {
    (StatusCode::BAD_REQUEST, Json(json!({ "error": msg }))).into_response()
}

#[derive(Deserialize)]
struct Q {
    region: Option<String>,
    id: String,
    count: Option<usize>,
    mode: Option<String>,
    fresh: Option<u8>,
}

fn parse_id(id: &str) -> Option<(String, String)> {
    let (n, t) = id.trim().rsplit_once('#')?;
    let (n, t) = (n.trim(), t.trim());
    if n.is_empty() || t.is_empty() || n.len() > 32 || t.len() > 8 {
        return None;
    }
    Some((n.to_string(), t.to_string()))
}
fn platform(r: &Option<String>) -> String {
    let r = r.clone().unwrap_or_else(|| "euw1".into()).to_lowercase();
    if PLATFORMS.contains(&r.as_str()) { r } else { "euw1".into() }
}

async fn account(app: &App, region: &str, id: &str) -> Result<Value, Response> {
    let (n, t) = parse_id(id).ok_or_else(|| bad("Écris le Riot ID complet avec le #tag, par exemple Faker#KR1."))?;
    app.riot
        .get(
            &format!("{}.api.riotgames.com", regional(region)),
            &format!("/riot/account/v1/accounts/by-riot-id/{}/{}", urlencoding::encode(&n), urlencoding::encode(&t)),
            Some(Duration::from_secs(3600)),
        )
        .await
        .map_err(|e| match e {
            RErr::NotFound => (StatusCode::NOT_FOUND, Json(json!({ "error": format!("Aucun joueur « {n}#{t} » sur ce serveur. Vérifie l'orthographe, le #tag et la région.") }))).into_response(),
            e => err(e),
        })
}

fn rank_list(v: &Value) -> Value {
    let mut out: Vec<Value> = v
        .as_array()
        .map(|a| a.iter().filter(|e| matches!(e["queueType"].as_str(), Some("RANKED_SOLO_5x5") | Some("RANKED_FLEX_SR"))).cloned().collect())
        .unwrap_or_default();
    out.sort_by_key(|e| if e["queueType"] == "RANKED_SOLO_5x5" { 0 } else { 1 });
    json!(out
        .iter()
        .map(|e| json!({ "queue": if e["queueType"] == "RANKED_SOLO_5x5" { "Solo/Duo" } else { "Flex" }, "tier": e["tier"], "div": e["rank"], "lp": e["leaguePoints"], "w": e["wins"], "l": e["losses"] }))
        .collect::<Vec<_>>())
}

/// Profil complet : identite, rangs, maitrise, parties analysees et bilan.
async fn profile(State(app): St, Query(q): Query<Q>) -> Response {
    let region = platform(&q.region);
    let count = q.count.unwrap_or(20).clamp(5, 60);
    let ranked_only = q.mode.as_deref() != Some("all");
    let ckey = format!("{region}|{}|{count}|{ranked_only}", q.id.to_lowercase());
    // "Actualiser" : au plus une fois par minute et par profil
    let fresh = q.fresh == Some(1) && {
        let mut f = app.fresh.lock().unwrap();
        let ok = f.get(&ckey).map(|t| t.elapsed() >= Duration::from_secs(55)).unwrap_or(true);
        if ok {
            f.insert(ckey.clone(), Instant::now());
        }
        ok
    };
    if !fresh {
        let cached = app.profiles.lock().unwrap().get(&ckey).filter(|(at, _)| at.elapsed() < Duration::from_secs(120)).map(|(_, v)| v.clone());
        if let Some(mut v) = cached {
            v["views"] = json!(record_visit(&app, &v, true));
            v["refreshed"] = json!(false);
            return Json(v).into_response();
        }
    }
    let acc = match account(&app, &region, &q.id).await {
        Ok(a) => a,
        Err(r) => return r,
    };
    let puuid = acc["puuid"].as_str().unwrap_or("").to_string();
    let plat = format!("{region}.api.riotgames.com");
    let reg = format!("{}.api.riotgames.com", regional(&region));
    let short = if fresh { None } else { Some(Duration::from_secs(300)) };
    let ids_path = format!("/lol/match/v5/matches/by-puuid/{puuid}/ids?start=0&count={count}{}", if ranked_only { "&type=ranked" } else { "" });
    let (p_summ, p_league, p_mast) = (
        format!("/lol/summoner/v4/summoners/by-puuid/{puuid}"),
        format!("/lol/league/v4/entries/by-puuid/{puuid}"),
        format!("/lol/champion-mastery/v4/champion-masteries/by-puuid/{puuid}/top?count=8"),
    );
    let (summ, league, mastery, ids) = tokio::join!(
        app.riot.get(&plat, &p_summ, short),
        app.riot.get(&plat, &p_league, short),
        app.riot.get(&plat, &p_mast, short),
        app.riot.get(&reg, &ids_path, short),
    );
    let ids = match ids {
        Ok(v) => v,
        Err(e) => return err(e),
    };
    let summ = summ.unwrap_or(Value::Null);
    let ids: Vec<String> = ids.as_array().map(|a| a.iter().filter_map(|x| x.as_str().map(String::from)).collect()).unwrap_or_default();
    let rg = regional(&region);
    // parties + timelines, 6 a la fois (le limiteur garde le rythme permis par la cle)
    mark_busy(&app);
    let loaded: Vec<Option<analyse::G>> = stream::iter(ids.iter().cloned().enumerate())
        .map(|(n, id)| {
            let app = app.clone();
            let puuid = puuid.clone();
            let region_s = region.clone();
            async move {
                let m = app.store.game(&app.riot, rg, &id).await.ok()?;
                for p in &m.p {
                    app.players.seen(&p.name, &p.tag, &p.puuid, &region_s, m.ts / 1000);
                }
                // les timelines coutent une requete chacune : 5 tout de suite, le reste en arriere-plan
                // (le profil s'affiche vite, et au rafraichissement suivant tout est deja la)
                let tl = if m.p.len() != 10 {
                    None
                } else if n < 5 || app.store.has_timeline(&id) {
                    app.store.timeline(&app.riot, rg, &id).await
                } else {
                    let app2 = app.clone();
                    let id2 = id.clone();
                    tokio::spawn(async move {
                        let _ = app2.store.timeline(&app2.riot, rg, &id2).await;
                    });
                    None
                };
                analyse::game_for(&puuid, &m, tl.as_ref(), &app.dd)
            }
        })
        .buffered(6)
        .collect()
        .await;
    let games: Vec<analyse::G> = loaded.into_iter().flatten().collect();
    let report = analyse::report(&games, &app.dd);
    let mastery: Vec<Value> = mastery
        .ok()
        .and_then(|v| v.as_array().cloned())
        .unwrap_or_default()
        .iter()
        .map(|m| {
            let c = app.dd.champ_by_key(m["championId"].as_i64().unwrap_or(0));
            json!({ "champ": c.as_ref().map(|c| c.id.clone()), "name": c.as_ref().map(|c| c.name.clone()), "level": m["championLevel"], "points": m["championPoints"] })
        })
        .collect();
    let out = json!({
        "region": region,
        "puuid": puuid,
        "name": acc["gameName"], "tag": acc["tagLine"],
        "level": summ["summonerLevel"], "icon": summ["profileIconId"],
        "ranks": rank_list(&league.unwrap_or(Value::Null)),
        "mastery": mastery,
        "games": games,
        "report": report,
        "count": count,
        "more": ids.len() >= count && count < 60,
        "version": *app.dd.version.read().unwrap(),
    });
    let mut out = out;
    out["views"] = json!(record_visit(&app, &out, !fresh));
    out["refreshed"] = json!(fresh);
    let mut cache = app.profiles.lock().unwrap();
    if cache.len() > 200 {
        cache.clear();
    }
    cache.insert(ckey, (Instant::now(), out.clone()));
    Json(out).into_response()
}

/// Enregistre la consultation d'un profil dans l'annuaire ; renvoie le nombre de vues.
fn record_visit(app: &App, v: &Value, count: bool) -> u64 {
    let solo = v["ranks"].as_array().and_then(|a| a.iter().find(|r| r["queue"] == "Solo/Duo")).cloned().unwrap_or(Value::Null);
    app.players.visit(
        v["name"].as_str().unwrap_or(""),
        v["tag"].as_str().unwrap_or(""),
        v["puuid"].as_str().unwrap_or(""),
        v["region"].as_str().unwrap_or(""),
        v["icon"].as_i64(),
        v["level"].as_i64(),
        solo["tier"].as_str().unwrap_or(""),
        solo["div"].as_str().unwrap_or(""),
        count,
    )
}

#[derive(Deserialize)]
struct SQ {
    q: String,
    region: Option<String>,
}
/// Suggestions pendant la frappe : joueurs connus dont le pseudo commence par la saisie.
async fn search(State(app): St, Query(q): Query<SQ>) -> Json<Value> {
    let region = platform(&q.region);
    let mut list = app.players.search(&q.q, &region, 8);
    // photo de profil des premiers resultats qui n'en ont pas encore (gardee ensuite)
    let plat = format!("{region}.api.riotgames.com");
    let missing: Vec<usize> = list.iter().enumerate().filter(|(_, p)| p.icon.is_none() && !p.puuid.is_empty()).map(|(i, _)| i).take(4).collect();
    let got: Vec<(usize, Option<Value>)> = stream::iter(missing)
        .map(|i| {
            let app = app.clone();
            let plat = plat.clone();
            let pu = list[i].puuid.clone();
            async move { (i, app.riot.get(&plat, &format!("/lol/summoner/v4/summoners/by-puuid/{pu}"), Some(Duration::from_secs(3600))).await.ok()) }
        })
        .buffer_unordered(4)
        .collect()
        .await;
    for (i, s) in got {
        if let Some(s) = s {
            list[i].icon = s["profileIconId"].as_i64();
            list[i].level = s["summonerLevel"].as_i64();
            app.players.set_icon(&list[i].name, &list[i].tag, list[i].icon, list[i].level);
        }
    }
    Json(json!(list.iter().map(players::to_json).collect::<Vec<_>>()))
}

#[derive(Deserialize)]
struct LQ {
    region: Option<String>,
    id: Option<String>,
    local: Option<u8>,
}

/// Partie en cours sur CE PC (API locale du client League, comme l'overlay) : marche dans tous les modes.
async fn local_game() -> Option<Value> {
    let c = reqwest::Client::builder().danger_accept_invalid_certs(true).no_proxy().timeout(Duration::from_millis(2500)).build().ok()?;
    let g = match c.get("https://127.0.0.1:2999/liveclientdata/allgamedata").send().await {
        Ok(r) => match r.json::<Value>().await { Ok(v) => v, Err(e) => { eprintln!("Partie locale : réponse illisible {e:?}"); return None; } },
        Err(_) => return None, // pas de partie en cours sur ce PC
    };
    if g["allPlayers"].as_array().map(|a| a.is_empty()).unwrap_or(true) { None } else { Some(g) }
}
fn local_name(p: &Value) -> (String, String) {
    let n = p["riotIdGameName"].as_str().filter(|x| !x.is_empty()).or(p["summonerName"].as_str()).unwrap_or("").to_string();
    let n = n.split('#').next().unwrap_or("").to_string();
    (n, p["riotIdTagLine"].as_str().unwrap_or("").to_string())
}
/// Convertit la partie locale au format du service spectateur (puuid retrouves via les Riot ID).
async fn local_parts(app: &Arc<App>, region: &str, g: &Value) -> Vec<Value> {
    let rg = format!("{}.api.riotgames.com", regional(region));
    let list = g["allPlayers"].as_array().cloned().unwrap_or_default();
    stream::iter(list)
        .map(|p| {
            let app = app.clone();
            let rg = rg.clone();
            async move {
                let (n, t) = local_name(&p);
                let pu = if !n.is_empty() && !t.is_empty() {
                    let path = format!("/riot/account/v1/accounts/by-riot-id/{}/{}", urlencoding::encode(&n), urlencoding::encode(&t));
                    app.riot.get(&rg, &path, Some(Duration::from_secs(3600))).await.ok().and_then(|a| a["puuid"].as_str().map(String::from)).unwrap_or_default()
                } else {
                    String::new()
                };
                let raw = p["rawChampionName"].as_str().unwrap_or("");
                let cid = app.dd.champ_by_id(raw.rsplit('_').next().unwrap_or("")).key;
                let sp = |k: &str| {
                    let r = p["summonerSpells"][k]["rawDisplayName"].as_str().unwrap_or("");
                    r.split('_').find(|x| x.starts_with("Summoner") && *x != "SummonerSpell").unwrap_or("").to_string()
                };
                json!({ "puuid": pu, "championId": cid, "teamId": if p["team"] == "CHAOS" { 200 } else { 100 }, "riotId": format!("{n}#{t}"),
                        "spellNames": [sp("summonerSpellOne"), sp("summonerSpellTwo")] })
            }
        })
        .buffered(5)
        .collect()
        .await
}

/// Partie en direct : les 10 joueurs, leur rang et leur maitrise sur le champion joue.
async fn live(State(app): St, Query(q): Query<LQ>) -> Response {
    let region = platform(&q.region);
    let plat = format!("{region}.api.riotgames.com");
    let want_local = q.local == Some(1);
    let (name, tag, puuid, g) = if want_local {
        // "Ma partie (ce PC)"
        let Some(lg) = local_game().await else {
            return Json(json!({ "live": false, "local": true, "name": "Ce PC", "tag": "" })).into_response();
        };
        let me = lg["activePlayer"]["riotId"].as_str().unwrap_or("").to_string();
        let (n, t) = me.split_once('#').map(|(a, b)| (a.to_string(), b.to_string())).unwrap_or((me.clone(), String::new()));
        let parts = local_parts(&app, &region, &lg).await;
        let me_pu = parts.iter().find(|p| p["riotId"].as_str().map(|r| r.eq_ignore_ascii_case(&me)).unwrap_or(false)).and_then(|p| p["puuid"].as_str()).unwrap_or("").to_string();
        let gm = lg["gameData"]["gameMode"].as_str().unwrap_or("");
        (json!(n), json!(t), me_pu, json!({ "participants": parts, "gameLength": lg["gameData"]["gameTime"], "localMode": gm }))
    } else {
        let id = q.id.clone().unwrap_or_default();
        let acc = match account(&app, &region, &id).await {
            Ok(a) => a,
            Err(r) => return r,
        };
        let puuid = acc["puuid"].as_str().unwrap_or("").to_string();
        match app.riot.get(&plat, &format!("/lol/spectator/v5/active-games/by-summoner/{puuid}"), Some(Duration::from_secs(20))).await {
            Ok(g) => (acc["gameName"].clone(), acc["tagLine"].clone(), puuid, g),
            Err(RErr::NotFound) => {
                // Riot ne montre pas tous les modes (Arena, Swiftplay, entrainement...) : on regarde la partie de ce PC
                let n = acc["gameName"].as_str().unwrap_or("").to_lowercase();
                match local_game().await {
                    Some(lg) if lg["allPlayers"].as_array().map(|a| a.iter().any(|p| local_name(p).0.to_lowercase() == n)).unwrap_or(false) => {
                        let parts = local_parts(&app, &region, &lg).await;
                        let gm = lg["gameData"]["gameMode"].as_str().unwrap_or("");
                        (acc["gameName"].clone(), acc["tagLine"].clone(), puuid, json!({ "participants": parts, "gameLength": lg["gameData"]["gameTime"], "localMode": gm }))
                    }
                    _ => return Json(json!({ "live": false, "name": acc["gameName"], "tag": acc["tagLine"] })).into_response(),
                }
            }
            Err(e) => return err(e),
        }
    };
    let acc = json!({ "gameName": name, "tagLine": tag });
    let parts = g["participants"].as_array().cloned().unwrap_or_default();
    let short = Some(Duration::from_secs(300));
    let players: Vec<Value> = stream::iter(parts)
        .map(|p| {
            let app = app.clone();
            let plat = plat.clone();
            let me_pu = puuid.clone();
            async move {
                let pu = p["puuid"].as_str().unwrap_or("").to_string();
                let cid = p["championId"].as_i64().unwrap_or(0);
                let c = app.dd.champ_by_key(cid);
                let (lg, ms) = if pu.is_empty() {
                    (Value::Null, Value::Null)
                } else {
                    let (pl, pm) = (format!("/lol/league/v4/entries/by-puuid/{pu}"), format!("/lol/champion-mastery/v4/champion-masteries/by-puuid/{pu}/by-champion/{cid}"));
                    let (a, b) = tokio::join!(app.riot.get(&plat, &pl, short), app.riot.get(&plat, &pm, short));
                    (a.unwrap_or(Value::Null), b.unwrap_or(Value::Null))
                };
                let rid = p["riotId"].as_str().unwrap_or("Joueur caché#").to_string();
                let (n, t) = rid.rsplit_once('#').map(|(a, b)| (a.to_string(), b.to_string())).unwrap_or((rid.clone(), String::new()));
                json!({
                    "name": n, "tag": t, "team": p["teamId"], "me": pu == me_pu,
                    "champ": c.as_ref().map(|c| c.id.clone()), "champ_name": c.as_ref().map(|c| c.name.clone()), "arch": c.as_ref().and_then(|c| c.tags.first().cloned()),
                    "spells": if p["spellNames"].is_array() { p["spellNames"].clone() } else { json!([app.dd.spell(p["spell1Id"].as_i64().unwrap_or(0)), app.dd.spell(p["spell2Id"].as_i64().unwrap_or(0))]) },
                    "ranks": rank_list(&lg),
                    "mastery": { "level": ms["championLevel"], "points": ms["championPoints"] },
                })
            }
        })
        .buffered(5)
        .collect()
        .await;
    let mode = match g["localMode"].as_str() {
        Some("CLASSIC") => "Partie sur la Faille",
        Some("ARAM") => "ARAM",
        Some("CHERRY") => "Arena",
        Some("KIWI") => "ARAM Mayhem",
        Some("SWIFTPLAY") => "Swiftplay",
        Some("PRACTICETOOL") => "Outil d'entraînement",
        Some(_) => "Partie",
        None => match g["gameQueueConfigId"].as_i64().unwrap_or(0) {
        420 => "Classée Solo/Duo",
        440 => "Classée Flex",
        400 | 430 | 490 => "Normale",
        450 => "ARAM",
        1700 | 1710 => "Arena",
        _ => "Partie",
        },
    };
    Json(json!({ "live": true, "local": g["localMode"].is_string(), "name": acc["gameName"], "tag": acc["tagLine"], "mode": mode, "length": g["gameLength"], "players": players })).into_response()
}

async fn image(State(app): St, Path((kind, file)): Path<(String, String)>) -> Response {
    let aug = if kind == "aug" { app.tier.aug_icon(file.trim_end_matches(".png")) } else { None };
    match app.dd.image(&kind, &file, aug).await {
        Some(b) => ([(header::CONTENT_TYPE, "image/png"), (header::CACHE_CONTROL, "public, max-age=604800")], b).into_response(),
        None => StatusCode::NOT_FOUND.into_response(),
    }
}

#[derive(Deserialize)]
struct TQ {
    mode: Option<String>,
    key: Option<String>,
    role: Option<String>,
}
fn mode_of(m: &Option<String>) -> &'static str {
    match m.as_deref() {
        Some("arena") => "arena",
        Some("mayhem") => "mayhem",
        Some("aram") => "aram",
        _ => "ranked",
    }
}
/// Tierlist du patch actuel (classe, arena ou mayhem)
async fn tierlist(State(app): St, Query(q): Query<TQ>) -> Response {
    let v = app.tier.tierlist(mode_of(&q.mode), &app.dd);
    Json((*v).clone()).into_response()
}
/// Build d'un champion (runes, sorts, competences, objets, matchups / augments)
async fn champion(State(app): St, Query(q): Query<TQ>) -> Response {
    let key = q.key.clone().unwrap_or_default();
    match app.tier.champion(&key, mode_of(&q.mode), q.role.as_deref(), &app.dd) {
        Some(v) => Json(v).into_response(),
        None => (StatusCode::NOT_FOUND, Json(json!({ "error": "Pas assez de parties sur ce champion pour ce mode et ce patch." }))).into_response(),
    }
}

/// Splash art d'un skin au hasard (banniere). Le nom du skin est dans l'en-tete x-skin.
async fn splash(State(app): St, Path(champ): Path<String>) -> Response {
    match app.dd.splash(&champ).await {
        Some((b, name)) => (
            [(header::CONTENT_TYPE, "image/jpeg".to_string()), (header::CACHE_CONTROL, "no-store".to_string()), (header::HeaderName::from_static("x-skin"), urlencoding::encode(&name).into_owned())],
            b,
        )
            .into_response(),
        None => StatusCode::NOT_FOUND.into_response(),
    }
}

/// Reglages de l'appli (donnees/config.json), lus et enregistres par la fenetre ATM.
/// ATM App surveille ce fichier et transmet tout de suite les changements a l'overlay.
fn prefs_read(app: &App) -> Value {
    let p = app.busy.with_file_name("config.json");
    let mut c: Value = std::fs::read_to_string(&p).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or(json!({}));
    if !c.is_object() { c = json!({}); }
    if !c["features"].is_object() { c["features"] = json!({}); }
    c
}
async fn prefs_get(State(app): St) -> Json<Value> {
    let c = prefs_read(&app);
    Json(json!({ "features": c["features"].clone() }))
}
async fn prefs_set(State(app): St, Json(body): Json<Value>) -> Json<Value> {
    let p = app.busy.with_file_name("config.json");
    let mut c = prefs_read(&app);
    if let Some(n) = body.get("features").and_then(|v| v.as_object()) {
        for (k, v) in n { c["features"][k.as_str()] = v.clone(); }
    }
    let txt = c.to_string();
    let tmp = p.with_extension("json.tmp");
    let ok = (std::fs::write(&tmp, &txt).is_ok() && std::fs::rename(&tmp, &p).is_ok()) || std::fs::write(&p, &txt).is_ok();
    Json(json!({ "ok": ok, "features": c["features"].clone() }))
}

async fn status(State(app): St) -> Json<Value> {
    Json(json!({ "demo": app.riot.demo, "key": app.riot.demo || !app.riot.key().is_empty(), "version": *app.dd.version.read().unwrap(), "regions": PLATFORMS }))
}

/// Dossier des donnees de l'appli (stats collectees) : ATM App/donnees, ou site/donnees
fn data_dir(base: &std::path::Path) -> PathBuf {
    let shared = base.join("..").join("donnees");
    if shared.join("stats.json").exists() { shared } else { base.join("donnees") }
}

fn base_dir() -> PathBuf {
    // le dossier "site" : a cote de l'exe (copie) ou celui du projet (compilation sur ce PC)
    let exe = std::env::current_exe().ok().and_then(|p| p.parent().map(|x| x.to_path_buf()));
    if let Some(d) = &exe {
        if d.join("web").is_dir() {
            return d.clone();
        }
    }
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

/// Options du serveur (le site seul, ou integre dans ATM App).
pub struct Opts {
    pub port: u16,
    pub demo: bool,
    pub open_browser: bool,
    pub quiet: bool,
}

/// Lance le serveur ATM. Rend la main quand il s'arrete (ou tout de suite si le port est deja pris).
pub async fn serve(o: Opts) -> bool {
    let (demo, port) = (o.demo, o.port);
    let base = base_dir();
    let cache = base.join("cache");
    let keys = vec![base.join("..").join("donnees").join("riotkey.txt"), base.join("riotkey.txt")];
    let app = Arc::new(App {
        riot: Riot::new(keys, demo),
        dd: ddragon::Dd::new(cache.clone()),
        store: matches::Store::new(cache.clone()),
        tier: tier::Tier::new(data_dir(&base), cache.clone()),
        players: players::Players::new(cache.clone(), data_dir(&base).join("stats.json")),
        details: detail::Details::new(cache.clone()),
        pros: pros::Pros::new(cache.clone()),
        busy: data_dir(&base).join("site-busy"),
        fresh: Mutex::new(HashMap::new()),
        profiles: Mutex::new(HashMap::new()),
    });
    app.dd.load_local();
    {
        let app = app.clone();
        tokio::spawn(async move {
            loop {
                tokio::time::sleep(Duration::from_secs(60)).await;
                app.players.save();
            }
        });
    }
    {
        let app = app.clone();
        tokio::spawn(async move {
            loop {
                // sans internet, on garde les donnees et icones deja enregistrees
                if app.dd.refresh().await {
                    app.dd.prefetch(app.tier.aug_icons()).await;
                }
                tokio::time::sleep(Duration::from_secs(6 * 3600)).await;
            }
        });
    }
    let web = base.join("web");
    let router = Router::new()
        .route("/api/status", get(status))
        .route("/api/profile", get(profile))
        .route("/api/live", get(live))
        .route("/api/tierlist", get(tierlist))
        .route("/api/search", get(search))
        .route("/api/champion", get(champion))
        .route("/api/img/:kind/:file", get(image))
        .route("/api/splash/:champ", get(splash))
        .route("/api/match/:id", get(match_detail))
        .route("/api/ranks", get(ranks))
        .route("/api/ladder", get(ladder))
        .route("/api/dd", get(dd_names))
        .route("/api/watch", get(watch))
        .route("/api/pros", get(pros_list))
        .route("/api/pros/logo", get(pros_logo))
        .route("/api/studio", get(studio))
        .route("/api/matchup", get(matchup))
        .route("/api/recordings", get(recordings))
        .route("/api/prefs", get(prefs_get).post(prefs_set))
        .nest_service("/rec", tower_http::services::ServeDir::new(rec_dir()))
        .fallback_service(tower_http::services::ServeDir::new(&web).fallback(tower_http::services::ServeFile::new(web.join("index.html"))))
        // pages de l'interface : toujours la derniere version (WebView2 garderait l'ancienne en cache)
        .layer(tower_http::set_header::SetResponseHeaderLayer::if_not_present(axum::http::header::CACHE_CONTROL, axum::http::HeaderValue::from_static("no-cache")))
        .layer(tower_http::compression::CompressionLayer::new())
        .with_state(app);
    let addr = std::net::SocketAddr::from(([127, 0, 0, 1], port));
    let listener = match tokio::net::TcpListener::bind(addr).await {
        Ok(l) => l,
        Err(e) => {
            if !o.quiet {
                eprintln!("Impossible d'ouvrir le port {port} ({e}). Le site est peut-être déjà lancé : ouvre http://localhost:{port}");
                std::thread::sleep(Duration::from_secs(8));
            }
            return false;
        }
    };
    if !o.quiet {
        println!("ATM est en ligne sur http://localhost:{port}{}", if demo { "  (mode démo : données fictives)" } else { "" });
    }
    // ouvre le site dans le navigateur par defaut
    #[cfg(windows)]
    if o.open_browser {
        let _ = std::process::Command::new("cmd").args(["/C", "start", "", &format!("http://localhost:{port}")]).spawn();
    }
    if !o.quiet {
        println!("Laisse cette fenêtre ouverte tant que tu utilises le site. Ferme-la pour arrêter.");
    }
    let _ = axum::serve(listener, router).await;
    true
}

#[derive(Deserialize)]
struct WQ {
    region: Option<String>,
}
/// « Regarder » : parties en cours des meilleurs joueurs de la region (Challenger / GM), comme l'onglet de DPM.
/// Les 20 premiers du classement sont verifies (une requete chacun, gardee 2 min) ; les parties trouvees sont completees.
async fn watch(State(app): St, Query(q): Query<WQ>) -> Response {
    let region = platform(&q.region);
    let plat = format!("{region}.api.riotgames.com");
    let ttl = Some(Duration::from_secs(1800));
    let pc = "/lol/league/v4/challengerleagues/by-queue/RANKED_SOLO_5x5".to_string();
    let pg = "/lol/league/v4/grandmasterleagues/by-queue/RANKED_SOLO_5x5".to_string();
    let (c, g) = tokio::join!(app.riot.get(&plat, &pc, ttl), app.riot.get(&plat, &pg, ttl));
    let mut top: Vec<(String, String, i64)> = vec![];
    for (lg, tier) in [(c.as_ref().ok(), "CHALLENGER"), (g.as_ref().ok(), "GRANDMASTER")] {
        for e in lg.and_then(|v| v["entries"].as_array()).map(|a| a.as_slice()).unwrap_or(&[]) {
            top.push((e["puuid"].as_str().unwrap_or("").to_string(), tier.to_string(), e["leaguePoints"].as_i64().unwrap_or(0)));
        }
    }
    top.sort_by(|a, b| b.2.cmp(&a.2));
    top.truncate(20);
    let lp_of: HashMap<String, (String, i64)> = top.iter().map(|(p, t, l)| (p.clone(), (t.clone(), *l))).collect();
    let found: Vec<Value> = stream::iter(top.clone())
        .map(|(pu, _, _)| {
            let app = app.clone();
            let plat = plat.clone();
            async move { app.riot.get(&plat, &format!("/lol/spectator/v5/active-games/by-summoner/{pu}"), Some(Duration::from_secs(120))).await.ok() }
        })
        .buffered(5)
        .filter_map(|x| async move { x })
        .collect()
        .await;
    let mut seen = std::collections::HashSet::new();
    let mut games = vec![];
    for g in found {
        let id = g["gameId"].as_i64().unwrap_or(0);
        if !seen.insert(id) {
            continue;
        }
        let parts: Vec<Value> = g["participants"]
            .as_array()
            .map(|a| a.as_slice())
            .unwrap_or(&[])
            .iter()
            .map(|p| {
                let pu = p["puuid"].as_str().unwrap_or("");
                let c = app.dd.champ_by_key(p["championId"].as_i64().unwrap_or(0));
                let known = app.players.by_puuid(pu);
                let rid = p["riotId"].as_str().unwrap_or("");
                let (n, t) = rid.split_once('#').map(|(a, b)| (a.to_string(), b.to_string())).or_else(|| known.as_ref().map(|k| (k.name.clone(), k.tag.clone()))).unwrap_or_default();
                json!({ "puuid": pu, "team": p["teamId"], "champ": c.as_ref().map(|c| c.id.clone()), "name": n, "tag": t,
                        "top": lp_of.get(pu).map(|(t, l)| json!({ "tier": t, "lp": l })) })
            })
            .collect();
        let tops: Vec<i64> = parts.iter().filter_map(|p| p["top"]["lp"].as_i64()).collect();
        games.push(json!({ "id": id, "mode": g["gameMode"], "queue": g["gameQueueConfigId"], "length": g["gameLength"], "start": g["gameStartTime"],
            "avgLp": if tops.is_empty() { 0 } else { tops.iter().sum::<i64>() / tops.len() as i64 }, "known": tops.len(), "participants": parts }));
    }
    games.sort_by(|a, b| b["known"].as_i64().cmp(&a["known"].as_i64()).then(b["avgLp"].as_i64().cmp(&a["avgLp"].as_i64())));
    Json(json!({ "region": region, "games": games, "checked": top.len() })).into_response()
}

/// Videos enregistrees par ATM App (Videos\\ATM), avec leurs moments forts.
fn rec_dir() -> PathBuf {
    std::env::var("USERPROFILE").map(PathBuf::from).unwrap_or_else(|_| PathBuf::from(".")).join("Videos").join("ATM")
}
async fn recordings() -> Json<Value> {
    let mut v: Vec<Value> = std::fs::read_dir(rec_dir())
        .map(|it| {
            it.flatten()
                .filter(|e| e.path().extension().map(|x| x == "mp4").unwrap_or(false))
                .map(|e| {
                    let p = e.path();
                    let meta = std::fs::read_to_string(p.with_extension("json")).ok().and_then(|s| serde_json::from_str::<Value>(&s).ok()).unwrap_or(json!({}));
                    let md = e.metadata().ok();
                    let mt = md.as_ref().and_then(|m| m.modified().ok()).and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map(|d| d.as_millis() as u64).unwrap_or(0);
                    json!({ "file": e.file_name().to_string_lossy(), "size": md.map(|m| m.len()).unwrap_or(0), "mtime": mt, "meta": meta })
                })
                .collect()
        })
        .unwrap_or_default();
    v.sort_by(|a, b| b["mtime"].as_u64().cmp(&a["mtime"].as_u64()));
    Json(json!({ "dir": rec_dir().display().to_string(), "items": v }))
}

#[derive(Deserialize)]
struct MuQ {
    a: String,
    b: String,
}
async fn matchup(State(app): St, Query(q): Query<MuQ>) -> Json<Value> {
    Json(app.tier.matchup(&q.a, &q.b))
}

async fn studio(State(app): St) -> Json<Value> {
    Json(app.tier.studio(&app.dd))
}

#[derive(Deserialize)]
struct LogoQ {
    f: String,
}
async fn pros_logo(State(app): St, Query(q): Query<LogoQ>) -> Response {
    match app.pros.logo(&q.f).await {
        Some((ct, b)) => ([(header::CONTENT_TYPE, ct), (header::CACHE_CONTROL, "public, max-age=604800".to_string())], b).into_response(),
        None => StatusCode::NOT_FOUND.into_response(),
    }
}

async fn pros_list(State(app): St) -> Json<Value> {
    if app.riot.demo {
        return Json(json!({ "year": 2026, "leagues": [{ "key": "LEC", "name": "LoL EMEA Championship", "region": "Europe", "teams": [
            { "name": "G2 Esports", "short": "G2", "logo": null, "players": [
                { "id": "BrokenBlade", "role": "Top", "country": "Germany", "accounts": [{ "region": "EUW", "name": "Faker du 93", "tag": "EUW" }] },
                { "id": "Caps", "role": "Mid", "country": "Denmark", "accounts": [{ "region": "EUW", "name": "Wardless", "tag": "EUW" }] },
                { "id": "Labrov", "role": "Support", "country": "Greece", "accounts": [] }] }] }] }));
    }
    let year = 1970 + (std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0) / 31_556_952) as i32;
    Json(app.pros.get(year).await)
}

async fn dd_names(State(app): St) -> Json<Value> {
    Json(app.dd.names())
}

/// Signale a la collecte d'ATM App qu'un profil se charge : elle se met en pause pour laisser la cle Riot au site.
fn mark_busy(app: &App) {
    if !app.riot.demo {
        let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
        let _ = std::fs::write(&app.busy, now.to_string());
    }
}

#[derive(Deserialize)]
struct MQ {
    region: Option<String>,
}
/// Detail complet d'une partie (tableau des scores, loadout, toutes les stats).
async fn match_detail(State(app): St, Path(id): Path<String>, Query(q): Query<MQ>) -> Response {
    let region = platform(&q.region);
    mark_busy(&app);
    match app.details.get(&app.riot, regional(&region), &id).await {
        Ok(v) => Json(v).into_response(),
        Err(e) => err(e),
    }
}

#[derive(Deserialize)]
struct RQ {
    region: Option<String>,
    puuids: String,
}
/// Rangs classes de plusieurs joueurs (une requete par joueur, gardee une heure).
async fn ranks(State(app): St, Query(q): Query<RQ>) -> Json<Value> {
    let region = platform(&q.region);
    let plat = format!("{region}.api.riotgames.com");
    let ids: Vec<String> = q.puuids.split(',').filter(|s| !s.is_empty() && s.len() < 100).take(10).map(String::from).collect();
    let out: Vec<(String, Value)> = stream::iter(ids)
        .map(|pu| {
            let app = app.clone();
            let plat = plat.clone();
            async move {
                let v = app.riot.get(&plat, &format!("/lol/league/v4/entries/by-puuid/{pu}"), Some(Duration::from_secs(3600))).await.unwrap_or(Value::Null);
                let solo = rank_list(&v).as_array().and_then(|a| a.iter().find(|r| r["queue"] == "Solo/Duo").cloned()).unwrap_or(Value::Null);
                (pu, solo)
            }
        })
        .buffered(5)
        .collect()
        .await;
    Json(Value::Object(out.into_iter().collect()))
}

#[derive(Deserialize)]
struct LdQ {
    region: Option<String>,
    queue: Option<String>,
}
/// Classement : Challenger puis Grand maitre de la region, tries par LP. Les pseudos des 25 premiers sont cherches.
async fn ladder(State(app): St, Query(q): Query<LdQ>) -> Response {
    let region = platform(&q.region);
    let plat = format!("{region}.api.riotgames.com");
    let queue = if q.queue.as_deref() == Some("flex") { "RANKED_FLEX_SR" } else { "RANKED_SOLO_5x5" };
    let ttl = Some(Duration::from_secs(1800));
    let (pc, pg) = (format!("/lol/league/v4/challengerleagues/by-queue/{queue}"), format!("/lol/league/v4/grandmasterleagues/by-queue/{queue}"));
    let (c, g) = tokio::join!(app.riot.get(&plat, &pc, ttl), app.riot.get(&plat, &pg, ttl));
    let c = match c {
        Ok(v) => v,
        Err(e) => return err(e),
    };
    let mut rows: Vec<Value> = vec![];
    for (lg, tier) in [(&c, "CHALLENGER"), (g.as_ref().unwrap_or(&Value::Null), "GRANDMASTER")] {
        for e in lg["entries"].as_array().map(|a| a.as_slice()).unwrap_or(&[]) {
            rows.push(json!({ "puuid": e["puuid"], "tier": tier, "lp": e["leaguePoints"], "w": e["wins"], "l": e["losses"] }));
        }
    }
    rows.sort_by(|a, b| b["lp"].as_i64().cmp(&a["lp"].as_i64()));
    rows.truncate(100);
    let rg = regional(&region);
    let named: Vec<Value> = stream::iter(rows.into_iter().enumerate())
        .map(|(n, mut r)| {
            let app = app.clone();
            async move {
                let pu = r["puuid"].as_str().unwrap_or("").to_string();
                if let Some(p) = app.players.by_puuid(&pu) {
                    r["name"] = json!(p.name);
                    r["tag"] = json!(p.tag);
                    r["icon"] = json!(p.icon);
                } else if n < 25 && !pu.is_empty() {
                    if let Ok(a) = app.riot.get(&format!("{rg}.api.riotgames.com"), &format!("/riot/account/v1/accounts/by-puuid/{pu}"), Some(Duration::from_secs(86400))).await {
                        r["name"] = a["gameName"].clone();
                        r["tag"] = a["tagLine"].clone();
                    }
                }
                r
            }
        })
        .buffered(5)
        .collect()
        .await;
    Json(json!({ "region": region, "queue": queue, "rows": named })).into_response()
}
