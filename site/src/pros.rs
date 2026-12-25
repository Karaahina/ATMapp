// Equipes et joueurs pros (LEC, LCK, LPL, LCS, CBLOL, LCP) : effectifs de l'annee en cours et comptes classes,
// lus sur Leaguepedia (lol.fandom.com, API publique « cargo »), gardes 24 h sur le disque (cache/pros.json).
use serde_json::{json, Value};
use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::sync::Mutex;
use std::time::Duration;

const API: &str = "https://lol.fandom.com/api.php";
pub const LEAGUES: &[(&str, &str, &str)] = &[
    ("LEC", "LoL EMEA Championship", "Europe"),
    ("LCK", "LoL Champions Korea", "Corée"),
    ("LPL", "Tencent LoL Pro League", "Chine"),
    ("LCS", "League of Legends Championship Series", "Amérique du Nord"),
    ("CBLOL", "Circuit Brazilian League of Legends", "Brésil"),
    ("LCP", "League of Legends Championship Pacific", "Pacifique"),
];

/// regions des ligues en anglais (la liste gardee sur le disque reste en francais, traduite a la lecture)
const REGION_EN: [(&str, &str); 6] = [("Europe", "Europe"), ("Corée", "Korea"), ("Chine", "China"), ("Amérique du Nord", "North America"), ("Brésil", "Brazil"), ("Pacifique", "Pacific")];
fn localize(mut v: Value) -> Value {
    if crate::i18n::en() {
        for l in v["leagues"].as_array_mut().into_iter().flatten() {
            if let Some(r) = REGION_EN.iter().find(|r| l["region"] == r.0) {
                l["region"] = json!(r.1);
            }
        }
    }
    v
}

/// Equipes en double dans une ligue (Leaguepedia garde l'ancien nom apres un rachat : « BRION » et « HANJIN BRION »,
/// « DRX » et « Kiwoom DRX », avec l'effectif d'avant le rachat) : une equipe d'au moins 3 joueurs est retiree si tous
/// ses joueurs sont dans une autre (a effectif egal, le nom le plus long reste), ou si une autre porte son nom en entier
/// (« Kiwoom DRX ») et a au moins la moitie de ses joueurs.
fn dedup(mut v: Value) -> Value {
    for lg in v["leagues"].as_array_mut().into_iter().flatten() {
        let Some(teams) = lg["teams"].as_array_mut() else { continue };
        let key = |t: &Value| {
            let mut k: Vec<String> = t["players"].as_array().into_iter().flatten().filter_map(|p| p["page"].as_str().map(String::from)).collect();
            k.sort();
            k
        };
        let keys: Vec<Vec<String>> = teams.iter().map(key).collect();
        let len = |i: usize| teams[i]["name"].as_str().map(|n| n.chars().count()).unwrap_or(0);
        let nm = |i: usize| teams[i]["name"].as_str().unwrap_or("").to_lowercase();
        let renamed = |i: usize, j: usize| {
            let (a, b) = (nm(i), nm(j));
            b.len() > a.len() && b.split(' ').any(|w| w == a) || b.ends_with(&format!(" {a}"))
        };
        let drop: Vec<bool> = (0..teams.len())
            .map(|i| {
                keys[i].len() >= 3
                    && (0..teams.len()).any(|j| {
                        let shared = keys[i].iter().filter(|p| keys[j].contains(p)).count();
                        j != i && ((shared == keys[i].len() && (keys[j].len() > keys[i].len() || len(j) > len(i) || (len(j) == len(i) && j < i))) || (renamed(i, j) && shared * 2 >= keys[i].len()))
                    })
            })
            .collect();
        let mut it = drop.iter();
        teams.retain(|_| !it.next().copied().unwrap_or(false));
    }
    v
}

pub struct Pros {
    file: PathBuf,
    http: reqwest::Client,
    mem: Mutex<Option<(std::time::Instant, Value)>>,
    busy: tokio::sync::Mutex<()>,
}

fn q(s: &str) -> String {
    s.replace('\'', "\\'")
}
/// « '''EUW:''' Pseudo #TAG<br>'''KR:''' x#y » -> [{region, name, tag}]
pub fn parse_ids(s: &str) -> Vec<Value> {
    let mut out = vec![];
    for part in s.split("<br>") {
        let p = part.replace("'''", "");
        let Some((reg, ids)) = p.split_once(':') else { continue };
        for id in ids.split(',') {
            let id = id.trim();
            if id.is_empty() {
                continue;
            }
            let (name, tag) = match id.rsplit_once('#') {
                Some((n, t)) => (n.trim().to_string(), t.trim().to_string()),
                None => (id.to_string(), String::new()),
            };
            out.push(json!({ "region": reg.trim().to_uppercase(), "name": name, "tag": tag }));
        }
    }
    out
}

impl Pros {
    pub fn new(cache: PathBuf) -> Self {
        Pros {
            file: cache.join("pros2.json"),
            http: reqwest::Client::builder().user_agent("ATM-App/0.4 (outil perso League of Legends)").timeout(Duration::from_secs(25)).build().unwrap(),
            mem: Mutex::new(None),
            busy: tokio::sync::Mutex::new(()),
        }
    }
    async fn cargo(&self, params: &[(&str, String)]) -> Vec<Value> {
        let mut all: Vec<(&str, String)> = vec![("action", "cargoquery".into()), ("format", "json".into())];
        all.extend(params.iter().map(|(k, v)| (*k, v.clone())));
        for attempt in 0..3 {
            if let Ok(r) = self.http.get(API).query(&all).send().await {
                if let Ok(v) = r.json::<Value>().await {
                    if let Some(a) = v["cargoquery"].as_array() {
                        return a.iter().map(|x| x["title"].clone()).collect();
                    }
                }
            }
            tokio::time::sleep(Duration::from_millis(800 * (attempt + 1))).await;
        }
        vec![]
    }
    /// Logo d'equipe (garde sur le disque : cache/logos).
    pub async fn logo(&self, f: &str) -> Option<(String, Vec<u8>)> {
        if f.is_empty() || f.len() > 150 || f.contains('/') || f.contains('\\') || f.contains("..") {
            return None;
        }
        let dir = self.file.with_file_name("logos");
        let _ = std::fs::create_dir_all(&dir);
        let path = dir.join(f);
        let lf = f.to_lowercase();
        let ct = if lf.ends_with(".svg") { "image/svg+xml" } else if lf.ends_with(".jpg") { "image/jpeg" } else if lf.ends_with(".webp") { "image/webp" } else { "image/png" };
        if let Ok(b) = std::fs::read(&path) {
            return Some((ct.into(), b));
        }
        let r = self.http.get(format!("https://lol.fandom.com/wiki/Special:FilePath/{}", urlencoding::encode(f))).send().await.ok()?;
        if !r.status().is_success() {
            return None;
        }
        let b = r.bytes().await.ok()?.to_vec();
        let _ = std::fs::write(&path, &b);
        Some((ct.into(), b))
    }
    /// Liste complete (depuis le cache si elle a moins de 24 h).
    pub async fn get(&self, year: i32) -> Value {
        localize(self.images(dedup(self.get_fr(year).await)))
    }
    /// Derniere liste gardee sur le disque, quel que soit son age (aucune requete).
    pub fn last(&self) -> Option<Value> {
        let v: Value = serde_json::from_str(&std::fs::read_to_string(&self.file).ok()?).ok()?;
        Some(localize(self.images(dedup(v))))
    }
    /// logos et photos deja telecharges (scripts/pros_images.py : cache/pros-img.json + cache/logos/*.webp)
    fn images(&self, mut v: Value) -> Value {
        let idx: Value = std::fs::read_to_string(self.file.with_file_name("pros-img.json")).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or(Value::Null);
        let url = |f: &Value| f.as_str().map(|f| json!(format!("/api/pros/logo?f={}", urlencoding::encode(f))));
        for t in v["leagues"].as_array_mut().into_iter().flatten().flat_map(|l| l["teams"].as_array_mut().into_iter().flatten()) {
            if let Some(u) = url(&idx["teams"][t["name"].as_str().unwrap_or("")]) {
                t["logo"] = u;
            }
            for p in t["players"].as_array_mut().into_iter().flatten() {
                if let Some(u) = url(&idx["players"][p["page"].as_str().unwrap_or("")]) {
                    p["photo"] = u;
                }
            }
        }
        v
    }
    async fn get_fr(&self, year: i32) -> Value {
        let kept = || self.mem.lock().unwrap().as_ref().filter(|(at, _)| at.elapsed() < Duration::from_secs(6 * 3600)).map(|x| x.1.clone());
        if let Some(v) = kept() {
            return v;
        }
        let _g = self.busy.lock().await;
        // une autre visite vient de la relire pendant l'attente
        if let Some(v) = kept() {
            return v;
        }
        let fresh_file = std::fs::metadata(&self.file).ok().and_then(|m| m.modified().ok()).and_then(|t| t.elapsed().ok()).map(|e| e < Duration::from_secs(86400)).unwrap_or(false);
        if fresh_file {
            if let Some(v) = std::fs::read_to_string(&self.file).ok().and_then(|s| serde_json::from_str::<Value>(&s).ok()) {
                *self.mem.lock().unwrap() = Some((std::time::Instant::now(), v.clone()));
                return v;
            }
        }
        let v = self.build(year).await;
        // Leaguepedia limite souvent une partie des requetes : une liste ou une ligue est vide ne remplace jamais l'ancienne
        let ok = v["leagues"].as_array().map(|a| !a.is_empty() && a.iter().all(|l| l["teams"].as_array().map(|t| !t.is_empty()).unwrap_or(false))).unwrap_or(false);
        if ok {
            let _ = std::fs::write(&self.file, v.to_string());
            *self.mem.lock().unwrap() = Some((std::time::Instant::now(), v.clone()));
            return v;
        }
        // reponse partielle ou pas d'internet : l'ancienne liste vaut mieux, gardee 6 h en memoire pour ne pas relancer a chaque visite
        let old = std::fs::read_to_string(&self.file).ok().and_then(|s| serde_json::from_str::<Value>(&s).ok()).unwrap_or(v);
        *self.mem.lock().unwrap() = Some((std::time::Instant::now(), old.clone()));
        old
    }
    async fn build(&self, year: i32) -> Value {
        let mut leagues = vec![];
        let mut all_players: HashSet<String> = HashSet::new();
        let mut all_teams: HashSet<String> = HashSet::new();
        for (key, name, region) in LEAGUES {
            let rows = self
                .cargo(&[
                    ("tables", "TournamentRosters=TR,Tournaments=T".into()),
                    ("join_on", "TR.OverviewPage=T.OverviewPage".into()),
                    ("fields", "TR.Team=Team,TR.RosterLinks=Links,TR.Roles=Roles,T.DateStart=Date".into()),
                    ("where", format!("T.Year={year} AND T.League='{}'", q(name))),
                    ("order_by", "T.DateStart DESC".into()),
                    ("limit", "120".into()),
                ])
                .await;
            // derniere composition connue de chaque equipe
            let mut seen = HashSet::new();
            let mut teams = vec![];
            for r in rows {
                let team = r["Team"].as_str().unwrap_or("").to_string();
                if team.is_empty() || !seen.insert(team.clone()) {
                    continue;
                }
                let links: Vec<&str> = r["Links"].as_str().unwrap_or("").split(";;").collect();
                let roles: Vec<&str> = r["Roles"].as_str().unwrap_or("").split(";;").collect();
                let players: Vec<Value> = links
                    .iter()
                    .zip(roles.iter().chain(std::iter::repeat(&"")))
                    .filter(|(l, _)| !l.is_empty())
                    .map(|(l, r)| {
                        all_players.insert(l.to_string());
                        json!({ "page": l, "role": r })
                    })
                    .collect();
                all_teams.insert(team.clone());
                teams.push(json!({ "name": team, "players": players }));
            }
            leagues.push(json!({ "key": key, "name": name, "region": region, "teams": teams }));
        }
        // fiches des joueurs (pays, comptes classes) et des equipes (sigle, logo), par paquets
        let mut pinfo: HashMap<String, Value> = HashMap::new();
        let list: Vec<String> = all_players.into_iter().collect();
        for chunk in list.chunks(40) {
            let w = chunk.iter().map(|p| format!("'{}'", q(p))).collect::<Vec<_>>().join(",");
            for r in self
                .cargo(&[
                    ("tables", "Players".into()),
                    ("fields", "OverviewPage,ID,Name,Country,SoloqueueIds,Role".into()),
                    ("where", format!("OverviewPage IN ({w})")),
                    ("limit", "100".into()),
                ])
                .await
            {
                pinfo.insert(r["OverviewPage"].as_str().unwrap_or("").to_string(), r);
            }
        }
        // joueurs dont la page a un autre nom (homonymes) : recherche par pseudo, en preferant les non retraites
        let missing: Vec<String> = list.iter().filter(|p| !pinfo.contains_key(*p)).map(|p| p.split(" (").next().unwrap_or(p).to_string()).collect();
        for chunk in missing.chunks(40) {
            let w = chunk.iter().map(|p| format!("'{}'", q(p))).collect::<Vec<_>>().join(",");
            for r in self
                .cargo(&[
                    ("tables", "Players".into()),
                    ("fields", "OverviewPage,ID,Name,Country,SoloqueueIds,Role,IsRetired".into()),
                    ("where", format!("ID IN ({w})")),
                    ("order_by", "IsRetired ASC".into()),
                    ("limit", "200".into()),
                ])
                .await
            {
                let id = r["ID"].as_str().unwrap_or("").to_string();
                if let Some(orig) = list.iter().find(|p| p.split(" (").next() == Some(id.as_str()) && !pinfo.contains_key(*p)) {
                    pinfo.insert(orig.clone(), r);
                }
            }
        }
        let mut tinfo: HashMap<String, Value> = HashMap::new();
        let tl: Vec<String> = all_teams.into_iter().collect();
        for chunk in tl.chunks(40) {
            let w = chunk.iter().map(|p| format!("'{}'", q(p))).collect::<Vec<_>>().join(",");
            for r in self.cargo(&[("tables", "Teams".into()), ("fields", "Name,Short,Image,Region".into()), ("where", format!("Name IN ({w})")), ("limit", "100".into())]).await {
                tinfo.insert(r["Name"].as_str().unwrap_or("").to_string(), r);
            }
        }
        for lg in leagues.iter_mut() {
            if let Some(teams) = lg["teams"].as_array_mut() {
                for t in teams.iter_mut() {
                    let ti = tinfo.get(t["name"].as_str().unwrap_or("")).cloned().unwrap_or(Value::Null);
                    t["short"] = ti["Short"].clone();
                    t["logo"] = json!(ti["Image"].as_str().filter(|s| !s.is_empty()).map(|s| format!("/api/pros/logo?f={}", urlencoding::encode(&s.replace(' ', "_")))));
                    if let Some(ps) = t["players"].as_array_mut() {
                        for p in ps.iter_mut() {
                            let page = p["page"].as_str().unwrap_or("").to_string();
                            let i = pinfo.get(&page).cloned().unwrap_or(Value::Null);
                            p["id"] = json!(i["ID"].as_str().filter(|s| !s.is_empty()).unwrap_or_else(|| page.split(" (").next().unwrap_or(&page)));
                            p["real"] = i["Name"].clone();
                            p["country"] = i["Country"].clone();
                            p["accounts"] = json!(parse_ids(i["SoloqueueIds"].as_str().unwrap_or("")));
                        }
                    }
                }
            }
        }
        let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
        json!({ "year": year, "updated": now, "leagues": leagues })
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn doublons() {
        let p = |n: &str| serde_json::json!({ "page": n });
        let v = serde_json::json!({ "leagues": [{ "teams": [
            { "name": "BRION", "players": [p("a"), p("b"), p("c")] },
            { "name": "HANJIN BRION", "players": [p("b"), p("a"), p("c")] },
            { "name": "DRX", "players": [p("d"), p("e"), p("f"), p("x")] },
            { "name": "Kiwoom DRX", "players": [p("d"), p("e"), p("g")] },
            { "name": "T1", "players": [p("h")] }
        ] }] });
        let names: Vec<String> = super::dedup(v)["leagues"][0]["teams"].as_array().unwrap().iter().map(|t| t["name"].as_str().unwrap().to_string()).collect();
        assert_eq!(names, vec!["HANJIN BRION", "Kiwoom DRX", "T1"]);
    }
    #[test]
    fn ids() {
        let v = super::parse_ids("'''EUW:''' dmsdklb #vivi<br>'''KR:''' Jjimdak#000");
        assert_eq!(v[0]["region"], "EUW");
        assert_eq!(v[0]["name"], "dmsdklb");
        assert_eq!(v[0]["tag"], "vivi");
        assert_eq!(v[1]["tag"], "000");
        let w = super::parse_ids("'''KR:''' DYN FIESTA, GLASSy SMILEy");
        assert_eq!(w.len(), 2);
        let l = serde_json::json!({ "leagues": [{ "region": "Corée" }] });
        assert_eq!(super::localize(l.clone())["leagues"][0]["region"], "Corée");
        assert_eq!(crate::i18n::sync_scope(true, || super::localize(l))["leagues"][0]["region"], "Korea");
    }
}
