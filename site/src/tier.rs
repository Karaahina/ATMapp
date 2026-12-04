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
        json!({ "patch": db["patch"], "matches": matches, "champions": champs.len(),
            "keystones": rows("keys", 50, &none), "spells": rows("spells", 50, &none), "items": rows("items", 100, &finished), "skills": rows("skills", 50, &none), "styles": rows("sec", 50, &none),
            "picked": ch.iter().take(10).cloned().collect::<Vec<_>>(), "best": best.iter().take(10).cloned().collect::<Vec<_>>(), "worst": worst,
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
    pub fn tierlist(&self, mode: &str, dd: &Dd) -> Arc<Value> {
        let (db, _) = self.load();
        if let Some(v) = self.st.lock().unwrap().lists.get(mode) {
            return v.clone();
        }
        let v = Arc::new(match mode {
            "arena" | "mayhem" | "aram" => self.list_mode(&db, mode, dd),
            _ => self.list_ranked(&db, dd),
        });
        self.st.lock().unwrap().lists.insert(mode.to_string(), v.clone());
        v
    }

    fn list_ranked(&self, db: &Value, dd: &Dd) -> Value {
        let total = f(&db["matches"]).max(1.0);
        let min_g = (total * 0.002).max(30.0);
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
        let mut out: Vec<Value> = rows
            .iter()
            .map(|r| {
                let c = dd.champ_by_id(&r.0);
                let (t, s) = tiers[&(r.0.clone(), r.1.clone())];
                let key = format!("{}|{}", r.0, r.1);
                json!({ "champ": c.id, "key": r.0, "name": c.name, "role": r.1, "tier": t, "score": r2(s), "wr": r2(r.4), "pr": r2(r.5), "g": r.2,
                        "dwr": prev.get(&key).map(|p| r2(r.4 - p)) })
            })
            .collect();
        out.sort_by(|a, b| f(&b["score"]).partial_cmp(&f(&a["score"])).unwrap());
        json!({ "mode": "ranked", "patch": db["patch"], "matches": db["matches"], "rank": "Diamant II+", "region": "EUW", "updated": self.updated(), "champs": out })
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

    // ---------------------------------------------------------------- page build d'un champion
    pub fn champion(&self, key: &str, mode: &str, role: Option<&str>, dd: &Dd) -> Option<Value> {
        let (db, aug) = self.load();
        let list = self.tierlist(mode, dd);
        let entries: Vec<&Value> = list["champs"].as_array()?.iter().filter(|c| c["key"].as_str().map(|k| k.eq_ignore_ascii_case(key)).unwrap_or(false)).collect();
        let ranked = mode != "arena" && mode != "mayhem" && mode != "aram";
        let c = if ranked { db["champs"].as_object()?.iter().find(|(k, _)| k.eq_ignore_ascii_case(key))?.1.clone() } else { db["modes"][mode]["champs"].as_object()?.iter().find(|(k, _)| k.eq_ignore_ascii_case(key))?.1.clone() };
        let real_key = if ranked { db["champs"].as_object()?.keys().find(|k| k.eq_ignore_ascii_case(key))?.clone() } else { db["modes"][mode]["champs"].as_object()?.keys().find(|k| k.eq_ignore_ascii_case(key))?.clone() };
        let cg = f(&c["g"]).max(1.0);
        let info = dd.champ_by_id(&real_key);
        let entry = role.and_then(|r| entries.iter().find(|e| e["role"] == r)).or(entries.first()).map(|e| (*e).clone());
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
        let mut out = json!({
            "mode": mode, "key": real_key, "champ": info.id, "name": info.name, "tags": info.tags, "patch": if ranked { db["patch"].clone() } else { db["modes"][mode]["patch"].clone() },
            "g": cg, "entry": entry, "roles": entries.iter().map(|e| json!({ "role": e["role"], "tier": e["tier"], "pr": e["pr"], "wr": e["wr"] })).collect::<Vec<_>>(),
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
            out["runes"] = json!({ "keystones": keys, "secondary": sec });
            out["spells"] = json!(spells);
            out["skills"] = json!(skills);
            out["items"] = json!({ "core": core, "boots": boots });
            out["matchups"] = json!({ "strong": strong, "weak": weak, "min": min_vs });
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
            let pop: Vec<Value> = { let mut p = augs.clone(); p.sort_by(|a, b| f(&b["g"]).partial_cmp(&f(&a["g"])).unwrap()); p.into_iter().take(8).collect() };
            let items: Vec<Value> = sorted(&c["items"]).iter().filter(|(_, e)| f(&e["g"]) >= min_a).take(10).map(|(k, e)| item_js(k, e, json!({ "pl": place(e), "top1": top1(e) }))).collect();
            out["augments"] = json!({ "best": augs.into_iter().take(10).collect::<Vec<_>>(), "popular": pop });
            out["items"] = json!({ "core": items, "boots": [] });
            out["stats"] = json!({ "pl": place(&c), "top1": top1(&c), "wr": wr(&c) });
        }
        Some(out)
    }
}
