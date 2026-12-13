// Profils des joueurs via l'API officielle Riot (cle dans donnees/riotkey.txt).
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

/// Ecrit l'heure dans donnees/site-busy : Collector fait une pause de 90 s pour laisser la cle a ATMapp.
pub fn mark_shared_busy() {
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
    let _ = std::fs::write(path("site-busy"), now.to_string());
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
    used_key: String,
    cache: IndexMap<String, Trim>,
    my_puuid: String,
    lobby_id: String,
}

pub struct Riot {
    app: AppHandle,
    key_file: PathBuf,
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

fn ids_of(v: &Value) -> Vec<String> {
    arr(v).iter().filter_map(|x| x.as_str().map(String::from)).collect()
}

impl Riot {
    pub fn new(app: AppHandle, platform: &str) -> Arc<Self> {
        let cache_file = path("riot-cache.json");
        let cache = std::fs::read_to_string(&cache_file)
            .ok()
            .and_then(|s| serde_json::from_str::<CacheFile>(&s).ok())
            .unwrap_or_default()
            .matches;
        let http = reqwest::Client::builder().timeout(Duration::from_secs(8)).build().expect("client http");
        Arc::new(Riot {
            app,
            key_file: path("riotkey.txt"),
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
                used_key: String::new(),
                cache,
                my_puuid: String::new(),
                lobby_id: String::new(),
            }),
            collector: OnceLock::new(),
        })
    }

    pub fn key(&self) -> String {
        if let Ok(k) = std::env::var("RIOT_API_KEY") {
            if !k.trim().is_empty() {
                return k.trim().to_string();
            }
        }
        std::fs::read_to_string(&self.key_file).map(|s| s.trim().to_string()).unwrap_or_default()
    }
    pub fn has_key(&self) -> bool {
        !self.key().is_empty()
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
        let _ = self.app.emit("profiles", json!({ "hasKey": self.has_key(), "profiles": profiles }));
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

    fn on_info(&self, id: &str, info: &Value) {
        if let Some(c) = self.collector.get() {
            c.add_info(id, info);
        }
    }

    /// Appele a chaque mise a jour de la partie : ne lance le travail qu'une fois par partie.
    pub fn ensure(self: &Arc<Self>, game: &Value) {
        if !game["allPlayers"].is_array() || !self.has_key() {
            return;
        }
        let mut keys: Vec<String> = arr(&game["allPlayers"]).iter().map(pk).filter(|k| !k.is_empty()).collect();
        keys.sort();
        let id = keys.join(",");
        let k = self.key();
        let run = {
            let mut st = self.st.lock().unwrap();
            if k != st.used_key {
                st.used_key = k; // nouvelle cle : on relance sans redemarrer l'app
                st.game_id.clear();
            }
            if id.is_empty() || id == st.game_id {
                return;
            }
            st.game_id = id;
            st.profiles.clear();
            self.run_id.fetch_add(1, Ordering::SeqCst) + 1
        };
        self.busy.store(true, Ordering::SeqCst);
        mark_shared_busy(); // Collector (autre programme) se met en pause pendant ce chargement
        let me = self.clone();
        let game = game.clone();
        tauri::async_runtime::spawn(async move {
            me.run(&game, run).await;
            me.busy.store(false, Ordering::SeqCst);
        });
    }

    fn cancelled(&self, run: u64) -> bool {
        run != self.run_id.load(Ordering::SeqCst)
    }

    async fn run(&self, game: &Value, run: u64) {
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

        let mut puuids: HashMap<String, String> = HashMap::new();
        let mut perks: HashMap<String, bool> = HashMap::new();
        // 1) mon puuid, puis la partie en cours (donne les 10 puuid d'un coup)
        let mut parts = my_rid.split('#');
        let (mn, mt) = (parts.next().unwrap_or(""), parts.next().unwrap_or(""));
        if !mn.is_empty() && !mt.is_empty() {
            let a = self
                .get(
                    &self.reg(),
                    &format!("/riot/account/v1/accounts/by-riot-id/{}/{}", urlencoding::encode(mn), urlencoding::encode(mt)),
                )
                .await;
            if a.status == 200 {
                puuids.insert(my_key.clone(), vs(&a.json, "puuid").to_string());
            } else if a.status == 401 || a.status == 403 {
                self.fail(&format!("cle Riot refusee ({}) : regenere-la", a.status));
                return;
            } else {
                log(&format!("Riot : compte introuvable ({})", a.status));
            }
        }
        if self.cancelled(run) {
            return;
        }
        if let Some(mp) = puuids.get(&my_key).cloned() {
            let s = self.get(&self.plat(), &format!("/lol/spectator/v5/active-games/by-summoner/{mp}")).await;
            if s.status == 200 && s.json["participants"].is_array() {
                for q in arr(&s.json["participants"]) {
                    let rid = vs(q, "riotId").to_lowercase();
                    if rid.is_empty() {
                        continue;
                    }
                    puuids.insert(rid.clone(), vs(q, "puuid").to_string());
                    let has = arr(&q["perks"]["perkIds"]).iter().any(|x| num(x) as i64 == 8347); // Perspicacite cosmique
                    perks.insert(rid, has);
                }
            } else {
                log(&format!("Riot : spectateur indisponible ({})", s.status));
            }
        }
        // 2) les joueurs manquants, un par un
        for p in players {
            let k = pk(p);
            if puuids.contains_key(&k) || vs(p, "riotIdGameName").is_empty() || vs(p, "riotIdTagLine").is_empty() {
                continue;
            }
            if self.cancelled(run) {
                return;
            }
            let a = self
                .get(
                    &self.reg(),
                    &format!(
                        "/riot/account/v1/accounts/by-riot-id/{}/{}",
                        urlencoding::encode(vs(p, "riotIdGameName")),
                        urlencoding::encode(vs(p, "riotIdTagLine"))
                    ),
                )
                .await;
            if a.status == 200 {
                puuids.insert(k, vs(&a.json, "puuid").to_string());
            }
        }
        // 3) rang + liste des parties (tous les joueurs d'abord, moi en premier), puis le detail des parties
        let gm = vs(&game["gameData"], "gameMode");
        let special: i64 = match gm {
            "CHERRY" => 1700,
            "KIWI" => 2400,
            _ => 0,
        }; // Arena / ARAM Mayhem : historique du mode
        if let Some(mp) = puuids.get(&my_key) {
            self.st.lock().unwrap().my_puuid = mp.clone();
        }
        let mut order: Vec<&Value> = players.iter().collect();
        order.sort_by_key(|p| if pk(p) == my_key { 0 } else { 1 });
        let mut ids: HashMap<String, Vec<String>> = HashMap::new();
        for p in &order {
            let k = pk(p);
            if self.cancelled(run) {
                return;
            }
            let Some(pu) = puuids.get(&k).cloned() else {
                self.set_profile(&k, json!({ "error": "joueur introuvable" }));
                continue;
            };
            let mut prof = json!({ "loading": true, "name": vs(p, "riotIdGameName") });
            if let Some(c) = perks.get(&k) {
                prof["cosmic"] = json!(c);
            }
            if special != 0 {
                prof["special"] = json!(special);
            } else {
                let lg = self.get(&self.plat(), &format!("/lol/league/v4/entries/by-puuid/{pu}")).await;
                if lg.status == 200 {
                    if let Some(solo) = arr(&lg.json).iter().find(|e| vs(e, "queueType") == "RANKED_SOLO_5x5") {
                        prof["tier"] = solo["tier"].clone();
                        prof["div"] = solo["rank"].clone();
                        prof["lp"] = solo["leaguePoints"].clone();
                        prof["wins"] = solo["wins"].clone();
                        prof["losses"] = solo["losses"].clone();
                    } else {
                        prof["tier"] = json!("UNRANKED");
                    }
                }
            }
            self.set_profile(&k, prof);
            let q = if special != 0 { special } else { 420 };
            let cnt = if special != 0 { ARENA_N } else { MATCHES };
            let ml = self
                .get(&self.reg(), &format!("/lol/match/v5/matches/by-puuid/{pu}/ids?queue={q}&count={cnt}"))
                .await;
            ids.insert(k, if ml.status == 200 { ids_of(&ml.json) } else { vec![] });
            self.emit();
        }
        for p in &order {
            let k = pk(p);
            let Some(pu) = puuids.get(&k) else { continue };
            let list = ids.get(&k).cloned().unwrap_or_default();
            for id in &list {
                if self.cancelled(run) {
                    return;
                }
                if !self.st.lock().unwrap().cache.contains_key(id) {
                    let m = self.get(&self.reg(), &format!("/lol/match/v5/matches/{id}")).await;
                    if m.status == 200 && m.json["info"].is_object() {
                        self.st.lock().unwrap().cache.insert(id.clone(), trim(&m.json["info"]));
                        self.on_info(id, &m.json["info"]); // nourrit aussi la base de statistiques
                    }
                }
            }
            let st = {
                let s = self.st.lock().unwrap();
                if special != 0 {
                    json!({ "n": 0, "arena": arena_stats(&s.cache, pu, &list, special) })
                } else {
                    stats(&s.cache, pu, &list)
                }
            };
            let mut add = st;
            add["loading"] = json!(false);
            self.patch_profile(&k, &add);
            self.emit();
        }
        self.save_cache();
        if special != 0 {
            if let Some(c) = self.collector.get() {
                c.seed_arena(puuids.values().cloned().collect(), special);
            }
        }
        let label = match special {
            1700 => " (Arena)",
            2400 => " (Mayhem)",
            _ => "",
        };
        log(&format!("Riot : profils de la partie charges{label}."));
    }

    /// Derniere partie d'un joueur (resultat, KDA, degats...) : sert a l'historique de fin de partie
    pub async fn latest_match(&self, puuid: &str) -> Option<Value> {
        let ml = self.get(&self.reg(), &format!("/lol/match/v5/matches/by-puuid/{puuid}/ids?count=1")).await;
        let id = ml.json[0].as_str()?.to_string();
        if ml.status != 200 {
            return None;
        }
        let m = self.get(&self.reg(), &format!("/lol/match/v5/matches/{id}")).await;
        if m.status != 200 || !m.json["info"].is_object() {
            return None;
        }
        let info = &m.json["info"];
        let me = arr(&info["participants"]).iter().find(|x| vs(x, "puuid") == puuid)?;
        self.on_info(&id, info);
        let pl = {
            let p = vi(me, "placement");
            if p != 0 {
                p
            } else {
                vi(me, "subteamPlacement")
            }
        };
        Some(json!({
            "id": id, "q": info["queueId"], "win": vb(me, "win"), "pl": pl, "k": me["kills"], "d": me["deaths"], "a": me["assists"], "c": me["championName"],
            "cs": vi(me, "totalMinionsKilled") + vi(me, "neutralMinionsKilled"), "dm": me["totalDamageDealtToChampions"], "v": me["visionScore"],
            "g": me["goldEarned"], "mins": vf(info, "gameDuration") / 60.0, "players": scoreboard(info), "me": puuid
        }))
    }

    /// Selection des champions : rang et stats des allies (puuid fournis par le client)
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
        for i in 0..list.len() {
            if self.lobby_run.load(Ordering::SeqCst) != run {
                return;
            }
            let pu = vs(&list[i], "puuid").to_string();
            // joueur anonyme (pseudo cache par le client) : aucune recherche, on affiche seulement son champion
            if pu.is_empty() || list[i]["visible"] == json!(false) {
                list[i]["hidden"] = json!(true);
                continue;
            }
            let mut prof = json!({ "loading": true });
            out.insert(pu.clone(), prof.clone());
            let ac = self.get(&self.reg(), &format!("/riot/account/v1/accounts/by-puuid/{pu}")).await;
            if ac.status == 200 {
                list[i]["name"] = ac.json["gameName"].clone();
                list[i]["tag"] = ac.json["tagLine"].clone();
            }
            let lg = self.get(&self.plat(), &format!("/lol/league/v4/entries/by-puuid/{pu}")).await;
            if lg.status == 200 {
                if let Some(solo) = arr(&lg.json).iter().find(|e| vs(e, "queueType") == "RANKED_SOLO_5x5") {
                    prof["tier"] = solo["tier"].clone();
                    prof["div"] = solo["rank"].clone();
                    prof["lp"] = solo["leaguePoints"].clone();
                    prof["wins"] = solo["wins"].clone();
                    prof["losses"] = solo["losses"].clone();
                } else {
                    prof["tier"] = json!("UNRANKED");
                }
            }
            out.insert(pu.clone(), prof.clone());
            emit(&list, &out);
            let ml = self
                .get(&self.reg(), &format!("/lol/match/v5/matches/by-puuid/{pu}/ids?queue=420&count={MATCHES}"))
                .await;
            let mids = if ml.status == 200 { ids_of(&ml.json) } else { vec![] };
            for mid in &mids {
                if self.lobby_run.load(Ordering::SeqCst) != run {
                    return;
                }
                if !self.st.lock().unwrap().cache.contains_key(mid) {
                    let m = self.get(&self.reg(), &format!("/lol/match/v5/matches/{mid}")).await;
                    if m.status == 200 && m.json["info"].is_object() {
                        self.st.lock().unwrap().cache.insert(mid.clone(), trim(&m.json["info"]));
                        self.on_info(mid, &m.json["info"]);
                    }
                }
            }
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

    fn fail(&self, msg: &str) {
        log(&format!("Riot : {msg}"));
        {
            let mut st = self.st.lock().unwrap();
            for v in st.profiles.values_mut() {
                *v = json!({ "error": msg });
            }
        }
        self.emit();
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
}
