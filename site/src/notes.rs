//! Notes de patch officielles de Riot (leagueoflegends.com, pages FR et EN), lues une seule fois par patch et
//! gardees dans cache/patchnotes/<patch>.json (patch au format de l'API : "16.24"). robots.txt du site verifie avant
//! chaque lecture ; refus, blocage ou page illisible : rien n'est ecrit et /patch reste sur Data Dragon.
//! Ne garde que des noms et des chiffres (champion, sort, statistique, valeur avant et apres), jamais la prose de Riot.
//! Classement buff / nerf : l'affiche de Riot est une image ; il est deduit des valeurs (page anglaise).
use crate::ddragon::Dd;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::path::{Path, PathBuf};
use std::time::Duration;

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
pub struct Notes {
    pub patch: String,
    pub at: i64,
    pub champs: Vec<NChamp>,
    pub items: Vec<NItem>,
    pub systems: Vec<NSys>,
    pub skins: Vec<NSkin>,
}
#[derive(Serialize, Deserialize, Clone, Debug, Default)]
pub struct NChamp {
    /// identifiant Data Dragon ("MonkeyKing")
    pub id: String,
    /// buff | nerf | adjust
    pub ty: String,
    pub fr: Vec<String>,
    pub en: Vec<String>,
}
#[derive(Serialize, Deserialize, Clone, Debug, Default)]
pub struct NItem {
    /// identifiant Data Dragon ("6662"), vide s'il n'est pas retrouve
    pub id: String,
    pub name_fr: String,
    pub name_en: String,
    pub fr: Vec<String>,
    pub en: Vec<String>,
}
#[derive(Serialize, Deserialize, Clone, Debug, Default)]
pub struct NSys {
    pub name_fr: String,
    pub name_en: String,
    /// lignes de changement de la section
    pub n: usize,
}
#[derive(Serialize, Deserialize, Clone, Debug, Default)]
pub struct NSkin {
    /// numero du champion (83) et identifiant complet du skin (83059) : /api/skin/splash/83/83059.jpg
    pub champ: i64,
    pub skin: i64,
    pub name_fr: String,
    pub name_en: String,
}

// ---------------------------------------------------------------- lecture de la page

#[derive(Debug, Default, Clone)]
struct Line {
    head: String,
    label: String,
    before: String,
    after: String,
    /// +1 ajout (NEW), -1 retrait (REMOVED), 0 sinon
    tag: i8,
}
#[derive(Debug, Default)]
struct Page {
    champs: Vec<(String, Vec<Line>)>,
    items: Vec<(String, Vec<Line>)>,
    sections: Vec<(String, String, usize)>,
    skins: Vec<String>,
}

fn strip(s: &str) -> String {
    let mut o = String::new();
    let mut tag = false;
    for c in s.chars() {
        match c {
            '<' => tag = true,
            '>' => tag = false,
            _ if !tag => o.push(c),
            _ => {}
        }
    }
    let o = o.replace("&nbsp;", " ").replace("&amp;", "&").replace("&#x27;", "'").replace("&#39;", "'").replace("&quot;", "\"").replace("&lt;", "<").replace("&gt;", ">");
    o.split_whitespace().collect::<Vec<_>>().join(" ")
}
/// texte entre `a` (exclu) et la balise de fin `end`
fn after<'a>(h: &'a str, a: &str, end: &str) -> Option<&'a str> {
    let i = h.find(a)? + a.len();
    let j = h[i..].find(end)? + i;
    Some(&h[i..j])
}
/// lignes <li> d'un bloc, avec le titre <h4> qui les precede (sort, « Stats de base »)
fn lines(block: &str) -> Vec<Line> {
    let mut out = vec![];
    let mut head = String::new();
    let mut rest = block;
    loop {
        let (h4, li) = (rest.find("<h4"), rest.find("<li>"));
        let (is_h4, i) = match (h4, li) {
            (Some(a), Some(b)) if a < b => (true, a),
            (Some(a), None) => (true, a),
            (_, Some(b)) => (false, b),
            (None, None) => break,
        };
        let end = if is_h4 { "</h4>" } else { "</li>" };
        let Some(j) = rest[i..].find(end).map(|j| j + i) else { break };
        let txt = strip(&rest[i..j]);
        rest = &rest[j + end.len()..];
        if is_h4 {
            head = txt;
            continue;
        }
        let up = txt.to_uppercase();
        let tag = if up.starts_with("NEW") || up.starts_with("NOUVEAU") {
            1
        } else if up.starts_with("REMOVED") || up.starts_with("SUPPRIM") || up.starts_with("RETIR") {
            -1
        } else {
            0
        };
        let body = if tag != 0 { txt.split_once(' ').map(|x| x.1).unwrap_or("").trim().to_string() } else { txt.clone() };
        let (label, val) = body.split_once(':').map(|(a, b)| (a.trim().to_string(), b.trim().to_string())).unwrap_or((body.clone(), String::new()));
        let (before, after) = val.split_once('⇒').map(|(a, b)| (a.trim().to_string(), b.trim().to_string())).unwrap_or_default();
        if tag == 0 && before.is_empty() {
            continue; // correction de bug ou phrase sans valeur
        }
        out.push(Line { head: head.clone(), label, before, after, tag });
    }
    out
}
fn parse(h: &str) -> Page {
    let mut p = Page::default();
    let parts: Vec<&str> = h.split("<h2 id=\"patch-").skip(1).collect();
    for part in parts {
        let id = part.split('"').next().unwrap_or("");
        let title = strip(after(part, ">", "</h2>").unwrap_or(""));
        let body = part.split("<h2").next().unwrap_or(part);
        match id {
            "champions" => {
                for b in body.split("patch-change-block").skip(1) {
                    let cid = after(b, "img/champion/", ".png").unwrap_or("").to_string();
                    if !cid.is_empty() {
                        p.champs.push((cid, lines(b)));
                    }
                }
            }
            "items" => {
                for b in body.split("patch-change-block").skip(1) {
                    let name = after(b, "class=\"change-title\"", "</h3>").map(|x| strip(x.split_once('>').map(|y| y.1).unwrap_or(x))).unwrap_or_default();
                    if !name.is_empty() {
                        p.items.push((name, lines(b)));
                    }
                }
            }
            "upcoming-skins-and-chromas" => {
                // premier bloc seulement : les skins ; le suivant liste les chromas
                let first = body.split("<div class=\"content-border\"").nth(1).unwrap_or("");
                for s in first.split("class=\"skin-title\"").skip(1) {
                    let n = strip(&format!("<{}", s.split("</h4>").next().unwrap_or("")));
                    if !n.is_empty() && !p.skins.contains(&n) {
                        p.skins.push(n);
                    }
                }
            }
            "top" | "patch-highlights" | "system-requirements" | "bugfixes-and-qol-changes" | "ranked-regalia" => {}
            _ if title.is_empty() => {}
            _ => p.sections.push((id.to_string(), title, body.matches("<li>").count())),
        }
    }
    p
}

// ---------------------------------------------------------------- sens d'un changement

/// nombres d'une valeur (« .67 », « 13 - 30 », « 8 / 16 / 24 ») ; page anglaise (point decimal)
fn nums(s: &str) -> Vec<f64> {
    let mut out = vec![];
    let mut cur = String::new();
    for c in s.chars().chain(std::iter::once(' ')) {
        if c.is_ascii_digit() || (c == '.' && !cur.contains('.')) {
            cur.push(c);
        } else {
            if cur.chars().any(|x| x.is_ascii_digit()) {
                if let Ok(x) = cur.trim_end_matches('.').parse::<f64>() {
                    out.push(x);
                }
            }
            cur.clear();
        }
    }
    out
}
/// +1 si la ligne aide le champion, -1 si elle le gene, 0 si on ne peut pas dire
fn line_sign(l: &Line) -> i32 {
    if l.tag != 0 {
        return l.tag as i32;
    }
    let (x, y) = (nums(&l.before), nums(&l.after));
    if x.is_empty() || y.is_empty() {
        return 0;
    }
    // meme forme : chaque valeur vote ; sinon les sommes (un ratio ajoute fait monter la somme)
    let d: f64 = if x.len() == y.len() { x.iter().zip(&y).map(|(a, b)| (b > a) as i32 as f64 - (b < a) as i32 as f64).sum() } else { y.iter().sum::<f64>() - x.iter().sum::<f64>() };
    let lab = l.label.to_lowercase();
    let low = ["cooldown", "cost", "cast time", "damage taken", "recharge", "price"].iter().any(|k| lab.contains(k));
    let d = if low { -d } else { d };
    (d > 0.0) as i32 - (d < 0.0) as i32
}
fn verdict(ls: &[Line]) -> &'static str {
    let up = ls.iter().filter(|l| line_sign(l) > 0).count();
    let dn = ls.iter().filter(|l| line_sign(l) < 0).count();
    match (up, dn) {
        (u, 0) if u > 0 => "buff",
        (0, d) if d > 0 => "nerf",
        (u, d) if u > d * 2 => "buff",
        (u, d) if d > u * 2 => "nerf",
        _ => "adjust",
    }
}

/// sens des lignes anglaises deja gardees d'un objet (« Ability Haste: 15 → 20 »)
pub fn sense(en: &[String]) -> &'static str {
    let ls: Vec<Line> = en
        .iter()
        .filter_map(|l| l.split_once(" → "))
        .filter_map(|(a, after)| a.rsplit_once(": ").map(|(label, before)| Line { label: label.into(), before: before.into(), after: after.into(), ..Default::default() }))
        .collect();
    verdict(&ls)
}

// ---------------------------------------------------------------- texte court d'une ligne

/// coupe a `n` caracteres au plus, sur une fin de mot
fn cut(v: &str, n: usize) -> String {
    if v.chars().count() <= n {
        return v.to_string();
    }
    let head: String = v.chars().take(n).collect();
    let head = head.rsplit_once(' ').map(|x| x.0).unwrap_or(&head);
    format!("{}…", head.trim_end_matches([' ', '+', '/', '(', ',']))
}
/// valeur sans ses parentheses (« 8 / 16 (+25% AD) » -> « 8 / 16 ») et le contenu de la premiere parenthese
fn core(v: &str) -> (String, String) {
    let v = v.split(" x (").next().unwrap_or(v);
    let (mut out, mut par, mut depth, mut done) = (String::new(), String::new(), 0u32, false);
    for c in v.chars() {
        match c {
            '(' => depth += 1,
            ')' => {
                depth = depth.saturating_sub(1);
                done |= depth == 0;
            }
            _ if depth == 0 => out.push(c),
            _ if !done => par.push(c),
            _ => {}
        }
    }
    (out.split_whitespace().collect::<Vec<_>>().join(" "), par.trim().to_string())
}
/// avant / apres courts : les chiffres hors parentheses s'ils changent, sinon le ratio entre parentheses
fn short(before: &str, after: &str) -> (String, String) {
    let ((b, bp), (a, ap)) = (core(before), core(after));
    let (b, a) = if b != a || bp.is_empty() || ap.is_empty() { (b, a) } else { (bp, ap) };
    (cut(&b, 44), cut(&a, 44))
}
/// « E · Dégâts : 8 / 16 → 12 / 21 », « Passif · … » ; chiffres et noms seulement
fn line_text(l: &Line, en: bool) -> String {
    let pre = match l.head.split_once(" - ") {
        Some((k, _)) if k.chars().count() <= 2 => k.to_string(),
        Some((k, _)) if k.to_lowercase().contains("passi") => (if en { "Passive" } else { "Passif" }).to_string(),
        Some((k, _)) => k.to_string(),
        None if l.head.to_lowercase().contains("base") || l.head.is_empty() => String::new(),
        None => l.head.clone(),
    };
    let pre = if pre.is_empty() { String::new() } else { format!("{pre} · ") };
    let sep = if en { ": " } else { " : " };
    match l.tag {
        1 => format!("{pre}{}{sep}{}", l.label, if en { "new" } else { "nouveau" }),
        -1 => format!("{pre}{}{sep}{}", l.label, if en { "removed" } else { "retiré" }),
        _ => {
            let (b, a) = short(&l.before, &l.after);
            format!("{pre}{}{sep}{b} → {a}", l.label)
        }
    }
}

// ---------------------------------------------------------------- reseau et cache

fn dir(cache: &Path) -> PathBuf {
    cache.join("patchnotes")
}
pub fn load(cache: &Path, patch: &str) -> Option<Notes> {
    serde_json::from_str(&std::fs::read_to_string(dir(cache).join(format!("{patch}.json"))).ok()?).ok()
}
/// adresse de la note (patch de l'API "16.24" -> 26.24) ; meme regle que seo::patch::notes_url
pub fn url(api: &str, lang: &str) -> String {
    let label = crate::tier::patch_label(api);
    let (a, b) = label.split_once('.').unwrap_or((&label, ""));
    let (ma, mi): (u32, u32) = (a.parse().unwrap_or(0), b.parse().unwrap_or(0));
    let s = if ma > 26 || (ma == 26 && mi >= 4) { format!("league-of-legends-patch-{ma}-{mi}-notes") } else { format!("patch-{ma}-{mi}-notes") };
    format!("https://www.leagueoflegends.com/{lang}/news/game-updates/{s}/")
}
/// chemin interdit par robots.txt (groupe « * ») ?
fn robots_deny(robots: &str, path: &str) -> bool {
    let mut star = false;
    for l in robots.lines() {
        let l = l.split('#').next().unwrap_or("").trim();
        let Some((k, v)) = l.split_once(':') else { continue };
        let (k, v) = (k.trim().to_lowercase(), v.trim());
        if k == "user-agent" {
            star = v == "*";
        } else if star && k == "disallow" && !v.is_empty() && path.starts_with(v) {
            return true;
        }
    }
    false
}

/// Lit la note officielle des patchs donnes (format API) qui n'ont pas encore de fichier. Une lecture par patch.
pub async fn fetch_missing(dd: &Dd, patches: &[(String, String)]) {
    let todo: Vec<&(String, String)> = patches.iter().filter(|(p, _)| !dir(dd.cache_dir()).join(format!("{p}.json")).exists()).collect();
    if todo.is_empty() {
        return;
    }
    let Ok(http) = reqwest::Client::builder().timeout(Duration::from_secs(30)).user_agent("ATMapp/1.0 (+https://atmapp.lol)").build() else { return };
    let robots = match http.get("https://www.leagueoflegends.com/robots.txt").send().await {
        Ok(r) if r.status().is_success() => r.text().await.unwrap_or_default(),
        _ => {
            eprintln!("Notes de patch : robots.txt illisible, lecture abandonnee");
            return;
        }
    };
    for (p, ver) in todo {
        let (fr_u, en_u) = (url(p, "fr-fr"), url(p, "en-us"));
        if [&fr_u, &en_u].iter().any(|u| robots_deny(&robots, u.trim_start_matches("https://www.leagueoflegends.com"))) {
            eprintln!("Notes de patch : {p} interdit par robots.txt");
            continue;
        }
        let get = |u: String| {
            let http = http.clone();
            async move {
                let r = http.get(&u).send().await.ok()?;
                if !r.status().is_success() {
                    return None;
                }
                r.text().await.ok()
            }
        };
        let (Some(fr), Some(en)) = (get(fr_u).await, get(en_u).await) else {
            eprintln!("Notes de patch : {p} injoignable");
            continue;
        };
        match build(dd, p, ver, &parse(&fr), &parse(&en)).await {
            Some(n) => {
                let _ = std::fs::create_dir_all(dir(dd.cache_dir()));
                let _ = std::fs::write(dir(dd.cache_dir()).join(format!("{p}.json")), serde_json::to_string(&n).unwrap_or_default());
                eprintln!("Notes de patch : {p}, {} champions, {} skins", n.champs.len(), n.skins.len());
            }
            None => eprintln!("Notes de patch : {p} illisible (format change ?)"),
        }
        tokio::time::sleep(Duration::from_secs(2)).await;
    }
}

async fn build(dd: &Dd, patch: &str, ver: &str, fr: &Page, en: &Page) -> Option<Notes> {
    if en.champs.is_empty() || en.champs.len() != fr.champs.len() {
        return None;
    }
    let champs = en
        .champs
        .iter()
        .zip(&fr.champs)
        .map(|((id, le), (_, lf))| NChamp { id: id.clone(), ty: verdict(le).into(), fr: lf.iter().take(3).map(|l| line_text(l, false)).collect(), en: le.iter().take(3).map(|l| line_text(l, true)).collect() })
        .collect();
    let item_json = dd.data_file(ver, "en_US", "item.json").await.unwrap_or(Value::Null);
    // plus petit identifiant du nom : l'objet de la Faille (les variantes d'Arena ont des numeros plus longs)
    let item_id = |name: &str| {
        item_json["data"].as_object().and_then(|m| m.iter().filter(|(_, v)| v["name"].as_str().map(|n| n.eq_ignore_ascii_case(name)).unwrap_or(false)).map(|(k, _)| k.clone()).min_by_key(|k| k.parse::<u64>().unwrap_or(u64::MAX))).unwrap_or_default()
    };
    let items = if en.items.len() == fr.items.len() {
        en.items
            .iter()
            .zip(&fr.items)
            .map(|((ne, le), (nf, lf))| NItem { id: item_id(ne), name_fr: nf.clone(), name_en: ne.clone(), fr: lf.iter().take(2).map(|l| line_text(l, false)).collect(), en: le.iter().take(2).map(|l| line_text(l, true)).collect() })
            .collect()
    } else {
        vec![]
    };
    let systems = en.sections.iter().filter_map(|(id, ne, n)| fr.sections.iter().find(|x| &x.0 == id).map(|(_, nf, _)| NSys { name_fr: nf.clone(), name_en: ne.clone(), n: *n })).collect();
    // skins : champion dont le nom figure dans celui du skin (le plus long), puis son numero dans Data Dragon
    let mut skins = vec![];
    if fr.skins.len() == en.skins.len() {
        let names = dd.champ_names();
        for (sf, se) in fr.skins.iter().zip(&en.skins) {
            let Some((cid, _)) = names.iter().filter(|(_, n)| se.to_lowercase().contains(&n.to_lowercase()) || sf.to_lowercase().contains(&n.to_lowercase())).max_by_key(|(_, n)| n.len()) else { continue };
            let Some(j) = dd.data_file(ver, "fr_FR", &format!("champion/{cid}.json")).await else { continue };
            let c = &j["data"][cid.as_str()];
            let key: i64 = c["key"].as_str().and_then(|k| k.parse().ok()).unwrap_or(0);
            let hit = c["skins"].as_array().and_then(|a| a.iter().find(|s| s["name"].as_str().map(|n| n.eq_ignore_ascii_case(sf)).unwrap_or(false)).cloned());
            if let (Some(h), true) = (hit, key > 0) {
                if let Some(id) = h["id"].as_str().and_then(|x| x.parse::<i64>().ok()) {
                    skins.push(NSkin { champ: key, skin: id, name_fr: sf.clone(), name_en: se.clone() });
                }
            }
        }
    }
    let at = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs() as i64).unwrap_or(0);
    Some(Notes { patch: patch.into(), at, champs, items, systems, skins })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn lecture_d_une_note() {
        let h = r#"<h2 id="patch-champions">Champions</h2><div class="patch-change-block"><img src="x/img/champion/Neeko.png"><h3 class="change-title">Neeko</h3>
        <h4 class="change-detail-title">Base Stats</h4><ul><li><strong>Attack Speed Ratio</strong>: .67 ⇒ <strong>.7</strong></li></ul>
        <h4>W - Shapesplitter</h4><ul><li><strong>Cooldown</strong>: 10 ⇒ 12</li><li><strong>Bug Fix</strong>: fixed.</li></ul></div>
        <div class="patch-change-block"><img src="x/img/champion/MonkeyKing.png"><h3 class="change-title">Wukong</h3><h4>R - Cyclone</h4><ul><li><strong>Cooldown</strong>: 130 / 110 / 90 ⇒ 130 / 120 / 110 seconds</li></ul></div>
        <h2 id="patch-items">Items</h2><div class="patch-change-block"><h3 class="change-title" id="x"><a>Iceborn Gauntlet</a></h3><ul><li><strong>Ability Haste</strong>: 15 ⇒ <strong>20</strong></li></ul></div>
        <h2 id="patch-aram:-mayhem">ARAM: Mayhem</h2><ul><li>a</li><li>b</li></ul>
        <h2 id="patch-upcoming-skins-and-chromas">Skins</h2><div class="content-border"><h4 class="skin-title"><a>Santa Yorick</a></h4></div><div class="content-border"><h4 class="skin-title"><a>Chroma</a></h4></div>"#;
        let p = parse(h);
        assert_eq!(p.champs.len(), 2);
        assert_eq!(p.champs[0].0, "Neeko");
        assert_eq!(p.champs[0].1.len(), 2);
        assert_eq!(verdict(&p.champs[0].1), "adjust");
        assert_eq!(verdict(&p.champs[1].1), "nerf");
        assert_eq!((sense(&["Ability Haste: 15 → 20".into()]), sense(&["Cost: 850g → 950g".into()]), sense(&[])), ("buff", "nerf", "adjust"));
        assert_eq!(line_text(&p.champs[1].1[0], true), "R · Cooldown: 130 / 110 / 90 → 130 / 120 / 110 seconds");
        assert_eq!(p.items[0].0, "Iceborn Gauntlet");
        assert_eq!(short("13 - 30 (+30% bonus AD)", "13 - 30 (+25% bonus AD)"), ("+30% bonus AD".to_string(), "+25% bonus AD".to_string()));
        assert_eq!(short("8 / 16 (+25% AD) x (1 + 0.3)", "12 / 21 (+25% AD)"), ("8 / 16".to_string(), "12 / 21".to_string()));
        assert_eq!(p.sections, vec![("aram:-mayhem".to_string(), "ARAM: Mayhem".to_string(), 2)]);
        assert_eq!(p.skins, vec!["Santa Yorick".to_string()]);
        assert!(robots_deny("User-agent: *\nDisallow: /fr-fr/news/", "/fr-fr/news/game-updates/x/"));
        assert!(!robots_deny("User-agent: *\nAllow: /", "/fr-fr/news/game-updates/x/"));
    }
}
