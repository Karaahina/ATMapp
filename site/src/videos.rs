// Videos de Challengers : liste de TOUTES les videos des chaines YouTube choisies (donnees/chaines-youtube.txt),
// lue avec yt-dlp SANS rien telecharger (seulement titre, identifiant, duree, description), rangee par champion
// et par matchup d'apres le titre. Les videos se regardent ensuite avec le lecteur YouTube officiel.
use serde_json::{json, Value};
use std::path::PathBuf;
use std::sync::Mutex;
use std::time::{Duration, Instant};

pub const DEFAULT_CHANNEL: &str = "https://www.youtube.com/channel/UCsVz2qkd_oGXGC66fcH4SFA";

pub struct Videos {
    file: PathBuf,
    channels_file: PathBuf,
    pub list: Mutex<Vec<Value>>,
    pub state: Mutex<(bool, Option<Instant>, String)>, // en cours, derniere mise a jour, message
    /// videos en cours de lecture par un des travailleurs de descriptions
    claimed: Mutex<std::collections::HashSet<String>>,
}

impl Videos {
    pub fn new(cache: PathBuf, data: PathBuf) -> Self {
        let file = cache.join("videos.json");
        let _ = LOG_FILE.set(cache.join("videos.log"));
        let list = std::fs::read_to_string(&file).ok().and_then(|s| serde_json::from_str::<Vec<Value>>(&s).ok()).unwrap_or_default();
        let channels_file = data.join("chaines-youtube.txt");
        if !channels_file.exists() {
            let _ = std::fs::write(
                &channels_file,
                format!("# Chaines YouTube dont ATMapp liste toutes les videos (une adresse par ligne).\n{DEFAULT_CHANNEL}\n"),
            );
        }
        Videos { file, channels_file, list: Mutex::new(list), state: Mutex::new((false, None, String::new())), claimed: Mutex::new(Default::default()) }
    }

    pub fn channels(&self) -> Vec<String> {
        std::fs::read_to_string(&self.channels_file)
            .unwrap_or_default()
            .lines()
            .map(|l| l.trim().to_string())
            .filter(|l| l.starts_with("http"))
            .collect()
    }

    /// yt-dlp : installe avec winget (dans le PATH) ou dans le dossier des raccourcis de winget
    fn ytdlp() -> Option<PathBuf> {
        let mut c: Vec<PathBuf> = vec![];
        if let Ok(la) = std::env::var("LOCALAPPDATA") {
            c.push(PathBuf::from(&la).join("Microsoft").join("WinGet").join("Links").join("yt-dlp.exe"));
        }
        if let Ok(path) = std::env::var("PATH") {
            for d in std::env::split_paths(&path) {
                c.push(d.join(if cfg!(windows) { "yt-dlp.exe" } else { "yt-dlp" }));
            }
        }
        c.into_iter().find(|p| p.is_file())
    }

    async fn run(args: &[&str]) -> Result<String, String> {
        let exe = Self::ytdlp().ok_or("yt-dlp n'est pas installé : lance installer-ytdlp.bat.")?;
        let mut cmd = tokio::process::Command::new(exe);
        cmd.args(args).kill_on_drop(true);
        #[cfg(windows)]
        {
            cmd.creation_flags(0x0800_0000); // pas de fenetre de console
        }
        let out = tokio::time::timeout(Duration::from_secs(120), cmd.output()).await.map_err(|_| "yt-dlp a mis trop de temps".to_string())?.map_err(|e| e.to_string())?;
        if !out.status.success() && out.stdout.is_empty() {
            return Err(String::from_utf8_lossy(&out.stderr).lines().last().unwrap_or("erreur yt-dlp").to_string());
        }
        Ok(String::from_utf8_lossy(&out.stdout).to_string())
    }

    /// Met a jour la liste : TOUTES les videos de chaque chaine (titres, lus au fil de l'eau et enregistres
    /// tous les 2000 titres), puis les descriptions (joueur, rang, LP) par le travailleur `descriptions`.
    /// Une chaine deja lue en entier s'arrete des que 400 videos deja connues se suivent (mise a jour rapide).
    pub async fn refresh(&self, names: Vec<(String, String)>) {
        {
            let mut st = self.state.lock().unwrap();
            if st.0 {
                return;
            }
            st.0 = true;
            st.2 = "Lecture des chaînes YouTube…".into();
        }
        let done_file = self.file.with_file_name("videos-chaines-finies.txt");
        let mut done: Vec<String> = std::fs::read_to_string(&done_file).unwrap_or_default().lines().map(String::from).collect();
        let mut msg = String::new();
        let mut seen_urls: Vec<String> = vec![];
        for ch in self.channels() {
            let url = if ch.contains("/videos") || ch.contains("playlist") { ch.clone() } else { format!("{}/videos", ch.trim_end_matches('/')) };
            if seen_urls.contains(&url) {
                continue;
            }
            seen_urls.push(url.clone());
            let full_before = done.contains(&url);
            match self.list_channel(&url, &names, full_before).await {
                Ok((n, complete)) => {
                    log_line(&format!("Videos : {n} titres lus sur {url}{}", if complete { " (chaine entiere)" } else { "" }));
                    if complete && !full_before {
                        done.push(url.clone());
                        let _ = std::fs::write(&done_file, done.join("\n"));
                    }
                }
                Err(e) => {
                    log_line(&format!("Videos : {url} : {e}"));
                    msg = e;
                }
            }
        }
        self.save();
        let total = self.list.lock().unwrap().len();
        {
            let mut st = self.state.lock().unwrap();
            st.0 = false;
            st.1 = Some(Instant::now());
            st.2 = if total > 0 { format!("{total} vidéos") } else { msg };
        }
    }

    fn save(&self) {
        let l = self.list.lock().unwrap();
        let tmp = self.file.with_extension("json.tmp");
        if std::fs::write(&tmp, serde_json::to_string(&*l).unwrap_or_default()).is_ok() {
            let _ = std::fs::rename(&tmp, &self.file);
        }
    }

    /// Lit une chaine ligne par ligne (yt-dlp --flat-playlist), sans limite de temps tant que des titres arrivent.
    async fn list_channel(&self, url: &str, names: &[(String, String)], quick: bool) -> Result<(usize, bool), String> {
        use tokio::io::AsyncBufReadExt;
        let exe = Self::ytdlp().ok_or("yt-dlp n'est pas installé : lance installer-ytdlp.bat.")?;
        let mut cmd = tokio::process::Command::new(exe);
        cmd.args(["--flat-playlist", "--dump-json", "--no-warnings", "--ignore-errors", "--lazy-playlist", url])
            .stdout(std::process::Stdio::piped())
            .stderr(std::process::Stdio::piped())
            .kill_on_drop(true);
        #[cfg(windows)]
        {
            cmd.creation_flags(0x0800_0000);
        }
        let mut child = cmd.spawn().map_err(|e| e.to_string())?;
        let mut lines = tokio::io::BufReader::new(child.stdout.take().ok_or("pas de sortie")?).lines();
        let mut stderr = child.stderr.take();
        let index: std::collections::HashMap<String, usize> =
            self.list.lock().unwrap().iter().enumerate().filter_map(|(i, v)| Some((v["id"].as_str()?.to_string(), i))).collect();
        let (mut n, mut new, mut known_run) = (0usize, 0usize, 0usize);
        let mut fresh: Vec<Value> = vec![];
        let mut complete = true;
        loop {
            let line = match tokio::time::timeout(Duration::from_secs(180), lines.next_line()).await {
                Ok(Ok(Some(l))) => l,
                Ok(Ok(None)) => break,
                Ok(Err(e)) => return Err(e.to_string()),
                Err(_) => {
                    complete = false;
                    break; // plus rien depuis 3 min : on garde ce qui est lu
                }
            };
            let Ok(v) = serde_json::from_str::<Value>(&line) else { continue };
            let Some(id) = v["id"].as_str() else { continue };
            n += 1;
            if index.contains_key(id) {
                known_run += 1;
                if quick && known_run >= 400 {
                    let _ = child.kill().await;
                    break;
                }
                continue;
            }
            known_run = 0;
            new += 1;
            fresh.push(entry(&v, names));
            if fresh.len() >= 2000 {
                self.list.lock().unwrap().extend(fresh.drain(..));
                self.save();
            }
            if n % 500 == 0 {
                self.state.lock().unwrap().2 = format!("{n} vidéos lues, {new} nouvelles…");
            }
        }
        if !fresh.is_empty() {
            self.list.lock().unwrap().extend(fresh);
        }
        // les plus recentes d'abord
        self.list.lock().unwrap().sort_by(|a, b| b["ts"].as_i64().unwrap_or(0).cmp(&a["ts"].as_i64().unwrap_or(0)));
        if n == 0 {
            let mut err = String::new();
            if let Some(e) = stderr.as_mut() {
                use tokio::io::AsyncReadExt;
                let _ = tokio::time::timeout(Duration::from_secs(5), e.read_to_string(&mut err)).await;
            }
            return Err(err.lines().filter(|l| !l.trim().is_empty()).last().unwrap_or("aucune vidéo lue").to_string());
        }
        Ok((n, complete))
    }

    /// Descriptions des videos (joueur « Nom@TAG », rang, LP) : une video toutes les 3 s, les plus recentes d'abord, sans fin.
    /// Les joueurs trouves vont dans donnees/joueurs-videos.json : Collector lit ensuite leurs parties avec ta cle Riot.
    pub async fn descriptions(&self, players_file: PathBuf, worker: usize) {
        let mut fails = 0u32;
        // descriptions deja lues : on (re)tire les infos
        if worker == 0 {
            for x in self.list.lock().unwrap().iter_mut() {
                // descriptions marquees vides a cause du blocage YouTube : on les relira
                if x["desc"].as_str() == Some("") {
                    x["desc"] = Value::Null;
                }
                if x["player"].is_null() {
                    enrich(x);
                }
            }
            self.export_players(&players_file);
        }
        loop {
            let next = {
                let l = self.list.lock().unwrap();
                let mut c = self.claimed.lock().unwrap();
                let id = l.iter().filter(|v| v["desc"].is_null() && !v["champ"].is_null()).filter_map(|v| v["id"].as_str()).find(|id| !c.contains(*id)).map(String::from);
                if let Some(i) = &id {
                    c.insert(i.clone());
                }
                id
            };
            let Some(id) = next else {
                tokio::time::sleep(Duration::from_secs(600)).await;
                continue;
            };
            let url = format!("https://www.youtube.com/watch?v={id}");
            // cookies YouTube exportes par toi (donnees\youtube-cookies.txt) : YouTube bloque beaucoup moins
            let cookies = self.channels_file.with_file_name("youtube-cookies.txt");
            let ck = cookies.to_string_lossy().to_string();
            let mut args: Vec<&str> = vec!["--skip-download", "--dump-json", "--no-warnings", "--no-playlist", "--ignore-no-formats-error"];
            if cookies.is_file() {
                args.extend(["--cookies", ck.as_str()]);
            }
            args.push(&url);
            match Self::run(&args).await {
                Ok(out) => {
                    fails = 0;
                    let v = serde_json::from_str::<Value>(out.lines().next().unwrap_or("")).unwrap_or(Value::Null);
                    let desc: String = v["description"].as_str().unwrap_or("").chars().take(1500).collect();
                    let mut l = self.list.lock().unwrap();
                    if let Some(x) = l.iter_mut().find(|x| x["id"].as_str() == Some(&id)) {
                        x["desc"] = json!(desc);
                        if !v["timestamp"].is_null() {
                            x["ts"] = v["timestamp"].clone();
                        }
                        enrich(x);
                    }
                }
                Err(e) => {
                    self.claimed.lock().unwrap().remove(&id);
                    // YouTube demande de prouver qu'on n'est pas un robot : on ne marque rien et on se calme 2 h
                    if e.contains("not a bot") || e.contains("429") || e.contains("Too Many") {
                        log_line("Descriptions : YouTube freine (verification anti-robot), pause de 2 h.");
                        tokio::time::sleep(Duration::from_secs(7200)).await;
                        continue;
                    }
                    log_line(&format!("Description {id} : {}", e.chars().take(200).collect::<String>()));
                    // video privee / supprimee : on la marque ; trop d'echecs de suite = on attend
                    fails += 1;
                    if let Some(x) = self.list.lock().unwrap().iter_mut().find(|x| x["id"].as_str() == Some(&id)) {
                        x["desc"] = json!("");
                    }
                    if fails >= 5 {
                        tokio::time::sleep(Duration::from_secs(900)).await;
                        fails = 0;
                    }
                }
            }
            self.claimed.lock().unwrap().remove(&id);
            let n_done = self.list.lock().unwrap().iter().filter(|v| !v["desc"].is_null()).count();
            if worker == 0 && n_done % 50 < 3 {
                self.save();
                self.export_players(&players_file);
            }
            // rythme doux : YouTube bloque les lectures trop rapprochees
            tokio::time::sleep(Duration::from_secs(5)).await;
        }
    }

    /// Joueurs des videos (nom, tag, serveur, champion, rang, LP) pour Collector
    fn export_players(&self, file: &PathBuf) {
        let l = self.list.lock().unwrap();
        let mut seen = std::collections::HashSet::new();
        let out: Vec<Value> = l
            .iter()
            .filter(|v| v["player"].is_string() && v["champ"].is_string())
            .filter(|v| seen.insert(format!("{}#{}|{}", v["player"], v["tag"], v["champ"]).to_lowercase()))
            .map(|v| json!({ "n": v["player"], "t": v["tag"], "reg": v["reg"], "champ": v["champ"], "tier": v["tier"], "lp": v["lp"] }))
            .collect();
        let _ = std::fs::write(file, serde_json::to_string(&out).unwrap_or_default());
    }

    pub fn query(&self, champ: Option<&str>, vs: Option<&str>, limit: usize) -> Vec<Value> {
        let l = self.list.lock().unwrap();
        let eq = |a: &Value, b: &str| a.as_str().map(|x| x.eq_ignore_ascii_case(b)).unwrap_or(false);
        let mut out: Vec<Value> = l
            .iter()
            .filter(|v| champ.map(|c| eq(&v["champ"], c) || eq(&v["vs"], c)).unwrap_or(true))
            .cloned()
            .collect();
        // le matchup demande d'abord
        if let (Some(c), Some(o)) = (champ, vs) {
            out.sort_by_key(|v| !(eq(&v["champ"], c) && eq(&v["vs"], o)));
        }
        out.truncate(limit);
        out
    }
}

/// Journal des videos : cache/videos.log
static LOG_FILE: std::sync::OnceLock<PathBuf> = std::sync::OnceLock::new();
fn log_line(m: &str) {
    use std::io::Write;
    if let Some(p) = LOG_FILE.get() {
        if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(p) {
            let t = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
            let _ = writeln!(f, "{t} {m}");
        }
    }
}

/// Serveur (code Riot), rang, poste et patch d'apres le titre « Janna Support vs Pyke - KR Master Patch 25.24 »
fn meta_of(title: &str) -> (Value, Value, Value, Value) {
    const REGS: [(&str, &str); 15] = [("EUW", "euw1"), ("EUNE", "eun1"), ("KR", "kr"), ("NA", "na1"), ("BR", "br1"), ("JP", "jp1"), ("VN", "vn2"), ("TW", "tw2"), ("LAN", "la1"), ("LAS", "la2"), ("OCE", "oc1"), ("TR", "tr1"), ("SG", "sg2"), ("ME", "me1"), ("RU", "ru")];
    const TIERS: [(&str, &str); 3] = [("Challenger", "CHALLENGER"), ("Grandmaster", "GRANDMASTER"), ("Master", "MASTER")];
    const ROLES: [(&str, &str); 6] = [("Top", "TOP"), ("Jungle", "JUNGLE"), ("Mid", "MIDDLE"), ("ADC", "BOTTOM"), ("Bot", "BOTTOM"), ("Support", "UTILITY")];
    let words: Vec<&str> = title.split(|c: char| c.is_whitespace() || c == '-' || c == '|').filter(|w| !w.is_empty()).collect();
    let reg = words.iter().find_map(|w| REGS.iter().find(|(k, _)| k == w).map(|x| x.1));
    let tier = words.iter().find_map(|w| TIERS.iter().find(|(k, _)| k.eq_ignore_ascii_case(w)).map(|x| x.1));
    let before_vs = title.split(" vs ").next().unwrap_or(title);
    let role = before_vs.split_whitespace().find_map(|w| ROLES.iter().find(|(k, _)| k.eq_ignore_ascii_case(w)).map(|x| x.1));
    let patch = title.split("Patch ").nth(1).map(|p| p.split_whitespace().next().unwrap_or("").to_string()).filter(|p| !p.is_empty());
    (json!(reg), json!(tier), json!(role), json!(patch))
}

/// Joueur d'apres la description : « Played by: 잘 자#461 » (ou ancien format : played by "Nom@TAG"), et « KR Grandmaster 1499 LP »
fn player_of(desc: &str) -> Option<(String, String, i64)> {
    let lp = desc.split(" LP").next().filter(|x| x.len() < desc.len()).and_then(|x| x.split_whitespace().last()).and_then(|x| x.replace(',', "").parse().ok()).unwrap_or(0);
    let id: String = if let Some(i) = desc.find("Played by:") {
        desc[i + 10..].lines().next().unwrap_or("").trim().to_string()
    } else if let Some(i) = desc.find("played by \"") {
        let rest = &desc[i + 11..];
        rest[..rest.find('"')?].to_string()
    } else {
        return None;
    };
    let (n, t) = id.rsplit_once('#').or_else(|| id.rsplit_once('@'))?;
    if n.trim().is_empty() || t.trim().is_empty() {
        return None;
    }
    Some((n.trim().to_string(), t.trim().to_string(), lp))
}

/// Infos tirees de la description : joueur, LP, victoire, KDA, build, runes, sorts
fn enrich(x: &mut Value) {
    let desc = x["desc"].as_str().unwrap_or("").to_string();
    if desc.is_empty() {
        return;
    }
    if let Some((n, t, lp)) = player_of(&desc) {
        x["player"] = json!(n);
        x["tag"] = json!(t);
        x["lp"] = json!(lp);
    }
    let after = |key: &str| -> Option<String> {
        let i = desc.find(key)?;
        let v = desc[i + key.len()..].lines().next()?.split(" | ").next()?.trim().to_string();
        if v.is_empty() { None } else { Some(v) }
    };
    if desc.contains("(WIN)") {
        x["win"] = json!(true);
    } else if desc.contains("(LOSS)") || desc.contains("(LOSE)") {
        x["win"] = json!(false);
    }
    if let Some(k) = after("KDA: ") {
        x["kda"] = json!(k);
    }
    if let Some(b) = after("Build: ") {
        x["build"] = json!(b);
    }
    if let Some(r) = after("Runes: ") {
        x["runes"] = json!(r);
    }
    if let Some(sp) = after("Spells: ") {
        x["spells"] = json!(sp);
    }
}

/// Une video lue par --flat-playlist
fn entry(v: &Value, names: &[(String, String)]) -> Value {
    let title = v["title"].as_str().unwrap_or("").to_string();
    let chan = v["channel"].as_str().or(v["uploader"].as_str()).or(v["playlist_uploader"].as_str()).or(v["playlist_channel"].as_str()).unwrap_or("").to_string();
    let (mut champ, vs) = detect(&title, names);
    // reseau « Challenger Replays » : une chaine par champion (« Caitlyn Challenger Replays »)
    if champ.is_null() {
        champ = detect(&chan, names).0;
    }
    let (reg, tier, role, patch) = meta_of(&title);
    let mut e = json!({ "id": v["id"], "title": title, "dur": v["duration"], "channel": chan, "champ": champ, "vs": vs, "ts": v["timestamp"],
                        "reg": reg, "tier": tier, "role": role, "patch": patch });
    if let Some(d) = v["description"].as_str().filter(|d| !d.is_empty()) {
        if let Some((n, t, lp)) = player_of(d) {
            e["player"] = json!(n);
            e["tag"] = json!(t);
            e["lp"] = json!(lp);
        }
    }
    e
}

/// Champion joue et adversaire d'apres le titre : « Fiora vs Jax », « Challenger Fiora Top vs Jax », etc.
/// Le premier champion cite avant « vs » est celui joue, le premier apres est l'adversaire.
fn detect(title: &str, names: &[(String, String)]) -> (Value, Value) {
    let t = format!(" {} ", title.to_lowercase().replace(['|', '-', '(', ')', '[', ']', ',', ':', '!', '.', '?', '/', '#', '"'], " "));
    let split = [" vs ", " versus ", " contre "].iter().filter_map(|s| t.find(s)).min();
    let find_in = |part: &str| -> Option<(usize, String)> {
        names
            .iter()
            .filter_map(|(id, name)| {
                [name.to_lowercase(), id.to_lowercase()].iter().filter(|n| n.len() >= 3).filter_map(|n| part.find(&format!(" {n} ")).map(|i| (i, id.clone()))).min()
            })
            .min()
    };
    match split {
        Some(i) => (
            find_in(&t[..i + 1]).map(|x| json!(x.1)).unwrap_or(Value::Null),
            find_in(&t[i + 1..]).map(|x| json!(x.1)).unwrap_or(Value::Null),
        ),
        None => (find_in(&t).map(|x| json!(x.1)).unwrap_or(Value::Null), Value::Null),
    }
}

#[cfg(test)]
mod t {
    #[test]
    fn titres() {
        let n: Vec<(String, String)> = [("Fiora", "Fiora"), ("Jax", "Jax"), ("LeeSin", "Lee Sin"), ("MonkeyKing", "Wukong"), ("Ahri", "Ahri"), ("Kaisa", "Kai'Sa")].iter().map(|(a, b)| (a.to_string(), b.to_string())).collect();
        for t in ["Challenger Fiora vs Jax - Top", "KR Grandmaster | Lee Sin JUNGLE vs Wukong", "Ahri Mid - Patch 26.23", "Kai'Sa vs Ahri? ADC"] {
            println!("{t} => {:?}", super::detect(t, &n));
        }
        assert_eq!(super::player_of("Shen Top vs Jax — 4/5/18 (WIN) | KR Grandmaster 1499 LP\nSkin: x\n- Played by: 잘 자#461\n\nTimeline:"), Some(("잘 자".into(), "461".into(), 1499)));
        assert_eq!(super::player_of("#Janna Support played by \"물만난물고기@KR33\", KR Master 98 LP Watch more"), Some(("물만난물고기".into(), "KR33".into(), 98)));
        let m = super::meta_of("Janna Support vs Pyke - KR Master Patch 25.24");
        assert_eq!((m.0, m.1, m.2, m.3), (serde_json::json!("kr"), serde_json::json!("MASTER"), serde_json::json!("UTILITY"), serde_json::json!("25.24")));
    }
}
