// Parties et timelines, reduites a l'essentiel puis gardees sur le disque (une partie ne change jamais) :
// une partie complete fait ~50 Ko et une timeline ~800 Ko ; ici, quelques Ko chacune.
use crate::riot::{RErr, Riot};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::HashMap;
use std::path::PathBuf;

#[derive(Serialize, Deserialize, Clone, Default)]
#[serde(default)]
pub struct CP {
    pub pid: i64,
    pub puuid: String,
    pub name: String,
    pub tag: String,
    pub team: i64,
    pub pos: String,
    pub champ: String,
    pub k: i64,
    pub d: i64,
    pub a: i64,
    pub cs: i64,
    pub gold: i64,
    pub dmg: i64,
    pub vision: i64,
    pub wards: i64,
    pub ctrl: i64,
    pub solo: i64,
    pub win: bool,
    pub level: i64,
    pub items: Vec<i64>,
    pub spells: Vec<i64>,
    /// rune principale et arbre secondaire (0 pour les parties gardees avant leur ajout)
    pub rune: i64,
    pub sub: i64,
    /// place en Arena (0 ailleurs, et pour les parties gardees avant son ajout) et degats subis (overlay de l'appli)
    pub pl: i64,
    pub taken: i64,
}
#[derive(Serialize, Deserialize, Clone, Default)]
#[serde(default)]
pub struct CMatch {
    pub id: String,
    pub queue: i64,
    pub dur: f64,
    pub ts: i64,
    pub p: Vec<CP>,
}
#[derive(Serialize, Deserialize, Clone, Default, Copy)]
#[serde(default)]
pub struct Fr {
    pub gold: i64,
    pub cs: i64,
    pub xp: i64,
}
#[derive(Serialize, Deserialize, Clone, Default)]
#[serde(default)]
pub struct CTl {
    pub at10: HashMap<String, Fr>,
    pub at15: HashMap<String, Fr>,
    pub early: HashMap<String, i64>, // morts avant 14 min
}

fn i(v: &Value) -> i64 {
    v.as_i64().or_else(|| v.as_f64().map(|f| f as i64)).unwrap_or(0)
}
fn s(v: &Value) -> String {
    v.as_str().unwrap_or("").to_string()
}

pub fn compact_match(id: &str, m: &Value) -> CMatch {
    let info = &m["info"];
    let mut dur = info["gameDuration"].as_f64().unwrap_or(0.0);
    if dur > 100000.0 {
        dur /= 1000.0; // tres vieilles parties : en millisecondes
    }
    CMatch {
        id: id.into(),
        queue: i(&info["queueId"]),
        dur,
        ts: i(&info["gameStartTimestamp"]),
        p: info["participants"]
            .as_array()
            .map(|a| {
                a.iter()
                    .map(|x| CP {
                        pid: i(&x["participantId"]),
                        puuid: s(&x["puuid"]),
                        name: { let n = s(&x["riotIdGameName"]); if n.is_empty() { s(&x["summonerName"]) } else { n } },
                        tag: s(&x["riotIdTagline"]),
                        team: i(&x["teamId"]),
                        pos: s(&x["teamPosition"]),
                        champ: s(&x["championName"]),
                        k: i(&x["kills"]),
                        d: i(&x["deaths"]),
                        a: i(&x["assists"]),
                        cs: i(&x["totalMinionsKilled"]) + i(&x["neutralMinionsKilled"]),
                        gold: i(&x["goldEarned"]),
                        dmg: i(&x["totalDamageDealtToChampions"]),
                        vision: i(&x["visionScore"]),
                        wards: i(&x["wardsPlaced"]),
                        ctrl: i(&x["visionWardsBoughtInGame"]),
                        solo: i(&x["challenges"]["soloKills"]),
                        win: x["win"].as_bool().unwrap_or(false),
                        level: i(&x["champLevel"]),
                        items: (0..7).map(|n| i(&x[format!("item{n}")])).collect(),
                        spells: vec![i(&x["summoner1Id"]), i(&x["summoner2Id"])],
                        rune: i(&x["perks"]["styles"][0]["selections"][0]["perk"]),
                        sub: i(&x["perks"]["styles"][1]["style"]),
                        pl: { let p = i(&x["placement"]); if p != 0 { p } else { i(&x["subteamPlacement"]) } },
                        taken: i(&x["totalDamageTaken"]),
                    })
                    .collect()
            })
            .unwrap_or_default(),
    }
}

pub fn compact_timeline(t: &Value) -> CTl {
    let frames = t["info"]["frames"].as_array().cloned().unwrap_or_default();
    let at = |n: usize| -> HashMap<String, Fr> {
        frames
            .get(n)
            .and_then(|f| f["participantFrames"].as_object())
            .map(|o| {
                o.iter()
                    .map(|(k, v)| (k.clone(), Fr { gold: i(&v["totalGold"]), cs: i(&v["minionsKilled"]) + i(&v["jungleMinionsKilled"]), xp: i(&v["xp"]) }))
                    .collect()
            })
            .unwrap_or_default()
    };
    let mut early: HashMap<String, i64> = HashMap::new();
    for f in &frames {
        for e in f["events"].as_array().map(|a| a.as_slice()).unwrap_or(&[]) {
            if e["type"] == "CHAMPION_KILL" && i(&e["timestamp"]) < 14 * 60_000 {
                *early.entry(i(&e["victimId"]).to_string()).or_insert(0) += 1;
            }
        }
    }
    CTl { at10: at(10), at15: at(15), early }
}

pub struct Store {
    dir: PathBuf,
    /// parties deja lues (une partie ne change jamais) ; videe quand elle depasse 5000 parties
    mem: std::sync::Mutex<HashMap<String, CMatch>>,
}
impl Store {
    pub fn new(dir: PathBuf) -> Self {
        let _ = std::fs::create_dir_all(dir.join("m"));
        let _ = std::fs::create_dir_all(dir.join("t"));
        Store { dir, mem: Default::default() }
    }
    /// Partie deja enregistree sur ce PC (aucune requete)
    pub fn cached(&self, id: &str) -> Option<CMatch> {
        if !Self::safe(id) {
            return None;
        }
        std::fs::read_to_string(self.dir.join("m").join(format!("{id}.json"))).ok().and_then(|s| serde_json::from_str(&s).ok())
    }
    pub fn is_cached(&self, id: &str) -> bool {
        Self::safe(id) && self.dir.join("m").join(format!("{id}.json")).exists()
    }
    /// Liste des identifiants de parties d'un joueur (historique complet), gardee sur ce PC
    pub fn hist_ids(&self, puuid: &str) -> Vec<String> {
        let f = self.dir.join("h").join(format!("{}.json", puuid.chars().filter(|c| c.is_ascii_alphanumeric() || *c == '-' || *c == '_').collect::<String>()));
        std::fs::read_to_string(f).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default()
    }
    pub fn save_hist_ids(&self, puuid: &str, ids: &[String]) {
        let d = self.dir.join("h");
        let _ = std::fs::create_dir_all(&d);
        let f = d.join(format!("{}.json", puuid.chars().filter(|c| c.is_ascii_alphanumeric() || *c == '-' || *c == '_').collect::<String>()));
        let _ = std::fs::write(f, serde_json::to_string(ids).unwrap_or_default());
    }
    fn safe(id: &str) -> bool {
        !id.is_empty() && id.len() < 120 && id.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
    }
    pub async fn game(&self, riot: &Riot, region: &str, id: &str) -> Result<CMatch, RErr> {
        if !Self::safe(id) {
            return Err(RErr::NotFound);
        }
        if let Some(m) = self.mem.lock().unwrap().get(id) {
            return Ok(m.clone());
        }
        let f = self.dir.join("m").join(format!("{id}.json"));
        let m = match std::fs::read_to_string(&f).ok().and_then(|s| serde_json::from_str::<CMatch>(&s).ok()) {
            Some(m) => m,
            None => self.download(riot, region, id, &f).await?,
        };
        let mut mem = self.mem.lock().unwrap();
        if mem.len() > 5000 {
            mem.clear();
        }
        mem.insert(id.to_string(), m.clone());
        Ok(m)
    }
    async fn download(&self, riot: &Riot, region: &str, id: &str, f: &std::path::Path) -> Result<CMatch, RErr> {
        let v = riot.get(&format!("{region}.api.riotgames.com"), &format!("/lol/match/v5/matches/{id}"), None).await?;
        let m = compact_match(id, &v);
        if !riot.demo {
            let _ = std::fs::write(f, serde_json::to_string(&m).unwrap_or_default());
        }
        Ok(m)
    }
    pub fn has_timeline(&self, id: &str) -> bool {
        Self::safe(id) && self.dir.join("t").join(format!("{id}.json")).exists()
    }
    pub async fn timeline(&self, riot: &Riot, region: &str, id: &str, low: bool) -> Option<CTl> {
        if !Self::safe(id) {
            return None;
        }
        let f = self.dir.join("t").join(format!("{id}.json"));
        if let Some(t) = std::fs::read_to_string(&f).ok().and_then(|s| serde_json::from_str(&s).ok()) {
            return Some(t);
        }
        let (host, path) = (format!("{region}.api.riotgames.com"), format!("/lol/match/v5/matches/{id}/timeline"));
        let v = if low { riot.get_low(&host, &path, None).await } else { riot.get(&host, &path, None).await }.ok()?;
        let t = compact_timeline(&v);
        if !riot.demo {
            let _ = std::fs::write(&f, serde_json::to_string(&t).unwrap_or_default());
        }
        Some(t)
    }
}
