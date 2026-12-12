// Tierlist & builds du patch actuel, calcules a partir des parties collectees par ATM App (donnees/stats.json,
// joueurs Diamant II et plus). Le fichier est relu automatiquement quand la collecte le met a jour.
use crate::ddragon::Dd;
use serde_json::{json, Map, Value};
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::{SystemTime, UNIX_EPOCH};

pub const ROLES: [&str; 5] = ["TOP", "JUNGLE", "MIDDLE", "BOTTOM", "UTILITY"];
const K: f64 = 150.0; // lissage du winrate : un champion peu joue est ramene vers 50 %

pub struct Tier {
    stats: PathBuf,
    augs: PathBuf,
    hist: PathBuf,
    st: Mutex<St>,
}
struct St {
    mtime: Option<SystemTime>,
    db: Arc<Value>,
    aug: Arc<Value>,
    lists: HashMap<String, Arc<Value>>, // mode -> tierlist calculee
}

fn now_s() -> i64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs() as i64).unwrap_or(0)
}
fn f(v: &Value) -> f64 {
    v.as_f64().unwrap_or(0.0)
}
fn r1(x: f64) -> f64 {
    (x * 10.0).round() / 10.0
}
fn r2(x: f64) -> f64 {
    (x * 100.0).round() / 100.0
}
/// Groupes de rangs proposes dans la tierlist
pub fn rank_tiers(r: &str) -> Option<&'static [&'static str]> {
    Some(match r {
        "fer-bronze" => &["IRON", "BRONZE"],
        "argent" => &["SILVER"],
        "or" => &["GOLD"],
        "platine" => &["PLATINUM"],
        "emeraude" => &["EMERALD"],
        "diamant" => &["DIAMOND"],
        "master" => &["MASTER", "GRANDMASTER", "CHALLENGER"],
        _ => return None,
    })
}

fn tier_of(rank: usize, n: usize) -> &'static str {
    let p = (rank as f64 + 0.5) / n.max(1) as f64;
    match p {
        p if p <= 0.06 => "S+",
        p if p <= 0.18 => "S",
        p if p <= 0.40 => "A",
        p if p <= 0.70 => "B",
        p if p <= 0.90 => "C",
        _ => "D",
    }
}

impl Tier {
    pub fn new(data: PathBuf, cache: PathBuf) -> Self {
        Tier {
            stats: data.join("stats.json"),
            augs: data.join("augments2.json"),
            hist: cache.join("tierhist.json"),
            st: Mutex::new(St { mtime: None, db: Arc::new(Value::Null), aug: Arc::new(Value::Null), lists: HashMap::new() }),
        }
    }

    /// Donnees a jour (relues si la collecte a sauvegarde depuis la derniere fois)
    fn load(&self) -> (Arc<Value>, Arc<Value>) {
        let mt = std::fs::metadata(&self.stats).and_then(|m| m.modified()).ok();
        let mut st = self.st.lock().unwrap();
        if mt != st.mtime || st.db.is_null() {
            if let Some(v) = std::fs::read_to_string(&self.stats).ok().and_then(|s| serde_json::from_str::<Value>(&s).ok()) {
                st.db = Arc::new(v);
                st.mtime = mt;
                st.lists.clear();
            }
            st.aug = Arc::new(std::fs::read_to_string(&self.augs).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or(Value::Null));
        }
        (st.db.clone(), st.aug.clone())
    }

/// Face-a-face entre deux champions (parties ou ils etaient adversaires dans la meme voie).
    pub fn matchup(&self, a: &str, b: &str) -> Value {
        let (db, _) = self.load();
        let find = |k: &str| db["champs"].as_object().and_then(|m| m.keys().find(|x| x.eq_ignore_ascii_case(k)).cloned());
        let (Some(a), Some(b)) = (find(a), find(b)) else { return Value::Null };
        let v = &db["champs"][&a]["vs"][&b];
        let g = v["g"].as_i64().unwrap_or(0);
        let wr = |c: &str| { let x = &db["champs"][c]; (x["w"].as_f64().unwrap_or(0.0) * 1000.0 / x["g"].as_f64().unwrap_or(1.0).max(1.0)).round() / 10.0 };
        json!({ "a": a, "b": b, "g": g, "wr": if g > 0 { (v["w"].as_f64().unwrap_or(0.0) * 1000.0 / g as f64).round() / 10.0 } else { 0.0 }, "wrA": wr(&a), "wrB": wr(&b), "patch": db["patch"] })
    }

    /// Face-a-face complet : winrate, phase de lane (or / niveaux / duels par niveau), build dans ce matchup (general et OTP).
    pub fn matchup2(&self, a: &str, b: &str, dd: &Dd) -> Value {
        let (db, _) = self.load();
        let find = |k: &str| db["champs"].as_object().and_then(|m| m.keys().find(|x| x.eq_ignore_ascii_case(k)).cloned());
        let (Some(a), Some(b)) = (find(a), find(b)) else { return Value::Null };
        let wr = |e: &Value| r1(f(&e["w"]) * 100.0 / f(&e["g"]).max(1.0));
        let sorted = |m: &Value| -> Vec<(String, Value)> {
            let mut v: Vec<(String, Value)> = m.as_object().map(|o| o.iter().map(|(k, v)| (k.clone(), v.clone())).collect()).unwrap_or_default();
            v.sort_by(|x, y| f(&y.1["g"]).partial_cmp(&f(&x.1["g"])).unwrap());
            v
        };
        // un face-a-face vu depuis `me` contre `op`
        let side = |src: &Value, me: &str, op: &str| -> Value {
            let m = &src[me]["mu"][op];
            let g = f(&m["g"]);
            if g <= 0.0 {
                return Value::Null;
            }
            let pick = |e: &Value| r1(f(&e["g"]) * 100.0 / g.max(1.0));
            let keys: Vec<Value> = sorted(&m["keys"]).iter().take(3).map(|(k, e)| {
                let id: i64 = k.parse().unwrap_or(0);
                json!({ "id": id, "name": dd.rune(id).map(|r| r.name).unwrap_or_default(), "g": e["g"], "pick": pick(e), "wr": wr(e) })
            }).collect();
            let items: Vec<Value> = sorted(&m["items"]).iter().filter_map(|(k, e)| {
                let id: i64 = k.parse().ok()?;
                let it = dd.item(id)?;
                ((it.complete && it.gold >= 2000) || (it.boots && it.gold > 500)).then(|| json!({ "id": id, "name": it.name, "boots": it.boots, "g": e["g"], "pick": pick(e), "wr": wr(e) }))
            }).take(7).collect();
            let n = f(&m["n"]);
            let starts: Vec<Value> = sorted(&m["start"]).iter().take(2).map(|(k, e)| json!({ "items": k.split('-').filter_map(|x| x.parse::<i64>().ok()).collect::<Vec<_>>(), "g": e["g"], "wr": wr(e) })).collect();
            let skills: Vec<Value> = sorted(&m["skills"]).iter().take(1).map(|(k, e)| json!({ "order": k, "g": e["g"], "wr": wr(e) })).collect();
            let arr = |k: &str| -> Vec<f64> { m[k].as_array().map(|a| a.iter().map(f).collect()).unwrap_or_default() };
            let (gd, xd, gn) = (arr("gd"), arr("xd"), arr("gn"));
            let phase: Vec<Value> = [5, 10, 15, 20, 25].iter().enumerate().filter(|(i, _)| gn.get(*i).copied().unwrap_or(0.0) >= 1.0).map(|(i, mk)| {
                json!({ "min": mk, "gold": (gd[i] / gn[i]).round(), "lvl": r1(xd[i] / gn[i]), "n": gn[i] })
            }).collect();
            let (kw, kl) = (arr("kw"), arr("kl"));
            let duels: Vec<Value> = ["1-2", "3-5", "6-8", "9-10", "11-13", "14-18"].iter().enumerate().map(|(i, lab)| {
                let (w, l) = (kw.get(i).copied().unwrap_or(0.0), kl.get(i).copied().unwrap_or(0.0));
                json!({ "lv": lab, "w": w, "l": l, "wr": if w + l > 0.0 { r1(w * 100.0 / (w + l)) } else { -1.0 } })
            }).collect();
            json!({ "g": g, "wr": wr(m), "n": n, "keys": keys, "items": items, "starts": starts, "skills": skills, "phase": phase, "duels": duels,
                    "fb": if f(&m["fbn"]) > 0.0 { json!(r1(f(&m["fb"]) * 100.0 / f(&m["fbn"]))) } else { Value::Null }, "fbn": m["fbn"] })
        };
        let otp_key = |k: &str| db["otp"].as_object().and_then(|m| m.keys().find(|x| x.eq_ignore_ascii_case(k)).cloned()).unwrap_or_default();
        let v = &db["champs"][&a]["vs"][&b];
        let g = f(&v["g"]);
        let (ca, cb) = (dd.champ_by_id(&a), dd.champ_by_id(&b));
        json!({
            "a": a, "b": b, "nameA": ca.name, "nameB": cb.name, "imgA": ca.id, "imgB": cb.id,
            "g": g, "wr": if g > 0.0 { wr(v) } else { 0.0 }, "wrA": wr(&db["champs"][&a]), "wrB": wr(&db["champs"][&b]), "patch": db["patch"],
            "me": side(&db["champs"], &a, &b),
            "him": side(&db["champs"], &b, &a),
            "otp": side(&db["otp"], &otp_key(&a), &b),
            "otpHim": side(&db["otp"], &otp_key(&b), &a),
        })
    }

    /// Data Studio : statistiques globales des parties collectees (sorts, runes, objets, competences, roles, champions).
    pub fn studio(&self, dd: &Dd) -> Value {
        let (db, _) = self.load();
        let champs = db["champs"].as_object().cloned().unwrap_or_default();
        let total: i64 = champs.values().map(|c| c["g"].as_i64().unwrap_or(0)).sum::<i64>().max(1); // = parties x 10
        let matches = db["matches"].as_i64().unwrap_or(0);
        let mut agg: HashMap<&str, HashMap<String, (i64, i64)>> = HashMap::new();
        let mut roles: HashMap<String, i64> = HashMap::new();
        for c in champs.values() {
            for k in ["keys", "spells", "items", "skills", "sec"] {
                if let Some(o) = c[k].as_object() {
                    let e = agg.entry(k).or_default();
                    for (id, v) in o {
                        let x = e.entry(id.clone()).or_insert((0, 0));
                        x.0 += v["g"].as_i64().unwrap_or(0);
                        x.1 += v["w"].as_i64().unwrap_or(0);
                    }
                }
            }
            if let Some(o) = c["pos"].as_object() {
                for (r, n) in o {
                    *roles.entry(r.clone()).or_default() += n.as_i64().unwrap_or(0);
                }
            }
        }
        let rows = |k: &str, min: i64, filter: &dyn Fn(&str) -> bool| -> Vec<Value> {
            let mut v: Vec<(String, (i64, i64))> = agg.get(k).map(|m| m.iter().filter(|(id, x)| x.0 >= min && filter(id)).map(|(a, b)| (a.clone(), *b)).collect()).unwrap_or_default();
            v.sort_by(|a, b| b.1 .0.cmp(&a.1 .0));
            v.into_iter().take(15).map(|(id, (g, w))| json!({ "id": id, "g": g, "pr": (g as f64 * 1000.0 / total as f64).round() / 10.0, "wr": (w as f64 * 1000.0 / g.max(1) as f64).round() / 10.0 })).collect()
        };
        let none = |_: &str| true;
        let finished = |id: &str| dd.item(id.parse().unwrap_or(0)).map(|i| i.gold >= 2200).unwrap_or(false);
        let mut ch: Vec<Value> = champs
            .iter()
            .map(|(id, c)| {
                let g = c["g"].as_i64().unwrap_or(0);
                json!({ "id": id, "g": g, "pr": (g as f64 * 1000.0 / matches.max(1) as f64).round() / 10.0, "wr": (c["w"].as_i64().unwrap_or(0) as f64 * 1000.0 / g.max(1) as f64).round() / 10.0 })
            })
            .collect();
        ch.sort_by(|a, b| b["g"].as_i64().cmp(&a["g"].as_i64()));
        let mut best: Vec<Value> = ch.iter().filter(|c| c["g"].as_i64().unwrap_or(0) >= 150).cloned().collect();
        best.sort_by(|a, b| b["wr"].as_f64().partial_cmp(&a["wr"].as_f64()).unwrap());
        let worst: Vec<Value> = best.iter().rev().take(10).cloned().collect();
        let mut rl: Vec<(String, i64)> = roles.into_iter().collect();
        rl.sort_by(|a, b| b.1.cmp(&a.1));
        // les plus bannis (taux de bannissement sur les parties comptees depuis le debut du suivi)
        let bans_n = f(&db["bans_n"]);
        let mut banned: Vec<Value> = if bans_n >= 1000.0 {
            db["bans"].as_object().map(|o| o.iter().filter_map(|(k, n)| {
                let c = dd.champ_by_key(k.parse().ok()?)?;
                let cc = &champs.get(&c.id).cloned().unwrap_or(Value::Null);
                let g = cc["g"].as_i64().unwrap_or(0);
                Some(json!({ "id": c.id, "g": n, "pr": (f(n) * 1000.0 / bans_n).round() / 10.0, "wr": (cc["w"].as_i64().unwrap_or(0) as f64 * 1000.0 / g.max(1) as f64).round() / 10.0 }))
            }).collect()).unwrap_or_default()
        } else { vec![] };
        banned.sort_by(|a, b| f(&b["pr"]).partial_cmp(&f(&a["pr"])).unwrap());
        banned.truncate(10);
        json!({ "patch": db["patch"], "matches": matches, "champions": champs.len(),
            "keystones": rows("keys", 50, &none), "spells": rows("spells", 50, &none), "items": rows("items", 100, &finished), "skills": rows("skills", 50, &none), "styles": rows("sec", 50, &none),
            "picked": ch.iter().take(10).cloned().collect::<Vec<_>>(), "banned": banned, "best": best.iter().take(10).cloned().collect::<Vec<_>>(), "worst": worst,
            "roles": rl.iter().map(|(r, n)| json!({ "role": r, "n": n })).collect::<Vec<_>>() })
    }

    /// Toutes les icones d'augments connues (id, url)
    pub fn aug_icons(&self) -> Vec<(String, String)> {
        let (_, aug) = self.load();
        aug.as_object().map(|o| o.iter().filter_map(|(k, v)| v["i"].as_str().filter(|u| !u.is_empty()).map(|u| (k.clone(), u.to_string()))).collect()).unwrap_or_default()
    }
    pub fn aug_icon(&self, id: &str) -> Option<String> {
        let (_, aug) = self.load();
        aug[id]["i"].as_str().map(String::from)
    }

    fn updated(&self) -> i64 {
        self.st.lock().unwrap().mtime.and_then(|t| t.duration_since(UNIX_EPOCH).ok()).map(|d| d.as_secs() as i64).unwrap_or(0)
    }

    // ---------------------------------------------------------------- tierlist
    /// Modes de jeu qui ont des donnees : patch et nombre de parties (les onglets vides sont caches)
    pub fn modes_info(&self) -> Value {
        let (db, _) = self.load();
        let mut o = serde_json::Map::new();
        if let Some(m) = db["modes"].as_object() {
            for (k, v) in m {
                if f(&v["matches"]) > 0.0 {
                    o.insert(k.clone(), json!({ "patch": v["patch"], "matches": v["matches"], "current": v["patch"] == db["patch"] }));
                }
            }
        }
        Value::Object(o)
    }

    pub fn tierlist(&self, mode: &str, rank: Option<&str>, dd: &Dd) -> Arc<Value> {
        let (db, _) = self.load();
        let tiers = rank.and_then(rank_tiers);
        let key = format!("{mode}|{}", if tiers.is_some() { rank.unwrap_or("") } else { "" });
        if let Some(v) = self.st.lock().unwrap().lists.get(&key) {
            return v.clone();
        }
        let v = Arc::new(match mode {
            "arena" | "mayhem" | "aram" => self.list_mode(&db, mode, dd),
            _ => self.list_ranked(&db, tiers, dd),
        });
        self.st.lock().unwrap().lists.insert(key, v.clone());
        v
    }

    fn list_ranked(&self, db0: &Value, tiers: Option<&'static [&'static str]>, dd: &Dd) -> Value {
        // tierlist d'un rang : victoires et parties de chaque champion dans ce rang seulement (collecte par rang),
        // reparties entre ses roles comme sur l'ensemble des parties
        let filtered;
        let db = if let Some(ts) = tiers {
            let mut d = db0.clone();
            let mut total = 0.0;
            for t in ts {
                total += f(&db0["ranks"][*t]);
            }
            d["matches"] = json!(total);
            if let Some(champs) = d["champs"].as_object_mut() {
                for (name, c) in champs.iter_mut() {
                    let (mut g, mut w) = (0.0, 0.0);
                    for t in ts {
                        g += f(&db0["tiers"][*t][name]["g"]);
                        w += f(&db0["tiers"][*t][name]["w"]);
                    }
                    let cg = f(&c["g"]).max(1.0);
                    let ratio = g / cg;
                    if let Some(pos) = c["pos"].as_object_mut() {
                        for (_, n) in pos.iter_mut() {
                            *n = json!(f(n) * ratio);
                        }
                    }
                    c["g"] = json!(g);
                    c["w"] = json!(w);
                    c["rw"] = json!({}); // pas de winrate par role par rang : on prend celui du champion
                }
            }
            filtered = d;
            &filtered
        } else {
            db0
        };
        let total = f(&db["matches"]).max(1.0);
        let min_g = if tiers.is_some() { (total * 0.002).max(12.0) } else { (total * 0.002).max(30.0) };
        // une entree par champion et par role joue
        let mut rows: Vec<(String, String, f64, f64, f64, f64)> = vec![]; // champ, role, g, w, wr, pr
        for (name, c) in db["champs"].as_object().into_iter().flatten() {
            let cg = f(&c["g"]);
            for (pos, n) in c["pos"].as_object().into_iter().flatten() {
                let n = f(n);
                if !ROLES.contains(&pos.as_str()) || n < min_g || n < cg * 0.1 {
                    continue;
                }
                // winrate du role si la collecte l'a enregistre, sinon winrate global du champion
                let rw = &c["rw"][pos];
                let (g, w) = if f(&rw["g"]) >= 10.0 { (f(&rw["g"]), f(&rw["w"])) } else { (cg, f(&c["w"])) };
                rows.push((name.clone(), pos.clone(), n, w * n / g.max(1.0), w / g.max(1.0) * 100.0, n / total * 100.0));
            }
        }
        // score : winrate lisse + un peu de popularite ; tier = rang dans son role
        let score = |r: &(String, String, f64, f64, f64, f64)| ((r.3 + 0.5 * K) / (r.2 + K) - 0.5) * 100.0 + 0.8 * r.5.max(0.05).ln();
        let mut tiers: HashMap<(String, String), (&'static str, f64)> = HashMap::new();
        for role in ROLES {
            let mut v: Vec<&(String, String, f64, f64, f64, f64)> = rows.iter().filter(|r| r.1 == role).collect();
            v.sort_by(|a, b| score(b).partial_cmp(&score(a)).unwrap());
            let n = v.len();
            for (i, r) in v.iter().enumerate() {
                tiers.insert((r.0.clone(), r.1.clone()), (tier_of(i, n), score(r)));
            }
        }
        let prev = self.history(db, &rows);
        let bans_n = f(&db0["bans_n"]);
        let banrate = |key: i64| -> Value { if bans_n >= 1000.0 { json!(r2(f(&db0["bans"][key.to_string()]) / bans_n * 100.0)) } else { Value::Null } };
        let mut out: Vec<Value> = rows
            .iter()
            .map(|r| {
                let c = dd.champ_by_id(&r.0);
                let (t, s) = tiers[&(r.0.clone(), r.1.clone())];
                let key = format!("{}|{}", r.0, r.1);
                json!({ "champ": c.id, "key": r.0, "name": c.name, "role": r.1, "tier": t, "score": r2(s), "wr": r2(r.4), "pr": r2(r.5), "g": r.2,
                        "dwr": prev.get(&key).map(|p| r2(r.4 - p)), "br": banrate(c.key) })
            })
            .collect();
        out.sort_by(|a, b| f(&b["score"]).partial_cmp(&f(&a["score"])).unwrap());
        json!({ "mode": "ranked", "patch": db["patch"], "matches": db["matches"], "rank": "Tous rangs", "region": "EUW", "updated": self.updated(), "champs": out })
    }

    /// Evolution du winrate : on garde une photo par jour (par patch) et on compare a celle d'il y a au moins 20 h.
    fn history(&self, db: &Value, rows: &[(String, String, f64, f64, f64, f64)]) -> HashMap<String, f64> {
        let patch = db["patch"].as_str().unwrap_or("").to_string();
        let mut h: Value = std::fs::read_to_string(&self.hist).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or(json!({}));
        if h["patch"].as_str() != Some(patch.as_str()) {
            h = json!({ "patch": patch, "snaps": [] });
        }
        let now = now_s();
        let snaps = h["snaps"].as_array().cloned().unwrap_or_default();
        let old = snaps.iter().filter(|s| now - s["t"].as_i64().unwrap_or(now) >= 20 * 3600).last();
        let prev: HashMap<String, f64> = old.and_then(|s| s["wr"].as_object()).map(|o| o.iter().map(|(k, v)| (k.clone(), f(v))).collect()).unwrap_or_default();
        let last_t = snaps.last().and_then(|s| s["t"].as_i64()).unwrap_or(0);
        if now - last_t >= 20 * 3600 {
            let wr: Map<String, Value> = rows.iter().map(|r| (format!("{}|{}", r.0, r.1), json!(r2(r.4)))).collect();
            let mut s2 = snaps.clone();
            s2.push(json!({ "t": now, "wr": wr }));
            let start = s2.len().saturating_sub(10);
            h["snaps"] = json!(s2[start..].to_vec());
            if let Some(dir) = self.hist.parent() {
                let _ = std::fs::create_dir_all(dir);
            }
            let _ = std::fs::write(&self.hist, h.to_string());
        }
        prev
    }

    fn list_mode(&self, db: &Value, mode: &str, dd: &Dd) -> Value {
        let m = &db["modes"][mode];
        let total = f(&m["matches"]).max(1.0);
        let arena = mode == "arena";
        let min_g = (total * 0.004).max(15.0);
        let mut out: Vec<Value> = m["champs"]
            .as_object()
            .into_iter()
            .flatten()
            .filter(|(_, c)| f(&c["g"]) >= min_g)
            .map(|(name, c)| {
                let g = f(&c["g"]);
                let pr = g / total * 100.0;
                let (pl, top1, wr) = (f(&c["pl"]) / g, f(&c["f"]) / g * 100.0, f(&c["w"]) / g * 100.0);
                // Arena : place moyenne lissee vers 4,5 ; Mayhem : winrate lisse
                let score = if arena { -((f(&c["pl"]) + 4.5 * 60.0) / (g + 60.0)) * 4.0 + 0.5 * pr.max(0.05).ln() } else { ((f(&c["w"]) + 0.5 * K) / (g + K) - 0.5) * 100.0 + 0.8 * pr.max(0.05).ln() };
                let ch = dd.champ_by_id(name);
                json!({ "champ": ch.id, "key": name, "name": ch.name, "role": "", "score": r2(score), "g": g, "pr": r2(pr), "pl": r2(pl), "top1": r1(top1), "wr": r2(wr) })
            })
            .collect();
        out.sort_by(|a, b| f(&b["score"]).partial_cmp(&f(&a["score"])).unwrap());
        let n = out.len();
        for (i, c) in out.iter_mut().enumerate() {
            c["tier"] = json!(tier_of(i, n));
        }
        json!({ "mode": mode, "patch": m["patch"], "matches": m["matches"], "rank": "Tous rangs", "region": "EUW", "updated": self.updated(), "champs": out })
    }

    // ---------------------------------------------------------------- OTP d'un champion
    /// Meilleurs one-tricks EUW du champion, build tire uniquement de leurs parties dessus, et leurs dernieres parties.
    pub fn otp(&self, key: &str, dd: &Dd) -> Value {
        let (db, _) = self.load();
        let same = |a: &str| a.eq_ignore_ascii_case(key);
        let mut players: Vec<Value> = db["otps"].as_array().map(|v| v.iter().filter(|o| same(o["champ"].as_str().unwrap_or(""))).map(|o| json!({
            "n": o["n"], "t": o["t"], "tier": o["tier"], "lp": o["lp"], "g": o["g"], "wr": o["wr"], "share": o["share"], "badge": o["badge"],
            "reg": if o["reg"].as_str().unwrap_or("").is_empty() { json!("euw1") } else { o["reg"].clone() }, "src": o["src"]
        })).collect()).unwrap_or_default();
        let n_players = players.len();
        // LegendsTracker d'abord (vrais OTP), puis les joueurs des videos par LP
        players.sort_by(|a, b| (b["src"] != "video").cmp(&(a["src"] != "video")).then(f(&b["lp"]).partial_cmp(&f(&a["lp"])).unwrap()));
        players.truncate(24);
        let ck = db["otp"].as_object().and_then(|m| m.keys().find(|k| same(k)).cloned());
        let c = ck.as_ref().map(|k| db["otp"][k].clone()).unwrap_or(Value::Null);
        let cg = f(&c["g"]);
        let wr = |e: &Value| r1(f(&e["w"]) / f(&e["g"]).max(1.0) * 100.0);
        let pick = |e: &Value| r1(f(&e["g"]) / cg.max(1.0) * 100.0);
        let sorted = |m: &Value| -> Vec<(String, Value)> {
            let mut v: Vec<(String, Value)> = m.as_object().map(|o| o.iter().map(|(k, v)| (k.clone(), v.clone())).collect()).unwrap_or_default();
            v.sort_by(|a, b| f(&b.1["g"]).partial_cmp(&f(&a.1["g"])).unwrap());
            v
        };
        let mut build = Value::Null;
        if cg > 0.0 {
            let keys: Vec<Value> = sorted(&c["keys"]).iter().filter(|(k, _)| k != "0").take(3).map(|(k, e)| {
                let id: i64 = k.parse().unwrap_or(0);
                json!({ "id": id, "name": dd.rune(id).map(|r| r.name).unwrap_or_else(|| format!("Rune {id}")), "pick": pick(e), "wr": wr(e) })
            }).collect();
            let sec: Vec<Value> = sorted(&c["sec"]).iter().filter(|(k, _)| k != "0").take(2).map(|(k, e)| {
                let id: i64 = k.parse().unwrap_or(0);
                json!({ "id": id, "name": dd.rune(id).map(|r| r.name).unwrap_or_else(|| format!("Arbre {id}")), "pick": pick(e), "wr": wr(e) })
            }).collect();
            let spells: Vec<Value> = sorted(&c["spells"]).iter().take(2).map(|(k, e)| {
                let ids: Vec<String> = k.split('-').map(|x| dd.spell(x.parse().unwrap_or(0))).collect();
                json!({ "spells": ids, "pick": pick(e), "wr": wr(e) })
            }).collect();
            let skills: Vec<Value> = sorted(&c["skills"]).iter().take(2).map(|(k, e)| json!({ "order": k, "g": e["g"], "wr": wr(e) })).collect();
            let known = dd.item(3031).is_some();
            let (mut core, mut boots) = (vec![], vec![]);
            for (k, e) in sorted(&c["items"]) {
                let n: i64 = k.parse().unwrap_or(0);
                let js = json!({ "id": n, "name": dd.item(n).map(|i| i.name).unwrap_or_else(|| format!("Objet {n}")), "pick": pick(&e), "wr": wr(&e) });
                match dd.item(n) {
                    Some(i) if i.boots => { if boots.len() < 2 && i.gold > 500 { boots.push(js); } }
                    Some(i) if i.complete && i.gold >= 2000 => { if core.len() < 6 { core.push(js); } }
                    None if !known => { if core.len() < 6 { core.push(js); } }
                    _ => {}
                }
            }
            let mut pos: Vec<(String, f64)> = c["pos"].as_object().map(|o| o.iter().map(|(k, v)| (k.clone(), f(v))).collect()).unwrap_or_default();
            pos.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap());
            // avec qui / contre qui : champions croises au moins 3 fois
            let team = |m: &Value, best: bool| -> Vec<Value> {
                let mut v: Vec<Value> = sorted(m).iter().filter(|(_, e)| f(&e["g"]) >= 3.0).map(|(k, e)| {
                    let o = dd.champ_by_id(k);
                    json!({ "champ": o.id, "key": k, "name": o.name, "g": e["g"], "wr": wr(e) })
                }).collect();
                v.sort_by(|a, b| if best { f(&b["wr"]).partial_cmp(&f(&a["wr"])).unwrap() } else { f(&a["wr"]).partial_cmp(&f(&b["wr"])).unwrap() });
                v.truncate(6);
                v
            };
            let rp = sorted(&c["rp"]).first().map(|(k, e)| json!({ "page": k, "g": e["g"], "wr": wr(e) }));
            build = json!({ "g": cg, "wr": wr(&c), "page": rp,
                "with": { "best": team(&c["with"], true), "worst": team(&c["with"], false) },
                "foes": { "easy": team(&c["foes"], true), "hard": team(&c["foes"], false) },
                "keystones": keys, "secondary": sec, "spells": spells, "skills": skills, "items": { "core": core, "boots": boots }, "role": pos.first().map(|p| p.0.clone()) });
        }
        let all_games: Vec<Value> = ck.as_ref().and_then(|k| db["otp_games"][k].as_array().cloned()).unwrap_or_default();
        // depart et chemin d'objets (3 premiers objets finis) les plus frequents dans leurs parties
        let mut starts: HashMap<String, (i64, i64)> = HashMap::new();
        let mut paths: HashMap<String, (i64, i64)> = HashMap::new();
        for g in &all_games {
            let w = if g["win"].as_bool().unwrap_or(false) { 1 } else { 0 };
            let ids = |k: &str| -> Vec<i64> { g[k].as_array().map(|a| a.iter().filter_map(|x| x.as_i64()).collect()).unwrap_or_default() };
            let mut st0 = ids("start");
            if !st0.is_empty() {
                st0.sort();
                let e = starts.entry(st0.iter().map(|x| x.to_string()).collect::<Vec<_>>().join("-")).or_default();
                e.0 += 1;
                e.1 += w;
            }
            let core: Vec<String> = ids("order").into_iter().filter(|&n| dd.item(n).map(|i| (i.complete && i.gold >= 2000) || (i.boots && i.gold > 500)).unwrap_or(false)).take(3).map(|x| x.to_string()).collect();
            if core.len() == 3 {
                let e = paths.entry(core.join("-")).or_default();
                e.0 += 1;
                e.1 += w;
            }
        }
        let top_sets = |m: HashMap<String, (i64, i64)>| -> Vec<Value> {
            let mut v: Vec<(String, (i64, i64))> = m.into_iter().collect();
            v.sort_by(|a, b| b.1 .0.cmp(&a.1 .0));
            v.into_iter().take(3).map(|(k, (g, w))| json!({ "items": k.split('-').filter_map(|x| x.parse::<i64>().ok()).collect::<Vec<_>>(), "g": g, "wr": r1(w as f64 * 100.0 / g.max(1) as f64) })).collect()
        };
        let (starts, paths) = (top_sets(starts), top_sets(paths));
        if let Some(b) = build.as_object_mut() {
            b.insert("starts".into(), json!(starts));
            b.insert("paths".into(), json!(paths));
        }
        let games: Vec<Value> = all_games.into_iter().take(15).map(|mut g| {
            g["keyName"] = json!(dd.rune(g["key"].as_i64().unwrap_or(0)).map(|r| r.name).unwrap_or_default());
            g["spellIds"] = json!(g["spells"].as_array().map(|a| a.iter().map(|x| dd.spell(x.as_i64().unwrap_or(0))).collect::<Vec<_>>()).unwrap_or_default());
            if let Some(v) = g["vs"].as_str().filter(|v| !v.is_empty()) {
                let o = dd.champ_by_id(v);
                g["vsImg"] = json!(o.id);
                g["vsName"] = json!(o.name);
            }
            g
        }).collect();
        json!({ "players": players, "nPlayers": n_players, "build": build, "games": games, "updated": db["otp_at"] })
    }

    // ---------------------------------------------------------------- page build d'un champion
    pub fn champion(&self, key: &str, mode: &str, role: Option<&str>, dd: &Dd) -> Option<Value> {
        let (db, aug) = self.load();
        let list = self.tierlist(mode, None, dd);
        let entries: Vec<&Value> = list["champs"].as_array()?.iter().filter(|c| c["key"].as_str().map(|k| k.eq_ignore_ascii_case(key)).unwrap_or(false)).collect();
        let ranked = mode != "arena" && mode != "mayhem" && mode != "aram";
        let c = if ranked { db["champs"].as_object()?.iter().find(|(k, _)| k.eq_ignore_ascii_case(key))?.1.clone() } else { db["modes"][mode]["champs"].as_object()?.iter().find(|(k, _)| k.eq_ignore_ascii_case(key))?.1.clone() };
        let real_key = if ranked { db["champs"].as_object()?.keys().find(|k| k.eq_ignore_ascii_case(key))?.clone() } else { db["modes"][mode]["champs"].as_object()?.keys().find(|k| k.eq_ignore_ascii_case(key))?.clone() };
        let info = dd.champ_by_id(&real_key);
        // poste par defaut : le plus joue (comme les autres sites), pas le mieux classe
        let most = entries.iter().max_by(|a, b| f(&a["pr"]).partial_cmp(&f(&b["pr"])).unwrap_or(std::cmp::Ordering::Equal));
        let entry = role.and_then(|r| entries.iter().find(|e| e["role"] == r)).or(most).map(|e| (*e).clone());
        // build propre a ce poste quand il y a assez de parties, sinon build tous postes confondus
        let erole = entry.as_ref().and_then(|e| e["role"].as_str()).unwrap_or("").to_string();
        let rbv = &c["rb"][erole.as_str()];
        let per_role = ranked && f(&rbv["g"]) >= 80.0;
        let rbx = rbv.clone();
        let c = if per_role { rbv.clone() } else { c };
        let cg = f(&c["g"]).max(1.0);
        let pct = |g: f64| r1(g / cg * 100.0);
        let wr = |e: &Value| r2(f(&e["w"]) / f(&e["g"]).max(1.0) * 100.0);
        let sorted = |m: &Value| -> Vec<(String, Value)> {
            let mut v: Vec<(String, Value)> = m.as_object().map(|o| o.iter().map(|(k, v)| (k.clone(), v.clone())).collect()).unwrap_or_default();
            v.sort_by(|a, b| f(&b.1["g"]).partial_cmp(&f(&a.1["g"])).unwrap());
            v
        };
        let item_js = |id: &str, e: &Value, extra: Value| {
            let n: i64 = id.parse().unwrap_or(0);
            let it = dd.item(n);
            let mut o = json!({ "id": n, "name": it.as_ref().map(|i| i.name.clone()).unwrap_or_else(|| format!("Objet {n}")), "g": e["g"], "pick": pct(f(&e["g"])), "wr": wr(e) });
            if let (Some(o2), Some(x)) = (o.as_object_mut(), extra.as_object()) {
                for (k, v) in x {
                    o2.insert(k.clone(), v.clone());
                }
            }
            o
        };
        let roles_js: Vec<Value> = {
            let mut v: Vec<Value> = entries.iter().map(|e| json!({ "role": e["role"], "tier": e["tier"], "pr": e["pr"], "wr": e["wr"], "br": e["br"] })).collect();
            v.sort_by(|a, b| f(&b["pr"]).partial_cmp(&f(&a["pr"])).unwrap());
            v
        };
        let mut out = json!({
            "mode": mode, "key": real_key, "champ": info.id, "name": info.name, "tags": info.tags, "patch": if ranked { db["patch"].clone() } else { db["modes"][mode]["patch"].clone() },
            "g": cg, "per_role": per_role, "entry": entry, "roles": roles_js,
        });

        if ranked {
            // runes
            let keys: Vec<Value> = sorted(&c["keys"]).iter().filter(|(k, _)| k != "0").take(4).map(|(k, e)| {
                let id: i64 = k.parse().unwrap_or(0);
                let r = dd.rune(id);
                json!({ "id": id, "name": r.map(|r| r.name).unwrap_or_else(|| format!("Rune {id}")), "pick": pct(f(&e["g"])), "wr": wr(e), "g": e["g"] })
            }).collect();
            let sec: Vec<Value> = sorted(&c["sec"]).iter().filter(|(k, _)| k != "0").take(3).map(|(k, e)| {
                let id: i64 = k.parse().unwrap_or(0);
                json!({ "id": id, "name": dd.rune(id).map(|r| r.name).unwrap_or_else(|| format!("Arbre {id}")), "pick": pct(f(&e["g"])), "wr": wr(e) })
            }).collect();
            let spells: Vec<Value> = sorted(&c["spells"]).iter().take(3).map(|(k, e)| {
                let ids: Vec<String> = k.split('-').map(|x| dd.spell(x.parse().unwrap_or(0))).collect();
                json!({ "spells": ids, "pick": pct(f(&e["g"])), "wr": wr(e) })
            }).collect();
            let sk = sorted(&c["skills"]);
            let skg: f64 = sk.iter().map(|(_, e)| f(&e["g"])).sum::<f64>().max(1.0);
            let skills: Vec<Value> = sk.iter().take(3).map(|(k, e)| json!({ "order": k, "pick": r1(f(&e["g"]) / skg * 100.0), "wr": wr(e) })).collect();
            // objets : bottes a part, puis objets finis les plus achetes
            let known = !dd.item(3031).is_none();
            let mut boots = vec![];
            let mut core = vec![];
            for (k, e) in sorted(&c["items"]) {
                let n: i64 = k.parse().unwrap_or(0);
                let it = dd.item(n);
                if f(&e["g"]) < cg * 0.02 {
                    continue;
                }
                match it {
                    Some(i) if i.boots => { if boots.len() < 3 && i.gold > 500 { boots.push(item_js(&k, &e, json!({}))); } }
                    Some(i) if i.complete && i.gold >= 2000 => { if core.len() < 8 { core.push(item_js(&k, &e, json!({}))); } }
                    None if !known => { if core.len() < 10 { core.push(item_js(&k, &e, json!({}))); } }
                    _ => {}
                }
            }
            // matchups : seulement les adversaires assez souvent rencontres
            let vs = sorted(&c["vs"]);
            let min_vs = (cg * 0.01).max(8.0);
            let mut mu: Vec<Value> = vs.iter().filter(|(_, e)| f(&e["g"]) >= min_vs).map(|(k, e)| {
                let o = dd.champ_by_id(k);
                json!({ "champ": o.id, "key": k, "name": o.name, "g": e["g"], "wr": wr(e) })
            }).collect();
            mu.sort_by(|a, b| f(&b["wr"]).partial_cmp(&f(&a["wr"])).unwrap());
            let strong: Vec<Value> = mu.iter().take(6).cloned().collect();
            let weak: Vec<Value> = mu.iter().rev().take(6).cloned().collect();
            // page de runes complete la plus jouee (4 primaires, 2 secondaires, 3 fragments)
            let rpv = sorted(&c["rp"]);
            let rpg: f64 = rpv.iter().map(|(_, e)| f(&e["g"])).sum::<f64>().max(1.0);
            let pages: Vec<Value> = rpv.iter().take(2).filter_map(|(k, e)| {
                let mut parts = k.split('|');
                let (pa, pb, sh) = (parts.next()?, parts.next()?, parts.next()?);
                let (ps, pr) = pa.split_once(':')?;
                let (ss, sr) = pb.split_once(':')?;
                let ids = |x: &str| -> Vec<i64> { x.split(',').filter_map(|n| n.parse().ok()).collect() };
                let mut perks = ids(pr);
                perks.extend(ids(sr));
                perks.extend(ids(sh));
                let names: Vec<String> = perks.iter().take(6).map(|&n| dd.rune(n).map(|r| r.name).unwrap_or_default()).collect();
                Some(json!({ "primary": ps.parse::<i64>().ok()?, "sub": ss.parse::<i64>().ok()?, "perks": perks, "names": names, "pick": r1(f(&e["g"]) / rpg * 100.0), "wr": wr(e), "g": e["g"] }))
            }).collect();
            out["pages"] = json!(pages);
            out["runes"] = json!({ "keystones": keys, "secondary": sec });
            out["spells"] = json!(spells);
            out["skills"] = json!(skills);
            out["items"] = json!({ "core": core, "boots": boots });
            out["matchups"] = json!({ "strong": strong, "weak": weak, "min": min_vs });
            // depart, montee des sorts niveau par niveau, chemin d'objets (donnees du poste, d'apres les chronologies)
            let ids_name = |k: &str| -> Vec<Value> { k.split('-').filter_map(|x| x.parse::<i64>().ok()).map(|n| json!({ "id": n, "name": dd.item(n).map(|i| i.name).unwrap_or_default() })).collect() };
            let st = sorted(&rbx["start"]);
            let stg: f64 = st.iter().map(|(_, e)| f(&e["g"])).sum::<f64>().max(1.0);
            // depart sans les balises (3340, 3363, 3364) ; les objets en double sont regroupes (« Potion de soin x2 »)
            let start_items = |k: &str| -> Vec<Value> {
                let mut v: Vec<(i64, i64)> = vec![];
                for n in k.split('-').filter_map(|x| x.parse::<i64>().ok()).filter(|n| ![3340, 3363, 3364].contains(n)) {
                    match v.iter_mut().find(|x| x.0 == n) { Some(x) => x.1 += 1, None => v.push((n, 1)) }
                }
                v.into_iter().map(|(n, c)| json!({ "id": n, "n": c, "name": dd.item(n).map(|i| i.name).unwrap_or_default() })).collect()
            };
            let mut sm: Vec<(String, f64, f64)> = vec![];
            for (k, e) in st.iter() {
                let key = start_items(k).iter().map(|x| format!("{}x{}", x["id"], x["n"])).collect::<Vec<_>>().join("-");
                match sm.iter_mut().find(|x| x.0 == key) { Some(x) => { x.1 += f(&e["g"]); x.2 += f(&e["w"]); } None => sm.push((key, f(&e["g"]), f(&e["w"]))) }
            }
            sm.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap());
            let starts: Vec<Value> = sm.iter().filter(|x| x.1 >= 10.0 && !x.0.is_empty()).take(3).map(|(k, g, w)| {
                let items: Vec<Value> = k.split('-').filter_map(|p| { let (id, n) = p.split_once('x')?; let id: i64 = id.parse().ok()?; Some(json!({ "id": id, "n": n.parse::<i64>().unwrap_or(1), "name": dd.item(id).map(|i| i.name).unwrap_or_default() })) }).collect();
                json!({ "items": items, "pick": r1(g / stg * 100.0), "wr": r1(w / g.max(1.0) * 100.0), "g": g })
            }).collect();
            let lv = sorted(&rbx["lvl"]);
            let lvg: f64 = lv.iter().map(|(_, e)| f(&e["g"])).sum::<f64>().max(1.0);
            let lvl: Vec<Value> = lv.iter().filter(|(_, e)| f(&e["g"]) >= 10.0).take(2).map(|(k, e)| json!({ "seq": k, "pick": r1(f(&e["g"]) / lvg * 100.0), "wr": wr(e), "g": e["g"] })).collect();
            let mut combos: HashMap<String, (f64, f64)> = HashMap::new();
            let mut n_paths: f64 = 0.0;
            for p in rbx["paths"].as_array().cloned().unwrap_or_default() {
                let Some((w, list)) = p.as_str().and_then(|x| x.split_once('|')) else { continue };
                let core3: Vec<i64> = list.split(',').filter_map(|x| x.parse::<i64>().ok()).filter(|&n| dd.item(n).map(|i| i.complete && i.gold >= 2000 && !i.boots).unwrap_or(false)).take(3).collect();
                if core3.len() < 3 { continue; }
                n_paths += 1.0;
                let e = combos.entry(core3.iter().map(|x| x.to_string()).collect::<Vec<_>>().join("-")).or_default();
                e.0 += 1.0;
                if w == "1" { e.1 += 1.0; }
            }
            let mut cv: Vec<(String, (f64, f64))> = combos.into_iter().filter(|(_, e)| e.0 >= 8.0).collect();
            cv.sort_by(|a, b| b.1 .0.partial_cmp(&a.1 .0).unwrap());
            let paths: Vec<Value> = cv.iter().take(3).map(|(k, e)| json!({ "items": ids_name(k), "pick": r1(e.0 / n_paths.max(1.0) * 100.0), "wr": r1(e.1 / e.0 * 100.0), "g": e.0 })).collect();
            out["start"] = json!(starts);
            out["lvl"] = json!(lvl);
            out["paths"] = json!(paths);
        } else {
            let arena = mode == "arena";
            let place = |e: &Value| r2(f(&e["pl"]) / f(&e["g"]).max(1.0));
            let top1 = |e: &Value| r1(f(&e["f"]) / f(&e["g"]).max(1.0) * 100.0);
            let min_a = (cg * 0.03).max(3.0);
            let mut augs: Vec<Value> = sorted(&c["aug"]).iter().filter(|(_, e)| f(&e["g"]) >= min_a).map(|(k, e)| {
                let a = &aug[k.as_str()];
                json!({ "id": k, "name": a["n"].as_str().map(String::from).unwrap_or_else(|| format!("Augment {k}")), "rarity": a["r"], "g": e["g"], "pick": pct(f(&e["g"])),
                        "pl": place(e), "top1": top1(e), "wr": wr(e) })
            }).collect();
            if arena { augs.sort_by(|a, b| f(&a["pl"]).partial_cmp(&f(&b["pl"])).unwrap()); } else { augs.sort_by(|a, b| f(&b["wr"]).partial_cmp(&f(&a["wr"])).unwrap()); }
            // regles Riot : aucun resultat (winrate, place, top 1) pour les augments ni pour les objets d'Arena
            let strip = |mut v: Value, keep_wr: bool| { if let Some(o) = v.as_object_mut() { o.remove("pl"); o.remove("top1"); if !keep_wr { o.remove("wr"); } } v };
            let pop: Vec<Value> = { let mut p = augs.clone(); p.sort_by(|a, b| f(&b["g"]).partial_cmp(&f(&a["g"])).unwrap()); p.into_iter().take(10).map(|x| strip(x, false)).collect() };
            let items: Vec<Value> = sorted(&c["items"]).iter().filter(|(_, e)| f(&e["g"]) >= min_a).take(10).map(|(k, e)| strip(item_js(k, e, json!({})), !arena)).collect();
            drop(augs);
            out["augments"] = json!({ "best": [], "popular": pop });
            out["items"] = json!({ "core": items, "boots": [] });
            out["stats"] = json!({ "pl": place(&c), "top1": top1(&c), "wr": wr(&c) });
        }
        Some(out)
    }
}
