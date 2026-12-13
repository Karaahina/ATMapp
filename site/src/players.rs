// Annuaire des joueurs connus par ATM (Riot ne permet pas de chercher un joueur par debut de pseudo) :
// joueurs deja consultes, joueurs croises dans les parties analysees, joueurs de haut rang collectes par l'appli.
// Sert aux suggestions pendant la frappe et au compteur de vues des profils. Garde dans cache/players.json.
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Mutex;
use std::time::{SystemTime, UNIX_EPOCH};

#[derive(Serialize, Deserialize, Clone, Default)]
#[serde(default)]
pub struct P {
    pub name: String,
    pub tag: String,
    pub puuid: String,
    pub region: String,
    pub icon: Option<i64>,
    pub level: Option<i64>,
    pub tier: String,
    pub div: String,
    pub views: u64,
    pub visited: i64, // derniere consultation (s)
    pub seen: i64,    // derniere fois croise
}

pub struct Players {
    file: PathBuf,
    map: Mutex<HashMap<String, P>>, // "nom#tag" en minuscules sans accents
    dirty: Mutex<bool>,
}

fn now() -> i64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs() as i64).unwrap_or(0)
}

/// minuscules et sans accents : "Tsukithèse" -> "tsukithese"
pub fn fold(s: &str) -> String {
    s.chars()
        .flat_map(|c| c.to_lowercase())
        .map(|c| match c {
            'à' | 'á' | 'â' | 'ä' | 'ã' | 'å' => 'a',
            'ç' => 'c',
            'è' | 'é' | 'ê' | 'ë' => 'e',
            'ì' | 'í' | 'î' | 'ï' => 'i',
            'ñ' => 'n',
            'ò' | 'ó' | 'ô' | 'ö' | 'õ' => 'o',
            'ù' | 'ú' | 'û' | 'ü' => 'u',
            'ý' | 'ÿ' => 'y',
            c => c,
        })
        .collect()
}
fn key(name: &str, tag: &str) -> String {
    format!("{}#{}", fold(name.trim()), fold(tag.trim()))
}

impl Players {
    pub fn new(cache: PathBuf, stats: PathBuf) -> Self {
        let file = cache.join("players.json");
        let map: HashMap<String, P> = std::fs::read_to_string(&file).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default();
        let me = Players { file, map: Mutex::new(map), dirty: Mutex::new(false) };
        // joueurs de haut rang collectes par ATM App (EUW)
        // seule la liste `players` est decodee (le reste de stats.json est saute)
        #[derive(serde::Deserialize, Default)]
        struct Pn {
            #[serde(default)]
            n: String,
            #[serde(default)]
            t: String,
        }
        #[derive(serde::Deserialize, Default)]
        struct Ps {
            #[serde(default)]
            players: HashMap<String, Pn>,
        }
        if let Some(v) = std::fs::read_to_string(stats).ok().and_then(|s| serde_json::from_str::<Ps>(&s).ok()) {
            for (pu, p) in &v.players {
                me.seen(&p.n, &p.t, pu, "euw1", 0);
            }
        }
        // joueurs croises dans les parties deja analysees
        if let Ok(rd) = std::fs::read_dir(cache.join("m")) {
            for e in rd.flatten() {
                if let Some(m) = std::fs::read_to_string(e.path()).ok().and_then(|s| serde_json::from_str::<Value>(&s).ok()) {
                    let ts = m["ts"].as_i64().unwrap_or(0) / 1000;
                    for p in m["p"].as_array().into_iter().flatten() {
                        me.seen(p["name"].as_str().unwrap_or(""), p["tag"].as_str().unwrap_or(""), p["puuid"].as_str().unwrap_or(""), "", ts);
                    }
                }
            }
        }
        me
    }

    /// Joueur croise (partie analysee, collecte...) : ajoute s'il est inconnu.
    pub fn seen(&self, name: &str, tag: &str, puuid: &str, region: &str, ts: i64) {
        if name.is_empty() || tag.is_empty() {
            return;
        }
        let mut m = self.map.lock().unwrap();
        let e = m.entry(key(name, tag)).or_insert_with(|| P { name: name.into(), tag: tag.into(), ..Default::default() });
        if !puuid.is_empty() {
            e.puuid = puuid.into();
        }
        if !region.is_empty() && e.region.is_empty() {
            e.region = region.into();
        }
        e.seen = e.seen.max(ts);
        *self.dirty.lock().unwrap() = true;
    }

    /// Profil consulte : infos completes + une vue de plus. Renvoie le nombre de vues.
    pub fn visit(&self, name: &str, tag: &str, puuid: &str, region: &str, icon: Option<i64>, level: Option<i64>, tier: &str, div: &str, count_view: bool) -> u64 {
        let mut m = self.map.lock().unwrap();
        let e = m.entry(key(name, tag)).or_default();
        e.name = name.into();
        e.tag = tag.into();
        e.puuid = puuid.into();
        e.region = region.into();
        e.icon = icon.or(e.icon);
        e.level = level.or(e.level);
        e.tier = tier.into();
        e.div = div.into();
        e.visited = now();
        if count_view {
            e.views += 1;
        }
        *self.dirty.lock().unwrap() = true;
        e.views
    }

    pub fn set_icon(&self, name: &str, tag: &str, icon: Option<i64>, level: Option<i64>) {
        if let Some(e) = self.map.lock().unwrap().get_mut(&key(name, tag)) {
            e.icon = icon.or(e.icon);
            e.level = level.or(e.level);
            *self.dirty.lock().unwrap() = true;
        }
    }

    /// Suggestions : pseudos qui commencent par la saisie (accents et majuscules ignores).
    /// "Tsuki" -> tous les Tsuki... ; "Tsukithèse#6" -> filtre aussi sur le debut du tag.
    pub fn by_puuid(&self, puuid: &str) -> Option<P> {
        self.map.lock().unwrap().values().find(|p| p.puuid == puuid).cloned()
    }
    pub fn search(&self, q: &str, region: &str, limit: usize) -> Vec<P> {
        let q = fold(q.trim());
        if q.is_empty() {
            return vec![];
        }
        let (qn, qt) = match q.split_once('#') {
            Some((a, b)) => (a.trim().to_string(), Some(b.trim().to_string())),
            None => (q.clone(), None),
        };
        let m = self.map.lock().unwrap();
        let mut v: Vec<&P> = m
            .values()
            .filter(|p| {
                let n = fold(&p.name);
                let ok_name = if qt.is_some() { n == qn } else { n.starts_with(&qn) };
                ok_name && qt.as_ref().map(|t| fold(&p.tag).starts_with(t.as_str())).unwrap_or(true) && (p.region.is_empty() || p.region == region)
            })
            .collect();
        // d'abord le nom exact, puis le pseudo le plus proche de la saisie (le moins de lettres en plus),
        // puis les profils deja consultes ; la date ne sert qu'a departager
        v.sort_by_key(|p| (fold(&p.name) != qn, p.name.chars().count().saturating_sub(qn.chars().count()), p.visited == 0, -(p.views as i64), -p.seen.max(p.visited)));
        v.into_iter().take(limit).cloned().collect()
    }

    pub fn save(&self) {
        if !std::mem::replace(&mut *self.dirty.lock().unwrap(), false) {
            return;
        }
        let data = {
            let m = self.map.lock().unwrap();
            // on garde les joueurs consultes et les 40 000 derniers croises
            let mut v: Vec<(&String, &P)> = m.iter().collect();
            v.sort_by_key(|(_, p)| -(p.visited.max(p.seen)));
            let keep: HashMap<&String, &P> = v.into_iter().take(40000).collect();
            serde_json::to_string(&keep)
        };
        if let Ok(s) = data {
            let tmp = self.file.with_extension("json.tmp");
            if std::fs::write(&tmp, s).is_ok() {
                let _ = std::fs::rename(&tmp, &self.file);
            }
        }
    }
}

pub fn to_json(p: &P) -> Value {
    json!({ "name": p.name, "tag": p.tag, "icon": p.icon, "level": p.level, "tier": p.tier, "div": p.div, "visited": p.visited > 0, "region": p.region })
}
