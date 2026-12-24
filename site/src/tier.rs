// Tierlist & builds calcules a partir des parties collectees par Collector (donnees/stats.json).
// Le fichier a un seau par patch et par groupe de rangs (Emeraude et plus / le reste) : la vue par defaut est
// le patch actuel en Emeraude et plus des qu'il a DEFAULT_MIN parties, sinon le patch precedent, sinon l'ancien
// agregat cumule (tous patchs depuis le debut de la collecte, tous rangs). Seule la vue par defaut est gardee en
// memoire ; une autre vue (patch precedent, tous rangs) est lue a la demande et gardee 5 minutes.
use crate::ddragon::Dd;
use serde::Deserialize;
use serde_json::value::RawValue;
use serde_json::{json, Map, Value};
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::{Instant, SystemTime, UNIX_EPOCH};

pub const ROLES: [&str; 5] = ["TOP", "JUNGLE", "MIDDLE", "BOTTOM", "UTILITY"];
const K: f64 = 150.0; // lissage du winrate : un champion peu joue est ramene vers 50 %
/// parties de voie minimales pour qu'un face-a-face apparaisse dans un tableau (build, counters)
pub const MU_ROW_MIN: f64 = 100.0;
/// chemins d'achat (chronologies) avec trois objets finis qu'il faut pour afficher un ordre d'achat
pub const PATHS_MIN: f64 = 100.0;

/// groupes de rangs des seaux de Collector
pub const E_PLUS: &str = "emerald_plus";
pub const OTHER: &str = "other";
/// Parties Emeraude et plus qu'un patch doit avoir pour devenir la vue par defaut. 55 % des parties collectees
/// sont Emeraude et plus (mesure du 12/12/2026) : 27 500 parties Emeraude+ = environ 50 000 parties tous rangs.
pub const DEFAULT_MIN: f64 = 27_500.0;
/// patch « fenetre » de key_for : le patch actuel et le precedent additionnes (pages matchup et counters, 16/12/2026 :
/// 1 000 parties de voie sur un seul patch ne laissaient que 3 paires)
pub const WINDOW: &str = "window";
/// parties minimum d'un rang (dans le patch) pour utiliser ses compteurs exacts par poste
pub const TR_MIN: f64 = 2_000.0;
/// une vue autre que celle par defaut est relue du disque au plus toutes les 5 minutes (2 gardees au plus)
const EXTRA_TTL: u64 = 300;

pub fn emerald_plus(tier: &str) -> bool {
    matches!(tier.split_whitespace().next(), Some("EMERALD" | "DIAMOND" | "MASTER" | "GRANDMASTER" | "CHALLENGER"))
}
pub fn patch_num(p: &str) -> i64 {
    let mut it = p.split('.').map(|x| x.parse::<i64>().unwrap_or(0));
    it.next().unwrap_or(0) * 100 + it.next().unwrap_or(0)
}
/// Numero officiel d'un patch, celui que voit le joueur : l'API renvoie "16.24" pour le patch 26.24 (majeur + 10
/// depuis la saison 2024). Seulement pour l'affichage : cles, donnees et adresses gardent la valeur de l'API.
pub fn patch_label(p: &str) -> String {
    let (major, rest) = p.split_once('.').unwrap_or((p, ""));
    match major.parse::<u32>() {
        Ok(m) if (14..20).contains(&m) => format!("{}.{rest}", m + 10),
        _ => p.to_string(),
    }
}
/// Vue par defaut parmi les seaux (patch, parties Emeraude+), du plus recent au plus ancien : le patch actuel s'il
/// a DEFAULT_MIN parties, sinon le precedent s'il les a. None : aucun des deux (ancien agregat s'il existe).
pub fn default_patch(list: &[(String, f64)]) -> Option<String> {
    list.iter().take(2).find(|x| x.1 >= DEFAULT_MIN).map(|x| x.0.clone())
}

pub struct Tier {
    stats: PathBuf,
    augs: PathBuf,
    hist: PathBuf,
    stamp: PathBuf,
    st: Mutex<St>,
    /// une seule lecture de stats.json a la fois (sinon les premieres requetes la lancent chacune en parallele)
    reading: Mutex<()>,
    /// false : stats.json n'est relu que par reload() (tache de fond du serveur), jamais pendant une requete
    pub inline_reload: std::sync::atomic::AtomicBool,
    /// item.json de Data Dragon (cache de Dd) : objet -> objets dont il vient (bottes de palier 3, voir boots_base)
    dd_items: PathBuf,
    from: Mutex<HashMap<i64, Vec<i64>>>,
    /// noms anglais des augments (augments2.json, ecrit par l'appli, n'a que les noms francais) : id -> nom
    aug_en_file: PathBuf,
    aug_en: Mutex<Value>,
}
/// Bottes d'un objet, ramenees a leur palier 2 (Jambieres de metal 3172 -> Jambieres du berzerker 3006). Un objet est
/// une paire de bottes s'il a l'etiquette Boots ou s'il vient d'une paire de bottes : les bottes de palier 3 n'ont
/// pas toujours l'etiquette (3172). None : pas des bottes, ou bottes de base (500 or et moins).
fn boots_base(id: i64, tagged_gold: &dyn Fn(i64) -> Option<(bool, i64)>, from: &dyn Fn(i64) -> Vec<i64>) -> Option<i64> {
    if let Some(b) = from(id).into_iter().find_map(|p| boots_base(p, tagged_gold, from)) {
        return Some(b);
    }
    matches!(tagged_gold(id), Some((true, g)) if g > 500).then_some(id)
}
struct St {
    mtime: Option<SystemTime>,
    /// vue par defaut
    db: Arc<View>,
    /// hors patchs : OTP, modes (ARAM, Arena, Mayhem)
    base: Arc<Base>,
    /// autres vues lues a la demande : cle -> (lue a, vue)
    extra: HashMap<String, (Instant, Arc<View>)>,
    aug: Arc<Value>,
    lists: HashMap<String, Arc<Value>>, // mode|rang|vue -> tierlist calculee
    /// date (unix) du dernier changement de vue par defaut : lastmod du sitemap, dateModified des pages
    stamp: i64,
}

// ---------------------------------------------------------------- vues
/// Une vue (un patch et un groupe de rangs, ou l'ancien agregat). En memoire : patch, matches, tiers, ranks, bans,
/// bans_n, scope, et pour chaque champion g, w, pos, rw, vs (« champs » : tierlist et winrate des face-a-face). Le detail de chaque
/// champion reste en texte JSON et n'est decode qu'a la demande : decode, il prend une vingtaine de fois la place.
pub struct View {
    meta: Value,
    full: HashMap<String, Box<RawValue>>,
    /// derniers champions decodes (une page de counters relit le meme champion contre chaque adversaire)
    hot: Mutex<Vec<(String, Arc<Value>)>>,
}
impl std::ops::Index<&str> for View {
    type Output = Value;
    fn index(&self, k: &str) -> &Value {
        &self.meta[k]
    }
}
impl View {
    fn empty() -> Self {
        View { meta: Value::Null, full: HashMap::new(), hot: Mutex::new(vec![]) }
    }
    fn is_null(&self) -> bool {
        self.meta.is_null()
    }
    /// cle exacte d'un champion (sans tenir compte de la casse)
    fn key(&self, k: &str) -> Option<String> {
        self.full.keys().find(|x| x.eq_ignore_ascii_case(k)).cloned()
    }
    /// detail d'un champion (cle exacte), decode sans le garder
    fn parse(&self, k: &str) -> Value {
        self.full.get(k).and_then(|r| serde_json::from_str(r.get()).ok()).unwrap_or(Value::Null)
    }
    /// face-a-face d'un champion (cle exacte) contre `foe` seulement
    fn slice(&self, k: &str, foe: &str) -> Value {
        slice(self.full.get(k).map(|r| &**r), foe)
    }
    /// detail d'un champion (cle exacte), garde parmi les 8 derniers
    fn champ(&self, k: &str) -> Arc<Value> {
        if let Some(x) = self.hot.lock().unwrap().iter().find(|x| x.0 == k) {
            return x.1.clone();
        }
        let v = Arc::new(self.parse(k));
        let mut h = self.hot.lock().unwrap();
        if h.len() >= 8 {
            h.remove(0);
        }
        h.push((k.to_string(), v.clone()));
        v
    }
}
/// Ce qu'un champion a contre `foe` seulement (vs, mu, et par poste), sans decoder le reste de son detail
#[derive(Deserialize, Default)]
#[serde(default)]
struct Part<'a> {
    #[serde(borrow)]
    vs: HashMap<String, &'a RawValue>,
    #[serde(borrow)]
    mu: HashMap<String, &'a RawValue>,
    #[serde(borrow)]
    rb: HashMap<String, Part<'a>>,
}
fn slice(r: Option<&RawValue>, foe: &str) -> Value {
    let Some(p) = r.and_then(|r| serde_json::from_str::<Part>(r.get()).ok()) else { return Value::Null };
    let pick = |m: &HashMap<String, &RawValue>| -> Value {
        let mut o = Map::new();
        if let Some(v) = m.get(foe).and_then(|x| serde_json::from_str(x.get()).ok()) {
            o.insert(foe.to_string(), v);
        }
        Value::Object(o)
    };
    let rb: Map<String, Value> = p.rb.iter().map(|(r, q)| (r.clone(), json!({ "vs": pick(&q.vs), "mu": pick(&q.mu) }))).collect();
    json!({ "vs": pick(&p.vs), "mu": pick(&p.mu), "rb": rb })
}
/// g, w, pos, rw et vs (winrate contre chaque adversaire de voie) d'un champion ; le reste du detail est saute
#[derive(Deserialize, Default)]
#[serde(default)]
struct Light {
    g: Value,
    w: Value,
    pos: Value,
    rw: Value,
    vs: Value,
    rb: HashMap<String, LightRb>,
}
#[derive(Deserialize, Default)]
#[serde(default)]
struct LightRb {
    vs: Value,
}
fn light(full: &HashMap<String, Box<RawValue>>) -> Value {
    Value::Object(
        full.iter()
            .filter_map(|(k, r)| {
                serde_json::from_str::<Light>(r.get()).ok().map(|l| {
                    let rbvs: Map<String, Value> = l.rb.into_iter().map(|(r, x)| (r, x.vs)).collect();
                    (k.clone(), json!({ "g": l.g, "w": l.w, "pos": l.pos, "rw": l.rw, "vs": l.vs, "rbvs": rbvs }))
                })
            })
            .collect(),
    )
}
/// Borne basse (95 %) du winrate w/g, en % (Wilson) : classe les face-a-face sans faire monter les petits echantillons
pub fn wilson_lb(w: f64, g: f64) -> f64 {
    if g <= 0.0 {
        return 0.0;
    }
    let (z, p) = (1.96f64, w / g);
    let z2 = z * z;
    (p + z2 / (2.0 * g) - z * ((p * (1.0 - p) + z2 / (4.0 * g)) / g).sqrt()) / (1.0 + z2 / g) * 100.0
}
/// Face-a-face de `a` contre `b` dans une vue : LA source des chiffres d'une paire (pages build, counters, matchup,
/// sitemap). Lu toujours depuis le champion de la paire qui vient en premier (ordre alphabetique), puis retourne,
/// pour que les deux cotes donnent exactement les memes parties. Ancien agregat : tous postes (`vs`) ; un patch :
/// le poste demande (`rb[poste].vs`), tous postes sans poste. { g, w (victoires de a), wr (de a, 1 decimale), lb }
fn pair_in(db: &View, a: &str, b: &str, role: Option<&str>) -> Value {
    let (Some(a), Some(b)) = (db.key(a), db.key(b)) else { return json!({ "g": 0.0, "w": 0.0, "wr": 0.0, "lb": 0.0 }) };
    let flip = a.to_lowercase() > b.to_lowercase();
    let (x, y) = if flip { (&b, &a) } else { (&a, &b) };
    let c = &db["champs"][x.as_str()];
    let e = match role.filter(|r| !r.is_empty() && db["scope"]["legacy"] != true) {
        Some(r) => &c["rbvs"][r][y.as_str()],
        None => &c["vs"][y.as_str()],
    };
    let (g, w) = (f(&e["g"]), f(&e["w"]));
    let w = if flip { g - w } else { w };
    json!({ "g": g, "w": w, "wr": if g > 0.0 { r1(w * 100.0 / g) } else { 0.0 }, "lb": r1(wilson_lb(w, g)) })
}
fn champs_of(r: Option<&RawValue>) -> HashMap<String, Box<RawValue>> {
    r.and_then(|r| serde_json::from_str(r.get()).ok()).unwrap_or_default()
}
/// Joueur OTP (seuls les champs affiches)
#[derive(Deserialize, Default)]
#[serde(default)]
struct OtpRow {
    n: String,
    t: String,
    tier: String,
    lp: i64,
    g: i64,
    wr: i64,
    share: i64,
    badge: String,
    reg: String,
    src: String,
    champ: String,
}
/// Donnees hors patchs : OTP (detail par champion garde en texte) et modes
#[derive(Default)]
struct Base {
    otps: Vec<OtpRow>,
    otp: HashMap<String, Box<RawValue>>,
    otp_games: HashMap<String, Box<RawValue>>,
    otp_at: Value,
    modes: Value,
}
impl Base {
    fn otp_key(&self, k: &str) -> Option<String> {
        self.otp.keys().find(|x| x.eq_ignore_ascii_case(k)).cloned()
    }
    fn otp_slice(&self, k: &str, foe: &str) -> Value {
        slice(self.otp_key(k).and_then(|k| self.otp.get(&k)).map(|r| &**r), foe)
    }
}

// ---------------------------------------------------------------- lecture de stats.json
// Seuls les morceaux utiles sont lus : `seen`, `players`, `ladder`... sont sautes, et le detail des champions
// (champs) n'est decode que pour la vue demandee.
#[derive(Deserialize, Default)]
#[serde(default)]
struct Shell<'a> {
    patch: String,
    matches: f64,
    #[serde(borrow)]
    champs: Option<&'a RawValue>,
    #[serde(borrow)]
    tiers: Option<&'a RawValue>,
    ranks: Value,
    bans: Value,
    bans_n: f64,
    patches: Value,
    legacy: Value,
    #[serde(borrow)]
    buckets: HashMap<String, BucketShell<'a>>,
    otps: Vec<OtpRow>,
    otp: HashMap<String, Box<RawValue>>,
    otp_games: HashMap<String, Box<RawValue>>,
    otp_at: Value,
    modes: Value,
}
#[derive(Deserialize, Default)]
#[serde(default)]
struct BucketShell<'a> {
    matches: f64,
    ranks: Value,
    bans: Value,
    bans_n: f64,
    #[serde(borrow)]
    tiers: Option<&'a RawValue>,
    /// par rang : victoires de chaque « Champion|POSTE » et bannissements (Collector, depuis leur ajout)
    #[serde(borrow)]
    tr: Option<&'a RawValue>,
    tbans: Value,
    #[serde(borrow)]
    bands: HashMap<String, BandShell<'a>>,
}
#[derive(Deserialize, Default)]
#[serde(default)]
struct BandShell<'a> {
    matches: f64,
    #[serde(borrow)]
    champs: Option<&'a RawValue>,
    /// cote, premiers objectifs, duree (Collector, depuis l'ajout de ces compteurs) : voir global_of
    obj_n: f64,
    side: Vec<f64>,
    first: HashMap<String, Vec<f64>>,
    dur: Vec<f64>,
}
/// parties minimum avec cote / premiers objectifs / duree pour que la vue les montre (sinon rien, pas de panneau vide)
pub const GLOBAL_MIN: f64 = 5_000.0;
/// Cote gagnant, premier objectif et duree des parties d'une vue (groupes de rangs additionnes) ; None sous GLOBAL_MIN
fn global_of(bands: &[&BandShell]) -> Option<Value> {
    let n: f64 = bands.iter().map(|b| b.obj_n).sum();
    if n < GLOBAL_MIN {
        return None;
    }
    let sum = |get: &dyn Fn(&BandShell) -> Vec<f64>, len: usize| -> Vec<f64> {
        let mut v = vec![0.0; len];
        for b in bands {
            for (i, x) in get(b).iter().take(len).enumerate() {
                v[i] += x;
            }
        }
        v
    };
    let side = sum(&|b| b.side.clone(), 2);
    let dur = sum(&|b| b.dur.clone(), 13);
    let mut first = serde_json::Map::new();
    for k in ["blood", "tower", "dragon", "herald", "grubs", "baron", "inhib"] {
        let x = sum(&|b| b.first.get(k).cloned().unwrap_or_default(), 2);
        if x[0] > 0.0 {
            first.insert(k.into(), json!({ "g": x[0], "w": x[1] }));
        }
    }
    Some(json!({ "n": n, "side": side, "first": first, "dur": dur }))
}
fn raw(r: Option<&RawValue>) -> Value {
    // petits morceaux seulement (tiers) : le detail des champions passe par champs_of
    r.and_then(|r| serde_json::from_str(r.get()).ok()).unwrap_or_else(|| json!({}))
}
/// Additionne deux statistiques de meme forme (nombres, objets, listes de nombres ; les autres listes se suivent)
pub fn merge(dst: &mut Value, src: &Value) {
    match (dst, src) {
        (Value::Object(d), Value::Object(s)) => {
            for (k, v) in s {
                match d.get_mut(k) {
                    Some(x) => merge(x, v),
                    None => {
                        d.insert(k.clone(), v.clone());
                    }
                }
            }
        }
        (Value::Array(d), Value::Array(s)) => {
            if d.iter().chain(s.iter()).all(|x| x.is_number()) {
                for (i, v) in s.iter().enumerate() {
                    match d.get_mut(i) {
                        Some(x) => merge(x, v),
                        None => d.push(v.clone()),
                    }
                }
            } else {
                d.extend(s.iter().cloned());
            }
        }
        (d @ Value::Number(_), Value::Number(n)) => {
            *d = match (d.as_i64(), n.as_i64()) {
                (Some(a), Some(b)) => json!(a + b),
                _ => json!(f(d) + n.as_f64().unwrap_or(0.0)),
            }
        }
        _ => {}
    }
}
/// Face-a-face d'un champion contre `foe` : a ce poste si la collecte l'a range par poste, sinon tous postes
/// (ancien format : `mu` du champion ; nouveau : `rb[poste].mu`).
pub fn mu_of(c: &Value, foe: &str, role: Option<&str>) -> Value {
    let split = |r: &str| c["rb"][r]["mu"].get(foe).cloned();
    if let Some(m) = role.and_then(split) {
        return m;
    }
    let mut out = c["mu"].get(foe).cloned().unwrap_or(Value::Null);
    if role.is_none() || out.is_null() {
        for m in ROLES.iter().filter_map(|r| split(r)) {
            if out.is_null() {
                out = m;
            } else {
                merge(&mut out, &m);
            }
        }
    }
    out
}

/// Ce que le fichier contient, sans le detail : seaux (patch, parties Emeraude+, parties), ancien agregat, vue par defaut
struct Catalog {
    /// du plus recent au plus ancien
    list: Vec<(String, f64, f64)>,
    /// ancien agregat : (premier patch, dernier patch, parties)
    legacy: Option<(String, String, f64)>,
    default: String,
    /// patch le plus recent quand la vue par defaut est un patch plus ancien ou l'agregat (pas assez de parties)
    thin: Option<String>,
    current: String,
    first: String,
}
fn catalog(sh: &Shell) -> Catalog {
    let mut list: Vec<(String, f64, f64)> = sh.buckets.iter().map(|(p, b)| (p.clone(), b.bands.get(E_PLUS).map(|x| x.matches).unwrap_or(0.0), b.matches)).collect();
    list.sort_by_key(|x| -patch_num(&x.0));
    let first = sh.patches.as_object().and_then(|o| o.keys().min_by_key(|p| patch_num(p)).cloned()).unwrap_or_default();
    let legacy = sh.champs.filter(|c| c.get().len() > 2).map(|_| {
        let l = &sh.legacy;
        if f(&l["matches"]) > 0.0 {
            (l["from"].as_str().unwrap_or("").to_string(), l["to"].as_str().unwrap_or("").to_string(), f(&l["matches"]))
        } else {
            (first.clone(), sh.patch.clone(), sh.matches)
        }
    });
    let current = list.first().map(|x| x.0.clone()).unwrap_or_else(|| sh.patch.clone());
    let pick = default_patch(&list.iter().map(|x| (x.0.clone(), x.1)).collect::<Vec<_>>());
    let (default, thin) = match (pick, &legacy) {
        (Some(p), _) => (format!("{p}|{E_PLUS}"), (p != current).then(|| current.clone())),
        (None, Some(_)) => ("legacy".to_string(), Some(current.clone())),
        // ni seau au seuil ni agregat : le patch qui a le plus de parties, avec son vrai nombre
        (None, None) => match list.iter().max_by(|a, b| a.1.total_cmp(&b.1)) {
            Some(x) => (format!("{}|{E_PLUS}", x.0), None),
            None => ("legacy".to_string(), None),
        },
    };
    Catalog { list, legacy, default, thin, current, first }
}
/// Construit une vue (cle "legacy" ou "{patch}|{groupe}", groupe = emerald_plus, other ou all)
fn build_view(sh: &Shell, cat: &Catalog, key: &str) -> Option<View> {
    let (mut v, full) = if key == "legacy" {
        let (from, to, n) = cat.legacy.clone().unwrap_or((cat.first.clone(), sh.patch.clone(), sh.matches));
        let ranks = if sh.legacy["ranks"].as_object().map(|o| !o.is_empty()).unwrap_or(false) { sh.legacy["ranks"].clone() } else { sh.ranks.clone() };
        let v = json!({ "patch": to, "matches": n as i64, "tiers": raw(sh.tiers), "ranks": ranks, "bans": sh.bans, "bans_n": sh.bans_n,
                "scope": { "legacy": true, "band": "all", "from": from, "patch": to, "games": n } });
        (v, champs_of(sh.champs))
    } else {
        // "{patch}|{groupe}", ou fenetre de deux patchs "{actuel}+{precedent}|{groupe}" (matchups, counters : WINDOW)
        let (ps, band) = key.split_once('|')?;
        let buckets: Vec<&BucketShell> = ps.split('+').map(|p| sh.buckets.get(p)).collect::<Option<_>>()?;
        // tous rangs = Emeraude+ et le reste additionnes ; Emeraude+ d'abord (ordre des listes non numeriques)
        let bands: Vec<&BandShell> = buckets
            .iter()
            .flat_map(|b| if band == "all" { vec![b.bands.get(E_PLUS), b.bands.get(OTHER)] } else { vec![b.bands.get(band)] })
            .flatten()
            .collect();
        if bands.is_empty() {
            return None;
        }
        let global = global_of(&bands);
        // champion par champion
        let mut full = champs_of(bands[0].champs);
        for x in &bands[1..] {
            for (k, r) in champs_of(x.champs) {
                let merged = full.get(&k).and_then(|x| serde_json::from_str::<Value>(x.get()).ok()).map(|mut a| {
                    merge(&mut a, &serde_json::from_str(r.get()).unwrap_or(Value::Null));
                    RawValue::from_string(a.to_string()).ok()
                });
                match merged {
                    Some(Some(m)) => full.insert(k, m),
                    _ => full.insert(k, r),
                };
            }
        }
        let n: f64 = if band == "all" { buckets.iter().map(|b| b.matches).sum() } else { bands.iter().map(|x| x.matches).sum() };
        let sum = |get: &dyn Fn(&BucketShell) -> Value| -> Value {
            let mut acc = get(buckets[0]);
            for b in &buckets[1..] {
                if acc.is_null() {
                    acc = get(b);
                } else {
                    merge(&mut acc, &get(b));
                }
            }
            acc
        };
        let p = ps.split('+').next().unwrap_or(ps);
        let mut scope = json!({ "legacy": false, "band": band, "patch": p, "games": n });
        if let Some((_, from)) = ps.split_once('+') {
            scope["window"] = json!(true);
            scope["from"] = json!(from);
        }
        let v = json!({ "patch": p, "matches": n as i64, "tiers": sum(&|b| raw(b.tiers)), "tr": sum(&|b| raw(b.tr)), "tbans": sum(&|b| b.tbans.clone()),
                "ranks": sum(&|b| b.ranks.clone()), "bans": sum(&|b| b.bans.clone()), "bans_n": buckets.iter().map(|b| b.bans_n).sum::<f64>(),
                "scope": scope, "global": global });
        (v, full)
    };
    v["champs"] = light(&full);
    let sc = &mut v["scope"];
    sc["key"] = json!(key);
    sc["default"] = json!(key == cat.default);
    sc["thin"] = json!(cat.thin.clone().filter(|_| key == cat.default));
    sc["current"] = json!(cat.current);
    sc["first"] = json!(cat.first);
    sc["min"] = json!(DEFAULT_MIN);
    sc["patches"] = json!(cat.list.iter().map(|x| json!({ "patch": x.0, "e": x.1, "g": x.2 })).collect::<Vec<_>>());
    sc["legacyPatches"] = json!(cat.legacy.as_ref().map(|l| format!("{}-{}", l.0, l.1)));
    Some(View { meta: v, full, hot: Mutex::new(vec![]) })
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
            stamp: cache.join("vue-stamp.json"),
            st: Mutex::new(St { mtime: None, db: Arc::new(View::empty()), base: Arc::new(Base::default()), extra: HashMap::new(), aug: Arc::new(Value::Null), lists: HashMap::new(), stamp: 0 }),
            reading: Mutex::new(()),
            inline_reload: std::sync::atomic::AtomicBool::new(true),
            dd_items: cache.join("dd").join("item.json"),
            from: Mutex::new(HashMap::new()),
            aug_en_file: cache.join("dd").join("arena_en.json"),
            aug_en: Mutex::new(Value::Null),
        }
    }
    /// Noms anglais des augments (CommunityDragon arena/en_us.json) enregistres dans cache/dd/arena_en.json,
    /// retelecharges au plus tous les 3 jours. Sans internet, on garde le fichier deja la (ou les noms francais).
    pub async fn fetch_aug_en(&self) {
        let fresh = std::fs::metadata(&self.aug_en_file).and_then(|m| m.modified()).ok().and_then(|t| t.elapsed().ok()).map(|e| e.as_secs() < 3 * 86400).unwrap_or(false);
        if fresh {
            return;
        }
        let http = reqwest::Client::builder().timeout(std::time::Duration::from_secs(20)).build();
        let Ok(r) = (match http { Ok(c) => c.get("https://raw.communitydragon.org/latest/cdragon/arena/en_us.json").send().await, Err(e) => Err(e) }) else { return };
        let Ok(j) = r.json::<Value>().await else { return };
        let m: Map<String, Value> = j["augments"].as_array().into_iter().flatten().filter_map(|a| Some((a["id"].as_i64()?.to_string(), Value::String(a["name"].as_str()?.to_string())))).collect();
        if !m.is_empty() {
            let _ = std::fs::create_dir_all(self.aug_en_file.parent().unwrap_or(&self.aug_en_file));
            let _ = std::fs::write(&self.aug_en_file, Value::Object(m).to_string());
            *self.aug_en.lock().unwrap() = Value::Null;
        }
    }
    /// nom anglais d'un augment (None : inconnu, on garde le nom francais)
    fn aug_name_en(&self, id: &str) -> Option<String> {
        let mut m = self.aug_en.lock().unwrap();
        if m.is_null() {
            *m = std::fs::read_to_string(&self.aug_en_file).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or(json!({}));
        }
        m[id].as_str().map(String::from)
    }
    /// objets dont vient chaque objet (lu une fois dans le cache de Data Dragon ; relu tant qu'il manque)
    fn item_from(&self) -> HashMap<i64, Vec<i64>> {
        let mut m = self.from.lock().unwrap();
        if m.is_empty() {
            let j: Value = std::fs::read_to_string(&self.dd_items).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default();
            for (k, it) in j["data"].as_object().into_iter().flatten() {
                let ids: Vec<i64> = it["from"].as_array().into_iter().flatten().filter_map(|x| x.as_str()?.parse().ok()).collect();
                if let (Ok(k), false) = (k.parse(), ids.is_empty()) {
                    m.insert(k, ids);
                }
            }
        }
        m.clone()
    }

    /// Donnees a jour (relues si la collecte a sauvegarde depuis la derniere fois) : vue par defaut et augments
    fn load(&self) -> (Arc<View>, Arc<Value>) {
        {
            let st = self.st.lock().unwrap();
            if !st.db.is_null() && !self.inline_reload.load(std::sync::atomic::Ordering::Relaxed) {
                return (st.db.clone(), st.aug.clone());
            }
        }
        self.reload()
    }
    fn base(&self) -> Arc<Base> {
        self.load();
        self.st.lock().unwrap().base.clone()
    }
    /// Appli distribuee (overlay) : statistiques compactes de la vue par defaut, pour les builds en jeu, la selection
    /// des champions et Arena / Mayhem. Rien n'appelle Riot ; calcule une fois par version de stats.json.
    /// Regles Riot : pour Arena / Mayhem, seul le nombre de parties des augments et des objets part (aucun resultat).
    pub fn app_pack(&self) -> Arc<String> {
        static C: Mutex<Option<(usize, usize, Arc<String>)>> = Mutex::new(None);
        let (db, _) = self.load();
        let base = self.base();
        let id = (Arc::as_ptr(&db) as usize, Arc::as_ptr(&base) as usize);
        if let Some((a, b, v)) = C.lock().unwrap().as_ref() {
            if (*a, *b) == id {
                return v.clone();
            }
        }
        let v = Arc::new(pack_of(&db, &base.modes).to_string());
        *C.lock().unwrap() = Some((id.0, id.1, v.clone()));
        v
    }
    /// Relit stats.json s'il a change. La lecture se fait hors du verrou : les requetes continuent avec
    /// les donnees d'avant pendant ce temps.
    pub fn reload(&self) -> (Arc<View>, Arc<Value>) {
        let _one = self.reading.lock().unwrap_or_else(|e| e.into_inner());
        let mt = std::fs::metadata(&self.stats).and_then(|m| m.modified()).ok();
        {
            let st = self.st.lock().unwrap();
            if mt == st.mtime && !st.db.is_null() {
                return (st.db.clone(), st.aug.clone());
            }
        }
        let text = std::fs::read_to_string(&self.stats).unwrap_or_default();
        let aug = Arc::new(std::fs::read_to_string(&self.augs).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or(Value::Null));
        let parsed = serde_json::from_str::<Shell>(&text).ok().and_then(|sh| {
            let cat = catalog(&sh);
            let db = build_view(&sh, &cat, &cat.default)?;
            let base = Base { otps: sh.otps, otp: sh.otp, otp_games: sh.otp_games, otp_at: sh.otp_at, modes: sh.modes };
            Some((db, base, cat.default))
        });
        drop(text);
        // date du dernier changement de vue par defaut (pas de chaque sauvegarde de Collector)
        let stamp = parsed.as_ref().map(|(_, _, key)| {
            let old: Value = std::fs::read_to_string(&self.stamp).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or(Value::Null);
            match old["t"].as_i64() {
                Some(t) if old["key"].as_str() == Some(key.as_str()) => t,
                _ => {
                    let t = now_s();
                    if let Some(dir) = self.stamp.parent() {
                        let _ = std::fs::create_dir_all(dir);
                    }
                    let _ = std::fs::write(&self.stamp, json!({ "key": key, "t": t }).to_string());
                    t
                }
            }
        });
        let mut st = self.st.lock().unwrap();
        if let (Some((db, base, _)), Some(t)) = (parsed, stamp) {
            st.db = Arc::new(db);
            st.base = Arc::new(base);
            st.mtime = mt;
            st.stamp = t;
            st.lists.clear();
            st.extra.retain(|_, (at, _)| at.elapsed().as_secs() < EXTRA_TTL);
        }
        st.aug = aug;
        (st.db.clone(), st.aug.clone())
    }

    /// Cle de la vue demandee. patch : None = celui de la vue par defaut ; rank : None = Emeraude et plus,
    /// "tous" = tous rangs, groupe de rangs (fer-bronze... master) = le groupe Emeraude+ ou le reste qui le contient.
    fn key_for(&self, patch: Option<&str>, rank: Option<&str>) -> String {
        let (db, _) = self.load();
        let sc = &db["scope"];
        let band = match rank.unwrap_or("") {
            "tous" => "all",
            r @ ("fer-bronze" | "argent" | "or" | "platine") if rank_tiers(r).is_some() => OTHER,
            _ => E_PLUS,
        };
        let known = |p: &str| sc["patches"].as_array().map(|a| a.iter().any(|x| x["patch"] == p)).unwrap_or(false);
        let pl = sc["patches"].as_array().map(|a| a.iter().filter_map(|x| x["patch"].as_str()).collect::<Vec<_>>()).unwrap_or_default();
        match patch.filter(|p| !p.is_empty()) {
            Some("cumul") if !sc["legacyPatches"].is_null() => "legacy".into(),
            // les deux derniers patchs additionnes ; un seul patch collecte : la vue par defaut
            Some(WINDOW) if sc["legacy"] != true && pl.len() >= 2 => format!("{}+{}|{band}", pl[0], pl[1]),
            Some(WINDOW) => self.key_for(None, rank),
            Some(p) if known(p) => format!("{p}|{band}"),
            // patch par defaut : l'ancien agregat couvre deja tous les rangs
            _ if sc["legacy"] == true => "legacy".into(),
            _ => format!("{}|{band}", sc["patch"].as_str().unwrap_or("")),
        }
    }
    /// Vue par sa cle : celle par defaut est en memoire, une autre est lue du disque (gardee EXTRA_TTL secondes)
    fn view(&self, key: &str) -> Arc<View> {
        let (db, _) = self.load();
        if db["scope"]["key"] == key {
            return db;
        }
        {
            let st = self.st.lock().unwrap();
            if let Some((at, v)) = st.extra.get(key) {
                if at.elapsed().as_secs() < EXTRA_TTL {
                    return v.clone();
                }
            }
        }
        let _one = self.reading.lock().unwrap_or_else(|e| e.into_inner());
        if let Some((_, v)) = self.st.lock().unwrap().extra.get(key).filter(|x| x.0.elapsed().as_secs() < EXTRA_TTL) {
            return v.clone();
        }
        let text = std::fs::read_to_string(&self.stats).unwrap_or_default();
        let v = serde_json::from_str::<Shell>(&text).ok().and_then(|sh| build_view(&sh, &catalog(&sh), key));
        drop(text);
        let Some(v) = v else { return db };
        let v = Arc::new(v);
        let mut st = self.st.lock().unwrap();
        st.extra.retain(|_, (at, _)| at.elapsed().as_secs() < EXTRA_TTL);
        while st.extra.len() >= 2 {
            let old = st.extra.iter().min_by_key(|x| x.1 .0).map(|x| x.0.clone()).unwrap_or_default();
            st.extra.remove(&old);
        }
        st.extra.insert(key.to_string(), (Instant::now(), v.clone()));
        v
    }
    /// Ce que couvre la vue par defaut (patch, groupe de rangs, parties, patch trop jeune...)
    pub fn scope(&self) -> Value {
        self.load().0["scope"].clone()
    }
    /// lastmod / dateModified : date du dernier changement de vue par defaut
    pub fn stamp(&self) -> Option<i64> {
        self.load();
        Some(self.st.lock().unwrap().stamp).filter(|t| *t > 0)
    }

/// Face-a-face entre deux champions (parties ou ils etaient adversaires dans la meme voie).
    pub fn matchup(&self, a: &str, b: &str) -> Value {
        let (db, _) = self.load();
        let (Some(a), Some(b)) = (db.key(a), db.key(b)) else { return Value::Null };
        let p = pair_in(&db, &a, &b, None);
        let wr = |c: &str| { let x = &db["champs"][c]; (x["w"].as_f64().unwrap_or(0.0) * 1000.0 / x["g"].as_f64().unwrap_or(1.0).max(1.0)).round() / 10.0 };
        json!({ "a": a, "b": b, "g": f(&p["g"]) as i64, "wr": p["wr"], "wrA": wr(&a), "wrB": wr(&b), "patch": db["patch"], "scope": db["scope"] })
    }
    /// parties et victoires d'un champion, tous postes, sur la vue par defaut
    pub fn champ_totals(&self, key: &str) -> Option<(f64, f64)> {
        let (db, _) = self.load();
        let k = db.key(key)?;
        let c = &db["champs"][k.as_str()];
        Some((f(&c["g"]), f(&c["w"])))
    }
    /// Face-a-face a contre b a un poste, dans une vue : { g, w, wr, lb } (voir pair_in, source unique des pages)
    pub fn pair_at(&self, a: &str, b: &str, role: Option<&str>, patch: Option<&str>, rank: Option<&str>) -> Value {
        pair_in(&self.view(&self.key_for(patch, rank)), a, b, role)
    }

    /// Face-a-face complet : winrate, phase de lane (or / niveaux / duels par niveau), build dans ce matchup (general et OTP).
    pub fn matchup2(&self, a: &str, b: &str, dd: &Dd) -> Value {
        self.matchup2_at(a, b, None, None, None, dd)
    }
    /// meme chose pour une vue (patch, rang) et un poste (None : tous postes)
    pub fn matchup2_at(&self, a: &str, b: &str, role: Option<&str>, patch: Option<&str>, rank: Option<&str>, dd: &Dd) -> Value {
        let db = self.view(&self.key_for(patch, rank));
        let base = self.base();
        let (Some(a), Some(b)) = (db.key(a), db.key(b)) else { return Value::Null };
        let (fa, fb) = (db.slice(&a, &b), db.slice(&b, &a));
        let wr = |e: &Value| r1(f(&e["w"]) * 100.0 / f(&e["g"]).max(1.0));
        let sorted = |m: &Value| -> Vec<(String, Value)> {
            let mut v: Vec<(String, Value)> = m.as_object().map(|o| o.iter().map(|(k, v)| (k.clone(), v.clone())).collect()).unwrap_or_default();
            v.sort_by(|x, y| f(&y.1["g"]).partial_cmp(&f(&x.1["g"])).unwrap());
            v
        };
        // un face-a-face vu depuis `me` contre `op`
        let side = |c: &Value, op: &str| -> Value {
            let m = &mu_of(c, op, role);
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
            // nouvelles donnees du Collector (absentes des anciennes parties) : kills au niveau exact, echanges courts / longs
            let (lw, ll) = (arr("kw_lv"), arr("kl_lv"));
            let tr = [f(&m["kb_w"]), f(&m["kb_l"]), f(&m["ke_w"]), f(&m["ke_l"])];
            json!({ "g": g, "wr": wr(m), "n": n, "keys": keys, "items": items, "starts": starts, "skills": skills, "phase": phase, "duels": duels,
                    "lvw": lw, "lvl": ll, "tr": tr,
                    "fb": if f(&m["fbn"]) > 0.0 { json!(r1(f(&m["fb"]) * 100.0 / f(&m["fbn"]))) } else { Value::Null }, "fbn": m["fbn"] })
        };
        // parties et winrate de la paire : source unique (pair_in), les memes sur les pages build et counters
        let p = pair_in(&db, &a, &b, role);
        let (ca, cb) = (dd.champ_by_id(&a), dd.champ_by_id(&b));
        json!({
            "a": a, "b": b, "nameA": ca.name, "nameB": cb.name, "imgA": ca.id, "imgB": cb.id,
            "g": p["g"], "w": p["w"], "wr": p["wr"], "lb": p["lb"], "wrA": wr(&db["champs"][&a]), "wrB": wr(&db["champs"][&b]), "patch": db["patch"], "scope": db["scope"],
            "me": side(&fa, &b),
            "him": side(&fb, &a),
            "otp": side(&base.otp_slice(&a, &b), &b),
            "otpHim": side(&base.otp_slice(&b, &a), &a),
        })
    }

    /// Data Studio : statistiques globales des parties collectees (sorts, runes, objets, competences, roles, champions).
    pub fn studio(&self, dd: &Dd) -> Value {
        let (db, _) = self.load();
        // g, w, pos de chaque champion ; le detail est decode un champion a la fois
        let champs = db["champs"].as_object().cloned().unwrap_or_default();
        let total: i64 = champs.values().map(|c| c["g"].as_i64().unwrap_or(0)).sum::<i64>().max(1); // = parties x 10
        let matches = db["matches"].as_i64().unwrap_or(0);
        let mut agg: HashMap<&str, HashMap<String, (i64, i64)>> = HashMap::new();
        let mut roles: HashMap<String, i64> = HashMap::new();
        for name in champs.keys() {
            let c = db.parse(name);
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
        json!({ "patch": db["patch"], "scope": db["scope"], "matches": matches, "champions": champs.len(), "global": db["global"],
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

    /// Premier patch des parties collectees (les modes ARAM / Arena / Mayhem cumulent tous les patchs depuis)
    pub fn first_patch(&self) -> Option<String> {
        self.scope()["first"].as_str().filter(|p| !p.is_empty()).map(String::from)
    }
    /// date affichee partout (« mis à jour le », dateModified, lastmod) : celle du dernier changement de vue par defaut
    fn updated(&self) -> i64 {
        self.st.lock().unwrap().stamp
    }

    // ---------------------------------------------------------------- tierlist
    /// Modes de jeu qui ont des donnees : patch et nombre de parties (les onglets vides sont caches)
    pub fn modes_info(&self) -> Value {
        let base = self.base();
        let cur = self.scope()["current"].clone();
        let mut o = serde_json::Map::new();
        if let Some(m) = base.modes.as_object() {
            for (k, v) in m {
                if f(&v["matches"]) > 0.0 {
                    o.insert(k.clone(), json!({ "patch": v["patch"], "matches": v["matches"], "current": v["patch"] == cur }));
                }
            }
        }
        Value::Object(o)
    }

    pub fn tierlist(&self, mode: &str, rank: Option<&str>, dd: &Dd) -> Arc<Value> {
        self.tierlist_at(mode, rank, None, dd)
    }
    /// tierlist d'une vue : patch (None = par defaut), rang (None = Emeraude et plus, "tous", ou un groupe)
    pub fn tierlist_at(&self, mode: &str, rank: Option<&str>, patch: Option<&str>, dd: &Dd) -> Arc<Value> {
        let tiers = rank.and_then(rank_tiers);
        let vkey = self.key_for(patch, rank);
        // noms des champions dans la langue de la requete : une liste par langue
        let key = format!("{mode}|{}|{vkey}|{}", if tiers.is_some() { rank.unwrap_or("") } else { "" }, crate::i18n::prefix());
        if let Some(v) = self.st.lock().unwrap().lists.get(&key) {
            return v.clone();
        }
        let v = Arc::new(match mode {
            "arena" | "mayhem" | "aram" => self.list_mode(&self.base().modes, mode, dd),
            _ => self.list_ranked(&self.view(&vkey), tiers, dd),
        });
        self.st.lock().unwrap().lists.insert(key, v.clone());
        v
    }

    fn list_ranked(&self, db: &View, tiers: Option<&'static [&'static str]>, dd: &Dd) -> Value {
        // tierlist d'un rang : victoires et parties de chaque champion dans ce rang seulement (collecte par rang),
        // reparties entre ses roles comme sur l'ensemble des parties de la vue (sans copier la base)
        let group = tiers;
        let total = match tiers {
            Some(ts) => ts.iter().map(|t| f(&db["ranks"][*t])).sum::<f64>(),
            None => f(&db["matches"]),
        }
        .max(1.0);
        let min_g = if tiers.is_some() { (total * 0.002).max(12.0) } else { (total * 0.002).max(30.0) };
        // une entree par champion et par role joue
        let mut rows: Vec<(String, String, f64, f64, f64, f64)> = vec![]; // champ, role, g, w, wr, pr
        // rang choisi et compteurs exacts « rang x poste » assez remplis : on les prend tels quels (poste et winrate
        // du rang) ; sinon repli sur le winrate du champion dans le rang, reparti entre ses postes
        let exact = tiers.filter(|ts| ts.iter().map(|t| f(&db["ranks"][*t])).sum::<f64>() >= TR_MIN && ts.iter().any(|t| db["tr"][*t].is_object()));
        if let Some(ts) = exact {
            let mut acc: HashMap<(String, String), (f64, f64)> = HashMap::new();
            for t in ts {
                for (k, e) in db["tr"][*t].as_object().into_iter().flatten() {
                    let Some((name, pos)) = k.split_once('|') else { continue };
                    let a = acc.entry((name.to_string(), pos.to_string())).or_default();
                    a.0 += f(&e["g"]);
                    a.1 += f(&e["w"]);
                }
            }
            for ((name, pos), (g, w)) in acc {
                if ROLES.contains(&pos.as_str()) && g >= min_g {
                    rows.push((name, pos, g, w, w / g.max(1.0) * 100.0, g / total * 100.0));
                }
            }
        }
        for (name, c) in db["champs"].as_object().into_iter().flatten().filter(|_| exact.is_none()) {
            let (cg, cw, ratio) = match tiers {
                Some(ts) => {
                    let g: f64 = ts.iter().map(|t| f(&db["tiers"][*t][name]["g"])).sum();
                    let w: f64 = ts.iter().map(|t| f(&db["tiers"][*t][name]["w"])).sum();
                    (g, w, g / f(&c["g"]).max(1.0))
                }
                None => (f(&c["g"]), f(&c["w"]), 1.0),
            };
            for (pos, n) in c["pos"].as_object().into_iter().flatten() {
                let n = f(n) * ratio;
                if !ROLES.contains(&pos.as_str()) || n < min_g || n < cg * 0.1 {
                    continue;
                }
                // winrate du role si la collecte l'a enregistre (pas par rang), sinon winrate global du champion
                let rw = if tiers.is_some() { &Value::Null } else { &c["rw"][pos] };
                let (g, w) = if f(&rw["g"]) >= 10.0 { (f(&rw["g"]), f(&rw["w"])) } else { (cg, cw) };
                rows.push((name.clone(), pos.clone(), n, w * n / g.max(1.0), w / g.max(1.0) * 100.0, n / total * 100.0));
            }
        }
        // ordre fixe avant les tris (stables) : a score egal, le plus joue passe devant. Les champions viennent d'une
        // HashMap : Sion et Nidalee, 1er jungle a egalite, changeaient de place a chaque redemarrage
        rows.sort_by(|a, b| b.2.total_cmp(&a.2).then_with(|| (&a.0, &a.1).cmp(&(&b.0, &b.1))));
        // score : winrate lisse + un peu de popularite ; tier = rang dans son role
        // poids de la popularite releve (0,8 -> 2,0, 2026-12-12) : un pick a 0,3 % ne passe plus en tete de poste
        let score = |r: &(String, String, f64, f64, f64, f64)| ((r.3 + 0.5 * K) / (r.2 + K) - 0.5) * 100.0 + 2.0 * r.5.max(0.05).ln();
        let mut tiers: HashMap<(String, String), (&'static str, f64)> = HashMap::new();
        for role in ROLES {
            let mut v: Vec<&(String, String, f64, f64, f64, f64)> = rows.iter().filter(|r| r.1 == role).collect();
            v.sort_by(|a, b| score(b).partial_cmp(&score(a)).unwrap());
            let n = v.len();
            for (i, r) in v.iter().enumerate() {
                tiers.insert((r.0.clone(), r.1.clone()), (tier_of(i, n), score(r)));
            }
        }
        // evolution du winrate : seulement sur la vue par defaut, tous groupes de la vue confondus
        let prev = if group.is_none() && db["scope"]["default"] == true { self.history(db, &rows) } else { HashMap::new() };
        // bans : ceux du rang choisi quand la collecte les a, sinon tous rangs
        let tb: Option<(f64, HashMap<String, f64>)> = exact.map(|ts| {
            let mut m: HashMap<String, f64> = HashMap::new();
            for t in ts {
                for (id, n) in db["tbans"][*t].as_object().into_iter().flatten() {
                    *m.entry(id.clone()).or_default() += f(n);
                }
            }
            (total, m)
        });
        let bans_n = f(&db["bans_n"]);
        let banrate = |key: i64| -> Value {
            match &tb {
                Some((n, m)) if *n >= 1000.0 => json!(r2(m.get(&key.to_string()).copied().unwrap_or(0.0) / n * 100.0)),
                Some(_) => Value::Null,
                None if bans_n >= 1000.0 => json!(r2(f(&db["bans"][key.to_string()]) / bans_n * 100.0)),
                None => Value::Null,
            }
        };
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
        let matches = if group.is_some() { json!(total) } else { db["matches"].clone() };
        json!({ "mode": "ranked", "patch": db["patch"], "matches": matches, "scope": db["scope"], "rank": crate::i18n::t("Tous rangs", "All ranks"), "exact": exact.is_some(), "region": "EUW", "updated": self.updated(), "champs": out })
    }

    /// Evolution du winrate : on garde une photo par jour (par patch) et on compare a celle d'il y a au moins 20 h.
    fn history(&self, db: &View, rows: &[(String, String, f64, f64, f64, f64)]) -> HashMap<String, f64> {
        // photos par vue (ancien agregat cumule, puis chaque patch) : on ne compare jamais deux vues differentes
        let patch = db["scope"]["key"].as_str().unwrap_or("").to_string();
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
            let pr: Map<String, Value> = rows.iter().map(|r| (format!("{}|{}", r.0, r.1), json!(r2(r.5)))).collect();
            let mut s2 = snaps.clone();
            s2.push(json!({ "t": now, "wr": wr, "pr": pr }));
            // 35 photos (une par jour) : les courbes « 30 derniers jours » de la page de champion
            let start = s2.len().saturating_sub(35);
            h["snaps"] = json!(s2[start..].to_vec());
            if let Some(dir) = self.hist.parent() {
                let _ = std::fs::create_dir_all(dir);
            }
            let _ = std::fs::write(&self.hist, h.to_string());
        }
        prev
    }

    /// photos quotidiennes de la vue par defaut (winrate et pickrate par « champion|poste »), lues une fois pour
    /// toute une tier list
    pub fn snaps(&self) -> Vec<Value> {
        let h: Value = std::fs::read_to_string(&self.hist).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or(json!({}));
        h["snaps"].as_array().cloned().unwrap_or_default()
    }
    /// les `n` objets finis les plus construits d'un champion a un poste (vue par defaut, nos parties) : (id, nom).
    /// Build du poste s'il a au moins 80 parties, sinon tous postes confondus ; bottes exclues.
    pub fn core_items(&self, key: &str, role: &str, n: usize, dd: &Dd) -> Vec<(i64, String)> {
        let v = self.view(&self.key_for(None, None));
        let Some(k) = v.key(key) else { return vec![] };
        let c = v.champ(&k);
        let rb = &c["rb"][role];
        let src = if f(&rb["g"]) >= 80.0 { rb } else { &*c };
        let mut l: Vec<(i64, f64)> = src["items"].as_object().into_iter().flatten().filter_map(|(id, e)| Some((id.parse::<i64>().ok()?, f(&e["g"])))).collect();
        l.sort_by(|a, b| b.1.total_cmp(&a.1));
        l.into_iter()
            .filter_map(|(id, _)| dd.item(id).filter(|i| i.complete && i.gold >= 2000 && !i.boots).map(|i| (id, i.name)))
            .take(n)
            .collect()
    }
    /// courbe d'un champion a un poste sur les photos quotidiennes de la vue par defaut : (horodatage, winrate, pickrate)
    pub fn trend(&self, champ: &str, role: &str) -> Vec<(i64, f64, Option<f64>)> {
        let h: Value = std::fs::read_to_string(&self.hist).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or(json!({}));
        let k = format!("{champ}|{role}");
        h["snaps"].as_array().into_iter().flatten().filter_map(|s| Some((s["t"].as_i64()?, s["wr"][&k].as_f64()?, s["pr"][&k].as_f64()))).collect()
    }

    fn list_mode(&self, modes: &Value, mode: &str, dd: &Dd) -> Value {
        let m = &modes[mode];
        let total = f(&m["matches"]).max(1.0);
        let arena = mode == "arena";
        let min_g = (total * 0.004).max(100.0);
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
                let score = if arena { -((f(&c["pl"]) + 4.5 * 60.0) / (g + 60.0)) * 4.0 + 0.5 * pr.max(0.05).ln() } else { ((f(&c["w"]) + 0.5 * K) / (g + K) - 0.5) * 100.0 + 1.5 * pr.max(0.05).ln() };
                let ch = dd.champ_by_id(name);
                json!({ "champ": ch.id, "key": name, "name": ch.name, "role": "", "score": r2(score), "g": g, "pr": r2(pr), "pl": r2(pl), "top1": r1(top1), "wr": r2(wr) })
            })
            .collect();
        out.sort_by(|a, b| f(&b["score"]).total_cmp(&f(&a["score"])).then_with(|| f(&b["g"]).total_cmp(&f(&a["g"]))));
        let n = out.len();
        for (i, c) in out.iter_mut().enumerate() {
            c["tier"] = json!(tier_of(i, n));
        }
        json!({ "mode": mode, "patch": m["patch"], "matches": m["matches"], "rank": crate::i18n::t("Tous rangs", "All ranks"), "region": "EUW", "updated": self.updated(), "champs": out })
    }

    // ---------------------------------------------------------------- OTP d'un champion
    /// Meilleurs one-tricks EUW du champion, build tire uniquement de leurs parties dessus, et leurs dernieres parties.
    pub fn otp(&self, key: &str, dd: &Dd) -> Value {
        let db = self.base();
        let same = |a: &str| a.eq_ignore_ascii_case(key);
        let mut players: Vec<Value> = db.otps.iter().filter(|o| same(&o.champ)).map(|o| json!({
            "n": o.n, "t": o.t, "tier": o.tier, "lp": o.lp, "g": o.g, "wr": o.wr, "share": o.share, "badge": o.badge,
            "reg": if o.reg.is_empty() { "euw1" } else { o.reg.as_str() }, "src": o.src
        })).collect();
        let n_players = players.len();
        // classement (decision d'Edwin, 2026-12-13) : les plus assidus ET les plus haut classes. Score = elo / elo max
        // + parties sur le champion / parties max, a poids egaux ; elo = palier (Maitre et plus : 2800) + LP.
        // LegendsTracker d'abord (vrais OTP), puis les joueurs des videos.
        let elo = |p: &Value| -> f64 {
            let base = match p["tier"].as_str().unwrap_or("") {
                "CHALLENGER" | "GRANDMASTER" | "MASTER" => 2800.0,
                "DIAMOND" => 2400.0,
                "EMERALD" => 2000.0,
                "PLATINUM" => 1600.0,
                "GOLD" => 1200.0,
                "SILVER" => 800.0,
                "BRONZE" => 400.0,
                _ => 0.0,
            };
            base + f(&p["lp"])
        };
        let (me, mg) = players.iter().fold((1.0f64, 1.0f64), |(a, b), p| (a.max(elo(p)), b.max(f(&p["g"]))));
        for p in players.iter_mut() {
            let sc = elo(p) / me + f(&p["g"]) / mg;
            p["score"] = json!(r1(sc * 100.0));
        }
        players.sort_by(|a, b| (b["src"] != "video").cmp(&(a["src"] != "video")).then(f(&b["score"]).total_cmp(&f(&a["score"]))));
        // le build vient des parties des 20 premiers de ce classement ayant au moins 10 parties sur le champion
        let s = |v: &Value| v.as_str().unwrap_or("").to_string();
        let top: Vec<(String, String)> = players.iter().filter(|p| p["src"] != "video" && f(&p["g"]) >= 10.0).take(20).map(|p| (s(&p["n"]).to_lowercase(), s(&p["t"]).to_lowercase())).collect();
        players.truncate(24);
        let ck = db.otp_key(key);
        let all_games: Vec<Value> = ck.as_ref().and_then(|k| db.otp_games.get(k)).and_then(|r| serde_json::from_str(r.get()).ok()).unwrap_or_default();
        let top_games: Vec<&Value> = all_games.iter().filter(|g| top.iter().any(|(n, t)| *n == s(&g["n"]).to_lowercase() && *t == s(&g["t"]).to_lowercase())).collect();
        let n_top = top.iter().filter(|(n, t)| top_games.iter().any(|g| *n == s(&g["n"]).to_lowercase() && *t == s(&g["t"]).to_lowercase())).count();
        // agregat de ces parties, meme forme que l'agregat de tous les OTP (otp_champ) : { g, w, keys, sec, ... }
        let c = {
            let mut c = json!({ "g": 0, "w": 0, "keys": {}, "sec": {}, "spells": {}, "skills": {}, "items": {}, "pos": {}, "with": {}, "foes": {}, "rp": {} });
            let bump = |c: &mut Value, k: &str, id: String, w: i64| {
                let e = &mut c[k][id];
                if e.is_null() {
                    *e = json!({ "g": 0, "w": 0 });
                }
                e["g"] = json!(e["g"].as_i64().unwrap_or(0) + 1);
                e["w"] = json!(e["w"].as_i64().unwrap_or(0) + w);
            };
            for g in &top_games {
                let w = i64::from(g["win"].as_bool().unwrap_or(false));
                c["g"] = json!(c["g"].as_i64().unwrap_or(0) + 1);
                c["w"] = json!(c["w"].as_i64().unwrap_or(0) + w);
                if let Some(x) = g["key"].as_i64() { bump(&mut c, "keys", x.to_string(), w); }
                if let Some(x) = g["sec"].as_i64() { bump(&mut c, "sec", x.to_string(), w); }
                let sp: Vec<String> = g["spells"].as_array().map(|a| a.iter().filter_map(|x| x.as_i64()).map(|x| x.to_string()).collect()).unwrap_or_default();
                if sp.len() == 2 { bump(&mut c, "spells", sp.join("-"), w); }
                if let Some(x) = g["skills"].as_str().filter(|x| !x.is_empty()) { bump(&mut c, "skills", x.to_string(), w); }
                for it in g["items"].as_array().into_iter().flatten().filter_map(|x| x.as_i64()).filter(|x| *x > 0) { bump(&mut c, "items", it.to_string(), w); }
                for a in g["allies"].as_array().into_iter().flatten().filter_map(|x| x.as_str()) { bump(&mut c, "with", a.to_string(), w); }
                for a in g["foes"].as_array().into_iter().flatten().filter_map(|x| x.as_str()) { bump(&mut c, "foes", a.to_string(), w); }
                if let Some(x) = g["rp"].as_str().filter(|x| !x.is_empty()) { bump(&mut c, "rp", x.to_string(), w); }
                if let Some(x) = g["pos"].as_str().filter(|x| !x.is_empty()) {
                    let n = c["pos"][x].as_f64().unwrap_or(0.0) + 1.0;
                    c["pos"][x] = json!(n);
                }
            }
            c
        };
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
                json!({ "id": id, "name": dd.rune(id).map(|r| r.name).unwrap_or_else(|| l!("Arbre {id}", "Tree {id}")), "pick": pick(e), "wr": wr(e) })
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
                let js = json!({ "id": n, "name": dd.item(n).map(|i| i.name).unwrap_or_else(|| l!("Objet {n}", "Item {n}")), "pick": pick(&e), "wr": wr(&e) });
                match dd.item(n) {
                    Some(i) if i.boots => { if boots.len() < 2 && i.gold > 500 { boots.push(js); } }
                    Some(i) if i.complete && i.gold >= 2000 => { if core.len() < 6 { core.push(js); } }
                    None if !known => { if core.len() < 6 { core.push(js); } }
                    _ => {}
                }
            }
            let mut pos: Vec<(String, f64)> = c["pos"].as_object().map(|o| o.iter().map(|(k, v)| (k.clone(), f(v))).collect()).unwrap_or_default();
            pos.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap());
            // avec qui / contre qui : gagnants (50 % et plus) ou perdants, du plus croise au moins croise (Edwin,
            // 2026-12-13 : tous, sans seuil, le winrate grise sous 10 parties a l'affichage)
            let team = |m: &Value, best: bool| -> Vec<Value> {
                sorted(m).iter().filter(|(_, e)| (wr(e) >= 50.0) == best).take(6).map(|(k, e)| {
                    let o = dd.champ_by_id(k);
                    json!({ "champ": o.id, "key": k, "name": o.name, "g": e["g"], "wr": wr(e) })
                }).collect()
            };
            let rp = sorted(&c["rp"]).first().map(|(k, e)| json!({ "page": k, "g": e["g"], "wr": wr(e) }));
            build = json!({ "g": cg, "wr": wr(&c), "page": rp, "nTop": n_top,
                "with": { "best": team(&c["with"], true), "worst": team(&c["with"], false) },
                "foes": { "easy": team(&c["foes"], true), "hard": team(&c["foes"], false) },
                "keystones": keys, "secondary": sec, "spells": spells, "skills": skills, "items": { "core": core, "boots": boots }, "role": pos.first().map(|p| p.0.clone()) });
        }
        // depart et chemin d'objets (3 premiers objets finis) les plus frequents dans les parties des premiers
        let mut starts: HashMap<String, (i64, i64)> = HashMap::new();
        let mut paths: HashMap<String, (i64, i64)> = HashMap::new();
        for g in &top_games {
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
            v.sort_by(|a, b| b.1 .0.cmp(&a.1 .0).then_with(|| a.0.cmp(&b.0))); // a egalite : ordre fixe (HashMap)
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
        json!({ "players": players, "nPlayers": n_players, "build": build, "games": games, "updated": db.otp_at })
    }

    // ---------------------------------------------------------------- page build d'un champion
    pub fn champion(&self, key: &str, mode: &str, role: Option<&str>, dd: &Dd) -> Option<Value> {
        self.champion_at(key, mode, role, None, None, dd)
    }
    /// page build d'une vue : patch (None = par defaut) et rang (None = Emeraude et plus, "tous" = tous rangs)
    pub fn champion_at(&self, key: &str, mode: &str, role: Option<&str>, patch: Option<&str>, rank: Option<&str>, dd: &Dd) -> Option<Value> {
        let rank = rank.filter(|r| *r == "tous");
        let (_, aug) = self.load();
        let ranked = mode != "arena" && mode != "mayhem" && mode != "aram";
        let view = ranked.then(|| self.view(&self.key_for(patch, rank)));
        let base = self.base();
        let list = self.tierlist_at(mode, rank, patch, dd);
        let entries: Vec<&Value> = list["champs"].as_array()?.iter().filter(|c| c["key"].as_str().map(|k| k.eq_ignore_ascii_case(key)).unwrap_or(false)).collect();
        let (real_key, c): (String, Value) = match &view {
            Some(v) => {
                let k = v.key(key)?;
                let c = (*v.champ(&k)).clone();
                (k, c)
            }
            None => base.modes[mode]["champs"].as_object()?.iter().find(|(k, _)| k.eq_ignore_ascii_case(key)).map(|(k, c)| (k.clone(), c.clone()))?,
        };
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
            let mut o = json!({ "id": n, "name": it.as_ref().map(|i| i.name.clone()).unwrap_or_else(|| l!("Objet {n}", "Item {n}")), "g": e["g"], "pick": pct(f(&e["g"])), "wr": wr(e) });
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
            "mode": mode, "key": real_key, "champ": info.id, "name": info.name, "tags": info.tags, "patch": match &view { Some(v) => v["patch"].clone(), None => base.modes[mode]["patch"].clone() },
            "g": cg, "per_role": per_role, "entry": entry, "roles": roles_js,
        });
        if let Some(v) = &view {
            out["scope"] = v["scope"].clone();
        }

        if ranked {
            // runes
            let keys: Vec<Value> = sorted(&c["keys"]).iter().filter(|(k, _)| k != "0").take(4).map(|(k, e)| {
                let id: i64 = k.parse().unwrap_or(0);
                let r = dd.rune(id);
                json!({ "id": id, "name": r.map(|r| r.name).unwrap_or_else(|| format!("Rune {id}")), "pick": pct(f(&e["g"])), "wr": wr(e), "g": e["g"] })
            }).collect();
            let sec: Vec<Value> = sorted(&c["sec"]).iter().filter(|(k, _)| k != "0").take(3).map(|(k, e)| {
                let id: i64 = k.parse().unwrap_or(0);
                json!({ "id": id, "name": dd.rune(id).map(|r| r.name).unwrap_or_else(|| l!("Arbre {id}", "Tree {id}")), "pick": pct(f(&e["g"])), "wr": wr(e) })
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
            // bottes : palier 3 ajoute a son palier 2 (sinon les Jambieres du berzerker n'ont que les parties
            // finies avant l'amelioration)
            let from = self.item_from();
            let tg = |n: i64| dd.item(n).map(|i| (i.boots, i.gold));
            let fr = |n: i64| from.get(&n).cloned().unwrap_or_default();
            let mut bm: Vec<(i64, f64, f64)> = vec![];
            for (k, e) in c["items"].as_object().into_iter().flatten() {
                if let Some(b) = k.parse().ok().and_then(|n| boots_base(n, &tg, &fr)) {
                    match bm.iter_mut().find(|x| x.0 == b) { Some(x) => { x.1 += f(&e["g"]); x.2 += f(&e["w"]); } None => bm.push((b, f(&e["g"]), f(&e["w"]))) }
                }
            }
            bm.sort_by(|a, b| b.1.total_cmp(&a.1));
            let boots: Vec<Value> = bm.iter().filter(|x| x.1 >= cg * 0.02).take(3).map(|x| item_js(&x.0.to_string(), &json!({ "g": x.1 as i64, "w": x.2 as i64 }), json!({}))).collect();
            let mut core = vec![];
            for (k, e) in sorted(&c["items"]) {
                let n: i64 = k.parse().unwrap_or(0);
                let it = dd.item(n);
                if f(&e["g"]) < cg * 0.02 {
                    continue;
                }
                match it {
                    Some(_) if boots_base(n, &tg, &fr).is_some() => {}
                    Some(i) if i.boots => {}
                    Some(i) if i.complete && i.gold >= 2000 => { if core.len() < 8 { core.push(item_js(&k, &e, json!({}))); } }
                    None if !known => { if core.len() < 10 { core.push(item_js(&k, &e, json!({}))); } }
                    _ => {}
                }
            }
            // matchups : seulement les adversaires assez souvent rencontres. Chiffres de la paire = pair_in (les
            // memes que les pages counters et matchup), classes par borne basse et pas par winrate brut
            let v = view.as_ref().unwrap();
            let pr = (!erole.is_empty()).then_some(erole.as_str());
            let min_vs = MU_ROW_MIN;
            // adversaires classes a ce poste (tierlist de la vue) : pas de face-a-face hors poste
            let at_role = |k: &str| erole.is_empty() || list["champs"].as_array().map(|a| a.iter().any(|c| c["key"] == k && c["role"] == erole.as_str())).unwrap_or(false);
            let mut mu: Vec<Value> = v["champs"].as_object().into_iter().flatten().filter(|(k, _)| **k != real_key && at_role(k)).filter_map(|(k, _)| {
                let p = pair_in(v, &real_key, k, pr);
                let g = f(&p["g"]);
                (g >= min_vs).then(|| {
                    let o = dd.champ_by_id(k);
                    json!({ "champ": o.id, "key": k, "name": o.name, "g": g, "wr": p["wr"], "lb": p["lb"], "lbFoe": r1(wilson_lb(g - f(&p["w"]), g)) })
                })
            }).collect();
            mu.sort_by(|a, b| f(&b["lb"]).total_cmp(&f(&a["lb"])));
            let strong: Vec<Value> = mu.iter().filter(|x| f(&x["wr"]) > 50.0).take(6).cloned().collect();
            mu.sort_by(|a, b| f(&b["lbFoe"]).total_cmp(&f(&a["lbFoe"])));
            let weak: Vec<Value> = mu.iter().filter(|x| f(&x["wr"]) < 50.0).take(6).cloned().collect();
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
            // parties d'ou vient chaque tableau (runes, sorts, objets : detail du poste ; competences ; chronologies)
            out["n"] = json!({ "detail": cg, "skills": skg });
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
            // sous PATHS_MIN chemins avec trois objets finis, pas d'ordre d'achat (n.paths dit pourquoi)
            let paths: Vec<Value> = cv.iter().take(if n_paths >= PATHS_MIN { 3 } else { 0 }).map(|(k, e)| json!({ "items": ids_name(k), "pick": r1(e.0 / n_paths.max(1.0) * 100.0), "wr": r1(e.1 / e.0 * 100.0), "g": e.0 })).collect();
            out["start"] = json!(starts);
            out["lvl"] = json!(lvl);
            out["paths"] = json!(paths);
            out["n"]["start"] = json!(stg);
            out["n"]["lvl"] = json!(lvg);
            out["n"]["paths"] = json!(n_paths);
        } else {
            let arena = mode == "arena";
            let place = |e: &Value| r2(f(&e["pl"]) / f(&e["g"]).max(1.0));
            let top1 = |e: &Value| r1(f(&e["f"]) / f(&e["g"]).max(1.0) * 100.0);
            let min_a = (cg * 0.03).max(3.0);
            let mut augs: Vec<Value> = sorted(&c["aug"]).iter().filter(|(_, e)| f(&e["g"]) >= min_a).map(|(k, e)| {
                let a = &aug[k.as_str()];
                let en = crate::i18n::en().then(|| self.aug_name_en(k)).flatten();
                json!({ "id": k, "name": en.or_else(|| a["n"].as_str().map(String::from)).unwrap_or_else(|| format!("Augment {k}")), "rarity": a["r"], "g": e["g"], "pick": pct(f(&e["g"])),
                        "pl": place(e), "top1": top1(e), "wr": wr(e) })
            }).collect();
            if arena { augs.sort_by(|a, b| f(&a["pl"]).partial_cmp(&f(&b["pl"])).unwrap()); } else { augs.sort_by(|a, b| f(&b["wr"]).partial_cmp(&f(&a["wr"])).unwrap()); }
            // regles Riot : aucun resultat (winrate, place, top 1) pour les augments ni pour les objets d'Arena ;
            // meme prudence en ARAM Mayhem (mode a augments) : winrate des objets seulement en ARAM classique
            let strip = |mut v: Value, keep_wr: bool| { if let Some(o) = v.as_object_mut() { o.remove("pl"); o.remove("top1"); if !keep_wr { o.remove("wr"); } } v };
            let pop: Vec<Value> = { let mut p = augs.clone(); p.sort_by(|a, b| f(&b["g"]).partial_cmp(&f(&a["g"])).unwrap()); p.into_iter().take(10).map(|x| strip(x, false)).collect() };
            let items: Vec<Value> = sorted(&c["items"]).iter().filter(|(k, e)| f(&e["g"]) >= min_a && (arena || dd.item(k.parse().unwrap_or(0)).is_some_and(|i| if i.boots { i.gold > 500 } else { i.complete && i.gold >= 2000 }))).take(10).map(|(k, e)| strip(item_js(k, e, json!({ "boots": dd.item(k.parse().unwrap_or(0)).map(|i| i.boots).unwrap_or(false) })), mode == "aram")).collect();
            drop(augs);
            out["augments"] = json!({ "best": [], "popular": pop });
            out["items"] = json!({ "core": items, "boots": [] });
            out["stats"] = json!({ "pl": place(&c), "top1": top1(&c), "wr": wr(&c) });
        }
        Some(out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn band(m: f64, g: i64) -> Value {
        json!({ "matches": m, "champs": { "Ahri": { "g": g, "w": g / 2, "pos": { "MIDDLE": g }, "rb": { "MIDDLE": { "mu": { "Zed": { "g": g, "w": 1, "gd": [10, 20] } } } } } } })
    }
    fn file(buckets: Value, legacy: bool) -> String {
        let mut v = json!({ "patch": "16.24", "matches": 700, "patches": { "14.24": 5, "16.23": 300, "16.24": 20 }, "buckets": buckets, "seen": ["x"], "players": {} });
        if legacy {
            v["champs"] = json!({ "Ahri": { "g": 9, "w": 4, "mu": { "Zed": { "g": 3, "w": 1 } } } });
            v["legacy"] = json!({ "from": "14.24", "to": "16.24", "matches": 650 });
        }
        v.to_string()
    }
    fn pick(text: &str) -> (String, Option<String>) {
        let sh: Shell = serde_json::from_str(text).unwrap();
        let c = catalog(&sh);
        (c.default, c.thin)
    }

    #[test]
    fn fenetre_deux_patchs() {
        let text = file(json!({ "16.24": { "matches": 30, "bands": { "emerald_plus": band(20.0, 10) } }, "16.23": { "matches": 50, "bands": { "emerald_plus": band(40.0, 6) } } }), false);
        let sh: Shell = serde_json::from_str(&text).unwrap();
        let v = build_view(&sh, &catalog(&sh), "16.24+16.23|emerald_plus").unwrap();
        assert_eq!(v.meta["matches"], 60);
        assert_eq!(v.meta["scope"]["window"], true);
        assert_eq!(v.meta["scope"]["from"], "16.23");
        assert_eq!(v.meta["scope"]["patch"], "16.24");
        let a: Value = serde_json::from_str(v.full["Ahri"].get()).unwrap();
        assert_eq!(a["g"], 16);
        assert_eq!(a["rb"]["MIDDLE"]["mu"]["Zed"]["g"], 16);
        // un seul patch : inchange
        assert_eq!(build_view(&sh, &catalog(&sh), "16.24|emerald_plus").unwrap().meta["matches"], 20);
    }

    #[test]
    fn cote_objectifs_duree_par_vue() {
        let mut e = band(DEFAULT_MIN, 5);
        e["obj_n"] = json!(4000);
        e["side"] = json!([1900, 2100]);
        e["first"] = json!({ "blood": [4000, 2300], "baron": [2500, 2000] });
        e["dur"] = json!([0, 0, 100, 400, 900, 1100, 800, 400, 200, 60, 30, 8, 2]);
        let mut o = band(10.0, 3);
        o["obj_n"] = json!(1500);
        o["side"] = json!([700, 800]);
        o["first"] = json!({ "blood": [1500, 800] });
        o["dur"] = json!([0, 0, 50, 150, 300, 400, 300, 150, 100, 30, 15, 4, 1]);
        let text = file(json!({ "16.24": { "matches": 6000, "bands": { "emerald_plus": e, "other": o } } }), false);
        let sh: Shell = serde_json::from_str(&text).unwrap();
        let cat = catalog(&sh);
        // Emeraude+ seul : 4 000 parties, sous le seuil : rien
        assert!(build_view(&sh, &cat, "16.24|emerald_plus").unwrap()["global"].is_null());
        // tous rangs : 5 500 parties, les deux groupes additionnes
        let all = build_view(&sh, &cat, "16.24|all").unwrap();
        let g = &all["global"];
        assert_eq!((g["n"].as_f64(), g["side"][0].as_f64(), g["side"][1].as_f64()), (Some(5500.0), Some(2600.0), Some(2900.0)));
        assert_eq!((g["first"]["blood"]["g"].as_f64(), g["first"]["blood"]["w"].as_f64(), g["first"]["baron"]["w"].as_f64()), (Some(5500.0), Some(3100.0), Some(2000.0)));
        assert!(g["first"]["dragon"].is_null(), "objectif jamais compte : pas de ligne");
        assert_eq!(g["dur"].as_array().unwrap().iter().map(|x| x.as_f64().unwrap()).sum::<f64>(), 5500.0);
        // ancien stats.json, sans ces compteurs : rien
        let old = file(json!({ "16.24": { "matches": 50000, "bands": { "emerald_plus": band(DEFAULT_MIN, 5) } } }), false);
        let sh: Shell = serde_json::from_str(&old).unwrap();
        assert!(build_view(&sh, &catalog(&sh), "16.24|emerald_plus").unwrap()["global"].is_null());
    }

    #[test]
    fn vue_par_defaut() {
        let thin = json!({ "16.24": { "matches": 30, "bands": { "emerald_plus": band(20.0, 5), "other": band(10.0, 3) } } });
        // patch actuel trop jeune, ancien agregat present : l'agregat, en disant pourquoi
        assert_eq!(pick(&file(thin.clone(), true)), ("legacy".into(), Some("16.24".into())));
        // patch actuel au seuil
        let full = json!({ "16.24": { "matches": 50000, "bands": { "emerald_plus": band(DEFAULT_MIN, 5), "other": band(1.0, 3) } } });
        assert_eq!(pick(&file(full, true)), ("16.24|emerald_plus".into(), None));
        // patch precedent au seuil, actuel trop jeune
        let prev = json!({ "16.25": { "matches": 30, "bands": { "emerald_plus": band(20.0, 5) } }, "16.24": { "matches": 50000, "bands": { "emerald_plus": band(DEFAULT_MIN + 5.0, 5) } } });
        assert_eq!(pick(&file(prev, false)), ("16.24|emerald_plus".into(), Some("16.25".into())));
        // ni seuil ni agregat : le seau, avec son vrai nombre de parties
        assert_eq!(pick(&file(thin.clone(), false)).0, "16.24|emerald_plus");

        // vues : ancien agregat (cumule, tous rangs), tous rangs d'un patch = somme des deux groupes
        let text = file(thin, true);
        let sh: Shell = serde_json::from_str(&text).unwrap();
        let cat = catalog(&sh);
        let l = build_view(&sh, &cat, "legacy").unwrap();
        assert_eq!((l["matches"].as_i64(), l["scope"]["from"].as_str(), l["scope"]["thin"].as_str()), (Some(650), Some("14.24"), Some("16.24")));
        let all = build_view(&sh, &cat, "16.24|all").unwrap();
        assert_eq!(all["matches"], 30);
        assert_eq!(all["champs"]["Ahri"]["g"], 8);
        assert_eq!(all.champ("Ahri")["rb"]["MIDDLE"]["mu"]["Zed"]["gd"], json!([20, 40]));
        assert_eq!(all.key("ahri").as_deref(), Some("Ahri"));
        assert_eq!(all["scope"]["default"], false);
        assert!(build_view(&sh, &cat, "16.20|all").is_none());
    }

    /// une paire a les memes parties et le meme winrate sur la page build (champion_at), la page counters
    /// (matchup2_at, vu de chaque cote) et la page du matchup (matchup2_at), meme si les deux champions
    /// ont enregistre des nombres un peu differents
    #[test]
    fn une_seule_source_par_paire() {
        let names = ["Ahri", "Syndra", "Yasuo", "Zed"];
        let mut champs = Map::new();
        for (i, a) in names.iter().enumerate() {
            let mut vs = Map::new();
            for (j, b) in names.iter().enumerate().filter(|x| x.0 != i) {
                // volontairement pas symetrique : (i, j) et (j, i) different d'une partie
                vs.insert(b.to_string(), json!({ "g": 1200 + i * 7 + j, "w": 500 + i * 60 + j * 5 }));
            }
            champs.insert(a.to_string(), json!({ "g": 3000, "w": 1500, "pos": { "MIDDLE": 3000 }, "rw": { "MIDDLE": { "g": 3000, "w": 1500 } }, "vs": vs.clone(), "rb": { "MIDDLE": { "g": 3000, "w": 1500, "vs": vs } } }));
        }
        let buckets = json!({ "16.24": { "matches": 40000, "bands": { "emerald_plus": { "matches": DEFAULT_MIN, "champs": champs } } } });
        let dir = std::env::temp_dir().join(format!("atm-tier-test-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("stats.json"), file(buckets, false)).unwrap();
        let tier = Tier::new(dir.clone(), dir.clone());
        let dd = Dd::new(dir.clone());
        for (a, b) in [("Ahri", "Zed"), ("Zed", "Syndra"), ("Yasuo", "Ahri")] {
            let p = tier.pair_at(a, b, Some("MIDDLE"), None, None);
            let back = tier.pair_at(b, a, Some("MIDDLE"), None, None);
            let page = tier.matchup2_at(a, b, Some("MIDDLE"), None, None, &dd);
            let build = tier.champion_at(a, "ranked", Some("MIDDLE"), None, None, &dd).unwrap();
            let row = build["matchups"]["strong"].as_array().unwrap().iter().chain(build["matchups"]["weak"].as_array().unwrap()).find(|x| x["key"] == b).cloned().unwrap();
            assert_eq!((p["g"].clone(), p["wr"].clone()), (page["g"].clone(), page["wr"].clone()), "{a}-{b} page matchup");
            assert_eq!((p["g"].clone(), p["wr"].clone()), (row["g"].clone(), row["wr"].clone()), "{a}-{b} page build");
            assert_eq!(back["g"], p["g"], "{a}-{b} page counters de {b}");
            assert_eq!(f(&back["w"]) + f(&p["w"]), f(&p["g"]));
        }
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn numero_officiel_du_patch() {
        assert_eq!(patch_label("16.24"), "26.24");
        assert_eq!(patch_label("14.24"), "24.24");
        assert_eq!(patch_label("15.1"), "25.1");
        assert_eq!(patch_label("16.24.1"), "26.24.1");
        // deja officiel, ou pas un patch : inchange
        assert_eq!(patch_label("25.14"), "25.14");
        assert_eq!(patch_label(""), "");
        assert_eq!(patch_label("cumul"), "cumul");
    }

    #[test]
    fn bottes_de_palier_3() {
        // 1001 Bottes (300), 3006 Jambieres du berzerker (Boots), 3172 Jambieres de metal (sans etiquette Boots),
        // 3175 (Boots, vient de 3020), 3031 Lame d'infini
        let tg = |n: i64| match n { 1001 => Some((true, 300)), 3006 | 3020 => Some((true, 1100)), 3175 => Some((true, 1100)), 3172 => Some((false, 1100)), 1042 | 1038 => Some((false, 300)), 3031 => Some((false, 3450)), _ => None };
        let fr = |n: i64| match n { 3006 => vec![1001, 1042], 3020 => vec![1001], 3172 => vec![3006], 3175 => vec![3020], 3031 => vec![1038], _ => vec![] };
        assert_eq!(boots_base(3172, &tg, &fr), Some(3006));
        assert_eq!(boots_base(3006, &tg, &fr), Some(3006));
        assert_eq!(boots_base(3175, &tg, &fr), Some(3020));
        assert_eq!(boots_base(1001, &tg, &fr), None);
        assert_eq!(boots_base(3031, &tg, &fr), None);
    }

    #[test]
    fn face_a_face_par_poste() {
        let c = json!({ "mu": { "Zed": { "g": 3, "w": 1 } }, "rb": { "MIDDLE": { "mu": { "Zed": { "g": 5, "w": 2 } } }, "TOP": { "mu": { "Zed": { "g": 1, "w": 1 } } } } });
        assert_eq!(mu_of(&c, "Zed", Some("MIDDLE"))["g"], 5);
        // tous postes : ancien format + chaque poste
        assert_eq!(mu_of(&c, "Zed", None)["g"], 9);
        // poste inconnu : ancien format seul
        assert_eq!(mu_of(&c, "Zed", Some("JUNGLE"))["g"], 3);
        assert!(mu_of(&c, "Jax", None).is_null());
    }
}

/// Champs gardes pour l'appli (voir Tier::app_pack) ; une entree « { g, w } » sous `min` parties n'est jamais lue par l'overlay
fn pack_wg(m: &Value, min: f64) -> Value {
    Value::Object(m.as_object().map(|o| o.iter().filter(|(_, e)| f(&e["g"]) >= min).map(|(k, e)| (k.clone(), json!({ "g": n(&e["g"]), "w": n(&e["w"]) }))).collect()).unwrap_or_default())
}
fn n(v: &Value) -> Value {
    json!(f(v) as i64)
}
fn pack_build(c: &Value) -> Map<String, Value> {
    let mut o = Map::new();
    o.insert("g".into(), n(&c["g"]));
    o.insert("w".into(), n(&c["w"]));
    for k in ["items", "keys", "sec", "spells", "rp"] {
        o.insert(k.into(), pack_wg(&c[k], 3.0));
    }
    o.insert("skills".into(), pack_wg(&c["skills"], 1.0));
    o
}
fn pack_of(db: &View, modes: &Value) -> Value {
    let mut champs = Map::new();
    for k in db.full.keys() {
        let c = db.parse(k);
        let mut o = pack_build(&c);
        o.insert("vs".into(), pack_wg(&c["vs"], 3.0));
        o.insert("rw".into(), pack_wg(&c["rw"], 1.0));
        o.insert("pos".into(), Value::Object(c["pos"].as_object().map(|p| p.iter().map(|(k, x)| (k.clone(), n(x))).collect()).unwrap_or_default()));
        let rb: Map<String, Value> = c["rb"].as_object().map(|r| r.iter().filter(|(_, b)| f(&b["g"]) >= 100.0).map(|(role, b)| (role.clone(), Value::Object(pack_build(b)))).collect()).unwrap_or_default();
        o.insert("rb".into(), Value::Object(rb));
        champs.insert(k.clone(), Value::Object(o));
    }
    let counts = |m: &Value| -> Value { Value::Object(m.as_object().map(|o| o.iter().map(|(k, e)| (k.clone(), json!({ "g": n(&e["g"]) }))).collect()).unwrap_or_default()) };
    let modes: Map<String, Value> = modes
        .as_object()
        .map(|o| {
            o.iter()
                .map(|(name, m)| {
                    let cs: Map<String, Value> = m["champs"].as_object().map(|c| c.iter().map(|(k, x)| (k.clone(), json!({ "g": n(&x["g"]), "w": n(&x["w"]), "pl": n(&x["pl"]), "f": n(&x["f"]), "aug": counts(&x["aug"]), "items": counts(&x["items"]) }))).collect()).unwrap_or_default();
                    (name.clone(), json!({ "patch": m["patch"].as_str().unwrap_or(""), "matches": n(&m["matches"]), "champs": cs }))
                })
                .collect()
        })
        .unwrap_or_default();
    json!({ "patch": db["patch"].as_str().unwrap_or(""), "matches": n(&db["matches"]), "champs": champs, "modes": modes })
}
