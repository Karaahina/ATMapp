// Videos de Challengers : les videos des chaines YouTube choisies (donnees/chaines-youtube.txt), lues par le flux RSS
// public de YouTube (titre, identifiant, date, description ; aucun outil externe, rien n'est telecharge), rangees par
// champion et par matchup d'apres le titre. Elles se regardent avec le lecteur YouTube officiel.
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
    /// identifiant des chaines donnees par @pseudo
    ids: Mutex<std::collections::HashMap<String, String>>,
    http: reqwest::Client,
}

/// etat de la lecture des chaines (ecrit en francais par la tache de fond) dans la langue de la requete
pub fn state_msg(m: &str) -> String {
    if !crate::i18n::en() {
        return m.to_string();
    }
    match m {
        "Lecture des chaînes YouTube…" => "Reading YouTube channels…".into(),
        "chaîne introuvable" => "channel not found".into(),
        _ => match m.strip_suffix(" vidéos") {
            Some(n) => format!("{n} videos"),
            None => m.to_string(),
        },
    }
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
        let http = reqwest::Client::builder().user_agent("Mozilla/5.0 (Windows NT 10.0; Win64; x64) ATMapp").timeout(Duration::from_secs(30)).build().unwrap_or_default();
        Videos { file, channels_file, list: Mutex::new(list), state: Mutex::new((false, None, String::new())), ids: Mutex::new(Default::default()), http }
    }

    pub fn channels(&self) -> Vec<String> {
        std::fs::read_to_string(&self.channels_file)
            .unwrap_or_default()
            .lines()
            .map(|l| l.trim().to_string())
            .filter(|l| l.starts_with("http"))
            .collect()
    }

    /// Adresse du flux RSS officiel de YouTube pour une chaine (/channel/UC..., @pseudo, playlist)
    async fn feed_url(&self, ch: &str) -> Result<String, String> {
        if let Some(i) = ch.find("list=") {
            let id: String = ch[i + 5..].chars().take_while(|c| c.is_ascii_alphanumeric() || *c == '_' || *c == '-').collect();
            return Ok(format!("https://www.youtube.com/feeds/videos.xml?playlist_id={id}"));
        }
        if let Some(i) = ch.find("/channel/") {
            let id: String = ch[i + 9..].chars().take_while(|c| c.is_ascii_alphanumeric() || *c == '_' || *c == '-').collect();
            return Ok(format!("https://www.youtube.com/feeds/videos.xml?channel_id={id}"));
        }
        // @pseudo ou /c/nom : l'identifiant de la chaine est dans la page (une seule lecture, gardee ensuite)
        if let Some(id) = self.ids.lock().unwrap().get(ch) {
            return Ok(format!("https://www.youtube.com/feeds/videos.xml?channel_id={id}"));
        }
        let html = self.http.get(ch).send().await.map_err(|e| e.to_string())?.text().await.map_err(|e| e.to_string())?;
        let key = "\"channelId\":\"";
        let i = html.find("<link rel=\"canonical\" href=\"https://www.youtube.com/channel/").map(|i| i + 57).or_else(|| html.find(key).map(|i| i + key.len())).ok_or("chaîne introuvable")?;
        let id: String = html[i..].chars().take_while(|c| c.is_ascii_alphanumeric() || *c == '_' || *c == '-').collect();
        if !id.starts_with("UC") {
            return Err("chaîne introuvable".into());
        }
        self.ids.lock().unwrap().insert(ch.to_string(), id.clone());
        Ok(format!("https://www.youtube.com/feeds/videos.xml?channel_id={id}"))
    }

    /// Met a jour la liste avec le flux RSS officiel de chaque chaine (ses dernieres videos, avec leur description).
    /// Les videos deja connues restent : la bibliotheque grandit a chaque lecture (toutes les 6 h).
    pub async fn refresh(&self, names: Vec<(String, String)>) {
        {
            let mut st = self.state.lock().unwrap();
            if st.0 {
                return;
            }
            st.0 = true;
            st.2 = "Lecture des chaînes YouTube…".into();
        }
        // videos gardees sans champion ou sans adversaire reconnu : relues avec la detection actuelle
        for v in self.list.lock().unwrap().iter_mut().filter(|v| v["champ"].is_null() || v["vs"].is_null()) {
            let (c, o) = detect(v["title"].as_str().unwrap_or(""), &names);
            for (k, x) in [("champ", c), ("vs", o)] {
                if v[k].is_null() {
                    v[k] = x;
                }
            }
        }
        let mut msg = String::new();
        let mut seen: Vec<String> = vec![];
        for ch in self.channels() {
            if seen.contains(&ch) {
                continue;
            }
            seen.push(ch.clone());
            match self.read_feed(&ch, &names).await {
                Ok((n, new)) => log_line(&format!("Videos : {n} lues, {new} nouvelles sur {ch}")),
                Err(e) => {
                    log_line(&format!("Videos : {ch} : {e}"));
                    msg = e;
                }
            }
            // rythme doux entre deux chaines
            tokio::time::sleep(Duration::from_millis(1500)).await;
        }
        self.list.lock().unwrap().sort_by(|a, b| b["ts"].as_i64().unwrap_or(0).cmp(&a["ts"].as_i64().unwrap_or(0)));
        self.save();
        let total = self.list.lock().unwrap().len();
        let mut st = self.state.lock().unwrap();
        st.0 = false;
        st.1 = Some(Instant::now());
        st.2 = if total > 0 { format!("{total} vidéos") } else { msg };
    }

    fn save(&self) {
        let l = self.list.lock().unwrap();
        let tmp = self.file.with_extension("json.tmp");
        if std::fs::write(&tmp, serde_json::to_string(&*l).unwrap_or_default()).is_ok() {
            let _ = std::fs::rename(&tmp, &self.file);
        }
    }

    /// Lit le flux RSS d'une chaine : identifiant, titre, date, chaine et description de chaque video
    async fn read_feed(&self, ch: &str, names: &[(String, String)]) -> Result<(usize, usize), String> {
        let url = self.feed_url(ch).await?;
        let r = self.http.get(&url).send().await.map_err(|e| e.to_string())?;
        if !r.status().is_success() {
            return Err(format!("flux RSS : erreur {}", r.status().as_u16()));
        }
        let xml = r.text().await.map_err(|e| e.to_string())?;
        let author = tag(xml.split("<entry>").next().unwrap_or(""), "name");
        let known: std::collections::HashSet<String> = self.list.lock().unwrap().iter().filter_map(|v| v["id"].as_str().map(String::from)).collect();
        let (mut n, mut fresh) = (0usize, vec![]);
        for e in xml.split("<entry>").skip(1) {
            let id = tag(e, "yt:videoId");
            if id.is_empty() {
                continue;
            }
            n += 1;
            if known.contains(&id) {
                continue;
            }
            let chan = { let a = tag(e, "name"); if a.is_empty() { author.clone() } else { a } };
            fresh.push(entry(&id, &tag(e, "title"), &chan, &tag(e, "media:description"), iso_ts(&tag(e, "published")), names));
        }
        let new = fresh.len();
        self.list.lock().unwrap().extend(fresh);
        Ok((n, new))
    }

    /// Joueurs tires des descriptions (« Played by: Nom#TAG ») : exportes pour Collector toutes les 10 min.
    /// Les descriptions arrivent avec le flux RSS, rien d'autre n'est lu.
    pub async fn descriptions(&self, players_file: PathBuf, _worker: usize) {
        loop {
            {
                let mut l = self.list.lock().unwrap();
                for x in l.iter_mut() {
                    if x["player"].is_null() {
                        enrich(x);
                    }
                }
            }
            self.export_players(&players_file);
            tokio::time::sleep(Duration::from_secs(600)).await;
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

/// Une video du flux RSS
fn entry(id: &str, title: &str, chan: &str, desc: &str, ts: Option<i64>, names: &[(String, String)]) -> Value {
    let (mut champ, vs) = detect(title, names);
    // reseau « Challenger Replays » : une chaine par champion (« Caitlyn Challenger Replays »)
    if champ.is_null() {
        champ = detect(chan, names).0;
    }
    let (reg, tier, role, patch) = meta_of(title);
    let desc: String = desc.chars().take(1500).collect();
    let mut e = json!({ "id": id, "title": title, "dur": Value::Null, "channel": chan, "champ": champ, "vs": vs, "ts": ts,
                        "reg": reg, "tier": tier, "role": role, "patch": patch, "desc": desc });
    enrich(&mut e);
    e
}

/// Contenu d'une balise XML (premiere occurrence), entites de base decodees
fn tag(xml: &str, name: &str) -> String {
    let open = format!("<{name}");
    let Some(i) = xml.find(&open) else { return String::new() };
    let Some(gt) = xml[i..].find('>') else { return String::new() };
    let body = &xml[i + gt + 1..];
    let Some(end) = body.find(&format!("</{name}>")) else { return String::new() };
    body[..end].replace("&lt;", "<").replace("&gt;", ">").replace("&quot;", "\"").replace("&#39;", "'").replace("&apos;", "'").replace("&amp;", "&").trim().to_string()
}

/// « 2026-12-10T14:03:22+00:00 » -> secondes depuis 1970 (UTC)
fn iso_ts(s: &str) -> Option<i64> {
    let n = |a: usize, b: usize| s.get(a..b)?.parse::<i64>().ok();
    let (y, m, d, hh, mm, ss) = (n(0, 4)?, n(5, 7)?, n(8, 10)?, n(11, 13)?, n(14, 16)?, n(17, 19)?);
    let (y2, m2) = if m <= 2 { (y - 1, m + 9) } else { (y, m - 3) };
    let era = y2.div_euclid(400);
    let yoe = y2 - era * 400;
    let doy = (153 * m2 + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    let days = era * 146097 + doe - 719468;
    let mut t = days * 86400 + hh * 3600 + mm * 60 + ss;
    // decalage horaire eventuel (+01:00)
    if let (Some(sign), Some(oh), Some(om)) = (s.get(19..20), n(20, 22), n(23, 25)) {
        let off = oh * 3600 + om * 60;
        t += if sign == "+" { -off } else if sign == "-" { off } else { 0 };
    }
    Some(t)
}

/// Champion joue et adversaire d'apres le titre : « Fiora vs Jax », « Challenger Fiora Top vs Jax », etc.
/// Le premier champion cite avant « vs » est celui joue, le premier apres est l'adversaire.
fn detect(title: &str, names: &[(String, String)]) -> (Value, Value) {
    // noms compares sans espace ni ponctuation, un a trois mots a la fois : « Master Yi » = MasterYi, « Dr. Mundo » = DrMundo
    let squash = |x: &str| x.to_lowercase().chars().filter(|c| c.is_alphanumeric()).collect::<String>();
    let keys: std::collections::HashMap<String, &str> = names.iter().flat_map(|(id, n)| [(squash(n), id.as_str()), (squash(id), id.as_str())]).collect();
    let low: String = title.to_lowercase().chars().filter(|c| !matches!(c, '\'' | '’' | '.')).map(|c| if c.is_alphanumeric() { c } else { ' ' }).collect();
    let w: Vec<&str> = low.split_whitespace().collect();
    let find = |p: &[&str]| -> Value { (0..p.len()).find_map(|i| (1..=3).filter(|n| i + n <= p.len()).find_map(|n| keys.get(&p[i..i + n].concat()))).map_or(Value::Null, |id| json!(id)) };
    match w.iter().position(|x| matches!(*x, "vs" | "versus" | "contre")) {
        Some(i) => (find(&w[..i]), find(&w[i + 1..])),
        None => (find(&w), Value::Null),
    }
}

#[cfg(test)]
mod t {
    #[test]
    fn titres() {
        let n: Vec<(String, String)> = [("Fiora", "Fiora"), ("Jax", "Jax"), ("LeeSin", "Lee Sin"), ("MonkeyKing", "Wukong"), ("Ahri", "Ahri"), ("Kaisa", "Kai'Sa")].iter().map(|(a, b)| (a.to_string(), b.to_string())).collect();
        let n: Vec<(String, String)> = n.into_iter().chain([("MasterYi", "Maître Yi"), ("DrMundo", "Dr. Mundo"), ("Vi", "Vi"), ("KSante", "K'Santé"), ("Renata", "Renata Glasc")].map(|(a, b)| (a.to_string(), b.to_string()))).collect();
        for (t, a, b) in [
            ("Challenger Fiora vs Jax - Top", "Fiora", "Jax"),
            ("KR Grandmaster | Lee Sin JUNGLE vs Wukong", "LeeSin", "MonkeyKing"),
            ("Kai'Sa vs Ahri? ADC", "Kaisa", "Ahri"),
            ("Master Yi Top vs Dr. Mundo - EUW Master Patch 26.24", "MasterYi", "DrMundo"),
            ("Vi Jungle vs K'Sante (Renata) - EUW", "Vi", "KSante"),
            ("Renata Glasc Support vs Vi", "Renata", "Vi"),
        ] {
            assert_eq!(super::detect(t, &n), (serde_json::json!(a), serde_json::json!(b)), "{t}");
        }
        assert_eq!(super::detect("Ahri Mid - Patch 26.23", &n).1, serde_json::Value::Null);
        assert_eq!(super::player_of("Shen Top vs Jax — 4/5/18 (WIN) | KR Grandmaster 1499 LP\nSkin: x\n- Played by: 잘 자#461\n\nTimeline:"), Some(("잘 자".into(), "461".into(), 1499)));
        assert_eq!(super::player_of("#Janna Support played by \"물만난물고기@KR33\", KR Master 98 LP Watch more"), Some(("물만난물고기".into(), "KR33".into(), 98)));
        let m = super::meta_of("Janna Support vs Pyke - KR Master Patch 25.24");
        assert_eq!(super::iso_ts("1970-01-02T00:00:00+00:00"), Some(86400));
        assert_eq!(super::iso_ts("2026-12-10T15:00:00+01:00"), super::iso_ts("2026-12-10T14:00:00+00:00"));
        assert_eq!(super::tag("<entry><title>A &amp; B</title></entry>", "title"), "A & B");
        assert_eq!((m.0, m.1, m.2, m.3), (serde_json::json!("kr"), serde_json::json!("MASTER"), serde_json::json!("UTILITY"), serde_json::json!("25.24")));
        assert_eq!(super::state_msg("412 vidéos"), "412 vidéos");
        assert_eq!(crate::i18n::sync_scope(true, || super::state_msg("412 vidéos")), "412 videos");
    }
}
