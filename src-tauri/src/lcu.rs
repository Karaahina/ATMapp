// Lecture de la selection des champions via l'API locale du client League (127.0.0.1, lecture seule).
// Le client donne son port et son jeton dans sa ligne de commande : on les lit directement dans la
// liste des processus (plus besoin de lancer PowerShell). Rien n'est envoye au jeu.
use crate::util::*;
use base64::Engine;
use serde_json::{json, Value};
use std::sync::Mutex;
use std::time::{Duration, Instant};

pub struct Lcu {
    http: reqwest::Client,
    cred: Mutex<Option<(u16, String)>>,
    next_discover: Mutex<Instant>,
}

pub struct Session {
    pub phase: String,
    pub me: Value,
    pub players: Vec<Value>, // { puuid, championId, pos, cell, locked, s1, s2 }
    pub enemies: Vec<i64>,   // champions adverses deja montres
    pub bans: Vec<i64>,
}

fn discover() -> Option<(u16, String)> {
    use sysinfo::{ProcessRefreshKind, ProcessesToUpdate, System, UpdateKind};
    let mut sys = System::new();
    sys.refresh_processes_specifics(ProcessesToUpdate::All, true, ProcessRefreshKind::nothing().with_cmd(UpdateKind::Always));
    for p in sys.processes().values() {
        if !p.name().to_string_lossy().eq_ignore_ascii_case("LeagueClientUx.exe") {
            continue;
        }
        let mut port = None;
        let mut tok = None;
        for a in p.cmd() {
            let a = a.to_string_lossy();
            let a = a.trim_matches('"');
            if let Some(v) = a.strip_prefix("--app-port=") {
                port = v.parse::<u16>().ok();
            } else if let Some(v) = a.strip_prefix("--remoting-auth-token=") {
                tok = Some(v.to_string());
            }
        }
        if let (Some(p), Some(t)) = (port, tok) {
            return Some((p, t));
        }
    }
    None
}

impl Lcu {
    pub fn new() -> Self {
        let http = reqwest::Client::builder()
            .danger_accept_invalid_certs(true) // certificat local de League (auto-signe)
            .no_proxy()
            .timeout(Duration::from_millis(2000))
            .build()
            .expect("client http local");
        Lcu {
            http,
            cred: Mutex::new(None),
            next_discover: Mutex::new(Instant::now()),
        }
    }

    async fn req(&self, path: &str) -> (u16, Value) {
        let Some((port, token)) = self.cred.lock().unwrap().clone() else {
            return (0, Value::Null);
        };
        let auth = base64::engine::general_purpose::STANDARD.encode(format!("riot:{token}"));
        match self
            .http
            .get(format!("https://127.0.0.1:{port}{path}"))
            .header("Authorization", format!("Basic {auth}"))
            .send()
            .await
        {
            Ok(r) => {
                let st = r.status().as_u16();
                let j = r.json::<Value>().await.unwrap_or(Value::Null);
                (st, j)
            }
            Err(_) => (0, Value::Null),
        }
    }

    /// Requete quelconque vers le client (ecriture : runes, sorts, sets d'objets).
    /// Trouve le client League a la demande (Collections, compte, Regarder...) : ne depend plus de la
    /// selection des champions, qui seule cherchait le client jusqu'ici.
    async fn ensure(&self, force: bool) -> Option<(u16, String)> {
        if !force {
            if let Some(c) = self.cred.lock().unwrap().clone() {
                return Some(c);
            }
        }
        let c = tauri::async_runtime::spawn_blocking(discover).await.ok().flatten();
        if c.is_some() && self.cred.lock().unwrap().is_none() {
            log("Client LoL detecte.");
        }
        *self.cred.lock().unwrap() = c.clone();
        c
    }

    pub async fn send(&self, method: &str, path: &str, body: Option<Value>) -> (u16, Value) {
        let had = self.cred.lock().unwrap().is_some();
        let r = self.send_once(method, path, body.clone()).await;
        // client relance (nouveau port) ou pas encore trouve : on le recherche une fois et on reessaie
        if r.0 == 0 {
            if self.ensure(had).await.is_some() {
                return self.send_once(method, path, body).await;
            }
        }
        r
    }

    async fn send_once(&self, method: &str, path: &str, body: Option<Value>) -> (u16, Value) {
        let Some((port, token)) = self.cred.lock().unwrap().clone() else {
            return (0, Value::Null);
        };
        let auth = base64::engine::general_purpose::STANDARD.encode(format!("riot:{token}"));
        let m = reqwest::Method::from_bytes(method.as_bytes()).unwrap_or(reqwest::Method::GET);
        let mut rq = self
            .http
            .request(m, format!("https://127.0.0.1:{port}{path}"))
            .header("Authorization", format!("Basic {auth}"));
        if let Some(b) = body {
            rq = rq.json(&b);
        }
        match rq.send().await {
            Ok(r) => {
                let st = r.status().as_u16();
                let j = r.json::<Value>().await.unwrap_or(Value::Null);
                (st, j)
            }
            Err(_) => (0, Value::Null),
        }
    }

    /// Champions possedes (pour ne suggerer que des champions jouables)
    pub async fn owned(&self) -> Vec<i64> {
        let (st, v) = self.send("GET", "/lol-champions/v1/owned-champions-minimal", None).await;
        if st != 200 {
            return vec![];
        }
        arr(&v)
            .iter()
            .filter(|c| c["ownership"]["owned"].as_bool().unwrap_or(false) || c["freeToPlay"].as_bool().unwrap_or(false))
            .filter_map(|c| c["id"].as_i64())
            .collect()
    }

    /// Importe le build dans le client : page de runes, sorts d'invocateur et set d'objets.
    pub async fn import(&self, champ_key: i64, champ_name: &str, page: Option<Value>, spells: Option<(i64, i64)>, blocks: Vec<Value>) -> Value {
        let mut out = serde_json::Map::new();
        // -- runes : on remplace la page ATM precedente, sinon la page actuelle si toutes les pages sont prises
        if let Some(pg) = page {
            let body = json!({ "name": format!("ATM {champ_name}"), "primaryStyleId": pg["primary"], "subStyleId": pg["sub"], "selectedPerkIds": pg["perks"], "current": true });
            let (_, pages) = self.send("GET", "/lol-perks/v1/pages", None).await;
            for x in arr(&pages) {
                if vs(x, "name").starts_with("ATM") && x["isDeletable"].as_bool().unwrap_or(false) {
                    if let Some(id) = x["id"].as_i64() {
                        self.send("DELETE", &format!("/lol-perks/v1/pages/{id}"), None).await;
                    }
                }
            }
            let (mut st, _) = self.send("POST", "/lol-perks/v1/pages", Some(body.clone())).await;
            if !(200..300).contains(&st) {
                let (_, cur) = self.send("GET", "/lol-perks/v1/currentpage", None).await;
                if cur["isDeletable"].as_bool().unwrap_or(false) {
                    if let Some(id) = cur["id"].as_i64() {
                        self.send("DELETE", &format!("/lol-perks/v1/pages/{id}"), None).await;
                        st = self.send("POST", "/lol-perks/v1/pages", Some(body)).await.0;
                    }
                }
            }
            out.insert("runes".into(), json!((200..300).contains(&st)));
        }
        // -- sorts d'invocateur
        if let Some((a, b)) = spells {
            let (st, _) = self
                .send(
                    "PATCH",
                    "/lol-champ-select/v1/session/my-selection",
                    Some(json!({ "spell1Id": a, "spell2Id": b })),
                )
                .await;
            out.insert("spells".into(), json!((200..300).contains(&st)));
        }
        // -- set d'objets (visible dans la boutique en jeu)
        if !blocks.is_empty() {
            let mut ok = false;
            let (_, me) = self.send("GET", "/lol-summoner/v1/current-summoner", None).await;
            if let Some(sid) = me["summonerId"].as_i64() {
                let path = format!("/lol-item-sets/v1/item-sets/{sid}/sets");
                let (st, mut sets) = self.send("GET", &path, None).await;
                if st == 200 {
                    let mut list: Vec<Value> = arr(&sets["itemSets"]).iter().filter(|x| !vs(x, "title").starts_with("ATM ")).cloned().collect();
                    list.insert(
                        0,
                        json!({
                            "title": format!("ATM {champ_name}"), "type": "custom", "map": "any", "mode": "any", "sortrank": 0, "startedFrom": "blank",
                            "associatedChamps": [champ_key], "associatedMaps": [11, 12], "preferredItemSlots": [], "uid": format!("atm-{champ_key}"),
                            "blocks": blocks,
                        }),
                    );
                    sets["itemSets"] = json!(list);
                    let (st2, _) = self.send("PUT", &path, Some(sets)).await;
                    ok = (200..300).contains(&st2);
                }
            }
            out.insert("items".into(), json!(ok));
        }
        Value::Object(out)
    }

    /// None hors selection, sinon la phase, ma case et les allies.
/// Ecran de chargement : les 10 joueurs de la partie qui demarre (le client est en « InProgress »
    /// avant que le jeu ne reponde sur le port 2999). Mon equipe d'abord.
    pub async fn loading(&self) -> Option<Value> {
        if self.cred.lock().unwrap().is_none() {
            return None;
        }
        let (c, ph) = self.send("GET", "/lol-gameflow/v1/gameflow-phase", None).await;
        if c != 200 || ph.as_str() != Some("InProgress") {
            return None;
        }
        let (_, me) = self.send("GET", "/lol-summoner/v1/current-summoner", None).await;
        let (c, s) = self.send("GET", "/lol-gameflow/v1/session", None).await;
        if c != 200 {
            return None;
        }
        let my = me["puuid"].as_str().unwrap_or("");
        let gd = &s["gameData"];
        let t1 = gd["teamOne"].as_array().cloned().unwrap_or_default();
        let t2 = gd["teamTwo"].as_array().cloned().unwrap_or_default();
        if t1.is_empty() && t2.is_empty() {
            return None;
        }
        let mine_first = t2.iter().any(|p| p["puuid"].as_str() == Some(my));
        let (a, b) = if mine_first { (t2, t1) } else { (t1, t2) };
        let map = |l: &Vec<Value>, side: &str| -> Vec<Value> {
            l.iter()
                .map(|p| json!({ "puuid": p["puuid"], "championId": p["championId"], "pos": p["selectedPosition"].as_str().unwrap_or("").to_lowercase(), "side": side, "me": p["puuid"].as_str() == Some(my) }))
                .collect()
        };
        let mut players = map(&a, "ally");
        players.extend(map(&b, "enemy"));
        Some(json!({ "queue": gd["queue"]["id"], "players": players }))
    }

    pub async fn session(&self) -> Option<Session> {
        if self.cred.lock().unwrap().is_none() {
            {
                let mut nd = self.next_discover.lock().unwrap();
                if Instant::now() < *nd {
                    return None;
                }
                *nd = Instant::now() + Duration::from_secs(20); // on ne relit les processus que toutes les 20 s tant que le client est ferme
            }
            let c = tauri::async_runtime::spawn_blocking(discover).await.ok().flatten();
            if c.is_some() {
                log("Client LoL detecte (selection des champions).");
                *self.cred.lock().unwrap() = c;
            } else {
                return None;
            }
        }
        let (st, s) = self.req("/lol-champ-select/v1/session").await;
        if st == 0 {
            *self.cred.lock().unwrap() = None;
            return None;
        }
        if st != 200 || !s["myTeam"].is_array() {
            return None;
        }
        let players = arr(&s["myTeam"])
            .iter()
            .map(|x| {
                let ch = {
                    let c = vi(x, "championId");
                    if c != 0 {
                        c
                    } else {
                        vi(x, "championPickIntent")
                    }
                };
                // regle Riot : en Classee Solo/Duo, les allies hors de ton groupe sont anonymes pendant la selection.
                // On ne garde leur identite que si le client l'affiche (pseudo visible) ; sinon : champion seulement.
                let shown = vs(x, "nameVisibilityType") != "HIDDEN" && !vs(x, "gameName").is_empty();
                json!({ "puuid": if shown { vs(x, "puuid") } else { "" }, "visible": shown,
                        "name": if shown { vs(x, "gameName") } else { "" }, "tag": if shown { vs(x, "tagLine") } else { "" },
                        "championId": ch, "pos": vs(x, "assignedPosition"), "cell": x["cellId"], "locked": vi(x, "championId") != 0,
                        "s1": x["spell1Id"], "s2": x["spell2Id"] })
            })
            .collect();
        let enemies = arr(&s["theirTeam"])
            .iter()
            .map(|x| {
                let c = vi(x, "championId");
                if c != 0 {
                    c
                } else {
                    vi(x, "championPickIntent")
                }
            })
            .filter(|c| *c > 0)
            .collect();
        let mut bans: Vec<i64> = vec![];
        for b in ["myTeamBans", "theirTeamBans"] {
            bans.extend(arr(&s["bans"][b]).iter().filter_map(|x| x.as_i64()).filter(|c| *c > 0));
        }
        Some(Session {
            phase: vs(&s["timer"], "phase").to_string(),
            me: s["localPlayerCellId"].clone(),
            players,
            enemies,
            bans,
        })
    }
}
