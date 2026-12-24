#![recursion_limit = "512"]
// ATM - site d'analyse de joueurs League of Legends. Serveur local : http://localhost:7777
// Lancer avec --demo pour des donnees fabriquees (aucune cle Riot necessaire).
#[macro_use]
pub mod i18n;
mod analyse;
mod coach;
mod ddragon;
mod detail;
mod fake;
mod matches;
mod notes;
mod patch;
mod players;
mod pros;
mod riot;
mod seo;
pub mod tier;
mod videos;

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

pub struct App {
    web: PathBuf,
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
    /// profils gardes sur le disque (cache/profils)
    pcache: PathBuf,
    /// historique complet en cours de telechargement, par puuid
    hist: Mutex<HashMap<String, Hist>>,
    videos: videos::Videos,
    /// « Tout telecharger » (images) : en cours, fait, total
    pf_run: std::sync::atomic::AtomicBool,
    pf_done: std::sync::atomic::AtomicUsize,
    pf_total: std::sync::atomic::AtomicUsize,
    /// appli : serveur ATMapp qui detient la cle Riot (voir Opts::upstream)
    upstream: Option<String>,
}

#[derive(Clone, Default)]
struct Hist {
    running: bool,
    listed: bool,
    total: usize,
    loaded: usize,
    started: Option<Instant>,
    /// erreur gardee telle quelle : la tache de fond n'a pas de langue, le message est ecrit a la lecture
    error: Option<RErr>,
}
type St = State<Arc<App>>;

fn err(e: RErr) -> Response {
    let retry = if let RErr::Limited(s) = e { Some(s) } else { None };
    (StatusCode::from_u16(e.status()).unwrap_or(StatusCode::BAD_GATEWAY), Json(json!({ "error": e.message(), "retry": retry }))).into_response()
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
    /// 1 = seulement l'identite, les rangs et la maitrise (4 requetes : le haut du profil s'affiche tout de suite)
    head: Option<u8>,
}

/// charge en arriere-plan le profil d'un joueur (20 parties classees, meme cache que /api/profile) pour que l'accueil
/// affiche ses champions les plus joues au rendu suivant ; une seule tentative par joueur et par lancement du serveur
pub(crate) fn warm_profile(app: &Arc<App>, region: &str, id: &str) {
    static SEEN: std::sync::OnceLock<Mutex<std::collections::HashSet<String>>> = std::sync::OnceLock::new();
    if !SEEN.get_or_init(Default::default).lock().unwrap().insert(format!("{region}|{}", id.to_lowercase())) {
        return;
    }
    let q = Q { region: Some(region.into()), id: id.into(), count: Some(20), mode: None, fresh: None, head: None };
    let app = app.clone();
    tokio::spawn(async move {
        let _ = profile(State(app), Query(q)).await;
    });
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
    let (n, t) = parse_id(id).ok_or_else(|| bad(i18n::t("Écris le Riot ID complet avec le #tag, par exemple Faker#KR1.", "Enter the full Riot ID with the #tag, for example Faker#KR1.")))?;
    app.riot
        .get(
            &format!("{}.api.riotgames.com", regional(region)),
            &format!("/riot/account/v1/accounts/by-riot-id/{}/{}", urlencoding::encode(&n), urlencoding::encode(&t)),
            Some(Duration::from_secs(600)),
        )
        .await
        .map_err(|e| match e {
            RErr::NotFound => (StatusCode::NOT_FOUND, Json(json!({ "error": l!("Aucun joueur « {n}#{t} » sur ce serveur. Vérifie l'orthographe, le #tag et la région.", "No player \"{n}#{t}\" on this server. Check the spelling, the #tag and the region.") }))).into_response(),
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
    let count = q.count.unwrap_or(20).clamp(5, 100);
    let sr = q.mode.as_deref() == Some("sr");
    let ranked_only = !sr && q.mode.as_deref() != Some("all");
    // le profil garde contient du texte (bilan, noms de champions) : une entree par langue ("" en francais, cle inchangee)
    let ckey = format!("{region}|{}|{count}|{}{}", q.id.to_lowercase(), q.mode.as_deref().unwrap_or("ranked"), i18n::prefix());
    let en = i18n::en();
    if q.head == Some(1) {
        mark_busy(&app); // Collector s'arrete tout de suite : la cle Riot est pour toi
        let acc = match account(&app, &region, &q.id).await {
            Ok(a) => a,
            Err(r) => return r,
        };
        let puuid = acc["puuid"].as_str().unwrap_or("").to_string();
        let plat = format!("{region}.api.riotgames.com");
        let ttl = Some(Duration::from_secs(600));
        let (p_summ, p_league, p_mast) = (
            format!("/lol/summoner/v4/summoners/by-puuid/{puuid}"),
            format!("/lol/league/v4/entries/by-puuid/{puuid}"),
            format!("/lol/champion-mastery/v4/champion-masteries/by-puuid/{puuid}/top?count=8"),
        );
        let (summ, league, mastery) = tokio::join!(app.riot.get(&plat, &p_summ, ttl), app.riot.get(&plat, &p_league, ttl), app.riot.get(&plat, &p_mast, ttl));
        let summ = summ.unwrap_or(Value::Null);
        // maitrise : null si l'appel a echoue (cle saturee...), [] si le joueur n'en a aucune ; le front distingue les deux
        let mastery: Value = match mastery.ok().and_then(|v| v.as_array().cloned()) {
            Some(a) => a.iter().filter_map(|m| {
                let c = app.dd.champ_by_key(m["championId"].as_i64().unwrap_or(0))?;
                Some(json!({ "champ": c.id, "name": c.name, "level": m["championLevel"], "points": m["championPoints"] }))
            }).collect(),
            None => Value::Null,
        };
        let ranks = rank_list(&league.unwrap_or(Value::Null));
        let lph = lp_hist(&app, &puuid, &ranks);
        return Json(json!({ "head": true, "region": region, "puuid": puuid, "name": acc["gameName"], "tag": acc["tagLine"],
            "level": summ["summonerLevel"], "icon": summ["profileIconId"], "ranks": ranks, "mastery": mastery, "lph": lph })).into_response();
    }
    let want = q.fresh == Some(1);
    if let Some((at, mut v)) = profile_cached(&app, &ckey) {
        // profil deja connu : affiche tout de suite. « Actualiser » et le rafraichissement automatique de la
        // page (toutes les minutes) ne chargent que les nouvelles parties ; si la cle Riot est saturee,
        // on renvoie le profil garde avec le delai avant la prochaine actualisation.
        let mut refreshed = false;
        if want || at.elapsed() >= Duration::from_secs(60) {
            let wait = app.riot.wait_secs(6);
            if wait > 0 {
                v["retry"] = json!(wait);
            } else if fresh_due(&app, &ckey) {
                if want {
                    match build_profile(&app, &region, &q.id, count, sr, ranked_only, Some(&v), None).await {
                        Ok(nv) => {
                            v = nv;
                            refreshed = true;
                        }
                        Err(_) => {
                            let w = app.riot.wait_secs(6);
                            if w > 0 {
                                v["retry"] = json!(w);
                            }
                        }
                    }
                } else {
                    let (app, region, id, ckey, old) = (app.clone(), region.clone(), q.id.clone(), ckey.clone(), v.clone());
                    tokio::spawn(i18n::scope(en, async move {
                        if let Ok(nv) = build_profile(&app, &region, &id, count, sr, ranked_only, Some(&old), None).await {
                            profile_store(&app, &ckey, &nv);
                        }
                    }));
                }
            }
        }
        if refreshed {
            profile_store(&app, &ckey, &v);
        }
        v["views"] = json!(record_visit(&app, &v, !want));
        v["refreshed"] = json!(refreshed);
        return Json(v).into_response();
    }
    let wait = app.riot.wait_secs(8);
    if wait > 0 {
        return (StatusCode::SERVICE_UNAVAILABLE, Json(json!({ "error": RErr::Limited(wait).message(), "retry": wait }))).into_response();
    }
    fresh_due(&app, &ckey);
    match build_profile(&app, &region, &q.id, count, sr, ranked_only, None, Some(&ckey)).await {
        Ok(mut v) => {
            profile_store(&app, &ckey, &v);
            v["views"] = json!(record_visit(&app, &v, true));
            v["refreshed"] = json!(false);
            Json(v).into_response()
        }
        Err(r) => r,
    }
}

/// Au plus une actualisation par minute et par profil (bouton, page ouverte, arriere-plan confondus)
fn fresh_due(app: &App, ckey: &str) -> bool {
    let mut f = app.fresh.lock().unwrap();
    if f.get(ckey).map(|t| t.elapsed() < Duration::from_secs(55)).unwrap_or(false) {
        return false;
    }
    if f.len() > 2000 {
        f.retain(|_, t| t.elapsed() < Duration::from_secs(55));
    }
    f.insert(ckey.to_string(), Instant::now());
    true
}

fn profile_file(app: &App, ckey: &str) -> PathBuf {
    let name: String = players::fold(ckey).chars().map(|c| if c.is_ascii_alphanumeric() { c } else { '_' }).collect();
    app.pcache.join(format!("{name}.json"))
}
fn unix_now() -> i64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs() as i64).unwrap_or(0)
}
/// Profil garde : en memoire, sinon sur le disque (cache/profils, survit a un redemarrage)
fn profile_cached(app: &App, ckey: &str) -> Option<(Instant, Value)> {
    if let Some(x) = app.profiles.lock().unwrap().get(ckey) {
        return Some(x.clone());
    }
    let d: Value = serde_json::from_str(&std::fs::read_to_string(profile_file(app, ckey)).ok()?).ok()?;
    let age = Duration::from_secs((unix_now() - d["at"].as_i64()?).max(0) as u64);
    let at = Instant::now().checked_sub(age).unwrap_or_else(|| Instant::now() - Duration::from_secs(3600));
    let v = d["v"].clone();
    app.profiles.lock().unwrap().insert(ckey.to_string(), (at, v.clone()));
    Some((at, v))
}
/// LP releves a chaque lecture du profil (cache/profils/lp_<puuid>.json) : [horodatage, file, tier, division, LP],
/// une ligne par changement de rang dans une file, et au plus une par jour sans changement ; 400 lignes au plus.
/// La courbe du profil ne s'affiche qu'avec 3 points sur au moins 2 jours.
fn lp_hist(app: &App, puuid: &str, ranks: &Value) -> Value {
    let id: String = puuid.chars().filter(|c| c.is_ascii_alphanumeric() || *c == '-' || *c == '_').collect();
    let file = app.pcache.join(format!("lp_{id}.json"));
    let mut h: Vec<Value> = std::fs::read_to_string(&file).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default();
    let now = unix_now();
    let mut changed = false;
    for r in ranks.as_array().into_iter().flatten() {
        let row = json!([now, r["queue"], r["tier"], r["div"], r["lp"]]);
        let last = h.iter().rev().find(|x| x[1] == r["queue"]);
        let new = match last {
            None => true,
            Some(x) => x[2] != row[2] || x[3] != row[3] || x[4] != row[4] || now - x[0].as_i64().unwrap_or(0) >= 86_400,
        };
        if new {
            h.push(row);
            changed = true;
        }
    }
    if changed {
        let n = h.len();
        if n > 400 {
            h.drain(..n - 400);
        }
        let _ = std::fs::create_dir_all(&app.pcache);
        let _ = std::fs::write(&file, Value::from(h.clone()).to_string());
    }
    Value::from(h)
}
fn profile_store(app: &App, ckey: &str, v: &Value) {
    let mut v = v.clone();
    if let Some(o) = v.as_object_mut() {
        for k in ["views", "refreshed", "retry"] {
            o.remove(k);
        }
    }
    {
        let mut cache = app.profiles.lock().unwrap();
        if cache.len() > 300 {
            cache.clear();
        }
        cache.insert(ckey.to_string(), (Instant::now(), v.clone()));
    }
    let _ = std::fs::create_dir_all(&app.pcache);
    let _ = std::fs::write(profile_file(app, ckey), json!({ "at": unix_now(), "v": v }).to_string());
}

/// Charge un profil chez Riot. Avec `old` (profil deja garde) : si la liste des parties n'a pas bouge,
/// une seule requete et on garde le reste ; sinon seules les nouvelles parties sont telechargees
/// (les anciennes sont deja sur le disque).
async fn build_profile(app: &Arc<App>, region: &str, id: &str, count: usize, sr: bool, ranked_only: bool, old: Option<&Value>, progressive: Option<&str>) -> Result<Value, Response> {
    mark_busy(app);
    let region = region.to_string();
    let acc = account(app, &region, id).await?;
    let puuid = acc["puuid"].as_str().unwrap_or("").to_string();
    let plat = format!("{region}.api.riotgames.com");
    let reg = format!("{}.api.riotgames.com", regional(&region));
    let short = if old.is_some() { None } else { Some(Duration::from_secs(300)) };
    let ids_path = format!("/lol/match/v5/matches/by-puuid/{puuid}/ids?start=0&count={count}{}", if ranked_only || sr { "&type=ranked" } else { "" });
    let ids = app.riot.get(&reg, &ids_path, short).await.map_err(err)?;
    let mut ids: Vec<String> = ids.as_array().map(|a| a.iter().filter_map(|x| x.as_str().map(String::from)).collect()).unwrap_or_default();
    if sr {
        // Faille seulement : une liste par file, puis les plus recentes toutes files confondues
        // classees (une seule liste pour Solo/Duo + Flex, deja chargee plus haut) + normales draft / blind / partie rapide
        let mut paths: Vec<String> = SR_NORMALS.iter().map(|qid| format!("/lol/match/v5/matches/by-puuid/{puuid}/ids?start=0&count={count}&queue={qid}")).collect();
        paths.push(ids_path.clone());
        let lists = futures::future::join_all(paths.iter().map(|pth| app.riot.get(&reg, pth, short))).await;
        let mut all: Vec<String> = lists
            .into_iter()
            .filter_map(|r| r.ok())
            .flat_map(|v| v.as_array().map(|a| a.iter().filter_map(|x| x.as_str().map(String::from)).collect::<Vec<_>>()).unwrap_or_default())
            .collect();
        all.sort_by_key(|id| std::cmp::Reverse(match_num(id)));
        all.dedup();
        all.truncate(count);
        ids = all;
    }
    if let Some(o) = old {
        // profil garde d'une version precedente (sans `role_targets`) : recalcule a partir des parties sur le disque
        if o["ids"] == json!(ids) && o["pending"].as_u64().unwrap_or(0) == 0 && o["report"]["role_targets"].is_object() {
            return Ok(o.clone());
        }
    }
    let (p_summ, p_league, p_mast) = (
        format!("/lol/summoner/v4/summoners/by-puuid/{puuid}"),
        format!("/lol/league/v4/entries/by-puuid/{puuid}"),
        format!("/lol/champion-mastery/v4/champion-masteries/by-puuid/{puuid}/top?count=8"),
    );
    let (summ, league, mastery) = tokio::join!(app.riot.get(&plat, &p_summ, short), app.riot.get(&plat, &p_league, short), app.riot.get(&plat, &p_mast, short));
    let summ = summ.unwrap_or(Value::Null);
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
    let ranks = rank_list(&league.unwrap_or(Value::Null));
    let lph = lp_hist(app, &puuid, &ranks);
    let head = json!({
        "region": region, "puuid": puuid, "name": acc["gameName"], "tag": acc["tagLine"],
        "level": summ["summonerLevel"], "icon": summ["profileIconId"],
        "ranks": ranks, "mastery": mastery, "lph": lph,
        "count": count, "more": ids.len() >= count && count < 60, "ids": ids,
    });
    // premier affichage : les parties deja sur le disque tout de suite, les autres arrivent en arriere-plan
    // (la page les recupere toutes les 2 s) au lieu d'un seul chargement pour 20 parties
    let missing: Vec<String> = ids.iter().filter(|i| !app.store.is_cached(i)).cloned().collect();
    if let (Some(ckey), true) = (progressive, missing.len() > 2) {
        let cached: Vec<String> = ids.iter().filter(|i| app.store.is_cached(i)).cloned().collect();
        let first = assemble(app, &head, &cached, missing.len()).await;
        let (app, ckey, head) = (app.clone(), ckey.to_string(), head.clone());
        // meme langue que la requete : le profil complete est garde sous sa cle (voir `profile`)
        tokio::spawn(i18n::scope(i18n::en(), async move {
            let rg = regional(head["region"].as_str().unwrap_or(""));
            let mut left = missing.len();
            for chunk in missing.chunks(4) {
                mark_busy(&app);
                futures::future::join_all(chunk.iter().map(|id| app.store.game(&app.riot, rg, id))).await;
                left -= chunk.len();
                let have: Vec<String> = head["ids"].as_array().into_iter().flatten().filter_map(|x| x.as_str()).filter(|i| app.store.is_cached(i)).map(String::from).collect();
                profile_store(&app, &ckey, &assemble(&app, &head, &have, left).await);
            }
        }));
        return Ok(first);
    }
    let shown: Vec<String> = ids.clone();
    Ok(assemble(app, &head, &shown, 0).await)
}

/// Profil a partir des parties `ids` (telechargees si besoin) ; `pending` : parties encore en route
async fn assemble(app: &Arc<App>, head: &Value, ids: &[String], pending: usize) -> Value {
    let region = head["region"].as_str().unwrap_or("").to_string();
    let puuid = head["puuid"].as_str().unwrap_or("").to_string();
    let rg = regional(&region);
    // parties + timelines, 6 a la fois (le limiteur garde le rythme permis par la cle)
    mark_busy(app);
    let loaded: Vec<(Option<analyse::G>, Vec<(String, String, String, bool)>)> = stream::iter(ids.iter().cloned().enumerate())
        .map(|(n, id)| {
            let app = app.clone();
            let puuid = puuid.clone();
            let region_s = region.clone();
            async move {
                let Ok(m) = app.store.game(&app.riot, rg, &id).await else { return (None, vec![]) };
                // regle Riot : pas d'historique public des parties personnalisees (file 0) sans accord du joueur
                if m.queue == 0 {
                    return (None, vec![]);
                }
                for p in &m.p {
                    app.players.seen(&p.name, &p.tag, &p.puuid, &region_s, m.ts / 1000);
                }
                // coequipiers de la partie (pour « Joue souvent avec »)
                let mates: Vec<(String, String, String, bool)> = m.p.iter().find(|p| p.puuid == puuid).map(|me| {
                    m.p.iter().filter(|p| p.team == me.team && p.puuid != puuid && !p.puuid.is_empty() && !p.name.is_empty()).map(|p| (p.puuid.clone(), p.name.clone(), p.tag.clone(), me.win)).collect()
                }).unwrap_or_default();
                // les timelines coutent une requete chacune : 2 tout de suite, le reste en arriere-plan
                // (le profil s'affiche vite, et au rafraichissement suivant tout est deja la)
                let tl = if m.p.len() != 10 {
                    None
                } else if app.store.has_timeline(&id) || (n < 2 && pending == 0) {
                    app.store.timeline(&app.riot, rg, &id, false).await
                } else {
                    let app2 = app.clone();
                    let id2 = id.clone();
                    tokio::spawn(async move {
                        let _ = app2.store.timeline(&app2.riot, rg, &id2, true).await;
                    });
                    None
                };
                (analyse::game_for(&puuid, &m, tl.as_ref(), &app.dd), mates)
            }
        })
        .buffered(6)
        .collect()
        .await;
    // joueurs croises au moins 2 fois dans la meme equipe
    let mut duo: HashMap<String, (String, String, i64, i64)> = HashMap::new();
    for (_, mates) in &loaded {
        for (pu, n, t, w) in mates {
            let e = duo.entry(pu.clone()).or_insert((n.clone(), t.clone(), 0, 0));
            e.2 += 1;
            if *w { e.3 += 1; }
        }
    }
    let mut duo: Vec<(String, String, i64, i64)> = duo.into_values().filter(|x| x.2 >= 2).collect();
    duo.sort_by(|a, b| b.2.cmp(&a.2));
    let duo: Vec<Value> = duo.into_iter().take(5).map(|(n, t, g, w)| json!({ "name": n, "tag": t, "g": g, "w": w })).collect();
    let games: Vec<analyse::G> = loaded.into_iter().filter_map(|x| x.0).collect();
    let report = analyse::report(&games, &app.dd);
    let mut out = head.clone();
    out["duo"] = json!(duo);
    out["games"] = json!(games);
    out["report"] = report;
    out["pending"] = json!(pending);
    out["version"] = json!(*app.dd.version.read().unwrap());
    out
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

#[derive(Deserialize)]
struct PcQ {
    region: Option<String>,
    puuid: String,
    champ: Option<String>,
    mastery: Option<i64>,
}
/// Fiche d'un joueur de la partie en direct (facon Porofessor) : ses 15 dernieres classees Solo/Duo,
/// ses stats sur le champion joue, sa forme, son role principal et des etiquettes (« Bon CSer », « Série de défaites »...).
async fn pcard(State(app): St, Query(q): Query<PcQ>) -> Response {
    let region = platform(&q.region);
    mark_busy(&app);
    let rg = regional(&region);
    let reg = format!("{rg}.api.riotgames.com");
    if q.puuid.len() < 20 {
        return (StatusCode::BAD_REQUEST, Json(json!({ "error": i18n::t("joueur cache", "hidden player") }))).into_response();
    }
    let ids = match app.riot.get(&reg, &format!("/lol/match/v5/matches/by-puuid/{}/ids?start=0&count=15&queue=420", q.puuid), Some(Duration::from_secs(600))).await {
        Ok(v) => v.as_array().map(|a| a.iter().filter_map(|x| x.as_str().map(String::from)).collect::<Vec<_>>()).unwrap_or_default(),
        Err(e) => return err(e),
    };
    let ms: Vec<Option<matches::CMatch>> = stream::iter(ids.iter().cloned())
        .map(|id| {
            let app = app.clone();
            async move { app.store.game(&app.riot, rg, &id).await.ok() }
        })
        .buffered(3)
        .collect()
        .await;
    let gs: Vec<analyse::G> = ms.iter().flatten().filter_map(|m| analyse::game_for(&q.puuid, m, None, &app.dd)).collect();
    let n = gs.len() as f64;
    if gs.is_empty() {
        return Json(json!({ "n": 0, "tags": [] })).into_response();
    }
    let avg = |f: &dyn Fn(&analyse::G) -> f64| gs.iter().map(f).sum::<f64>() / n;
    let wins = gs.iter().filter(|g| g.win).count();
    let (k, d, a) = (avg(&|g| g.k as f64), avg(&|g| g.d as f64), avg(&|g| g.a as f64));
    let champ = q.champ.clone().unwrap_or_default().to_lowercase();
    let on: Vec<&analyse::G> = gs.iter().filter(|g| g.champ.to_lowercase() == champ).collect();
    let on_w = on.iter().filter(|g| g.win).count();
    let on_kda = if on.is_empty() { Value::Null } else { json!([on.iter().map(|g| g.k).sum::<i64>() as f64 / on.len() as f64, on.iter().map(|g| g.d).sum::<i64>() as f64 / on.len() as f64, on.iter().map(|g| g.a).sum::<i64>() as f64 / on.len() as f64]) };
    let mut roles: HashMap<String, usize> = HashMap::new();
    for g in &gs {
        if !g.pos.is_empty() {
            *roles.entry(g.pos.clone()).or_default() += 1;
        }
    }
    let main = roles.iter().max_by_key(|(_, c)| **c).map(|(r, c)| (r.clone(), *c));
    // serie en cours (parties de la plus recente a la plus ancienne)
    let first = gs[0].win;
    let streak = gs.iter().take_while(|g| g.win == first).count();
    let csm = avg(&|g| g.csm);
    let vpm = avg(&|g| g.vpm);
    let dsh = avg(&|g| g.dshare);
    let solo = avg(&|g| g.solo as f64);
    let gold = avg(&|g| g.gold as f64 / g.mins.max(1.0));
    let sup = main.as_ref().map(|m| m.0 == "UTILITY").unwrap_or(false);
    let mut tags: Vec<(&str, String)> = vec![]; // (good|bad|warn|info, texte)
    if streak >= 3 {
        // regles Riot : on met en avant les bonnes series, jamais les mauvaises
        if first {
            tags.push(("good", l!("{streak} victoires de suite", "{streak} wins in a row")));
        }
    }
    if !sup && csm >= 7.5 {
        tags.push(("good", i18n::t("Bon CSer", "Good CSer").into()));
    }
    if dsh >= 28.0 {
        tags.push(("good", i18n::t("Gros dégâts", "High damage").into()));
    }
    if vpm >= if sup { 2.6 } else { 1.3 } {
        tags.push(("good", i18n::t("Bonne vision", "Good vision").into()));
    }
    if solo >= 1.2 {
        tags.push(("good", i18n::t("Laner agressif", "Aggressive laner").into()));
    }
    if gold >= 520.0 {
        tags.push(("good", i18n::t("Millionnaire", "Gold machine").into()));
    }
    if on.len() as f64 >= n * 0.6 && on.len() >= 6 {
        tags.push(("info", format!("OTP {}", gs.iter().find(|g| g.champ.to_lowercase() == champ).map(|g| g.champ_name.clone()).unwrap_or_default())));
    } else if on.is_empty() && q.mastery.map(|m| m < 15000).unwrap_or(false) {
        tags.push(("warn", i18n::t("Nouveau sur ce champion", "New to this champion").into()));
    }
    if let Some((_, c)) = &main {
        if (*c as f64) < n * 0.45 {
            tags.push(("info", i18n::t("Rôle secondaire", "Off-role").into()));
        }
    }
    let wr = wins as f64 * 100.0 / n;
    let losing = streak >= 3 && !first;
    let winning = streak >= 3 && first;
    let _ = winning;
    if n >= 8.0 && wr >= 65.0 && !losing {
        tags.push(("good", i18n::t("En forme", "On form").into()));
    }
    Json(json!({
        "n": gs.len(), "w": wins, "kda": [k, d, a], "role": main.as_ref().map(|m| m.0.clone()), "role_n": main.map(|m| m.1),
        "champ": { "g": on.len(), "w": on_w, "kda": on_kda },
        "form": gs.iter().take(10).map(|g| g.win).collect::<Vec<_>>(),
        "csm": csm, "vpm": vpm, "dshare": dsh,
        "tags": tags.into_iter().map(|(c, t)| json!({ "c": c, "t": t })).collect::<Vec<_>>(),
    }))
    .into_response()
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
    mark_busy(&app);
    let plat = format!("{region}.api.riotgames.com");
    let want_local = q.local == Some(1);
    if want_local {
        if let Some(up) = &app.upstream {
            // appli : la partie est lue sur ce PC, le serveur ATMapp la retrouve par le Riot ID (spectateur)
            let Some(me) = local_game().await.and_then(|lg| lg["activePlayer"]["riotId"].as_str().map(String::from)) else {
                return Json(json!({ "live": false, "local": true, "name": i18n::t("Ce PC", "This PC"), "tag": "" })).into_response();
            };
            let url = format!("{up}/api/live?region={region}&id={}", urlencoding::encode(&me));
            let lang = axum::http::HeaderMap::from_iter([(axum::http::HeaderName::from_static("x-lang"), axum::http::HeaderValue::from_static(if i18n::en() { "en" } else { "fr" }))]);
            return forward(app.upstream_http(), axum::http::Method::GET, &url, &lang, Default::default()).await;
        }
    }
    let (name, tag, puuid, g) = if want_local {
        // "Ma partie (ce PC)"
        let Some(lg) = local_game().await else {
            return Json(json!({ "live": false, "local": true, "name": i18n::t("Ce PC", "This PC"), "tag": "" })).into_response();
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
                let rid = p["riotId"].as_str().unwrap_or(i18n::t("Joueur caché#", "Hidden player#")).to_string();
                let (n, t) = rid.rsplit_once('#').map(|(a, b)| (a.to_string(), b.to_string())).unwrap_or((rid.clone(), String::new()));
                json!({
                    "name": n, "tag": t, "team": p["teamId"], "me": pu == me_pu, "puuid": pu, "cid": cid,
                    "champ": c.as_ref().map(|c| c.id.clone()), "champ_name": c.as_ref().map(|c| c.name.clone()), "arch": c.as_ref().and_then(|c| c.tags.first().cloned()),
                    "spells": if p["spellNames"].is_array() { p["spellNames"].clone() } else { json!([app.dd.spell(p["spell1Id"].as_i64().unwrap_or(0)), app.dd.spell(p["spell2Id"].as_i64().unwrap_or(0))]) },
                    "ranks": rank_list(&lg),
                    "mastery": { "level": ms["championLevel"], "points": ms["championPoints"] },
                    // Perspicacite cosmique (rune visible de tous en jeu) : l'overlay de l'appli en tient compte
                    "cosmic": p["perks"]["perkIds"].as_array().map(|a| a.iter().any(|x| x.as_i64() == Some(8347))).unwrap_or(false),
                })
            }
        })
        .buffered(5)
        .collect()
        .await;
    let mode = match g["localMode"].as_str() {
        Some("CLASSIC") => i18n::t("Partie sur la Faille", "Summoner's Rift game"),
        Some("ARAM") => "ARAM",
        Some("CHERRY") => "Arena",
        Some("KIWI") => "ARAM Mayhem",
        Some("SWIFTPLAY") => "Swiftplay",
        Some("PRACTICETOOL") => i18n::t("Outil d'entraînement", "Practice Tool"),
        Some(_) => i18n::t("Partie", "Game"),
        None => match g["gameQueueConfigId"].as_i64().unwrap_or(0) {
        420 => i18n::t("Classée Solo/Duo", "Ranked Solo/Duo"),
        440 => i18n::t("Classée Flex", "Ranked Flex"),
        400 | 430 | 490 => i18n::t("Normale", "Normal"),
        450 => "ARAM",
        1700 | 1710 => "Arena",
        _ => i18n::t("Partie", "Game"),
        },
    };
    Json(json!({ "live": true, "local": g["localMode"].is_string(), "name": acc["gameName"], "tag": acc["tagLine"], "mode": mode, "length": g["gameLength"], "players": players, "region": region,
        "bans": g["bannedChampions"].as_array().map(|a| a.iter().filter_map(|b| { let c = app.dd.champ_by_key(b["championId"].as_i64()?)?; Some(json!({ "team": b["teamId"], "champ": c.id })) }).collect::<Vec<_>>()).unwrap_or_default() })).into_response()
}

async fn ward_img(State(app): St, Path(id): Path<String>) -> Response {
    let id: i64 = id.trim_end_matches(".png").parse().unwrap_or(0);
    match app.dd.ward_img(id).await {
        Some(b) => ([(header::CONTENT_TYPE, "image/png"), (header::CACHE_CONTROL, "public, max-age=604800")], b).into_response(),
        None => StatusCode::NOT_FOUND.into_response(),
    }
}

#[derive(Deserialize)]
struct PfQ {
    start: Option<u8>,
}
/// Avancement du telechargement de toutes les images ; ?start=1 le lance
async fn prefetch(State(app): St, Query(q): Query<PfQ>) -> Json<Value> {
    use std::sync::atomic::Ordering::Relaxed;
    if q.start == Some(1) && !app.riot.demo && !app.pf_run.swap(true, Relaxed) {
        let a = app.clone();
        tokio::spawn(async move {
            a.dd.prefetch_all(&a.pf_done, &a.pf_total).await;
            a.pf_run.store(false, Relaxed);
        });
    }
    Json(json!({ "running": app.pf_run.load(Relaxed), "done": app.pf_done.load(Relaxed), "total": app.pf_total.load(Relaxed) }))
}

async fn skin_img(State(app): St, Path((kind, cid, sid)): Path<(String, i64, String)>) -> Response {
    let sid: i64 = sid.trim_end_matches(".jpg").parse().unwrap_or(0);
    let kind = if kind == "tile" { "tile" } else { "splash" };
    match app.dd.skin_img(kind, cid, sid).await {
        Some(b) => ([(header::CONTENT_TYPE, "image/jpeg"), (header::CACHE_CONTROL, "public, max-age=604800")], b).into_response(),
        None => StatusCode::NOT_FOUND.into_response(),
    }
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
    /// vide = Emeraude et plus, "tous", ou un groupe de rangs (tierlist)
    rank: Option<String>,
    /// vide = patch par defaut, sinon un patch collecte (16.23...) ou "cumul" (ancien agregat)
    patch: Option<String>,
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
    let v = app.tier.tierlist_at(mode_of(&q.mode), q.rank.as_deref(), q.patch.as_deref(), &app.dd);
    Json((*v).clone()).into_response()
}
/// Build d'un champion (runes, sorts, competences, objets, matchups / augments)
async fn champion(State(app): St, Query(q): Query<TQ>) -> Response {
    let key = q.key.clone().unwrap_or_default();
    match app.tier.champion_at(&key, mode_of(&q.mode), q.role.as_deref(), q.patch.as_deref(), q.rank.as_deref(), &app.dd) {
        Some(v) => Json(v).into_response(),
        None => (StatusCode::NOT_FOUND, Json(json!({ "error": i18n::t("Pas assez de parties sur ce champion pour ce mode et ce patch.", "Not enough games on this champion for this mode and patch.") }))).into_response(),
    }
}

/// OTP du champion (one-tricks EUW, leur build et leurs dernieres parties)
async fn otp(State(app): St, Query(q): Query<TQ>) -> Json<Value> {
    Json(app.tier.otp(&q.key.unwrap_or_default(), &app.dd))
}

#[derive(Deserialize)]
struct SplashQ {
    /// present : un skin au hasard (banniere), jamais garde en cache
    random: Option<String>,
    /// version Data Dragon de l'adresse : egale a la version courante = image immuable, gardee un an
    v: Option<String>,
}
/// Splash art du skin de base (cartes, tuiles, en-tetes : stable, gardee en cache), ou d'un skin au hasard
/// avec ?random=1 (banniere). Le nom du skin est dans l'en-tete x-skin.
async fn splash(State(app): St, Path(champ): Path<String>, Query(q): Query<SplashQ>) -> Response {
    let res = if q.random.is_some() {
        // un splash deja enregistre s'affiche tout de suite ; un autre skin se telecharge pour la prochaine fois
        match app.dd.splash_cached(&champ).await {
            Some(x) => {
                let (a2, c2) = (app.clone(), champ.clone());
                tokio::spawn(async move { a2.dd.splash_warm(&c2).await });
                Some(x)
            }
            None => app.dd.splash(&champ).await,
        }
    } else {
        app.dd.splash_base(&champ).await
    };
    let cache = if q.random.is_some() {
        "no-store"
    } else if q.v.as_deref() == Some(app.dd.version.read().unwrap().as_str()) {
        "public, max-age=31536000, immutable"
    } else {
        "public, max-age=86400"
    };
    match res {
        Some((b, name)) => (
            [(header::CONTENT_TYPE, "image/jpeg".to_string()), (header::CACHE_CONTROL, cache.to_string()), (header::HeaderName::from_static("x-skin"), urlencoding::encode(&name).into_owned())],
            b,
        )
            .into_response(),
        None => StatusCode::NOT_FOUND.into_response(),
    }
}

/// Nom et description courte de chaque rune (infobulles) : { "8010": { "n": "Conquérant", "d": "…" } }
async fn runes_info(State(app): St) -> Response {
    let m: serde_json::Map<String, Value> = app.dd.rune_list().into_iter().map(|(id, n, d)| (id.to_string(), json!({ "n": n, "d": d }))).collect();
    ([(header::CACHE_CONTROL, "public, max-age=3600")], Json(Value::Object(m))).into_response()
}
/// Portrait vertical du champion (art de l'ecran de chargement, champion centre) : cartes de matchups.
async fn loading_art(State(app): St, Path(champ): Path<String>) -> Response {
    match app.dd.loading_base(&champ).await {
        Some((b, _)) => ([(header::CONTENT_TYPE, "image/jpeg".to_string()), (header::CACHE_CONTROL, "public, max-age=31536000, immutable".to_string())], b).into_response(),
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

/// Appli distribuee : statistiques compactes pour l'overlay (une lecture par lancement puis toutes les 30 min)
async fn app_pack(State(app): St) -> Response {
    let a = app.clone();
    match tokio::task::spawn_blocking(move || a.tier.app_pack()).await {
        Ok(v) => ([(header::CONTENT_TYPE, "application/json"), (header::CACHE_CONTROL, "public, max-age=600")], (*v).clone()).into_response(),
        Err(_) => StatusCode::INTERNAL_SERVER_ERROR.into_response(),
    }
}
async fn status(State(app): St, h: axum::http::HeaderMap) -> Json<Value> {
    // « key » sert au bandeau qui dit de lancer cle-riot.bat : pour ce PC seulement, jamais pour un visiteur
    Json(json!({ "demo": app.riot.demo, "key": app.riot.demo || is_public(&h) || !app.riot.key().is_empty(), "version": *app.dd.version.read().unwrap(), "regions": PLATFORMS, "modes": app.tier.modes_info(), "scope": app.tier.scope() }))
}

/// Dossier des donnees de l'appli (stats collectees) : ATM App/donnees, ou site/donnees
fn data_dir(base: &std::path::Path) -> PathBuf {
    let shared = base.join("..").join("donnees");
    if shared.join("stats.json").exists() { shared } else { base.join("donnees") }
}

pub(crate) fn base_dir() -> PathBuf {
    // le dossier "site" : a cote de l'exe (copie) ou celui du projet (compilation sur ce PC)
    // (site\target\release\atm-site.exe, ou deps\ pour les tests : on remonte jusqu'a trouver web\). Aucun chemin
    // de compilation dans l'exe : l'appli distribuee ne doit contenir aucun chemin du PC d'Edwin.
    let exe = std::env::current_exe().ok().and_then(|p| p.parent().map(|x| x.to_path_buf()));
    exe.as_ref()
        .and_then(|d| d.ancestors().take(4).find(|a| a.join("web").is_dir()).map(|a| a.to_path_buf()))
        .or_else(|| std::env::current_dir().ok())
        .unwrap_or_else(|| PathBuf::from("."))
}

/// Options du serveur (le site seul, ou integre dans ATM App).
pub struct Opts {
    pub port: u16,
    pub demo: bool,
    pub open_browser: bool,
    pub quiet: bool,
    /// Appli distribuee : adresse du serveur ATMapp (ex. https://atmapp.lol). Tout est relaye vers lui sauf ce qui
    /// est propre au PC (enregistrements, reglages, partie locale) ; aucune cle Riot n'est lue sur ce PC.
    pub upstream: Option<String>,
    /// Appli : dossier de donnees de l'appli (%APPDATA%\ATM App) pour config.json (/api/prefs), cache et fichiers
    /// du serveur integre. None : le dossier du site (base_dir) et ses donnees.
    pub dir: Option<PathBuf>,
}

/// Lance le serveur ATM. Rend la main quand il s'arrete (ou tout de suite si le port est deja pris).
pub async fn serve(o: Opts) -> bool {
    let (demo, port) = (o.demo, o.port);
    let (base, data) = match &o.dir {
        Some(d) => (d.clone(), d.clone()),
        None => {
            let b = base_dir();
            let d = data_dir(&b);
            (b, d)
        }
    };
    let _ = std::fs::create_dir_all(base.join("cache"));
    let cache = base.join("cache");
    #[cfg(feature = "keyfile")]
    let keys = if o.upstream.is_some() { vec![] } else { vec![base.join("..").join("donnees").join("riotkey.txt"), base.join("riotkey.txt")] };
    #[cfg(not(feature = "keyfile"))]
    let keys: Vec<PathBuf> = vec![];
    let app = Arc::new(App {
        web: base.join("web"),
        riot: Riot::new(keys, demo),
        dd: ddragon::Dd::new(cache.clone()),
        store: matches::Store::new(cache.clone()),
        tier: tier::Tier::new(data.clone(), cache.clone()),
        players: players::Players::new(cache.clone(), data.join("stats.json")),
        details: detail::Details::new(cache.clone()),
        pros: pros::Pros::new(cache.clone()),
        busy: data.join("site-busy"),
        fresh: Mutex::new(HashMap::new()),
        profiles: Mutex::new(HashMap::new()),
        pcache: cache.join("profils"),
        hist: Mutex::new(HashMap::new()),
        videos: videos::Videos::new(cache.clone(), data.clone()),
        pf_run: Default::default(),
        pf_done: Default::default(),
        pf_total: Default::default(),
        upstream: o.upstream.clone(),
    });
    app.dd.load_local();
    // appli (upstream) : aucune tache de fond, rien ne part vers Riot depuis le PC du joueur
    if o.upstream.is_none() {
        {
            // stats.json (reecrit par Collector toutes les 30 a 60 s) relu en arriere-plan, tierlists recalculees
            // tout de suite : aucune page n'attend la lecture du fichier
            app.tier.inline_reload.store(false, std::sync::atomic::Ordering::Relaxed);
            let app = app.clone();
            tokio::spawn(async move {
                loop {
                    let a = app.clone();
                    let _ = tokio::task::spawn_blocking(move || {
                        a.tier.reload();
                        if let Some(p) = a.tier.first_patch() {
                            seo::set_first_patch(&p);
                        }
                        for m in ["ranked", "aram", "arena", "mayhem"] {
                            a.tier.tierlist(m, None, &a.dd);
                        }
                    })
                    .await;
                    tokio::time::sleep(Duration::from_secs(30)).await;
                }
            });
        }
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
                    app.tier.fetch_aug_en().await;
                    tokio::time::sleep(Duration::from_secs(6 * 3600)).await;
                }
            });
        }
        if !demo {
            // changements des patchs (Data Dragon) : les comparaisons manquantes, au demarrage puis toutes les 6 h
            let app = app.clone();
            tokio::spawn(async move {
                loop {
                    patch::backfill(&app.dd, patch::KEEP).await;
                    // notes officielles de Riot des patchs gardes (une lecture par patch, robots.txt verifie)
                    let ps: Vec<(String, String)> = patch::all(app.dd.cache_dir()).into_iter().map(|d| (d.patch, d.to)).collect();
                    notes::fetch_missing(&app.dd, &ps).await;
                    tokio::time::sleep(Duration::from_secs(6 * 3600)).await;
                }
            });
        }
        // winrate par rang des champions : calcule une fois au demarrage (pages de champion identiques des la 1re visite)
        {
            let app = app.clone();
            std::thread::spawn(move || seo::champion::warm_ranks(&app));
        }
        // classement de l'accueil : lu au demarrage
        seo::warm_home(&app);
        if !demo {
            // videos de Challengers : toutes les videos des chaines choisies, relues toutes les 6 h
            let app2 = app.clone();
            let app = app.clone();
            tokio::spawn(async move {
                tokio::time::sleep(Duration::from_secs(20)).await;
                loop {
                    app.videos.refresh(app.dd.champ_names()).await;
                    tokio::time::sleep(Duration::from_secs(6 * 3600)).await;
                }
            });
            // descriptions des videos (joueur, rang) en continu : ces joueurs passent ensuite dans Collector
            let pf = data.join("joueurs-videos.json");
            // 1 lecture a la fois (priorite : les videos donnent les meilleurs joueurs du monde)
            for k in 0..1usize {
                let (a, f) = (app2.clone(), pf.clone());
                tokio::spawn(async move {
                    tokio::time::sleep(Duration::from_secs(60 + k as u64 * 4)).await;
                    a.videos.descriptions(f, k).await;
                });
            }
        }
        if !demo {
            // classement EUW pret avant la premiere visite
            let app = app.clone();
            tokio::spawn(async move {
                tokio::time::sleep(Duration::from_secs(5)).await;
                if let Ok(v) = ladder_v(&app, "euw1", "RANKED_SOLO_5x5").await {
                    swr_put("ladder|euw1|RANKED_SOLO_5x5", v);
                }
                // KR et NA pour les onglets du top 5 de l'accueil (lecture basse priorite)
                for r in ["kr", "na1"] {
                    tokio::time::sleep(Duration::from_secs(20)).await;
                    if let Ok(v) = ladder_v(&app, r, "RANKED_SOLO_5x5").await {
                        swr_put(&format!("ladder|{r}|RANKED_SOLO_5x5"), v);
                    }
                }
                // page /ladder (seuils Challenger EUW lus chez Riot) : rendue toutes les 5 min pour que les
                // robots aient toujours les chiffres sans attendre la cle
                let c = reqwest::Client::new();
                loop {
                    let _ = c.get(format!("http://127.0.0.1:{port}/ladder")).send().await;
                    tokio::time::sleep(Duration::from_secs(300)).await;
                }
            });
        }
    }
    let web = base.join("web");
    let router = Router::new()
        .route("/api/status", get(status))
        .route("/api/profile", get(profile))
        .route("/api/live", get(live))
        .route("/api/tierlist", get(tierlist))
        .route("/api/search", get(search))
        .route("/api/champion", get(champion))
        .route("/api/otp", get(otp))
        .route("/api/img/:kind/:file", get(image))
        .route("/api/splash/:champ", get(splash))
        .route("/api/loading/:champ", get(loading_art))
        .route("/api/runes", get(runes_info))
        .route("/api/match/:id", get(match_detail))
        .route("/api/ranks", get(ranks))
        .route("/api/ladder", get(ladder))
        .route("/api/dd", get(dd_names))
        .route("/api/watch", get(watch))
        .route("/api/pros", get(pros_list))
        .route("/api/pros/logo", get(pros_logo))
        .route("/api/studio", get(studio))
        .route("/api/matchup", get(matchup))
        .route("/api/matchup2", get(matchup2))
        .route("/api/recordings", get(recordings))
        .route("/api/rec-analyse", get(rec_analyse))
        .route("/api/history", get(history))
        .route("/api/videos", get(videos_list))
        .route("/api/videos/refresh", get(videos_refresh))
        .route("/api/pcard", get(pcard))
        .route("/api/recent", get(recent))
        .route("/api/skin/:kind/:cid/:sid", get(skin_img))
        .route("/api/ward/:id", get(ward_img))
        .route("/api/prefetch", get(prefetch))
        .route("/api/prefs", get(prefs_get).post(prefs_set))
        .route("/api/app/pack", get(app_pack))
        // pages lisibles par les moteurs de recherche (titre, description et tout le contenu sans JavaScript)
        .route("/", get(seo::home))
        .route("/champion/:key", get(seo::champion))
        .route("/champion/:key/counters", get(seo::counters))
        .route("/champion/:key/:mode", get(seo::champion))
        .route("/champion/:key/:mode/:role", get(seo::champion))
        .route("/tierlist", get(seo::tierlist))
        .route("/tierlist/:mode", get(seo::tierlist))
        .route("/tierlist/:mode/:role", get(seo::tierlist))
        .route("/matchup/:pair/:role", get(seo::matchup_page))
        .route("/matchup/:pair", get(seo::matchup_norole))
        .route("/matchups/:a/:b", get(seo::matchup_old))
        .route("/matchups", get(seo::matchups_hub))
        .route("/patch", get(seo::patch_hub))
        .route("/patch/:n", get(seo::patch_page))
        .route("/api/patch/latest", get(seo::patch_latest))
        .route("/ladder", get(seo::ladder))
        .route("/studio", get(seo::studio))
        .route("/pros", get(seo::pros))
        .route("/conditions", get(seo::legal))
        .route("/confidentialite", get(seo::legal))
        .route("/a-propos", get(seo::about))
        .route("/contact", get(seo::contact))
        .route("/mentions-legales", get(seo::mentions))
        .route("/robots.txt", get(seo::robots))
        .route("/site.css", get(site_css))
        .route("/favicon.ico", get(favicon_ico))
        .route("/sitemap.xml", get(seo::sitemap))
        .route("/sitemap-images.xml", get(seo::sitemap_images))
        .nest_service("/rec", tower_http::services::ServeDir::new(rec_dir()))
        .fallback_service(tower_http::services::ServeDir::new(&web).fallback(get(seo::spa).with_state(app.clone())))
        .layer(axum::middleware::from_fn_with_state(app.clone(), ssr_cache))
        // pages de l'interface : toujours la derniere version (WebView2 garderait l'ancienne en cache)
        .layer(tower_http::set_header::SetResponseHeaderLayer::if_not_present(axum::http::header::CACHE_CONTROL, axum::http::HeaderValue::from_static("no-cache")))
        .layer(axum::middleware::from_fn_with_state(app.clone(), site_headers))
        .layer(tower_http::compression::CompressionLayer::new())
        .layer(axum::middleware::from_fn(public_guard))
        .layer(axum::middleware::from_fn(rate_limit))
        .with_state(app.clone());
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
    // langue : un routeur exterieur ramene /fr/... a /... AVANT le routage (un middleware du routeur passe apres)
    let router = Router::new().fallback_service(router).layer(axum::middleware::from_fn(lang));
    // appli : relais vers le serveur ATMapp, avant tout le reste (le serveur gere lui-meme langue et en-tetes)
    let router = router.layer(axum::middleware::from_fn_with_state(app, proxy));
    let _ = axum::serve(listener, router.into_make_service_with_connect_info::<std::net::SocketAddr>()).await;
    true
}

/// Limite par adresse IP sur /api/* : 60 requetes de reserve, rendues au rythme d'une par seconde (60/min en continu).
/// Les images et les donnees fixes (icones, Data Dragon) n'y comptent pas. En ligne, l'adresse vient de
/// CF-Connecting-IP (cloudflared ecoute en local, donc l'adresse de connexion est toujours 127.0.0.1).
const RL_BURST: f64 = 60.0;
const RL_PER_S: f64 = 1.0;
fn rl_exempt(p: &str) -> bool {
    !p.starts_with("/api/")
        || ["/api/img/", "/api/splash/", "/api/loading/", "/api/skin/", "/api/ward/", "/api/pros/logo", "/api/dd", "/api/status", "/api/runes", "/api/patch/"].iter().any(|x| p.starts_with(x))
}
/// Prend un jeton pour `ip` ; Err(secondes avant le prochain jeton) si la reserve est vide.
fn rl_take(map: &mut HashMap<String, (f64, Instant)>, ip: &str, now: Instant) -> Result<(), u64> {
    if map.len() > 20_000 {
        map.retain(|_, (_, t)| now.duration_since(*t) < Duration::from_secs(120)); // adresses parties depuis 2 min : reserve pleine
    }
    let (tok, at) = map.entry(ip.to_string()).or_insert((RL_BURST, now));
    *tok = (*tok + now.duration_since(*at).as_secs_f64() * RL_PER_S).min(RL_BURST);
    *at = now;
    if *tok >= 1.0 {
        *tok -= 1.0;
        Ok(())
    } else {
        Err(((1.0 - *tok) / RL_PER_S).ceil() as u64)
    }
}
async fn rate_limit(req: axum::extract::Request, next: axum::middleware::Next) -> Response {
    if rl_exempt(req.uri().path()) {
        return next.run(req).await;
    }
    static M: std::sync::OnceLock<Mutex<HashMap<String, (f64, Instant)>>> = std::sync::OnceLock::new();
    let ip = req
        .headers()
        .get("cf-connecting-ip")
        .and_then(|v| v.to_str().ok())
        .map(|s| s.trim().to_string())
        .or_else(|| req.extensions().get::<axum::extract::ConnectInfo<std::net::SocketAddr>>().map(|c| c.0.ip().to_string()))
        .unwrap_or_default();
    let r = rl_take(&mut M.get_or_init(Default::default).lock().unwrap(), &ip, Instant::now());
    match r {
        Ok(()) => next.run(req).await,
        Err(s) => (
            StatusCode::TOO_MANY_REQUESTS,
            [(header::RETRY_AFTER, s.to_string())],
            Json(json!({ "error": l!("Trop de requêtes : réessaie dans {s} s.", "Too many requests: try again in {s}s."), "retry": s })),
        )
            .into_response(),
    }
}

/// Appli : relaie la requete vers le serveur ATMapp, sauf ce qui est propre a ce PC (servi ici, sans cle Riot).
async fn proxy(State(app): St, req: axum::extract::Request, next: axum::middleware::Next) -> Response {
    let Some(up) = app.upstream.clone() else { return next.run(req).await };
    let p = req.uri().path();
    let local = p == "/rec" || p.starts_with("/rec/") || p.starts_with("/api/recordings") || p.starts_with("/api/prefs") || p.starts_with("/api/prefetch")
        || (p == "/api/live" && req.uri().query().unwrap_or("").split('&').any(|kv| kv == "local=1"));
    if local {
        return next.run(req).await;
    }
    let (parts, body) = req.into_parts();
    let Ok(body) = axum::body::to_bytes(body, 1 << 20).await else { return StatusCode::PAYLOAD_TOO_LARGE.into_response() };
    let url = format!("{up}{}", parts.uri.path_and_query().map(|x| x.as_str()).unwrap_or("/"));
    forward(app.upstream_http(), parts.method, &url, &parts.headers, body).await
}
async fn forward(c: &reqwest::Client, method: axum::http::Method, url: &str, headers: &axum::http::HeaderMap, body: axum::body::Bytes) -> Response {
    const HOP: [&str; 5] = ["host", "connection", "content-length", "transfer-encoding", "keep-alive"];
    let mut rb = c.request(method, url).body(body);
    for (k, v) in headers {
        if !HOP.contains(&k.as_str()) {
            rb = rb.header(k, v);
        }
    }
    match rb.send().await {
        Ok(r) => {
            let mut out = axum::http::Response::builder().status(r.status());
            for (k, v) in r.headers() {
                if !HOP.contains(&k.as_str()) {
                    out = out.header(k, v);
                }
            }
            match r.bytes().await {
                Ok(b) => out.body(axum::body::Body::from(b)).unwrap_or_else(|_| StatusCode::BAD_GATEWAY.into_response()),
                Err(_) => StatusCode::BAD_GATEWAY.into_response(),
            }
        }
        Err(_) => (StatusCode::BAD_GATEWAY, Json(json!({ "error": i18n::t("Serveur ATMapp injoignable : vérifie ta connexion.", "Can't reach the ATMapp server: check your connection.") }))).into_response(),
    }
}
impl App {
    fn upstream_http(&self) -> &'static reqwest::Client {
        static C: std::sync::OnceLock<reqwest::Client> = std::sync::OnceLock::new();
        // pas de redirection suivie : la page (ou le webview) la suit elle-meme ; delai long, le serveur attend la cle Riot
        C.get_or_init(|| reqwest::Client::builder().timeout(Duration::from_secs(180)).redirect(reqwest::redirect::Policy::none()).build().expect("client http"))
    }
}

#[derive(Deserialize)]
struct RecentQ {
    region: Option<String>,
    puuid: Option<String>,
    id: Option<String>,
    queue: Option<i64>,
    count: Option<usize>,
    /// 1 : nom et #tag du joueur aussi (recherche par puuid)
    name: Option<u8>,
}
/// Dernieres parties d'un joueur, reduites (format du cache des parties) : sert a l'overlay de l'appli, qui
/// calcule lui-meme ses statistiques sans cle Riot. `id` (Nom#TAG) ou `puuid` ; `queue` optionnelle ; 1 a 20 parties.
async fn recent(State(app): St, Query(q): Query<RecentQ>) -> Response {
    let region = platform(&q.region);
    mark_busy(&app);
    let rg = regional(&region);
    let (puuid, name) = match (&q.id, &q.puuid) {
        (Some(id), _) => match account(&app, &region, id).await {
            Ok(a) => (a["puuid"].as_str().unwrap_or("").to_string(), json!({ "gameName": a["gameName"], "tagLine": a["tagLine"] })),
            Err(r) => return r,
        },
        (None, Some(pu)) if (20..100).contains(&pu.len()) && pu.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_') => {
            let n = if q.name == Some(1) {
                let a = app.riot.get(&format!("{rg}.api.riotgames.com"), &format!("/riot/account/v1/accounts/by-puuid/{pu}"), Some(Duration::from_secs(3600))).await.unwrap_or(Value::Null);
                json!({ "gameName": a["gameName"], "tagLine": a["tagLine"] })
            } else {
                json!({})
            };
            (pu.clone(), n)
        }
        _ => return bad(i18n::t("Joueur manquant.", "Missing player.")),
    };
    let count = q.count.unwrap_or(10).clamp(1, 20);
    let queue = q.queue.filter(|x| (0..10_000).contains(x)).map(|x| format!("&queue={x}")).unwrap_or_default();
    let ids: Vec<String> = match app.riot.get(&format!("{rg}.api.riotgames.com"), &format!("/lol/match/v5/matches/by-puuid/{puuid}/ids?start=0&count={count}{queue}"), Some(Duration::from_secs(60))).await {
        Ok(v) => v.as_array().map(|a| a.iter().filter_map(|x| x.as_str().map(String::from)).collect()).unwrap_or_default(),
        Err(e) => return err(e),
    };
    let ms: Vec<matches::CMatch> = stream::iter(ids.iter().cloned())
        .map(|id| {
            let app = app.clone();
            async move { app.store.game(&app.riot, rg, &id).await.ok() }
        })
        .buffered(3)
        .filter_map(|m| async move { m })
        .collect()
        .await;
    let mut v = json!({ "puuid": puuid, "ids": ids, "matches": ms });
    if let (Some(o), Some(n)) = (v.as_object_mut(), name.as_object()) {
        o.extend(n.clone());
    }
    Json(v).into_response()
}

#[cfg(test)]
mod rl_tests {
    use super::*;
    #[test]
    fn bucket_60_then_1_per_s() {
        let mut m = HashMap::new();
        let t0 = Instant::now();
        for _ in 0..60 {
            assert!(rl_take(&mut m, "1.2.3.4", t0).is_ok());
        }
        assert_eq!(rl_take(&mut m, "1.2.3.4", t0), Err(1));
        assert!(rl_take(&mut m, "5.6.7.8", t0).is_ok(), "une autre adresse a sa propre reserve");
        assert!(rl_take(&mut m, "1.2.3.4", t0 + Duration::from_millis(1100)).is_ok());
        assert!(rl_exempt("/api/img/champion/Ahri.png") && rl_exempt("/tierlist") && !rl_exempt("/api/profile") && !rl_exempt("/api/recent"));
    }
}

#[derive(Deserialize)]
struct WQ {
    region: Option<String>,
    /// 1 : joueurs 21 a 50 du classement (bouton « Voir plus »)
    more: Option<u8>,
}
/// « Regarder » : parties en cours des meilleurs joueurs de la region (Challenger / GM), comme l'onglet de DPM.
/// Les 20 premiers du classement sont verifies (une requete chacun, gardee 2 min) ; les parties trouvees sont completees.
/// « Voir plus » (more=1) verifie les 30 suivants seulement sur demande : requetes de basse priorite, gardees 5 min.
async fn watch(State(app): St, Query(q): Query<WQ>) -> Response {
    let region = platform(&q.region);
    let more = q.more == Some(1);
    let (key, ttl, range) = if more { (format!("watch|{region}|more"), 300, 20..50) } else { (format!("watch|{region}"), 120, 0..20) };
    let (hit, stale) = swr_get(&key, Duration::from_secs(ttl));
    if stale {
        let (app, region, key, range) = (app.clone(), region.clone(), key.clone(), range.clone());
        tokio::spawn(async move { swr_put(&key, watch_v(&app, &region, range, ttl).await) });
    }
    if let Some(v) = hit {
        return Json(v).into_response();
    }
    let v = watch_v(&app, &region, range, ttl).await;
    swr_put(&key, v.clone());
    Json(v).into_response()
}
async fn watch_v(app: &Arc<App>, region: &str, range: std::ops::Range<usize>, spec_ttl: u64) -> Value {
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
    let total = top.len();
    top = top.into_iter().skip(range.start).take(range.len()).collect();
    let lp_of: HashMap<String, (String, i64)> = top.iter().map(|(p, t, l)| (p.clone(), (t.clone(), *l))).collect();
    let found: Vec<Value> = stream::iter(top.clone())
        .map(|(pu, _, _)| {
            let app = app.clone();
            let plat = plat.clone();
            async move { app.riot.get_low(&plat, &format!("/lol/spectator/v5/active-games/by-summoner/{pu}"), Some(Duration::from_secs(spec_ttl))).await.ok() }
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
    json!({ "region": region, "games": games, "checked": top.len(), "more": range.end < total })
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
struct RecQ {
    region: Option<String>,
    id: String,
    /// debut et fin de la video (ms depuis 1970)
    start: i64,
    end: i64,
}
/// Analyse d'une video : retrouve la partie (chronologie Riot) jouee pendant l'enregistrement et l'analyse.
async fn rec_analyse(State(app): St, Query(q): Query<RecQ>) -> Response {
    let region = platform(&q.region);
    mark_busy(&app);
    let acc = match account(&app, &region, &q.id).await {
        Ok(a) => a,
        Err(r) => return r,
    };
    let puuid = acc["puuid"].as_str().unwrap_or("").to_string();
    let host = format!("{}.api.riotgames.com", regional(&region));
    let dir = app.busy.with_file_name("parties-video");
    let _ = std::fs::create_dir_all(&dir);
    let ids = match app.riot.get(&host, &format!("/lol/match/v5/matches/by-puuid/{puuid}/ids?startTime={}&endTime={}&count=10", q.start / 1000 - 1800, q.end / 1000 + 900), Some(Duration::from_secs(300))).await {
        Ok(v) => v,
        Err(e) => return err(e),
    };
    // la partie dont le debut tombe pendant la video (au plus pres du debut de l'enregistrement)
    let mut best: Option<(i64, String, Value)> = None;
    for id in ids.as_array().cloned().unwrap_or_default().iter().filter_map(|x| x.as_str().map(String::from)) {
        let f = dir.join(format!("{id}.m.json"));
        let m = match std::fs::read_to_string(&f).ok().and_then(|s| serde_json::from_str::<Value>(&s).ok()) {
            Some(m) => m,
            None => match app.riot.get(&host, &format!("/lol/match/v5/matches/{id}"), None).await {
                Ok(m) => {
                    let _ = std::fs::write(&f, m.to_string());
                    m
                }
                Err(_) => continue,
            },
        };
        let gs = m["info"]["gameStartTimestamp"].as_i64().unwrap_or(0);
        if gs < q.start - 15 * 60000 || gs > q.end {
            continue;
        }
        let d = (gs - q.start).abs();
        if best.as_ref().map(|b| d < b.0).unwrap_or(true) {
            best = Some((d, id, m));
        }
    }
    let Some((_, id, m)) = best else {
        return (StatusCode::NOT_FOUND, Json(json!({ "error": i18n::t("Aucune partie de ton compte ne correspond à cette vidéo (partie personnalisée, entraînement ou autre compte ?).", "No game on your account matches this video (custom game, Practice Tool or another account?).") }))).into_response();
    };
    let tf = dir.join(format!("{id}.t.json"));
    let t = match std::fs::read_to_string(&tf).ok().and_then(|s| serde_json::from_str::<Value>(&s).ok()) {
        Some(t) => t,
        None => match app.riot.get(&host, &format!("/lol/match/v5/matches/{id}/timeline"), None).await {
            Ok(t) => {
                let _ = std::fs::write(&tf, t.to_string());
                t
            }
            Err(e) => return err(e),
        },
    };
    // builds de reference pour ce matchup (one-tricks et Challengers)
    let me = m["info"]["participants"].as_array().and_then(|a| a.iter().find(|p| p["puuid"].as_str() == Some(&puuid)).cloned()).unwrap_or(Value::Null);
    let pos = me["teamPosition"].as_str().unwrap_or("");
    let opp = m["info"]["participants"].as_array().and_then(|a| a.iter().find(|p| p["teamId"] != me["teamId"] && !pos.is_empty() && p["teamPosition"] == pos).cloned());
    let refs = match opp {
        Some(o) => app.tier.matchup2(me["championName"].as_str().unwrap_or(""), o["championName"].as_str().unwrap_or(""), &app.dd),
        None => Value::Null,
    };
    let mut v = coach::analyse(&m, &t, &puuid, &app.dd, &refs);
    if let Some(o) = v.as_object_mut() {
        // seconde de la video = temps de jeu + decalage
        let gs = m["info"]["gameStartTimestamp"].as_i64().unwrap_or(q.start);
        o.insert("offset".into(), json!(((gs - q.start) as f64 / 1000.0).round()));
    }
    Json(v).into_response()
}

#[derive(Deserialize)]
struct MuQ {
    a: String,
    b: String,
    role: Option<String>,
    patch: Option<String>,
    rank: Option<String>,
}
async fn matchup(State(app): St, Query(q): Query<MuQ>) -> Json<Value> {
    Json(app.tier.matchup(&q.a, &q.b))
}
/// Face-a-face complet + videos de ce matchup (dans les deux sens)
async fn matchup2(State(app): St, Query(q): Query<MuQ>) -> Json<Value> {
    let mut v = app.tier.matchup2_at(&q.a, &q.b, q.role.as_deref().filter(|r| tier::ROLES.contains(r)), q.patch.as_deref(), q.rank.as_deref(), &app.dd);
    if let Some(o) = v.as_object_mut() {
        let (a, b) = (o["a"].as_str().unwrap_or("").to_string(), o["b"].as_str().unwrap_or("").to_string());
        let eq = |x: &Value, y: &str| x.as_str().map(|s| s.eq_ignore_ascii_case(y)).unwrap_or(false);
        let all = app.videos.query(Some(&a), Some(&b), 400);
        let mine: Vec<Value> = all.iter().filter(|x| eq(&x["champ"], &a) && eq(&x["vs"], &b)).take(8).cloned().collect();
        let his: Vec<Value> = all.iter().filter(|x| eq(&x["champ"], &b) && eq(&x["vs"], &a)).take(4).cloned().collect();
        o.insert("videos".into(), json!(mine));
        o.insert("videosHim".into(), json!(his));
    }
    Json(v)
}

async fn studio(State(app): St) -> Json<Value> {
    // calcul lourd (~0,5 s) : garde 5 minutes, recalcule en arriere-plan
    static C: std::sync::OnceLock<Mutex<Option<(Instant, Value)>>> = std::sync::OnceLock::new();
    let c = C.get_or_init(|| Mutex::new(None));
    let old = c.lock().unwrap().clone();
    if let Some((t, v)) = old {
        if t.elapsed() > Duration::from_secs(300) {
            *c.lock().unwrap() = Some((Instant::now(), v.clone()));
            let a2 = app.clone();
            tokio::task::spawn_blocking(move || { let v2 = a2.tier.studio(&a2.dd); *c.lock().unwrap() = Some((Instant::now(), v2)); });
        }
        return Json(v);
    }
    let a2 = app.clone();
    let v = tokio::task::spawn_blocking(move || a2.tier.studio(&a2.dd)).await.unwrap_or(Value::Null);
    *c.lock().unwrap() = Some((Instant::now(), v.clone()));
    Json(v)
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
/// Historique complet d'un joueur : toutes ses parties (tous les modes), telechargees en arriere-plan
/// une seule fois (gardees sur ce PC), puis seulement les nouvelles. Renvoie l'avancement et les stats
/// par champion et par role calculees sur tout ce qui est deja telecharge.
/// Parties de la Faille de l'invocateur seulement : classees Solo/Duo et Flex, normales (draft, aveugle),
/// partie rapide, Swiftplay et Clash. Pas d'ARAM ni d'Arena.
const SR_QUEUES: [i64; 7] = [420, 440, 400, 430, 490, 480, 700];
/// Normales de la Faille (les classees passent par une seule liste type=ranked)
const SR_NORMALS: [i64; 3] = [400, 430, 490];
fn match_num(id: &str) -> i64 {
    id.rsplit('_').next().and_then(|x| x.parse().ok()).unwrap_or(0)
}

async fn history(State(app): St, Query(q): Query<Q>) -> Response {
    let region = platform(&q.region);
    let acc = match account(&app, &region, &q.id).await {
        Ok(a) => a,
        Err(r) => return r,
    };
    let puuid = acc["puuid"].as_str().unwrap_or("").to_string();
    if puuid.is_empty() {
        return (StatusCode::NOT_FOUND, Json(json!({ "error": i18n::t("Joueur introuvable.", "Player not found.") }))).into_response();
    }
    // lance (ou relance toutes les 10 min) le telechargement
    let start = {
        let mut h = app.hist.lock().unwrap();
        let e = h.entry(puuid.clone()).or_default();
        let go = !e.running && e.started.map(|t| t.elapsed() > Duration::from_secs(600)).unwrap_or(true);
        if go {
            e.running = true;
            e.started = Some(Instant::now());
            e.error = None;
        }
        go
    };
    if start && !app.riot.demo {
        let app2 = app.clone();
        let pu = puuid.clone();
        let rg = regional(&region);
        tokio::spawn(async move { hist_job(app2, pu, rg).await });
    } else if start {
        app.hist.lock().unwrap().get_mut(&puuid).map(|e| e.running = false);
    }
    // statistiques sur les parties deja la
    let ids = app.store.hist_ids(&puuid);
    let mut champs: HashMap<String, [i64; 5]> = HashMap::new(); // g, w, k, d, a
    let mut roles: HashMap<String, [i64; 2]> = HashMap::new();
    let (mut n, mut w) = (0i64, 0i64);
    let mut first_ts = i64::MAX;
    for id in &ids {
        let Some(m) = app.store.cached(id) else { continue };
        if !SR_QUEUES.contains(&m.queue) {
            continue;
        }
        let Some(me) = m.p.iter().find(|p| p.puuid == puuid) else { continue };
        n += 1;
        if me.win {
            w += 1;
        }
        first_ts = first_ts.min(m.ts);
        let c = champs.entry(me.champ.clone()).or_default();
        c[0] += 1;
        c[1] += me.win as i64;
        c[2] += me.k;
        c[3] += me.d;
        c[4] += me.a;
        if !me.pos.is_empty() && m.p.len() == 10 {
            let r = roles.entry(me.pos.clone()).or_default();
            r[0] += 1;
            r[1] += me.win as i64;
        }
    }
    let mut cl: Vec<Value> = champs
        .into_iter()
        .map(|(c, v)| json!({ "champ": c, "g": v[0], "w": v[1], "k": v[2], "d": v[3], "a": v[4] }))
        .collect();
    cl.sort_by(|a, b| b["g"].as_i64().cmp(&a["g"].as_i64()));
    let st = app.hist.lock().unwrap().get(&puuid).cloned().unwrap_or_default();
    Json(json!({
        "games": n, "wins": w, "listed": st.listed || !ids.is_empty(), "total": ids.len().max(st.total), "loaded": n,
        "running": st.running, "error": st.error.map(|e| e.message()), "since": if first_ts == i64::MAX { Value::Null } else { json!(first_ts) },
        "champs": cl, "roles": roles.into_iter().map(|(r, v)| (r, json!({ "g": v[0], "w": v[1] }))).collect::<serde_json::Map<String, Value>>(),
    }))
    .into_response()
}

async fn hist_job(app: Arc<App>, puuid: String, rg: &'static str) {
    let host = format!("{rg}.api.riotgames.com");
    let known: Vec<String> = app.store.hist_ids(&puuid);
    let known_set: std::collections::HashSet<String> = known.iter().cloned().collect();
    // 1) identifiants des parties de la Faille, file par file, par pages de 100 (du plus recent au plus ancien) ;
    //    pour chaque file on s'arrete sur une partie deja connue
    let mut fresh: Vec<String> = vec![];
    'queues: for qid in SR_QUEUES {
        let mut start = 0usize;
        loop {
            let path = format!("/lol/match/v5/matches/by-puuid/{puuid}/ids?start={start}&count=100&queue={qid}");
            match app.riot.get_low(&host, &path, None).await {
                Ok(v) => {
                    let page: Vec<String> = v.as_array().map(|a| a.iter().filter_map(|x| x.as_str().map(String::from)).collect()).unwrap_or_default();
                    let mut stop = page.len() < 100;
                    for id in &page {
                        if known_set.contains(id) {
                            stop = true;
                            break;
                        }
                        fresh.push(id.clone());
                    }
                    if let Some(h) = app.hist.lock().unwrap().get_mut(&puuid) {
                        h.total = known_set.len() + fresh.len();
                    }
                    if stop {
                        break;
                    }
                    start += 100;
                }
                Err(e) => {
                    if let Some(h) = app.hist.lock().unwrap().get_mut(&puuid) {
                        h.error = Some(e);
                    }
                    break 'queues;
                }
            }
        }
    }
    fresh.sort_by_key(|id| std::cmp::Reverse(match_num(id)));
    fresh.dedup();
    let mut all = fresh;
    all.extend(known);
    app.store.save_hist_ids(&puuid, &all);
    if let Some(h) = app.hist.lock().unwrap().get_mut(&puuid) {
        h.listed = true;
        h.total = all.len();
    }
    // 2) les parties pas encore sur ce PC, une par une (le limiteur garde le rythme permis par la cle)
    for id in &all {
        if app.store.is_cached(id) {
            continue;
        }
        if app.store.game(&app.riot, rg, id).await.is_err() {
            continue;
        }
        if let Some(h) = app.hist.lock().unwrap().get_mut(&puuid) {
            h.loaded += 1;
        }
    }
    if let Some(h) = app.hist.lock().unwrap().get_mut(&puuid) {
        h.running = false;
    }
}

#[derive(Deserialize)]
struct VQ {
    champ: Option<String>,
    vs: Option<String>,
    limit: Option<usize>,
}
/// Videos de Challengers (rangees par champion / matchup d'apres leur titre)
async fn videos_list(State(app): St, Query(q): Query<VQ>) -> Json<Value> {
    let list = app.videos.query(q.champ.as_deref(), q.vs.as_deref(), q.limit.unwrap_or(12).min(200));
    let (running, at, msg) = app.videos.state.lock().unwrap().clone();
    let msg = videos::state_msg(&msg);
    let total = app.videos.list.lock().unwrap().len();
    Json(json!({ "videos": list, "total": total, "running": running, "ago": at.map(|t| t.elapsed().as_secs()), "msg": msg, "channels": app.videos.channels() }))
}
async fn videos_refresh(State(app): St) -> Json<Value> {
    let a = app.clone();
    tokio::spawn(async move { a.videos.refresh(a.dd.champ_names()).await });
    Json(json!({ "ok": true }))
}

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
async fn match_detail(State(app): St, h: axum::http::HeaderMap, Path(id): Path<String>, Query(q): Query<MQ>) -> Response {
    let region = platform(&q.region);
    mark_busy(&app);
    match app.details.get(&app.riot, regional(&region), &id).await {
        // regle Riot : une partie personnalisee (file 0) n'est pas affichee publiquement ; l'appli du PC la garde
        Ok(v) if v["queue"] == 0 && is_public(&h) => (StatusCode::NOT_FOUND, Json(json!({ "error": i18n::t("Partie personnalisée non affichée.", "Custom games are not shown.") }))).into_response(),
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
    let queue = if q.queue.as_deref() == Some("flex") { "RANKED_FLEX_SR" } else { "RANKED_SOLO_5x5" };
    let key = format!("ladder|{region}|{queue}");
    let (hit, stale) = swr_get(&key, Duration::from_secs(600));
    if stale {
        let (app, region, key) = (app.clone(), region.clone(), key.clone());
        tokio::spawn(async move {
            match ladder_v(&app, &region, queue).await {
                Ok(v) => swr_put(&key, v),
                Err(_) => swr_fail(&key),
            }
        });
    }
    if let Some(v) = hit {
        return Json(v).into_response();
    }
    // 1re visite : le classement part tout de suite avec les noms deja connus ; les noms et icones manquants
    // (jusqu'a 50 requetes Riot, plus d'une minute avec la cle de dev) arrivent en arriere-plan
    match ladder_q(&app, &region, queue, false).await {
        Ok(v) => {
            swr_put(&key, v.clone());
            if let Some(e) = swr_map().lock().unwrap().get_mut(&key) {
                e.2 = true;
            }
            let (app, region, key) = (app.clone(), region.clone(), key.clone());
            tokio::spawn(async move {
                match ladder_v(&app, &region, queue).await {
                    Ok(v) => swr_put(&key, v),
                    Err(_) => swr_fail(&key),
                }
            });
            Json(v).into_response()
        }
        Err(e) => err(e),
    }
}
async fn ladder_v(app: &Arc<App>, region: &str, queue: &'static str) -> Result<Value, RErr> {
    ladder_q(app, region, queue, true).await
}
async fn ladder_q(app: &Arc<App>, region: &str, queue: &'static str, fetch_names: bool) -> Result<Value, RErr> {
    let plat = format!("{region}.api.riotgames.com");
    let ttl = Some(Duration::from_secs(1800));
    let (pc, pg) = (format!("/lol/league/v4/challengerleagues/by-queue/{queue}"), format!("/lol/league/v4/grandmasterleagues/by-queue/{queue}"));
    let (c, g) = tokio::join!(app.riot.get(&plat, &pc, ttl), app.riot.get(&plat, &pg, ttl));
    let c = c?;
    let mut rows: Vec<Value> = vec![];
    for (lg, tier) in [(&c, "CHALLENGER"), (g.as_ref().unwrap_or(&Value::Null), "GRANDMASTER")] {
        for e in lg["entries"].as_array().map(|a| a.as_slice()).unwrap_or(&[]) {
            rows.push(json!({ "puuid": e["puuid"], "tier": tier, "lp": e["leaguePoints"], "w": e["wins"], "l": e["losses"] }));
        }
    }
    rows.sort_by(|a, b| b["lp"].as_i64().cmp(&a["lp"].as_i64()));
    rows.truncate(100);
    let rg = regional(region);
    let named: Vec<Value> = stream::iter(rows.into_iter().enumerate())
        .map(|(n, mut r)| {
            let app = app.clone();
            let region_p = region.to_string();
            async move {
                let pu = r["puuid"].as_str().unwrap_or("").to_string();
                if let Some(p) = app.players.by_puuid(&pu) {
                    r["name"] = json!(p.name);
                    r["tag"] = json!(p.tag);
                    r["icon"] = json!(p.icon);
                } else if fetch_names && n < 25 && !pu.is_empty() {
                    if let Ok(a) = app.riot.get_low(&format!("{rg}.api.riotgames.com"), &format!("/riot/account/v1/accounts/by-puuid/{pu}"), Some(Duration::from_secs(86400))).await {
                        r["name"] = a["gameName"].clone();
                        r["tag"] = a["tagLine"].clone();
                    }
                }
                // photo de profil des 25 premiers (gardee 24 h : elle change rarement)
                if fetch_names && r["icon"].is_null() && n < 25 && !pu.is_empty() {
                    if let Ok(sm) = app.riot.get_low(&format!("{region_p}.api.riotgames.com"), &format!("/lol/summoner/v4/summoners/by-puuid/{pu}"), Some(Duration::from_secs(86400))).await {
                        r["icon"] = sm["profileIconId"].clone();
                    }
                }
                r
            }
        })
        .buffered(5)
        .collect()
        .await;
    Ok(json!({ "region": region, "queue": queue, "rows": named }))
}

/// Reponses gardees en memoire (classement 10 min, « Regarder » 2 min) : servies tout de suite,
/// recalculees en arriere-plan une fois perimees. (instant, valeur, recalcul en cours)
static SWR: std::sync::OnceLock<Mutex<HashMap<String, (Instant, Value, bool)>>> = std::sync::OnceLock::new();
fn swr_map() -> &'static Mutex<HashMap<String, (Instant, Value, bool)>> {
    SWR.get_or_init(Default::default)
}
/// (valeur gardee, a recalculer maintenant) ; « a recalculer » n'est vrai qu'une fois par peremption
fn swr_get(key: &str, ttl: Duration) -> (Option<Value>, bool) {
    let mut m = swr_map().lock().unwrap();
    match m.get_mut(key) {
        Some(e) => {
            let stale = e.0.elapsed() >= ttl && !e.2;
            if stale {
                e.2 = true;
            }
            (Some(e.1.clone()), stale)
        }
        None => (None, false),
    }
}
/// classement Solo/Duo d'un serveur s'il est deja en cache (accueil : onglets KR / NA), sans le relire chez Riot
pub(crate) fn ladder_cached(region: &str) -> Option<Value> {
    swr_map().lock().unwrap().get(&format!("ladder|{region}|RANKED_SOLO_5x5")).map(|e| e.1.clone())
}
fn swr_put(key: &str, v: Value) {
    swr_map().lock().unwrap().insert(key.to_string(), (Instant::now(), v, false));
}
fn swr_fail(key: &str) {
    if let Some(e) = swr_map().lock().unwrap().get_mut(key) {
        e.2 = false;
    }
}

/// Pages HTML rendues par le serveur (et sitemap) gardees en memoire 5 min, videes quand la version des donnees
/// du jeu ou index.html change. Collector reecrit stats.json toutes les 30 a 60 s : vider a chaque sauvegarde
/// reviendrait a ne rien garder, et des statistiques vieilles de 5 min au plus restent justes.
async fn ssr_cache(State(app): St, req: axum::extract::Request, next: axum::middleware::Next) -> Response {
    type Entry = (Instant, StatusCode, axum::http::HeaderMap, axum::body::Bytes);
    static C: std::sync::OnceLock<Mutex<(String, HashMap<String, Entry>)>> = std::sync::OnceLock::new();
    let p = req.uri().path();
    if req.method() != axum::http::Method::GET || p.starts_with("/api") || p.starts_with("/rec") {
        return next.run(req).await;
    }
    let mtime = |f: PathBuf| std::fs::metadata(f).and_then(|m| m.modified()).ok();
    let ver = format!("{}|{:?}|{}", *app.dd.version.read().unwrap(), mtime(app.web.join("index.html")), seo::asset_ver(&app.web));
    // les adresses des pages ne dependent que de l'origine (fixe en ligne), pas du header Host
    let key = format!("{}|{}|{}", seo::origin(req.headers()), i18n::prefix(), req.uri());
    let c = C.get_or_init(Default::default);
    {
        let mut g = c.lock().unwrap();
        if g.0 != ver {
            *g = (ver.clone(), HashMap::new());
        }
        if let Some((at, code, hd, b)) = g.1.get(&key) {
            if at.elapsed() < Duration::from_secs(300) {
                return (*code, hd.clone(), b.clone()).into_response();
            }
        }
    }
    let res = next.run(req).await;
    let ct = res.headers().get(header::CONTENT_TYPE).cloned();
    // page rendue avant que ses donnees de fond soient pretes (x-atm-partial) : jamais gardee
    let cacheable = matches!(res.status(), StatusCode::OK | StatusCode::NOT_FOUND)
        && !res.headers().contains_key("x-atm-partial")
        && ct.as_ref().and_then(|v| v.to_str().ok()).map(|t| t.starts_with("text/html") || t.starts_with("application/xml")).unwrap_or(false);
    if !cacheable {
        return res;
    }
    let (parts, body) = res.into_parts();
    let Ok(b) = axum::body::to_bytes(body, 8 << 20).await else { return StatusCode::INTERNAL_SERVER_ERROR.into_response() };
    {
        let mut g = c.lock().unwrap();
        if g.0 == ver {
            if g.1.len() > 3000 {
                g.1.clear();
            }
            g.1.insert(key, (Instant::now(), parts.status, parts.headers.clone(), b.clone()));
        }
    }
    Response::from_parts(parts, axum::body::Body::from(b))
}

/// Langue : anglais a la racine (/tierlist), francais sous /fr (/fr/tierlist), servis par les memes routes
/// (i18n.rs). Les anciennes adresses anglaises /en/... renvoient en 301 vers la racine. Les appels de l'interface
/// envoient `x-lang` (fr ou en) ; un appel /api sans en-tete (overlay en jeu) reste en francais. Les redirections
/// d'une page francaise restent sous /fr.
async fn lang(mut req: axum::extract::Request, next: axum::middleware::Next) -> Response {
    let p = req.uri().path().to_string();
    let q = req.uri().query().map(|q| format!("?{q}")).unwrap_or_default();
    // adresse telle que demandee (avec /fr), citee par la page 404 (seo::not_found) ; remplace toute valeur du client
    match axum::http::HeaderValue::from_str(&p) {
        Ok(v) => req.headers_mut().insert("x-atm-path", v),
        Err(_) => req.headers_mut().remove("x-atm-path"),
    };
    // l'accueil francais n'a qu'une adresse, sans barre finale (les autres pages : seo::canon_path)
    if p == "/fr/" {
        return (StatusCode::MOVED_PERMANENTLY, [(header::LOCATION, format!("/fr{q}"))]).into_response();
    }
    if p == "/en" || p.starts_with("/en/") {
        let rest = if p == "/en" { "/" } else { &p[3..] };
        return (StatusCode::MOVED_PERMANENTLY, [(header::LOCATION, format!("{rest}{q}"))]).into_response();
    }
    // www.atmapp.lol -> atmapp.lol (une seule adresse par page, comme la canonical)
    if let Some(host) = req.headers().get(header::HOST).and_then(|v| v.to_str().ok()).and_then(|h| h.strip_prefix("www.")) {
        return (StatusCode::MOVED_PERMANENTLY, [(header::LOCATION, format!("https://{host}{p}{q}"))]).into_response();
    }
    let fr_path = p == "/fr" || p.starts_with("/fr/");
    let api = p.starts_with("/api");
    // pages fixes : adresse anglaise a la racine (/about), francaise sous /fr (/fr/a-propos) ; l'autre forme
    // renvoie en 301 vers la bonne, la route interne reste la francaise
    let rest = if fr_path { if p == "/fr" { "/" } else { &p[3..] } } else { p.as_str() };
    if fr_path {
        if let Some(f) = i18n::from_en_slug(rest) {
            return (StatusCode::MOVED_PERMANENTLY, [(header::LOCATION, format!("/fr{f}{q}"))]).into_response();
        }
    } else if !api && i18n::SLUGS.iter().any(|(f, _)| *f == rest) {
        return (StatusCode::MOVED_PERMANENTLY, [(header::LOCATION, format!("{}{q}", i18n::en_path(rest)))]).into_response();
    } else if let Some(f) = i18n::from_en_slug(rest) {
        if let Ok(u) = format!("{f}{q}").parse() {
            *req.uri_mut() = u;
        }
    }
    let en = match req.headers().get("x-lang").and_then(|v| v.to_str().ok()) {
        Some("en") => true,
        Some("fr") => false,
        _ => !fr_path && !api,
    };
    if fr_path {
        let rest = if p == "/fr" { "/" } else { &p[3..] };
        if let Ok(u) = format!("{rest}{q}").parse() {
            *req.uri_mut() = u;
        }
    }
    let mut res = i18n::scope(en, next.run(req)).await;
    if fr_path {
        let to = res.headers().get(header::LOCATION).and_then(|v| v.to_str().ok()).filter(|l| l.starts_with('/') && !l.starts_with("//")).map(i18n::fr_path);
        if let Some(v) = to.and_then(|t| axum::http::HeaderValue::from_str(&t).ok()) {
            res.headers_mut().insert(header::LOCATION, v);
        }
    }
    if api {
        res.headers_mut().append(header::VARY, axum::http::HeaderValue::from_static("x-lang"));
    }
    res
}

/// Visiteur venu d'Internet (via Cloudflare ou un autre domaine que localhost) ?
pub(crate) fn is_public(h: &axum::http::HeaderMap) -> bool {
    if h.contains_key("cf-connecting-ip") || h.contains_key("x-forwarded-for") {
        return true;
    }
    let host = h.get(header::HOST).and_then(|v| v.to_str().ok()).unwrap_or("");
    !(host.is_empty() || host.starts_with("127.0.0.1") || host.starts_with("localhost") || host.starts_with("[::1]"))
}

/// Site public : les fonctions propres a ton PC restent privees (enregistrements video, ta partie lue dans le client,
/// reglages, telechargements d'images, relance des videos)
async fn public_guard(req: axum::extract::Request, next: axum::middleware::Next) -> Response {
    if is_public(req.headers()) {
        let p = req.uri().path();
        // /api/rec-analyse reste public : l'appli le relaie ici (un Riot ID et deux dates, aucun fichier du PC)
        let private = p.starts_with("/rec/") || p == "/rec" || p.starts_with("/api/recordings")
            || p.starts_with("/api/videos/refresh") || p.starts_with("/api/prefetch")
            || (p == "/api/live" && req.uri().query().unwrap_or("").split('&').any(|kv| kv == "local=1"))
            || (p.starts_with("/api/prefs") && req.method() != axum::http::Method::GET);
        if private {
            return (StatusCode::NOT_FOUND, i18n::t("Introuvable", "Not found")).into_response();
        }
    }
    next.run(req).await
}

/// Les feuilles de style en une seule requete : les jetons (tokens.css) puis les composants (ui.css)
async fn site_css(State(app): St) -> Response {
    let css: String = seo::CSS_FILES.iter().map(|f| std::fs::read_to_string(app.web.join(f)).unwrap_or_default()).collect::<Vec<_>>().join("
");
    ([(header::CONTENT_TYPE, "text/css; charset=utf-8")], css).into_response()
}
/// /favicon.ico demande d'office par les navigateurs et les robots : la meme image que /favicon.png
async fn favicon_ico(State(app): St) -> Response {
    match std::fs::read(app.web.join("favicon.png")) {
        Ok(b) => ([(header::CONTENT_TYPE, "image/png"), (header::CACHE_CONTROL, "public, max-age=86400")], b).into_response(),
        Err(_) => StatusCode::NOT_FOUND.into_response(),
    }
}

/// Adresses canoniques (une seule redirection 301), cache des fichiers statiques et en-tetes de securite
async fn site_headers(State(app): St, req: axum::extract::Request, next: axum::middleware::Next) -> Response {
    use axum::http::HeaderValue;
    let path = req.uri().path().to_string();
    let get = req.method() == axum::http::Method::GET || req.method() == axum::http::Method::HEAD;
    // /maquettes : dossiers statiques de la preprod, la barre finale est celle de ServeDir (sinon boucle 301/307)
    if get && !path.starts_with("/api/") && !path.starts_with("/rec") && !path.starts_with("/maquettes") {
        let champ = |k: &str| {
            let t = app.tier.tierlist("ranked", None, &app.dd);
            t["champs"].as_array().and_then(|a| a.iter().filter_map(|c| c["key"].as_str()).find(|x| x.eq_ignore_ascii_case(k)).map(String::from))
        };
        let lookup: &dyn Fn(&str) -> Option<String> = if path.starts_with("/champion/") { &champ } else { &|_| None };
        let mut to = seo::canon_path(&path, lookup);
        // /champion/X/ranked/ROLE au poste principal du champion = /champion/X (meme page) : 301, dans le meme saut
        {
            let t = to.clone().unwrap_or_else(|| path.clone());
            let seg: Vec<&str> = t.trim_matches('/').split('/').collect();
            if let ["champion", k, "ranked", r] = seg.as_slice() {
                let main = app.tier.champion(k, "ranked", None, &app.dd).map(|d| d["entry"]["role"].as_str() == Some(*r)).unwrap_or(false);
                if main {
                    to = Some(format!("/champion/{k}"));
                }
            }
        }
        if let Some(to) = to {
            let to = match req.uri().query() {
                Some(q) => format!("{to}?{q}"),
                None => to,
            };
            return (StatusCode::MOVED_PERMANENTLY, [(header::LOCATION, to)]).into_response();
        }
        if seo::unknown_sub(&path) {
            return seo::not_found(&app, req.headers());
        }
    }
    let versioned = req.uri().query().map(|q| q.split('&').any(|kv| kv.starts_with("v="))).unwrap_or(false);
    let https = seo::origin(req.headers()).starts_with("https://");
    let mut res = next.run(req).await;
    let ok = res.status() == StatusCode::OK;
    let h = res.headers_mut();
    let ct = h.get(header::CONTENT_TYPE).and_then(|v| v.to_str().ok()).unwrap_or("").to_string();
    let file = !path.starts_with("/api/") && !path.starts_with("/rec") && !ct.starts_with("text/html") && !ct.starts_with("application/xml") && !ct.starts_with("text/plain");
    if ok && file {
        // fichiers versionnes (?v=, mis par le serveur dans index.html) et polices : jamais modifies a la meme adresse
        let cc = if versioned || path.starts_with("/fonts/") { "public, max-age=31536000, immutable" } else { "public, max-age=86400" };
        h.insert(header::CACHE_CONTROL, HeaderValue::from_static(cc));
    }
    h.insert("x-content-type-options", HeaderValue::from_static("nosniff"));
    h.insert("referrer-policy", HeaderValue::from_static("strict-origin-when-cross-origin"));
    h.insert("x-frame-options", HeaderValue::from_static("SAMEORIGIN"));
    h.insert("content-security-policy", HeaderValue::from_static("frame-ancestors 'self'"));
    if https {
        h.insert("strict-transport-security", HeaderValue::from_static("max-age=31536000"));
    }
    res
}
