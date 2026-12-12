//! Pages lisibles par les moteurs de recherche.
//! Le site est une page unique (routes en #/...). Pour Google, les memes pages existent aussi a de vraies
//! adresses (/champion/Fiora, /tierlist, /matchups/Fiora/Jax...) : le serveur renvoie index.html avec
//! un titre, une description et un court texte propres a la page. Le script prend ensuite le relais.

use crate::App;
const ROLE_FR: [(&str, &str); 5] = [("TOP", "Top"), ("JUNGLE", "Jungle"), ("MIDDLE", "Mid"), ("BOTTOM", "ADC"), ("UTILITY", "Support")];
use axum::extract::{Path, State};
use axum::http::{header, HeaderMap};
use axum::response::{IntoResponse, Response};
use serde_json::Value;
use std::sync::Arc;

type St = State<Arc<App>>;

fn esc(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}
fn nf1(x: f64) -> String {
    format!("{:.1}", x).replace('.', ",")
}
fn origin(h: &HeaderMap) -> String {
    let host = h.get(header::HOST).and_then(|v| v.to_str().ok()).unwrap_or("localhost");
    let proto = h.get("x-forwarded-proto").and_then(|v| v.to_str().ok()).unwrap_or(if host.starts_with("localhost") || host.starts_with("127.") { "http" } else { "https" });
    format!("{proto}://{host}")
}
fn mode_fr(m: &str) -> &'static str {
    match m {
        "aram" => "ARAM",
        "arena" => "Arena",
        "mayhem" => "ARAM Mayhem",
        _ => "classé",
    }
}

struct Meta {
    title: String,
    desc: String,
    path: String,
    body: String,
}

/// index.html avec le titre, la description, l'adresse canonique et le texte de la page
fn render(app: &App, h: &HeaderMap, m: Meta) -> Response {
    let html = std::fs::read_to_string(app.web.join("index.html")).unwrap_or_default();
    let url = format!("{}{}", origin(h), m.path);
    let head = format!(
        "<title>{t}</title>\n<meta name=\"description\" content=\"{d}\">\n<link rel=\"canonical\" href=\"{u}\">\n\
         <meta property=\"og:type\" content=\"website\">\n<meta property=\"og:site_name\" content=\"ATMapp\">\n\
         <meta property=\"og:title\" content=\"{t}\">\n<meta property=\"og:description\" content=\"{d}\">\n<meta property=\"og:url\" content=\"{u}\">\n\
         <meta property=\"og:image\" content=\"{o}/logo-full.png\">\n<meta name=\"twitter:card\" content=\"summary\">",
        t = esc(&m.title),
        d = esc(&m.desc),
        u = esc(&url),
        o = origin(h)
    );
    let mut out = html;
    if let (Some(a), Some(b)) = (out.find("<title>"), out.find("</title>")) {
        out.replace_range(a..b + 8, "");
    }
    if let Some(a) = out.find("<meta name=\"description\"") {
        if let Some(b) = out[a..].find('>') {
            out.replace_range(a..a + b + 1, "");
        }
    }
    out = out.replacen("<meta charset=\"utf-8\">", &format!("<meta charset=\"utf-8\">\n{head}"), 1);
    // texte de la page dans <main> : lu par les moteurs, remplace par l'appli des que le script tourne
    out = out.replacen("<main id=\"view\" class=\"pg-in\" tabindex=\"-1\"></main>", &format!("<main id=\"view\" class=\"pg-in\" tabindex=\"-1\"><article class=\"seo\">{}</article></main>", m.body), 1);
    ([(header::CONTENT_TYPE, "text/html; charset=utf-8"), (header::CACHE_CONTROL, "no-cache")], out).into_response()
}

fn f(v: &Value) -> f64 {
    v.as_f64().unwrap_or(0.0)
}

pub async fn champion(State(app): St, h: HeaderMap, Path(p): Path<Vec<(String, String)>>) -> Response {
    let get = |k: &str| p.iter().find(|x| x.0 == k).map(|x| x.1.clone());
    let key = get("key").unwrap_or_default();
    let mode = get("mode").unwrap_or_else(|| "ranked".into());
    let mode = if ["aram", "arena", "mayhem"].contains(&mode.as_str()) { mode } else { "ranked".into() };
    let role = get("role");
    let Some(d) = app.tier.champion(&key, &mode, role.as_deref(), &app.dd) else {
        return render(&app, &h, Meta { title: format!("{key} : build et statistiques | ATMapp"), desc: "Builds, runes et matchups League of Legends.".into(), path: format!("/champion/{key}"), body: String::new() });
    };
    let name = d["name"].as_str().unwrap_or(&key).to_string();
    let patch = d["patch"].as_str().unwrap_or("").to_string();
    let e = &d["entry"];
    let rf = e["role"].as_str().and_then(|r| ROLE_FR.iter().find(|x| x.0 == r)).map(|x| x.1).unwrap_or("");
    let mut path = format!("/champion/{}", d["key"].as_str().unwrap_or(&key));
    if mode != "ranked" || role.is_some() {
        path.push_str(&format!("/{mode}"));
    }
    if let Some(r) = &role {
        path.push_str(&format!("/{r}"));
    }
    let (title, desc, body);
    if mode == "ranked" {
        let names = |v: &Value, k: &str| -> Vec<String> { v.as_array().map(|a| a.iter().filter_map(|x| x[k].as_str().map(String::from)).collect()).unwrap_or_default() };
        let ks = names(&d["runes"]["keystones"], "name");
        let core = names(&d["items"]["core"], "name");
        let strong = names(&d["matchups"]["strong"], "name");
        let weak = names(&d["matchups"]["weak"], "name");
        let sk = d["skills"][0]["order"].as_str().unwrap_or("").to_string();
        title = format!("{name} build {rf} : runes, objets et counters (patch {patch}) | ATMapp");
        desc = format!(
            "Build {name} {rf} en classé, patch {patch} : {}{}. {} % de victoires sur {} parties. Runes, sorts, ordre des compétences et matchups.",
            ks.first().map(|k| format!("{k}, ")).unwrap_or_default(),
            core.iter().take(3).cloned().collect::<Vec<_>>().join(", "),
            nf1(f(&e["wr"])),
            f(&e["g"]) as i64
        );
        body = format!(
            "<h1>{n} {r} : build, runes et matchups</h1><p>Patch {p}, parties classées : {wr} % de victoires, {pr} % de pickrate, tier {t}.</p>\
             <h2>Runes</h2><p>{ks}</p><h2>Objets</h2><p>{core}</p><h2>Compétences</h2><p>{sk}</p>\
             <h2>Matchups favorables</h2><p>{st}</p><h2>Matchups difficiles</h2><p>{wk}</p>",
            n = esc(&name),
            r = esc(rf),
            p = esc(&patch),
            wr = nf1(f(&e["wr"])),
            pr = nf1(f(&e["pr"])),
            t = esc(e["tier"].as_str().unwrap_or("")),
            ks = esc(&ks.join(", ")),
            core = esc(&core.join(", ")),
            sk = esc(&sk.chars().map(|c| c.to_string()).collect::<Vec<_>>().join(" puis ")),
            st = esc(&strong.join(", ")),
            wk = esc(&weak.join(", "))
        );
    } else {
        title = format!("{name} {} : build, objets et augments (patch {patch}) | ATMapp", mode_fr(&mode));
        desc = format!("Build {name} en {} au patch {patch} : objets et augments les plus joués et ceux qui gagnent le plus.", mode_fr(&mode));
        body = format!("<h1>{} en {}</h1><p>Objets et augments, patch {}.</p>", esc(&name), mode_fr(&mode), esc(&patch));
    }
    render(&app, &h, Meta { title, desc, path, body })
}

pub async fn tierlist(State(app): St, h: HeaderMap, p: Option<Path<String>>) -> Response {
    let mode = p.map(|x| x.0).unwrap_or_else(|| "ranked".into());
    let mode = if ["aram", "arena", "mayhem"].contains(&mode.as_str()) { mode } else { "ranked".into() };
    let t = app.tier.tierlist(&mode, None, &app.dd);
    let patch = t["patch"].as_str().unwrap_or("").to_string();
    let mut rows = String::new();
    for c in t["champs"].as_array().into_iter().flatten().take(40) {
        let rf = c["role"].as_str().and_then(|r| ROLE_FR.iter().find(|x| x.0 == r)).map(|x| x.1).unwrap_or("");
        rows.push_str(&format!("<li><a href=\"/champion/{}\">{}</a> {} : tier {}, {} %</li>", esc(c["key"].as_str().unwrap_or("")), esc(c["name"].as_str().unwrap_or("")), esc(rf), esc(c["tier"].as_str().unwrap_or("")), nf1(f(&c["wr"]))));
    }
    let m = if mode == "ranked" { String::new() } else { format!(" {}", mode_fr(&mode)) };
    render(&app, &h, Meta {
        title: format!("Tierlist LoL{m} patch {patch} : meilleurs champions par rôle | ATMapp"),
        desc: format!("Tierlist League of Legends{m} du patch {patch}, rôle par rôle, calculée sur {} parties : winrate, pickrate et builds de chaque champion.", f(&t["matches"]) as i64),
        path: if mode == "ranked" { "/tierlist".into() } else { format!("/tierlist/{mode}") },
        body: format!("<h1>Tierlist{m} patch {}</h1><ol>{rows}</ol>", esc(&patch)),
    })
}

pub async fn matchup(State(app): St, h: HeaderMap, Path((a, b)): Path<(String, String)>) -> Response {
    let (na, nb) = (app.dd.champ_by_id(&a).name, app.dd.champ_by_id(&b).name);
    let m = app.tier.matchup2(&a, &b, &app.dd);
    let (g, wr) = (f(&m["g"]), f(&m["wr"]));
    render(&app, &h, Meta {
        title: format!("{na} contre {nb} : matchup, build et conseils | ATMapp"),
        desc: format!("{na} contre {nb} : {} % de victoires pour {na} sur {} parties. Écart d'or, duels niveau par niveau, build et runes pour ce matchup.", nf1(wr), g as i64),
        path: format!("/matchups/{a}/{b}"),
        body: format!("<h1>{} contre {}</h1><p>{} % de victoires pour {} sur {} parties classées.</p>", esc(&na), esc(&nb), nf1(wr), esc(&na), g as i64),
    })
}

pub async fn simple(State(app): St, h: HeaderMap, uri: axum::http::Uri) -> Response {
    let path = uri.path().trim_end_matches('/').to_string();
    let (title, desc) = match path.as_str() {
        "/ladder" => ("Classement LoL EUW : meilleurs joueurs Challenger | ATMapp", "Classement des meilleurs joueurs League of Legends en Solo/Duo et en Flex, serveur par serveur."),
        "/matchups" => ("Matchups LoL : qui gagne la lane ? | ATMapp", "Choisis deux champions : winrate du face-à-face, écart d'or minute par minute, duels par niveau, build et vidéos."),
        "/studio" => ("Statistiques League of Legends du patch | ATMapp", "Champions les plus joués, les plus bannis et ceux qui gagnent le plus, calculés sur les parties classées collectées."),
        "/pros" => ("Équipes pros LoL et leurs comptes classés | ATMapp", "Effectifs LEC, LCK, LPL, LFL et comptes Solo/Duo des joueurs pros."),
        "/conditions" => ("Conditions d'utilisation | ATMapp", "Conditions d'utilisation d'ATMapp, site et application de statistiques League of Legends."),
        "/confidentialite" => ("Politique de confidentialité | ATMapp", "Données traitées par ATMapp et tes droits."),
        _ => ("ATMapp : stats, builds et overlay League of Legends", "Profils de joueurs, tierlist, builds, matchups et overlay en jeu pour League of Legends."),
    };
    render(&app, &h, Meta { title: title.into(), desc: desc.into(), path: if path.is_empty() { "/".into() } else { path.clone() }, body: String::new() })
}

pub async fn robots(h: HeaderMap) -> Response {
    let body = format!("User-agent: *\nAllow: /\nDisallow: /api/\nDisallow: /rec/\n\nSitemap: {}/sitemap.xml\n", origin(&h));
    ([(header::CONTENT_TYPE, "text/plain; charset=utf-8")], body).into_response()
}

pub async fn sitemap(State(app): St, h: HeaderMap) -> Response {
    let o = origin(&h);
    let mut urls: Vec<String> = ["/", "/tierlist", "/tierlist/aram", "/matchups", "/ladder", "/studio", "/pros", "/conditions", "/confidentialite"].iter().map(|p| format!("{o}{p}")).collect();
    let t = app.tier.tierlist("ranked", None, &app.dd);
    let mut seen = std::collections::HashSet::new();
    let list = t["champs"].as_array().cloned().unwrap_or_default();
    for c in &list {
        let k = c["key"].as_str().unwrap_or("").to_string();
        if !k.is_empty() && seen.insert(k.clone()) {
            urls.push(format!("{o}/champion/{k}"));
            urls.push(format!("{o}/champion/{k}/aram"));
        }
    }
    // matchups les plus joues : chaque champion contre ses adversaires les plus frequents (meme poste)
    for c in list.iter().take(120) {
        let k = c["key"].as_str().unwrap_or("");
        if let Some(d) = app.tier.champion(k, "ranked", c["role"].as_str(), &app.dd) {
            for side in ["strong", "weak"] {
                for m in d["matchups"][side].as_array().into_iter().flatten().take(3) {
                    if let Some(b) = m["key"].as_str() {
                        urls.push(format!("{o}/matchups/{k}/{b}"));
                    }
                }
            }
        }
    }
    urls.dedup();
    let mut x = String::from("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<urlset xmlns=\"http://www.sitemaps.org/schemas/sitemap/0.9\">\n");
    for u in urls {
        x.push_str(&format!("<url><loc>{}</loc></url>\n", esc(&u)));
    }
    x.push_str("</urlset>\n");
    ([(header::CONTENT_TYPE, "application/xml; charset=utf-8")], x).into_response()
}
