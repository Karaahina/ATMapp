// Profils des joueurs. ATMapp passe par le serveur ATMapp (https://atmapp.lol, ou ATM_SERVER) : aucune cle Riot
// sur le PC du joueur. Collector (sur le serveur) appelle l'API Riot directement avec donnees/riotkey.txt.
// Fournit : rang, winrate, KDA, meilleurs champions, MVP/ACE et place moyenne (estimes) sur les dernieres parties classees.
use crate::collector::Collector;
use crate::util::*;
use indexmap::IndexMap;
use serde::{Deserialize, Serialize};
use serde_json::{json, Map, Value};
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter};

const MATCHES: u32 = 10; // parties analysees par joueur (la cle de dev limite a 100 requetes / 2 min)
const ARENA_N: u32 = 5; // parties Arena / Mayhem analysees par joueur
/// Espacement des requetes : Collector ~83 requetes / 2 min par region (limite de la cle : 100 ; le reste est garde pour ouvrir les profils vite) ;
/// ATMapp va vite (profils de la partie), Collector se mettant en pause pendant ce temps.
fn gap() -> Duration {
    if crate::collector::READONLY.load(std::sync::atomic::Ordering::Relaxed) {
        Duration::from_millis(250)
    } else {
        // Collector garde de la marge pour le site et l'appli (profils, partie en direct) : 60 % de la limite de la cle
        // par region. Cle de production : relever les limites avec ATM_RIOT_PER_S / ATM_RIOT_PER_2MIN.
        let per_s = env_f("ATM_RIOT_PER_S", KEY_PER_S) * COLLECTOR_SHARE;
        let per_2min = env_f("ATM_RIOT_PER_2MIN", KEY_PER_2MIN) * COLLECTOR_SHARE;
        Duration::from_secs_f64((1.0 / per_s.max(0.1)).max(120.0 / per_2min.max(1.0)))
    }
}
/// Limites de la cle Riot de developpement, par region de routage
const KEY_PER_S: f64 = 20.0;
const KEY_PER_2MIN: f64 = 100.0;
/// part de ces limites que Collector s'autorise (le reste est pour le site et l'appli)
const COLLECTOR_SHARE: f64 = 0.6;
fn env_f(k: &str, d: f64) -> f64 {
    std::env::var(k).ok().and_then(|v| v.trim().parse().ok()).filter(|v: &f64| *v > 0.0).unwrap_or(d)
}

pub fn regional(p: &str) -> &'static str {
    match p {
        "euw1" | "eun1" | "tr1" | "ru" | "me1" => "europe",
        "na1" | "br1" | "la1" | "la2" => "americas",
        "kr" | "jp1" => "asia",
        "oc1" | "ph2" | "sg2" | "th2" | "tw2" | "vn2" => "sea",
        _ => "europe",
    }
}

pub struct Resp {
    pub status: u16,
    pub json: Value,
    pub retry: Option<f64>,
}

#[derive(Serialize, Deserialize, Clone, Default)]
#[serde(default)]
pub struct TrimP {
    pub u: String,
    pub t: i64,
    pub w: i64,
    pub k: i64,
    pub d: i64,
    pub a: i64,
    pub c: String,
    pub pl: i64,
    pub q: i64,
    pub dm: i64,
    pub g: i64,
    pub v: i64,
    pub cs: i64,
}
#[derive(Serialize, Deserialize, Clone, Default)]
#[serde(default)]
pub struct Trim {
    pub mins: f64,
    pub p: Vec<TrimP>,
}
#[derive(Serialize, Deserialize, Default)]
#[serde(default)]
struct CacheFile {
    matches: IndexMap<String, Trim>,
}

struct RS {
    profiles: Map<String, Value>, // "nom#tag" (minuscules) -> profil
    game_id: String,
    /// profils de la partie incomplets : nouvel essai permis a partir de cette heure
    retry_at: Option<Instant>,
    cache: IndexMap<String, Trim>,
    my_puuid: String,
    lobby_id: String,
}

pub struct Riot {
    app: AppHandle,
    #[cfg(feature = "collector")]
    key_file: PathBuf,
    /// ATMapp : adresse du serveur ATMapp, qui fait les appels Riot (aucune cle sur le PC du joueur).
    /// Collector (None) : appelle Riot directement avec la cle du serveur.
    server: Option<String>,
    cache_file: PathBuf,
    platform: String,
    region: String,
    http: reqwest::Client,
    /// prochaine requete permise, par serveur (la limite de la cle compte par region)
    next_at: Mutex<HashMap<String, Instant>>,
    /// pause imposee par Riot (429 + Retry-After), par serveur : aucune requete ne part avant
    pause: Mutex<HashMap<String, Instant>>,
    pub busy: AtomicBool,
    run_id: AtomicU64,
    lobby_run: AtomicU64,
    st: Mutex<RS>,
    pub collector: OnceLock<Arc<Collector>>,
    /// serveur ATMapp injoignable a la derniere requete (overlay : « serveur injoignable » + Reessayer)
    down: AtomicBool,
    ladder_c: Mutex<Option<(Instant, Value)>>,
}

pub fn pk(p: &Value) -> String {
    let n = or(vs(p, "riotIdGameName"), vs(p, "summonerName"));
    if n.is_empty() {
        return String::new();
    }
    format!("{}#{}", n, vs(p, "riotIdTagLine")).to_lowercase()
}

pub fn trim(info: &Value) -> Trim {
    let mins = (vf(info, "gameDuration") / 60.0).max(1.0);
    let q = vi(info, "queueId");
    Trim {
        mins,
        p: arr(&info["participants"])
            .iter()
            .map(|x| TrimP {
                u: vs(x, "puuid").into(),
                t: vi(x, "teamId"),
                w: if vb(x, "win") { 1 } else { 0 },
                k: vi(x, "kills"),
                d: vi(x, "deaths"),
                a: vi(x, "assists"),
                c: vs(x, "championName").into(),
                pl: {
                    let p = vi(x, "placement");
                    if p != 0 {
                        p
                    } else {
                        vi(x, "subteamPlacement")
                    }
                },
                q,
                dm: vi(x, "totalDamageDealtToChampions"),
                g: vi(x, "goldEarned"),
                v: vi(x, "visionScore"),
                cs: vi(x, "totalMinionsKilled") + vi(x, "neutralMinionsKilled"),
            })
            .collect(),
    }
}

/// Tableau des scores de fin de partie : tous les joueurs, note sur 100 (classement du joueur dans la partie sur
/// KDA, participation, degats, or, vision et farm), MVP (meilleur gagnant) et ACE (meilleur perdant).
pub fn scoreboard(info: &Value) -> Vec<Value> {
    let ps = arr(&info["participants"]);
    let mins = (vf(info, "gameDuration") / 60.0).max(1.0);
    let team_k = |t: i64| ps.iter().filter(|x| vi(x, "teamId") == t).map(|x| vi(x, "kills")).sum::<i64>().max(1);
    let team_dm = |t: i64| {
        ps.iter()
            .filter(|x| vi(x, "teamId") == t)
            .map(|x| vi(x, "totalDamageDealtToChampions"))
            .sum::<i64>()
            .max(1)
    };
    let ms: Vec<[f64; 6]> = ps
        .iter()
        .map(|x| {
            let (k, d, a) = (vi(x, "kills") as f64, vi(x, "deaths") as f64, vi(x, "assists") as f64);
            let t = vi(x, "teamId");
            [
                (k + a) / d.max(1.0),
                (k + a) / team_k(t) as f64,
                vi(x, "totalDamageDealtToChampions") as f64 / team_dm(t) as f64,
                vi(x, "goldEarned") as f64 / mins,
                vi(x, "visionScore") as f64 / mins,
                (vi(x, "totalMinionsKilled") + vi(x, "neutralMinionsKilled")) as f64 / mins,
            ]
        })
        .collect();
    let w = [0.25, 0.2, 0.2, 0.15, 0.1, 0.1];
    let n = ms.len().max(2) as f64;
    let scores: Vec<f64> = ms
        .iter()
        .zip(ps.iter())
        .map(|(m, x)| {
            let mut raw = 0.0;
            for i in 0..6 {
                // part des autres joueurs que l'on depasse sur cette stat (0 a 1)
                let below = ms.iter().filter(|o| o[i] < m[i]).count() as f64 + 0.5 * (ms.iter().filter(|o| o[i] == m[i]).count() as f64 - 1.0);
                raw += w[i] * below / (n - 1.0);
            }
            // facon DPM : 55 points de performance, 40 pour la victoire
            (4.0 + if vb(x, "win") { 40.0 } else { 0.0 } + raw * 55.0).round().clamp(1.0, 99.0)
        })
        .collect();
    let best = |win: bool| {
        ps.iter()
            .enumerate()
            .filter(|(_, x)| vb(x, "win") == win)
            .max_by(|a, b| scores[a.0].partial_cmp(&scores[b.0]).unwrap())
            .map(|(i, _)| i)
    };
    let (mvp, ace) = (best(true), best(false));
    ps.iter()
        .enumerate()
        .map(|(i, x)| {
            let pl = {
                let p = vi(x, "placement");
                if p != 0 { p } else { vi(x, "subteamPlacement") }
            };
            json!({
                "puuid": x["puuid"], "name": or(vs(x, "riotIdGameName"), vs(x, "summonerName")), "tag": x["riotIdTagline"], "team": x["teamId"], "pos": x["teamPosition"],
                "c": x["championName"], "lvl": x["champLevel"], "win": vb(x, "win"), "pl": pl, "k": x["kills"], "d": x["deaths"], "a": x["assists"],
                "cs": vi(x, "totalMinionsKilled") + vi(x, "neutralMinionsKilled"), "g": x["goldEarned"], "dm": x["totalDamageDealtToChampions"],
                "dt": x["totalDamageTaken"], "v": x["visionScore"], "kp": (ms[i][1] * 100.0).round(), "dshare": (ms[i][2] * 100.0).round(),
                "items": (0..7).map(|n| vi(x, &format!("item{n}"))).collect::<Vec<_>>(),
                "score": scores[i], "mvp": Some(i) == mvp, "ace": Some(i) == ace,
            })
        })
        .collect()
}

// Score maison (estime, different de celui de DPM) : sert a classer les 10 joueurs d'une partie.
fn score(x: &TrimP, mins: f64) -> f64 {
    ((x.k + x.a) as f64 / (x.d.max(1)) as f64) * 10.0 + x.dm as f64 / 400.0 + x.v as f64 * 0.3 + (x.cs as f64 / mins) * 2.0
}

pub(crate) fn stats(cache: &IndexMap<String, Trim>, puuid: &str, ids: &[String]) -> Value {
    let (mut n, mut w, mut k, mut d, mut a, mut mvp, mut ace) = (0i64, 0i64, 0i64, 0i64, 0i64, 0i64, 0i64);
    let (mut place_sum, mut csm, mut dm_share, mut vis_m) = (0f64, 0f64, 0f64, 0f64);
    struct C {
        name: String,
        g: i64,
        w: i64,
        k: i64,
        d: i64,
        a: i64,
    }
    let mut ch: IndexMap<String, C> = IndexMap::new();
    let mut seq = vec![];
    let mut champ_count: Map<String, Value> = Map::new();
    for id in ids {
        let Some(m) = cache.get(id) else { continue };
        let Some(me) = m.p.iter().find(|x| x.u == puuid) else { continue };
        n += 1;
        w += me.w;
        k += me.k;
        d += me.d;
        a += me.a;
        seq.push(me.w);
        let cc = champ_count.get(&me.c).map(num).unwrap_or(0.0) as i64 + 1;
        champ_count.insert(me.c.clone(), json!(cc));
        csm += me.cs as f64 / m.mins;
        vis_m += me.v as f64 / m.mins;
        let team_dm: i64 = m.p.iter().filter(|x| x.t == me.t).map(|x| x.dm).sum();
        dm_share += me.dm as f64 / (if team_dm == 0 { 1 } else { team_dm }) as f64;
        let mut order: Vec<(&str, f64)> = m.p.iter().map(|x| (x.u.as_str(), score(x, m.mins))).collect();
        order.sort_by(|x, y| y.1.partial_cmp(&x.1).unwrap_or(std::cmp::Ordering::Equal));
        let place = order.iter().position(|o| o.0 == puuid).map(|i| i + 1).unwrap_or(0);
        place_sum += place as f64;
        if place == 1 {
            if me.w != 0 {
                mvp += 1
            } else {
                ace += 1
            }
        }
        let c = ch.entry(me.c.clone()).or_insert(C {
            name: me.c.clone(),
            g: 0,
            w: 0,
            k: 0,
            d: 0,
            a: 0,
        });
        c.g += 1;
        c.w += me.w;
        c.k += me.k;
        c.d += me.d;
        c.a += me.a;
    }
    if n == 0 {
        return json!({ "n": 0 });
    }
    let mut champ_all = Map::new();
    for c in ch.values() {
        champ_all.insert(c.name.clone(), json!({ "g": c.g, "w": c.w, "k": c.k, "d": c.d, "a": c.a }));
    }
    let mut v: Vec<&C> = ch.values().collect();
    v.sort_by(|x, y| y.g.cmp(&x.g).then(y.w.cmp(&x.w)));
    let champs: Vec<Value> = v
        .iter()
        .take(3)
        .map(|c| json!({ "name": c.name, "g": c.g, "wr": ((c.w as f64 / c.g as f64) * 100.0).round(), "kda": (c.k + c.a) as f64 / c.d.max(1) as f64 }))
        .collect();
    let nf = n as f64;
    json!({
        "n": n, "w": w, "wr": ((w as f64 / nf) * 100.0).round(), "kda": (k + a) as f64 / d.max(1) as f64,
        "k": k as f64 / nf, "d": d as f64 / nf, "a": a as f64 / nf, "place": place_sum / nf, "mvp": mvp, "ace": ace, "champs": champs,
        "champAll": champ_all, "seq": seq, "champCount": champ_count, "csPm": csm / nf, "dmShare": dm_share / nf, "visPm": vis_m / nf
    })
}

// Historique Arena / Mayhem d'un joueur (place moyenne, 1res places, champions)
pub(crate) fn arena_stats(cache: &IndexMap<String, Trim>, puuid: &str, ids: &[String], q: i64) -> Value {
    let (mut n, mut pl, mut f, mut w) = (0i64, 0i64, 0i64, 0i64);
    let mut seq = vec![];
    struct C {
        name: String,
        g: i64,
        pl: i64,
        w: i64,
    }
    let mut ch: IndexMap<String, C> = IndexMap::new();
    for id in ids {
        let Some(m) = cache.get(id) else { continue };
        let Some(me) = m.p.iter().find(|x| x.u == puuid) else { continue };
        n += 1;
        w += me.w;
        seq.push(if q == 1700 { me.pl } else { me.w });
        if q == 1700 {
            pl += me.pl;
            if me.pl == 1 {
                f += 1
            }
        }
        let c = ch.entry(me.c.clone()).or_insert(C {
            name: me.c.clone(),
            g: 0,
            pl: 0,
            w: 0,
        });
        c.g += 1;
        c.pl += me.pl;
        c.w += me.w;
    }
    if n == 0 {
        return json!({ "n": 0 });
    }
    let mut v: Vec<&C> = ch.values().collect();
    v.sort_by(|x, y| y.g.cmp(&x.g));
    let champs: Vec<Value> = v
        .iter()
        .take(3)
        .map(|c| json!({ "name": c.name, "g": c.g, "pl": if q == 1700 { r1(c.pl as f64 / c.g as f64) } else { 0.0 }, "wr": ((c.w as f64 / c.g as f64) * 100.0).round() }))
        .collect();
    let nf = n as f64;
    json!({
        "n": n, "pl": if q == 1700 { r1(pl as f64 / nf) } else { 0.0 }, "f": if q == 1700 { ((f as f64 / nf) * 100.0).round() } else { 0.0 },
        "wr": ((w as f64 / nf) * 100.0).round(), "seq": seq, "champs": champs
    })
}

/// Partie reduite du serveur ATMapp (matches::CMatch) remise au format de l'API Riot (champs lus par trim et scoreboard)
pub fn info_of(m: &Value) -> Value {
    let ps: Vec<Value> = arr(&m["p"])
        .iter()
        .map(|x| {
            let mut o = json!({
                "puuid": x["puuid"], "riotIdGameName": x["name"], "riotIdTagline": x["tag"], "teamId": x["team"], "teamPosition": x["pos"],
                "championName": x["champ"], "champLevel": x["level"], "win": vb(x, "win"), "placement": x["pl"], "kills": x["k"], "deaths": x["d"],
                "assists": x["a"], "totalMinionsKilled": x["cs"], "neutralMinionsKilled": 0, "goldEarned": x["gold"],
                "totalDamageDealtToChampions": x["dmg"], "totalDamageTaken": x["taken"], "visionScore": x["vision"],
            });
            for (n, it) in arr(&x["items"]).iter().enumerate() {
                o[format!("item{n}")] = it.clone();
            }
            o
        })
        .collect();
    json!({ "gameDuration": m["dur"], "queueId": m["queue"], "participants": ps })
}

/// Rang Solo/Duo du serveur ({tier, div, lp, w, l} ou null = non classe) dans un profil de l'overlay
fn solo_into(prof: &mut Value, solo: &Value) {
    if solo.is_object() {
        prof["tier"] = solo["tier"].clone();
        prof["div"] = solo["div"].clone();
        prof["lp"] = solo["lp"].clone();
        prof["wins"] = solo["w"].clone();
        prof["losses"] = solo["l"].clone();
    } else {
        prof["tier"] = json!("UNRANKED");
    }
}

fn ids_of(v: &Value) -> Vec<String> {
    arr(v).iter().filter_map(|x| x.as_str().map(String::from)).collect()
}

impl Riot {
    pub fn new(app: AppHandle, platform: &str, server: Option<String>) -> Arc<Self> {
        let cache_file = path("riot-cache.json");
        let cache = std::fs::read_to_string(&cache_file)
            .ok()
            .and_then(|s| serde_json::from_str::<CacheFile>(&s).ok())
            .unwrap_or_default()
            .matches;
        let http = reqwest::Client::builder().timeout(Duration::from_secs(8)).build().expect("client http");
        Arc::new(Riot {
            app,
            #[cfg(feature = "collector")]
            key_file: path("riotkey.txt"),
            server,
            cache_file,
            platform: platform.to_string(),
            region: regional(platform).to_string(),
            http,
            next_at: Mutex::new(HashMap::new()),
            pause: Mutex::new(HashMap::new()),
            busy: AtomicBool::new(false),
            run_id: AtomicU64::new(0),
            lobby_run: AtomicU64::new(0),
            st: Mutex::new(RS {
                profiles: Map::new(),
                game_id: String::new(),
                retry_at: None,
                cache,
                my_puuid: String::new(),
                lobby_id: String::new(),
            }),
            collector: OnceLock::new(),
            down: AtomicBool::new(false),
            ladder_c: Mutex::new(None),
        })
    }

    /// Cle Riot : lue seulement par Collector (sur le serveur). L'appli n'en lit jamais.
    pub fn key(&self) -> String {
        if self.server.is_some() {
            return String::new();
        }
        #[cfg(feature = "collector")]
        {
            if let Ok(k) = std::env::var("RIOT_API_KEY") {
                if !k.trim().is_empty() {
                    return k.trim().to_string();
                }
            }
            std::fs::read_to_string(&self.key_file).map(|s| s.trim().to_string()).unwrap_or_default()
        }
        #[cfg(not(feature = "collector"))]
        String::new() // version distribuee : aucune cle
    }
    /// Adresse du serveur ATMapp (appli) ; None pour Collector
    pub fn server(&self) -> Option<String> {
        self.server.clone()
    }
    /// « Reessayer » (serveur injoignable) : les profils de la partie et de la selection se rechargent tout de suite
    pub fn retry(&self) {
        let mut st = self.st.lock().unwrap();
        st.retry_at = Some(Instant::now());
        st.lobby_id.clear();
        drop(st);
        self.down.store(false, Ordering::SeqCst);
        self.emit();
    }
    /// Classement Challenger / Grand maitre de la region du joueur, via le serveur (garde 10 min). None : serveur injoignable.
    pub async fn ladder(&self) -> Option<Value> {
        if let Some((at, v)) = self.ladder_c.lock().unwrap().as_ref() {
            if at.elapsed() < Duration::from_secs(600) {
                return Some(v.clone());
            }
        }
        let r = self.srv(&format!("/api/ladder?region={}", self.platform)).await?;
        let rows: Vec<Value> = arr(&r["rows"])
            .iter()
            .enumerate()
            .map(|(i, e)| {
                let (w, l) = (vi(e, "w"), vi(e, "l"));
                let wr = if w + l > 0 { (w as f64 * 1000.0 / (w + l) as f64).round() / 10.0 } else { 0.0 };
                json!({ "rank": i + 1, "lp": vi(e, "lp"), "w": w, "l": l, "wr": wr, "name": vs(e, "name"), "tag": vs(e, "tag"), "tier": vs(e, "tier"), "champs": [] })
            })
            .collect();
        let v = Value::Array(rows);
        *self.ladder_c.lock().unwrap() = Some((Instant::now(), v.clone()));
        Some(v)
    }
    /// Donnees Riot disponibles : via le serveur ATMapp (appli) ou la cle (Collector)
    pub fn has_key(&self) -> bool {
        self.server.is_some() || !self.key().is_empty()
    }
    pub fn plat(&self) -> String {
        format!("{}.api.riotgames.com", self.platform)
    }
    pub fn platform_id(&self) -> String {
        self.platform.clone()
    }
    pub fn reg(&self) -> String {
        format!("{}.api.riotgames.com", self.region)
    }
    pub fn my_puuid(&self) -> String {
        self.st.lock().unwrap().my_puuid.clone()
    }
    /// Annule le chargement de la selection en cours (sortie de selection ou debut de partie)
    pub fn reset_lobby(&self) {
        self.st.lock().unwrap().lobby_id.clear();
        self.lobby_run.fetch_add(1, Ordering::SeqCst);
    }

    pub async fn get(&self, host: &str, url_path: &str) -> Resp {
        let wait = {
            let mut all = self.next_at.lock().unwrap();
            let now = Instant::now();
            let n = all.entry(host.to_string()).or_insert(now);
            let w = n.saturating_duration_since(now);
            *n = (*n).max(now) + gap();
            w
        };
        if !wait.is_zero() {
            tokio::time::sleep(wait).await;
        }
        for _ in 0..3 {
            let p = self.pause.lock().unwrap().get(host).map(|t| t.saturating_duration_since(Instant::now())).unwrap_or_default();
            if !p.is_zero() {
                tokio::time::sleep(p).await;
            }
            let res = self.once(host, url_path).await;
            if res.status == 429 {
                let s = res.retry.unwrap_or(10.0).clamp(1.0, 120.0);
                log(&format!("Riot : limite atteinte sur {host}, pause {s}s"));
                let until = Instant::now() + Duration::from_secs_f64(s);
                self.pause.lock().unwrap().insert(host.to_string(), until);
                self.next_at.lock().unwrap().insert(host.to_string(), until);
                continue;
            }
            return res;
        }
        Resp {
            status: 429,
            json: Value::Null,
            retry: None,
        }
    }

    async fn once(&self, host: &str, url_path: &str) -> Resp {
        match self
            .http
            .get(format!("https://{host}{url_path}"))
            .header("X-Riot-Token", self.key())
            .send()
            .await
        {
            Ok(r) => {
                let status = r.status().as_u16();
                let retry = r.headers().get("retry-after").and_then(|h| h.to_str().ok()).and_then(|s| s.parse().ok());
                let json = r.json::<Value>().await.unwrap_or(Value::Null);
                Resp { status, json, retry }
            }
            Err(e) => {
                let _ = e;
                Resp {
                    status: 0,
                    json: Value::Null,
                    retry: None,
                }
            }
        }
    }

    fn emit(&self) {
        let profiles = self.st.lock().unwrap().profiles.clone();
        let _ = self.app.emit("profiles", json!({ "down": self.down.load(Ordering::SeqCst), "profiles": profiles }));
    }
    fn set_profile(&self, k: &str, v: Value) {
        self.st.lock().unwrap().profiles.insert(k.to_string(), v);
    }
    fn patch_profile(&self, k: &str, add: &Value) {
        let mut st = self.st.lock().unwrap();
        let e = st.profiles.entry(k.to_string()).or_insert_with(|| json!({}));
        if !e.is_object() {
            *e = json!({});
        }
        if let (Some(o), Some(a)) = (e.as_object_mut(), add.as_object()) {
            for (kk, vv) in a {
                o.insert(kk.clone(), vv.clone());
            }
        }
    }

    /// Appel au serveur ATMapp (il detient la cle Riot ; l'appli n'en a pas). None en cas d'erreur.
    async fn srv(&self, path_q: &str) -> Option<Value> {
        let base = self.server.as_deref()?;
        // le serveur peut attendre la cle Riot (limite de debit) : delai long
        let r = self.http.get(format!("{base}{path_q}")).timeout(Duration::from_secs(150)).send().await;
        let r = match r {
            Ok(r) => r,
            Err(_) => {
                log("Serveur ATMapp injoignable.");
                if !self.down.swap(true, Ordering::SeqCst) {
                    self.emit();
                }
                return None;
            }
        };
        if self.down.swap(false, Ordering::SeqCst) {
            self.emit();
        }
        let status = r.status().as_u16();
        let v = r.json::<Value>().await.unwrap_or(Value::Null);
        if status == 200 {
            Some(v)
        } else {
            log(&format!("Serveur ATMapp : erreur {status} ({})", vs(&v, "error")));
            None
        }
    }

    /// Appele a chaque mise a jour de la partie : ne lance le travail qu'une fois par partie
    /// (nouvel essai 45 s apres un echec, jamais plus vite : le serveur limite les requetes par adresse).
    pub fn ensure(self: &Arc<Self>, game: &Value) {
        if !game["allPlayers"].is_array() || !self.has_key() {
            return;
        }
        let mut keys: Vec<String> = arr(&game["allPlayers"]).iter().map(pk).filter(|k| !k.is_empty()).collect();
        keys.sort();
        let id = keys.join(",");
        let run = {
            let mut st = self.st.lock().unwrap();
            let retry = st.retry_at.map(|t| Instant::now() >= t).unwrap_or(false);
            if id.is_empty() || (id == st.game_id && !retry) {
                return;
            }
            st.game_id = id;
            st.retry_at = None;
            st.profiles.clear();
            self.run_id.fetch_add(1, Ordering::SeqCst) + 1
        };
        self.busy.store(true, Ordering::SeqCst);
        let me = self.clone();
        let game = game.clone();
        tauri::async_runtime::spawn(async move {
            if !me.run(&game, run).await && !me.cancelled(run) {
                me.st.lock().unwrap().retry_at = Some(Instant::now() + Duration::from_secs(45));
            }
            me.busy.store(false, Ordering::SeqCst);
        });
    }

    fn cancelled(&self, run: u64) -> bool {
        run != self.run_id.load(Ordering::SeqCst)
    }

    /// Parties recues du serveur (format reduit) : gardees dans le cache local, rend la liste des identifiants
    fn keep(&self, r: &Value) -> Vec<String> {
        let mut st = self.st.lock().unwrap();
        for m in arr(&r["matches"]) {
            st.cache.insert(vs(m, "id").to_string(), trim(&info_of(m)));
        }
        ids_of(&r["ids"])
    }

    /// Profils des 10 joueurs via le serveur ATMapp : partie en direct (puuid, rangs, Perspicacite cosmique),
    /// puis les dernieres parties de chacun. Rend false si une partie des profils n'a pas pu etre chargee.
    async fn run(&self, game: &Value, run: u64) -> bool {
        let players = arr(&game["allPlayers"]);
        let me = &game["activePlayer"];
        let my_rid = if !vs(me, "riotId").is_empty() {
            vs(me, "riotId").to_string()
        } else {
            format!("{}#{}", vs(me, "riotIdGameName"), vs(me, "riotIdTagLine"))
        };
        let my_key = my_rid.to_lowercase();
        for p in players {
            self.set_profile(&pk(p), json!({ "loading": true, "name": or(vs(p, "riotIdGameName"), vs(p, "summonerName")) }));
        }
        self.emit();
        let plat = self.platform.clone();
        let gm = vs(&game["gameData"], "gameMode");
        let special: i64 = match gm {
            "CHERRY" => 1700,
            "KIWI" => 2400,
            _ => 0,
        }; // Arena / ARAM Mayhem : historique du mode (pas de rang, et le spectateur de Riot ne les montre pas)
        let mut ok = true;
        let mut puuids: HashMap<String, String> = HashMap::new();
        let mut perks: HashMap<String, bool> = HashMap::new();
        let mut ranks: HashMap<String, Value> = HashMap::new();
        // 1) la partie en direct : les 10 puuid et rangs en une requete
        if special == 0 && my_rid.contains('#') {
            match self.srv(&format!("/api/live?region={plat}&id={}", urlencoding::encode(&my_rid))).await {
                Some(lv) => {
                    for q in arr(&lv["players"]) {
                        let pu = vs(q, "puuid");
                        if pu.is_empty() {
                            continue;
                        }
                        let rid = format!("{}#{}", vs(q, "name"), vs(q, "tag")).to_lowercase();
                        puuids.insert(rid.clone(), pu.to_string());
                        perks.insert(rid.clone(), vb(q, "cosmic"));
                        let solo = arr(&q["ranks"]).iter().find(|r| vs(r, "queue") == "Solo/Duo").cloned().unwrap_or(Value::Null);
                        ranks.insert(rid, solo);
                    }
                }
                None => ok = false,
            }
        }
        if self.cancelled(run) {
            return true;
        }
        // 2) dernieres parties de chaque joueur (moi en premier)
        let mut order: Vec<&Value> = players.iter().collect();
        order.sort_by_key(|p| if pk(p) == my_key { 0 } else { 1 });
        let (q, cnt) = if special != 0 { (special, ARENA_N) } else { (420, MATCHES) };
        for p in &order {
            let k = pk(p);
            if self.cancelled(run) {
                return true;
            }
            let who = match puuids.get(&k) {
                Some(pu) => format!("puuid={pu}"),
                None if !vs(p, "riotIdGameName").is_empty() && !vs(p, "riotIdTagLine").is_empty() => {
                    format!("id={}", urlencoding::encode(&format!("{}#{}", vs(p, "riotIdGameName"), vs(p, "riotIdTagLine"))))
                }
                None => {
                    self.set_profile(&k, json!({ "error": "notfound" }));
                    continue;
                }
            };
            let Some(r) = self.srv(&format!("/api/recent?region={plat}&{who}&queue={q}&count={cnt}")).await else {
                ok = false;
                self.set_profile(&k, json!({ "error": "down" }));
                self.emit();
                continue;
            };
            let pu = vs(&r, "puuid").to_string();
            puuids.insert(k.clone(), pu.clone());
            if k == my_key {
                self.st.lock().unwrap().my_puuid = pu.clone();
            }
            let list = self.keep(&r);
            let mut prof = {
                let s = self.st.lock().unwrap();
                if special != 0 {
                    json!({ "n": 0, "arena": arena_stats(&s.cache, &pu, &list, special), "special": special })
                } else {
                    stats(&s.cache, &pu, &list)
                }
            };
            prof["loading"] = json!(false);
            prof["name"] = json!(vs(p, "riotIdGameName"));
            if let Some(c) = perks.get(&k) {
                prof["cosmic"] = json!(c);
            }
            if let Some(solo) = ranks.get(&k) {
                solo_into(&mut prof, solo);
            }
            self.set_profile(&k, prof);
            self.emit();
        }
        // 3) rangs manquants (partie absente du spectateur) : une requete pour tous
        if special == 0 {
            let miss: Vec<(String, String)> = order.iter().map(|p| pk(p)).filter(|k| !ranks.contains_key(k)).filter_map(|k| puuids.get(&k).map(|pu| (k, pu.clone()))).collect();
            if !miss.is_empty() && !self.cancelled(run) {
                let list: Vec<&str> = miss.iter().map(|(_, pu)| pu.as_str()).collect();
                if let Some(rk) = self.srv(&format!("/api/ranks?region={plat}&puuids={}", list.join(","))).await {
                    for (k, pu) in &miss {
                        let mut add = json!({});
                        solo_into(&mut add, &rk[pu.as_str()]);
                        self.patch_profile(k, &add);
                    }
                    self.emit();
                }
            }
        }
        self.save_cache();
        let label = match special {
            1700 => " (Arena)",
            2400 => " (Mayhem)",
            _ => "",
        };
        log(&format!("Profils de la partie charges via le serveur{label}{}.", if ok { "" } else { " (incomplets, nouvel essai dans 45 s)" }));
        ok
    }

    /// Derniere partie d'un joueur (resultat, KDA, degats...) : sert a l'historique de fin de partie
    pub async fn latest_match(&self, puuid: &str) -> Option<Value> {
        let r = self.srv(&format!("/api/recent?region={}&puuid={puuid}&count=1", self.platform)).await?;
        let m = arr(&r["matches"]).first()?.clone();
        let id = vs(&m, "id").to_string();
        let info = info_of(&m);
        let me = arr(&info["participants"]).iter().find(|x| vs(x, "puuid") == puuid)?;
        Some(json!({
            "id": id, "q": info["queueId"], "win": vb(me, "win"), "pl": me["placement"], "k": me["kills"], "d": me["deaths"], "a": me["assists"], "c": me["championName"],
            "cs": vi(me, "totalMinionsKilled") + vi(me, "neutralMinionsKilled"), "dm": me["totalDamageDealtToChampions"], "v": me["visionScore"],
            "g": me["goldEarned"], "mins": vf(&info, "gameDuration") / 60.0, "players": scoreboard(&info), "me": puuid
        }))
    }

    /// Selection des champions : rang et stats des allies (puuid fournis par le client), via le serveur ATMapp
    pub async fn lobby(&self, list: Vec<Value>) {
        if !self.has_key() || list.is_empty() {
            return;
        }
        let mut sorted: Vec<&str> = list.iter().map(|x| vs(x, "puuid")).collect();
        sorted.sort();
        let id = sorted.join(",");
        {
            let mut st = self.st.lock().unwrap();
            if id == st.lobby_id {
                return;
            }
            st.lobby_id = id;
        }
        let run = self.lobby_run.fetch_add(1, Ordering::SeqCst) + 1;
        let mut list = list;
        let mut out: Map<String, Value> = Map::new();
        let emit = |list: &Vec<Value>, out: &Map<String, Value>| {
            let v: Vec<Value> = list
                .iter()
                .map(|x| {
                    let mut y = x.clone();
                    y["prof"] = if vs(x, "puuid").is_empty() || x["visible"] == json!(false) { json!({ "hidden": true }) } else { out.get(vs(x, "puuid")).cloned().unwrap_or(json!({ "loading": true })) };
                    y
                })
                .collect();
            let _ = self.app.emit("lobby", v);
        };
        emit(&list, &out);
        let plat = self.platform.clone();
        // joueur anonyme (pseudo cache par le client) : aucune recherche, on affiche seulement son champion
        let shown: Vec<String> = list.iter().filter(|x| x["visible"] != json!(false)).map(|x| vs(x, "puuid").to_string()).filter(|p| !p.is_empty()).collect();
        let ranks = if shown.is_empty() { Value::Null } else { self.srv(&format!("/api/ranks?region={plat}&puuids={}", shown.join(","))).await.unwrap_or(Value::Null) };
        for i in 0..list.len() {
            if self.lobby_run.load(Ordering::SeqCst) != run {
                return;
            }
            let pu = vs(&list[i], "puuid").to_string();
            if !shown.contains(&pu) {
                list[i]["hidden"] = json!(true);
                continue;
            }
            let mut prof = json!({ "loading": true });
            if ranks.is_object() {
                solo_into(&mut prof, &ranks[pu.as_str()]);
            }
            out.insert(pu.clone(), prof.clone());
            emit(&list, &out);
            let Some(r) = self.srv(&format!("/api/recent?region={plat}&puuid={pu}&queue=420&count={MATCHES}&name=1")).await else {
                prof["loading"] = json!(false);
                out.insert(pu, prof);
                emit(&list, &out);
                continue;
            };
            if !vs(&r, "gameName").is_empty() {
                list[i]["name"] = r["gameName"].clone();
                list[i]["tag"] = r["tagLine"].clone();
            }
            let mids = self.keep(&r);
            let s = {
                let st = self.st.lock().unwrap();
                stats(&st.cache, &pu, &mids)
            };
            if let (Some(o), Some(a)) = (prof.as_object_mut(), s.as_object()) {
                for (kk, vv) in a {
                    o.insert(kk.clone(), vv.clone());
                }
                o.insert("loading".into(), json!(false));
            }
            out.insert(pu, prof);
            emit(&list, &out);
        }
        self.save_cache();
    }

    pub fn save_cache(&self) {
        let data = {
            let mut st = self.st.lock().unwrap();
            let n = st.cache.len();
            if n > 1500 {
                st.cache.drain(..n - 1500);
            }
            serde_json::to_string(&json!({ "matches": st.cache }))
        };
        if let Ok(s) = data {
            let _ = std::fs::write(&self.cache_file, s);
        }
    }
}

#[cfg(test)]
mod score_test {
    #[test]
    fn tableau() {
        let mk = |i: i64, win: bool, k: i64, d: i64, a: i64, dm: i64, cs: i64, v: i64| serde_json::json!({ "puuid": format!("p{i}"), "riotIdGameName": format!("J{i}"), "teamId": if win { 100 } else { 200 }, "win": win,
            "kills": k, "deaths": d, "assists": a, "totalDamageDealtToChampions": dm, "goldEarned": 9000 + k * 400, "visionScore": v, "totalMinionsKilled": cs, "neutralMinionsKilled": 0, "championName": "Ahri" });
        let info = serde_json::json!({ "gameDuration": 1800, "participants": [
            mk(1, true, 12, 2, 8, 32000, 240, 25), mk(2, true, 3, 4, 15, 12000, 40, 70), mk(3, true, 5, 3, 9, 21000, 180, 20), mk(4, true, 6, 5, 7, 24000, 260, 18), mk(5, true, 2, 6, 10, 15000, 170, 22),
            mk(6, false, 7, 6, 3, 28000, 230, 21), mk(7, false, 1, 8, 6, 9000, 30, 60), mk(8, false, 4, 7, 5, 18000, 200, 15), mk(9, false, 3, 5, 4, 16000, 190, 17), mk(10, false, 2, 7, 6, 13000, 150, 19)] });
        for p in super::scoreboard(&info) {
            println!("{} {} {}/{}/{} score {} {}{}", p["name"], if p["win"].as_bool().unwrap() { "V" } else { "D" }, p["k"], p["d"], p["a"], p["score"], if p["mvp"].as_bool().unwrap() { "MVP" } else { "" }, if p["ace"].as_bool().unwrap() { "ACE" } else { "" });
        }
    }

    /// Partie reduite du serveur (/api/recent) -> format Riot -> trim, stats et tableau de fin de partie
    #[test]
    fn partie_du_serveur() {
        let p = |u: &str, team: i64, win: bool, k: i64, pl: i64| serde_json::json!({ "puuid": u, "name": u, "tag": "EUW", "team": team, "pos": "MIDDLE", "champ": "Ahri",
            "k": k, "d": 2, "a": 3, "cs": 180, "gold": 9000, "dmg": 20000, "vision": 20, "win": win, "level": 15, "items": [3089, 0, 0, 0, 0, 0, 3340], "pl": pl, "taken": 15000 });
        let m = serde_json::json!({ "id": "EUW1_1", "queue": 1700, "dur": 1200.0, "p": [p("a", 100, true, 8, 1), p("b", 200, false, 2, 4)] });
        let info = super::info_of(&m);
        let t = super::trim(&info);
        assert_eq!((t.mins, t.p[0].u.as_str(), t.p[0].k, t.p[0].pl, t.p[0].q, t.p[0].cs), (20.0, "a", 8, 1, 1700, 180));
        let mut cache = indexmap::IndexMap::new();
        cache.insert("EUW1_1".to_string(), t);
        let a = super::arena_stats(&cache, "a", &["EUW1_1".into()], 1700);
        assert_eq!((a["n"].as_i64(), a["pl"].as_f64()), (Some(1), Some(1.0)));
        let sb = super::scoreboard(&info);
        assert_eq!((sb[0]["items"][0].as_i64(), sb[0]["dt"].as_i64(), sb[0]["mvp"].as_bool()), (Some(3089), Some(15000), Some(true)));
    }
}
