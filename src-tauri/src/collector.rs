// Collecte de parties classees de haut rang via l'API Riot et calcul de statistiques locales :
// builds (objets), runes, sorts d'invocateur, ordre des competences et matchups par champion.
// Tout est stocke dans donnees/stats.json : un seau par patch (les KEEP_PATCHES derniers) et par groupe de rangs
// (Emeraude et plus / le reste). Les patchs plus anciens ne gardent que leur nombre de parties (`patches`).
// Collecte en parallele dans 4 grandes regions (la limite de la cle Riot compte par region), tous les rangs.
use crate::riot::Riot;
use crate::util::*;
use indexmap::{IndexMap, IndexSet};
use rand::seq::SliceRandom;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::{HashSet, VecDeque};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter};

fn pnum(p: &str) -> i64 {
    let mut it = p.split('.').map(|x| x.parse::<i64>().unwrap_or(0));
    let a = it.next().unwrap_or(0);
    let b = it.next().unwrap_or(0);
    a * 100 + b
}
fn patch_of(v: &str) -> String {
    v.split('.').take(2).collect::<Vec<_>>().join(".")
}
fn newer(a: &str, b: &str) -> bool {
    pnum(a) > pnum(b)
}
fn arena_q(q: i64) -> Option<&'static str> {
    match q {
        1700 => Some("arena"),
        2400 => Some("mayhem"),
        450 => Some("aram"),
        _ => None,
    }
}
fn pct(a: i64, b: i64) -> f64 {
    ((a as f64 / b as f64) * 100.0).round()
}
fn site_busy() -> bool {
    let t: u64 = std::fs::read_to_string(crate::util::path("site-busy")).ok().and_then(|s| s.trim().parse().ok()).unwrap_or(0);
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
    t > 0 && now.saturating_sub(t) < 90
}
async fn sleep(ms: u64) {
    tokio::time::sleep(Duration::from_millis(ms)).await
}

#[derive(Serialize, Deserialize, Clone, Default)]
#[serde(default)]
pub struct Wg {
    pub g: i64,
    pub w: i64,
}
#[derive(Serialize, Deserialize, Clone, Default)]
#[serde(default)]
pub struct Champ {
    pub g: i64,
    pub w: i64,
    pub items: IndexMap<String, Wg>,
    pub keys: IndexMap<String, Wg>,
    pub sec: IndexMap<String, Wg>,
    pub spells: IndexMap<String, Wg>,
    pub pos: IndexMap<String, i64>,
    pub vs: IndexMap<String, Wg>,
    pub skills: IndexMap<String, Wg>,
    /// victoires par poste (TOP, JUNGLE...) : winrate par role pour la tierlist du site
    pub rw: IndexMap<String, Wg>,
    /// pages de runes completes : "primaire:4 runes|secondaire:2 runes|3 fragments"
    pub rp: IndexMap<String, Wg>,
    /// OTP seulement : champions allies et ennemis (toute l'equipe adverse) de leurs parties
    #[serde(skip_serializing_if = "IndexMap::is_empty")]
    pub with: IndexMap<String, Wg>,
    #[serde(skip_serializing_if = "IndexMap::is_empty")]
    pub foes: IndexMap<String, Wg>,
    /// face-a-face contre chaque adversaire de voie : build et deroule de la phase de lane
    #[serde(skip_serializing_if = "IndexMap::is_empty")]
    pub mu: IndexMap<String, Mu>,
    /// build par poste (Pantheon support et Pantheon top ne se jouent pas pareil)
    #[serde(skip_serializing_if = "IndexMap::is_empty")]
    pub rb: IndexMap<String, RoleB>,
}
/// Parties d'un groupe de rangs dans un patch
#[derive(Serialize, Deserialize, Clone, Default)]
#[serde(default)]
pub struct Band {
    pub matches: i64,
    pub champs: IndexMap<String, Champ>,
    /// parties comptees avec les champs ci-dessous (ils commencent a zero le jour ou ils sont apparus)
    pub obj_n: i64,
    /// victoires par cote : [bleu, rouge]
    pub side: [i64; 2],
    /// premier objectif (blood, tower, dragon, herald, grubs, baron, inhib) : [parties ou il a ete pris, gagnees par l'equipe qui l'a pris]
    pub first: IndexMap<String, [i64; 2]>,
    /// duree des parties : tranches de 5 min, de 0-5 a 60 et plus (13 cases)
    pub dur: [i64; 13],
}
/// objectifs de info.teams[].objectives (match-v5) et leur cle dans Band.first
const FIRST_OBJ: [(&str, &str); 7] = [("champion", "blood"), ("tower", "tower"), ("dragon", "dragon"), ("riftHerald", "herald"), ("horde", "grubs"), ("baron", "baron"), ("inhibitor", "inhib")];
/// Cote gagnant, premiers objectifs et duree d'une partie classee. Sans les deux equipes et leurs objectifs : rien.
fn team_stats(band: &mut Band, info: &Value) {
    let teams = arr(&info["teams"]);
    if teams.len() != 2 || teams.iter().any(|t| !t["objectives"].is_object()) {
        return;
    }
    band.obj_n += 1;
    for t in teams {
        let win = vb(t, "win");
        if win {
            band.side[if vi(t, "teamId") == 200 { 1 } else { 0 }] += 1;
        }
        for (k, key) in FIRST_OBJ {
            if t["objectives"][k]["first"].as_bool() == Some(true) {
                let e = band.first.entry(key.to_string()).or_default();
                e[0] += 1;
                e[1] += win as i64;
            }
        }
    }
    let i = ((vf(info, "gameDuration") / 300.0) as usize).min(12);
    band.dur[i] += 1;
}
/// Un patch : parties par rang, victoires par champion et par rang, bannissements, et le detail par groupe de rangs
/// (cles de `bands` : atm_site::tier::E_PLUS et OTHER)
#[derive(Serialize, Deserialize, Clone, Default)]
#[serde(default)]
pub struct Bucket {
    pub matches: i64,
    pub ranks: IndexMap<String, i64>,
    pub tiers: IndexMap<String, IndexMap<String, Wg>>,
    pub bans: IndexMap<String, i64>,
    pub bans_n: i64,
    pub bands: IndexMap<String, Band>,
    /// banrate jour par jour (les BAN_DAYS derniers jours du patch)
    #[serde(skip_serializing_if = "IndexMap::is_empty")]
    pub ban_days: IndexMap<String, BanDay>,
}
/// Ancien agregat (`champs`, `tiers`) fige au passage aux seaux par patch : patchs couverts et parties.
/// Vide des qu'un seau atteint le seuil de la vue par defaut (le site ne s'en sert plus).
#[derive(Serialize, Deserialize, Clone, Default)]
#[serde(default)]
pub struct Legacy {
    pub from: String,
    pub to: String,
    pub matches: i64,
    pub ranks: IndexMap<String, i64>,
}
/// patchs gardes en detail ; un patch plus ancien n'est plus compte que dans `patches`
pub const KEEP_PATCHES: usize = 3;
/// Build d'un champion a un poste donne
#[derive(Serialize, Deserialize, Clone, Default)]
#[serde(default)]
pub struct RoleB {
    pub g: i64,
    pub w: i64,
    pub items: IndexMap<String, Wg>,
    pub keys: IndexMap<String, Wg>,
    pub sec: IndexMap<String, Wg>,
    pub spells: IndexMap<String, Wg>,
    pub skills: IndexMap<String, Wg>,
    pub rp: IndexMap<String, Wg>,
    pub vs: IndexMap<String, Wg>,
    /// objets de depart (tries, "1055-2003")
    pub start: IndexMap<String, Wg>,
    /// montee des sorts sur les 11 premiers niveaux ("QEWQQRQEQER")
    pub lvl: IndexMap<String, Wg>,
    /// ordre d'achat des dernieres parties : "1|3074,3047,3078,..." (1 = victoire), 200 au plus
    pub paths: Vec<String>,
    /// face-a-face de voie a ce poste (l'ancien `Champ::mu` melangeait les postes)
    #[serde(skip_serializing_if = "IndexMap::is_empty")]
    pub mu: IndexMap<String, Mu>,
    /// chiffres moyens de la partie (sommes) ; vides pour les parties lues avant cet ajout
    #[serde(skip_serializing_if = "Perf::is_empty")]
    pub perf: Perf,
    /// objets finis par rang d'achat : slots[0] = 1er objet de l'inventaire final achete, jusqu'au 5e
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub slots: Vec<IndexMap<String, Wg>>,
    /// parties ou l'equipe a pris l'ame du dragon (4 dragons) : parties, victoires
    #[serde(skip_serializing_if = "Wg::is_empty")]
    pub soul: Wg,
    /// winrate par duree : moins de 20 min, 20-25, 25-30, 30-35, 35-40, 40 et plus ([parties, victoires])
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub dur: Vec<[i64; 2]>,
}
/// Sommes des chiffres de partie d'un champion a un poste ; moyenne = somme / n (ou / tn pour la chronologie),
/// « par minute » = somme / (secs / 60)
#[derive(Serialize, Deserialize, Clone, Default)]
#[serde(default)]
pub struct Perf {
    pub n: i64,
    pub secs: i64,
    pub k: i64,
    pub d: i64,
    pub a: i64,
    /// kills en solo (challenges.soloKills)
    pub solo: i64,
    /// sommes des parts (0 a 1) : participation aux kills, part des degats de l'equipe
    pub kp: f64,
    pub tdp: f64,
    /// degats aux champions, degats subis, sbires et monstres, or, score de vision, balises de controle achetees
    pub dmg: i64,
    pub taken: i64,
    pub cs: i64,
    pub gold: i64,
    pub vision: i64,
    pub cw: i64,
    /// avec chronologie (tn parties) : CS, or et XP a 15 min ; premier au niveau 2 contre l'adversaire de voie
    pub tn: i64,
    pub cs15: i64,
    pub gold15: i64,
    pub xp15: i64,
    pub lvl2: i64,
    pub lvl2n: i64,
}
impl Perf {
    fn is_empty(&self) -> bool {
        self.n == 0 && self.tn == 0
    }
}
impl Wg {
    fn is_empty(&self) -> bool {
        self.g == 0
    }
}
/// Bannissements d'un jour (jour = horodatage unix / 86 400) : parties comptees et bans par champion
#[derive(Serialize, Deserialize, Clone, Default)]
#[serde(default)]
pub struct BanDay {
    pub n: i64,
    pub c: IndexMap<String, i64>,
}
/// jours de bannissements gardes par patch
const BAN_DAYS: usize = 30;
/// Face-a-face contre un adversaire de voie
#[derive(Serialize, Deserialize, Clone, Default)]
#[serde(default)]
pub struct Mu {
    pub g: i64,
    pub w: i64,
    pub keys: IndexMap<String, Wg>,
    pub items: IndexMap<String, Wg>,
    /// avec chronologie : depart, ordre des competences, ecart d'or / de niveaux a 5-10-15-20-25 min, duels par niveau
    pub start: IndexMap<String, Wg>,
    pub skills: IndexMap<String, Wg>,
    pub n: i64,
    pub gd: Vec<i64>,
    pub xd: Vec<i64>,
    pub gn: Vec<i64>,
    /// duels gagnes / perdus selon ton niveau : 1-2, 3-5, 6-8, 9-10, 11-13, 14-18
    pub kw: Vec<i64>,
    pub kl: Vec<i64>,
    /// premier kill du face-a-face : gagne / parties ou il y en a eu un
    pub fb: i64,
    pub fbn: i64,
}
#[derive(Serialize, Deserialize, Clone, Default)]
#[serde(default)]
pub struct Player {
    pub n: String,
    pub t: String,
    pub g: i64,
    pub w: i64,
    pub c: IndexMap<String, i64>,
}
#[derive(Serialize, Deserialize, Clone, Default)]
#[serde(default)]
pub struct LadderE {
    pub puuid: String,
    pub lp: i64,
    pub w: i64,
    pub l: i64,
    pub tier: String,
}
#[derive(Serialize, Deserialize, Clone, Default)]
#[serde(default)]
pub struct Ms {
    pub g: i64,
    pub pl: i64,
    pub f: i64,
    pub w: i64,
}
#[derive(Serialize, Deserialize, Clone, Default)]
#[serde(default)]
pub struct ModeChamp {
    pub g: i64,
    pub pl: i64,
    pub f: i64,
    pub w: i64,
    pub aug: IndexMap<String, Ms>,
    pub items: IndexMap<String, Ms>,
}
#[derive(Serialize, Deserialize, Clone, Default)]
#[serde(default)]
pub struct Mode {
    pub patch: String,
    pub matches: i64,
    pub champs: IndexMap<String, ModeChamp>,
    pub pu: Vec<String>,
}
/// Joueur « OTP » (liste des meilleurs one-tricks EUW de LegendsTracker, relue une fois par jour)
#[derive(Serialize, Deserialize, Clone, Default)]
#[serde(default)]
pub struct Otp {
    pub n: String,
    pub t: String,
    pub champ: String,
    pub tier: String,
    pub lp: i64,
    pub g: i64,
    pub wr: i64,
    pub share: i64,
    pub badge: String,
    pub puuid: String,
    /// derniere lecture de ses parties (secondes unix)
    pub at: i64,
    /// serveur (euw1, kr, na1...) et origine : « lt » (LegendsTracker) ou « video » (Challenger Replays)
    pub reg: String,
    pub src: String,
}
/// Une partie d'OTP sur son champion (affichee sur la page du champion)
#[derive(Serialize, Deserialize, Clone, Default)]
#[serde(default)]
pub struct OtpGame {
    pub id: String,
    pub n: String,
    pub t: String,
    pub tier: String,
    pub win: bool,
    pub k: i64,
    pub d: i64,
    pub a: i64,
    pub cs: i64,
    pub items: Vec<i64>,
    pub key: i64,
    pub sec: i64,
    pub spells: Vec<i64>,
    pub skills: String,
    pub vs: String,
    pub pos: String,
    pub at: i64,
    pub dur: i64,
    pub reg: String,
    pub allies: Vec<String>,
    pub foes: Vec<String>,
    pub start: Vec<i64>,
    pub order: Vec<i64>,
    /// minute de chaque objet de `order` (-1 : inconnue) ; vide pour les parties lues avant cet ajout
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub order_t: Vec<i64>,
    /// page de runes complete (forme de Champ.rp) ; vide pour les parties lues avant cet ajout
    #[serde(skip_serializing_if = "String::is_empty")]
    pub rp: String,
    pub dmg: i64,
    pub gold: i64,
    pub vision: i64,
}
#[derive(Serialize, Deserialize, Clone, Default)]
#[serde(default)]
pub struct Db {
    pub patch: String,
    pub matches: i64,
    pub champs: IndexMap<String, Champ>,
    pub players: IndexMap<String, Player>,
    pub seen: Vec<String>,
    pub ladder: Vec<LadderE>,
    pub modes: IndexMap<String, Mode>,
    /// parties par patch, par region et par rang (le rang du joueur qui a mene a la partie)
    pub patches: IndexMap<String, i64>,
    pub regions: IndexMap<String, i64>,
    pub ranks: IndexMap<String, i64>,
    /// victoires par champion et par rang (tierlist par rang)
    pub tiers: IndexMap<String, IndexMap<String, Wg>>,
    /// OTP : liste des joueurs, builds tires uniquement de leurs parties sur leur champion, dernieres parties
    pub otp_at: i64,
    pub otps: Vec<Otp>,
    pub otp: IndexMap<String, Champ>,
    pub otp_games: IndexMap<String, Vec<OtpGame>>,
    pub otp_seen: Vec<String>,
    /// bannissements par numero de champion, et nombre de parties classees comptees depuis
    pub bans: IndexMap<String, i64>,
    pub bans_n: i64,
    /// detail par patch (les KEEP_PATCHES derniers) et par groupe de rangs
    pub buckets: IndexMap<String, Bucket>,
    /// `champs` / `tiers` ci-dessus : ancien agregat fige (voir Legacy)
    pub legacy: Legacy,
    /// debut de chaque patch recent (horodatage unix de la premiere partie classee vue sur ce patch)
    pub patch_start: IndexMap<String, i64>,
}

/// Debut de la fenetre de collecte classee : le debut du patch precedent (on ne lit que les 2 derniers patchs).
/// Patch precedent jamais vu : debut du patch actuel moins 14 jours (un patch dure 2 semaines). Rien vu : None.
fn window_start(starts: &IndexMap<String, i64>) -> Option<i64> {
    let mut v: Vec<(&String, &i64)> = starts.iter().collect();
    v.sort_by_key(|x| -pnum(x.0));
    match v.as_slice() {
        [] => None,
        [(_, cur)] => Some(**cur - 14 * 86400),
        [_, (_, prev), ..] => Some(**prev),
    }
}
/// Note le debut du patch d'une partie (premiere partie vue) ; garde les 4 derniers patchs
fn note_patch_start(starts: &mut IndexMap<String, i64>, patch: &str, at: i64) {
    if at <= 0 {
        return;
    }
    let e = starts.entry(patch.to_string()).or_insert(at);
    *e = (*e).min(at);
    while starts.len() > 4 {
        let old = starts.keys().min_by_key(|k| pnum(k)).cloned().unwrap_or_default();
        starts.shift_remove(&old);
    }
}

/// Patchs en seau, du plus recent au plus ancien, avec leurs parties Emeraude et plus
pub fn view_list(db: &Db) -> Vec<(String, f64)> {
    let mut v: Vec<(String, f64)> = db.buckets.iter().map(|(p, b)| (p.clone(), b.bands.get(atm_site::tier::E_PLUS).map(|x| x.matches).unwrap_or(0) as f64)).collect();
    v.sort_by_key(|x| -pnum(&x.0));
    v
}
/// Fige l'ancien agregat au premier lancement de la version a seaux
fn migrate(db: &mut Db) {
    if db.legacy.matches == 0 && !db.champs.is_empty() {
        let from = db.patches.keys().min_by_key(|p| pnum(p)).cloned().unwrap_or_default();
        db.legacy = Legacy { from, to: db.patch.clone(), matches: db.matches, ranks: db.ranks.clone() };
        log(&format!("Stats : agregat {} a {} fige ({} parties), collecte par patch a partir de maintenant.", db.legacy.from, db.legacy.to, db.matches));
    }
}
/// ATMapp (lecture seule) : le draft et le resume de partie lisent `champs` ; on y met la vue par defaut
/// (Emeraude et plus du patch choisi) et on ne garde pas le reste en memoire.
fn slim(db: &mut Db) {
    let list = view_list(db);
    let pick = atm_site::tier::default_patch(&list).or_else(|| if db.champs.is_empty() { list.iter().max_by(|a, b| a.1.total_cmp(&b.1)).map(|x| x.0.clone()) } else { None });
    if let Some(band) = pick.and_then(|p| db.buckets.get_mut(&p)).and_then(|b| b.bands.swap_remove(atm_site::tier::E_PLUS)) {
        db.champs = band.champs;
    }
    db.buckets.clear();
    db.seen.clear();
    db.otp_seen.clear();
}
/// Seau du patch (cree au besoin) ; None si le patch est plus ancien que les KEEP_PATCHES gardes
fn bucket<'a>(db: &'a mut Db, patch: &str) -> Option<&'a mut Bucket> {
    if !db.buckets.contains_key(patch) {
        if db.buckets.len() >= KEEP_PATCHES && db.buckets.keys().all(|k| pnum(k) > pnum(patch)) {
            return None;
        }
        db.buckets.insert(patch.to_string(), Bucket::default());
        while db.buckets.len() > KEEP_PATCHES {
            let old = db.buckets.keys().min_by_key(|k| pnum(k)).cloned().unwrap_or_default();
            db.buckets.shift_remove(&old);
            log(&format!("Stats : detail du patch {old} retire (il reste compte dans les parties par patch)."));
        }
    }
    db.buckets.get_mut(patch)
}
/// Champions du groupe de rangs d'une partie, dans le seau de son patch
fn band_champs<'a>(db: &'a mut Db, info: &Value, tier: &str) -> Option<&'a mut IndexMap<String, Champ>> {
    let patch = patch_of(vs(info, "gameVersion"));
    let band = if atm_site::tier::emerald_plus(tier) { atm_site::tier::E_PLUS } else { atm_site::tier::OTHER };
    db.buckets.get_mut(&patch)?.bands.get_mut(band).map(|b| &mut b.champs)
}

/// Les 4 grandes regions de l'API (chacune a sa propre limite de requetes) : serveur de depart et routage
const ZONES: [(&str, &str); 4] = [("euw1", "europe"), ("na1", "americas"), ("kr", "asia"), ("vn2", "sea")];
const TIERS: [&str; 7] = ["DIAMOND", "EMERALD", "PLATINUM", "GOLD", "SILVER", "BRONZE", "IRON"];
const DIVS: [&str; 4] = ["I", "II", "III", "IV"];

/// ATMapp : statistiques en lecture seule (relues quand Collector les met a jour). Collector : collecte et ecrit.
pub static READONLY: AtomicBool = AtomicBool::new(false);

/// Collector en marche ? (il touche donnees/collector-alive toutes les 10 s)
pub fn collector_alive() -> bool {
    std::fs::metadata(path("collector-alive"))
        .and_then(|m| m.modified())
        .ok()
        .and_then(|t| t.elapsed().ok())
        .map(|e| e.as_secs() < 40)
        .unwrap_or(false)
}

#[derive(Clone, Copy, PartialEq)]
enum Cat {
    Ranked,
    Arena,
}

struct CS {
    db: Db,
    seen: IndexSet<String>,
    aq: VecDeque<String>,
    cnt_ranked: f64,
    cnt_arena: f64, // requetes par categorie : 80 % parties classees, 20 % Arena / Mayhem
    cat: Cat,
    seed_q: VecDeque<(String, i64)>,
    seeded: HashSet<String>,
    apend: VecDeque<String>,
    queues: Vec<VecDeque<(String, String)>>,
    zones: Vec<(String, String)>,
    dirty: bool,
    timeline: u64,
    otp_seen: IndexSet<String>,
    /// regions ou des OTP / joueurs des videos attendent : la collecte generale n'y prend que 20 % des requetes
    otp_hosts: HashSet<String>,
    ticks: Vec<u32>,
}

pub struct Collector {
    riot: Arc<Riot>,
    app: AppHandle,
    file: PathBuf,
    st: Mutex<CS>,
    paused_until: Mutex<Instant>,
    stopped: AtomicBool,
}

pub fn load_db(file: &PathBuf) -> Db {
    let Ok(s) = std::fs::read_to_string(file) else { return Db::default() };
    match serde_json::from_str::<Db>(&s) {
        Ok(db) => db,
        Err(e) => {
            // ne jamais ecraser des statistiques qu'on n'a pas su lire : copie de securite
            let bak = file.with_extension("json.bak");
            let _ = std::fs::copy(file, &bak);
            log(&format!("Stats : lecture impossible ({e}), copie gardee dans {}", bak.display()));
            Db::default()
        }
    }
}

impl Collector {
    pub fn new(riot: Arc<Riot>, app: AppHandle) -> Arc<Self> {
        let file = path("stats.json");
        let mut db = load_db(&file);
        if READONLY.load(Ordering::Relaxed) {
            slim(&mut db);
        } else {
            migrate(&mut db);
        }
        let seen: IndexSet<String> = db.seen.iter().cloned().collect();
        let otp_seen: IndexSet<String> = db.otp_seen.iter().cloned().collect();
        Arc::new(Collector {
            riot,
            app,
            file,
            st: Mutex::new(CS {
                db,
                seen,
                aq: VecDeque::new(),
                cnt_ranked: 0.0,
                cnt_arena: 0.0,
                cat: Cat::Ranked,
                seed_q: VecDeque::new(),
                seeded: HashSet::new(),
                apend: VecDeque::new(),
                queues: vec![VecDeque::new(); 4],
                zones: vec![],
                dirty: false,
                timeline: 0,
                otp_seen,
                otp_hosts: HashSet::new(),
                ticks: vec![0; 8],
            }),
            paused_until: Mutex::new(Instant::now()),
            stopped: AtomicBool::new(false),
        })
    }

    pub fn start(self: &Arc<Self>) {
        if READONLY.load(Ordering::Relaxed) {
            // ATMapp : on relit stats.json quand Collector l'a enregistre (toutes les 60 s au plus)
            let me = self.clone();
            tauri::async_runtime::spawn(async move {
                let mtime = |f: &PathBuf| std::fs::metadata(f).and_then(|m| m.modified()).ok();
                let mut last = mtime(&me.file);
                loop {
                    sleep(60000).await;
                    let now = mtime(&me.file);
                    if now.is_some() && now != last {
                        last = now;
                        let mut db = load_db(&me.file);
                        slim(&mut db);
                        if db.matches > 0 || !db.champs.is_empty() {
                            let mut st = me.st.lock().unwrap();
                            st.seen = db.seen.iter().cloned().collect();
                            st.db = db;
                            st.dirty = false;
                        }
                        me.emit();
                    }
                }
            });
            let me = self.clone();
            tauri::async_runtime::spawn(async move {
                loop {
                    sleep(10000).await;
                    me.emit();
                }
            });
            return;
        }
        // Collector : signal « en marche » pour ATMapp
        tauri::async_runtime::spawn(async move {
            loop {
                let _ = std::fs::write(path("collector-alive"), "1");
                sleep(10000).await;
            }
        });
        // une collecte par grande region ; ta region garde ton serveur (ex. euw1 pour l'Europe)
        let mine = self.riot.platform_id();
        let zones: Vec<(String, String)> = ZONES
            .iter()
            .map(|(p, r)| {
                if crate::riot::regional(&mine) == *r {
                    (mine.clone(), r.to_string())
                } else {
                    (p.to_string(), r.to_string())
                }
            })
            .collect();
        {
            let mut st = self.st.lock().unwrap();
            st.queues = vec![VecDeque::new(); zones.len()];
            st.zones = zones.clone();
        }
        for w in 0..zones.len() {
            let me = self.clone();
            tauri::async_runtime::spawn(async move {
                sleep(w as u64 * 700).await;
                while !me.stopped.load(Ordering::SeqCst) {
                    me.step(w).await;
                    sleep(50).await;
                }
            });
        }
        // OTP : les meilleurs one-tricks EUW (liste LegendsTracker) et leurs parties via ta cle Riot
        for (k, host) in ["europe", "americas", "asia", "sea"].into_iter().enumerate() {
            let me = self.clone();
            tauri::async_runtime::spawn(async move {
                sleep(15000 + k as u64 * 5000).await;
                while !me.stopped.load(Ordering::SeqCst) {
                    if me.riot.has_key() && !me.paused() {
                        me.otp_round(host).await;
                    }
                    // OTP au ralenti : quelques joueurs toutes les 10 minutes, la cle va a la collecte generale
                    sleep(600_000).await;
                }
            });
        }
        let me = self.clone();
        tauri::async_runtime::spawn(async move {
            loop {
                sleep(30000).await;
                me.save();
            }
        });
        let me = self.clone();
        tauri::async_runtime::spawn(async move {
            loop {
                sleep(4000).await; // le compteur du haut se met a jour toutes les 4 s
                me.emit();
            }
        });
    }
    pub fn stop(&self) {
        self.stopped.store(true, Ordering::SeqCst);
        self.save();
    }

    fn paused(&self) -> bool {
        Instant::now() < *self.paused_until.lock().unwrap()
    }
    pub fn status(&self) -> Value {
        let st = self.st.lock().unwrap();
        let modes: serde_json::Map<String, Value> = st.db.modes.iter().map(|(k, m)| (k.clone(), json!(m.matches))).collect();
        json!({ "matches": st.db.matches, "patch": st.db.patch, "modes": modes, "active": if READONLY.load(Ordering::Relaxed) { collector_alive() } else { self.riot.has_key() && !self.paused() }, "collector": collector_alive() })
    }
    fn emit(&self) {
        let _ = self.app.emit("collect", self.status());
    }

    pub fn save(&self) {
        if READONLY.load(Ordering::Relaxed) {
            return; // seul Collector ecrit stats.json
        }
        let data = {
            let mut st = self.st.lock().unwrap();
            if !st.dirty {
                return;
            }
            let n = st.seen.len();
            st.db.seen = st.seen.iter().skip(n.saturating_sub(400000)).cloned().collect();
            let n2 = st.otp_seen.len();
            st.db.otp_seen = st.otp_seen.iter().skip(n2.saturating_sub(100000)).cloned().collect();
            let np = st.db.players.len();
            if np > 20000 {
                st.db.players.drain(..np - 20000);
            }
            // pages de runes : on oublie les pages vues une seule fois quand il y en a trop
            for c in st.db.champs.values_mut() {
                if c.rp.len() > 60 {
                    c.rp.retain(|_, e| e.g >= 2);
                }
                prune_mu(c);
            }
            for c in st.db.otp.values_mut() {
                prune_mu(c);
            }
            for b in st.db.buckets.values_mut() {
                for c in b.bands.values_mut().flat_map(|x| x.champs.values_mut()) {
                    if c.rp.len() > 60 {
                        c.rp.retain(|_, e| e.g >= 2);
                    }
                    prune_mu(c);
                }
            }
            // un seau a atteint le seuil : l'ancien agregat ne sert plus a personne
            if !st.db.champs.is_empty() && atm_site::tier::default_patch(&view_list(&st.db)).is_some() {
                st.db.champs.clear();
                st.db.tiers.clear();
                st.db.legacy = Legacy::default();
                log("Stats : un patch a assez de parties, l'ancien agregat cumule est retire.");
            }
            st.dirty = false;
            serde_json::to_string(&st.db)
        };
        let Ok(s) = data else { return };
        let tmp = self.file.with_extension("json.tmp");
        if let Err(e) = std::fs::write(&tmp, s).and_then(|_| std::fs::rename(&tmp, &self.file)) {
            log(&format!("Stats : sauvegarde impossible {e}"));
            self.st.lock().unwrap().dirty = true;
        }
    }

    // les requetes de la partie en cours passent avant la collecte
    // ...et les profils ouverts dans ATM (le site ecrit donnees/site-busy) : pause de 90 s apres chaque profil
    async fn wait(&self) {
        while (self.riot.busy.load(Ordering::SeqCst) || site_busy()) && !self.stopped.load(Ordering::SeqCst) {
            sleep(1500).await;
        }
    }

    async fn call(&self, host: &str, p: &str) -> crate::riot::Resp {
        self.wait().await;
        let r = self.riot.get(host, p).await;
        {
            let mut st = self.st.lock().unwrap();
            match st.cat {
                Cat::Ranked => st.cnt_ranked += 1.0,
                Cat::Arena => st.cnt_arena += 1.0,
            }
            if st.cnt_ranked + st.cnt_arena > 4000.0 {
                st.cnt_ranked = (st.cnt_ranked / 2.0).round();
                st.cnt_arena = (st.cnt_arena / 2.0).round();
            }
        }
        if r.status == 401 || r.status == 403 {
            *self.paused_until.lock().unwrap() = Instant::now() + Duration::from_secs(300);
            log(&format!("Collecte en pause : cle Riot refusee ({})", r.status));
            self.emit();
        }
        r
    }

    fn zone(&self, w: usize) -> (String, String) {
        let st = self.st.lock().unwrap();
        st.zones
            .get(w)
            .map(|(p, r)| (format!("{p}.api.riotgames.com"), format!("{r}.api.riotgames.com")))
            .unwrap_or((self.riot.plat(), self.riot.reg()))
    }

    async fn step(&self, w: usize) {
        if !self.riot.has_key() || self.paused() {
            sleep(5000).await;
            return;
        }
        // 80 % des requetes pour les parties classees, 20 % pour Arena / Mayhem (en comptant les requetes, pas les etapes)
        let (go_arena, next) = {
            let mut st = self.st.lock().unwrap();
            st.cat = Cat::Ranked;
            let any = !st.apend.is_empty() || !st.seed_q.is_empty() || !st.db.modes.is_empty() || !st.db.players.is_empty();
            if w == 0 && st.cnt_arena < st.cnt_ranked * 0.25 && any {
                st.cat = Cat::Arena;
                (true, None)
            } else {
                (false, st.queues.get_mut(w).and_then(|q| q.pop_front()))
            }
        };
        if go_arena {
            self.arena_step().await;
            return;
        }
        let Some((pu, tier)) = next else {
            self.refill(w).await;
            return;
        };
        let (plat, reg) = self.zone(w);
        // la collecte generale passe en premier : les OTP ne prennent plus de tours (voir otp_round)
        let zone = plat.split('.').next().unwrap_or("").to_string();
        // seulement les parties des 2 derniers patchs : le temps de collecte ne part plus dans les anciens
        let since = window_start(&self.st.lock().unwrap().db.patch_start).map(|t| format!("&startTime={t}")).unwrap_or_default();
        let ml = self.call(&reg, &format!("/lol/match/v5/matches/by-puuid/{pu}/ids?queue=420&count=20{since}")).await;
        if ml.status != 200 {
            return;
        }
        for id in arr(&ml.json).iter().filter_map(|x| x.as_str()) {
            if self.st.lock().unwrap().seen.contains(id) || self.stopped.load(Ordering::SeqCst) || self.paused() {
                continue;
            }
            let m = self.call(&reg, &format!("/lol/match/v5/matches/{id}")).await;
            if m.status != 200 || !m.json["info"].is_object() {
                continue;
            }
            let info = &m.json["info"];
            let take_tl = {
                let mut st = self.st.lock().unwrap();
                st.seen.insert(id.to_string());
                if Self::process(&mut st, info, &tier, &zone) {
                    let t = st.timeline;
                    st.timeline += 1;
                    // toutes les parties : chaque face-a-face est analyse minute par minute (page Matchups)
                    let _ = t;
                    true
                } else {
                    false
                }
            };
            if take_tl {
                let t = self.call(&reg, &format!("/lol/match/v5/matches/{id}/timeline")).await;
                if t.status == 200 && t.json["info"].is_object() {
                    let mut st = self.st.lock().unwrap();
                    if let Some(champs) = band_champs(&mut st.db, info, &tier) {
                        Self::skills(champs, info, &t.json["info"]);
                        lane_phase(champs, info, &t.json["info"], None);
                        perf_tl(champs, info, &t.json["info"]);
                    }
                    st.dirty = true;
                }
            }
        }
    }

    async fn refill(&self, w: usize) {
        let mut out: Vec<(String, String)> = vec![];
        let mut ladder: Vec<LadderE> = vec![];
        let (plat, _) = self.zone(w);
        let mine = w == 0 || plat == self.riot.plat();
        for q in ["challengerleagues", "grandmasterleagues", "masterleagues"] {
            let r = self.call(&plat, &format!("/lol/league/v4/{q}/by-queue/RANKED_SOLO_5x5")).await;
            if r.status != 200 || !r.json["entries"].is_array() {
                continue;
            }
            let tier = {
                let t = vs(&r.json, "tier");
                if t.is_empty() {
                    q.to_uppercase()
                } else {
                    t.to_uppercase()
                }
            };
            let mut es: Vec<LadderE> = arr(&r.json["entries"])
                .iter()
                .filter(|e| !vs(e, "puuid").is_empty())
                .map(|e| LadderE {
                    puuid: vs(e, "puuid").into(),
                    lp: vi(e, "leaguePoints"),
                    w: vi(e, "wins"),
                    l: vi(e, "losses"),
                    tier: tier.clone(),
                })
                .collect();
            if q == "challengerleagues" && mine {
                ladder = es.clone();
            }
            es.shuffle(&mut rand::thread_rng());
            out.extend(es.into_iter().take(200).map(|e| (e.puuid, tier.clone())));
        }
        // tous les autres rangs (Diamant a Fer, divisions I a IV) : une page au hasard par division
        // (les listes sont decoupees en pages de ~205 joueurs ; retour a la page 1 si la page tiree est vide)
        for tier in TIERS {
            for div in DIVS {
                if self.stopped.load(Ordering::SeqCst) {
                    return;
                }
                let page = rand::Rng::gen_range(&mut rand::thread_rng(), 1..=if tier == "DIAMOND" { 12 } else { 40 });
                let mut es = vec![];
                for pg in [page, 1] {
                    let r = self.call(&plat, &format!("/lol/league/v4/entries/RANKED_SOLO_5x5/{tier}/{div}?page={pg}")).await;
                    es = if r.status == 200 {
                        arr(&r.json).iter().map(|e| vs(e, "puuid").to_string()).filter(|x| !x.is_empty()).collect()
                    } else {
                        vec![]
                    };
                    if !es.is_empty() || pg == 1 {
                        break;
                    }
                }
                es.shuffle(&mut rand::thread_rng());
                out.extend(es.into_iter().take(if tier == "DIAMOND" { 60 } else { 30 }).map(|p| (p, tier.to_string())));
            }
        }
        out.sort();
        out.dedup_by(|a, b| a.0 == b.0);
        out.shuffle(&mut rand::thread_rng());
        let n = out.len();
        {
            let mut st = self.st.lock().unwrap();
            if !ladder.is_empty() {
                ladder.sort_by(|a, b| b.lp.cmp(&a.lp));
                ladder.truncate(100);
                st.db.ladder = ladder;
                st.dirty = true;
            }
            if let Some(q) = st.queues.get_mut(w) {
                *q = out.into();
            }
        }
        if n == 0 {
            sleep(30000).await;
        } else {
            log(&format!("Collecte {} : {n} joueurs a explorer (Fer a Challenger).", plat.split('.').next().unwrap_or("")));
        }
    }

    /// OTP : relit la liste une fois par jour, puis lit les parties classees de chaque OTP sur son champion.
    async fn otp_round(&self, host: &str) {
        let now = chrono::Utc::now().timestamp();
        if host == "europe" {
            let stale = now - self.st.lock().unwrap().db.otp_at > 86400;
            if stale {
                // liste LegendsTracker retiree (Riot demande de ne collecter que via ses services) ; on garde les joueurs deja connus
                let _ = now;
            }
            self.video_players();
        }
        let route = |o: &Otp| crate::riot::regional(if o.reg.is_empty() { "euw1" } else { &o.reg });
        // les OTP pas relus depuis 24 h, les plus anciens d'abord (40 par tour)
        let todo: Vec<usize> = {
            let st = self.st.lock().unwrap();
            let mut v: Vec<usize> = (0..st.db.otps.len()).filter(|&i| now - st.db.otps[i].at > 86400 && route(&st.db.otps[i]) == host).collect();
            v.sort_by_key(|&i| st.db.otps[i].at);
            v.truncate(4);
            v
        };
        {
            let mut st = self.st.lock().unwrap();
            if todo.is_empty() {
                st.otp_hosts.remove(host);
            } else {
                st.otp_hosts.insert(host.to_string());
            }
        }
        let reg_host = format!("{host}.api.riotgames.com");
        let reg = reg_host.as_str();
        // les comptes Riot ne se cherchent que sur americas / asia / europe (pas sea)
        let acc_host = if host == "sea" { "asia.api.riotgames.com" } else { reg };
        for i in todo {
            if self.stopped.load(Ordering::SeqCst) || self.paused() {
                return;
            }
            let Some(o) = self.st.lock().unwrap().db.otps.get(i).cloned() else { continue };
            let mut puuid = o.puuid.clone();
            if puuid.is_empty() {
                let r = self
                    .call(acc_host, &format!("/riot/account/v1/accounts/by-riot-id/{}/{}", urlencoding::encode(&o.n), urlencoding::encode(&o.t)))
                    .await;
                puuid = if r.status == 200 { vs(&r.json, "puuid").to_string() } else { String::new() };
            }
            if !puuid.is_empty() {
                // toutes ses parties classees des 30 derniers jours (100 au plus ; 20 pour les joueurs des videos)
                // premiere lecture : 40 parties (20 pour les joueurs des videos) ; ensuite seulement les nouvelles depuis la derniere fois
                let since = if o.at > 0 { o.at.max(now - 30 * 86400) } else { now - 30 * 86400 };
                let since = since.max(window_start(&self.st.lock().unwrap().db.patch_start).unwrap_or(0));
                let cnt = if o.at > 0 { 100 } else if o.src == "video" { 20 } else { 40 };
                let ml = self.call(reg, &format!("/lol/match/v5/matches/by-puuid/{puuid}/ids?queue=420&count={cnt}&startTime={since}")).await;
                for id in arr(&ml.json).iter().filter_map(|x| x.as_str()) {
                    if self.st.lock().unwrap().otp_seen.contains(id) || self.stopped.load(Ordering::SeqCst) {
                        continue;
                    }
                    let m = self.call(reg, &format!("/lol/match/v5/matches/{id}")).await;
                    if m.status != 200 || !m.json["info"].is_object() {
                        continue;
                    }
                    let info = &m.json["info"];
                    let ps = arr(&info["participants"]);
                    let me_p = ps.iter().find(|p| vs(p, "puuid") == puuid && vs(p, "championName").eq_ignore_ascii_case(&o.champ)).cloned();
                    let ok = vi(info, "queueId") == 420 && vf(info, "gameDuration") >= 600.0 && ps.len() == 10;
                    // timeline seulement pour les parties sur son champion (ordre des competences)
                    let mut tl_json = Value::Null;
                    let (sk, start, order, order_t) = if ok && me_p.is_some() {
                        let t = self.call(reg, &format!("/lol/match/v5/matches/{id}/timeline")).await;
                        let pid = vi(me_p.as_ref().unwrap(), "participantId");
                        if t.status == 200 {
                            let (a, b) = purchases(&t.json["info"], pid);
                            let m = order_minutes(&t.json["info"], pid, &b);
                            tl_json = t.json["info"].clone();
                            (skill_key(&t.json["info"], pid), a, b, m)
                        } else {
                            (None, vec![], vec![], vec![])
                        }
                    } else {
                        (None, vec![], vec![], vec![])
                    };
                    let mut st = self.st.lock().unwrap();
                    st.otp_seen.insert(id.to_string());
                    st.dirty = true;
                    // la partie compte aussi dans les statistiques generales si elle n'y est pas encore
                    let fresh = !st.seen.contains(id);
                    if fresh {
                        st.seen.insert(id.to_string());
                        let z = if o.reg.is_empty() { "euw1".to_string() } else { o.reg.clone() };
                        Self::process(&mut st, info, &o.tier, &z);
                    }
                    // chronologie deja lue : phase de lane des 10 joueurs (stats generales) et de l'OTP (stats OTP)
                    if tl_json.is_object() {
                        if let Some(champs) = band_champs(&mut st.db, info, &o.tier).filter(|_| fresh) {
                            Self::skills(champs, info, &tl_json);
                            lane_phase(champs, info, &tl_json, None);
                        }
                    }
                    let Some(p) = me_p.filter(|_| ok) else { continue };
                    let name = vs(&p, "championName").to_string();
                    let c = st.db.otp.entry(name.clone()).or_default();
                    add_part(c, &p, ps);
                    let win = if vb(&p, "win") { 1 } else { 0 };
                    if tl_json.is_object() {
                        let pid = vi(&p, "participantId");
                        // `c` emprunte st.db.otp : on passe par une copie de la carte
                        let mut tmp: IndexMap<String, Champ> = IndexMap::new();
                        tmp.insert(name.clone(), std::mem::take(c));
                        lane_phase(&mut tmp, info, &tl_json, Some(pid));
                        *c = tmp.swap_remove(&name).unwrap_or_default();
                    }
                    let mut allies = vec![];
                    let mut foes = vec![];
                    for q in ps {
                        if vs(q, "puuid") == puuid {
                            continue;
                        }
                        let cn = vs(q, "championName").to_string();
                        let same = vi(q, "teamId") == vi(&p, "teamId");
                        let m = if same { &mut c.with } else { &mut c.foes };
                        let e = m.entry(cn.clone()).or_default();
                        e.g += 1;
                        e.w += win;
                        if same {
                            allies.push(cn)
                        } else {
                            foes.push(cn)
                        }
                    }
                    if let Some(k) = &sk {
                        let e = c.skills.entry(k.clone()).or_default();
                        e.g += 1;
                        e.w += if vb(&p, "win") { 1 } else { 0 };
                        let ps_ = vs(&p, "teamPosition");
                        if !ps_.is_empty() {
                            let e = c.rb.entry(ps_.to_string()).or_default().skills.entry(k.clone()).or_default();
                            e.g += 1;
                            e.w += if vb(&p, "win") { 1 } else { 0 };
                        }
                    }
                    let styles = arr(&p["perks"]["styles"]);
                    let pos = vs(&p, "teamPosition").to_string();
                    let foe = ps
                        .iter()
                        .find(|q| vi(q, "teamId") != vi(&p, "teamId") && !pos.is_empty() && vs(q, "teamPosition") == pos)
                        .map(|q| vs(q, "championName").to_string())
                        .unwrap_or_default();
                    let g = OtpGame {
                        id: id.to_string(),
                        n: o.n.clone(),
                        t: o.t.clone(),
                        tier: o.tier.clone(),
                        win: vb(&p, "win"),
                        k: vi(&p, "kills"),
                        d: vi(&p, "deaths"),
                        a: vi(&p, "assists"),
                        cs: vi(&p, "totalMinionsKilled") + vi(&p, "neutralMinionsKilled"),
                        items: (0..7).map(|k| vi(&p, &format!("item{k}"))).collect(),
                        key: styles.first().map(|s| num(&s["selections"][0]["perk"]) as i64).unwrap_or(0),
                        sec: styles.get(1).map(|s| vi(s, "style")).unwrap_or(0),
                        spells: vec![vi(&p, "summoner1Id"), vi(&p, "summoner2Id")],
                        skills: sk.unwrap_or_default(),
                        vs: foe,
                        pos,
                        at: vi(info, "gameCreation"),
                        dur: vi(info, "gameDuration"),
                        reg: if o.reg.is_empty() { "euw1".into() } else { o.reg.clone() },
                        allies,
                        foes,
                        start,
                        order,
                        order_t,
                        rp: rune_page(&p).unwrap_or_default(),
                        dmg: vi(&p, "totalDamageDealtToChampions"),
                        gold: vi(&p, "goldEarned"),
                        vision: vi(&p, "visionScore"),
                    };
                    keep_otp_game(st.db.otp_games.entry(name).or_default(), g);
                }
            }
            let mut st = self.st.lock().unwrap();
            if let Some(x) = st.db.otps.get_mut(i) {
                if x.n == o.n && x.t == o.t {
                    x.puuid = puuid;
                    x.at = now;
                }
            }
            st.dirty = true;
        }
    }

    /// Joueurs des videos Challenger Replays (donnees/joueurs-videos.json, ecrit par ATMapp) ajoutes aux OTP
    fn video_players(&self) {
        static LAST: std::sync::atomic::AtomicI64 = std::sync::atomic::AtomicI64::new(0);
        let now = chrono::Utc::now().timestamp();
        if now - LAST.load(Ordering::SeqCst) < 600 {
            return;
        }
        LAST.store(now, Ordering::SeqCst);
        let Ok(txt) = std::fs::read_to_string(path("joueurs-videos.json")) else { return };
        let Ok(list) = serde_json::from_str::<Vec<Value>>(&txt) else { return };
        let mut st = self.st.lock().unwrap();
        let mut known: HashSet<String> = st.db.otps.iter().map(|o| format!("{}#{}|{}", o.n, o.t, o.champ).to_lowercase()).collect();
        let mut added = 0;
        for v in list {
            let (n, t, champ) = (vs(&v, "n"), vs(&v, "t"), vs(&v, "champ"));
            if n.is_empty() || t.is_empty() || champ.is_empty() {
                continue;
            }
            if !known.insert(format!("{n}#{t}|{champ}").to_lowercase()) {
                continue;
            }
            st.db.otps.push(Otp {
                n: n.into(),
                t: t.into(),
                champ: champ.into(),
                tier: vs(&v, "tier").into(),
                lp: vi(&v, "lp"),
                reg: if vs(&v, "reg").is_empty() { "euw1".into() } else { vs(&v, "reg").into() },
                src: "video".into(),
                ..Default::default()
            });
            added += 1;
        }
        if added > 0 {
            st.dirty = true;
            drop(st);
            log(&format!("OTP : {added} joueurs des videos Challenger Replays ajoutes."));
        }
    }

    /// Liste des OTP : page d'accueil des classements puis une page par champion (lecture polie : une page toutes les 2 s, une fois par jour)
    async fn otp_list(&self, now: i64) {
        let Ok(http) = reqwest::Client::builder()
            .user_agent("ATMapp/1.0 (outil perso, github.com/Karaahina/ATMapp)")
            .timeout(Duration::from_secs(25))
            .build()
        else {
            return;
        };
        let base = "https://legendstracker.fr/lol/champions";
        let Ok(r) = http.get(format!("{base}/best-players")).send().await else {
            log("OTP : LegendsTracker injoignable, nouvel essai plus tard.");
            return;
        };
        let html = r.text().await.unwrap_or_default();
        let mut slugs: Vec<String> = vec![];
        for part in html.split("/lol/champions/").skip(1) {
            if let Some(e) = part.find("/best-players") {
                let sl = &part[..e];
                if !sl.is_empty() && sl.len() < 30 && sl.chars().all(|c| c.is_ascii_alphanumeric()) && !slugs.iter().any(|x| x == sl) {
                    slugs.push(sl.to_string());
                }
            }
        }
        if slugs.len() < 50 {
            log(&format!("OTP : liste des champions illisible ({} trouves).", slugs.len()));
            return;
        }
        let mut all: Vec<Otp> = vec![];
        for sl in &slugs {
            if self.stopped.load(Ordering::SeqCst) {
                return;
            }
            sleep(2000).await;
            let Ok(r) = http.get(format!("{base}/{sl}/best-players")).send().await else { continue };
            let page = r.text().await.unwrap_or_default();
            // vrais one-tricks : au moins 40 % de leurs parties sur le champion (ou badge OTP), 10 par champion au plus
            let mut v: Vec<Otp> = parse_lt(&page, sl).into_iter().filter(|o| o.share >= 40 || o.badge == "OTP").collect();
            v.truncate(10);
            all.extend(v);
        }
        if all.is_empty() {
            log("OTP : aucune ligne lue (la page a peut-etre change).");
            return;
        }
        let n = all.len();
        let mut st = self.st.lock().unwrap();
        // on garde le PUUID et la date de lecture des OTP deja connus
        for o in all.iter_mut() {
            if let Some(old) = st.db.otps.iter().find(|x| x.n.eq_ignore_ascii_case(&o.n) && x.t.eq_ignore_ascii_case(&o.t)) {
                o.puuid = old.puuid.clone();
                o.at = old.at;
            }
        }
        for o in all.iter_mut() {
            o.reg = "euw1".into();
            o.src = "lt".into();
        }
        // les joueurs venus des videos restent
        let videos: Vec<Otp> = st.db.otps.iter().filter(|o| o.src == "video").cloned().collect();
        all.extend(videos);
        st.db.otps = all;
        st.db.otp_at = now;
        st.dirty = true;
        drop(st);
        log(&format!("OTP : {n} one-tricks EUW sur {} champions.", slugs.len()));
    }

    /// Compte une partie dans les statistiques. Renvoie true si elle a ete retenue.
    fn process(st: &mut CS, info: &Value, tier: &str, zone: &str) -> bool {
        let ps = arr(&info["participants"]);
        if vi(info, "queueId") != 420 || vf(info, "gameDuration") < 600.0 || ps.len() != 10 {
            return false;
        }
        let patch = patch_of(vs(info, "gameVersion"));
        if patch.is_empty() {
            return false;
        }
        // « patch » = le plus recent vu ; le detail va dans le seau du patch de la partie
        if st.db.patch.is_empty() || newer(&patch, &st.db.patch) {
            if !st.db.patch.is_empty() {
                log(&format!("Nouveau patch {patch} : nouveau seau, les {KEEP_PATCHES} derniers patchs sont gardes."));
            }
            st.db.patch = patch.clone();
        }
        *st.db.patches.entry(patch.clone()).or_insert(0) += 1;
        note_patch_start(&mut st.db.patch_start, &patch, vi(info, "gameCreation") / 1000);
        let bans: Vec<String> = arr(&info["teams"]).iter().flat_map(|t| arr(&t["bans"]).iter()).map(|b| vi(b, "championId")).filter(|&id| id > 0).map(|id| id.to_string()).collect();
        st.db.bans_n += 1;
        for id in &bans {
            *st.db.bans.entry(id.clone()).or_insert(0) += 1;
        }
        if !zone.is_empty() {
            *st.db.regions.entry(zone.to_string()).or_insert(0) += 1;
        }
        if !tier.is_empty() {
            *st.db.ranks.entry(tier.to_string()).or_insert(0) += 1;
        }
        if let Some(b) = bucket(&mut st.db, &patch) {
            b.matches += 1;
            b.bans_n += 1;
            ban_day(b, vi(info, "gameCreation") / 86_400_000, &bans);
            for id in bans {
                *b.bans.entry(id).or_insert(0) += 1;
            }
            if !tier.is_empty() {
                *b.ranks.entry(tier.to_string()).or_insert(0) += 1;
                for p in ps {
                    let e = b.tiers.entry(tier.to_string()).or_default().entry(vs(p, "championName").to_string()).or_default();
                    e.g += 1;
                    e.w += if vb(p, "win") { 1 } else { 0 };
                }
            }
            let band = b.bands.entry((if atm_site::tier::emerald_plus(tier) { atm_site::tier::E_PLUS } else { atm_site::tier::OTHER }).to_string()).or_default();
            band.matches += 1;
            team_stats(band, info);
            for p in ps {
                let c = band.champs.entry(vs(p, "championName").to_string()).or_default();
                add_part(c, p, ps);
                perf_part(c, p, info);
            }
        }
        for p in ps {
            let win = if vb(p, "win") { 1 } else { 0 };
            let name = vs(p, "championName").to_string();
            let gn = vs(p, "riotIdGameName");
            let pl = st.db.players.entry(vs(p, "puuid").to_string()).or_insert_with(|| Player {
                n: gn.into(),
                t: vs(p, "riotIdTagline").into(),
                ..Default::default()
            });
            pl.g += 1;
            pl.w += win;
            *pl.c.entry(name).or_insert(0) += 1;
            if !gn.is_empty() {
                pl.n = gn.into();
                let t = vs(p, "riotIdTagline");
                if !t.is_empty() {
                    pl.t = t.into();
                }
            }
        }
        st.db.matches += 1;
        st.dirty = true;
        true
    }

    /// Ordre de montee des competences : ordre dans lequel Q/W/E atteignent le niveau 5
    fn skills(champs: &mut IndexMap<String, Champ>, info: &Value, tl: &Value) {
        let mut seq: std::collections::HashMap<i64, Vec<usize>> = Default::default();
        for f in arr(&tl["frames"]) {
            for e in arr(&f["events"]) {
                let slot = vi(e, "skillSlot");
                if vs(e, "type") == "SKILL_LEVEL_UP" && vs(e, "levelUpType") == "NORMAL" && (1..=3).contains(&slot) {
                    seq.entry(vi(e, "participantId")).or_default().push(slot as usize);
                }
            }
        }
        for p in arr(&info["participants"]) {
            let Some(s) = seq.get(&vi(p, "participantId")) else { continue };
            if s.len() < 9 {
                continue;
            }
            let Some(c) = champs.get_mut(vs(p, "championName")) else { continue };
            let mut count = [0usize; 4];
            let mut reached = [None::<usize>; 4];
            for (i, &x) in s.iter().enumerate() {
                count[x] += 1;
                if count[x] == 5 && reached[x].is_none() {
                    reached[x] = Some(i);
                }
            }
            let mut order = [1usize, 2, 3];
            order.sort_by(|&a, &b| reached[a].unwrap_or(99).cmp(&reached[b].unwrap_or(99)).then(count[b].cmp(&count[a])));
            let key: String = order.iter().map(|&x| ['Q', 'W', 'E'][x - 1]).collect();
            let ps_ = vs(p, "teamPosition");
            if !ps_.is_empty() {
                let e = c.rb.entry(ps_.to_string()).or_default().skills.entry(key.clone()).or_default();
                e.g += 1;
                e.w += if vb(p, "win") { 1 } else { 0 };
            }
            let e = c.skills.entry(key).or_default();
            e.g += 1;
            e.w += if vb(p, "win") { 1 } else { 0 };
        }
    }

    // ---- Arena / ARAM Mayhem : augments et objets par champion ----
    // Parties a recuperer : ids en attente (1 requete par etape), puis graines (joueurs de ta partie Arena), puis joueurs connus
    async fn arena_step(&self) {
        let reg = self.riot.reg();
        let pending = self.st.lock().unwrap().apend.pop_front();
        if let Some(id) = pending {
            if self.st.lock().unwrap().seen.contains(&id) {
                return;
            }
            let m = self.call(&reg, &format!("/lol/match/v5/matches/{id}")).await;
            if m.status == 200 && m.json["info"].is_object() {
                let mut st = self.st.lock().unwrap();
                st.seen.insert(id);
                Self::process_mode(&mut st, &m.json["info"]);
            }
            return;
        }
        let (pu, qs, count) = {
            let mut st = self.st.lock().unwrap();
            if let Some((pu, q)) = st.seed_q.pop_front() {
                (pu, vec![q], 100) // les joueurs de ta partie : tout leur historique du mode
            } else {
                if st.aq.is_empty() {
                    let mut pool: IndexSet<String> = IndexSet::new();
                    for m in st.db.modes.values() {
                        for x in m.pu.iter().skip(m.pu.len().saturating_sub(400)) {
                            pool.insert(x.clone());
                        }
                    }
                    let mut ks: Vec<&String> = st.db.players.keys().collect();
                    ks.shuffle(&mut rand::thread_rng());
                    for x in ks.into_iter().take(150) {
                        pool.insert(x.clone());
                    }
                    let mut v: Vec<String> = pool.into_iter().collect();
                    v.shuffle(&mut rand::thread_rng());
                    st.aq = v.into();
                    if st.aq.is_empty() {
                        return;
                    }
                }
                (st.aq.pop_front().unwrap_or_default(), vec![1700, 2400, 450], 20)
            }
        };
        for q in qs {
            let ml = self.call(&reg, &format!("/lol/match/v5/matches/by-puuid/{pu}/ids?queue={q}&count={count}")).await;
            if ml.status == 200 {
                let mut st = self.st.lock().unwrap();
                for id in arr(&ml.json).iter().filter_map(|x| x.as_str()) {
                    if !st.seen.contains(id) && !st.apend.iter().any(|x| x == id) {
                        st.apend.push_back(id.to_string());
                    }
                }
            }
        }
        self.st.lock().unwrap().apend.truncate(3000);
    }

    /// Les joueurs d'une partie Arena / Mayhem en cours deviennent des graines (priorite sur les autres)
    pub fn seed_arena(&self, puuids: Vec<String>, q: i64) {
        let mut st = self.st.lock().unwrap();
        for pu in puuids {
            let k = format!("{pu}{q}");
            if pu.is_empty() || st.seeded.contains(&k) {
                continue;
            }
            st.seeded.insert(k);
            st.seed_q.push_back((pu, q));
        }
        if st.seeded.len() > 5000 {
            st.seeded.clear();
        }
    }

    /// Une partie deja telechargee par le chargement des profils : on la compte sans la redemander
    pub fn add_info(&self, id: &str, info: &Value) {
        if READONLY.load(Ordering::Relaxed) {
            return;
        }
        let mut st = self.st.lock().unwrap();
        if id.is_empty() || st.seen.contains(id) || !info.is_object() {
            return;
        }
        st.seen.insert(id.to_string());
        if vi(info, "queueId") == 420 {
            Self::process(&mut st, info, "", "");
        } else {
            Self::process_mode(&mut st, info);
        }
    }

    fn process_mode(st: &mut CS, info: &Value) -> bool {
        let Some(mode) = arena_q(vi(info, "queueId")) else { return false };
        let ps = arr(&info["participants"]);
        if ps.len() < 4 || vf(info, "gameDuration") < 300.0 {
            return false;
        }
        let patch = patch_of(vs(info, "gameVersion"));
        if patch.is_empty() {
            return false;
        }
        let m = st.db.modes.entry(mode.to_string()).or_default();
        // Arena / ARAM / Mayhem : rien n'est efface, tous les patchs s'additionnent
        if m.patch.is_empty() || pnum(&patch) > pnum(&m.patch) {
            m.patch = patch;
        }
        for p in ps {
            let win = if vb(p, "win") { 1 } else { 0 };
            let pl = if mode == "arena" {
                let x = vi(p, "placement");
                if x != 0 {
                    x
                } else {
                    vi(p, "subteamPlacement")
                }
            } else {
                0
            };
            let first = if mode == "arena" {
                if pl == 1 {
                    1
                } else {
                    0
                }
            } else {
                win
            };
            let c = m.champs.entry(vs(p, "championName").to_string()).or_default();
            let bump = |map: &mut IndexMap<String, Ms>, k: String| {
                let e = map.entry(k).or_default();
                e.g += 1;
                e.pl += pl;
                e.f += first;
                e.w += win;
            };
            c.g += 1;
            c.pl += pl;
            c.f += first;
            c.w += win;
            for i in 1..=6 {
                let a = vi(p, &format!("playerAugment{i}"));
                if a > 0 {
                    bump(&mut c.aug, a.to_string());
                }
            }
            let mut its: IndexSet<i64> = IndexSet::new();
            for i in 0..6 {
                let it = vi(p, &format!("item{i}"));
                if it != 0 {
                    its.insert(it);
                }
            }
            for it in its {
                bump(&mut c.items, it.to_string());
            }
            let pu = vs(p, "puuid");
            if !pu.is_empty() && m.pu.len() < 4000 && !m.pu.iter().any(|x| x == pu) {
                m.pu.push(pu.to_string());
            }
        }
        m.matches += 1;
        st.dirty = true;
        true
    }

    pub fn arena_digest(&self, mode: &str, champ: &str) -> Value {
        arena_digest(&self.st.lock().unwrap().db, mode, champ)
    }
    pub fn draft(&self, me: &str, role: &str, allies: &[String], enemies: &[String], owned: &[String]) -> Value {
        draft(&self.st.lock().unwrap().db, me, role, allies, enemies, owned)
    }
    pub fn digest(&self, names: &[String], foes: &[String]) -> Value {
        digest(&self.st.lock().unwrap().db, names, foes)
    }
    pub fn ladder(&self) -> Value {
        ladder(&self.st.lock().unwrap().db)
    }
}

pub fn arena_digest(db: &Db, mode: &str, champ: &str) -> Value {
    let Some(m) = db.modes.get(mode) else { return Value::Null };
    let mut out = json!({ "mode": mode, "patch": m.patch, "matches": m.matches, "g": 0 });
    let Some(c) = m.champs.get(champ) else { return out };
    let arena = mode == "arena";
    let stat = |k: &String, e: &Ms| (k.parse::<i64>().unwrap_or(0), e.g, if arena { r1(e.pl as f64 / e.g as f64) } else { 0.0 }, pct(e.f, e.g));
    let js = |x: &(i64, i64, f64, f64)| json!({ "k": x.0, "g": x.1, "pl": x.2, "f": x.3 });
    let min_g = 2.max((c.g as f64 * 0.03).round() as i64);
    let augs: Vec<_> = c.aug.iter().map(|(k, e)| stat(k, e)).collect();
    let mut pop = augs.clone();
    pop.sort_by(|a, b| b.1.cmp(&a.1));
    let mut best: Vec<_> = augs.into_iter().filter(|x| x.1 >= min_g).collect();
    if arena {
        best.sort_by(|a, b| a.2.partial_cmp(&b.2).unwrap_or(std::cmp::Ordering::Equal).then(b.1.cmp(&a.1)));
    } else {
        best.sort_by(|a, b| b.3.partial_cmp(&a.3).unwrap_or(std::cmp::Ordering::Equal).then(b.1.cmp(&a.1)));
    }
    let mut items: Vec<_> = c.items.iter().map(|(k, e)| stat(k, e)).filter(|x| x.1 >= 2).collect();
    items.sort_by(|a, b| b.1.cmp(&a.1));
    out["g"] = json!(c.g);
    out["pl"] = json!(if arena { r1(c.pl as f64 / c.g as f64) } else { 0.0 });
    out["f"] = json!(pct(c.f, c.g));
    out["aug"] = json!({ "pop": pop.iter().take(8).map(js).collect::<Vec<_>>(), "best": best.iter().take(8).map(js).collect::<Vec<_>>() });
    out["items"] = json!(items.iter().take(7).map(js).collect::<Vec<_>>());
    out
}

/// Ajoute la partie d'un joueur aux statistiques d'un champion (objets, runes, sorts, poste, adversaire)
fn add_part(c: &mut Champ, p: &Value, ps: &[Value]) {
    let win = if vb(p, "win") { 1 } else { 0 };
    let inc = |map: &mut IndexMap<String, Wg>, k: String| {
        let e = map.entry(k).or_default();
        e.g += 1;
        e.w += win;
    };
    c.g += 1;
    c.w += win;
    let mut its: IndexSet<i64> = IndexSet::new();
    for i in 0..6 {
        let it = vi(p, &format!("item{i}"));
        if it != 0 {
            its.insert(it);
        }
    }
    for it in its {
        inc(&mut c.items, it.to_string());
    }
    let styles = arr(&p["perks"]["styles"]);
    if let Some(s0) = styles.first() {
        let k = &s0["selections"][0]["perk"];
        if !k.is_null() {
            inc(&mut c.keys, (num(k) as i64).to_string());
        }
    }
    if let Some(s1) = styles.get(1) {
        inc(&mut c.sec, (vi(s1, "style")).to_string());
    }
    // page complete (pour l'import dans le client)
    if let (Some(s0), Some(s1)) = (styles.first(), styles.get(1)) {
        let sel = |s: &Value, n: usize| -> Vec<String> { (0..n).map(|i| (num(&s["selections"][i]["perk"]) as i64).to_string()).collect() };
        let sp = &p["perks"]["statPerks"];
        let (a, b) = (sel(s0, 4), sel(s1, 2));
        if !a.contains(&"0".to_string()) && !b.contains(&"0".to_string()) {
            let key = format!(
                "{}:{}|{}:{}|{},{},{}",
                vi(s0, "style"),
                a.join(","),
                vi(s1, "style"),
                b.join(","),
                vi(sp, "offense"),
                vi(sp, "flex"),
                vi(sp, "defense")
            );
            inc(&mut c.rp, key);
        }
    }
    let mut sp = [vi(p, "summoner1Id"), vi(p, "summoner2Id")];
    sp.sort();
    inc(&mut c.spells, format!("{}-{}", sp[0], sp[1]));
    let pos = vs(p, "teamPosition");
    if !pos.is_empty() {
        let r = c.rb.entry(pos.to_string()).or_default();
        r.g += 1;
        r.w += win;
        for i in 0..6 {
            let it = vi(p, &format!("item{i}"));
            if it != 0 && !(0..i).any(|j| vi(p, &format!("item{j}")) == it) {
                inc(&mut r.items, it.to_string());
            }
        }
        if let Some(s0) = styles.first() {
            let k = num(&s0["selections"][0]["perk"]) as i64;
            if k != 0 {
                inc(&mut r.keys, k.to_string());
            }
        }
        if let Some(s1) = styles.get(1) {
            inc(&mut r.sec, vi(s1, "style").to_string());
        }
        if let Some(k) = rune_page(p) {
            inc(&mut r.rp, k);
        }
        inc(&mut r.spells, format!("{}-{}", sp[0], sp[1]));
        if let Some(foe) = ps.iter().find(|q| vi(q, "teamId") != vi(p, "teamId") && vs(q, "teamPosition") == pos) {
            inc(&mut r.vs, vs(foe, "championName").to_string());
        }
        *c.pos.entry(pos.to_string()).or_insert(0) += 1;
        inc(&mut c.rw, pos.to_string());
        if let Some(foe) = ps.iter().find(|q| vi(q, "teamId") != vi(p, "teamId") && vs(q, "teamPosition") == pos) {
            inc(&mut c.vs, vs(foe, "championName").to_string());
            // build dans ce face-a-face, a ce poste
            let m = c.rb.entry(pos.to_string()).or_default().mu.entry(vs(foe, "championName").to_string()).or_default();
            m.g += 1;
            m.w += win;
            for i in 0..6 {
                let it = vi(p, &format!("item{i}"));
                if it != 0 {
                    inc(&mut m.items, it.to_string());
                }
            }
            if let Some(s0) = styles.first() {
                let k = num(&s0["selections"][0]["perk"]) as i64;
                if k != 0 {
                    inc(&mut m.keys, k.to_string());
                }
            }
        }
    }
}

/// Bannissements du jour `day` dans le seau du patch ; seuls les BAN_DAYS jours les plus recents restent
fn ban_day(b: &mut Bucket, day: i64, bans: &[String]) {
    let e = b.ban_days.entry(day.to_string()).or_default();
    e.n += 1;
    for id in bans {
        *e.c.entry(id.clone()).or_insert(0) += 1;
    }
    while b.ban_days.len() > BAN_DAYS {
        let Some(old) = b.ban_days.keys().min_by_key(|k| k.parse::<i64>().unwrap_or(0)).cloned() else { break };
        b.ban_days.shift_remove(&old);
    }
}
/// Chiffres de partie d'un joueur (sans chronologie), au poste qu'il a joue : KDA, degats, or, vision,
/// duree de la partie et ame du dragon de son equipe
fn perf_part(c: &mut Champ, p: &Value, info: &Value) {
    let pos = vs(p, "teamPosition");
    if pos.is_empty() {
        return;
    }
    let win = vb(p, "win") as i64;
    let secs = vi(info, "gameDuration");
    let ch = &p["challenges"];
    let r = c.rb.entry(pos.to_string()).or_default();
    let f = &mut r.perf;
    f.n += 1;
    f.secs += secs;
    f.k += vi(p, "kills");
    f.d += vi(p, "deaths");
    f.a += vi(p, "assists");
    f.solo += vi(ch, "soloKills");
    f.kp += vf(ch, "killParticipation");
    f.tdp += vf(ch, "teamDamagePercentage");
    f.dmg += vi(p, "totalDamageDealtToChampions");
    f.taken += vi(p, "totalDamageTaken");
    f.cs += vi(p, "totalMinionsKilled") + vi(p, "neutralMinionsKilled");
    f.gold += vi(p, "goldEarned");
    f.vision += vi(p, "visionScore");
    f.cw += vi(p, "visionWardsBoughtInGame");
    if r.dur.len() < 6 {
        r.dur = vec![[0; 2]; 6];
    }
    let i = ((secs / 60 - 15) / 5).clamp(0, 5) as usize;
    r.dur[i][0] += 1;
    r.dur[i][1] += win;
    let soul = arr(&info["teams"]).iter().find(|t| vi(t, "teamId") == vi(p, "teamId")).is_some_and(|t| vi(&t["objectives"]["dragon"], "kills") >= 4);
    if soul {
        r.soul.g += 1;
        r.soul.w += win;
    }
}
/// Chiffres de la chronologie : CS, or et XP a 15 min, premier au niveau 2 contre l'adversaire de voie, et
/// objets finis par rang d'achat (inventaire final classe par le premier achat de chaque objet)
fn perf_tl(champs: &mut IndexMap<String, Champ>, info: &Value, tl: &Value) {
    let ps = arr(&info["participants"]);
    let frames = arr(&tl["frames"]);
    let lvl2 = |pid: i64| -> Option<i64> {
        frames.iter().flat_map(|f| arr(&f["events"])).find(|e| vs(e, "type") == "LEVEL_UP" && vi(e, "participantId") == pid && vi(e, "level") == 2).map(|e| vi(e, "timestamp"))
    };
    for p in ps {
        let pos = vs(p, "teamPosition");
        let Some(c) = champs.get_mut(vs(p, "championName")) else { continue };
        if pos.is_empty() {
            continue;
        }
        let pid = vi(p, "participantId");
        let win = vb(p, "win") as i64;
        let r = c.rb.entry(pos.to_string()).or_default();
        if let Some(fr) = frames.get(15).map(|f| &f["participantFrames"][pid.to_string()]).filter(|x| x.is_object()) {
            r.perf.tn += 1;
            r.perf.cs15 += vi(fr, "minionsKilled") + vi(fr, "jungleMinionsKilled");
            r.perf.gold15 += vi(fr, "totalGold");
            r.perf.xp15 += vi(fr, "xp");
        }
        if let Some(q) = ps.iter().find(|q| vi(q, "teamId") != vi(p, "teamId") && vs(q, "teamPosition") == pos) {
            if let (Some(a), Some(b)) = (lvl2(pid), lvl2(vi(q, "participantId"))) {
                r.perf.lvl2n += 1;
                r.perf.lvl2 += (a < b) as i64;
            }
        }
        // ordre d'achat des objets de l'inventaire final (hors balises et consommables, deja retires de `order`)
        let (_, order) = purchases(tl, pid);
        let mut fin: Vec<(usize, i64)> = (0..6).map(|i| vi(p, &format!("item{i}"))).filter(|&it| it != 0).filter_map(|it| order.iter().position(|&o| o == it).map(|k| (k, it))).collect();
        fin.sort();
        fin.dedup_by_key(|x| x.1);
        if r.slots.len() < 5 {
            r.slots.resize_with(5, IndexMap::new);
        }
        for (slot, (_, it)) in fin.iter().take(5).enumerate() {
            let e = r.slots[slot].entry(it.to_string()).or_default();
            e.g += 1;
            e.w += win;
        }
    }
}

/// Phase de lane d'apres la chronologie : pour chaque joueur (ou seulement `only`), contre son adversaire de voie.
fn lane_phase(champs: &mut IndexMap<String, Champ>, info: &Value, tl: &Value, only: Option<i64>) {
    let ps = arr(&info["participants"]);
    let frames = arr(&tl["frames"]);
    let pf = |m: usize, pid: i64, k: &str| -> Option<i64> { frames.get(m).map(|f| vi(&f["participantFrames"][pid.to_string()], k)) };
    const MARKS: [usize; 5] = [5, 10, 15, 20, 25];
    let bracket = |lv: i64| -> usize {
        match lv {
            0..=2 => 0,
            3..=5 => 1,
            6..=8 => 2,
            9..=10 => 3,
            11..=13 => 4,
            _ => 5,
        }
    };
    for p in ps {
        let pid = vi(p, "participantId");
        if only.map(|o| o != pid).unwrap_or(false) {
            continue;
        }
        let pos = vs(p, "teamPosition");
        if pos.is_empty() {
            continue;
        }
        let Some(q) = ps.iter().find(|q| vi(q, "teamId") != vi(p, "teamId") && vs(q, "teamPosition") == pos) else { continue };
        let qid = vi(q, "participantId");
        let Some(c) = champs.get_mut(vs(p, "championName")) else { continue };
        let win = if vb(p, "win") { 1 } else { 0 };
        let m = c.rb.entry(pos.to_string()).or_default().mu.entry(vs(q, "championName").to_string()).or_default();
        if m.gd.len() < 5 {
            m.gd = vec![0; 5];
            m.xd = vec![0; 5];
            m.gn = vec![0; 5];
        }
        if m.kw.len() < 6 {
            m.kw = vec![0; 6];
            m.kl = vec![0; 6];
        }
        m.n += 1;
        for (k, &mk) in MARKS.iter().enumerate() {
            if let (Some(a), Some(b), Some(la), Some(lb)) = (pf(mk, pid, "totalGold"), pf(mk, qid, "totalGold"), pf(mk, pid, "level"), pf(mk, qid, "level")) {
                if frames.len() > mk {
                    m.gd[k] += a - b;
                    m.xd[k] += la - lb;
                    m.gn[k] += 1;
                }
            }
        }
        let mut first: Option<bool> = None;
        for f in frames {
            for e in arr(&f["events"]) {
                if vs(e, "type") != "CHAMPION_KILL" {
                    continue;
                }
                let (k, v) = (vi(e, "killerId"), vi(e, "victimId"));
                let won = if k == pid && v == qid { true } else if k == qid && v == pid { false } else { continue };
                let minute = (vi(e, "timestamp") / 60000) as usize;
                let lv = pf(minute, pid, "level").unwrap_or(1).max(1);
                if won {
                    m.kw[bracket(lv)] += 1;
                } else {
                    m.kl[bracket(lv)] += 1;
                }
                if first.is_none() {
                    first = Some(won);
                }
            }
        }
        if let Some(w0) = first {
            m.fbn += 1;
            m.fb += if w0 { 1 } else { 0 };
        }
        let (start, _) = purchases(tl, pid);
        if !start.is_empty() {
            let mut st0 = start.clone();
            st0.sort();
            let e = m.start.entry(st0.iter().map(|x| x.to_string()).collect::<Vec<_>>().join("-")).or_default();
            e.g += 1;
            e.w += win;
        }
        if let Some(sk) = skill_key(tl, pid) {
            let e = m.skills.entry(sk).or_default();
            e.g += 1;
            e.w += win;
        }
        // depart, montee des sorts et ordre d'achat, par poste
        let (start, order) = purchases(tl, pid);
        let r = c.rb.entry(pos.to_string()).or_default();
        if !start.is_empty() {
            let mut st0 = start.clone();
            st0.sort();
            let e = r.start.entry(st0.iter().map(|x| x.to_string()).collect::<Vec<_>>().join("-")).or_default();
            e.g += 1;
            e.w += win;
        }
        if let Some(sq) = skill_seq(tl, pid) {
            let e = r.lvl.entry(sq).or_default();
            e.g += 1;
            e.w += win;
        }
        if order.len() >= 3 {
            r.paths.push(format!("{}|{}", win, order.iter().take(12).map(|x| x.to_string()).collect::<Vec<_>>().join(",")));
            let n = r.paths.len();
            if n > 200 {
                r.paths.drain(..n - 200);
            }
        }
    }
}

/// Montee des sorts sur les 11 premiers niveaux, R compris ("QEWQQRQEQER")
fn skill_seq(tl: &Value, pid: i64) -> Option<String> {
    let mut s = String::new();
    for f in arr(&tl["frames"]) {
        for e in arr(&f["events"]) {
            let slot = vi(e, "skillSlot");
            if vs(e, "type") == "SKILL_LEVEL_UP" && vs(e, "levelUpType") == "NORMAL" && (1..=4).contains(&slot) && vi(e, "participantId") == pid {
                s.push(['Q', 'W', 'E', 'R'][slot as usize - 1]);
                if s.len() == 11 {
                    return Some(s);
                }
            }
        }
    }
    None
}

/// Garde l'essentiel des face-a-face (taille du fichier)
fn prune_mu(c: &mut Champ) {
    let top = |m: &mut IndexMap<String, Wg>, n: usize| {
        if m.len() > n {
            m.sort_by(|_, a, _, b| b.g.cmp(&a.g));
            m.truncate(n);
        }
    };
    for r in c.rb.values_mut() {
        top(&mut r.items, 60);
        top(&mut r.keys, 12);
        top(&mut r.sec, 6);
        top(&mut r.spells, 10);
        top(&mut r.skills, 6);
        top(&mut r.rp, 30);
        top(&mut r.start, 8);
        top(&mut r.lvl, 8);
    }
    for m in c.mu.values_mut().chain(c.rb.values_mut().flat_map(|r| r.mu.values_mut())) {
        top(&mut m.items, 14);
        top(&mut m.keys, 5);
        top(&mut m.start, 4);
        top(&mut m.skills, 3);
    }
}

/// Ordre de montee des competences d'un participant (Q/W/E au niveau 5), d'apres la chronologie
fn skill_key(tl: &Value, pid: i64) -> Option<String> {
    let mut s: Vec<usize> = vec![];
    for f in arr(&tl["frames"]) {
        for e in arr(&f["events"]) {
            let slot = vi(e, "skillSlot");
            if vs(e, "type") == "SKILL_LEVEL_UP" && vs(e, "levelUpType") == "NORMAL" && (1..=3).contains(&slot) && vi(e, "participantId") == pid {
                s.push(slot as usize);
            }
        }
    }
    if s.len() < 9 {
        return None;
    }
    let mut count = [0usize; 4];
    let mut reached = [None::<usize>; 4];
    for (i, &x) in s.iter().enumerate() {
        count[x] += 1;
        if count[x] == 5 && reached[x].is_none() {
            reached[x] = Some(i);
        }
    }
    let mut order = [1usize, 2, 3];
    order.sort_by(|&a, &b| reached[a].unwrap_or(99).cmp(&reached[b].unwrap_or(99)).then(count[b].cmp(&count[a])));
    Some(order.iter().map(|&x| ['Q', 'W', 'E'][x - 1]).collect())
}

/// Remet un joueur en tete de file (quand la collecte generale laisse la place aux OTP)
fn st_requeue(c: &Collector, w: usize, pu: String, tier: String) {
    let mut st = c.st.lock().unwrap();
    if let Some(q) = st.queues.get_mut(w) {
        q.push_front((pu, tier));
    }
}

/// Achats d'un participant d'apres la chronologie : objets de depart (avant 1 min 30) puis ordre des achats
/// Page de runes complete d'un joueur : "primaire:4 runes|secondaire:2 runes|3 fragments" (meme forme que Champ.rp)
fn rune_page(p: &Value) -> Option<String> {
    let styles = arr(&p["perks"]["styles"]);
    let (s0, s1) = (styles.first()?, styles.get(1)?);
    let sel = |s: &Value, n: usize| -> Vec<String> { (0..n).map(|i| (num(&s["selections"][i]["perk"]) as i64).to_string()).collect() };
    let spk = &p["perks"]["statPerks"];
    let (a, b) = (sel(s0, 4), sel(s1, 2));
    if a.contains(&"0".to_string()) || b.contains(&"0".to_string()) {
        return None;
    }
    Some(format!("{}:{}|{}:{}|{},{},{}", vi(s0, "style"), a.join(","), vi(s1, "style"), b.join(","), vi(spk, "offense"), vi(spk, "flex"), vi(spk, "defense")))
}
/// Minute du premier achat de chaque objet de `order` (ordre d'achat de purchases), apres le depart
fn order_minutes(tl: &Value, pid: i64, order: &[i64]) -> Vec<i64> {
    let ev: Vec<&Value> = arr(&tl["frames"]).iter().flat_map(|f| arr(&f["events"])).filter(|e| vi(e, "participantId") == pid && vs(e, "type") == "ITEM_PURCHASED" && vi(e, "timestamp") >= 90000).collect();
    order.iter().map(|it| ev.iter().find(|e| vi(e, "itemId") == *it).map(|e| vi(e, "timestamp") / 60000).unwrap_or(-1)).collect()
}
fn purchases(tl: &Value, pid: i64) -> (Vec<i64>, Vec<i64>) {
    let mut all: Vec<(i64, i64)> = vec![];
    for f in arr(&tl["frames"]) {
        for e in arr(&f["events"]) {
            if vi(e, "participantId") != pid {
                continue;
            }
            match vs(e, "type") {
                "ITEM_PURCHASED" => all.push((vi(e, "timestamp"), vi(e, "itemId"))),
                "ITEM_UNDO" => {
                    let b = vi(e, "beforeId");
                    if let Some(k) = all.iter().rposition(|x| x.1 == b) {
                        all.remove(k);
                    }
                }
                _ => {}
            }
        }
    }
    let start: Vec<i64> = all.iter().filter(|x| x.0 < 90000).map(|x| x.1).collect();
    let mut order: Vec<i64> = vec![];
    for (_, it) in all.iter().filter(|x| x.0 >= 90000) {
        if !order.contains(it) && ![2003, 2055, 2138, 2139, 2140, 3340, 3363, 3364, 2010].contains(it) {
            order.push(*it);
        }
    }
    order.truncate(30);
    (start, order)
}

/// Lignes d'une page « meilleurs joueurs » de LegendsTracker : (nom, tag, rang, LP, parties, winrate, part, badge)
pub fn parse_lt(html: &str, champ: &str) -> Vec<Otp> {
    let mut out = vec![];
    let mut rest = html;
    while let Some(i) = rest.find("href=\"/lol/player/") {
        rest = &rest[i + "href=\"/lol/player/".len()..];
        let Some(q) = rest.find('"') else { break };
        let href = &rest[..q];
        let end = rest.find("</a>").unwrap_or(rest.len());
        let row = &rest[q..end];
        rest = &rest[end.min(rest.len())..];
        let path = href.split('?').next().unwrap_or("");
        let mut it = path.splitn(2, '/');
        let (Some(n), Some(t)) = (it.next(), it.next()) else { continue };
        let dec = |x: &str| urlencoding::decode(x).map(|c| c.into_owned()).unwrap_or_else(|_| x.to_string());
        // textes visibles de la ligne
        let mut texts: Vec<String> = vec![];
        for part in row.split('<') {
            if let Some(k) = part.find('>') {
                let tx = part[k + 1..].trim();
                if !tx.is_empty() {
                    texts.push(tx.replace("&amp;", "&"));
                }
            }
        }
        let ti = texts.iter().position(|x| x.ends_with(" LP"));
        let (mut tier, mut lp) = (String::new(), 0);
        if let Some(ti) = ti {
            let mut sp = texts[ti].split('·');
            tier = sp.next().unwrap_or("").trim().to_uppercase();
            lp = sp.next().unwrap_or("").trim().trim_end_matches("LP").trim().parse().unwrap_or(0);
        }
        let digits = |x: &str| x.trim().trim_end_matches('%').trim().parse::<i64>().ok();
        let after: Vec<&String> = texts.iter().skip(ti.map(|x| x + 1).unwrap_or(0)).collect();
        let g = after.iter().find_map(|x| digits(x).filter(|_| !x.contains('%'))).unwrap_or(0);
        let wr = after.iter().filter_map(|x| if x.contains('%') { None } else { digits(x) }).nth(1).unwrap_or(0);
        let share = texts.iter().rev().find(|x| x.ends_with('%') && x.len() > 1).and_then(|x| digits(x)).unwrap_or(0);
        let badge = texts.iter().find(|x| ["OTP", "SPÉCIALISTE", "STREAMER"].contains(&x.as_str())).cloned().unwrap_or_default();
        out.push(Otp {
            n: dec(n),
            t: dec(t),
            champ: champ.to_string(),
            tier,
            lp,
            g,
            wr,
            share,
            badge,
            ..Default::default()
        });
    }
    out
}

/// Resume pour les champions de la partie en cours
pub fn digest(db: &Db, names: &[String], foes: &[String]) -> Value {
    let top = |map: &IndexMap<String, Wg>, n: usize, min: i64| -> Vec<Value> {
        let mut v: Vec<(&String, &Wg)> = map.iter().filter(|(_, e)| e.g >= min).collect();
        v.sort_by(|a, b| b.1.g.cmp(&a.1.g));
        v.into_iter().take(n).map(|(k, e)| json!({ "k": k, "g": e.g, "wr": pct(e.w, e.g) })).collect()
    };
    let mut champs = serde_json::Map::new();
    for n in names {
        let Some(c) = db.champs.get(n) else { continue };
        let mut vsm = serde_json::Map::new();
        for f in foes {
            if let Some(e) = c.vs.get(f) {
                vsm.insert(f.clone(), json!({ "g": e.g, "wr": pct(e.w, e.g) }));
            }
        }
        champs.insert(
            n.clone(),
            json!({ "g": c.g, "wr": pct(c.w, c.g), "items": top(&c.items, 8, 3), "keys": top(&c.keys, 2, 1), "spells": top(&c.spells, 2, 1), "skills": top(&c.skills, 1, 1), "vs": vsm }),
        );
    }
    json!({ "patch": db.patch, "matches": db.matches, "champs": champs })
}

pub fn ladder(db: &Db) -> Value {
    let rows: Vec<Value> = db
        .ladder
        .iter()
        .enumerate()
        .map(|(i, e)| {
            let pl = db.players.get(&e.puuid);
            let tot = e.w + e.l;
            let champs: Vec<Value> = pl
                .map(|p| {
                    let mut v: Vec<(&String, &i64)> = p.c.iter().collect();
                    v.sort_by(|a, b| b.1.cmp(a.1));
                    v.into_iter().take(3).map(|(n, g)| json!({ "n": n, "g": g })).collect()
                })
                .unwrap_or_default();
            json!({
                "rank": i + 1, "lp": e.lp, "w": e.w, "l": e.l, "wr": if tot > 0 { pct(e.w, tot) } else { 0.0 },
                "name": pl.map(|p| p.n.clone()).unwrap_or_default(), "tag": pl.map(|p| p.t.clone()).unwrap_or_default(), "champs": champs
            })
        })
        .collect();
    Value::Array(rows)
}

/// parties gardees par one-trick suivi, et en tout par champion (les plus anciennes partent d'abord)
pub const OTP_GAMES_PER_PLAYER: usize = 20;
pub const OTP_GAMES_PER_CHAMP: usize = 600;
/// Ajoute une partie d'OTP a la liste du champion : sans doublon (meme id), la plus recente en tete, au plus
/// OTP_GAMES_PER_PLAYER par joueur (le build « des plus haut classes et des plus assidus » du site en a besoin)
/// et OTP_GAMES_PER_CHAMP en tout. Avant le 2026-12-13 : 100 par champion tous joueurs confondus.
pub fn keep_otp_game(list: &mut Vec<OtpGame>, g: OtpGame) {
    if !g.id.is_empty() && list.iter().any(|x| x.id == g.id) {
        return;
    }
    list.push(g);
    list.sort_by(|a, b| b.at.cmp(&a.at));
    let mut seen: std::collections::HashMap<String, usize> = Default::default();
    list.retain(|x| {
        let n = seen.entry(format!("{}#{}", x.n.to_lowercase(), x.t.to_lowercase())).or_insert(0);
        *n += 1;
        *n <= OTP_GAMES_PER_PLAYER
    });
    list.truncate(OTP_GAMES_PER_CHAMP);
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn parties_otp_par_joueur() {
        let mut l = vec![];
        let g = |id: usize, n: &str, at: i64| OtpGame { id: format!("EUW1_{id}"), n: n.into(), t: "EUW".into(), at, ..Default::default() };
        // 30 parties d'un joueur : les 20 plus recentes restent
        for i in 0..30 {
            keep_otp_game(&mut l, g(i, "Alpha", i as i64));
        }
        assert_eq!(l.len(), OTP_GAMES_PER_PLAYER);
        assert_eq!(l[0].at, 29);
        assert_eq!(l.last().unwrap().at, 10);
        // doublon ignore ; un autre joueur garde ses parties
        keep_otp_game(&mut l, g(29, "Alpha", 29));
        keep_otp_game(&mut l, g(100, "beta", 5));
        assert_eq!(l.len(), OTP_GAMES_PER_PLAYER + 1);
        // plafond par champion
        for i in 0..1000 {
            keep_otp_game(&mut l, g(1000 + i, &format!("P{}", i % 60), 100 + i as i64));
        }
        assert!(l.len() <= OTP_GAMES_PER_CHAMP);
        assert!(l.windows(2).all(|w| w[0].at >= w[1].at));
        // ancien stats.json : une liste de parties sans les champs recents se lit toujours
        let old: Vec<OtpGame> = serde_json::from_str(r#"[{"id":"EUW1_1","n":"A","t":"B","win":true,"k":3}]"#).unwrap();
        assert_eq!(old[0].k, 3);
    }
    #[test]
    fn fenetre_des_deux_derniers_patchs() {
        let mut s = IndexMap::new();
        assert_eq!(window_start(&s), None);
        note_patch_start(&mut s, "16.24", 2_000_000);
        assert_eq!(window_start(&s), Some(2_000_000 - 14 * 86400));
        note_patch_start(&mut s, "16.23", 1_000_000);
        note_patch_start(&mut s, "16.23", 900_000); // partie plus ancienne du meme patch : le debut recule
        note_patch_start(&mut s, "16.23", 950_000);
        assert_eq!(window_start(&s), Some(900_000));
        note_patch_start(&mut s, "16.9", 100); // 16.9 < 16.23 (ordre numerique, pas texte)
        assert_eq!(window_start(&s), Some(900_000));
        note_patch_start(&mut s, "17.1", 3_000_000);
        assert_eq!(window_start(&s), Some(2_000_000));
        note_patch_start(&mut s, "17.2", 4_000_000);
        assert_eq!(s.len(), 4);
        assert!(!s.contains_key("16.9"));
        note_patch_start(&mut s, "17.2", 0); // horodatage absent : ignore
        assert_eq!(s["17.2"], 4_000_000);
    }
    // Verifie que les statistiques deja collectees par DPMapp se relisent a l'identique (ATM_DATA = dossier de DPMapp)
    #[test]
    fn relit_les_donnees_dpmapp() {
        let Ok(d) = std::env::var("ATM_DATA") else { return };
        let f = PathBuf::from(&d).join("stats.json");
        let raw: Value = serde_json::from_str(&std::fs::read_to_string(&f).unwrap()).unwrap();
        let db: Db = serde_json::from_value(raw.clone()).expect("stats.json illisible");
        assert_eq!(db.matches, raw["matches"].as_i64().unwrap());
        assert_eq!(db.champs.len(), raw["champs"].as_object().unwrap().len());
        assert_eq!(db.players.len(), raw["players"].as_object().unwrap().len());
        // aller-retour : rien de perdu
        let back = serde_json::to_value(&db).unwrap();
        for k in ["patch", "matches", "champs", "players", "ladder", "modes"] {
            assert_eq!(back[k], raw[k], "difference sur {k}");
        }
        println!(
            "stats : patch {} · {} parties · {} champions · {} joueurs · modes {:?}",
            db.patch,
            db.matches,
            db.champs.len(),
            db.players.len(),
            db.modes.keys().collect::<Vec<_>>()
        );
        let c: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(PathBuf::from(&d).join("riot-cache.json")).unwrap()).unwrap();
        let n = c["matches"].as_object().unwrap().len();
        let parsed: IndexMap<String, crate::riot::Trim> = serde_json::from_value(c["matches"].clone()).unwrap();
        assert_eq!(parsed.len(), n);
        println!("cache riot : {n} parties");
    }
}

// ---------------------------------------------------------------- selection des champions
fn shrunk(w: i64, g: i64) -> f64 {
    (w as f64 + 0.5 * 150.0) / (g as f64 + 150.0) * 100.0
}
fn find<'a>(db: &'a Db, key: &str) -> Option<(&'a String, &'a Champ)> {
    db.champs.iter().find(|(k, _)| k.eq_ignore_ascii_case(key))
}
/// winrate (lisse) d'un champion a un poste : celui du poste s'il est connu, sinon le global
fn role_wr(c: &Champ, role: &str) -> f64 {
    match c.rw.get(role) {
        Some(e) if e.g >= 20 => shrunk(e.w, e.g),
        _ => shrunk(c.w, c.g),
    }
}
/// ecart de winrate d'un champion face a un adversaire (points de %, 0 si trop peu de parties)
fn vs_delta(c: &Champ, foe: &str) -> Option<(f64, i64)> {
    let e = c.vs.iter().find(|(k, _)| k.eq_ignore_ascii_case(foe))?.1;
    if e.g < 6 {
        return None;
    }
    // lissage vers le winrate global du champion
    let base = c.w as f64 / c.g.max(1) as f64;
    let wr = (e.w as f64 + base * 20.0) / (e.g as f64 + 20.0);
    Some(((wr - base) * 100.0, e.g))
}

/// Build complet du champion + suggestions de picks pour le role + probabilite de victoire du draft.
pub fn draft(db: &Db, me: &str, role: &str, allies: &[String], enemies: &[String], owned: &[String]) -> Value {
    let top = |m: &IndexMap<String, Wg>, n: usize, min: i64| -> Vec<Value> {
        let mut v: Vec<(&String, &Wg)> = m.iter().filter(|(k, e)| e.g >= min && k.as_str() != "0").collect();
        v.sort_by(|a, b| b.1.g.cmp(&a.1.g));
        v.into_iter().take(n).map(|(k, e)| json!({ "k": k, "g": e.g, "wr": pct(e.w, e.g) })).collect()
    };
    // ---- build de mon champion
    let build = find(db, me).map(|(name, c)| {
        // build propre au poste quand il y a assez de parties
        let r = c.rb.get(role).filter(|r| r.g >= 100);
        let (g, w) = r.map(|r| (r.g, r.w)).unwrap_or((c.g, c.w));
        let (rp, keys, sec, spells, skills, items) = match r {
            Some(r) => (&r.rp, &r.keys, &r.sec, &r.spells, &r.skills, &r.items),
            None => (&c.rp, &c.keys, &c.sec, &c.spells, &c.skills, &c.items),
        };
        let pages: Vec<Value> = {
            let mut v: Vec<(&String, &Wg)> = rp.iter().filter(|(_, e)| e.g >= 3).collect();
            v.sort_by(|a, b| b.1.g.cmp(&a.1.g));
            v.into_iter()
                .take(2)
                .filter_map(|(k, e)| {
                    let mut parts = k.split('|');
                    let (pa, pb, sh) = (parts.next()?, parts.next()?, parts.next()?);
                    let (ps, pr) = pa.split_once(':')?;
                    let (ss, sr) = pb.split_once(':')?;
                    let ids = |x: &str| -> Vec<i64> { x.split(',').filter_map(|n| n.parse().ok()).collect() };
                    let mut perks = ids(pr);
                    perks.extend(ids(sr));
                    perks.extend(ids(sh));
                    Some(json!({ "primary": ps.parse::<i64>().ok()?, "sub": ss.parse::<i64>().ok()?, "perks": perks, "g": e.g, "wr": pct(e.w, e.g), "pick": pct(e.g, g) }))
                })
                .collect()
        };
        json!({
            "champ": name, "g": g, "wr": pct(w, g), "pages": pages, "role": if r.is_some() { role } else { "" },
            "keys": top(keys, 2, 3), "sec": top(sec, 2, 3), "spells": top(spells, 2, 3),
            "skills": top(skills, 1, 1), "items": top(items, 24, 3),
        })
    });

    // ---- suggestions pour mon role, notees contre la compo ennemie
    let taken: Vec<String> = allies.iter().chain(enemies.iter()).map(|x| x.to_lowercase()).collect();
    let role_total: i64 = db.champs.values().map(|c| c.pos.get(role).copied().unwrap_or(0)).sum::<i64>().max(1);
    let mut sugg: Vec<Value> = db
        .champs
        .iter()
        .filter(|(k, c)| {
            let n = c.pos.get(role).copied().unwrap_or(0);
            !role.is_empty() && n >= 30 && n as f64 >= role_total as f64 * 0.004 && !taken.contains(&k.to_lowercase()) && (owned.is_empty() || owned.iter().any(|o| o.eq_ignore_ascii_case(k)))
        })
        .map(|(k, c)| {
            let base = role_wr(c, role);
            let vs: Vec<Value> = enemies
                .iter()
                .filter_map(|e| vs_delta(c, e).map(|(d, g)| json!({ "foe": e, "d": (d * 10.0).round() / 10.0, "g": g })))
                .collect();
            let adj: f64 = vs.iter().map(|x| x["d"].as_f64().unwrap_or(0.0)).sum::<f64>() / (vs.len().max(1) as f64);
            let pr = c.pos.get(role).copied().unwrap_or(0) as f64 / role_total as f64 * 100.0;
            let score = base + 0.6 * adj + 0.25 * pr.max(0.1).ln();
            json!({ "champ": k, "wr": (base * 10.0).round() / 10.0, "adj": (adj * 10.0).round() / 10.0, "vs": vs, "score": score, "g": c.pos.get(role) })
        })
        .collect();
    sugg.sort_by(|a, b| b["score"].as_f64().unwrap_or(0.0).partial_cmp(&a["score"].as_f64().unwrap_or(0.0)).unwrap_or(std::cmp::Ordering::Equal));
    sugg.truncate(20); // la fenetre ATMapp les reclasse selon la compo (degats, frontline)

    // ---- probabilite de victoire du draft (estimation) : force des champions + matchups connus
    let side = |team: &[String], foes: &[String]| -> (f64, usize) {
        let mut s = 0.0;
        let mut n = 0;
        for x in team {
            if let Some((_, c)) = find(db, x) {
                s += shrunk(c.w, c.g) - 50.0;
                n += 1;
                let d: Vec<f64> = foes.iter().filter_map(|f| vs_delta(c, f).map(|v| v.0)).collect();
                if !d.is_empty() {
                    s += 0.5 * d.iter().sum::<f64>() / d.len() as f64;
                }
            }
        }
        (s, n)
    };
    let (a, na) = side(allies, enemies);
    let (b, nb) = side(enemies, allies);
    let p = 1.0 / (1.0 + (-(a - b) * 0.16).exp());
    json!({
        "build": build, "suggestions": sugg, "role": role,
        "draft": if na + nb >= 2 { json!({ "p": (p * 1000.0).round() / 10.0, "allies": na, "enemies": nb }) } else { Value::Null },
        "patch": db.patch, "matches": db.matches,
    })
}

#[cfg(test)]
mod draft_test {
    #[test]
    fn draft_reel() {
        let Ok(d) = std::env::var("ATM_DATA") else { return };
        let db = super::load_db(&std::path::PathBuf::from(d).join("stats.json"));
        let v = super::draft(&db, "Ahri", "MIDDLE", &["Ahri".into(), "LeeSin".into(), "Jinx".into()], &["Zed".into(), "Darius".into()], &[]);
        println!("BUILD {}", serde_json::to_string(&v["build"]).unwrap().chars().take(500).collect::<String>());
        println!(
            "SUGG {}",
            v["suggestions"]
                .as_array()
                .unwrap()
                .iter()
                .map(|s| format!("{} {}% ({:+})", s["champ"], s["wr"], s["adj"]))
                .collect::<Vec<_>>()
                .join(" | ")
        );
        println!("DRAFT {}", v["draft"]);
    }
}

#[cfg(test)]
mod otp_tests {
    #[test]
    fn lit_une_ligne_legendstracker() {
        let h = r##"<a class="grid" href="/lol/player/Awful%20Things/Koala?region=EUW1"><span class="text-sm">4</span><span class="min-w-0"><span class="truncate">Awful Things<span class="text-gray-600 font-normal">#<!-- -->Koala</span></span><span class="shrink-0">OTP</span></span><span class="hidden sm:block text-xs font-semibold" style="color:#F4C874">CHALLENGER · 2549 LP</span><span class="hidden sm:block text-right">20</span><span class="hidden sm:block text-right text-emerald-400">55<!-- --> %</span><span class="text-right text-sm">47 %</span></a>"##;
        let v = super::parse_lt(h, "Irelia");
        assert_eq!(v.len(), 1);
        let o = &v[0];
        assert_eq!((o.n.as_str(), o.t.as_str(), o.tier.as_str(), o.lp, o.g, o.wr, o.share, o.badge.as_str()), ("Awful Things", "Koala", "CHALLENGER", 2549, 20, 55, 47, "OTP"));
    }
}

#[cfg(test)]
mod bucket_tests {
    use super::*;

    fn cs() -> CS {
        CS {
            db: Db::default(),
            seen: IndexSet::new(),
            aq: VecDeque::new(),
            cnt_ranked: 0.0,
            cnt_arena: 0.0,
            cat: Cat::Ranked,
            seed_q: VecDeque::new(),
            seeded: HashSet::new(),
            apend: VecDeque::new(),
            queues: vec![],
            zones: vec![],
            dirty: false,
            timeline: 0,
            otp_seen: IndexSet::new(),
            otp_hosts: HashSet::new(),
            ticks: vec![],
        }
    }
    /// partie classee de 30 min : Ahri (mid, gagne) contre Zed, et 8 autres joueurs
    fn game(patch: &str) -> Value {
        let pos = ["TOP", "JUNGLE", "MIDDLE", "BOTTOM", "UTILITY"];
        let blue = ["Garen", "LeeSin", "Ahri", "Jinx", "Thresh"];
        let red = ["Darius", "Vi", "Zed", "Caitlyn", "Lulu"];
        let ps: Vec<Value> = (0..10)
            .map(|i| {
                let (team, champ) = if i < 5 { (100, blue[i]) } else { (200, red[i - 5]) };
                json!({ "participantId": i + 1, "teamId": team, "championName": champ, "teamPosition": pos[i % 5], "win": i < 5, "puuid": format!("p{i}"),
                        "riotIdGameName": format!("J{i}"), "riotIdTagline": "EUW", "item0": 3089, "item1": 3020, "summoner1Id": 4, "summoner2Id": 14,
                        "perks": { "styles": [{ "style": 8100, "selections": [{ "perk": 8112 }, { "perk": 8139 }, { "perk": 8138 }, { "perk": 8135 }] }, { "style": 8200, "selections": [{ "perk": 8226 }, { "perk": 8210 }] }], "statPerks": { "offense": 5008, "flex": 5008, "defense": 5011 } } })
            })
            .collect();
        json!({ "queueId": 420, "gameDuration": 1800, "gameVersion": format!("{patch}.512.1234"), "participants": ps, "teams": [{ "bans": [{ "championId": 157 }] }, { "bans": [{ "championId": -1 }] }] })
    }
    fn band<'a>(db: &'a Db, patch: &str, b: &str) -> Option<&'a Band> {
        db.buckets.get(patch).and_then(|x| x.bands.get(b))
    }

    #[test]
    fn seaux_par_patch_et_par_rang() {
        let mut st = cs();
        // ancien agregat fige : la collecte n'y touche plus
        st.db.champs.insert("Ahri".into(), Champ { g: 500, w: 250, ..Default::default() });
        st.db.matches = 50;
        st.db.patch = "16.23".into();
        st.db.patches.insert("14.24".into(), 10);
        migrate(&mut st.db);
        assert_eq!((st.db.legacy.from.as_str(), st.db.legacy.to.as_str(), st.db.legacy.matches), ("14.24", "16.23", 50));

        assert!(CS_process(&mut st, &game("16.24"), "DIAMOND"));
        assert!(CS_process(&mut st, &game("16.24"), "EMERALD II"));
        assert!(CS_process(&mut st, &game("16.24"), "GOLD"));
        assert!(CS_process(&mut st, &game("16.24"), ""));
        assert_eq!(st.db.champs["Ahri"].g, 500, "l'ancien agregat reste fige");
        let e = band(&st.db, "16.24", atm_site::tier::E_PLUS).unwrap();
        let o = band(&st.db, "16.24", atm_site::tier::OTHER).unwrap();
        assert_eq!((e.matches, o.matches), (2, 2));
        assert_eq!((e.champs["Ahri"].g, e.champs["Ahri"].w, e.champs["Zed"].w), (2, 2, 0));
        let b = &st.db.buckets["16.24"];
        assert_eq!((b.matches, b.bans_n, b.bans["157"], b.ranks["GOLD"]), (4, 4, 4, 1));
        assert_eq!(b.tiers["DIAMOND"]["Ahri"].g, 1);
        assert_eq!(st.db.patch, "16.24");
        // face-a-face range par poste : Ahri mid contre Zed
        let mu = &e.champs["Ahri"].rb["MIDDLE"].mu["Zed"];
        assert_eq!((mu.g, mu.w), (2, 2));
        assert!(e.champs["Ahri"].mu.is_empty());

        // KEEP_PATCHES : 16.21 et plus anciens ne gardent que leur nombre de parties
        for p in ["16.22", "16.23", "16.21"] {
            CS_process(&mut st, &game(p), "MASTER");
        }
        let mut kept: Vec<&String> = st.db.buckets.keys().collect();
        kept.sort();
        assert_eq!(kept, ["16.22", "16.23", "16.24"]);
        assert_eq!(st.db.patches["16.21"], 1);
        assert!(band_champs(&mut st.db, &game("16.21"), "MASTER").is_none());
        assert!(band_champs(&mut st.db, &game("16.24"), "GOLD").is_some());
        assert_eq!(st.db.matches, 50 + 7);
    }

    #[test]
    fn chiffres_de_partie_ordre_des_objets_et_bans_du_jour() {
        let mut st = cs();
        let mut g = game("16.24");
        g["gameCreation"] = json!(86_400_000i64 * 20_000 + 5);
        g["teams"] = json!([{ "teamId": 100, "bans": [{ "championId": 157 }], "objectives": { "dragon": { "kills": 4 } } }, { "teamId": 200, "bans": [], "objectives": { "dragon": { "kills": 1 } } }]);
        let ps = g["participants"].as_array_mut().unwrap();
        ps[2]["kills"] = json!(7);
        ps[2]["challenges"] = json!({ "soloKills": 2, "killParticipation": 0.5, "teamDamagePercentage": 0.3 });
        assert!(CS_process(&mut st, &g, "DIAMOND"));
        let b = &st.db.buckets["16.24"];
        assert_eq!((b.ban_days["20000"].n, b.ban_days["20000"].c["157"]), (1, 1));
        let r = &b.bands[atm_site::tier::E_PLUS].champs["Ahri"].rb["MIDDLE"];
        assert_eq!((r.perf.n, r.perf.k, r.perf.solo, r.perf.secs), (1, 7, 2, 1800));
        assert!((r.perf.kp - 0.5).abs() < 1e-9);
        assert_eq!((r.soul.g, r.soul.w), (1, 1));
        assert_eq!(r.dur[3], [1, 1], "30 min : case 30-35");
        let zr = &b.bands[atm_site::tier::E_PLUS].champs["Zed"].rb["MIDDLE"];
        assert_eq!(zr.soul.g, 0);
        // chronologie : Ahri (1) niveau 2 avant Zed (8), objets dans l'ordre d'achat
        let ev = |t: i64, ty: &str, pid: i64, extra: Value| { let mut e = json!({ "timestamp": t, "type": ty, "participantId": pid }); for (k, v) in extra.as_object().unwrap() { e[k] = v.clone(); } e };
        let mut frames: Vec<Value> = (0..16).map(|_| json!({ "events": [], "participantFrames": {} })).collect();
        frames[1]["events"] = json!([ev(70_000, "LEVEL_UP", 3, json!({ "level": 2 })), ev(80_000, "LEVEL_UP", 8, json!({ "level": 2 }))]);
        frames[8]["events"] = json!([ev(400_000, "ITEM_PURCHASED", 3, json!({ "itemId": 3020 })), ev(600_000, "ITEM_PURCHASED", 3, json!({ "itemId": 3089 }))]);
        frames[15]["participantFrames"] = json!({ "3": { "minionsKilled": 120, "jungleMinionsKilled": 4, "totalGold": 6000, "xp": 7000 } });
        let tl = json!({ "frames": frames });
        let champs = band_champs(&mut st.db, &g, "DIAMOND").unwrap();
        perf_tl(champs, &g, &tl);
        let r = &st.db.buckets["16.24"].bands[atm_site::tier::E_PLUS].champs["Ahri"].rb["MIDDLE"];
        assert_eq!((r.perf.tn, r.perf.cs15, r.perf.gold15, r.perf.lvl2, r.perf.lvl2n), (1, 124, 6000, 1, 1));
        assert_eq!((r.slots[0]["3020"].g, r.slots[1]["3089"].w), (1, 1));
        // 31 jours : le plus ancien part
        for d in 0..31 {
            ban_day(st.db.buckets.get_mut("16.24").unwrap(), 30_000 + d, &[]);
        }
        let bd = &st.db.buckets["16.24"].ban_days;
        assert_eq!(bd.len(), BAN_DAYS);
        assert!(!bd.contains_key("20000") && !bd.contains_key("30000"));
        // ancien stats.json : un poste sans les nouveaux champs se lit toujours
        let old: RoleB = serde_json::from_str(r#"{"g":3,"w":1,"paths":[]}"#).unwrap();
        assert_eq!((old.g, old.perf.n, old.slots.len()), (3, 0, 0));
    }

    #[test]
    fn vue_par_defaut_et_repli() {
        use atm_site::tier::{default_patch, DEFAULT_MIN};
        let l = |v: &[(&str, f64)]| v.iter().map(|(p, n)| (p.to_string(), *n)).collect::<Vec<_>>();
        // patch actuel au seuil
        assert_eq!(default_patch(&l(&[("16.24", DEFAULT_MIN), ("16.23", 1e6)])).as_deref(), Some("16.24"));
        // patch actuel trop jeune : le precedent
        assert_eq!(default_patch(&l(&[("16.25", 900.0), ("16.24", DEFAULT_MIN + 1.0)])).as_deref(), Some("16.24"));
        // aucun des deux : None (ancien agregat), meme si un patch plus ancien a assez de parties
        assert_eq!(default_patch(&l(&[("16.25", 10.0), ("16.24", 10.0), ("16.23", 1e6)])), None);

        // ATMapp (lecture seule) : `champs` = Emeraude+ du patch par defaut, sinon l'ancien agregat
        let mut st = cs();
        st.db.champs.insert("Legacy".into(), Champ::default());
        for _ in 0..3 {
            CS_process(&mut st, &game("16.24"), "DIAMOND");
        }
        let mut db = st.db.clone();
        slim(&mut db);
        assert!(db.champs.contains_key("Legacy") && db.buckets.is_empty());
        st.db.buckets.get_mut("16.24").unwrap().bands.get_mut(atm_site::tier::E_PLUS).unwrap().matches = DEFAULT_MIN as i64;
        assert_eq!(view_list(&st.db), vec![("16.24".to_string(), DEFAULT_MIN)]);
        let mut db = st.db.clone();
        slim(&mut db);
        assert!(db.champs.contains_key("Ahri") && !db.champs.contains_key("Legacy"));
        // sans ancien agregat ni patch au seuil : le patch qui a le plus de parties
        let mut st = cs();
        CS_process(&mut st, &game("16.24"), "DIAMOND");
        slim(&mut st.db);
        assert_eq!(st.db.champs["Ahri"].g, 1);
    }

    #[test]
    fn cote_premiers_objectifs_et_duree() {
        let mut st = cs();
        let obj = |f: bool| json!({ "champion": { "first": f, "kills": 9 }, "tower": { "first": f, "kills": 3 }, "dragon": { "first": !f, "kills": 1 }, "baron": { "first": false, "kills": 0 } });
        // bleu gagne en 30 min avec premier sang et premiere tour ; le rouge a le premier dragon
        let mut a = game("16.24");
        a["teams"] = json!([{ "teamId": 100, "win": true, "bans": [], "objectives": obj(true) }, { "teamId": 200, "win": false, "bans": [], "objectives": obj(false) }]);
        // rouge gagne en 22 min avec premier sang et premiere tour
        let mut b = game("16.24");
        b["gameDuration"] = json!(1320);
        b["teams"] = json!([{ "teamId": 100, "win": false, "bans": [], "objectives": obj(false) }, { "teamId": 200, "win": true, "bans": [], "objectives": obj(true) }]);
        assert!(CS_process(&mut st, &a, "DIAMOND"));
        assert!(CS_process(&mut st, &b, "DIAMOND"));
        // partie sans objectifs (ancienne forme) : comptee dans matches, pas dans obj_n
        assert!(CS_process(&mut st, &game("16.24"), "DIAMOND"));
        let e = band(&st.db, "16.24", atm_site::tier::E_PLUS).unwrap();
        assert_eq!((e.matches, e.obj_n), (3, 2));
        assert_eq!(e.side, [1, 1]);
        assert_eq!((e.first["blood"], e.first["tower"], e.first["dragon"]), ([2, 2], [2, 2], [2, 0]));
        assert!(!e.first.contains_key("baron"), "baron jamais pris le premier : pas de ligne");
        assert_eq!((e.dur[6], e.dur[4], e.dur.iter().sum::<i64>()), (1, 1, 2));
        // l'ancien stats.json (sans ces champs) se relit
        let old: Band = serde_json::from_str(r#"{"matches":4,"champs":{}}"#).unwrap();
        assert_eq!((old.obj_n, old.side, old.dur[0]), (0, [0, 0], 0));
    }

    #[test]
    fn page_de_runes_et_minutes_d_achat() {
        let g = game("16.24");
        let p = &g["participants"][2];
        assert_eq!(rune_page(p).as_deref(), Some("8100:8112,8139,8138,8135|8200:8226,8210|5008,5008,5011"));
        let tl = json!({ "frames": [
            { "events": [{ "type": "ITEM_PURCHASED", "participantId": 3, "itemId": 1056, "timestamp": 2000 }] },
            { "events": [{ "type": "ITEM_PURCHASED", "participantId": 3, "itemId": 3020, "timestamp": 480000 }, { "type": "ITEM_PURCHASED", "participantId": 4, "itemId": 3089, "timestamp": 500000 }] },
            { "events": [{ "type": "ITEM_PURCHASED", "participantId": 3, "itemId": 3089, "timestamp": 845000 }] } ] });
        let (start, order) = purchases(&tl, 3);
        assert_eq!((start, order.clone()), (vec![1056], vec![3020, 3089]));
        assert_eq!(order_minutes(&tl, 3, &order), vec![8, 14]);
    }

    #[allow(non_snake_case)]
    fn CS_process(st: &mut CS, info: &Value, tier: &str) -> bool {
        Collector::process(st, info, tier, "euw1")
    }
}
