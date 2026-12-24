//! Changements d'un patch a l'autre, lus dans Data Dragon (public, sans cle Riot) : la derniere version d'un patch
//! comparee a la derniere version du patch precedent. Chaque comparaison est calculee une seule fois et gardee dans
//! cache/patchdiff/<patch>.json (patch au format de l'API : "16.24" pour le patch officiel 26.24).
//! Data Dragon ne donne ni les degats des sorts ni les chiffres des runes : quand les valeurs internes d'un sort, son
//! nom, son rang maximum ou sa ressource changent, la ligne devient « changement du kit » (renvoi a la note officielle).
//! Une seule base, trois usages : pages /patch, alerte des OTP (web/patch-alert.js), historique d'un champion.
use crate::ddragon::Dd;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::HashMap;
use std::path::{Path, PathBuf};

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Change {
    /// patch au format de l'API ("16.24")
    pub patch: String,
    /// champion | item | rune
    pub kind: String,
    /// identifiant Data Dragon : "Jinx", "6662", "8005"
    pub id: String,
    pub name: String,
    pub name_fr: String,
    /// P, Q, W, E, R ; vide pour les statistiques de base, un objet ou une rune
    pub spell: String,
    pub spell_name: String,
    pub spell_name_fr: String,
    /// stat de base (hp, armorperlevel...), cooldown, cost, range, gold, stat (objet, voir label), kit, new, removed
    pub prop: String,
    /// statistique d'un objet telle que l'ecrit Data Dragon ("Ability Haste" / "Accélération de compétence")
    #[serde(default)]
    pub label: String,
    #[serde(default)]
    pub label_fr: String,
    pub before: String,
    pub after: String,
    /// buff | nerf | adjust
    pub ty: String,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct PatchDiff {
    /// "16.24" (API) et le patch compare, "16.23"
    pub patch: String,
    pub prev: String,
    /// versions Data Dragon comparees : "16.23.1" -> "16.24.1"
    pub from: String,
    pub to: String,
    /// date du calcul (unix)
    pub at: i64,
    pub changes: Vec<Change>,
}

/// Patchs gardes : au moins les 10 derniers (historique d'un champion sur 10 patchs)
pub const KEEP: usize = 10;

// ---------------------------------------------------------------- sens d'un changement

/// true si une valeur plus haute aide le champion (ou l'acheteur de l'objet) : faux pour un delai, un cout, un prix
pub fn higher_is_buff(prop: &str) -> bool {
    !matches!(prop, "cooldown" | "cost" | "gold")
}
/// buff, nerf ou adjust : toutes les valeurs dans le meme sens, sinon ajustement (rangs qui montent et d'autres
/// qui baissent, nombre de rangs different)
pub fn direction(before: &[f64], after: &[f64], higher_buff: bool) -> &'static str {
    if before.len() != after.len() || before.is_empty() {
        return "adjust";
    }
    let up = before.iter().zip(after).any(|(b, a)| a > b);
    let down = before.iter().zip(after).any(|(b, a)| a < b);
    match (up, down) {
        (true, false) => if higher_buff { "buff" } else { "nerf" },
        (false, true) => if higher_buff { "nerf" } else { "buff" },
        _ => "adjust",
    }
}
/// plusieurs valeurs d'un meme sort (ou des stats de base, ou d'un objet) en sens contraires : tout passe en ajustement
fn settle(ch: &mut [Change]) {
    let mut seen: HashMap<(String, String, String), (bool, bool)> = HashMap::new();
    for c in ch.iter() {
        let e = seen.entry((c.kind.clone(), c.id.clone(), c.spell.clone())).or_default();
        e.0 |= c.ty == "buff";
        e.1 |= c.ty == "nerf";
    }
    for c in ch.iter_mut() {
        if seen[&(c.kind.clone(), c.id.clone(), c.spell.clone())] == (true, true) {
            c.ty = "adjust".into();
        }
    }
}
/// sens global d'un champion ou d'un objet (pour les comptes et l'en-tete de son groupe de lignes)
pub fn verdict<'a>(rows: impl Iterator<Item = &'a Change>) -> &'static str {
    let (mut b, mut n, mut any) = (false, false, false);
    for c in rows {
        any = true;
        match c.ty.as_str() {
            "buff" => b = true,
            "nerf" => n = true,
            _ => return "adjust",
        }
    }
    match (any, b, n) {
        (true, true, false) => "buff",
        (true, false, true) => "nerf",
        _ => "adjust",
    }
}

// ---------------------------------------------------------------- comparaison

fn nums(v: &Value) -> Vec<f64> {
    match v {
        Value::Array(a) => a.iter().filter_map(|x| x.as_f64()).collect(),
        Value::Number(n) => n.as_f64().into_iter().collect(),
        _ => vec![],
    }
}
fn num(x: f64) -> String {
    format!("{}", (x * 1000.0).round() / 1000.0)
}
/// [130, 110, 90] -> « 130 / 110 / 90 » ; une seule valeur si tous les rangs sont egaux
fn show(v: &[f64]) -> String {
    if v.windows(2).all(|w| w[0] == w[1]) {
        v.first().map(|x| num(*x)).unwrap_or_default()
    } else {
        v.iter().map(|x| num(*x)).collect::<Vec<_>>().join(" / ")
    }
}
fn txt(v: &Value) -> String {
    v.as_str().unwrap_or("").to_string()
}

const STATS: [&str; 18] = [
    "hp", "hpperlevel", "mp", "mpperlevel", "movespeed", "armor", "armorperlevel", "spellblock", "spellblockperlevel", "attackrange",
    "hpregen", "hpregenperlevel", "mpregen", "mpregenperlevel", "attackdamage", "attackdamageperlevel", "attackspeed", "attackspeedperlevel",
];
const KEYS: [&str; 4] = ["Q", "W", "E", "R"];

/// champions : stats de base et par niveau ; sorts : delai, cout, portee ; le reste du sort = changement du kit.
/// `old`, `new` : championFull en_US ; `fr` : championFull fr_FR de la nouvelle version (noms).
pub fn diff_champs(patch: &str, old: &Value, new: &Value, fr: &Value) -> Vec<Change> {
    let mut out = vec![];
    let (Some(o), Some(n)) = (old["data"].as_object(), new["data"].as_object()) else { return out };
    // variantes de mode de jeu ("Jade_Ahri") : pas des champions de la Faille
    let mut ids: Vec<&String> = n.keys().chain(o.keys().filter(|k| !n.contains_key(*k))).filter(|k| k.chars().all(|c| c.is_ascii_alphanumeric())).collect();
    ids.sort();
    for id in ids {
        let (Some(c), p) = (n.get(id).or_else(|| o.get(id)), o.get(id)) else { continue };
        let f = &fr["data"][id];
        let base = Change {
            patch: patch.into(),
            kind: "champion".into(),
            id: id.clone(),
            name: txt(&c["name"]),
            name_fr: f["name"].as_str().map(String::from).unwrap_or_else(|| txt(&c["name"])),
            spell: String::new(),
            spell_name: String::new(),
            spell_name_fr: String::new(),
            prop: String::new(),
            label: String::new(),
            label_fr: String::new(),
            before: String::new(),
            after: String::new(),
            ty: "adjust".into(),
        };
        let Some(p) = p else {
            out.push(Change { prop: "new".into(), ..base });
            continue;
        };
        if !n.contains_key(id) {
            out.push(Change { prop: "removed".into(), ..base });
            continue;
        }
        for st in STATS {
            if let (Some(b), Some(a)) = (p["stats"][st].as_f64(), c["stats"][st].as_f64()) {
                if a != b {
                    out.push(Change { prop: st.into(), before: num(b), after: num(a), ty: direction(&[b], &[a], true).into(), ..base.clone() });
                }
            }
        }
        if c["passive"]["name"] != p["passive"]["name"] {
            out.push(Change { spell: "P".into(), spell_name: txt(&c["passive"]["name"]), spell_name_fr: txt(&f["passive"]["name"]), prop: "kit".into(), ..base.clone() });
        }
        let (sn, sp) = (c["spells"].as_array().cloned().unwrap_or_default(), p["spells"].as_array().cloned().unwrap_or_default());
        if sn.len() != sp.len() {
            out.push(Change { prop: "kit".into(), ..base.clone() });
        }
        for (i, (a, b)) in sn.iter().zip(&sp).enumerate() {
            let sb = Change { spell: KEYS.get(i).unwrap_or(&"").to_string(), spell_name: txt(&a["name"]), spell_name_fr: txt(&f["spells"][i]["name"]), ..base.clone() };
            // nom, rang maximum, ressource ou valeurs internes (degats, ratios) : Data Dragon n'est pas fiable, renvoi a la note
            let mut kit = a["name"] != b["name"] || a["maxrank"] != b["maxrank"] || a["costType"] != b["costType"] || a["effect"] != b["effect"];
            for prop in ["cooldown", "cost", "range"] {
                let (vb, va) = (nums(&b[prop]), nums(&a[prop]));
                if vb == va {
                    continue;
                }
                if vb.len() != va.len() {
                    kit = true;
                    continue;
                }
                out.push(Change { prop: prop.into(), before: show(&vb), after: show(&va), ty: direction(&vb, &va, higher_is_buff(prop)).into(), ..sb.clone() });
            }
            if kit {
                out.push(Change { prop: "kit".into(), ..sb });
            }
        }
    }
    out
}

fn strip_tags(s: &str) -> String {
    let mut o = String::new();
    let mut tag = false;
    for ch in s.chars() {
        match ch {
            '<' => tag = true,
            '>' => tag = false,
            c if !tag => o.push(c),
            _ => {}
        }
    }
    o
}
/// statistiques d'un objet (bloc <stats> de sa description) : (nom, valeur affichee, valeur), dans l'ordre
fn item_stats(desc: &str) -> Vec<(String, String, f64)> {
    let Some(a) = desc.find("<stats>") else { return vec![] };
    let rest = &desc[a + 7..];
    let inner = &rest[..rest.find("</stats>").unwrap_or(rest.len())];
    inner
        .split("<br>")
        .filter_map(|l| {
            // anglais « 25% Critical Strike Chance », francais « +25% de chances de coup critique » (espace insecable)
            let t = strip_tags(l);
            let (v, name) = t.trim().split_once(char::is_whitespace)?;
            let v = v.trim_start_matches('+');
            let x: f64 = v.trim_end_matches('%').parse().ok()?;
            let name = name.trim();
            let name = name.strip_prefix("de ").or_else(|| name.strip_prefix("d'")).unwrap_or(name);
            let mut c = name.chars();
            let name: String = c.next().map(|f| f.to_uppercase().chain(c).collect()).unwrap_or_default();
            Some((name, v.to_string(), x))
        })
        .collect()
}
/// objet de la Faille, en vente
fn item_ok(x: &Value) -> bool {
    x["maps"]["11"] == true && x["gold"]["purchasable"] == true && x["inStore"] != false
}
/// objets : prix total, statistiques du bloc <stats>, objets ajoutes ou retires de la boutique
pub fn diff_items(patch: &str, old: &Value, new: &Value, fr: &Value) -> Vec<Change> {
    let mut out = vec![];
    let get = |j: &Value, k: &str| j["data"].get(k).filter(|x| item_ok(x)).cloned();
    let mut ids: Vec<String> = new["data"].as_object().into_iter().flatten().chain(old["data"].as_object().into_iter().flatten()).map(|(k, _)| k.clone()).collect();
    ids.sort_by_key(|k| k.parse::<i64>().unwrap_or(0));
    ids.dedup();
    for id in ids {
        let (a, b) = (get(new, &id), get(old, &id));
        let (c, f) = match (&a, &b) {
            (Some(a), _) => (a, &fr["data"][&id]),
            (None, Some(b)) => (b, &Value::Null),
            _ => continue,
        };
        let base = Change {
            patch: patch.into(),
            kind: "item".into(),
            id: id.clone(),
            name: txt(&c["name"]),
            name_fr: f["name"].as_str().map(String::from).unwrap_or_else(|| txt(&c["name"])),
            spell: String::new(),
            spell_name: String::new(),
            spell_name_fr: String::new(),
            prop: String::new(),
            label: String::new(),
            label_fr: String::new(),
            before: String::new(),
            after: String::new(),
            ty: "adjust".into(),
        };
        let (a, b) = match (a, b) {
            (Some(a), Some(b)) => (a, b),
            (Some(_), None) => {
                out.push(Change { prop: "new".into(), ..base });
                continue;
            }
            _ => {
                out.push(Change { prop: "removed".into(), ..base });
                continue;
            }
        };
        if let (Some(gb), Some(ga)) = (b["gold"]["total"].as_f64(), a["gold"]["total"].as_f64()) {
            if ga != gb {
                out.push(Change { prop: "gold".into(), before: num(gb), after: num(ga), ty: direction(&[gb], &[ga], false).into(), ..base.clone() });
            }
        }
        let (sa, sb, sf) = (item_stats(s(&a["description"])), item_stats(s(&b["description"])), item_stats(s(&f["description"])));
        // meme statistique : meme nom et meme unite (« 20 Magic Penetration » et « 8% Magic Penetration » sont deux stats)
        let same = |x: &(String, String, f64), y: &(String, String, f64)| x.0 == y.0 && x.1.ends_with('%') == y.1.ends_with('%');
        for (i, st) in sa.iter().enumerate() {
            let old = sb.iter().find(|x| same(x, st));
            if old.map(|o| o.2 == st.2).unwrap_or(false) {
                continue;
            }
            let (before, ty) = match old {
                Some(o) => (o.1.clone(), direction(&[o.2], &[st.2], true)),
                None => (String::new(), "buff"),
            };
            // nom francais : la ligne de meme rang dans la description fr_FR
            let fr_name = sf.get(i).map(|x| x.0.clone()).unwrap_or_else(|| st.0.clone());
            out.push(Change { prop: "stat".into(), label: st.0.clone(), label_fr: fr_name, before, after: st.1.clone(), ty: ty.into(), ..base.clone() });
        }
        for (name, vb, _) in sb.iter().filter(|x| !sa.iter().any(|y| same(x, y))) {
            out.push(Change { prop: "stat".into(), label: name.clone(), label_fr: name.clone(), before: vb.clone(), ty: "nerf".into(), ..base.clone() });
        }
    }
    out
}
fn s(v: &Value) -> &str {
    v.as_str().unwrap_or("")
}

/// runes : Data Dragon n'a pas leurs chiffres, seulement les runes ajoutees ou retirees
pub fn diff_runes(patch: &str, old: &Value, new: &Value, fr: &Value) -> Vec<Change> {
    let ids = |j: &Value| -> Vec<(i64, String)> {
        let mut v = vec![];
        for t in j.as_array().into_iter().flatten() {
            for sl in t["slots"].as_array().into_iter().flatten() {
                for r in sl["runes"].as_array().into_iter().flatten() {
                    if let Some(id) = r["id"].as_i64() {
                        v.push((id, txt(&r["name"])));
                    }
                }
            }
        }
        v
    };
    let (o, n, f) = (ids(old), ids(new), ids(fr));
    if o.is_empty() || n.is_empty() {
        return vec![];
    }
    let mk = |id: i64, name: &str, prop: &str| Change {
        patch: patch.into(),
        kind: "rune".into(),
        id: id.to_string(),
        name: name.into(),
        name_fr: f.iter().find(|x| x.0 == id).map(|x| x.1.clone()).unwrap_or_else(|| name.into()),
        spell: String::new(),
        spell_name: String::new(),
        spell_name_fr: String::new(),
        prop: prop.into(),
        label: String::new(),
        label_fr: String::new(),
        before: String::new(),
        after: String::new(),
        ty: "adjust".into(),
    };
    let mut out: Vec<Change> = n.iter().filter(|x| !o.iter().any(|y| y.0 == x.0)).map(|x| mk(x.0, &x.1, "new")).collect();
    out.extend(o.iter().filter(|x| !n.iter().any(|y| y.0 == x.0)).map(|x| mk(x.0, &x.1, "removed")));
    out
}

// ---------------------------------------------------------------- calcul et cache

pub fn dir(cache: &Path) -> PathBuf {
    cache.join("patchdiff")
}
/// "16.24.1" -> "16.24" (les autres entrees de versions.json, comme lolpatch_3.7, sont ignorees)
fn patch_of(ver: &str) -> Option<String> {
    let mut it = ver.split('.');
    let (a, b) = (it.next()?, it.next()?);
    (a.parse::<u32>().is_ok() && b.parse::<u32>().is_ok()).then(|| format!("{a}.{b}"))
}
fn unix_now() -> i64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs() as i64).unwrap_or(0)
}

/// Calcule les comparaisons manquantes des `n` derniers patchs. Une paire deja calculee n'est jamais relue chez
/// Data Dragon (sauf si Riot publie une nouvelle version du meme patch, par exemple 16.24.2).
pub async fn backfill(dd: &Dd, n: usize) {
    let vs = dd.versions().await;
    // derniere version de chaque patch : versions.json va du plus recent au plus ancien
    let mut last: Vec<(String, String)> = vec![];
    for v in &vs {
        if let Some(p) = patch_of(v) {
            if !last.iter().any(|x| x.0 == p) {
                last.push((p, v.clone()));
            }
        }
    }
    let d = dir(dd.cache_dir());
    let _ = std::fs::create_dir_all(&d);
    // fichiers de la version precedente gardes d'une paire a l'autre (le « avant » d'un patch est l'« apres » du suivant)
    let mut memo: HashMap<String, Value> = HashMap::new();
    for w in last.windows(2).take(n) {
        let ((p, to), (prev, from)) = (&w[0], &w[1]);
        let file = d.join(format!("{p}.json"));
        if load_file(&file).map(|x| &x.to == to && &x.from == from).unwrap_or(false) {
            continue;
        }
        let get = |ver: String, lang: &'static str, f: &'static str| {
            let key = format!("{ver}|{lang}|{f}");
            let hit = memo.get(&key).cloned();
            async move {
                match hit {
                    Some(v) => Some((key, v)),
                    None => dd.data_file(&ver, lang, f).await.map(|v| (key, v)),
                }
            }
        };
        let mut files = vec![];
        for (ver, lang, f) in [
            (from, "en_US", "championFull.json"),
            (to, "en_US", "championFull.json"),
            (to, "fr_FR", "championFull.json"),
            (from, "en_US", "item.json"),
            (to, "en_US", "item.json"),
            (to, "fr_FR", "item.json"),
            (from, "en_US", "runesReforged.json"),
            (to, "en_US", "runesReforged.json"),
            (to, "fr_FR", "runesReforged.json"),
        ] {
            match get(ver.clone(), lang, f).await {
                Some(x) => files.push(x),
                None => break,
            }
        }
        if files.len() < 9 {
            eprintln!("Patchs : comparaison {prev} -> {p} impossible (Data Dragon injoignable)");
            return;
        }
        let v: Vec<&Value> = files.iter().map(|x| &x.1).collect();
        let mut changes = diff_champs(p, v[0], v[1], v[2]);
        changes.extend(diff_items(p, v[3], v[4], v[5]));
        changes.extend(diff_runes(p, v[6], v[7], v[8]));
        settle(&mut changes);
        let out = PatchDiff { patch: p.clone(), prev: prev.clone(), from: from.clone(), to: to.clone(), at: unix_now(), changes };
        let _ = std::fs::write(&file, serde_json::to_string(&out).unwrap_or_default());
        eprintln!("Patchs : {prev} -> {p}, {} changements", out.changes.len());
        // seuls les fichiers en_US de `from` resservent (ce sont ceux d'« apres » de la paire suivante)
        memo = files.into_iter().filter(|(k, _)| k.starts_with(&format!("{from}|en_US"))).collect();
    }
}

fn load_file(f: &Path) -> Option<PatchDiff> {
    serde_json::from_str(&std::fs::read_to_string(f).ok()?).ok()
}
/// comparaison d'un patch ("16.24"), si elle est calculee
pub fn load(cache: &Path, patch: &str) -> Option<PatchDiff> {
    if patch_of(patch).as_deref() != Some(patch) {
        return None;
    }
    load_file(&dir(cache).join(format!("{patch}.json")))
}
/// toutes les comparaisons gardees, du patch le plus recent au plus ancien
pub fn all(cache: &Path) -> Vec<PatchDiff> {
    let mut v: Vec<PatchDiff> = std::fs::read_dir(dir(cache)).into_iter().flatten().flatten().filter_map(|e| load_file(&e.path())).collect();
    v.sort_by_key(|d| std::cmp::Reverse(crate::tier::patch_num(&d.patch)));
    v
}
/// tous les changements d'un champion (id Data Dragon, "Jinx") sur les patchs gardes, du plus recent au plus ancien
/// (historique sur 10 patchs de la fiche champion, a brancher)
#[allow(dead_code)]
pub fn champion_history(cache: &Path, champ: &str) -> Vec<Change> {
    all(cache).into_iter().flat_map(|d| d.changes).filter(|c| c.kind == "champion" && c.id.eq_ignore_ascii_case(champ)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    #[test]
    fn sens_des_changements() {
        // delai de recuperation qui baisse : buff ; qui monte : nerf
        assert_eq!(direction(&[10.0, 9.0], &[9.0, 8.0], higher_is_buff("cooldown")), "buff");
        assert_eq!(direction(&[130.0, 110.0, 90.0], &[130.0, 120.0, 110.0], higher_is_buff("cooldown")), "nerf");
        // cout qui baisse : buff
        assert_eq!(direction(&[60.0], &[50.0], higher_is_buff("cost")), "buff");
        // armure qui baisse : nerf ; PV qui montent : buff
        assert_eq!(direction(&[43.0], &[38.0], higher_is_buff("armor")), "nerf");
        assert_eq!(direction(&[610.0], &[630.0], higher_is_buff("hp")), "buff");
        // objet plus cher : nerf
        assert_eq!(direction(&[3000.0], &[3100.0], higher_is_buff("gold")), "nerf");
        // rangs dans les deux sens, ou nombre de rangs different : ajustement
        assert_eq!(direction(&[10.0, 8.0], &[9.0, 9.0], false), "adjust");
        assert_eq!(direction(&[10.0], &[9.0, 8.0], false), "adjust");
    }
    #[test]
    fn comparaison_champions() {
        let sp = |name: &str, cd: Value, eff: Value| json!({ "name": name, "maxrank": 5, "costType": " Mana", "cooldown": cd, "cost": [50, 50], "range": [600], "effect": eff });
        let ch = |armor: f64, mp: f64, mpl: f64, q: Value, w: Value| json!({ "name": "Ziggs", "stats": { "armor": armor, "mp": mp, "mpperlevel": mpl }, "passive": { "name": "P" }, "spells": [q, w] });
        let old = json!({ "data": { "Ziggs": ch(43.0, 480.0, 23.5, sp("Bomb", json!([6, 5]), json!([1])), sp("Charge", json!([20]), json!([1]))) } });
        let new = json!({ "data": { "Ziggs": ch(38.0, 420.0, 40.0, sp("Bomb", json!([5, 4]), json!([1])), sp("Charge 2", json!([20]), json!([2]))), "Ahri": ch(1.0, 1.0, 1.0, json!({}), json!({})), "Jade_Ahri": {} } });
        let fr = json!({ "data": { "Ziggs": { "name": "Ziggs", "spells": [{ "name": "Bombe" }, { "name": "Charge" }] } } });
        let mut c = diff_champs("16.24", &old, &new, &fr);
        settle(&mut c);
        let find = |sp: &str, p: &str| c.iter().find(|x| x.spell == sp && x.prop == p).map(|x| x.ty.as_str());
        assert_eq!(c.iter().find(|x| x.id == "Ahri").map(|x| x.prop.as_str()), Some("new"));
        assert!(!c.iter().any(|x| x.id.starts_with("Jade")));
        // armure en baisse (nerf), mana de base en baisse et mana par niveau en hausse : stats de base en sens contraires
        assert_eq!(find("", "armor"), Some("adjust"));
        assert_eq!(find("", "mpperlevel"), Some("adjust"));
        assert_eq!(find("Q", "cooldown"), Some("buff"));
        assert_eq!(c.iter().find(|x| x.spell == "Q" && x.prop == "cooldown").map(|x| x.before.as_str()), Some("6 / 5"));
        // nom du sort change : changement du kit
        assert_eq!(find("W", "kit"), Some("adjust"));
        assert_eq!(c.iter().find(|x| x.spell == "Q").map(|x| x.spell_name_fr.as_str()), Some("Bombe"));
    }
    #[test]
    fn comparaison_objets() {
        let it = |gold: f64, ah: u32| json!({ "name": "Iceborn", "maps": { "11": true }, "gold": { "total": gold, "purchasable": true },
            "description": format!("<mainText><stats><attention>300</attention> Health<br><attention>{ah}</attention> Ability Haste<br><attention>25%</attention> Crit</stats></mainText>") });
        let old = json!({ "data": { "6662": it(2500.0, 15), "1": it(1.0, 1) } });
        let new = json!({ "data": { "6662": it(2500.0, 20) } });
        let fr = json!({ "data": { "6662": { "name": "Gantelet", "description": "<stats><attention>300</attention> PV<br><attention>+20</attention>\u{a0}accélération de compétence<br>x</stats>" } } });
        let c = diff_items("16.24", &old, &new, &fr);
        assert_eq!(c.len(), 2, "{c:?}");
        assert_eq!((c[0].id.as_str(), c[0].prop.as_str()), ("1", "removed"));
        let s = &c[1];
        assert_eq!((s.label_fr.as_str(), s.before.as_str(), s.after.as_str(), s.ty.as_str(), s.name_fr.as_str()), ("Accélération de compétence", "15", "20", "buff", "Gantelet"));
        // prix en hausse et statistique en hausse sur le meme objet : ajustement
        let mut c = diff_items("16.24", &json!({ "data": { "6662": it(2500.0, 15) } }), &json!({ "data": { "6662": it(2600.0, 20) } }), &json!({}));
        settle(&mut c);
        assert!(c.iter().all(|x| x.ty == "adjust"), "{c:?}");
        // pourcentage ajoute a cote de la valeur fixe : une stat de plus, pas 20 -> 8
        let mp = |d: &str| json!({ "data": { "3175": { "name": "Boots", "maps": { "11": true }, "gold": { "total": 1100, "purchasable": true }, "description": d } } });
        let c = diff_items("16.24", &mp("<stats><attention>20</attention> Magic Penetration</stats>"), &mp("<stats><attention>20</attention> Magic Penetration<br><attention>8%</attention> Magic Penetration</stats>"), &json!({}));
        assert_eq!(c.len(), 1, "{c:?}");
        assert_eq!((c[0].before.as_str(), c[0].after.as_str(), c[0].ty.as_str()), ("", "8%", "buff"));
    }
    #[test]
    fn versions() {
        assert_eq!(patch_of("16.24.1").as_deref(), Some("16.24"));
        assert_eq!(patch_of("lolpatch_3.7"), None);
        let a = diff_champs("x", &json!({ "data": {} }), &json!({ "data": { "A": {} } }), &json!({})).remove(0);
        let ty = |t: &str| Change { ty: t.into(), ..a.clone() };
        assert_eq!(verdict([ty("buff"), ty("buff")].iter()), "buff");
        assert_eq!(verdict([ty("nerf"), ty("buff")].iter()), "adjust");
        assert_eq!(verdict([ty("nerf"), ty("adjust")].iter()), "adjust");
    }
}
