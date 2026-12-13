// Detail complet d'une partie (comme DPM) : tableau des scores avec note /100, MVP / ACE et place,
// objectifs et bans par equipe, runes, sorts lances, pings, ordre d'achat, ordre des competences,
// phase de lane a 15 min et toutes les stats de la partie. Garde sur le disque (cache/d) : une partie ne change plus.
use crate::riot::{RErr, Riot};
use serde_json::{json, Map, Value};
use std::path::PathBuf;

fn i(v: &Value) -> i64 {
    v.as_i64().or_else(|| v.as_f64().map(|f| f as i64)).unwrap_or(0)
}
fn f(v: &Value) -> f64 {
    v.as_f64().unwrap_or(0.0)
}

/// Note /100 de chaque joueur, facon DPM : la performance (percentile dans la partie sur KDA, participation,
/// part des degats, or/min, vision/min, CS/min, ecart d'or a 15 min, degats aux objectifs) compte pour 55 points,
/// la victoire pour 40. Une donnee absente (pas de timeline) compte comme moyenne.
/// Partie annulee (remake) : moins de 3 min 30 de jeu, ou aucune statistique de fin de partie (tout a zero).
/// Une telle partie n'a ni note, ni MVP / ACE, ni place. Seule regle, utilisee par la page de partie et le profil.
pub const REMAKE_SECS: f64 = 210.0;
pub fn is_remake(ps: &[Value], secs: f64) -> bool {
    secs < REMAKE_SECS || ps.iter().all(|p| i(&p["k"]) + i(&p["d"]) + i(&p["a"]) + i(&p["cs"]) + i(&p["dmg"]) == 0)
}
/// Notes de la partie ; vide pour une partie annulee (voir is_remake).
pub fn scores(ps: &[Value], mins: f64) -> Vec<(i64, bool, bool, usize)> {
    let n = ps.len();
    if n == 0 || is_remake(ps, mins * 60.0) {
        return vec![];
    }
    let team_k = |t: i64| ps.iter().filter(|p| i(&p["team"]) == t).map(|p| i(&p["k"])).sum::<i64>().max(1) as f64;
    let team_d = |t: i64| ps.iter().filter(|p| i(&p["team"]) == t).map(|p| i(&p["dmg"])).sum::<i64>().max(1) as f64;
    const NM: usize = 8;
    let m: Vec<[Option<f64>; NM]> = ps
        .iter()
        .map(|p| {
            let t = i(&p["team"]);
            [
                Some((i(&p["k"]) + i(&p["a"])) as f64 / (i(&p["d"]).max(1)) as f64),
                Some((i(&p["k"]) + i(&p["a"])) as f64 / team_k(t)),
                Some(i(&p["dmg"]) as f64 / team_d(t)),
                Some(i(&p["gold"]) as f64 / mins),
                Some(i(&p["vision"]) as f64 / mins),
                Some(i(&p["cs"]) as f64 / mins),
                p["lane"]["gd15"].as_f64().or_else(|| p["gd15"].as_f64()),
                p.get("dmgObj").and_then(|v| v.as_f64()),
            ]
        })
        .collect();
    let w = [0.2, 0.15, 0.15, 0.1, 0.1, 0.1, 0.1, 0.1];
    let perf: Vec<f64> = (0..n)
        .map(|a| {
            (0..NM)
                .map(|c| {
                    let Some(v) = m[a][c] else { return w[c] * 0.5 };
                    let others: Vec<f64> = (0..n).filter(|&b| b != a).filter_map(|b| m[b][c]).collect();
                    if others.is_empty() {
                        return w[c] * 0.5;
                    }
                    let below = others.iter().filter(|&&o| o < v).count() as f64;
                    let eq = others.iter().filter(|&&o| o == v).count() as f64;
                    w[c] * (below + eq * 0.5) / others.len() as f64
                })
                .sum::<f64>()
        })
        .collect();
    let score: Vec<i64> = (0..n)
        .map(|x| {
            let win = ps[x]["win"].as_bool().unwrap_or(false);
            (4.0 + if win { 40.0 } else { 0.0 } + perf[x] * 55.0).round().clamp(1.0, 99.0) as i64
        })
        .collect();
    let mut order: Vec<usize> = (0..n).collect();
    order.sort_by(|a, b| score[*b].cmp(&score[*a]));
    let best_of = |win: bool| order.iter().copied().find(|&x| ps[x]["win"].as_bool().unwrap_or(false) == win);
    let (mvp, ace) = (best_of(true), best_of(false));
    (0..n).map(|x| (score[x], Some(x) == mvp, Some(x) == ace, order.iter().position(|&o| o == x).unwrap_or(0) + 1)).collect()
}

const PINGS: [(&str, &str); 10] = [
    ("allInPings", "all-in"),
    ("assistMePings", "aide"),
    ("enemyMissingPings", "disparu"),
    ("onMyWayPings", "en route"),
    ("getBackPings", "repli"),
    ("dangerPings", "danger"),
    ("enemyVisionPings", "vision ennemie"),
    ("needVisionPings", "besoin de vision"),
    ("pushPings", "push"),
    ("holdPings", "attendre"),
];
/// libelles anglais des pings (le detail garde sur le disque reste en francais, traduit a la lecture)
const PINGS_EN: [(&str, &str); 10] = [
    ("all-in", "all-in"),
    ("aide", "assist me"),
    ("disparu", "enemy missing"),
    ("en route", "on my way"),
    ("repli", "retreat"),
    ("danger", "danger"),
    ("vision ennemie", "enemy vision"),
    ("besoin de vision", "need vision"),
    ("push", "push"),
    ("attendre", "hold"),
];
/// pings du detail dans la langue de la requete
fn localize(mut v: Value) -> Value {
    if !crate::i18n::en() {
        return v;
    }
    for p in v["players"].as_array_mut().into_iter().flatten() {
        if let Some(o) = p["pings"].as_object() {
            let en: Map<String, Value> = o.iter().map(|(k, n)| (PINGS_EN.iter().find(|x| x.0 == k).map(|x| x.1).unwrap_or(k).to_string(), n.clone())).collect();
            p["pings"] = Value::Object(en);
        }
    }
    v
}

pub fn build(id: &str, m: &Value, tl: Option<&Value>) -> Value {
    let info = &m["info"];
    let mut dur = f(&info["gameDuration"]);
    if dur > 100000.0 {
        dur /= 1000.0;
    }
    let mins = (dur / 60.0).max(1.0);
    let parts = info["participants"].as_array().cloned().unwrap_or_default();
    // timeline : achats, competences, niveau 2, or / xp / cs a 15 min
    let mut build: Map<String, Value> = Map::new();
    let mut skills: Map<String, Value> = Map::new();
    let mut lvl2: Map<String, Value> = Map::new();
    let mut at15: Map<String, Value> = Map::new();
    let mut at10cs: Map<String, Value> = Map::new();
    if let Some(t) = tl {
        let frames = t["info"]["frames"].as_array().cloned().unwrap_or_default();
        for (n, fr) in frames.iter().enumerate() {
            if n == 15 || (n == frames.len() - 1 && n < 15) {
                if let Some(o) = fr["participantFrames"].as_object() {
                    for (k, v) in o {
                        at15.insert(k.clone(), json!({ "gold": i(&v["totalGold"]), "cs": i(&v["minionsKilled"]) + i(&v["jungleMinionsKilled"]), "xp": i(&v["xp"]) }));
                    }
                }
            }
            if n == 10 {
                if let Some(o) = fr["participantFrames"].as_object() {
                    for (k, v) in o {
                        at10cs.insert(k.clone(), json!(i(&v["minionsKilled"]) + i(&v["jungleMinionsKilled"])));
                    }
                }
            }
            for e in fr["events"].as_array().map(|a| a.as_slice()).unwrap_or(&[]) {
                let pid = i(&e["participantId"]).to_string();
                let ts = i(&e["timestamp"]);
                match e["type"].as_str().unwrap_or("") {
                    "ITEM_PURCHASED" => {
                        if let Value::Array(a) = build.entry(pid).or_insert(json!([])) {
                            a.push(json!([i(&e["itemId"]), ts / 1000]));
                        }
                    }
                    "ITEM_UNDO" => {
                        if let Some(Value::Array(a)) = build.get_mut(&pid) {
                            if let Some(pos) = a.iter().rposition(|x| x[0] == e["beforeId"]) {
                                a.remove(pos);
                            }
                        }
                    }
                    "SKILL_LEVEL_UP" if e["levelUpType"] != "EVOLVE" => {
                        if let Value::Array(a) = skills.entry(pid).or_insert(json!([])) {
                            a.push(json!(i(&e["skillSlot"])));
                        }
                    }
                    "LEVEL_UP" if i(&e["level"]) == 2 => {
                        lvl2.entry(pid).or_insert(json!(ts / 1000));
                    }
                    _ => {}
                }
            }
        }
    }
    let mut ps: Vec<Value> = parts
        .iter()
        .map(|x| {
            let pid = i(&x["participantId"]).to_string();
            let ch = &x["challenges"];
            let styles = x["perks"]["styles"].as_array().cloned().unwrap_or_default();
            let sel = |n: usize| -> Vec<i64> { styles.get(n).and_then(|s| s["selections"].as_array()).map(|a| a.iter().map(|p| i(&p["perk"])).collect()).unwrap_or_default() };
            let sp = &x["perks"]["statPerks"];
            let pings: Map<String, Value> = PINGS.iter().filter(|(k, _)| x.get(*k).is_some()).map(|(k, l)| (l.to_string(), json!(i(&x[*k])))).collect();
            let name = x["riotIdGameName"].as_str().filter(|s| !s.is_empty()).or(x["summonerName"].as_str()).unwrap_or("?");
            json!({
                "pid": i(&x["participantId"]), "puuid": x["puuid"], "name": name, "tag": x["riotIdTagline"],
                "team": i(&x["teamId"]), "sub": i(&x["playerSubteamId"]), "placement": i(&x["placement"]).max(i(&x["subteamPlacement"])), "pos": x["teamPosition"], "champ": x["championName"], "lvl": i(&x["champLevel"]), "win": x["win"],
                "k": i(&x["kills"]), "d": i(&x["deaths"]), "a": i(&x["assists"]),
                "cs": i(&x["totalMinionsKilled"]) + i(&x["neutralMinionsKilled"]), "minions": i(&x["totalMinionsKilled"]), "jungle": i(&x["neutralMinionsKilled"]),
                "gold": i(&x["goldEarned"]), "dmg": i(&x["totalDamageDealtToChampions"]), "dmgObj": i(&x["damageDealtToObjectives"]),
                "taken": i(&x["totalDamageTaken"]), "heal": i(&x["totalHeal"]), "cc": i(&x["timeCCingOthers"]),
                "vision": i(&x["visionScore"]), "wards": i(&x["wardsPlaced"]), "wardsKilled": i(&x["wardsKilled"]),
                "ctrl": i(&x["detectorWardsPlaced"]).max(i(&x["visionWardsBoughtInGame"])),
                "solo": i(&ch["soloKills"]), "plates": i(&x["turretPlatesTaken"]).max(i(&ch["turretPlatesTaken"])),
                "fb": x["firstBloodKill"].as_bool().unwrap_or(false), "scuttle": i(&ch["scuttleCrabKills"]),
                "items": (0..7).map(|n| i(&x[format!("item{n}")])).collect::<Vec<_>>(),
                "spells": [i(&x["summoner1Id"]), i(&x["summoner2Id"])],
                "casts": [i(&x["spell1Casts"]), i(&x["spell2Casts"]), i(&x["spell3Casts"]), i(&x["spell4Casts"])],
                "scasts": [i(&x["summoner1Casts"]), i(&x["summoner2Casts"])],
                "pings": pings,
                "runes": { "primary": styles.first().map(|s| i(&s["style"])).unwrap_or(0), "sub": styles.get(1).map(|s| i(&s["style"])).unwrap_or(0),
                           "perks": sel(0).into_iter().chain(sel(1)).collect::<Vec<_>>(), "shards": [i(&sp["offense"]), i(&sp["flex"]), i(&sp["defense"])] },
                "build": build.get(&pid).cloned().unwrap_or(json!([])),
                "skills": skills.get(&pid).cloned().unwrap_or(json!([])),
                "lvl2": lvl2.get(&pid).cloned().unwrap_or(Value::Null),
                "at15": at15.get(&pid).cloned().unwrap_or(Value::Null),
                "cs10": at10cs.get(&pid).cloned().unwrap_or(Value::Null),
            })
        })
        .collect();
    // ecarts avec le vis-a-vis d'abord (ils comptent dans la note), puis parts d'equipe et notes
    let snap0 = ps.clone();
    for p in ps.iter_mut() {
        let t = i(&p["team"]);
        let pos = p["pos"].as_str().unwrap_or("").to_string();
        if let Some(o) = snap0.iter().find(|o| i(&o["team"]) != t && !pos.is_empty() && o["pos"] == pos.as_str()) {
            let d = |k: &str| match (p["at15"].get(k), o["at15"].get(k)) {
                (Some(a), Some(b)) => json!(i(a) - i(b)),
                _ => Value::Null,
            };
            p["lane"] = json!({ "opp": o["champ"], "gd15": d("gold"), "xpd15": d("xp"), "csd15": d("cs"),
                "lvl2First": match (p["lvl2"].as_i64(), o["lvl2"].as_i64()) { (Some(a), Some(b)) => json!(a < b), _ => Value::Null } });
        }
    }
    // partie annulee : pas de note (la duree reelle compte, `mins` est plafonnee a 1 minute au minimum)
    let remake = is_remake(&ps, dur);
    let sc = if remake { vec![] } else { scores(&ps, mins) };
    let tot = |ps: &Vec<Value>, t: i64, k: &str| ps.iter().filter(|p| i(&p["team"]) == t).map(|p| i(&p[k])).sum::<i64>().max(1) as f64;
    let snapshot = ps.clone();
    for (n, p) in ps.iter_mut().enumerate() {
        let t = i(&p["team"]);
        let (k, a) = (i(&p["k"]), i(&p["a"]));
        p["kp"] = json!(((k + a) as f64 * 100.0 / tot(&snapshot, t, "k")).round());
        p["dshare"] = json!((i(&p["dmg"]) as f64 * 100.0 / tot(&snapshot, t, "dmg")).round());
        p["gshare"] = json!((i(&p["gold"]) as f64 * 100.0 / tot(&snapshot, t, "gold")).round());
        p["tshare"] = json!((i(&p["taken"]) as f64 * 100.0 / tot(&snapshot, t, "taken")).round());
        if let Some(x) = sc.get(n) {
            p["score"] = json!(x.0);
            p["mvp"] = json!(x.1);
            p["ace"] = json!(x.2);
            p["place"] = json!(x.3);
        }
    }
    let teams: Vec<Value> = info["teams"]
        .as_array()
        .cloned()
        .unwrap_or_default()
        .iter()
        .map(|t| {
            let o = &t["objectives"];
            let tid = i(&t["teamId"]);
            json!({
                "id": tid, "win": t["win"],
                "bans": t["bans"].as_array().map(|a| a.iter().map(|b| i(&b["championId"])).filter(|x| *x > 0).collect::<Vec<_>>()).unwrap_or_default(),
                "baron": i(&o["baron"]["kills"]), "dragon": i(&o["dragon"]["kills"]), "herald": i(&o["riftHerald"]["kills"]), "grubs": i(&o["horde"]["kills"]),
                "tower": i(&o["tower"]["kills"]), "inhib": i(&o["inhibitor"]["kills"]), "atakhan": i(&o["atakhan"]["kills"]),
                "kills": ps.iter().filter(|p| i(&p["team"]) == tid).map(|p| i(&p["k"])).sum::<i64>(),
                "deaths": ps.iter().filter(|p| i(&p["team"]) == tid).map(|p| i(&p["d"])).sum::<i64>(),
                "assists": ps.iter().filter(|p| i(&p["team"]) == tid).map(|p| i(&p["a"])).sum::<i64>(),
                "gold": ps.iter().filter(|p| i(&p["team"]) == tid).map(|p| i(&p["gold"])).sum::<i64>(),
            })
        })
        .collect();
    json!({ "id": id, "queue": i(&info["queueId"]), "dur": dur, "ts": i(&info["gameStartTimestamp"]), "mins": mins, "timeline": tl.is_some(), "remake": remake, "teams": teams, "players": ps })
}

pub struct Details {
    dir: PathBuf,
}
impl Details {
    pub fn new(dir: PathBuf) -> Self {
        let _ = std::fs::create_dir_all(dir.join("d"));
        Details { dir }
    }
    pub async fn get(&self, riot: &Riot, regional: &str, id: &str) -> Result<Value, RErr> {
        if id.is_empty() || id.len() > 120 || !id.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') {
            return Err(RErr::NotFound);
        }
        let file = self.dir.join("d").join(format!("{id}.v2.json")); // v2 : note facon DPM
        if let Some(v) = std::fs::read_to_string(&file).ok().and_then(|s| serde_json::from_str::<Value>(&s).ok()) {
            return Ok(localize(v));
        }
        let host = format!("{regional}.api.riotgames.com");
        let (pm, pt) = (format!("/lol/match/v5/matches/{id}"), format!("/lol/match/v5/matches/{id}/timeline"));
        let (m, t) = tokio::join!(riot.get(&host, &pm, None), riot.get(&host, &pt, None));
        let m = m?;
        let t = t.ok();
        let v = build(id, &m, t.as_ref());
        if !riot.demo && t.is_some() {
            let _ = std::fs::write(&file, v.to_string());
        }
        Ok(localize(v))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn detail_demo() {
        let m = crate::fake::respond("/lol/match/v5/matches/EUW1_x_3").unwrap();
        let t = crate::fake::respond("/lol/match/v5/matches/EUW1_x_3/timeline").unwrap();
        let d = build("EUW1_x_3", &m, Some(&t));
        let ps = d["players"].as_array().unwrap();
        assert_eq!(ps.len(), 10);
        assert_eq!(ps.iter().filter(|p| p["mvp"] == true).count(), 1);
        assert!(ps[0]["build"].as_array().unwrap().len() >= 5);
        assert_eq!(ps[0]["skills"].as_array().unwrap().len(), 18);
        assert!(ps[0]["lane"]["gd15"].is_i64());
        assert_eq!(d["teams"].as_array().unwrap().len(), 2);
        println!("{}", serde_json::to_string(&ps[0]).unwrap());
        assert_eq!(d["remake"], false);
    }
    #[test]
    fn pings_anglais() {
        let v = json!({ "players": [{ "pings": { "aide": 2, "besoin de vision": 1 } }] });
        assert_eq!(localize(v.clone())["players"][0]["pings"]["aide"], 2);
        let e = crate::i18n::sync_scope(true, || localize(v));
        assert_eq!(e["players"][0]["pings"]["assist me"], 2);
        assert_eq!(e["players"][0]["pings"]["need vision"], 1);
    }
    #[test]
    fn remake_sans_note() {
        let p = |k: i64, cs: i64, win: bool| json!({ "team": if win { 200 } else { 100 }, "k": k, "d": 0, "a": 0, "cs": cs, "dmg": 0, "gold": 500, "vision": 0, "win": win });
        let zero: Vec<Value> = (0..10).map(|n| p(0, 0, n >= 5)).collect();
        assert!(is_remake(&zero, 1500.0) && scores(&zero, 25.0).is_empty());
        let short: Vec<Value> = (0..10).map(|n| p(1, 10, n >= 5)).collect();
        assert!(is_remake(&short, 20.0) && !is_remake(&short, 1500.0));
        assert_eq!(scores(&short, 25.0).len(), 10);
    }
}
