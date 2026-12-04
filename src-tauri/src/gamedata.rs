// Donnees statiques du jeu : Data Dragon (runes, objets, sorts, champions) et augments Arena / Mayhem.
use crate::util::*;
use serde_json::{json, Map, Value};
use std::time::Duration;

const DD: &str = "https://ddragon.leagueoflegends.com";
const CD: &str = "https://raw.communitydragon.org/latest/";

fn client() -> reqwest::Client {
    reqwest::Client::builder().timeout(Duration::from_secs(20)).build().expect("client http")
}
async fn get_json(c: &reqwest::Client, url: &str) -> Result<Value, String> {
    let r = c.get(url).send().await.map_err(|e| e.to_string())?;
    if !r.status().is_success() {
        let short: Vec<&str> = url.rsplit('/').take(3).collect();
        return Err(format!(
            "{} -> HTTP {}",
            short.into_iter().rev().collect::<Vec<_>>().join("/"),
            r.status().as_u16()
        ));
    }
    r.json::<Value>().await.map_err(|e| e.to_string())
}

pub async fn ddragon() -> Value {
    let c = client();
    let Ok(versions) = get_json(&c, &format!("{DD}/api/versions.json")).await else {
        return Value::Null;
    };
    let v = versions[0].as_str().unwrap_or("").to_string();
    let base = format!("{DD}/cdn/{v}/data/en_US");
    let (u1, u2, u3, u4) = (
        format!("{base}/runesReforged.json"),
        format!("{base}/item.json"),
        format!("{base}/summoner.json"),
        format!("{base}/champion.json"),
    );
    let (runes, items, summ, champs) = tokio::join!(get_json(&c, &u1), get_json(&c, &u2), get_json(&c, &u3), get_json(&c, &u4));
    let Ok(runes) = runes else { return Value::Null };
    let mut item_gold = Map::new();
    let mut complete: Vec<i64> = vec![];
    let mut item_names = Map::new();
    let mut boots: Vec<i64> = vec![];
    match &items {
        Ok(it) => {
            if let Some(data) = it["data"].as_object() {
                for (id, x) in data {
                    item_gold.insert(id.clone(), x["gold"]["total"].clone());
                    let sr = vb(&x["maps"], "11");
                    let purch = vb(&x["gold"], "purchasable");
                    let tags_bad = arr(&x["tags"])
                        .iter()
                        .any(|t| matches!(t.as_str(), Some(s) if s.contains("Consumable") || s.contains("Trinket") || s.contains("Jungle")));
                    if sr && x.get("into").is_none() && purch && vf(&x["gold"], "total") >= 2000.0 && !tags_bad {
                        complete.push(id.parse().unwrap_or(0));
                    }
                    if sr && purch {
                        item_names.insert(vs(x, "name").to_lowercase(), json!(id.parse::<i64>().unwrap_or(0)));
                    }
                    if sr && purch && arr(&x["tags"]).iter().any(|t| t.as_str() == Some("Boots")) && vf(&x["gold"], "total") > 500.0 {
                        boots.push(id.parse().unwrap_or(0));
                    }
                }
            }
        }
        Err(e) => log(&format!("item.json indisponible : {e}")),
    }
    let mut spell_cd = Map::new();
    let mut spell_keys = Map::new();
    match &summ {
        Ok(sm) => {
            if let Some(data) = sm["data"].as_object() {
                for (id, x) in data {
                    spell_cd.insert(id.clone(), x["cooldown"].get(0).cloned().unwrap_or(Value::Null));
                    spell_keys.insert(vs(x, "key").to_string(), json!(id));
                }
            }
        }
        Err(e) => log(&format!("summoner.json indisponible : {e}")),
    }
    let mut champ_info = Map::new();
    match &champs {
        Ok(ch) => {
            if let Some(data) = ch["data"].as_object() {
                for x in data.values() {
                    let id = vs(x, "id");
                    champ_info.insert(
                        id.to_lowercase(),
                        json!({ "tags": x["tags"], "a": x["info"]["attack"], "m": x["info"]["magic"], "k": vs(x, "key").parse::<i64>().unwrap_or(0), "n": id }),
                    );
                }
            }
        }
        Err(e) => log(&format!("champion.json indisponible : {e}")),
    }
    json!({ "version": v, "runes": runes, "itemGold": item_gold, "spellCd": spell_cd, "completeItems": complete, "champInfo": champ_info, "itemNames": item_names, "boots": boots, "spellKeys": spell_keys })
}

// ---- Augments (noms FR, rarete, icones), gardes 3 jours dans augments2.json ----
const CD_GD: &str = "https://raw.communitydragon.org/latest/plugins/rcp-be-lol-game-data/global/default/";

fn icon_url(p: &str) -> String {
    let low = p.to_lowercase();
    if let Some(rest) = low.strip_prefix("/lol-game-data/assets/") {
        return format!("{CD_GD}{rest}");
    }
    if low.starts_with("assets/") {
        return format!("{CD}game/{low}");
    }
    String::new()
}

fn rarity(v: &Value) -> i64 {
    if let Some(n) = v.as_i64() {
        return n;
    }
    match v.as_str().unwrap_or("").to_lowercase().as_str() {
        "kgold" => 1,
        "kprismatic" => 2,
        _ => 0,
    }
}

// fichier cherry-augments.json du client : { id, nameTRA, rarity, augmentSmallIconPath, ... }
fn parse_cherry(data: &Value, out: &mut Map<String, Value>) -> usize {
    let list: Vec<&Value> = match data {
        Value::Array(a) => a.iter().collect(),
        Value::Object(o) => o.values().collect(),
        _ => vec![],
    };
    let mut n = 0;
    for e in list {
        if e["id"].is_null() {
            continue;
        }
        let name = or(vs(e, "nameTRA"), vs(e, "name"));
        // cle de traduction, pas un vrai nom
        let is_key = !name.contains(' ') && name.contains('_') && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_');
        if name.is_empty() || is_key {
            continue;
        }
        let ic = [vs(e, "augmentSmallIconPath"), vs(e, "iconSmall"), vs(e, "augmentIconPath")]
            .into_iter()
            .find(|s| !s.is_empty())
            .unwrap_or("");
        out.insert(id_str(&e["id"]), json!({ "n": name, "r": rarity(&e["rarity"]), "i": icon_url(ic) }));
        n += 1;
    }
    n
}
fn id_str(v: &Value) -> String {
    match v {
        Value::String(s) => s.clone(),
        other => other.to_string(),
    }
}

async fn fetch_augments() -> Value {
    let file = path("augments2.json");
    if let Ok(md) = std::fs::metadata(&file) {
        if md
            .modified()
            .ok()
            .and_then(|t| t.elapsed().ok())
            .map(|e| e < Duration::from_secs(3 * 86400))
            .unwrap_or(false)
        {
            return read_json(&file);
        }
    }
    let c = client();
    let mut out = Map::new();
    // 1) Arena detaille (noms FR, icones) 2) fichier du client avec tous les augments, Arena + Mayhem (passe en dernier)
    match get_json(&c, &format!("{CD}cdragon/arena/fr_fr.json")).await {
        Ok(j) => {
            for a in arr(&j["augments"]) {
                let ic = vs(a, "iconSmall");
                out.insert(
                    id_str(&a["id"]),
                    json!({ "n": a["name"], "r": a["rarity"], "i": if ic.is_empty() { String::new() } else { format!("{CD}game/{}", ic.to_lowercase()) } }),
                );
            }
            log(&format!("Augments : {} (arena fr_fr).", out.len()));
        }
        Err(e) => log(&format!("Augments arena : {e}")),
    }
    for url in [
        format!("{CD}plugins/rcp-be-lol-game-data/global/fr_fr/v1/cherry-augments.json"),
        format!("{CD_GD}v1/cherry-augments.json"),
    ] {
        match get_json(&c, &url).await {
            Ok(j) => {
                let n = parse_cherry(&j, &mut out);
                log(&format!("Augments : {n} noms lus ({}).", if url.contains("fr_fr") { "fr" } else { "en" }));
                if n > 0 {
                    break;
                }
            }
            Err(e) => log(&format!("Augments client : {e}")),
        }
    }
    if !out.is_empty() {
        let v = Value::Object(out);
        let _ = std::fs::write(&file, v.to_string());
        return v;
    }
    read_json(&file)
}

/// liste de base fournie avec l'app, completee en ligne
pub async fn augments() -> Value {
    let mut base = match read_json(&path("augments-base.json")) {
        Value::Object(m) => m,
        _ => Map::new(),
    };
    if let Value::Object(m) = fetch_augments().await {
        for (k, v) in m {
            base.insert(k, v);
        }
    }
    Value::Object(base)
}
