//! Pages lisibles par les moteurs de recherche (et sans JavaScript).
//! Chaque page publique existe a une vraie adresse (/champion/Fiora, /tierlist, /matchups/Fiora/Jax...) :
//! le serveur renvoie index.html avec le titre, la description, le JSON-LD et TOUT le contenu de la page
//! dans <main>, calcule a partir des memes donnees que l'API. Le script prend ensuite le relais.
//!
//! Un fichier par type de page. En tete de chaque fichier : les textes (phrases, titres) dans des
//! fonctions a part, pour qu'on puisse les reecrire sans toucher au calcul des donnees.
//! Structure commune de chaque page (voir page()) : un seul H1, la reponse courte (2 a 4 phrases),
//! une ligne de fraicheur, puis les sections H2.

pub(crate) mod champion;
mod hubs;
mod legal;
mod matchup;
mod patch;
mod tierlist;

pub use champion::{champion, counters};
pub use hubs::{home, ladder, matchups_hub, pros, studio};
pub(crate) use hubs::warm_home;
pub use legal::{about, contact, legal, mentions};
pub use tierlist::tierlist;
pub use patch::{patch_hub, patch_latest, patch_page};

use crate::i18n::{href, t};
use crate::App;
use axum::extract::State;
use axum::http::{header, HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};
use serde_json::{json, Value};
use std::collections::HashSet;
use std::sync::Arc;

type St = State<Arc<App>>;

// ---------------------------------------------------------------- textes communs

const BRAND: &str = "ATMapp";
fn site_desc() -> &'static str {
    t("Stats, builds, tier list et matchups League of Legends calculés sur nos propres parties collectées.", "League of Legends stats, builds, tier list and matchups computed from games we collect ourselves.")
}
fn org_desc() -> &'static str {
    t("ATMapp, site de statistiques League of Legends en français.", "ATMapp, a League of Legends stats site in French and English.")
}
pub(crate) const CONTACT_MAIL: &str = "atmapplol@gmail.com";
/// premier patch de la collecte (mis a jour par le serveur a chaque relecture de stats.json)
static FIRST_PATCH: std::sync::RwLock<String> = std::sync::RwLock::new(String::new());
pub fn set_first_patch(p: &str) {
    *FIRST_PATCH.write().unwrap() = p.to_string();
}
/// groupe de rangs d'une vue (tier::E_PLUS, OTHER ou all)
fn band_fr(b: &str) -> &'static str {
    match b {
        "emerald_plus" => t("Émeraude et plus", "Emerald and above"),
        "other" => t("sous Émeraude", "below Emerald"),
        _ => t("tous rangs", "all ranks"),
    }
}
/// ce que couvrent les chiffres classes (champ `scope` des donnees) : « patch 16.24, Émeraude et plus »,
/// ou pour l'ancien agregat « patchs 14.24 à 16.24 cumulés, tous rangs »
pub(crate) fn scope_short(sc: &Value) -> String {
    let p = pn(&sc["patch"]);
    if sc["legacy"] == true {
        l!("patchs {} à {p} cumulés, tous rangs", "patches {} to {p} combined, all ranks", pn(&sc["from"]))
    } else if sc["window"] == true {
        l!("patchs {} et {p}, {}", "patches {} and {p}, {}", pn(&sc["from"]), band_fr(s(&sc["band"])))
    } else {
        format!("patch {p}, {}", band_fr(s(&sc["band"])))
    }
}
/// meme chose dans une phrase : « du patch 16.24, Émeraude et plus », « des patchs 14.24 à 16.24 cumulés, tous rangs »
pub(crate) fn scope_in(sc: &Value) -> String {
    let w = if sc["legacy"] == true || sc["window"] == true { t("des", "across") } else { t("du", "in") };
    format!("{w} {}", scope_short(sc))
}
/// ligne de fraicheur des pages classees : patch, groupe de rangs et parties de la vue par defaut. La date est
/// ajoutee par main_html depuis Meta::updated, la meme que dateModified et le lastmod du sitemap.
pub(crate) fn fresh_ranked(sc: &Value, games: f64) -> String {
    if sc["legacy"] == true {
        l!("Données cumulées de {} parties classées des patchs {} à {}, tous rangs.", "Combined data from {} ranked games, patches {} to {}, all ranks.", int(games), pn(&sc["from"]), pn(&sc["patch"]))
    } else if sc["window"] == true {
        l!("Données des patchs {} et {}, {} : {} parties classées.", "Patches {} and {} data, {}: {} ranked games.", pn(&sc["from"]), pn(&sc["patch"]), band_fr(s(&sc["band"])), int(games))
    } else {
        l!("Données du patch {}, {} : {} parties classées.", "Patch {} data, {}: {} ranked games.", pn(&sc["patch"]), band_fr(s(&sc["band"])), int(games))
    }
}
/// numero officiel d'un patch de l'API, echappe, pour l'affichage (tier::patch_label) : "16.24" -> "26.24"
pub(crate) fn pn(v: &Value) -> String {
    esc(&crate::tier::patch_label(s(v)))
}
/// periode d'une vue en titre : « Patch 26.24 », ou pour l'ancien agregat « Patchs 24.24 à 26.24 cumulés »
pub(crate) fn scope_title(sc: &Value) -> String {
    if sc["legacy"] == true {
        l!("Patchs {} à {} cumulés", "Patches {} to {} combined", pn(&sc["from"]), pn(&sc["patch"]))
    } else if sc["window"] == true {
        l!("Patchs {} et {}", "Patches {} and {}", pn(&sc["from"]), pn(&sc["patch"]))
    } else {
        format!("Patch {}", pn(&sc["patch"]))
    }
}
/// patch le plus recent collecte (les modes d'un autre patch ne sont plus dans le jeu)
pub(crate) fn current_patch(app: &App) -> Value {
    app.tier.scope()["current"].clone()
}
/// ligne de fraicheur des modes (ARAM, Arena, Mayhem), qui cumulent tous les patchs depuis le debut de la collecte
fn fresh_line(patch: &str, games: f64) -> String {
    let first = FIRST_PATCH.read().unwrap().clone();
    let label = |p: &str| esc(&crate::tier::patch_label(p));
    let window = if first.is_empty() || first == patch { l!("jusqu'au patch {}", "up to patch {}", label(patch)) } else { l!("depuis le patch {} jusqu'au patch {}", "from patch {} to patch {}", label(&first), label(patch)) };
    l!("Données cumulées de {} parties collectées {window}.", "Combined data from {} games collected {window}.", int(games))
}
fn not_found_text(path: &str) -> (&'static str, String) {
    (
        t("Cette page n'existe pas", "This page doesn't exist"),
        l!(
            "L'adresse {} ne mène à aucune page d'ATMapp. Chercher un joueur ou un champion, ou repartir d'une page ci-dessous.",
            "The address {} doesn't lead to any ATMapp page. Search for a player or a champion, or start again from a page below.",
            esc(path)
        ),
    )
}
fn crumb_home() -> &'static str {
    t("Accueil", "Home")
}

// ---------------------------------------------------------------- donnees de reference

pub(crate) const ROLES: [(&str, &str); 5] = [("TOP", "Top"), ("JUNGLE", "Jungle"), ("MIDDLE", "Mid"), ("BOTTOM", "Bot"), ("UTILITY", "Support")];
/// Pages qui n'existent que dans l'interface (profils, recherche, fonctions du PC) : servies, mais pas indexees.
/// Les sous-adresses inconnues de /champion, /tierlist, /matchup(s) sont des 404.
const SPA: [&str; 14] = ["p", "game", "live", "multi", "duel", "watch", "search", "settings", "overlays", "recordings", "champselect", "collections", "ladder", "pros"];
/// date du dernier changement de texte des pages fixes (legal.rs) : lastmod du sitemap. A changer avec leur texte.
const STATIC_DATE: i64 = 1797033600; // 2026-12-12

/// Sous-adresse qui n'existe pas sous /champion ou /tierlist (mode ou poste inconnu) : 404, pas une copie de la page
pub(crate) fn unknown_sub(path: &str) -> bool {
    let seg: Vec<&str> = path.trim_matches('/').split('/').collect();
    let role_ok = |r: &str| ROLES.iter().any(|x| x.0 == r);
    match seg.as_slice() {
        ["champion", _, m] => !["ranked", "aram", "arena", "mayhem", "counters"].contains(m),
        ["champion", _, "ranked", r] => !role_ok(r),
        ["champion", _, _, _] => true,
        ["tierlist", m] => !["ranked", "aram", "arena", "mayhem"].contains(m),
        ["tierlist", "ranked", r] => !role_ok(r),
        ["tierlist", _, _] => true,
        _ => false,
    }
}

/// Adresse canonique d'un chemin public, ou None s'il l'est deja : /index.html -> /, slash final retire,
/// casse du champion (/champion/ahri -> /champion/Ahri), poste de tierlist (/tierlist/ranked/mid ou middle -> MIDDLE).
/// Tout en une fois : une seule redirection. `champ` donne la cle exacte d'un champion (insensible a la casse).
pub(crate) fn canon_path(path: &str, champ: impl Fn(&str) -> Option<String>) -> Option<String> {
    if path == "/index.html" {
        return Some("/".into());
    }
    let trimmed = path.trim_end_matches('/');
    let mut seg: Vec<String> = trimmed.split('/').skip(1).map(String::from).collect();
    let role = |r: &str| -> Option<&'static str> {
        let r = r.to_ascii_lowercase();
        ROLES.iter().find(|x| x.0.eq_ignore_ascii_case(&r) || role_slug(x.0) == r || x.1.eq_ignore_ascii_case(&r)).map(|x| x.0)
    };
    match seg.first().map(String::as_str) {
        Some("champion") if seg.len() >= 2 => {
            if let Some(k) = champ(&seg[1]) {
                seg[1] = k;
            }
            if seg.len() >= 3 {
                let m = seg[2].to_ascii_lowercase();
                if ["ranked", "aram", "arena", "mayhem", "counters"].contains(&m.as_str()) {
                    seg[2] = m;
                }
            }
            if seg.len() == 4 && seg[2] == "ranked" {
                if let Some(r) = role(&seg[3]) {
                    seg[3] = r.into();
                }
            }
        }
        Some("tierlist") if seg.len() >= 2 => {
            seg[1] = seg[1].to_ascii_lowercase();
            if seg.len() == 3 {
                if let Some(r) = role(&seg[2]) {
                    seg[2] = r.into();
                }
            }
        }
        _ => {}
    }
    let out = if seg.is_empty() { "/".to_string() } else { format!("/{}", seg.join("/")) };
    (out != path).then_some(out)
}

// ---------------------------------------------------------------- petits outils

pub(crate) fn esc(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}
pub(crate) fn nf1(x: f64) -> String {
    format!("{:.1}", x).replace('.', &crate::i18n::dec().to_string())
}
/// 707829 -> « 707 829 » (espace fine insecable), « 707,829 » en anglais
pub(crate) fn int(x: f64) -> String {
    let sep = crate::i18n::thousands();
    let s = (x.round() as i64).to_string();
    let n = s.len();
    s.chars().enumerate().fold(String::new(), |mut o, (i, c)| {
        if i > 0 && (n - i) % 3 == 0 && c != '-' && !o.ends_with('-') {
            o.push_str(sep);
        }
        o.push(c);
        o
    })
}
pub(crate) fn pct(x: f64) -> String {
    l!("{} %", "{}%", nf1(x))
}
pub(crate) fn f(v: &Value) -> f64 {
    v.as_f64().unwrap_or(0.0)
}
pub(crate) fn s(v: &Value) -> &str {
    v.as_str().unwrap_or("")
}
pub(crate) fn arr(v: &Value) -> &[Value] {
    v.as_array().map(|a| a.as_slice()).unwrap_or(&[])
}
pub(crate) fn role_fr(r: &str) -> &'static str {
    ROLES.iter().find(|x| x.0 == r).map(|x| x.1).unwrap_or("")
}
/// poste dans une adresse de matchup (/matchup/a-vs-b/adc) : « adc » reste, c'est ce que les joueurs tapent
pub(crate) fn role_slug(r: &str) -> &'static str {
    match r {
        "TOP" => "top",
        "JUNGLE" => "jungle",
        "MIDDLE" => "mid",
        "BOTTOM" => "adc",
        "UTILITY" => "support",
        _ => "",
    }
}
pub(crate) fn mode_fr(m: &str) -> &'static str {
    match m {
        "aram" => "ARAM",
        "arena" => "Arena",
        "mayhem" => "ARAM Mayhem",
        _ => t("classé", "ranked"),
    }
}
pub(crate) fn mode_of(m: &str) -> &'static str {
    match m {
        "aram" => "aram",
        "arena" => "arena",
        "mayhem" => "mayhem",
        _ => "ranked",
    }
}
/// QWE -> « Q puis W puis E »
/// icone de poste (memes traces que app.js ROLE_SVG) ; decorative, le nom du poste est dans le texte
pub(crate) fn role_svg(r: &str) -> String {
    let p = match r {
        "TOP" => r#"<path d="M3 3h13l-4 4H7v5l-4 4z"/><path d="M21 7v14H7l4-4h6v-6z" opacity=".45"/>"#,
        "JUNGLE" => r#"<path d="M5 3c4 3 6 7 6 13l-3-2c0-4-1-8-3-11zm14 0c-4 3-6 7-6 13l3-2c0-4 1-8 3-11zM12 9c1 3 1 7 0 12-1-5-1-9 0-12z"/>"#,
        "MIDDLE" => r#"<path d="M17 3h4v4L7 21H3v-4z"/><path d="M3 3h7l-7 7zm18 18h-7l7-7z" opacity=".45"/>"#,
        "BOTTOM" => r#"<path d="M21 21H8l4-4h5v-5l4-4z"/><path d="M3 17V3h14l-4 4H7v6z" opacity=".45"/>"#,
        "UTILITY" => r#"<path d="M12 4l3 3-3 4-3-4zm-9 4h6l2 3-3 3zm18 0h-6l-2 3 3 3zm-9 6l2 2v5h-4v-5z"/>"#,
        _ => return String::new(),
    };
    format!("<svg class=\"a-ri\" viewBox=\"0 0 24 24\" aria-hidden=\"true\">{p}</svg>")
}
/// filtre de poste du design d'origine : l'icone seule, le nom en texte accessible (et en bulle au survol, ui.css)
pub(crate) fn role_btn_inner(r: &str, label: &str) -> String {
    format!("{}<span class=\"sr-only\">{label}</span>", role_svg(r))
}
/// « 1 partie », « 2 parties » (nombre au format francais)
pub(crate) fn plural(n: f64, w: &str) -> String {
    format!("{} {w}{}", int(n), if n >= 2.0 { "s" } else { "" })
}
pub(crate) fn order(o: &str) -> String {
    o.chars().map(|c| c.to_string()).collect::<Vec<_>>().join(t(" puis ", " then "))
}
/// date (jour mois annee) d'un horodatage unix
pub(crate) fn date_fr(ts: i64) -> String {
    let (y, m, d) = civil(ts);
    const M: [&str; 12] = ["janvier", "février", "mars", "avril", "mai", "juin", "juillet", "août", "septembre", "octobre", "novembre", "décembre"];
    const ME: [&str; 12] = ["January", "February", "March", "April", "May", "June", "July", "August", "September", "October", "November", "December"];
    if crate::i18n::en() {
        return format!("{} {d}, {y}", ME[(m - 1) as usize]);
    }
    format!("{d} {} {y}", M[(m - 1) as usize])
}
fn date_iso(ts: i64) -> String {
    let (y, m, d) = civil(ts);
    format!("{y:04}-{m:02}-{d:02}")
}
fn civil(ts: i64) -> (i64, i64, i64) {
    let z = ts.div_euclid(86400) + 719468;
    let era = z.div_euclid(146097);
    let doe = z - era * 146097;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    (yoe + era * 400 + if m <= 2 { 1 } else { 0 }, m, d)
}
pub(crate) fn spell_fr(id: &str) -> &'static str {
    if crate::i18n::en() {
        return match id {
            "SummonerFlash" | "4" => "Flash",
            "SummonerDot" | "14" => "Ignite",
            "SummonerTeleport" | "12" => "Teleport",
            "SummonerSmite" | "11" => "Smite",
            "SummonerHaste" | "6" => "Ghost",
            "SummonerHeal" | "7" => "Heal",
            "SummonerBarrier" | "21" => "Barrier",
            "SummonerExhaust" | "3" => "Exhaust",
            "SummonerBoost" | "1" => "Cleanse",
            "SummonerMana" | "13" => "Clarity",
            "SummonerSnowball" | "32" => "Mark",
            _ => "",
        };
    }
    match id {
        "SummonerFlash" | "4" => "Saut éclair",
        "SummonerDot" | "14" => "Embrasement",
        "SummonerTeleport" | "12" => "Téléportation",
        "SummonerSmite" | "11" => "Châtiment",
        "SummonerHaste" | "6" => "Fantôme",
        "SummonerHeal" | "7" => "Soins",
        "SummonerBarrier" | "21" => "Barrière",
        "SummonerExhaust" | "3" => "Fatigue",
        "SummonerBoost" | "1" => "Purge",
        "SummonerMana" | "13" => "Clarté",
        "SummonerSnowball" | "32" => "Marque",
        _ => "",
    }
}
pub(crate) fn shard_fr(id: i64) -> &'static str {
    if crate::i18n::en() {
        return match id {
            5005 => "attack speed",
            5008 => "adaptive force",
            5007 => "ability haste",
            5010 => "move speed",
            5001 => "scaling health",
            5011 => "health",
            5013 => "tenacity and slow resist",
            5002 => "armor",
            5003 => "magic resist",
            _ => "",
        };
    }
    match id {
        5005 => "vitesse d'attaque",
        5008 => "force adaptative",
        5007 => "accélération de compétence",
        5010 => "vitesse de déplacement",
        5001 => "PV selon le niveau",
        5011 => "PV",
        5013 => "ténacité et résistance aux ralentissements",
        5002 => "armure",
        5003 => "résistance magique",
        _ => "",
    }
}
pub(crate) fn table(head: &[&str], rows: Vec<Vec<String>>) -> String {
    if rows.is_empty() {
        return String::new();
    }
    let mut t = String::from("<table><thead><tr>");
    for h in head {
        t.push_str(&format!("<th>{h}</th>"));
    }
    t.push_str("</tr></thead><tbody>");
    for r in rows {
        t.push_str("<tr>");
        for c in r {
            t.push_str(&format!("<td>{c}</td>"));
        }
        t.push_str("</tr>");
    }
    t.push_str("</tbody></table>");
    t
}
/// Echelle de couleur des winrates (decision d'Edwin du 2026-12-13) : seule source des seuils. render() les
/// recopie dans <html data-wr> pour le script (app.js wrClass) ; ui.css a une classe par palier (a-wr0 a a-wr5).
/// Bornes basses des paliers 1 a 5, en % (decision du 2026-12-13, bleu des 50 %) : < 45 rouge, 45-48 orange clair,
/// 48-50 gris, 50-55 bleu, 55-60 ambre, >= 60 orange vif.
pub(crate) const WR_SCALE: [f64; 5] = [45.0, 48.0, 50.0, 55.0, 60.0];
/// Echelle de couleur des notes /100 d'une partie (anneaux de score ; decision d'Edwin du 2026-12-13), seule source :
/// recopiee dans <html data-sc> pour le script (app.js scClass), une classe par palier dans ui.css (a-sc0 a a-sc5).
/// < 40 rouge, 40-50 orange clair, 50-60 gris, 60-70 bleu, 70-85 ambre, >= 85 orange vif. La note vaut 4 + 40 si
/// victoire + 55 x percentile dans la partie : un perdant moyen est vers 31, un gagnant moyen vers 71.
pub(crate) const SCORE_SCALE: [f64; 5] = [40.0, 50.0, 60.0, 70.0, 85.0];
/// sous ce nombre de parties, le winrate reste gris (a-wrn), quelle que soit sa valeur
pub(crate) const WR_MIN_GAMES: f64 = 10.0;
/// classe de couleur d'un winrate (arrondi a 0,1 comme il est affiche)
pub(crate) fn wr_class(wr: f64, games: f64) -> &'static str {
    if games < WR_MIN_GAMES {
        return "a-wrn";
    }
    let wr = (wr * 10.0).round() / 10.0;
    ["a-wr0", "a-wr1", "a-wr2", "a-wr3", "a-wr4", "a-wr5"][WR_SCALE.iter().filter(|t| wr >= **t).count()]
}
/// cellule de winrate : valeur coloree par l'echelle, puce d'evolution, barre divergente autour de 50 %
/// (dessinee en CSS a partir de --d, sans script). `delta` : evolution depuis le patch precedent, en points.
/// puce d'evolution du winrate (tier::history : ecart avec la photo d'il y a au moins 20 h) ; rien sous 0,05 point
pub(crate) fn delta_chip(delta: Option<f64>) -> String {
    // ecart avec la photo de la veille : « = » si egal, rien sans photo precedente
    match delta {
        Some(d) if d.abs() < 0.05 => format!("<span class=\"a-delta eq\" aria-label=\"{}\">=</span>", t("inchangé depuis la veille", "unchanged since yesterday")),
        Some(d) => format!(
            "<span class=\"a-delta{}\" aria-label=\"{}{} {}\">{}{}{}%</span>",
            if d < 0.0 { " down" } else { " up" },
            if d < 0.0 { "-" } else { "+" },
            nf1(d.abs()),
            t("point depuis la veille", "points since yesterday"),
            if d < 0.0 { "−" } else { "+" },
            nf1(d.abs()),
            t("\u{a0}", "")
        ),
        None => String::new(),
    }
}
pub(crate) fn wr_td(wr: f64, games: f64, delta: Option<f64>) -> String {
    let chip = delta_chip(delta);
    format!(
        "<td class=\"n a-wr {}\" data-v=\"{wr:.2}\"><span class=\"a-cell\"><span>{}</span>{chip}<i class=\"a-bar a-div\" style=\"--d:{:.2}\" aria-hidden=\"true\"></i></span></td>",
        wr_class(wr, games),
        pct(wr),
        wr - 50.0
    )
}
/// cellule de taux (pickrate, bans) : barre depuis 0, pleine pour `max` (le plus haut de la colonne)
/// niveau 0 a 4 d'un taux de choix : plus il est haut, plus le champion est joue (couleur plus vive)
pub(crate) fn lv_pick(v: f64) -> u8 {
    [1.5, 3.0, 5.0, 8.0].iter().filter(|t| v >= **t).count() as u8
}
/// niveau 0 a 4 d'un taux de ban : plus il est haut, plus le champion est juge trop fort (rouge plus intense)
pub(crate) fn lv_ban(v: f64) -> u8 {
    [2.0, 5.0, 10.0, 20.0].iter().filter(|t| v >= **t).count() as u8
}
pub(crate) fn rate_td(v: Option<f64>, max: f64, attrs: &str) -> String {
    // taux de choix ou de presence par defaut (ambre) ; un taux de ban passe data-m="ban" dans `attrs` (corail)
    match v {
        Some(v) => format!(
            "<td class=\"n a-m-pick\" data-v=\"{v:.2}\" data-lv=\"{}\"{attrs}><span class=\"a-cell\"><span>{}</span><i class=\"a-bar\" style=\"--v:{:.1}\" aria-hidden=\"true\"></i></span></td>",
            if attrs.contains("data-m=\"ban\"") { lv_ban(v) } else { lv_pick(v) },
            pct(v),
            (v / max.max(0.01) * 100.0).min(100.0)
        ),
        None => format!("<td class=\"n\" data-v=\"0\"{attrs}></td>"),
    }
}
/// badge de tier : ecusson du design d'origine, une teinte par palier (S+ en aplat d'or)
pub(crate) fn tier_badge(t: &str) -> String {
    tier_shield(t, false)
}
/// ecusson de tier, le meme partout (tier lists, accueil, fiche, matchups) : bouclier a encoche, filet interieur,
/// lettre et « + » en exposant ; couleurs dans tokens.css (--tier-*). `big` : 40 x 44 (bande des chiffres cles),
/// sinon 24 x 26 (tableaux). Jumeau JS : tierBadgeA (app.js).
pub(crate) fn tier_shield(t: &str, big: bool) -> String {
    let c = match t {
        "S+" => " a-tier-sp",
        "S" => " a-tier-s",
        "A" => " a-tier-a",
        "B" => " a-tier-b",
        "C" => " a-tier-c",
        "D" => " a-tier-d",
        _ => "",
    };
    // maquette du 2026-12-13 : carre arrondi a contour (S+ avec lueur), la lettre en texte
    format!("<span class=\"a-tier{c}{}\" aria-label=\"Tier {}\">{}</span>", if big { " a-tier-l" } else { "" }, esc(t), esc(t))
}
/// premiere cellule d'une ligne de champion : portrait (Data Dragon, via /api/img) + nom, lien vers sa page
pub(crate) fn champ_th(img_id: &str, key: &str, name: &str) -> String {
    format!(
        "<th scope=\"row\"><a class=\"a-champ\" href=\"/champion/{}\"><img src=\"/api/img/champion/{}.png\" width=\"28\" height=\"28\" alt=\"\" loading=\"lazy\">{}</a></th>",
        esc(key),
        esc(img_id),
        esc(name)
    )
}
/// deux portraits accoles d'un duel (alt vide : les noms sont ecrits a cote)
pub(crate) fn pair_pics(ia: &str, ib: &str, px: u32) -> String {
    format!("<span class=\"a-pair\">{}{}</span>", icon("champion", ia, px, ""), icon("champion", ib, px, ""))
}
/// version Data Dragon des adresses de splash : remplacee par render() (image immuable par champion et version)
pub(crate) const DDV: &str = "@ddv@";
/// image d'une carte (accueil) : vignette 380 x 380 du skin de base, 40 Ko au lieu des 115 a 220 Ko du splash entier
pub(crate) fn tile_img(key: i64) -> String {
    format!("<img src=\"/api/skin/tile/{key}/{key}000\" width=\"380\" height=\"380\" alt=\"\" loading=\"lazy\" decoding=\"async\">")
}
/// identifiant d'icone d'une donnee (nombre ou texte), vide s'il manque
pub(crate) fn vid(v: &Value) -> String {
    v.as_i64().map(|x| x.to_string()).or_else(|| v.as_str().map(String::from)).unwrap_or_default()
}
/// icone Data Dragon servie par /api/img (champion, item, rune, spell, aug) ; alt vide quand le nom est ecrit a cote
pub(crate) fn icon(kind: &str, id: &str, px: u32, alt: &str) -> String {
    if id.is_empty() {
        return String::new();
    }
    format!("<img class=\"a-ic\" src=\"/api/img/{kind}/{}.png\" width=\"{px}\" height=\"{px}\" alt=\"{}\" loading=\"lazy\">", esc(id), esc(alt))
}
/// panneau : titre (h2 ou h3, le texte de la section), sous-titre facultatif (une phrase sur la source des
/// chiffres), contenu, pied facultatif. `id` sert d'ancre (#runes, #objets...).
pub(crate) fn panel(tag: &str, id: &str, title: &str, sub: &str, body: &str, foot: &str) -> String {
    let sub = if sub.is_empty() { String::new() } else { format!("<div class=\"a-panel-s\">{sub}</div>") };
    let foot = if foot.is_empty() { String::new() } else { format!("<footer class=\"a-panel-f\">{foot}</footer>") };
    format!("<section class=\"a-panel\" id=\"{id}\" aria-labelledby=\"{id}-t\"><header class=\"a-panel-h\"><div><{tag} class=\"a-panel-t\" id=\"{id}-t\">{title}</{tag}>{sub}</div></header><div class=\"a-panel-b\">{body}</div>{foot}</section>")
}
/// tuiles de chiffres de l'en-tete : (libelle, valeur deja formatee, classe de la valeur)
pub(crate) fn tiles(t: &[(&str, String, &str)]) -> String {
    let li: String = t.iter().map(|(l, v, c)| format!("<li class=\"a-tile\"><small>{l}</small><b class=\"{}\">{v}</b></li>", if c.is_empty() { meaning(l, v) } else { c })).collect();
    format!("<ul class=\"a-tiles\">{li}</ul>")
}
/// couleur d'une valeur selon ce qu'elle mesure (une couleur par sens, ui.css « accents ») : choix et presence en
/// ambre, bans en corail, parties en blanc attenue, or et niveaux colores par le signe (+ bleu, - rouge)
pub(crate) fn meaning(label: &str, v: &str) -> &'static str {
    let l = label.to_lowercase();
    let sign = |up: &'static str, down: &'static str, flat: &'static str| if v.starts_with('-') || v.starts_with('−') { down } else if v.starts_with('+') { up } else { flat };
    if l.contains("pick") || l.contains("présence") || l.contains("choisi") || l.contains("presence") {
        "a-m-pick"
    } else if l.contains("ban") {
        "a-m-ban"
    } else if l.starts_with("parties") || l.starts_with("games") {
        "a-m-n"
    } else if l.contains("or ") || l.starts_with("or") || l.contains("d'or") || l.contains("gold") {
        sign("a-m-gold up", "a-m-gold down", "a-m-gold")
    } else if l.contains("niveau") || l.contains("xp") || l.contains("level") {
        sign("a-m-xp up", "a-m-xp down", "a-m-xp")
    } else {
        ""
    }
}
/// tableau a-tbl : en-tetes (texte, attributs du <th>), lignes <tr> deja formees ; rien si aucune ligne
pub(crate) fn tbl_rows(caption: &str, head: &[(&str, &str)], rows: &[String], cls: &str) -> String {
    if rows.is_empty() {
        return String::new();
    }
    let th: String = head.iter().map(|(t, a)| format!("<th scope=\"col\"{a}>{t}</th>")).collect();
    format!("<table class=\"a-tbl{cls}\"><caption>{caption}</caption><thead><tr>{th}</tr></thead><tbody>{}</tbody></table>", rows.concat())
}
/// cellule du nombre de parties (gris, sans barre)
pub(crate) fn games_td(g: f64, attrs: &str) -> String {
    format!("<td class=\"n a-g\" data-v=\"{g}\"{attrs}>{}</td>", int(g))
}
pub(crate) fn champ_a(key: &str, name: &str) -> String {
    format!("<a href=\"/champion/{}\">{}</a>", esc(key), esc(name))
}
/// dateModified / lastmod : date du dernier changement de vue par defaut (nouveau patch par defaut),
/// pas de chaque sauvegarde de la collecte
pub(crate) fn stamp(app: &App) -> Option<i64> {
    app.tier.stamp()
}

// ---------------------------------------------------------------- page

pub(crate) struct Meta {
    pub title: String,
    pub desc: String,
    pub path: String,
    /// H1 (un seul par page)
    pub h1: String,
    /// reponse courte sous le H1 : 2 a 4 phrases qui repondent seules a la requete
    pub answer: String,
    /// ligne de fraicheur (« Données du patch X, N parties, mise à jour le ... »)
    pub fresh: String,
    /// sections H2 et le reste
    pub body: String,
    /// fil d'Ariane (sans l'accueil), aussi en JSON-LD BreadcrumbList
    pub crumbs: Vec<(String, String)>,
    pub updated: Option<i64>,
    pub index: bool,
    /// type schema.org de la page : WebPage, AboutPage (/a-propos), ContactPage (/contact)
    pub page_type: &'static str,
    /// en-tete des pages de champion (vide ailleurs) : portrait a gauche du H1, badge apres le H1,
    /// tuiles de chiffres sous la ligne de fraicheur, image a droite de l'en-tete sur grand ecran
    pub pic: String,
    pub badge: String,
    pub tiles: String,
    pub aside: String,
    /// banniere du design d'origine (pages de champion) : nom, sous-titre, pastilles de poste ; si `bn_name` est
    /// rempli, le portrait, le badge et les tuiles vont dans la banniere et le H1, la reponse et la fraicheur dessous
    pub bn_name: String,
    pub bn_sub: String,
    pub bn_pills: String,
    /// contenu place avant le H1 (accueil : logo, recherche et panneaux en tete ; le H1 et la reponse suivent)
    pub top: String,
    /// image de partage et de Discover (og:image) : splash du champion (1215 x 717) ; vide = logo du site
    pub image: String,
    /// refonte des hubs (refonte-pages.css) : splash flou en fond de page (`/api/splash/X`), et si `hero`, H1 et
    /// reponse courte dans un bandeau a l'image de ce splash (m.aside a droite), tuiles dessous
    pub amb: String,
    pub hero: bool,
}
impl Meta {
    pub fn new(path: impl Into<String>, title: impl Into<String>, desc: impl Into<String>) -> Self {
        Meta {
            title: title.into(),
            desc: desc.into(),
            path: path.into(),
            h1: String::new(),
            answer: String::new(),
            fresh: String::new(),
            body: String::new(),
            crumbs: vec![],
            updated: None,
            index: true,
            page_type: "WebPage",
            pic: String::new(),
            badge: String::new(),
            tiles: String::new(),
            aside: String::new(),
            bn_name: String::new(),
            bn_sub: String::new(),
            bn_pills: String::new(),
            top: String::new(),
            image: String::new(),
            amb: String::new(),
            hero: false,
        }
    }
}

/// adresse publique du site (canonical, og, JSON-LD, sitemap, robots) : fixe, jamais tiree du header Host
/// (un autre domaine pointe sur le serveur ne doit pas devenir canonique). ATM_PUBLIC_ORIGIN la remplace.
const PUBLIC_ORIGIN: &str = "https://atmapp.lol";
pub(crate) fn origin(h: &HeaderMap) -> String {
    if let Ok(o) = std::env::var("ATM_PUBLIC_ORIGIN") {
        return o.trim_end_matches('/').to_string();
    }
    // visite locale (appli, developpement) : http://localhost:PORT, pour que les liens restent sur ce PC
    if !crate::is_public(h) {
        let host = h.get(header::HOST).and_then(|v| v.to_str().ok()).filter(|v| !v.is_empty()).unwrap_or("localhost");
        return format!("http://{host}");
    }
    PUBLIC_ORIGIN.into()
}

/// image de la page pour le partage et les resultats (og:image, primaryImageOfPage) : la sienne, sinon le splash de
/// son bandeau ; None : le logo (pages sans image)
fn share_image(m: &Meta) -> Option<&str> {
    [m.image.as_str(), m.amb.split('?').next().unwrap_or("")].into_iter().find(|x| !x.is_empty())
}

fn json_ld(o: &str, m: &Meta) -> String {
    let url = format!("{o}{}", href(&m.path));
    let home = format!("{o}{}", href("/"));
    let lang = t("fr", "en");
    let org = json!({ "@type": "Organization", "@id": format!("{o}/#org"), "name": BRAND, "url": format!("{o}/"), "logo": format!("{o}/logo.png"),
        "description": org_desc(),
        "contactPoint": { "@type": "ContactPoint", "contactType": "customer support", "email": CONTACT_MAIL, "availableLanguage": ["fr", "en"] } });
    let site = json!({ "@type": "WebSite", "@id": format!("{o}/#site"), "name": BRAND, "url": home, "inLanguage": lang, "description": site_desc(), "publisher": { "@id": format!("{o}/#org") } });
    let mut page = json!({
        "@type": m.page_type, "@id": format!("{url}#page"), "url": url, "name": m.title, "description": m.desc, "inLanguage": lang,
        "isPartOf": { "@id": format!("{o}/#site") },
        "publisher": { "@id": format!("{o}/#org") }
    });
    if m.page_type == "AboutPage" {
        page["mainEntity"] = json!({ "@id": format!("{o}/#org") });
    }
    if let Some(t) = m.updated {
        page["dateModified"] = json!(date_iso(t));
    }
    if let Some(i) = share_image(m) {
        page["primaryImageOfPage"] = json!({ "@type": "ImageObject", "url": format!("{o}{i}") });
    }
    let mut graph = vec![org, site];
    // l'accueil n'a pas de fil d'Ariane (une liste d'un seul element n'apporte rien)
    if !m.crumbs.is_empty() {
        let mut crumbs = vec![json!({ "@type": "ListItem", "position": 1, "name": crumb_home(), "item": home })];
        for (i, (n, p)) in m.crumbs.iter().enumerate() {
            crumbs.push(json!({ "@type": "ListItem", "position": i + 2, "name": n, "item": format!("{o}{}", href(p)) }));
        }
        page["breadcrumb"] = json!({ "@id": format!("{url}#crumbs") });
        graph.push(json!({ "@type": "BreadcrumbList", "@id": format!("{url}#crumbs"), "itemListElement": crumbs }));
    }
    graph.insert(2, page);
    // </ dans une chaine JSON fermerait la balise script
    format!("<script type=\"application/ld+json\">{}</script>", json!({ "@context": "https://schema.org", "@graph": graph }).to_string().replace("</", "<\\/"))
}

/// Contenu de <main> : H1, reponse courte, fraicheur, fil d'Ariane, sections
fn main_html(m: &Meta) -> String {
    if m.h1.is_empty() {
        return String::new();
    }
    let mut c = format!("<nav class=\"crumbs\" aria-label=\"{}\"><a href=\"/\">{}</a>", t("Fil d'Ariane", "Breadcrumb"), crumb_home());
    for (n, p) in &m.crumbs {
        c.push_str(&format!(" › <a href=\"{}\">{}</a>", esc(p), esc(n)));
    }
    c.push_str("</nav>");
    // accueil : pas de fil d'Ariane visible (une seule etape) ; le JSON-LD reste
    if m.path == "/" {
        c.clear();
    }
    let answer = if m.answer.is_empty() { String::new() } else { format!("<div class=\"answer\"><p>{}</p></div>", m.answer) };
    // date visible = dateModified du JSON-LD = lastmod du sitemap (une seule source : Meta::updated)
    let date = m.updated.map(|ts| l!(" Dernière mise à jour le {}.", " Last updated {}.", date_fr(ts))).unwrap_or_default();
    let fresh = if m.fresh.is_empty() { String::new() } else { format!("<p class=\"fresh\">{}{date}</p>", m.fresh) };
    // pages fixes : meme classe que celle que leur donne le script (sinon la page bougerait au chargement)
    let cls = if ["/a-propos", "/contact", "/conditions", "/confidentialite", "/mentions-legales"].contains(&m.path.as_str()) { "seo legal" } else { "seo" };
    if !m.bn_name.is_empty() {
        // carte d'en-tete (reference) : portrait, H1 (nom en grand, suite plus legere), competences et reponse
        // courte, onglets en bas ; pas de fil d'Ariane visible (JSON-LD seulement) ; la ligne de fraicheur va sous
        // la colonne de droite de la carte, sous la reponse courte
        let _ = &m.bn_name;
        let bn = format!(
            "<div class=\"a-hero a-bn\">{}<div class=\"a-bn-id\"><h1 class=\"a-bn-n\">{}</h1><div class=\"a-bn-row\">{}<div class=\"a-bn-t\">{answer}{fresh}</div></div></div>{}{}</div>{}",
            m.pic, m.h1, m.bn_sub, m.tiles, m.aside, m.bn_pills
        );
        // onglets hors de la carte : ils restent colles sous l'en-tete avec la barre de filtres au defilement
        return format!("<article class=\"{cls}\">{bn}{}{}</article>", live_button(&m.path), m.body);
    }
    let h1 = if m.pic.is_empty() && m.badge.is_empty() { format!("<h1>{}</h1>", m.h1) } else { format!("<div class=\"a-head\">{}<h1>{}</h1>{}</div>", m.pic, m.h1, m.badge) };
    let amb = if m.amb.is_empty() { String::new() } else { format!("<div class=\"rf-amb\" style=\"--rf-img:url({})\" aria-hidden=\"true\"></div>", esc(&m.amb)) };
    let head = if m.hero {
        format!("<header class=\"rf-hero\" style=\"--rf-img:url({})\"><div class=\"rf-hero-t\">{h1}{answer}</div>{}</header>{}{fresh}", esc(&m.amb), m.aside, m.tiles)
    } else {
        let head = format!("{h1}{answer}{fresh}{}", m.tiles);
        if m.aside.is_empty() { head } else { format!("<div class=\"a-hero\"><div class=\"a-hero-t\">{head}</div>{}</div>", m.aside) }
    };
    let live = if m.hero { String::new() } else { live_button(&m.path) };
    format!("<article class=\"{cls}\">{amb}{c}{}{head}{live}{}</article>", m.top, m.body)
}
/// Bouton vers la vue interactive (selecteurs de patch, de rang, tri) : rendu par le serveur pour que la page
/// ne bouge pas au chargement ; le script n'affiche cette vue qu'au clic, jamais a la place du contenu.
fn live_button(path: &str) -> String {
    let first = path.trim_start_matches('/').split('/').next().unwrap_or("");
    let label = match first {
        // pages de champion : le bouton est dans leur barre de controles (champion.rs)
        "champion" => return String::new(),
        // la tier list a sa barre de controles (onglets, postes, rang, patch, filtre) : pas de bouton
        "tierlist" => return String::new(),
        // matchups : le selecteur de champions (hub) et le lien de l'en-tete du duel remplacent ce bouton
        "matchup" | "matchups" => return String::new(),
        "ladder" => t("Changer de serveur ou de file", "Change server or queue"),
        "pros" => t("Voir toutes les ligues", "See all leagues"),
        // stats du patch : la page du serveur est la seule vue (aussi dans l'appli)
        "studio" => return String::new(),
        _ => return String::new(),
    };
    format!("<p class=\"ssr-live\"><button type=\"button\" class=\"btn ghost\" data-live>{label}</button></p>")
}

/// rangee de tuiles chiffres des hubs refaits (refonte-pages.css) : (icone ou vide, libelle, valeur en HTML)
pub(crate) fn rf_kpi(t: &[(String, String, String)]) -> String {
    let li: String = t.iter().map(|(ic, l, v)| format!("<li>{ic}<span>{l}</span><b class=\"num\">{v}</b></li>")).collect();
    format!("<ul class=\"rf-kpi\">{li}</ul>")
}
/// icone de champion (identifiant Data Dragon) des hubs refaits
pub(crate) fn rf_ci(id: &str, px: u32) -> String {
    format!("<img class=\"rf-ci\" src=\"/api/img/champion/{}.png\" width=\"{px}\" height=\"{px}\" alt=\"\" loading=\"lazy\">", esc(id))
}
/// adresse du splash d'un champion, pour le fond et le bandeau des hubs refaits
pub(crate) fn rf_splash(id: &str) -> String {
    format!("/api/splash/{}?v={DDV}", esc(id))
}

/// feuilles servies ensemble sous /site.css, dans cet ordre (lib.rs site_css)
pub(crate) const CSS_FILES: [&str; 4] = ["tokens.css", "ui.css", "patch.css", "refonte-pages.css"];

/// version des fichiers statiques (date de modification la plus recente) : ajoutee a leurs adresses (?v=),
/// pour qu'ils soient gardes en cache un an et recharges des qu'ils changent
pub(crate) fn asset_ver(web: &std::path::Path) -> String {
    let t = ["app.js", "client.js", "patch-alert.js"]
        .iter()
        .chain(CSS_FILES.iter())
        .filter_map(|f| std::fs::metadata(web.join(f)).and_then(|m| m.modified()).ok())
        .filter_map(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
        .map(|d| d.as_secs())
        .max()
        .unwrap_or(0);
    format!("{t:x}")
}

/// chemins indexables (ceux du sitemap), recalcules toutes les 10 min au plus
fn indexed_paths(app: &App) -> Arc<HashSet<String>> {
    static C: std::sync::Mutex<Option<(std::time::Instant, Arc<HashSet<String>>)>> = std::sync::Mutex::new(None);
    if let Some((t, v)) = C.lock().unwrap_or_else(|e| e.into_inner()).as_ref() {
        if t.elapsed().as_secs() < 600 {
            return v.clone();
        }
    }
    let v: Arc<HashSet<String>> = Arc::new(sitemap_urls(app).into_iter().map(|x| x.0).collect());
    *C.lock().unwrap_or_else(|e| e.into_inner()) = Some((std::time::Instant::now(), v.clone()));
    v
}
/// rel="nofollow" sur les liens internes vers une page non indexee (profils, duels sous le seuil, postes secondaires,
/// Arena, filtres ?rank=). Le 23/12/2026, 6 556 des 7 838 adresses liees par les pages du sitemap etaient dans ce cas :
/// Google en avait explore des le 14/12, alors que la tier list et des counters lui etaient encore inconnus.
fn nofollow(html: &str, indexed: &HashSet<String>) -> String {
    let mut out = String::with_capacity(html.len() + 4096);
    let mut rest = html;
    while let Some(i) = rest.find("<a ") {
        let end = rest[i..].find('>').map_or(rest.len(), |j| i + j);
        let tag = &rest[i..end];
        out.push_str(&rest[..i]);
        out.push_str(tag);
        let href = tag.split_once("href=\"/").and_then(|(_, r)| r.split_once('"')).map(|(h, _)| format!("/{h}"));
        if let Some(h) = href.filter(|h| !h.starts_with("//") && !tag.contains(" rel=")) {
            if !indexed.contains(h.split('#').next().unwrap_or("")) {
                out.push_str(" rel=\"nofollow\"");
            }
        }
        rest = &rest[end..];
    }
    out.push_str(rest);
    out
}

/// index.html avec le titre, la description, l'adresse canonique, le JSON-LD et le contenu de la page
pub(crate) fn render(app: &App, h: &HeaderMap, m: Meta) -> Response {
    render_status(app, h, m, StatusCode::OK)
}
fn render_status(app: &App, h: &HeaderMap, m: Meta, code: StatusCode) -> Response {
    let mut html = std::fs::read_to_string(app.web.join("index.html")).unwrap_or_default();
    let en = crate::i18n::en();
    if en {
        for (fr, e) in crate::i18n::TPL_EN {
            html = html.replace(fr, e);
        }
    }
    let o = origin(h);
    let url = format!("{o}{}", href(&m.path));
    // meme page dans l'autre langue : /x (anglais, x-default) et /fr/x
    let (fr_u, en_u) = (format!("{o}{}", crate::i18n::fr_path(&m.path)), format!("{o}{}", crate::i18n::en_path(&m.path)));
    let alt = format!(
        "<link rel=\"alternate\" hreflang=\"fr\" href=\"{}\">\n<link rel=\"alternate\" hreflang=\"en\" href=\"{}\">\n<link rel=\"alternate\" hreflang=\"x-default\" href=\"{}\">\n<meta property=\"og:locale\" content=\"{}\">\n<meta property=\"og:locale:alternate\" content=\"{}\">\n",
        esc(&fr_u),
        esc(&en_u),
        esc(&en_u),
        t("fr_FR", "en_US"),
        t("en_US", "fr_FR")
    );
    let robots = if m.index { "<meta name=\"robots\" content=\"max-image-preview:large\">\n" } else { "<meta name=\"robots\" content=\"noindex, follow\">\n" };
    let (img, card) = match share_image(&m) {
        Some(i) => (format!("{o}{i}"), "summary_large_image"),
        None => (format!("{o}/logo-full.png"), "summary"),
    };
    let ld = if m.index && code == StatusCode::OK { json_ld(&o, &m) } else { String::new() };
    let head = format!(
        "<title>{t}</title>\n<meta name=\"description\" content=\"{d}\">\n{robots}<link rel=\"canonical\" href=\"{u}\">\n\
         <meta property=\"og:type\" content=\"website\">\n<meta property=\"og:site_name\" content=\"{BRAND}\">\n\
         <meta property=\"og:title\" content=\"{t}\">\n<meta property=\"og:description\" content=\"{d}\">\n<meta property=\"og:url\" content=\"{u}\">\n\
         <meta property=\"og:image\" content=\"{img}\">\n<meta name=\"twitter:card\" content=\"{card}\">\n{alt}{ld}",
        t = esc(&m.title),
        d = esc(&m.desc),
        u = esc(&url),
    );
    let v = asset_ver(&app.web);
    let mut out = html;
    for f in ["/site.css", "/app.js", "/client.js", "/patch-alert.js"] {
        out = out.replacen(&format!("\"{f}\""), &format!("\"{f}?v={v}\""), 1);
    }
    if let (Some(a), Some(b)) = (out.find("<title>"), out.find("</title>")) {
        out.replace_range(a..b + 8, "");
    }
    if let Some(a) = out.find("<meta name=\"description\"") {
        if let Some(b) = out[a..].find('>') {
            out.replace_range(a..a + b + 1, "");
        }
    }
    // l'ancien JSON-LD statique d'index.html est remplace par celui de la page
    if let Some(a) = out.find("<script type=\"application/ld+json\">") {
        if let Some(b) = out[a..].find("</script>") {
            out.replace_range(a..a + b + 9, "");
        }
    }
    // seuils de l'echelle de winrate pour le script (une seule source : WR_SCALE)
    let scale: Vec<String> = WR_SCALE.iter().map(|x| x.to_string()).collect();
    let sc: Vec<String> = SCORE_SCALE.iter().map(|x| x.to_string()).collect();
    let lang = t("fr", "en");
    out = out.replacen(&format!("<html lang=\"{lang}\">"), &format!("<html lang=\"{lang}\" data-wr=\"{}\" data-wr-min=\"{WR_MIN_GAMES}\" data-sc=\"{}\">", scale.join(" "), sc.join(" ")), 1);
    // contenu de la page dans <main> : lu par les moteurs, remplace par l'interface des que le script tourne
    out = out.replacen("<main id=\"view\" class=\"pg-in\" tabindex=\"-1\"></main>", &format!("<main id=\"view\" class=\"pg-in\" tabindex=\"-1\">{}</main>", main_html(&m)), 1);
    out = nofollow(&out, &indexed_paths(app));
    // page francaise : tous les liens internes passent sous /fr (avant d'ajouter le selecteur de langue)
    out = if en { crate::i18n::en_links(&out) } else { crate::i18n::fr_links(&out) };
    // selecteur de langue dans l'en-tete : la meme page dans l'autre langue (app.js le tient a jour en navigation)
    let sw = format!(
        "<nav class=\"a-lang\" aria-label=\"{}\"><a href=\"{}\" hreflang=\"fr\" lang=\"fr\"{}>FR</a><a href=\"{}\" hreflang=\"en\" lang=\"en\"{}>EN</a></nav>",
        t("Langue", "Language"),
        esc(&fr_u[o.len()..]),
        if en { "" } else { " aria-current=\"true\"" },
        esc(&en_u[o.len()..]),
        if en { " aria-current=\"true\"" } else { "" }
    );
    out = out.replacen("<div id=\"acct\" class=\"a-acct\"></div>", &format!("{sw}<div id=\"acct\" class=\"a-acct\"></div>"), 1);
    out = out.replacen("<meta charset=\"utf-8\">", &format!("<meta charset=\"utf-8\">\n{head}"), 1);
    out = out.replace(DDV, &urlencoding::encode(&app.dd.version.read().unwrap()));
    // Cloudflare (« Email Address Obfuscation ») remplace les adresses par un lien /cdn-cgi/l/email-protection
    // que seul son script remet en clair ; le script du site remplace <main> et l'adresse restait masquee
    out = out.replacen("<body>", "<body>\n<!--email_off-->", 1).replacen("</body>", "<!--/email_off-->\n</body>", 1);
    let mut r = (code, [(header::CONTENT_TYPE, "text/html; charset=utf-8"), (header::CACHE_CONTROL, "no-cache")], out).into_response();
    if !m.index {
        r.headers_mut().insert("x-robots-tag", axum::http::HeaderValue::from_static("noindex, follow"));
    }
    r
}

/// /matchup/{a}-vs-{b}/{role} : la page du matchup (elle-meme renvoie en 301 vers son adresse canonique)
pub async fn matchup_page(st: St, h: HeaderMap, p: axum::extract::Path<(String, String)>) -> Response {
    matchup::page(st, h, p).await
}
/// Anciennes adresses /matchups/A/B et /matchup/A-vs-B : 301 vers /matchup/a-vs-b/{poste ou la paire se joue le plus}
pub async fn matchup_old(st: St, h: HeaderMap, axum::extract::Path((a, b)): axum::extract::Path<(String, String)>) -> Response {
    matchup::page(st, h, axum::extract::Path((format!("{a}-vs-{b}"), "-".into()))).await
}
pub async fn matchup_norole(st: St, h: HeaderMap, axum::extract::Path(pair): axum::extract::Path<String>) -> Response {
    matchup::page(st, h, axum::extract::Path((pair, "-".into()))).await
}

/// Page introuvable (HTTP 404, non indexee) : meme gabarit que « Chercher un joueur » (refonte-pages.css .rf-hero),
/// grande barre de recherche (branchee par app.js), n°1 de chaque poste et pages du site
pub(crate) fn not_found(app: &App, h: &HeaderMap) -> Response {
    // adresse demandee, posee par le middleware de langue (lib.rs lang) avant la reecriture de /fr
    let path = h.get("x-atm-path").and_then(|v| v.to_str().ok()).map(|p| urlencoding::decode(p).map(|x| x.into_owned()).unwrap_or_else(|_| p.to_string())).unwrap_or_else(|| "/".into());
    let (title, p) = not_found_text(&path);
    let mut m = Meta::new("/", format!("{title} | {BRAND}"), title);
    m.h1 = title.into();
    m.answer = p;
    m.index = false;
    m.hero = true;
    m.amb = rf_splash("Bard");
    let ph = t("Joueur#TAG, champion, équipe pro", "Player#TAG, champion, pro team");
    m.aside = format!(
        "<form class=\"rf-big\" data-nf role=\"search\" autocomplete=\"off\"><input class=\"a-input\" name=\"id\" data-global=\"1\" placeholder=\"{ph}\" aria-label=\"{ph}\"><select class=\"a-select\" name=\"region\" aria-label=\"{}\"><option value=\"euw1\">EUW</option></select><button class=\"a-btn primary\" type=\"submit\">{}</button></form>",
        t("Serveur", "Server"),
        t("Rechercher", "Search")
    );
    let tl = app.tier.tierlist("ranked", None, &app.dd);
    let champs = arr(&tl["champs"]);
    let tops: String = ROLES
        .iter()
        .filter_map(|(r, rn)| champs.iter().find(|c| s(&c["role"]) == *r && tierlist::headline(c)).map(|c| (rn, c)))
        .map(|(rn, c)| {
            format!(
                "<li><a href=\"/champion/{}\">{}<span>{}<small>{} · {}</small></span></a></li>",
                esc(s(&c["key"])),
                rf_ci(s(&c["champ"]), 32),
                esc(s(&c["name"])),
                l!("n°1 {rn}", "#1 {rn}"),
                pct(f(&c["wr"]))
            )
        })
        .collect();
    let mut b = String::new();
    if !tops.is_empty() {
        b.push_str(&format!(
            "<section class=\"rf-sec\"><h2>{}</h2><p>{}</p><ul class=\"rf-links\">{tops}</ul></section>",
            t("Les n°1 de chaque poste", "The #1 in each role"),
            l!("Tier list classée : {}.", "Ranked tier list: {}.", scope_title(&tl["scope"]))
        ));
    }
    let pages = [
        ("/tierlist", t("Tier list", "Tier list"), t("les champions de chaque poste", "the champions of each role")),
        ("/matchups", "Matchups", t("deux champions face à face", "two champions head to head")),
        ("/ladder", t("Classement", "Ladder"), t("Challenger et Grand Maître", "Challenger and Grandmaster")),
        ("/patch", t("Patchs", "Patches"), t("buffs, nerfs et changements", "buffs, nerfs and changes")),
        ("/watch", t("Regarder", "Watch"), t("parties en cours du top", "live games from the top of the ladder")),
        ("/duel", "Duel", t("deux joueurs stat par stat", "two players stat by stat")),
    ];
    let li: String = pages.iter().map(|(u, n, d)| format!("<li><a href=\"{u}\"><span>{n}<small>{d}</small></span></a></li>")).collect();
    b.push_str(&format!("<section class=\"rf-sec\"><h2>{}</h2><ul class=\"rf-links\">{li}</ul></section>", t("Pages du site", "Site pages")));
    m.body = b;
    render_status(app, h, m, StatusCode::NOT_FOUND)
}

/// Pages de l'interface sans contenu propre (profil, recherche, fonctions du PC, sous-pages) : servies,
/// non indexees. Toute autre adresse : 404.
pub async fn spa(State(app): St, h: HeaderMap, uri: axum::http::Uri) -> Response {
    let first = uri.path().trim_start_matches('/').split('/').next().unwrap_or("");
    if !SPA.contains(&first) {
        return not_found(&app, &h);
    }
    // titre et description propres aux pages d'outil qu'on partage (toujours non indexees)
    let (title, desc) = match first {
        "watch" => (
            t("Parties en cours du top LoL, par serveur | ATMapp", "Live LoL games from the top of each server | ATMapp"),
            t("Les parties en cours des 20 meilleurs joueurs d'un serveur League of Legends : les 10 champions de chaque partie, équipe par équipe.", "Live games from the 20 best players on a League of Legends server: the 10 champions of each game, team by team."),
        ),
        "multi" => (
            t("Recherche multiple LoL : analyse ton salon | ATMapp", "LoL multi-search: scout your lobby | ATMapp"),
            t("Collez les messages du salon ou des Riot ID, jusqu'à 10 joueurs : rang Solo/Duo, saison, dernières parties et poste de chacun.", "Paste the lobby chat or Riot IDs, up to 10 players: Solo/Duo rank, season, recent games and role for each one."),
        ),
        "duel" => (
            t("Duel LoL : deux joueurs comparés stat par stat | ATMapp", "LoL duel: two players compared stat by stat | ATMapp"),
            t("Deux joueurs League of Legends côte à côte : victoires, KDA, or à 15 min, farm, vision et morts en début de partie, sur leurs parties classées.", "Two League of Legends players side by side: win rate, KDA, gold at 15 min, farm, vision and early deaths over their ranked games."),
        ),
        _ => (
            t("ATMapp : stats, builds et tier list League of Legends", "ATMapp: League of Legends stats, builds and tier list"),
            t("Profils de joueurs, tierlist, builds et matchups pour League of Legends. Appli Windows bientôt disponible.", "Player profiles, tier list, builds and matchups for League of Legends. Windows app coming soon."),
        ),
    };
    let mut m = Meta::new(uri.path().to_string(), title, desc);
    m.index = false;
    render(&app, &h, m)
}

pub async fn robots(h: HeaderMap) -> Response {
    // /api/ ouvert en lecture (le script des pages en a besoin) ; fermes : fonctions privees du PC et
    // recherches de joueurs qui consomment la cle Riot (profils non indexes)
    let body = format!(
        "User-agent: *\nAllow: /\nDisallow: /rec/\nDisallow: /api/recordings\nDisallow: /api/rec-analyse\nDisallow: /api/videos/refresh\nDisallow: /api/prefetch\nDisallow: /api/prefs\n\
         Disallow: /api/profile\nDisallow: /api/live\nDisallow: /api/search\nDisallow: /api/history\nDisallow: /api/match/\nDisallow: /api/pcard\nDisallow: /api/watch\n\nSitemap: {0}/sitemap.xml\nSitemap: {0}/sitemap-images.xml\n",
        origin(&h)
    );
    ([(header::CONTENT_TYPE, "text/plain; charset=utf-8")], body).into_response()
}

/// Plan du site : seulement les pages indexables (memes regles que le meta robots de chaque page),
/// avec <lastmod> = date des donnees de la page (pas la date du jour).
pub async fn sitemap(State(app): St, h: HeaderMap) -> Response {
    let o = origin(&h);
    let mut x = String::from("<?xml version=\"1.0\" encoding=\"UTF-8\"?>
<urlset xmlns=\"http://www.sitemaps.org/schemas/sitemap/0.9\" xmlns:xhtml=\"http://www.w3.org/1999/xhtml\">
");
    // chaque page en anglais (/x) et en francais (/fr/x), chacune avec ses deux versions en alternate
    for (u, ts) in sitemap_urls(&app) {
        let lm = ts.map(|ts| format!("<lastmod>{}</lastmod>", date_iso(ts))).unwrap_or_default();
        let (fr, en) = (esc(&format!("{o}{}", crate::i18n::fr_path(&u))), esc(&format!("{o}{}", crate::i18n::en_path(&u))));
        let alts = format!("<xhtml:link rel=\"alternate\" hreflang=\"en\" href=\"{en}\"/><xhtml:link rel=\"alternate\" hreflang=\"fr\" href=\"{fr}\"/><xhtml:link rel=\"alternate\" hreflang=\"x-default\" href=\"{en}\"/>");
        for loc in [&en, &fr] {
            x.push_str(&format!("<url><loc>{loc}</loc>{lm}{alts}</url>
"));
        }
    }
    x.push_str("</urlset>
");
    ([(header::CONTENT_TYPE, "application/xml; charset=utf-8")], x).into_response()
}

/// Plan des images : portrait et splash du champion sur sa page, les deux splash sur la page du duel
/// (images officielles de Riot Games, servies par le site). Memes pages que /sitemap.xml, dans les deux langues.
pub async fn sitemap_images(State(app): St, h: HeaderMap) -> Response {
    let o = origin(&h);
    let v = urlencoding::encode(&app.dd.version.read().unwrap()).into_owned();
    let splash = |k: &str| format!("{o}/api/splash/{}?v={v}", esc(k));
    let mut pages: Vec<(String, Vec<String>)> = vec![];
    for (u, _) in sitemap_urls(&app) {
        let parts: Vec<&str> = u.trim_start_matches('/').split('/').collect();
        if parts[0] == "champion" && parts.len() == 2 {
            pages.push((u.clone(), vec![format!("{o}/api/img/champion/{}.png", esc(parts[1])), splash(parts[1])]));
        }
    }
    for m in matchup::indexed_matchups(&app).iter() {
        pages.push((m.path.clone(), vec![splash(&m.a), splash(&m.b)]));
    }
    let mut x = String::from("<?xml version=\"1.0\" encoding=\"UTF-8\"?>
<urlset xmlns=\"http://www.sitemaps.org/schemas/sitemap/0.9\" xmlns:image=\"http://www.google.com/schemas/sitemap-image/1.1\">
");
    for (u, imgs) in pages {
        let im: String = imgs.iter().map(|i| format!("<image:image><image:loc>{i}</image:loc></image:image>")).collect();
        for loc in [format!("{o}{}", crate::i18n::en_path(&u)), format!("{o}{}", crate::i18n::fr_path(&u))] {
            x.push_str(&format!("<url><loc>{}</loc>{im}</url>
", esc(&loc)));
        }
    }
    x.push_str("</urlset>
");
    ([(header::CONTENT_TYPE, "application/xml; charset=utf-8")], x).into_response()
}

/// pages indexables (memes regles que le meta robots de chaque page) et date de leurs donnees
fn sitemap_urls(app: &App) -> Vec<(String, Option<i64>)> {
    let ranked = app.tier.tierlist("ranked", None, &app.dd);
    let up = |_: &Value| stamp(&app);
    let ru = up(&ranked);
    let mut urls: Vec<(String, Option<i64>)> = vec![];
    for p in ["/", "/tierlist", "/matchups", "/studio"] {
        urls.push((p.into(), ru));
    }
    // /ladder : seuils relus chez Riot toutes les 5 min, date des donnees de classement ; pages fixes : date de leur texte
    urls.push(("/ladder".into(), ru));
    for p in ["/a-propos", "/contact", "/conditions", "/confidentialite", "/mentions-legales"] {
        urls.push((p.into(), Some(STATIC_DATE)));
    }
    for (r, _) in ROLES {
        urls.push((format!("/tierlist/ranked/{r}"), ru));
    }
    let mut modes = vec![];
    for m in ["aram", "arena", "mayhem"] {
        let t = app.tier.tierlist(m, None, &app.dd);
        if tierlist::indexable_mode(&app, m) {
            urls.push((format!("/tierlist/{m}"), up(&t)));
        }
        modes.push((m, up(&t)));
    }
    let mut seen = HashSet::new();
    for c in arr(&ranked["champs"]) {
        let k = s(&c["key"]).to_string();
        if k.is_empty() || !seen.insert(k.clone()) || !champion::indexable_champion(&app, &k, "ranked") {
            continue;
        }
        urls.push((format!("/champion/{k}"), ru));
        urls.push((format!("/champion/{k}/counters"), ru));
        for (m, mu) in &modes {
            if champion::indexable_champion(&app, &k, m) {
                urls.push((format!("/champion/{k}/{m}"), *mu));
            }
        }
    }
    for p in matchup::sitemap_matchups(&app) {
        urls.push((p, ru));
    }
    urls.extend(patch::sitemap_patches(app));
    let mut dedup = HashSet::new();
    urls.retain(|u| dedup.insert(u.0.clone()));
    urls
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn helpers() {
        assert_eq!(int(707829.0), "707\u{202f}829");
        assert_eq!(int(-1234.0), "-1\u{202f}234");
        assert_eq!(int(-18.0), "-18");
        assert_eq!(date_fr(0), "1 janvier 1970");
        assert_eq!(date_fr(1797089616), "12 décembre 2026");
        assert_eq!(date_iso(1797089616), "2026-12-12");
    }
    #[test]
    fn echelle_winrate() {
        assert_eq!(wr_class(44.9, 100.0), "a-wr0");
        assert_eq!(wr_class(45.0, 100.0), "a-wr1");
        assert_eq!(wr_class(47.96, 100.0), "a-wr2"); // affiche 48,0 %
        assert_eq!(wr_class(49.94, 100.0), "a-wr2"); // affiche 49,9 %
        assert_eq!(wr_class(49.96, 100.0), "a-wr3"); // affiche 50,0 % : bleu des 50 %
        assert_eq!(wr_class(54.9, 100.0), "a-wr3");
        assert_eq!(wr_class(55.0, 100.0), "a-wr4");
        assert_eq!(wr_class(57.0, 100.0), "a-wr4");
        assert_eq!(wr_class(60.0, 100.0), "a-wr5");
        assert_eq!(wr_class(85.0, 100.0), "a-wr5");
        assert_eq!(wr_class(85.0, 9.0), "a-wrn");
        let c = wr_td(52.94, 500.0, Some(-0.31));
        assert!(c.contains("a-wr3") && c.contains("52,9 %") && c.contains("a-delta down") && c.contains(">−0,3") && c.contains("--d:2.94"), "{c}");
        assert!(wr_td(50.0, 500.0, Some(0.01)).contains("a-delta eq")); // ecart nul : « = »
    }
    #[test]
    fn liens_non_indexes() {
        let ix: HashSet<String> = ["/", "/tierlist", "/champion/Ahri"].iter().map(|x| x.to_string()).collect();
        let h = r##"<a href="/">a</a> <a class="x" href="/champion/Ahri#runes">b</a><a href="/p/euw1/x/y" title="t">c</a><a href="/tierlist?rank=or">d</a><a href="#x">e</a><a href="https://x.y/z">f</a><a rel="me" href="/z">g</a>"##;
        assert_eq!(
            nofollow(h, &ix),
            r##"<a href="/">a</a> <a class="x" href="/champion/Ahri#runes">b</a><a href="/p/euw1/x/y" title="t" rel="nofollow">c</a><a href="/tierlist?rank=or" rel="nofollow">d</a><a href="#x">e</a><a href="https://x.y/z">f</a><a rel="me" href="/z">g</a>"##
        );
        // image de partage : celle de la page, sinon le splash du bandeau
        let mut m = Meta::new("/x", "T", "D");
        assert!(share_image(&m).is_none());
        m.amb = rf_splash("Ahri");
        assert_eq!(share_image(&m), Some("/api/splash/Ahri"));
        m.image = "/api/splash/Zed".into();
        assert!(json_ld("https://atmapp.lol", &m).contains("\"primaryImageOfPage\":{\"@type\":\"ImageObject\",\"url\":\"https://atmapp.lol/api/splash/Zed\"}"));
    }
    #[test]
    fn page_shell() {
        let mut m = Meta::new("/x", "T", "D");
        m.h1 = "Titre".into();
        m.answer = "Réponse.".into();
        m.crumbs = vec![("Tierlist".into(), "/tierlist".into())];
        let html = main_html(&m);
        assert_eq!(html.matches("<h1>").count(), 1);
        assert!(html.contains("<div class=\"answer\">"));
        let ld = json_ld("https://atmapp.lol", &m);
        // hors requete : francais, donc sous /fr
        assert!(ld.contains("BreadcrumbList") && ld.contains("https://atmapp.lol/fr/tierlist") && !ld.contains("FAQPage"));
        assert!(ld.contains("\"isPartOf\":{\"@id\":\"https://atmapp.lol/#site\"}") && ld.contains("atmapplol@gmail.com"));
        // accueil : pas de fil d'Ariane d'un seul element
        let home = json_ld("https://atmapp.lol", &Meta::new("/", "T", "D"));
        assert!(!home.contains("BreadcrumbList") && home.contains("\"@type\":\"WebSite\""));
        let mut a = Meta::new("/a-propos", "T", "D");
        a.page_type = "AboutPage";
        assert!(json_ld("https://atmapp.lol", &a).contains("\"@type\":\"AboutPage\""));
    }
    #[test]
    fn adresses_canoniques() {
        let k = |x: &str| ["Ahri", "MonkeyKing"].iter().find(|c| c.eq_ignore_ascii_case(x)).map(|c| c.to_string());
        assert_eq!(canon_path("/champion/Ahri", k), None);
        assert_eq!(canon_path("/champion/ahri", k).as_deref(), Some("/champion/Ahri"));
        assert_eq!(canon_path("/champion/AHRI/", k).as_deref(), Some("/champion/Ahri"));
        assert_eq!(canon_path("/champion/ahri/Counters", k).as_deref(), Some("/champion/Ahri/counters"));
        assert_eq!(canon_path("/champion/Ahri/ranked/middle", k).as_deref(), Some("/champion/Ahri/ranked/MIDDLE"));
        assert_eq!(canon_path("/tierlist/ranked/middle", k).as_deref(), Some("/tierlist/ranked/MIDDLE"));
        assert_eq!(canon_path("/tierlist/ranked/adc", k).as_deref(), Some("/tierlist/ranked/BOTTOM"));
        assert_eq!(canon_path("/tierlist/ranked/MIDDLE", k), None);
        assert_eq!(canon_path("/index.html", k).as_deref(), Some("/"));
        assert_eq!(canon_path("/tierlist/", k).as_deref(), Some("/tierlist"));
        assert_eq!(canon_path("/", k), None);
        assert_eq!(canon_path("/matchup/ahri-vs-zed/mid", k), None);
        assert_eq!(role_fr("BOTTOM"), "Bot");
        assert!(unknown_sub("/champion/Ahri/xyz") && unknown_sub("/champion/Ahri/xyz/zz") && unknown_sub("/champion/Ahri/aram/MIDDLE"));
        assert!(unknown_sub("/tierlist/xyz") && unknown_sub("/tierlist/aram/MIDDLE"));
        assert!(!unknown_sub("/champion/Ahri/ranked/MIDDLE") && !unknown_sub("/champion/Ahri/counters") && !unknown_sub("/tierlist/ranked/BOTTOM") && !unknown_sub("/tierlist"));
    }
    #[test]
    fn date_visible_egale_date_modified() {
        let mut m = Meta::new("/x", "T", "D");
        m.h1 = "Titre".into();
        m.fresh = fresh_ranked(&json!({ "patch": "16.24", "band": "emerald_plus" }), 31000.0);
        m.updated = Some(1797089616);
        let html = main_html(&m);
        assert!(html.contains("Données du patch 26.24, Émeraude et plus : 31\u{202f}000 parties classées. Dernière mise à jour le 12 décembre 2026."), "{html}");
        assert!(json_ld("https://atmapp.lol", &m).contains("\"dateModified\":\"2026-12-12\""));
        // ancien agregat : cumul dit tel quel, pas de « en ce moment »
        let sc = json!({ "legacy": true, "from": "14.24", "patch": "16.24" });
        assert_eq!(fresh_ranked(&sc, 700000.0), "Données cumulées de 700\u{202f}000 parties classées des patchs 24.24 à 26.24, tous rangs.");
        assert!(!fresh_ranked(&sc, 1.0).contains("pas encore"));
    }
}
