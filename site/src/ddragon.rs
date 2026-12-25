// Donnees du jeu (Data Dragon) : version, champions (nom FR, archetype), sorts d'invocateur, et images mises en cache sur le disque.
use serde_json::Value;
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::RwLock;
use std::time::Duration;

const DD: &str = "https://ddragon.leagueoflegends.com";

#[derive(Clone, serde::Serialize)]
pub struct Champ {
    pub id: String,   // identifiant d'image : "LeeSin"
    pub name: String, // nom affiche : "Lee Sin"
    pub key: i64,     // numero : 64
    pub tags: Vec<String>,
    /// attaque, magie, defense (0 a 10, Data Dragon) : profil de degats et solidite du champion
    pub info: [i64; 3],
}

#[derive(Clone, serde::Serialize)]
pub struct Item {
    pub name: String,
    pub boots: bool,
    pub gold: i64,
    pub complete: bool, // objet fini (ne se transforme plus)
}
#[derive(Clone, serde::Serialize)]
pub struct Rune {
    pub name: String,
    pub icon: String, // chemin Data Dragon : perk-images/...
    pub desc: String, // description courte (texte brut)
}

pub struct Dd {
    pub version: RwLock<String>,
    by_key: RwLock<HashMap<i64, Champ>>,
    by_id: RwLock<HashMap<String, Champ>>,
    spells: RwLock<HashMap<i64, String>>,
    items: RwLock<HashMap<i64, Item>>,
    runes: RwLock<HashMap<i64, Rune>>,
    /// arbres de runes (runesReforged) : id de l'arbre -> rangees d'ids (rune cle d'abord)
    trees: RwLock<Vec<(i64, Vec<Vec<i64>>)>>,
    /// noms anglais (pages /en) : "c:<id champion en minuscules>", "i:<objet>", "r:<rune>", "rd:<rune>" (description)
    en: RwLock<HashMap<String, String>>,
    http: reqwest::Client,
    cache: PathBuf,
}

// Liste de secours (mode demo ou pas d'internet) : les champions utilises par les donnees de demonstration.
pub const BUILTIN: &[(&str, &str, i64, &str)] = &[
    ("Ahri", "Ahri", 103, "Mage Assassin"), ("Zed", "Zed", 238, "Assassin"), ("Jinx", "Jinx", 222, "Marksman"),
    ("Thresh", "Thresh", 412, "Support Fighter"), ("LeeSin", "Lee Sin", 64, "Fighter Assassin"), ("Garen", "Garen", 86, "Fighter Tank"),
    ("Darius", "Darius", 122, "Fighter Tank"), ("Lux", "Lux", 99, "Mage Support"), ("Yasuo", "Yasuo", 157, "Fighter Assassin"),
    ("Ezreal", "Ezreal", 81, "Marksman Mage"), ("Nautilus", "Nautilus", 111, "Tank Support"), ("Leona", "Leona", 89, "Tank Support"),
    ("Kaisa", "Kai'Sa", 145, "Marksman"), ("Orianna", "Orianna", 61, "Mage"), ("Syndra", "Syndra", 134, "Mage"),
    ("Fizz", "Fizz", 105, "Assassin Fighter"), ("Katarina", "Katarina", 55, "Assassin Mage"), ("Talon", "Talon", 91, "Assassin"),
    ("Malphite", "Malphite", 54, "Tank Fighter"), ("Ornn", "Ornn", 516, "Tank Fighter"), ("Sett", "Sett", 875, "Fighter Tank"),
    ("Fiora", "Fiora", 114, "Fighter Assassin"), ("Vi", "Vi", 254, "Fighter Assassin"), ("Viego", "Viego", 234, "Assassin Fighter"),
    ("Sejuani", "Sejuani", 113, "Tank Fighter"), ("Graves", "Graves", 104, "Marksman"), ("Caitlyn", "Caitlyn", 51, "Marksman"),
    ("Vayne", "Vayne", 67, "Marksman Assassin"), ("Lulu", "Lulu", 117, "Support Mage"), ("Nami", "Nami", 267, "Support Mage"),
    ("Morgana", "Morgana", 25, "Mage Support"), ("Veigar", "Veigar", 45, "Mage"), ("Akali", "Akali", 84, "Assassin"),
    ("Kayn", "Kayn", 141, "Fighter Assassin"), ("Jhin", "Jhin", 202, "Marksman Mage"),
];
const BUILTIN_SPELLS: &[(i64, &str)] = &[
    (1, "SummonerBoost"), (3, "SummonerExhaust"), (4, "SummonerFlash"), (6, "SummonerHaste"), (7, "SummonerHeal"),
    (11, "SummonerSmite"), (12, "SummonerTeleport"), (14, "SummonerDot"), (21, "SummonerBarrier"), (32, "SummonerSnowball"),
];

impl Dd {
    pub fn new(cache: PathBuf) -> Self {
        let d = Dd {
            version: RwLock::new("15.1.1".into()),
            by_key: RwLock::new(HashMap::new()),
            by_id: RwLock::new(HashMap::new()),
            spells: RwLock::new(BUILTIN_SPELLS.iter().map(|(k, v)| (*k, v.to_string())).collect()),
            items: RwLock::new(HashMap::new()),
            runes: RwLock::new(HashMap::new()),
            trees: RwLock::new(Vec::new()),
            en: RwLock::new(HashMap::new()),
            http: reqwest::Client::builder().timeout(Duration::from_secs(15)).build().expect("client http"),
            cache,
        };
        let list: Vec<Champ> = BUILTIN
            .iter()
            .map(|(id, name, key, tags)| Champ { id: id.to_string(), name: name.to_string(), key: *key, tags: tags.split(' ').map(String::from).collect(), info: [0, 0, 0] })
            .collect();
        d.set_champs(list);
        d
    }

    fn set_champs(&self, list: Vec<Champ>) {
        let mut bk = self.by_key.write().unwrap();
        let mut bi = self.by_id.write().unwrap();
        for c in list {
            bk.insert(c.key, c.clone());
            bi.insert(c.id.to_lowercase(), c);
        }
    }

    /// Telecharge la derniere version (champions en francais, sorts). Sans internet, la liste de secours reste en place.
    pub async fn refresh(&self) -> bool {
        let Ok(r) = self.http.get(format!("{DD}/api/versions.json")).send().await else { return false };
        let Ok(vs) = r.json::<Value>().await else { return false };
        let Some(v) = vs[0].as_str().map(String::from) else { return false };
        if let Some(j) = self.json_cached(&format!("{DD}/cdn/{v}/data/fr_FR/champion.json"), "champion.json").await {
            self.load_champs(&j);
        }
        if let Some(j) = self.json_cached(&format!("{DD}/cdn/{v}/data/en_US/summoner.json"), "summoner.json").await {
            self.load_spells(&j);
        }
        if let Some(j) = self.json_cached(&format!("{DD}/cdn/{v}/data/fr_FR/item.json"), "item.json").await {
            self.load_items(&j);
        }
        if let Some(j) = self.json_cached(&format!("{DD}/cdn/{v}/data/fr_FR/runesReforged.json"), "runes.json").await {
            self.load_runes(&j);
        }
        for (k, f) in [("champion", "champion_en.json"), ("item", "item_en.json"), ("runesReforged", "runes_en.json")] {
            if let Some(j) = self.json_cached(&format!("{DD}/cdn/{v}/data/en_US/{k}.json"), f).await {
                self.load_en(&j);
            }
        }
        let _ = std::fs::create_dir_all(self.cache.join("dd"));
        let _ = std::fs::write(self.cache.join("dd").join("version.json"), Value::String(v.clone()).to_string());
        eprintln!("Data Dragon : version {v}");
        *self.version.write().unwrap() = v;
        true
    }

    /// dossier cache du site (patch.rs y range ses comparaisons de patchs)
    pub fn cache_dir(&self) -> &std::path::Path {
        &self.cache
    }
    /// toutes les versions publiees par Data Dragon, de la plus recente a la plus ancienne
    pub async fn versions(&self) -> Vec<String> {
        self.get_json(&format!("{DD}/api/versions.json")).await.and_then(|v| v.as_array().map(|a| a.iter().filter_map(|x| x.as_str().map(String::from)).collect())).unwrap_or_default()
    }
    /// un fichier d'une version donnee (`data/<lang>/<file>`), sans cache : patch.rs garde le resultat de la comparaison
    pub async fn data_file(&self, ver: &str, lang: &str, file: &str) -> Option<Value> {
        self.get_json(&format!("{DD}/cdn/{ver}/data/{lang}/{file}")).await
    }
    async fn get_json(&self, url: &str) -> Option<Value> {
        let r = self.http.get(url).timeout(Duration::from_secs(60)).send().await.ok()?;
        if !r.status().is_success() {
            return None;
        }
        r.json().await.ok()
    }

    async fn json_cached(&self, url: &str, file: &str) -> Option<Value> {
        let path = self.cache.join("dd").join(file);
        if let Ok(r) = self.http.get(url).send().await {
            if let Ok(j) = r.json::<Value>().await {
                let _ = std::fs::create_dir_all(path.parent()?);
                let _ = std::fs::write(&path, j.to_string());
                return Some(j);
            }
        }
        std::fs::read_to_string(&path).ok().and_then(|s| serde_json::from_str(&s).ok())
    }
    /// Au demarrage : donnees gardees de la derniere fois (utile sans internet)
    pub fn load_local(&self) {
        let rd = |f: &str| std::fs::read_to_string(self.cache.join("dd").join(f)).ok().and_then(|s| serde_json::from_str::<Value>(&s).ok());
        if let Some(j) = rd("champion.json") {
            self.load_champs(&j);
        }
        if let Some(j) = rd("summoner.json") {
            self.load_spells(&j);
        }
        if let Some(v) = rd("version.json").and_then(|v| v.as_str().map(String::from)) {
            *self.version.write().unwrap() = v;
        }
        if let Some(j) = rd("item.json") {
            self.load_items(&j);
        }
        if let Some(j) = rd("runes.json") {
            self.load_runes(&j);
        }
        for f in ["champion_en.json", "item_en.json", "runes_en.json"] {
            if let Some(j) = rd(f) {
                self.load_en(&j);
            }
        }
    }
    /// noms anglais d'un fichier Data Dragon en_US (champions, objets ou runes)
    fn load_en(&self, j: &Value) {
        let mut m = self.en.write().unwrap();
        if let Some(arr) = j.as_array() {
            // runesReforged : arbres, puis rangees de runes
            let mut put = |x: &Value| {
                if let (Some(id), Some(n)) = (x["id"].as_i64(), x["name"].as_str()) {
                    m.insert(format!("r:{id}"), n.to_string());
                    let raw = x["shortDesc"].as_str().unwrap_or("").replace("<br>", " ").replace("<br/>", " ");
                    let mut d = String::new();
                    let mut tag = false;
                    for ch in raw.chars() {
                        match ch {
                            '<' => tag = true,
                            '>' => tag = false,
                            c if !tag => d.push(c),
                            _ => {}
                        }
                    }
                    m.insert(format!("rd:{id}"), d);
                }
            };
            for st in arr {
                put(st);
                for sl in st["slots"].as_array().map(|a| a.as_slice()).unwrap_or(&[]) {
                    for r in sl["runes"].as_array().map(|a| a.as_slice()).unwrap_or(&[]) {
                        put(r);
                    }
                }
            }
            return;
        }
        let Some(data) = j["data"].as_object() else { return };
        let champs = j["type"] == "champion";
        for (k, x) in data {
            let Some(n) = x["name"].as_str() else { continue };
            if champs {
                m.insert(format!("c:{}", x["id"].as_str().unwrap_or(k).to_lowercase()), n.to_string());
            } else {
                m.insert(format!("i:{k}"), n.to_string());
            }
        }
    }
    /// nom anglais si la requete est en anglais
    fn en_name(&self, key: String) -> Option<String> {
        if !crate::i18n::en() {
            return None;
        }
        self.en.read().unwrap().get(&key).cloned()
    }
    fn loc_champ(&self, mut c: Champ) -> Champ {
        if let Some(n) = self.en_name(format!("c:{}", c.id.to_lowercase())) {
            c.name = n;
        }
        c
    }
    fn load_champs(&self, j: &Value) {
        let Some(data) = j["data"].as_object() else { return };
        let list = data
            .values()
            .map(|c| Champ {
                id: c["id"].as_str().unwrap_or("").into(),
                name: c["name"].as_str().unwrap_or("").into(),
                key: c["key"].as_str().and_then(|k| k.parse().ok()).unwrap_or(0),
                tags: c["tags"].as_array().map(|a| a.iter().filter_map(|t| t.as_str().map(String::from)).collect()).unwrap_or_default(),
                info: [c["info"]["attack"].as_i64().unwrap_or(0), c["info"]["magic"].as_i64().unwrap_or(0), c["info"]["defense"].as_i64().unwrap_or(0)],
            })
            .collect();
        self.set_champs(list);
    }
    fn load_spells(&self, j: &Value) {
        let Some(data) = j["data"].as_object() else { return };
        let mut sp = self.spells.write().unwrap();
        for s in data.values() {
            if let (Some(k), Some(id)) = (s["key"].as_str().and_then(|k| k.parse().ok()), s["id"].as_str()) {
                sp.insert(k, id.to_string());
            }
        }
    }

    /// Telecharge une fois toutes les icones (champions, objets, sorts, runes, augments) dans cache/img :
    /// ensuite le site les affiche directement depuis le disque, meme sans internet.
    pub async fn prefetch(&self, augs: Vec<(String, String)>) {
        let mut jobs: Vec<(String, String, Option<String>)> = vec![];
        for c in self.by_id.read().unwrap().values() {
            jobs.push(("champion".into(), format!("{}.png", c.id), None));
        }
        for (id, it) in self.items.read().unwrap().iter() {
            if it.gold > 0 || it.boots {
                jobs.push(("item".into(), format!("{id}.png"), None));
            }
        }
        for s in self.spells.read().unwrap().values() {
            jobs.push(("spell".into(), format!("{s}.png"), None));
        }
        for id in self.runes.read().unwrap().keys() {
            jobs.push(("rune".into(), format!("{id}.png"), None));
        }
        for (id, url) in augs {
            jobs.push(("aug".into(), format!("{id}.png"), Some(url)));
        }
        let todo: Vec<_> = jobs.into_iter().filter(|(k, f, _)| !self.cache.join("img").join(k).join(f).exists()).collect();
        if todo.is_empty() {
            return;
        }
        eprintln!("Icônes : téléchargement de {} images (une seule fois)...", todo.len());
        use futures::stream::{self, StreamExt};
        let ok = stream::iter(todo)
            .map(|(k, f, u)| async move { self.image(&k, &f, u).await.is_some() })
            .buffer_unordered(8)
            .filter(|x| futures::future::ready(*x))
            .count()
            .await;
        eprintln!("Icônes : {ok} images enregistrées dans site/cache/img.");
    }

    fn load_items(&self, j: &Value) {
        let Some(data) = j["data"].as_object() else { return };
        let mut m = self.items.write().unwrap();
        for (id, it) in data {
            let Ok(id) = id.parse::<i64>() else { continue };
            let tags: Vec<&str> = it["tags"].as_array().map(|a| a.iter().filter_map(|t| t.as_str()).collect()).unwrap_or_default();
            m.insert(id, Item {
                name: it["name"].as_str().unwrap_or("").to_string(),
                boots: tags.contains(&"Boots"),
                gold: it["gold"]["total"].as_i64().unwrap_or(0),
                complete: it.get("into").map(|x| x.as_array().map(|a| a.is_empty()).unwrap_or(true)).unwrap_or(true),
            });
        }
    }
    fn load_runes(&self, j: &Value) {
        let mut m = self.runes.write().unwrap();
        let mut trees = vec![];
        for st in j.as_array().map(|a| a.as_slice()).unwrap_or(&[]) {
            let rows: Vec<Vec<i64>> = st["slots"].as_array().map(|a| a.iter().map(|sl| sl["runes"].as_array().map(|r| r.iter().filter_map(|x| x["id"].as_i64()).collect()).unwrap_or_default()).collect()).unwrap_or_default();
            if let Some(id) = st["id"].as_i64() {
                trees.push((id, rows));
            }
            let put = |m: &mut HashMap<i64, Rune>, x: &Value| {
                if let Some(id) = x["id"].as_i64() {
                    let raw = x["shortDesc"].as_str().unwrap_or("").replace("<br>", " ").replace("<br/>", " ");
                    let mut desc = String::new();
                    let mut in_tag = false;
                    for ch in raw.chars() {
                        match ch {
                            '<' => in_tag = true,
                            '>' => in_tag = false,
                            c if !in_tag => desc.push(c),
                            _ => {}
                        }
                    }
                    m.insert(id, Rune { name: x["name"].as_str().unwrap_or("").into(), icon: x["icon"].as_str().unwrap_or("").into(), desc });
                }
            };
            put(&mut m, st);
            for sl in st["slots"].as_array().map(|a| a.as_slice()).unwrap_or(&[]) {
                for r in sl["runes"].as_array().map(|a| a.as_slice()).unwrap_or(&[]) {
                    put(&mut m, r);
                }
            }
        }
        *self.trees.write().unwrap() = trees;
    }
    /// rangees d'un arbre de runes (rune cle d'abord), vide si l'arbre est inconnu
    pub fn tree(&self, id: i64) -> Vec<Vec<i64>> {
        self.trees.read().unwrap().iter().find(|t| t.0 == id).map(|t| t.1.clone()).unwrap_or_default()
    }
    /// les cinq competences d'un champion (passif, Q, W, E, R) : (touche, sorte d'image, fichier, nom), d'apres
    /// la fiche Data Dragon du champion, gardee sur disque (lue une fois par champion et par version)
    pub async fn abilities(&self, id: &str) -> Vec<(String, String, String, String)> {
        if id.is_empty() || !id.chars().all(|c| c.is_ascii_alphanumeric()) {
            return vec![];
        }
        let v = self.version.read().unwrap().clone();
        let path = self.cache.join("dd").join("champ").join(format!("{id}-{v}{}.json", crate::i18n::t("", "_en")));
        let j: Option<Value> = match std::fs::read_to_string(&path).ok().and_then(|s| serde_json::from_str(&s).ok()) {
            Some(j) => Some(j),
            None => {
                let url = format!("{DD}/cdn/{v}/data/{}/champion/{id}.json", crate::i18n::t("fr_FR", "en_US"));
                let j = match self.http.get(url).send().await {
                    Ok(r) if r.status().is_success() => r.json::<Value>().await.ok(),
                    _ => None,
                };
                if let Some(j) = &j {
                    let _ = std::fs::create_dir_all(path.parent().unwrap_or(&self.cache));
                    let _ = std::fs::write(&path, j.to_string());
                }
                j
            }
        };
        let Some(j) = j else { return vec![] };
        let c = &j["data"][id];
        let mut out = vec![];
        if let Some(f) = c["passive"]["image"]["full"].as_str() {
            out.push(("P".into(), "passive".into(), f.to_string(), c["passive"]["name"].as_str().unwrap_or("").to_string()));
        }
        for (k, sp) in ["Q", "W", "E", "R"].iter().zip(c["spells"].as_array().map(|a| a.as_slice()).unwrap_or(&[])) {
            if let Some(f) = sp["image"]["full"].as_str() {
                out.push((k.to_string(), "spell".into(), f.to_string(), sp["name"].as_str().unwrap_or("").to_string()));
            }
        }
        out
    }
    /// Noms (champions, objets, runes, sorts) pour l'interface, envoyes une fois.
    pub fn names(&self) -> serde_json::Value {
        let items: serde_json::Map<String, Value> = self.items.read().unwrap().iter().map(|(k, v)| (k.to_string(), Value::String(self.en_name(format!("i:{k}")).unwrap_or_else(|| v.name.clone())))).collect();
        let runes: serde_json::Map<String, Value> = self.runes.read().unwrap().iter().map(|(k, v)| (k.to_string(), Value::String(self.en_name(format!("r:{k}")).unwrap_or_else(|| v.name.clone())))).collect();
        let spells: serde_json::Map<String, Value> = self.spells.read().unwrap().iter().map(|(k, v)| (k.to_string(), Value::String(v.clone()))).collect();
        let champs: serde_json::Map<String, Value> = self.by_id.read().unwrap().values().map(|c| self.loc_champ(c.clone())).map(|c| (c.id.clone(), serde_json::json!({ "n": c.name, "k": c.key, "t": c.tags, "i": c.info, "h": crate::seo::tone(&c.id) }))).collect();
        serde_json::json!({ "version": *self.version.read().unwrap(), "items": items, "runes": runes, "spells": spells, "champs": champs })
    }
    pub fn item(&self, id: i64) -> Option<Item> {
        let mut it = self.items.read().unwrap().get(&id).cloned()?;
        if let Some(n) = self.en_name(format!("i:{id}")) {
            it.name = n;
        }
        Some(it)
    }
    /// toutes les runes (id, nom, description courte) : infobulles des icones
    pub fn rune_list(&self) -> Vec<(i64, String, String)> {
        self.runes.read().unwrap().iter().map(|(k, r)| (*k, self.en_name(format!("r:{k}")).unwrap_or_else(|| r.name.clone()), self.en_name(format!("rd:{k}")).unwrap_or_else(|| r.desc.clone()))).collect()
    }
    pub fn rune(&self, id: i64) -> Option<Rune> {
        let mut r = self.runes.read().unwrap().get(&id).cloned()?;
        if let Some(n) = self.en_name(format!("r:{id}")) {
            r.name = n;
        }
        if let Some(d) = self.en_name(format!("rd:{id}")) {
            r.desc = d;
        }
        Some(r)
    }

    /// Image d'un skin (vignette ou splash art), gardee sur ce PC : Community Dragon, sinon Data Dragon.
    pub async fn skin_img(&self, kind: &str, cid: i64, sid: i64) -> Option<Vec<u8>> {
        let dir = self.cache.join("img").join("skins");
        let f = dir.join(format!("{kind}_{sid}.jpg"));
        if let Ok(b) = std::fs::read(&f) {
            return Some(b);
        }
        const CD: &str = "https://raw.communitydragon.org/latest/plugins/rcp-be-lol-game-data/global/default/v1";
        let alias = self.champ_by_key(cid).map(|c| c.id).unwrap_or_default();
        let num = sid % 1000;
        let mut urls: Vec<String> = if kind == "tile" {
            vec![format!("{CD}/champion-tiles/{cid}/{sid}.jpg")]
        } else {
            vec![format!("{CD}/champion-splashes/{cid}/{sid}.jpg"), format!("{CD}/champion-splashes/uncentered/{cid}/{sid}.jpg")]
        };
        // chemins exacts donnes par skins.json (certains skins ont des fichiers a part, ex. Fiddlesticks)
        const BASE: &str = "https://raw.communitydragon.org/latest/plugins/rcp-be-lol-game-data/global/default";
        if let Some(sk) = self.json_cached(&format!("{BASE}/v1/skins.json"), "skins.json").await {
            let e = &sk[sid.to_string()];
            let keys: &[&str] = if kind == "tile" { &["tilePath"] } else { &["splashPath", "uncenteredSplashPath", "loadScreenPath"] };
            for k in keys {
                if let Some(p) = e[*k].as_str().filter(|p| !p.is_empty()) {
                    urls.push(format!("{BASE}/{}", p.to_lowercase().trim_start_matches("/lol-game-data/assets/")));
                }
            }
        }
        urls.push(if kind == "tile" { format!("{DD}/cdn/img/champion/tiles/{alias}_{num}.jpg") } else { format!("{DD}/cdn/img/champion/splash/{alias}_{num}.jpg") });
        for u in urls {
            if let Ok(r) = self.http.get(&u).send().await {
                if r.status().is_success() {
                    if let Ok(b) = r.bytes().await {
                        if b.len() > 500 {
                            let _ = std::fs::create_dir_all(&dir);
                            let _ = std::fs::write(&f, &b);
                            return Some(b.to_vec());
                        }
                    }
                }
            }
        }
        None
    }
    /// Image d'une balise (ward skin), gardee sur ce PC (chemin donne par ward-skins.json de Community Dragon).
    pub async fn ward_img(&self, id: i64) -> Option<Vec<u8>> {
        let dir = self.cache.join("img").join("wards");
        let f = dir.join(format!("{id}.png"));
        if let Ok(b) = std::fs::read(&f) {
            return Some(b);
        }
        const BASE: &str = "https://raw.communitydragon.org/latest/plugins/rcp-be-lol-game-data/global/default";
        let list = self.json_cached(&format!("{BASE}/v1/ward-skins.json"), "ward-skins.json").await?;
        let w = list.as_array()?.iter().find(|w| w["id"].as_i64() == Some(id))?.clone();
        let p = w["wardImagePath"].as_str()?.to_lowercase();
        let url = format!("{BASE}/{}", p.trim_start_matches("/lol-game-data/assets/"));
        let r = self.http.get(&url).send().await.ok()?;
        if !r.status().is_success() {
            return None;
        }
        let b = r.bytes().await.ok()?;
        let _ = std::fs::create_dir_all(&dir);
        let _ = std::fs::write(&f, &b);
        Some(b.to_vec())
    }
    /// Tout telecharger pour l'usage hors ligne : icones des champions, vignettes et splash arts de tous les
    /// skins, toutes les balises. `done` / `total` donnent l'avancement.
    pub async fn prefetch_all(&self, done: &std::sync::atomic::AtomicUsize, total: &std::sync::atomic::AtomicUsize) {
        use futures::stream::{self, StreamExt};
        use std::sync::atomic::Ordering::Relaxed;
        const BASE: &str = "https://raw.communitydragon.org/latest/plugins/rcp-be-lol-game-data/global/default";
        let skins: Vec<(i64, i64)> = self
            .json_cached(&format!("{BASE}/v1/skins.json"), "skins.json")
            .await
            .and_then(|v| v.as_object().cloned())
            .map(|m| m.values().filter_map(|s| s["id"].as_i64()).map(|id| (id / 1000, id)).collect())
            .unwrap_or_default();
        let wards: Vec<i64> = self
            .json_cached(&format!("{BASE}/v1/ward-skins.json"), "ward-skins.json")
            .await
            .and_then(|v| v.as_array().cloned())
            .map(|a| a.iter().filter_map(|w| w["id"].as_i64()).collect())
            .unwrap_or_default();
        let champs: Vec<String> = self.by_id.read().unwrap().values().map(|c| c.id.clone()).collect();
        total.store(champs.len() + skins.len() * 2 + wards.len(), Relaxed);
        done.store(0, Relaxed);
        stream::iter(champs)
            .for_each_concurrent(6, |c| async move {
                let _ = self.image("champion", &format!("{c}.png"), None).await;
                done.fetch_add(1, Relaxed);
            })
            .await;
        stream::iter(wards)
            .for_each_concurrent(6, |w| async move {
                let _ = self.ward_img(w).await;
                done.fetch_add(1, Relaxed);
            })
            .await;
        stream::iter(skins.iter().flat_map(|&(c, s)| [("tile", c, s), ("splash", c, s)]))
            .for_each_concurrent(6, |(k, c, s)| async move {
                let _ = self.skin_img(k, c, s).await;
                done.fetch_add(1, Relaxed);
            })
            .await;
    }
    /// (identifiant d'image, nom affiche) de tous les champions
    pub fn champ_names(&self) -> Vec<(String, String)> {
        self.by_id.read().unwrap().values().map(|c| (c.id.clone(), self.loc_champ(c.clone()).name)).collect()
    }
    pub fn champ_by_key(&self, key: i64) -> Option<Champ> {
        self.by_key.read().unwrap().get(&key).cloned().map(|c| self.loc_champ(c))
    }
    /// A partir du championName de match-v5 ("LeeSin", "FiddleSticks"...)
    pub fn champ_by_id(&self, id: &str) -> Champ {
        self.by_id.read().unwrap().get(&id.to_lowercase()).cloned().map(|c| self.loc_champ(c)).unwrap_or(Champ { id: id.into(), name: id.into(), key: 0, tags: vec![], info: [0, 0, 0] })
    }
    pub fn archetype(&self, id: &str) -> String {
        self.champ_by_id(id).tags.first().cloned().unwrap_or_else(|| "Fighter".into())
    }
    pub fn spell(&self, key: i64) -> String {
        self.spells.read().unwrap().get(&key).cloned().unwrap_or_default()
    }

    /// identifiants complets des skins d'un champion (266000, 266035...) : le skin de base, puis du plus recent au plus ancien
    pub async fn skin_ids(&self, id: &str) -> Vec<i64> {
        let key = self.champ_by_id(id).key;
        let mut v: Vec<i64> = self.skins_of(id).await.iter().map(|x| x.0).collect();
        v.sort_by_key(|n| if *n == 0 { i64::MIN } else { -n });
        v.into_iter().map(|n| key * 1000 + n).collect()
    }
    async fn skins_of(&self, id: &str) -> Vec<(i64, String)> {
        let v = self.version.read().unwrap().clone();
        let file = format!("champ_{id}{}.json", crate::i18n::t("", "_en"));
        self.json_cached(&format!("{DD}/cdn/{v}/data/{}/champion/{id}.json", crate::i18n::t("fr_FR", "en_US")), &file)
            .await
            .and_then(|j| j["data"][id]["skins"].as_array().cloned())
            // « parentSkin » : variante de couleur d'un skin, sans image a elle
            .map(|a| a.iter().filter(|s| s["parentSkin"].is_null()).filter_map(|s| Some((s["num"].as_i64()?, s["name"].as_str().unwrap_or("").to_string()))).collect())
            .unwrap_or_default()
    }

    /// Splash du skin de base (toujours le meme : les cartes et tuiles se gardent en cache), sur le disque ou telecharge.
    pub async fn splash_base(&self, champ: &str) -> Option<(Vec<u8>, String)> {
        if champ.is_empty() || champ.len() > 40 || !champ.chars().all(|c| c.is_ascii_alphanumeric()) {
            return None;
        }
        let c = self.champ_by_id(champ);
        let dir = self.cache.join("img").join("splash");
        let path = dir.join(format!("{}_0.jpg", c.id));
        if let Ok(b) = std::fs::read(&path) {
            return Some((b, c.name));
        }
        let r = self.http.get(format!("{DD}/cdn/img/champion/splash/{}_0.jpg", c.id)).send().await.ok()?;
        if !r.status().is_success() {
            return None;
        }
        let b = r.bytes().await.ok()?.to_vec();
        let _ = std::fs::create_dir_all(&dir);
        let _ = std::fs::write(&path, &b);
        Some((b, c.name))
    }

    pub async fn loading_base(&self, champ: &str) -> Option<(Vec<u8>, String)> {
        if champ.is_empty() || champ.len() > 40 || !champ.chars().all(|c| c.is_ascii_alphanumeric()) {
            return None;
        }
        let c = self.champ_by_id(champ);
        let dir = self.cache.join("img").join("loading");
        let path = dir.join(format!("{}_0.jpg", c.id));
        if let Ok(b) = std::fs::read(&path) {
            return Some((b, c.name));
        }
        let r = self.http.get(format!("{DD}/cdn/img/champion/loading/{}_0.jpg", c.id)).send().await.ok()?;
        if !r.status().is_success() {
            return None;
        }
        let b = r.bytes().await.ok()?.to_vec();
        let _ = std::fs::create_dir_all(&dir);
        let _ = std::fs::write(&path, &b);
        Some((b, c.name))
    }

    /// Splash deja sur le disque (au hasard parmi ceux du champion) : reponse immediate.
    pub async fn splash_cached(&self, champ: &str) -> Option<(Vec<u8>, String)> {
        if champ.is_empty() || champ.len() > 40 || !champ.chars().all(|c| c.is_ascii_alphanumeric()) {
            return None;
        }
        let id = self.champ_by_id(champ).id;
        let dir = self.cache.join("img").join("splash");
        let prefix = format!("{id}_");
        let any: Vec<(i64, PathBuf)> = std::fs::read_dir(&dir).ok()?.filter_map(|e| e.ok()).filter_map(|e| {
            let n = e.file_name().to_str()?.to_string();
            let num: i64 = n.strip_prefix(&prefix)?.strip_suffix(".jpg")?.parse().ok()?;
            Some((num, e.path()))
        }).collect();
        let (num, path) = { use rand::seq::SliceRandom; any.choose(&mut rand::thread_rng()).cloned()? };
        let b = std::fs::read(path).ok()?;
        let name = if num == 0 { self.champ_by_id(&id).name } else {
            self.skins_of(&id).await.into_iter().find(|s| s.0 == num).map(|s| s.1).unwrap_or_else(|| self.champ_by_id(&id).name)
        };
        Some((b, name))
    }

    /// Telecharge en arriere-plan un skin pas encore sur le disque, pour varier la prochaine fois.
    pub async fn splash_warm(&self, champ: &str) {
        if champ.is_empty() || champ.len() > 40 || !champ.chars().all(|c| c.is_ascii_alphanumeric()) {
            return;
        }
        let id = self.champ_by_id(champ).id;
        let dir = self.cache.join("img").join("splash");
        let mut todo: Vec<(i64, String)> = self.skins_of(&id).await.into_iter().filter(|(n, _)| !dir.join(format!("{id}_{n}.jpg")).exists()).collect();
        { use rand::seq::SliceRandom; todo.shuffle(&mut rand::thread_rng()); }
        for (num, _) in todo.iter().take(3) {
            if let Ok(r) = self.http.get(format!("{DD}/cdn/img/champion/splash/{id}_{num}.jpg")).send().await {
                if r.status().is_success() {
                    if let Ok(b) = r.bytes().await {
                        let _ = std::fs::create_dir_all(&dir);
                        let _ = std::fs::write(dir.join(format!("{id}_{num}.jpg")), &b);
                        return;
                    }
                }
            }
        }
    }

    /// Splash art d'un skin au hasard du champion (liste des skins et images gardees sur le disque).
    /// Renvoie (image jpg, nom du skin).
    pub async fn splash(&self, champ: &str) -> Option<(Vec<u8>, String)> {
        if champ.is_empty() || champ.len() > 40 || !champ.chars().all(|c| c.is_ascii_alphanumeric()) {
            return None;
        }
        let id = self.champ_by_id(champ).id;
        let v = self.version.read().unwrap().clone();
        let file = format!("champ_{id}{}.json", crate::i18n::t("", "_en"));
        let skins: Vec<(i64, String)> = self
            .json_cached(&format!("{DD}/cdn/{v}/data/{}/champion/{id}.json", crate::i18n::t("fr_FR", "en_US")), &file)
            .await
            .and_then(|j| j["data"][&id]["skins"].as_array().cloned())
            .map(|a| a.iter().filter_map(|s| Some((s["num"].as_i64()?, s["name"].as_str().unwrap_or("").to_string()))).collect())
            .unwrap_or_default();
        let dir = self.cache.join("img").join("splash");
        let mut order: Vec<(i64, String)> = skins.clone();
        {
            use rand::seq::SliceRandom;
            order.shuffle(&mut rand::thread_rng());
        }
        // d'abord un skin au hasard ; sans internet, n'importe quel splash deja enregistre pour ce champion
        // 3 skins au hasard, puis toujours le skin de base (certains skins recents n'ont pas encore de splash)
        let mut tries: Vec<(i64, String)> = order.iter().take(3).cloned().collect();
        if !tries.iter().any(|t| t.0 == 0) {
            tries.push((0, "default".into()));
        }
        for (num, name) in tries.iter() {
            let path = dir.join(format!("{id}_{num}.jpg"));
            if let Ok(b) = std::fs::read(&path) {
                return Some((b, if *name == "default" { self.champ_by_id(&id).name } else { name.clone() }));
            }
            if let Ok(r) = self.http.get(format!("{DD}/cdn/img/champion/splash/{id}_{num}.jpg")).send().await {
                if r.status().is_success() {
                    if let Ok(b) = r.bytes().await {
                        let _ = std::fs::create_dir_all(&dir);
                        let _ = std::fs::write(&path, &b);
                        return Some((b.to_vec(), if *name == "default" { self.champ_by_id(&id).name } else { name.clone() }));
                    }
                }
            }
        }
        let prefix = format!("{id}_");
        let any = std::fs::read_dir(&dir).ok()?.filter_map(|e| e.ok()).map(|e| e.path()).filter(|p| p.file_name().and_then(|n| n.to_str()).map(|n| n.starts_with(&prefix)).unwrap_or(false)).collect::<Vec<_>>();
        let pick = { use rand::seq::SliceRandom; any.choose(&mut rand::thread_rng()).cloned()? };
        Some((std::fs::read(pick).ok()?, self.champ_by_id(&id).name))
    }

    /// Image Data Dragon (champion, item, profileicon, spell), gardee sur le disque.
    pub async fn image(&self, kind: &str, file: &str, aug_url: Option<String>) -> Option<Vec<u8>> {
        let ok_kind = matches!(kind, "champion" | "item" | "profileicon" | "spell" | "passive" | "rune" | "aug");
        let ok_file = file.len() < 80 && file.ends_with(".png") && file.chars().all(|c| c.is_ascii_alphanumeric() || c == '.' || c == '_');
        if !ok_kind || !ok_file {
            return None;
        }
        let path = self.cache.join("img").join(kind).join(file);
        if let Ok(b) = std::fs::read(&path) {
            return Some(b);
        }
        let v = self.version.read().unwrap().clone();
        let id: i64 = file.trim_end_matches(".png").parse().unwrap_or(0);
        let url = match kind {
            // fragments de runes : pas dans runesReforged, icones Data Dragon perk-images/StatMods
            "rune" if (5001..=5013).contains(&id) => {
                let f = match id {
                    5008 => "StatModsAdaptiveForceIcon.png",
                    5005 => "StatModsAttackSpeedIcon.png",
                    5007 => "StatModsCDRScalingIcon.png",
                    5010 => "StatModsMovementSpeedIcon.png",
                    5001 => "StatModsHealthPlusIcon.png",
                    5011 => "StatModsHealthScalingIcon.png",
                    5013 => "StatModsTenacityIcon.png",
                    5002 => "StatModsArmorIcon.png",
                    5003 => "StatModsMagicResIcon.MagicResist_Fix.png",
                    _ => return None,
                };
                format!("{DD}/cdn/img/perk-images/StatMods/{f}")
            }
            "rune" => format!("{DD}/cdn/img/{}", self.rune(id)?.icon),
            "aug" => aug_url.filter(|u| u.starts_with("https://raw.communitydragon.org/"))?,
            _ => format!("{DD}/cdn/{v}/img/{kind}/{file}"),
        };
        let r = self.http.get(url).send().await.ok()?;
        if !r.status().is_success() {
            return None;
        }
        let b = r.bytes().await.ok()?.to_vec();
        let _ = std::fs::create_dir_all(path.parent()?);
        let _ = std::fs::write(&path, &b);
        Some(b)
    }
}
