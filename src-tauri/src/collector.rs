// Collecte de parties classees de haut rang via l'API Riot et calcul de statistiques locales :
// builds (objets), runes, sorts d'invocateur, ordre des competences et matchups par champion.
// Tout est stocke dans donnees/stats.json, remis a zero a chaque nouveau patch.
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

const ARENA_WINDOW: i64 = 16;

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
    queue: VecDeque<String>,
    dirty: bool,
    timeline: u64,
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
        let db = load_db(&file);
        let seen: IndexSet<String> = db.seen.iter().cloned().collect();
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
                queue: VecDeque::new(),
                dirty: false,
                timeline: 0,
            }),
            paused_until: Mutex::new(Instant::now()),
            stopped: AtomicBool::new(false),
        })
    }

    pub fn start(self: &Arc<Self>) {
        let me = self.clone();
        tauri::async_runtime::spawn(async move {
            while !me.stopped.load(Ordering::SeqCst) {
                me.step().await;
                sleep(50).await;
            }
        });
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
        json!({ "matches": st.db.matches, "patch": st.db.patch, "modes": modes, "active": self.riot.has_key() && !self.paused() })
    }
    fn emit(&self) {
        let _ = self.app.emit("collect", self.status());
    }

    pub fn save(&self) {
        let data = {
            let mut st = self.st.lock().unwrap();
            if !st.dirty {
                return;
            }
            let n = st.seen.len();
            st.db.seen = st.seen.iter().skip(n.saturating_sub(15000)).cloned().collect();
            let np = st.db.players.len();
            if np > 6000 {
                st.db.players.drain(..np - 6000);
            }
            // pages de runes : on oublie les pages vues une seule fois quand il y en a trop
            for c in st.db.champs.values_mut() {
                if c.rp.len() > 60 {
                    c.rp.retain(|_, e| e.g >= 2);
                }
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

    async fn step(&self) {
        if !self.riot.has_key() || self.paused() {
            sleep(5000).await;
            return;
        }
        // 80 % des requetes pour les parties classees, 20 % pour Arena / Mayhem (en comptant les requetes, pas les etapes)
        let (go_arena, next) = {
            let mut st = self.st.lock().unwrap();
            st.cat = Cat::Ranked;
            let any = !st.apend.is_empty() || !st.seed_q.is_empty() || !st.db.modes.is_empty() || !st.db.players.is_empty();
            if st.cnt_arena < st.cnt_ranked * 0.25 && any {
                st.cat = Cat::Arena;
                (true, None)
            } else {
                (false, st.queue.pop_front())
            }
        };
        if go_arena {
            self.arena_step().await;
            return;
        }
        let Some(pu) = next else {
            self.refill().await;
            return;
        };
        let reg = self.riot.reg();
        let ml = self.call(&reg, &format!("/lol/match/v5/matches/by-puuid/{pu}/ids?queue=420&count=20")).await;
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
                if Self::process(&mut st, info) {
                    let t = st.timeline;
                    st.timeline += 1;
                    t % 3 == 0
                } else {
                    false
                }
            };
            if take_tl {
                let t = self.call(&reg, &format!("/lol/match/v5/matches/{id}/timeline")).await;
                if t.status == 200 && t.json["info"].is_object() {
                    let mut st = self.st.lock().unwrap();
                    Self::skills(&mut st, info, &t.json["info"]);
                }
            }
        }
    }

    async fn refill(&self) {
        let mut out: Vec<String> = vec![];
        let mut ladder: Vec<LadderE> = vec![];
        let plat = self.riot.plat();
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
            if q == "challengerleagues" {
                ladder = es.clone();
            }
            es.shuffle(&mut rand::thread_rng());
            out.extend(es.into_iter().take(250).map(|e| e.puuid));
        }
        // Diamant I et II : la liste est decoupee en pages (~205 joueurs) ; on en prend une au hasard a chaque tour
        // pour varier les joueurs (retour a la page 1 si la page tiree est vide).
        for div in ["I", "II"] {
            let page = rand::Rng::gen_range(&mut rand::thread_rng(), 1..=12);
            let mut es = vec![];
            for pg in [page, 1] {
                let r = self
                    .call(&plat, &format!("/lol/league/v4/entries/RANKED_SOLO_5x5/DIAMOND/{div}?page={pg}"))
                    .await;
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
            out.extend(es.into_iter().take(250));
        }
        out.sort();
        out.dedup();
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
            st.queue = out.into();
        }
        if n == 0 {
            sleep(30000).await;
        } else {
            log(&format!("Collecte : {n} joueurs a explorer (Diamant II a Challenger)."));
        }
    }

    /// Compte une partie dans les statistiques. Renvoie true si elle a ete retenue.
    fn process(st: &mut CS, info: &Value) -> bool {
        let ps = arr(&info["participants"]);
        if vi(info, "queueId") != 420 || vf(info, "gameDuration") < 600.0 || ps.len() != 10 {
            return false;
        }
        let patch = patch_of(vs(info, "gameVersion"));
        if patch.is_empty() {
            return false;
        }
        if !st.db.patch.is_empty() && patch != st.db.patch {
            if !newer(&patch, &st.db.patch) {
                return false; // partie d'un ancien patch
            }
            log(&format!("Nouveau patch {patch} : statistiques remises a zero."));
            st.db.champs.clear();
            st.db.matches = 0;
        }
        st.db.patch = patch;
        for p in ps {
            let win = if vb(p, "win") { 1 } else { 0 };
            let name = vs(p, "championName").to_string();
            let c = st.db.champs.entry(name.clone()).or_default();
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
                *c.pos.entry(pos.to_string()).or_insert(0) += 1;
                inc(&mut c.rw, pos.to_string());
                if let Some(foe) = ps.iter().find(|q| vi(q, "teamId") != vi(p, "teamId") && vs(q, "teamPosition") == pos) {
                    inc(&mut c.vs, vs(foe, "championName").to_string());
                }
            }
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
    fn skills(st: &mut CS, info: &Value, tl: &Value) {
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
            let Some(c) = st.db.champs.get_mut(vs(p, "championName")) else { continue };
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
            let e = c.skills.entry(key).or_default();
            e.g += 1;
            e.w += if vb(p, "win") { 1 } else { 0 };
            st.dirty = true;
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
            let ml = self
                .call(&reg, &format!("/lol/match/v5/matches/by-puuid/{pu}/ids?queue={q}&count={count}"))
                .await;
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
        let mut st = self.st.lock().unwrap();
        if id.is_empty() || st.seen.contains(id) || !info.is_object() {
            return;
        }
        st.seen.insert(id.to_string());
        if vi(info, "queueId") == 420 {
            Self::process(&mut st, info);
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
        // Arena / Mayhem : les parties sont rares, donc on garde toutes celles des ARENA_WINDOW derniers patchs
        if !m.patch.is_empty() && patch != m.patch {
            let (pv, mv) = (pnum(&patch), pnum(&m.patch));
            if pv < mv {
                if mv - pv > ARENA_WINDOW {
                    return false;
                }
            } else if pv - mv > ARENA_WINDOW {
                log(&format!(
                    "{mode} : patch {patch}, anciennes statistiques ({}) trop vieilles, remises a zero.",
                    m.patch
                ));
                m.champs.clear();
                m.matches = 0;
                m.patch = patch.clone();
            }
        }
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
    let stat = |k: &String, e: &Ms| {
        (
            k.parse::<i64>().unwrap_or(0),
            e.g,
            if arena { r1(e.pl as f64 / e.g as f64) } else { 0.0 },
            pct(e.f, e.g),
        )
    };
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

#[cfg(test)]
mod tests {
    use super::*;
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
        let pages: Vec<Value> = {
            let mut v: Vec<(&String, &Wg)> = c.rp.iter().filter(|(_, e)| e.g >= 3).collect();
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
                    Some(json!({ "primary": ps.parse::<i64>().ok()?, "sub": ss.parse::<i64>().ok()?, "perks": perks, "g": e.g, "wr": pct(e.w, e.g), "pick": pct(e.g, c.g) }))
                })
                .collect()
        };
        json!({
            "champ": name, "g": c.g, "wr": pct(c.w, c.g), "pages": pages,
            "keys": top(&c.keys, 2, 3), "sec": top(&c.sec, 2, 3), "spells": top(&c.spells, 2, 3),
            "skills": top(&c.skills, 1, 1), "items": top(&c.items, 24, 3),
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
            !role.is_empty()
                && n >= 30
                && n as f64 >= role_total as f64 * 0.004
                && !taken.contains(&k.to_lowercase())
                && (owned.is_empty() || owned.iter().any(|o| o.eq_ignore_ascii_case(k)))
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
    sugg.sort_by(|a, b| {
        b["score"]
            .as_f64()
            .unwrap_or(0.0)
            .partial_cmp(&a["score"].as_f64().unwrap_or(0.0))
            .unwrap_or(std::cmp::Ordering::Equal)
    });
    sugg.truncate(6);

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
        println!("SUGG {}", v["suggestions"].as_array().unwrap().iter().map(|s| format!("{} {}% ({:+})", s["champ"], s["wr"], s["adj"])).collect::<Vec<_>>().join(" | "));
        println!("DRAFT {}", v["draft"]);
    }
}
