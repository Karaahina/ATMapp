// Acces a l'API Riot : limiteur de debit (cle de dev : 20 req/s et 100 req/2 min), reessai sur 429,
// petit cache memoire, et mode demo (donnees fabriquees, aucune requete).
use serde_json::Value;
use std::collections::{HashMap, VecDeque};
use std::path::PathBuf;
use std::sync::Mutex;
use std::time::{Duration, Instant};

#[derive(Debug)]
pub enum RErr {
    NoKey,
    BadKey,
    NotFound,
    Net(String),
    Http(u16),
}
impl RErr {
    pub fn message(&self) -> String {
        match self {
            RErr::NoKey => "Aucune clé Riot : lance cle-riot.bat (dans le dossier ATM App) avec ta clé du jour copiée.".into(),
            RErr::BadKey => "Clé Riot refusée ou expirée : récupère la clé du jour sur developer.riotgames.com puis lance cle-riot.bat.".into(),
            RErr::NotFound => "Introuvable chez Riot : vérifie le pseudo, le #tag et la région.".into(),
            RErr::Net(e) => format!("Impossible de joindre les serveurs Riot ({e})."),
            RErr::Http(c) => format!("Les serveurs Riot ont répondu une erreur {c}. Réessaie dans un instant."),
        }
    }
    pub fn status(&self) -> u16 {
        match self {
            RErr::NotFound => 404,
            RErr::NoKey | RErr::BadKey => 401,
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

pub struct Riot {
    http: reqwest::Client,
    key_file: Vec<PathBuf>,
    pub demo: bool,
    sent: tokio::sync::Mutex<VecDeque<Instant>>,
    mem: Mutex<HashMap<String, (Instant, Value)>>,
}

impl Riot {
    pub fn new(key_file: Vec<PathBuf>, demo: bool) -> Self {
        Riot {
            http: reqwest::Client::builder().timeout(Duration::from_secs(10)).build().expect("client http"),
            key_file,
            demo,
            sent: tokio::sync::Mutex::new(VecDeque::new()),
            mem: Mutex::new(HashMap::new()),
        }
    }

    pub fn key(&self) -> String {
        // sur un serveur : la cle peut venir de la variable d'environnement RIOT_API_KEY (jamais dans le code)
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

    /// Attend qu'une requete soit permise par les deux fenetres de la cle de dev (marge de securite incluse).
    async fn slot(&self) {
        loop {
            let wait = {
                let mut q = self.sent.lock().await;
                let now = Instant::now();
                while q.front().map(|t| now.duration_since(*t) > Duration::from_secs(121)).unwrap_or(false) {
                    q.pop_front();
                }
                let last_sec = q.iter().filter(|t| now.duration_since(**t) < Duration::from_secs(1)).count();
                if q.len() < 95 && last_sec < 18 {
                    q.push_back(now);
                    return;
                }
                if q.len() >= 95 {
                    (*q.front().unwrap() + Duration::from_secs(121)).saturating_duration_since(now)
                } else {
                    Duration::from_millis(80)
                }
            };
            tokio::time::sleep(wait.max(Duration::from_millis(20))).await;
        }
    }

    /// GET sur l'API Riot. `ttl` : duree de vie du cache memoire (None = pas de cache).
    pub async fn get(&self, host: &str, path: &str, ttl: Option<Duration>) -> Result<Value, RErr> {
        let url = format!("https://{host}{path}");
        if let Some(t) = ttl {
            if let Some((at, v)) = self.mem.lock().unwrap().get(&url) {
                if at.elapsed() < t {
                    return Ok(v.clone());
                }
            }
        }
        let v = if self.demo { crate::fake::respond(path).ok_or(RErr::NotFound)? } else { self.fetch(&url).await? };
        if ttl.is_some() {
            let mut m = self.mem.lock().unwrap();
            if m.len() > 3000 {
                m.clear();
            }
            m.insert(url, (Instant::now(), v.clone()));
        }
        Ok(v)
    }

    async fn fetch(&self, url: &str) -> Result<Value, RErr> {
        let key = self.key();
        if key.is_empty() {
            return Err(RErr::NoKey);
        }
        for _ in 0..4 {
            self.slot().await;
            let r = self.http.get(url).header("X-Riot-Token", &key).send().await.map_err(|e| RErr::Net(e.to_string()))?;
            match r.status().as_u16() {
                200 => return r.json::<Value>().await.map_err(|e| RErr::Net(e.to_string())),
                404 => return Err(RErr::NotFound),
                401 | 403 => return Err(RErr::BadKey),
                429 => {
                    let s = r.headers().get("retry-after").and_then(|h| h.to_str().ok()).and_then(|s| s.parse::<u64>().ok()).unwrap_or(5);
                    eprintln!("Riot : limite atteinte, pause {s} s");
                    tokio::time::sleep(Duration::from_secs(s.clamp(1, 120))).await;
                }
                500..=599 => tokio::time::sleep(Duration::from_millis(800)).await,
                c => return Err(RErr::Http(c)),
            }
        }
        Err(RErr::Http(429))
    }
}
