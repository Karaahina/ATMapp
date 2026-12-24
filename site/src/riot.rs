// Acces a l'API Riot : limiteur de debit (cle de dev : 20 req/s et 100 req/2 min), reessai sur 429,
// petit cache memoire, et mode demo (donnees fabriquees, aucune requete).
use serde_json::Value;
use std::collections::{HashMap, VecDeque};
use std::path::PathBuf;
use std::sync::Mutex;
use std::time::{Duration, Instant};

#[derive(Debug, Clone)]
pub enum RErr {
    NoKey,
    BadKey,
    NotFound,
    Net(String),
    Http(u16),
    /// limite de la cle atteinte (cle partagee avec Collector) : secondes avant de reessayer
    Limited(u64),
}
impl RErr {
    pub fn message(&self) -> String {
        match self {
            // lu par tous les visiteurs : ni nom de fichier ni consigne pour l'exploitant (cle du jour : cle-riot.bat)
            RErr::NoKey | RErr::BadKey => crate::i18n::t("Profils, classements et parties en direct indisponibles pour le moment : notre accès à l'API de Riot Games est coupé. Les builds, la tier list et les matchups restent consultables.", "Profiles, ladders and live games are unavailable for now: our access to the Riot Games API is down. Builds, the tier list and matchups still work.").into(),
            RErr::NotFound => crate::i18n::t("Introuvable chez Riot : vérifie le pseudo, le #tag et la région.", "Riot couldn't find it: check the name, the #tag and the region.").into(),
            RErr::Net(e) => l!("Impossible de joindre les serveurs Riot ({e}).", "Can't reach Riot's servers ({e})."),
            RErr::Http(c) => l!("Les serveurs Riot ont répondu une erreur {c}. Réessaie dans un instant.", "Riot's servers returned error {c}. Try again in a moment."),
            RErr::Limited(s) => l!("Actualisation dans {s} s : la limite de requêtes Riot est atteinte.", "Refreshing in {s}s: the Riot API rate limit is reached."),
        }
    }
    pub fn status(&self) -> u16 {
        match self {
            RErr::NotFound => 404,
            RErr::NoKey | RErr::BadKey => 401,
            RErr::Limited(_) => 503,
            _ => 502,
        }
    }
}

pub fn regional(platform: &str) -> &'static str {
    match platform {
        "euw1" | "eun1" | "tr1" | "ru" | "me1" => "europe",
        "na1" | "br1" | "la1" | "la2" => "americas",
        "kr" | "jp1" => "asia",
        "oc1" | "sg2" | "tw2" | "vn2" | "ph2" | "th2" => "sea",
        _ => "europe",
    }
}
pub const PLATFORMS: [&str; 15] = ["euw1", "eun1", "na1", "kr", "br1", "la1", "la2", "oc1", "tr1", "ru", "jp1", "me1", "sg2", "tw2", "vn2"];

/// Limites de la cle (dev : 20 req/s, 100 req/2 min), avec une petite marge. Cle de production :
/// ATM_RIOT_PER_S et ATM_RIOT_PER_2MIN les relevent.
fn limits() -> (usize, usize) {
    let env = |k: &str, d: usize| std::env::var(k).ok().and_then(|v| v.trim().parse::<usize>().ok()).filter(|v| *v > 0).unwrap_or(d);
    (env("ATM_RIOT_PER_S", 20) * 9 / 10, env("ATM_RIOT_PER_2MIN", 100) * 95 / 100)
}
/// Part de ces limites que les requetes d'arriere-plan (classement, « Regarder », images, timelines) peuvent
/// prendre : le reste est toujours libre pour ce qu'un visiteur attend (profil, partie en direct, recherche).
const LOW_SHARE: usize = 60;

pub struct Riot {
    http: reqwest::Client,
    key_file: Vec<PathBuf>,
    pub demo: bool,
    sent: tokio::sync::Mutex<VecDeque<Instant>>,
    /// pause imposee par Riot (429, cle partagee avec Collector) : rien ne part avant
    blocked: Mutex<Option<Instant>>,
    mem: Mutex<HashMap<String, (Instant, Value)>>,
}

impl Riot {
    pub fn new(key_file: Vec<PathBuf>, demo: bool) -> Self {
        Riot {
            http: reqwest::Client::builder().timeout(Duration::from_secs(10)).build().expect("client http"),
            key_file,
            demo,
            sent: tokio::sync::Mutex::new(VecDeque::new()),
            blocked: Mutex::new(None),
            mem: Mutex::new(HashMap::new()),
        }
    }

    pub fn key(&self) -> String {
        // sur un serveur : la cle peut venir de la variable d'environnement RIOT_API_KEY (jamais dans le code)
        #[cfg(feature = "keyfile")]
        if let Ok(k) = std::env::var("RIOT_API_KEY") {
            if !k.trim().is_empty() {
                return k.trim().to_string();
            }
        }
        for f in &self.key_file {
            if let Ok(k) = std::fs::read_to_string(f) {
                let k = k.trim().to_string();
                if !k.is_empty() {
                    return k;
                }
            }
        }
        String::new()
    }

    /// Secondes avant que `n` requetes puissent partir (0 = tout de suite). Sert a dire « actualisation
    /// dans X s » au lieu de faire attendre une page.
    pub fn wait_secs(&self, n: usize) -> u64 {
        let now = Instant::now();
        let block = self.blocked.lock().unwrap().map(|t| t.saturating_duration_since(now)).unwrap_or_default();
        let window = match self.sent.try_lock() {
            Ok(q) => {
                let recent: Vec<Instant> = q.iter().copied().filter(|t| now.duration_since(*t) <= Duration::from_secs(121)).collect();
                let over = (recent.len() + n).saturating_sub(limits().1);
                if over == 0 { Duration::ZERO } else { recent.get(over - 1).map(|t| (*t + Duration::from_secs(121)).saturating_duration_since(now)).unwrap_or_default() }
            }
            Err(_) => Duration::ZERO,
        };
        let w = block.max(window);
        if w.is_zero() { 0 } else { w.as_secs() + 1 }
    }

    /// Attend qu'une requete soit permise par les deux fenetres de la cle de dev (marge de securite incluse).
    async fn slot(&self, low: bool) {
        let (per_s, per_2m) = limits();
        let (per_s, per_2m) = if low { (per_s * LOW_SHARE / 100, per_2m * LOW_SHARE / 100) } else { (per_s, per_2m) };
        loop {
            let block = self.blocked.lock().unwrap().map(|t| t.saturating_duration_since(Instant::now())).unwrap_or_default();
            if !block.is_zero() {
                tokio::time::sleep(block).await;
            }
            let wait = {
                let mut q = self.sent.lock().await;
                let now = Instant::now();
                while q.front().map(|t| now.duration_since(*t) > Duration::from_secs(121)).unwrap_or(false) {
                    q.pop_front();
                }
                let last_sec = q.iter().filter(|t| now.duration_since(**t) < Duration::from_secs(1)).count();
                if q.len() < per_2m && last_sec < per_s {
                    q.push_back(now);
                    return;
                }
                if q.len() >= per_2m {
                    (q[q.len() - per_2m] + Duration::from_secs(121)).saturating_duration_since(now)
                } else {
                    Duration::from_millis(80)
                }
            };
            tokio::time::sleep(wait.max(Duration::from_millis(20))).await;
        }
    }

    /// GET sur l'API Riot. `ttl` : duree de vie du cache memoire (None = pas de cache).
    pub async fn get(&self, host: &str, path: &str, ttl: Option<Duration>) -> Result<Value, RErr> {
        self.get_p(host, path, ttl, false).await
    }
    /// Comme get, en arriere-plan : passe apres les requetes des visiteurs
    pub async fn get_low(&self, host: &str, path: &str, ttl: Option<Duration>) -> Result<Value, RErr> {
        self.get_p(host, path, ttl, true).await
    }
    async fn get_p(&self, host: &str, path: &str, ttl: Option<Duration>, low: bool) -> Result<Value, RErr> {
        let url = format!("https://{host}{path}");
        if let Some(t) = ttl {
            if let Some((at, v)) = self.mem.lock().unwrap().get(&url) {
                if at.elapsed() < t {
                    return Ok(v.clone());
                }
            }
        }
        let v = if self.demo { crate::fake::respond(path).ok_or(RErr::NotFound)? } else { self.fetch(&url, low).await? };
        if ttl.is_some() {
            let mut m = self.mem.lock().unwrap();
            if m.len() > 3000 {
                m.clear();
            }
            m.insert(url, (Instant::now(), v.clone()));
        }
        Ok(v)
    }

    async fn fetch(&self, url: &str, low: bool) -> Result<Value, RErr> {
        let key = self.key();
        if key.is_empty() {
            return Err(RErr::NoKey);
        }
        for _ in 0..4 {
            self.slot(low).await;
            let r = self.http.get(url).header("X-Riot-Token", &key).send().await.map_err(|e| RErr::Net(e.to_string()))?;
            match r.status().as_u16() {
                200 => return r.json::<Value>().await.map_err(|e| RErr::Net(e.to_string())),
                404 => return Err(RErr::NotFound),
                401 | 403 => return Err(RErr::BadKey),
                429 => {
                    let s = r.headers().get("retry-after").and_then(|h| h.to_str().ok()).and_then(|s| s.parse::<u64>().ok()).unwrap_or(5);
                    eprintln!("Riot : limite atteinte, pause {s} s");
                    let s = s.clamp(1, 120);
                    *self.blocked.lock().unwrap() = Some(Instant::now() + Duration::from_secs(s));
                    // un visiteur attend : plutot que de le faire patienter une minute, on lui donne le delai
                    if !low && s > 3 {
                        return Err(RErr::Limited(s));
                    }
                }
                500..=599 => tokio::time::sleep(Duration::from_millis(800)).await,
                c => return Err(RErr::Http(c)),
            }
        }
        Err(RErr::Http(429))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn wait_follows_the_2min_window() {
        let r = Riot::new(vec![], true);
        assert_eq!(r.wait_secs(5), 0);
        {
            let mut q = r.sent.try_lock().unwrap();
            for _ in 0..limits().1 {
                q.push_back(Instant::now());
            }
        }
        assert!(r.wait_secs(1) > 100);
        let r = Riot::new(vec![], true);
        *r.blocked.lock().unwrap() = Some(Instant::now() + Duration::from_secs(30));
        assert!((29..=31).contains(&r.wait_secs(1)));
    }
}
