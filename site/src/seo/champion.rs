//! /champion/:key (build du poste principal), /champion/:key/counters, /champion/:key/ranked/:role,
//! /champion/:key/aram|arena|mayhem
//!
//! En tete : les textes (titres, phrases, FAQ), qui changent selon les chiffres. En dessous : les donnees.
//! Regles de texte : aucun pronom ni accord au masculin ou au feminin pour un champion (on repete le nom ou
//! on tourne la phrase autrement) ; chaque chiffre de runes, objets, sorts ou competences dit de combien de
//! parties il vient ; un adversaire n'est NOMME (reponse, meta, FAQ) qu'au-dessus de NAME_MIN parties de voie.

use super::*;
use crate::i18n::t;
use crate::tier::{wilson_lb, MU_ROW_MIN};
use axum::extract::Path;
use std::collections::HashMap;

/// parties minimales dans un mode (ARAM, Arena) au patch en cours pour que la page soit indexee
pub(crate) const ARAM_MIN: f64 = 300.0;
/// parties de voie minimales pour nommer un adversaire dans une reponse, une meta ou une FAQ (seuil des matchups indexes)
const NAME_MIN: f64 = super::matchup::MU_MIN;
/// duels minimum dans une tranche de niveaux pour en tirer un conseil
const DUEL_RULE_MIN: f64 = 100.0;
/// tranches de niveaux de la phase de voie (au-dela, ce sont des combats d'equipe)
const LANE_BANDS: [&str; 4] = ["1-2", "3-5", "6-8", "9-10"];

// ---------------------------------------------------------------- petits outils de texte

/// « au top », « en mid », « en bot »... (anglais : « in top lane », « in mid »...)
fn en_role(r: &str) -> &'static str {
    match r {
        "TOP" => t("au top", "in top lane"),
        "JUNGLE" => t("en jungle", "in the jungle"),
        "MIDDLE" => t("en mid", "in mid"),
        "BOTTOM" => t("en bot", "in bot lane"),
        "UTILITY" => t("en support", "as support"),
        _ => "",
    }
}
/// « 1 partie », « 2 parties » / « 1 game », « 2 games »
fn games(n: f64) -> String {
    if crate::i18n::en() {
        format!("{} game{}", int(n), if n == 1.0 { "" } else { "s" })
    } else {
        plural(n, "partie")
    }
}
/// « Ahri's » (anglais seulement, deja echappe)
fn poss(n: &str) -> String {
    format!("{}'s", esc(n))
}
/// poste dans un titre : « ADC » reste, c'est ce que les joueurs tapent
fn rf_t(r: &str) -> &'static str {
    if r == "BOTTOM" {
        "ADC"
    } else {
        role_fr(r)
    }
}
/// en jungle, pas de « voie » : on parle de face-a-face et de debut de partie
fn jg(t: String, role: &str) -> String {
    if role != "JUNGLE" {
        return t;
    }
    if crate::i18n::en() {
        return [
            ("lane games", "jungle matchup games"),
            ("Lane opponents", "Enemy junglers"),
            ("lane opponents", "enemy junglers"),
            ("lane opponent", "enemy jungler"),
            ("lane duels", "early duels"),
            ("first kill in lane", "first kill between the two junglers"),
            ("two lane players", "two junglers"),
            ("wins or loses lane", "wins or loses the early game"),
            ("every lane", "every role"),
            ("times in lane", "times"),
            ("in lane", "in the early game"),
        ]
        .iter()
        .fold(t, |t, (p, q)| t.replace(p, q));
    }
    [
        ("parties de voie", "face-à-face en jungle"),
        ("adversaires de voie", "junglers adverses"),
        ("adversaire de voie", "jungler adverse"),
        ("duels de voie", "duels de début de partie"),
        ("premier kill de la voie", "premier kill entre les deux junglers"),
        ("joueurs de la voie", "junglers"),
        ("Voie favorable", "Face-à-face favorable"),
        ("Voie difficile", "Face-à-face difficile"),
        ("voies les plus favorables", "face-à-face les plus favorables"),
        ("gagne ou perd sa voie", "gagne ou perd le début de partie"),
        ("toutes ses voies", "tous ses postes"),
        ("fois en voie", "fois"),
        ("en voie", "en début de partie"),
    ]
    .iter()
    .fold(t, |t, (p, q)| t.replace(p, q))
}
/// adresse d'une page de face-a-face : cles en minuscules triees, poste en minuscules
fn mu_url(a: &str, b: &str, role: &str) -> String {
    let (a, b) = (a.to_lowercase(), b.to_lowercase());
    let (x, y) = if a <= b { (a, b) } else { (b, a) };
    format!("/matchup/{}-vs-{}/{}", esc(&x), esc(&y), role_slug(role))
}
/// « de Zed », « d'Ahri », « d'ARAM » (deja echappe)
fn de(n: &str) -> String {
    let v = n.chars().next().map(|c| "AEIOUÉÈaeiou".contains(c)).unwrap_or(false);
    if v { format!("d'{}", esc(n)) } else { format!("de {}", esc(n)) }
}
/// « que Zed », « qu'Ahri »
fn que(n: &str) -> String {
    de(n).replacen("de ", "que ", 1).replacen("d'", "qu'", 1)
}
/// nombre arrondi signe, sans « -0 »
fn gold(x: f64) -> String {
    let r = x.round();
    if r == 0.0 {
        return "0".into();
    }
    format!("{}{}", if r > 0.0 { "+" } else { "" }, int(r))
}
/// « 1 pièce d'or », « 70 pièces d'or » (valeur absolue) ; anglais « 70 gold »
fn pieces(x: f64) -> String {
    let r = x.abs().round();
    if crate::i18n::en() {
        return format!("{} gold", int(r));
    }
    format!("{} pièce{} d'or", int(r), if r >= 2.0 { "s" } else { "" })
}
/// ecart en points de pourcentage, sans signe : « 0 point », « 1,3 point », « 2,1 points »
fn points(x: f64) -> String {
    let v = (x.abs() * 10.0).round() / 10.0;
    if crate::i18n::en() {
        return format!("{} point{}", nf1(v), if v == 1.0 { "" } else { "s" });
    }
    if v == 0.0 {
        return "0 point".into();
    }
    format!("{} point{}", nf1(v), if v >= 2.0 { "s" } else { "" })
}
/// ecart signe pour un tableau : « +2,1 », « -0,4 », « 0 »
fn spt(x: f64) -> String {
    let v = (x * 10.0).round() / 10.0;
    if v == 0.0 {
        return "0".into();
    }
    format!("{}{}", if v > 0.0 { "+" } else { "" }, nf1(v))
}
/// ecart entre deux pourcentages tels qu'affiches (arrondis a une decimale)
fn diff(a: f64, b: f64) -> f64 {
    (a * 10.0).round() / 10.0 - (b * 10.0).round() / 10.0
}
/// premier candidat qui tient dans `max` caracteres
fn fit(c: Vec<String>, max: usize) -> String {
    c.iter().find(|x| x.chars().count() <= max).cloned().unwrap_or_else(|| c.last().cloned().unwrap_or_default())
}
/// « 1-2 » -> « 1 et 2 », « 3-5 » -> « 3 à 5 »
fn band(l: &str) -> String {
    match l.split_once('-') {
        Some((a, b)) if b.parse::<i64>().ok() == a.parse::<i64>().ok().map(|x| x + 1) => l!("{a} et {b}", "{a} and {b}"),
        Some((a, b)) => l!("{a} à {b}", "{a} to {b}"),
        None => l.to_string(),
    }
}
/// questions frequentes : un <details> par question (la premiere ouverte), comme faq_html, titre propre au champion
fn faq(name: &str, qa: &[(String, String)]) -> String {
    if qa.is_empty() {
        return String::new();
    }
    let mut b = l!("<section class=\"a-faq\" id=\"questions\"><h2>Questions fréquentes sur {}</h2>", "<section class=\"a-faq\" id=\"questions\"><h2>Common questions about {}</h2>", esc(name));
    for (i, (q, a)) in qa.iter().enumerate() {
        b.push_str(&format!("<details{}><summary><h3>{q}</h3></summary><p>{a}</p></details>", if i == 0 { " open" } else { "" }));
    }
    b.push_str("</section>");
    b
}

// ---------------------------------------------------------------- composants des tableaux (ui.css, lot 2)

/// tableau a-tbl : en-tetes (texte, attributs du <th>), lignes deja formees ; rien si aucune ligne
fn tbl(caption: &str, head: &[(&str, &str)], rows: &[String], cls: &str) -> String {
    tbl_rows(caption, head, rows, cls)
}
/// premiere cellule d'une ligne sans lien : icones + nom
fn name_th(icons: &str, name: &str) -> String {
    format!("<th scope=\"row\"><span class=\"a-nm\">{}<span>{name}</span></span></th>", if icons.is_empty() { String::new() } else { format!("<span class=\"a-ics\">{icons}</span>") })
}
/// parties d'une ligne (absentes des donnees pour certains tableaux : la couleur du winrate reste alors pleine)
fn games_of(x: &Value) -> f64 {
    x["g"].as_f64().unwrap_or(f64::MAX)
}
/// ligne du design d'origine (runes, sorts, competences, departs) : icones, nom et detail (part, parties),
/// winrate en gros a droite, colore par l'echelle
fn rl(icons: &str, name: &str, x: &Value, games: bool) -> String {
    let g = games_of(x);
    let sub = if games && x["g"].is_number() { l!("{} des parties · {}", "{} of games · {}", pct(f(&x["pick"])), int(f(&x["g"]))) } else { l!("{} des parties", "{} of games", pct(f(&x["pick"]))) };
    format!(
        "<li class=\"a-rl\"><span class=\"a-ics\">{icons}</span><span class=\"a-rl-t\"><b>{name}</b><small>{sub}</small></span><span class=\"a-rl-v num {}\">{}</span></li>",
        wr_class(f(&x["wr"]), g),
        pct(f(&x["wr"]))
    )
}
/// parties minimum (des one-tricks retenus) pour afficher leur build
const OTP_MIN: f64 = 30.0;
/// « Build des OTP » du design d'origine : rune cle, sorts, competences, objets, departs et ordres d'achat
/// (parties · winrate), meilleurs allies / contre qui ca gagne / contre qui ca perd (10 parties au moins)
fn otp_block(b: &Value, name: &str) -> String {
    let g = f(&b["g"]);
    if g < OTP_MIN {
        return String::new();
    }
    let n = esc(name);
    let wrs = |wr: f64, g: f64| format!("<span class=\"num {}\">{}</span>", wr_class(wr, g), pct(wr));
    let col = |h: &str, inner: String| if inner.is_empty() { String::new() } else { format!("<div><h3 class=\"a-sub\">{h}</h3>{inner}</div>") };
    let keys: String = arr(&b["keystones"]).iter().take(2).map(|k| format!("<li>{}<b>{}</b><span class=\"num\">{}</span></li>", icon("rune", &vid(&k["id"]), 32, ""), esc(s(&k["name"])), pct(f(&k["pick"])))).collect();
    let keys = if keys.is_empty() { String::new() } else { format!("<ul class=\"a-otp-k\">{keys}</ul>") };
    let sp = arr(&b["spells"]).first().map(|x| format!("<p class=\"a-otp-l\"><span class=\"a-ics\">{}</span><span class=\"num\">{}</span></p>", arr(&x["spells"]).iter().map(|y| icon("spell", s(y), 32, "")).collect::<String>(), pct(f(&x["pick"])))).unwrap_or_default();
    let sk = arr(&b["skills"]).first().map(|x| s(&x["order"])).filter(|o| !o.is_empty()).map(|o| format!("<p class=\"a-keys\">{}<span class=\"sr-only\">{}</span></p>", o.chars().map(|c| format!("<kbd class=\"a-key\">{c}</kbd>")).collect::<Vec<_>>().join("<span aria-hidden=\"true\">›</span>"), order(o))).unwrap_or_default();
    let it: Vec<&Value> = arr(&b["items"]["core"]).iter().chain(arr(&b["items"]["boots"]).iter().take(1)).collect();
    let items = if it.is_empty() { String::new() } else { format!("<p class=\"a-otp-ics\">{}</p>", it.iter().map(|x| icon("item", &vid(&x["id"]), 40, s(&x["name"]))).collect::<String>()) };
    let mid = format!("{}{}", col(t("Sorts", "Spells"), sp), col(t("Compétences", "Skills"), sk));
    let top = format!("<div class=\"a-otp-top\">{}<div>{mid}</div>{}</div>", col(t("Rune clé", "Keystone"), keys), col(t("Objets", "Items"), items));
    let sets = |k: &str, sep: &str| -> String {
        arr(&b[k])
            .iter()
            .take(3)
            .map(|x| {
                let ics = arr(&x["items"]).iter().map(|i| icon("item", &vid(&i["id"]), 32, s(&i["name"]))).collect::<Vec<_>>().join(sep);
                format!("<li><span class=\"a-ics\">{ics}</span><small>{} · {}</small></li>", games(f(&x["g"])), wrs(f(&x["wr"]), f(&x["g"])))
            })
            .collect()
    };
    let mut v = String::new();
    for (h, k, sep) in [(t("Départ", "Start"), "starts", ""), (t("Ordre des objets", "Item order"), "paths", "<i class=\"a-then\" aria-hidden=\"true\">›</i>")] {
        let l = sets(k, sep);
        if !l.is_empty() {
            v.push_str(&format!("<div class=\"a-otp-v\"><h3 class=\"a-sub\">{h}</h3><ul>{l}</ul></div>"));
        }
    }
    let champs = |l: &Value| -> String {
        arr(l)
            .iter()
            .map(|c| l!("<li><a href=\"/champion/{}\">{}</a>{}<span class=\"sr-only\"> {} sur {}</span></li>", "<li><a href=\"/champion/{}\">{}</a>{}<span class=\"sr-only\"> {} over {}</span></li>", esc(s(&c["key"])), icon("champion", s(&c["champ"]), 40, s(&c["name"])), wrs(f(&c["wr"]), f(&c["g"])), esc(s(&c["name"])), games(f(&c["g"]))))
            .collect()
    };
    let three: String = [(t("Meilleurs alliés", "Best allies"), &b["with"]["best"]), (t("Contre qui ça gagne", "Wins against"), &b["foes"]["easy"]), (t("Contre qui ça perd", "Loses against"), &b["foes"]["hard"])]
        .iter()
        .map(|(h, l)| {
            let x = champs(l);
            if x.is_empty() { x } else { format!("<div><h3 class=\"a-sub\">{h}</h3><ul class=\"a-otp-p\">{x}</ul></div>") }
        })
        .collect();
    let three = if three.is_empty() { String::new() } else { format!("<div class=\"a-otp-3\">{three}</div>") };
    panel(
        "h2",
        "otp",
        &if crate::i18n::en() { format!("{n} OTP build") } else { format!("Build des OTP {}", de(name)) },
        "",
        &format!("{top}{v}{three}"),
        &if crate::i18n::en() {
            format!("<p>Based on the {} highest-ranked, most dedicated {n} one-tricks: {} ranked game{}, {} win rate.</p>", int(f(&b["nTop"])), int(g), if g == 1.0 { "" } else { "s" }, pct(f(&b["wr"])))
        } else {
            format!("<p>D'après les {} one-tricks les plus haut classés et les plus assidus sur {n}, {} classées, {} de victoires.</p>", int(f(&b["nTop"])), plural(g, "partie"), pct(f(&b["wr"])))
        },
    )
}
const TIER_FR: [(&str, &str, &str); 10] = [
    ("CHALLENGER", "Challenger", "Challenger"),
    ("GRANDMASTER", "Grand maître", "Grandmaster"),
    ("MASTER", "Maître", "Master"),
    ("DIAMOND", "Diamant", "Diamond"),
    ("EMERALD", "Émeraude", "Emerald"),
    ("PLATINUM", "Platine", "Platinum"),
    ("GOLD", "Or", "Gold"),
    ("SILVER", "Argent", "Silver"),
    ("BRONZE", "Bronze", "Bronze"),
    ("IRON", "Fer", "Iron"),
];
const REG_FR: [(&str, &str); 15] = [("euw1", "EUW"), ("eun1", "EUNE"), ("na1", "NA"), ("kr", "KR"), ("br1", "BR"), ("la1", "LAN"), ("la2", "LAS"), ("oc1", "OCE"), ("tr1", "TR"), ("ru", "RU"), ("jp1", "JP"), ("me1", "ME"), ("sg2", "SG"), ("tw2", "TW"), ("vn2", "VN")];
/// image avec bulle (meme balisage que app.js tipImg : le script la branche par delegation sur [data-tip])
fn tip_img(inner: String, label: &str, id: &str) -> String {
    if label.is_empty() {
        return inner;
    }
    format!("<span class=\"a-tipi\" tabindex=\"0\" data-tip aria-describedby=\"{id}\">{inner}</span><span class=\"a-tip\" role=\"tooltip\" id=\"{id}\" hidden>{}</span>", esc(label))
}
/// « il y a 38 h » (meme regle que app.js ago), depuis un horodatage en millisecondes
fn ago_ms(at: i64, now_ms: i64) -> String {
    let m = ((now_ms - at) as f64 / 60000.0).round().max(1.0) as i64;
    if m < 60 {
        return l!("il y a {m} min", "{m} min ago");
    }
    let h = (m as f64 / 60.0).round() as i64;
    if h < 48 { l!("il y a {h} h", "{h}h ago") } else { l!("il y a {} j", "{}d ago", (h as f64 / 24.0).round() as i64) }
}
/// classement des one-tricks et leurs dernieres parties (design d'origine) ; rien sans joueur ni partie
fn otp_tables(cx: &Ctx, name: &str) -> String {
    let n = esc(name);
    let mut out = String::new();
    if !cx.otp_players.is_empty() {
        let rows: Vec<String> = cx
            .otp_players
            .iter()
            .enumerate()
            .map(|(i, o)| {
                let (pn, tg, reg) = (s(&o["n"]), s(&o["t"]), if s(&o["reg"]).is_empty() { "euw1" } else { s(&o["reg"]) });
                let tier = s(&o["tier"]);
                let tfr = TIER_FR.iter().find(|x| x.0 == tier).map(|x| t(x.1, x.2)).unwrap_or(tier);
                let rk = if tier.is_empty() { String::new() } else { format!("<span class=\"a-lv-r\"><img src=\"/ranks/{}.png\" alt=\"\" width=\"20\" height=\"20\">{}{}</span>", esc(tier), esc(tfr), if f(&o["lp"]) > 0.0 { format!(" <span class=\"num\">{} LP</span>", int(f(&o["lp"]))) } else { String::new() }) };
                format!(
                    "<tr><td class=\"n a-rk\">{}</td><th scope=\"row\"><a class=\"a-champ\" href=\"/p/{reg}/{}/{}\">{} <small>#{}</small></a></th><td data-pri=\"2\">{rk}</td><td class=\"n a-g\">{}</td><td class=\"n\" data-pri=\"2\">{}</td><td class=\"n a-wr {}\">{}</td></tr>",
                    i + 1,
                    urlencoding::encode(pn),
                    urlencoding::encode(tg),
                    esc(pn),
                    esc(tg),
                    int(f(&o["g"])),
                    pct(f(&o["share"])),
                    wr_class(f(&o["wr"]), f(&o["g"]).max(10.0)),
                    pct(f(&o["wr"]))
                )
            })
            .collect();
        let np = cx.n_otp.max(cx.otp_players.len() as f64);
        let en = crate::i18n::en();
        out.push_str(&panel(
            "h2",
            "one-tricks",
            &if en { format!("{n} one-tricks: leaderboard") } else { format!("One-tricks {} : classement", de(name)) },
            &if en {
                format!("<p>{} player{} tracked · at least 40% of their games on {n} · ranked by rank, then by games on {n}</p>", int(np), if np == 1.0 { "" } else { "s" })
            } else {
                format!("<p>{} suivis · au moins 40 % de leurs parties sur {n} · classés par rang et par nombre de parties sur {n}</p>", plural(np, "joueur"))
            },
            &tbl_rows(
                &if en { format!("{n} one-tricks") } else { format!("One-tricks {}", de(name)) },
                &[("#", " class=\"n a-rk\""), (t("Joueur", "Player"), ""), (t("Rang", "Rank"), " data-pri=\"2\""), (&l!("Parties sur {n}", "Games on {n}"), " class=\"n\""), (t("Part de ses parties", "Share of games"), " class=\"n\" data-pri=\"2\""), (t("Victoires", "Win rate"), " class=\"n\"")],
                &rows,
                "",
            ),
            "",
        ));
    }
    if !cx.otp_games.is_empty() {
        let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis() as i64).unwrap_or(0);
        let mut tip = 0;
        let mut tid = || {
            tip += 1;
            format!("stip-{tip}")
        };
        let timed = cx.otp_games.iter().any(|g| arr(&g["its"]).iter().any(|x| x["t"].is_number()));
        let rows: Vec<String> = cx
            .otp_games
            .iter()
            .map(|g| {
                let win = g["win"].as_bool().unwrap_or(false);
                let reg = REG_FR.iter().find(|x| x.0 == s(&g["reg"])).map(|x| x.1).unwrap_or("EUW");
                let vs = if s(&g["vsImg"]).is_empty() { String::new() } else { l!("{}<small class=\"a-g\">contre {}</small>", "{}<small class=\"a-g\">vs {}</small>", icon("champion", s(&g["vsImg"]), 28, ""), esc(s(&g["vsName"]))) };
                let runes: String = arr(&g["runes"]).iter().map(|r| tip_img(icon("rune", &vid(&r["id"]), 28, ""), s(&r["name"]), &tid())).collect();
                let spells: String = arr(&g["spellIds"]).iter().map(|x| icon("spell", s(x), 28, "")).collect();
                let items: String = arr(&g["its"])
                    .iter()
                    .map(|x| {
                        let lab = match x["t"].as_i64() {
                            Some(t) if t >= 0 => format!("{} · {t} min", s(&x["name"])),
                            _ => s(&x["name"]).to_string(),
                        };
                        tip_img(icon("item", &vid(&x["id"]), 28, ""), &lab, &tid())
                    })
                    .collect();
                format!(
                    "<tr><td><b class=\"{}\">{}</b><small class=\"a-g\">{}</small></td><th scope=\"row\">{}<small class=\"a-g\">{reg}</small></th><td class=\"n\"><span class=\"a-kda\">{}<span class=\"s\"> / </span><span class=\"d\">{}</span><span class=\"s\"> / </span><span class=\"a\">{}</span></span></td><td data-pri=\"2\"><span class=\"a-otp-vs\">{vs}</span></td><td data-pri=\"2\"><span class=\"a-ics\">{runes}{spells}</span></td><td><span class=\"a-ics a-otp-it\">{items}</span></td></tr>",
                    if win { "up" } else { "down" },
                    if win { t("Victoire", "Victory") } else { t("Défaite", "Defeat") },
                    g["at"].as_i64().map(|a| ago_ms(a, now)).unwrap_or_default(),
                    esc(s(&g["n"])),
                    g["k"].as_i64().unwrap_or(0),
                    g["d"].as_i64().unwrap_or(0),
                    g["a"].as_i64().unwrap_or(0)
                )
            })
            .collect();
        out.push_str(&panel(
            "h2",
            "otp-games",
            &l!("Dernières parties des one-tricks sur {n}", "Latest {n} one-trick games"),
            &format!("<p>{}</p>", if timed { t("objets dans l'ordre d'achat, minute dans la bulle", "items in purchase order, minute in the tooltip") } else { t("objets de fin de partie", "end-of-game items") }),
            &tbl_rows(
                &l!("Dernières parties des one-tricks sur {n}", "Latest {n} one-trick games"),
                &[(t("Résultat", "Result"), ""), (t("Joueur", "Player"), ""), ("KDA", " class=\"n\""), (t("Adversaire", "Opponent"), " data-pri=\"2\""), (t("Runes et sorts", "Runes and spells"), " data-pri=\"2\""), (t("Objets", "Items"), "")],
                &rows,
                " a-otpg",
            ),
            "",
        ));
    }
    // videos : place reservee, remplie par le script (app.js videoShelf) ; seulement si le serveur en connait
    if cx.n_videos > 0 {
        out.push_str(&format!("<div id=\"vid-slot\" class=\"a-vslot\" data-champ=\"{}\" data-name=\"{n}\"></div>", esc(&cx.champ_id)));
    }
    out
}
// ---------------------------------------------------------------- page de champion a la maniere de la reference
fn h_skills() -> &'static str {
    t("Sorts d'invocateur et ordre des compétences", "Summoner spells and skill order")
}
const DPM_SPLIT: &str = "<!--dpm-split-->";
/// competences du champion (passif, Q, W, E, R) en icones Data Dragon, la touche dessous
fn abilities_row(cx: &Ctx) -> String {
    if cx.abil.is_empty() {
        return String::new();
    }
    let li: String = cx
        .abil
        .iter()
        .map(|(k, kind, file, nm)| format!("<li><img src=\"/api/img/{kind}/{}\" width=\"32\" height=\"32\" alt=\"{}\" loading=\"lazy\"><span>{k}</span></li>", esc(file), esc(nm)))
        .collect();
    l!("<ul class=\"a-abil\" aria-label=\"Compétences\">{li}</ul>", "<ul class=\"a-abil\" aria-label=\"Abilities\">{li}</ul>")
}
/// icone d'une competence par sa touche (Q, W, E, R), la lettre seule si l'icone manque
fn key_ic(cx: &Ctx, k: char) -> String {
    match cx.abil.iter().find(|a| a.0.starts_with(k)) {
        Some((_, kind, file, nm)) => format!("<span class=\"a-kic\"><img src=\"/api/img/{kind}/{}\" width=\"32\" height=\"32\" alt=\"{}\" loading=\"lazy\"><b>{k}</b></span>", esc(file), esc(nm)),
        None => format!("<kbd class=\"a-key\">{k}</kbd>"),
    }
}
/// onglets d'ancres de la page (Build, Matchups, OTPs) ; seulement ceux dont la section existe
fn champ_tabs(body: &str) -> String {
    let t: String = [("dpm-build", "Build"), ("mu-cards", "Matchups"), ("otp", "OTPs")]
        .iter()
        .filter(|(id, _)| body.contains(&format!("id=\"{id}\"")))
        .map(|(id, l)| format!("<a href=\"#{id}\">{l}</a>"))
        .collect();
    format!("<nav class=\"a-ctabs\" aria-label=\"Sections\">{t}</nav>")
}
/// bande des chiffres cles (reference, capture 161 bloc C) : ecusson du tier en vrai bouclier, place au poste,
/// winrate (echelle), pickrate (ambre), banrate (corail), parties ; unites plus petites et plus claires ; trait du
/// bas et sa lueur dans la couleur du tier
fn kpi_strip(e: &Value, cx: &Ctx) -> String {
    let big = |v: f64| {
        let t = pct(v);
        // le signe « % » en plus petit, dans les deux langues (« 50,7 % » colle ou non : « 50.7% » en anglais)
        let n = t.trim_end_matches('%').trim_end_matches([' ', '\u{a0}', '\u{202f}']);
        if n.len() == t.len() {
            return t;
        }
        format!("{n}<span>{}%</span>", if crate::i18n::en() { "" } else { "\u{202f}" })
    };
    let tier = s(&e["tier"]);
    // trait du bas : la couleur du tier (tokens --tier-*)
    let tc = match tier {
        "S+" => "sp",
        "S" => "s",
        "A" => "a",
        "B" => "b",
        "C" => "c",
        _ => "d",
    };
    let shield = super::tier_shield(tier, false);
    let mut c = format!("<li class=\"a-kpi-t\">{shield}<small>{}</small></li>", t("niveau", "tier"));
    if let Some((i, n)) = cx.rank_role {
        c.push_str(&format!("<li><b class=\"num\">{i}<span>\u{a0}/\u{a0}{n}</span></b><small>{}</small></li>", t("rang", "rank")));
    }
    c.push_str(&format!("<li><b class=\"num {}\">{}</b><small>{}</small></li>", wr_class(f(&e["wr"]), f(&e["g"])), big(f(&e["wr"])), t("winrate", "win rate")));
    c.push_str(&format!("<li><b class=\"num a-m-pick\" data-lv=\"{}\">{}</b><small>{}</small></li>", super::lv_pick(f(&e["pr"])), big(f(&e["pr"])), t("pickrate", "pick rate")));
    if let Some(br) = e["br"].as_f64() {
        c.push_str(&format!("<li><b class=\"num a-m-ban\" data-lv=\"{}\">{}</b><small>{}</small></li>", super::lv_ban(br), big(br), t("banrate", "ban rate")));
    }
    c.push_str(&format!("<li><b class=\"num a-kpi-g\">{}</b><small>{}</small></li>", int(f(&e["g"])), t("parties", "games")));
    format!("<ul class=\"a-kpi a-kpi-{tc}\" style=\"--kpi-c:var(--tier-{tc})\">{c}</ul>")
}
/// carte « build » : onglets des pages de runes les plus jouees (rune cle et arbre secondaire, parties, winrate),
/// chacune avec ses arbres complets (choisies allumees, autres estompees) ; puis sorts, ordre des competences en
/// icones, bottes, depart et chemin des objets finis, communs a toutes. Onglets en boutons radio : sans script.
fn build_card(d: &Value, cx: &Ctx) -> String {
    let rname = |id: i64| cx.rune_names.iter().find(|x| x.0 == id).map(|x| x.1.clone()).unwrap_or_default();
    let ric = |id: i64, on: bool, px: u32| {
        format!("<img class=\"{}\" src=\"/api/img/rune/{id}.png\" width=\"{px}\" height=\"{px}\" alt=\"{}\" loading=\"lazy\">", if on { "on" } else { "off" }, if on { esc(&rname(id)) } else { String::new() })
    };
    let tree = |id: i64| cx.trees.iter().find(|t| t.0 == id).map(|t| t.1.clone()).unwrap_or_default();
    let pages = arr(&d["pages"]);
    let top_g = pages.first().map(|p| f(&p["g"])).unwrap_or(0.0);
    // variantes : jusqu'a 3 pages, chacune avec au moins 100 parties et 5 % des parties de la premiere
    let vars: Vec<&Value> = pages.iter().filter(|p| f(&p["g"]) >= 100.0_f64.max(top_g * 0.05)).take(3).collect();
    let mut tabs = String::new();
    let mut radios = String::new();
    let mut trees = String::new();
    for (i, pg) in vars.iter().enumerate() {
        let perks: Vec<i64> = arr(&pg["perks"]).iter().filter_map(|x| x.as_i64()).collect();
        let prim = tree(pg["primary"].as_i64().unwrap_or(0));
        let sub = tree(pg["sub"].as_i64().unwrap_or(0));
        if prim.is_empty() || perks.is_empty() {
            continue;
        }
        let ks = perks[0];
        radios.push_str(&format!("<input class=\"a-bv-r\" type=\"radio\" name=\"bv\" id=\"bv{i}\"{}>", if i == 0 { " checked" } else { "" }));
        tabs.push_str(&format!(
            "<label class=\"a-bv\" for=\"bv{i}\"><span class=\"a-ics\">{}{}</span><span><b>{}</b><small>{}</small></span><span class=\"a-wrchip {}\">{}</span></label>",
            ric(ks, true, 30),
            icon("rune", &vid(&pg["sub"]), 22, ""),
            format!("{} · {}", esc(&rname(ks)), esc(&rname(pg["sub"].as_i64().unwrap_or(0)))),
            games(f(&pg["g"])),
            wr_class(f(&pg["wr"]), f(&pg["g"])),
            pct(f(&pg["wr"]))
        ));
        let p_rows: String = prim
            .iter()
            .enumerate()
            .map(|(r, row)| format!("<div class=\"a-rt-r{}\">{}</div>", if r == 0 { " k" } else { "" }, row.iter().map(|id| ric(*id, perks.contains(id), if r == 0 { 36 } else { 28 })).collect::<String>()))
            .collect();
        let s_rows: String = sub.iter().skip(1).map(|row| format!("<div class=\"a-rt-r\">{}</div>", row.iter().map(|id| ric(*id, perks.contains(id), 24)).collect::<String>())).collect();
        // fragments : trois rangees de trois icones, le fragment choisi allume
        const SHARD_ROWS: [[i64; 3]; 3] = [[5008, 5005, 5007], [5008, 5010, 5001], [5011, 5013, 5001]];
        let chosen: Vec<i64> = perks.iter().skip(6).copied().collect();
        let sh: String = SHARD_ROWS
            .iter()
            .enumerate()
            .map(|(r, row)| format!("<div class=\"a-rt-r a-shard-r\">{}</div>", row.iter().map(|id| format!("<img class=\"{}\" src=\"/api/img/rune/{id}.png\" width=\"18\" height=\"18\" alt=\"{}\" loading=\"lazy\">", if chosen.get(r) == Some(id) { "on" } else { "off" }, if chosen.get(r) == Some(id) { shard_fr(*id) } else { "" })).collect::<String>()))
            .collect();
        trees.push_str(&format!("<div class=\"a-bc-runes\" data-v=\"{i}\"><div class=\"a-rt\">{p_rows}</div><div class=\"a-rt a-rt-s\">{s_rows}{sh}</div></div>"));
    }
    let sp = arr(&d["spells"]).first().map(|x| arr(&x["spells"]).iter().map(|y| icon("spell", s(y), 36, "")).collect::<String>()).unwrap_or_default();
    let sk = arr(&d["skills"]).first().map(|x| s(&x["order"]).chars().map(|c| key_ic(cx, c)).collect::<Vec<_>>().join("<i class=\"a-then\" aria-hidden=\"true\">›</i>")).unwrap_or_default();
    let it = |x: &Value| icon("item", &vid(&x["id"]), 40, s(&x["name"]));
    let boots = arr(&d["items"]["boots"]).first().map(it).unwrap_or_default();
    let start = arr(&d["start"]).first().map(|x| arr(&x["items"]).iter().map(|i| icon("item", &vid(&i["id"]), 36, s(&i["name"]))).collect::<String>()).unwrap_or_default();
    // chemin : les trois objets finis les plus construits, puis deux colonnes d'alternatives (4e et 5e objet)
    let core = arr(&d["items"]["core"]);
    let then = "<i class=\"a-then\" aria-hidden=\"true\">›</i>";
    let mut path: Vec<String> = core.iter().take(3).map(|x| format!("<span class=\"a-bc-it\">{}</span>", it(x))).collect();
    let alt4: String = core.iter().skip(3).take(2).map(it).collect();
    let alt5: String = core.iter().skip(5).take(3).map(it).collect();
    if !alt4.is_empty() {
        path.push(format!("<span class=\"a-bc-alt\">{alt4}</span>"));
    }
    if !alt5.is_empty() {
        path.push(format!("<span class=\"a-bc-alt\">{alt5}</span>"));
    }
    let path = path.join(then);
    let col = |h: &str, inner: &str| if inner.is_empty() { String::new() } else { format!("<div class=\"a-bc-c\"><h3>{h}</h3><div class=\"a-bc-v\">{inner}</div></div>") };
    if trees.is_empty() && sp.is_empty() && path.is_empty() {
        return String::new();
    }
    format!(
        "<section class=\"a-bc\" id=\"dpm-build\" aria-label=\"{}\">{radios}<div class=\"a-bv-l\">{tabs}</div><div class=\"a-bc-b\">{trees}<div class=\"a-bc-m\">{}{}</div><div class=\"a-bc-m\">{}{}</div><div class=\"a-bc-p\">{path}</div></div></section>",
        t("Build le plus joué", "Most played build"),
        col(t("Sorts d'invocateurs", "Summoner spells"), &sp),
        col(t("Ordre des compétences", "Skill order"), &sk),
        col(t("Bottes", "Boots"), &boots),
        col(t("Départ", "Starting items"), &start)
    )
}
/// « Matchups pour X » : grandes cartes (image du champion, ecart avec le winrate moyen du champion, parties,
/// etat de la voie d'apres l'ecart d'or a 10 min), « Liste complete » au centre
fn mu_cards(prey: &[&Opp], counters: &[&Opp], k: usize, key: &str, name: &str, role: &str, ewr: f64) -> String {
    let card = |o: &&Opp| {
        let dlt = o.wr - ewr;
        let lane = match o.g10 {
            Some(g) if g >= 150.0 => t("<span class=\"a-lane up\">Bonne lane</span>", "<span class=\"a-lane up\">Good lane</span>"),
            Some(g) if g <= -150.0 => t("<span class=\"a-lane down\">Mauvaise lane</span>", "<span class=\"a-lane down\">Bad lane</span>"),
            Some(_) => t("<span class=\"a-lane\">Lane égale</span>", "<span class=\"a-lane\">Even lane</span>"),
            None => "",
        };
        l!(
            "<li><a class=\"a-muc\" href=\"{}\"><img src=\"/api/loading/{}?v={}\" width=\"308\" height=\"560\" alt=\"\" loading=\"lazy\" decoding=\"async\"><b class=\"num {}\">{}{}</b><small>{}</small><span class=\"sr-only\">{} : {} de victoires pour {}</span></a>{lane}</li>",
            "<li><a class=\"a-muc\" href=\"{}\"><img src=\"/api/loading/{}?v={}\" width=\"308\" height=\"560\" alt=\"\" loading=\"lazy\" decoding=\"async\"><b class=\"num {}\">{}{}</b><small>{}</small><span class=\"sr-only\">{}: {} win rate for {}</span></a>{lane}</li>",
            mu_url(key, &o.key, role),
            esc(&o.img),
            super::DDV,
            if dlt >= 0.0 { "up" } else { "down" },
            if dlt >= 0.0 { "+" } else { "−" },
            pct(dlt.abs()),
            int(o.g),
            esc(&o.name),
            pct(o.wr),
            esc(name)
        )
    };
    let good: String = prey.iter().take(k).map(card).collect();
    let bad: String = counters.iter().take(k).map(card).collect();
    l!(
        "<section class=\"a-mus\" id=\"mu-cards\" aria-label=\"Matchups pour {}\"><header class=\"a-mus-h\">{}<b>Matchups pour {}</b></header><div class=\"a-mus-c\"><h3 class=\"up\">Bon contre</h3><ul>{good}</ul></div><a class=\"a-mus-all\" href=\"/champion/{}/counters\"><b aria-hidden=\"true\">+</b>Liste complète</a><div class=\"a-mus-c\"><h3 class=\"down\">Mauvais contre</h3><ul>{bad}</ul></div></section>",
        "<section class=\"a-mus\" id=\"mu-cards\" aria-label=\"{} matchups\"><header class=\"a-mus-h\">{}<b>{} matchups</b></header><div class=\"a-mus-c\"><h3 class=\"up\">Good against</h3><ul>{good}</ul></div><a class=\"a-mus-all\" href=\"/champion/{}/counters\"><b aria-hidden=\"true\">+</b>Full list</a><div class=\"a-mus-c\"><h3 class=\"down\">Bad against</h3><ul>{bad}</ul></div></section>",
        esc(name),
        role_svg(role),
        esc(name),
        esc(key)
    )
}
/// courbes des derniers jours (winrate, pickrate) : seulement avec au moins 3 photos sur au moins 2 jours
fn trend_charts(cx: &Ctx, name: &str) -> String {
    let t = &cx.trend;
    if t.len() < 3 || t.last().map(|x| x.0).unwrap_or(0) - t.first().map(|x| x.0).unwrap_or(0) < 2 * 86400 {
        return String::new();
    }
    let chart = |title: String, vals: Vec<f64>| -> String {
        let (lo, hi) = vals.iter().fold((f64::MAX, f64::MIN), |(a, b), v| (a.min(*v), b.max(*v)));
        let span = (hi - lo).max(0.5);
        let n = (vals.len() - 1).max(1) as f64;
        let pts: String = vals.iter().enumerate().map(|(i, v)| format!("{:.2},{:.2}", i as f64 * 100.0 / n, 90.0 - (v - lo) / span * 80.0)).collect::<Vec<_>>().join(" ");
        l!(
            "<figure class=\"a-trend\" role=\"img\" aria-label=\"{title} : de {} à {}\"><figcaption>{title}</figcaption><div class=\"a-trend-a\"><svg viewBox=\"0 0 100 100\" preserveAspectRatio=\"none\" aria-hidden=\"true\"><polyline points=\"{pts}\"/></svg><span class=\"a-trend-y hi\">{}</span><span class=\"a-trend-y lo\">{}</span></div></figure>",
            "<figure class=\"a-trend\" role=\"img\" aria-label=\"{title}: from {} to {}\"><figcaption>{title}</figcaption><div class=\"a-trend-a\"><svg viewBox=\"0 0 100 100\" preserveAspectRatio=\"none\" aria-hidden=\"true\"><polyline points=\"{pts}\"/></svg><span class=\"a-trend-y hi\">{}</span><span class=\"a-trend-y lo\">{}</span></div></figure>",
            pct(vals[0]),
            pct(*vals.last().unwrap_or(&0.0)),
            pct(hi),
            pct(lo)
        )
    };
    let wr: Vec<f64> = t.iter().map(|x| x.1).collect();
    let pr: Vec<f64> = t.iter().filter_map(|x| x.2).collect();
    let en = crate::i18n::en();
    let mut c = chart(if en { format!("{} win rate over the last few days", esc(name)) } else { format!("Winrate {} des derniers jours", de(name)) }, wr);
    if pr.len() == t.len() {
        c.push_str(&chart(if en { format!("{} pick rate over the last few days", esc(name)) } else { format!("Pickrate {} des derniers jours", de(name)) }, pr));
    }
    format!("<div class=\"a-trends\">{c}</div>")
}
/// liste de lignes a-rl sous un sous-titre ; rien si aucune ligne
fn rls(h: &str, rows: &[String]) -> String {
    if rows.is_empty() {
        return String::new();
    }
    let h = if h.is_empty() { String::new() } else { format!("<h3 class=\"a-sub\">{h}</h3>") };
    format!("{h}<ul class=\"a-rls\">{}</ul>", rows.concat())
}
/// tuile d'objet (objets finis, bottes) : icone, nom, part · winrate, parties
fn item_tile(x: &Value) -> String {
    format!(
        "<li class=\"a-it\" style=\"--pk:{:.1}\">{}<b>{}</b><small>{} · <span class=\"{}\">{}</span></small><small>{} {}</small></li>",
        f(&x["pick"]).clamp(0.0, 100.0),
        icon("item", &vid(&x["id"]), 48, ""),
        esc(s(&x["name"])),
        pct(f(&x["pick"])),
        wr_class(f(&x["wr"]), games_of(x)),
        pct(f(&x["wr"])),
        int(f(&x["g"])),
        t("parties", "games")
    )
}
fn h_pick() -> (&'static str, &'static str) {
    (t("Choisi", "Picked"), " class=\"n\"")
}
fn h_wr() -> (&'static str, &'static str) {
    (t("Victoires", "Win rate"), " class=\"n\"")
}
/// grille de montee des competences : 4 lignes (Q, W, E, R) x niveaux
fn level_grid(seq: &str) -> String {
    let lv: Vec<char> = seq.chars().collect();
    if lv.is_empty() {
        return String::new();
    }
    let head: String = (1..=lv.len()).map(|i| format!("<th scope=\"col\">{i}</th>")).collect();
    let rows: String = ['Q', 'W', 'E', 'R']
        .iter()
        .map(|k| {
            let cells: String = lv.iter().enumerate().map(|(i, c)| if c == k { format!("<td class=\"on{}\">{}</td>", if *k == 'R' { " r" } else { "" }, i + 1) } else { "<td></td>".into() }).collect();
            format!("<tr><th scope=\"row\"><kbd class=\"a-key\">{k}</kbd></th>{cells}</tr>")
        })
        .collect();
    format!("<div class=\"a-lvl\"><table class=\"a-grid\"><caption>{}</caption><thead><tr><td></td>{head}</tr></thead><tbody>{rows}</tbody></table></div>", t("Compétence montée à chaque niveau", "Skill leveled at each level"))
}
/// portrait de l'en-tete (64 px) et image du champion a droite de l'en-tete (grand ecran seulement)
fn head_pic(img: &str) -> String {
    format!("<span class=\"a-portrait\">{}</span>", icon("champion", img, 64, ""))
}
fn head_splash(img: &str) -> String {
    format!("<img class=\"a-splash-h\" src=\"/api/splash/{}?v={}\" width=\"640\" height=\"360\" alt=\"\" loading=\"lazy\" decoding=\"async\">", esc(img), super::DDV)
}
fn links(title: &str, l: &[String]) -> String {
    format!("<h2>{title}</h2><ul>{}</ul>", l.iter().map(|x| format!("<li>{x}</li>")).collect::<String>())
}
/// mots visibles de <main> (sans balises)
#[cfg_attr(not(test), allow(dead_code))]
pub(crate) fn words(m: &Meta) -> usize {
    count_words(&main_html(m))
}
/// mots de texte suivi : sans les tableaux ni le fil d'Ariane (regle d'indexation des pages de mode)
fn prose_words(m: &Meta) -> usize {
    let mut h = main_html(m);
    for (a, b) in [("<table", "</table>"), ("<nav", "</nav>"), ("<ul class=\"a-tiles\"", "</ul>"), ("<span class=\"a-tier", "</span>")] {
        while let Some(i) = h.find(a) {
            let j = h[i..].find(b).map(|j| i + j + b.len()).unwrap_or(h.len());
            h.replace_range(i..j, " ");
        }
    }
    count_words(&h)
}
fn count_words(h: &str) -> usize {
    let mut t = String::new();
    let mut tag = false;
    for c in h.chars() {
        match c {
            '<' => tag = true,
            '>' => {
                tag = false;
                t.push(' ')
            }
            _ if !tag => t.push(c),
            _ => {}
        }
    }
    t.split_whitespace().count()
}

// ---------------------------------------------------------------- textes : build (classe)

fn t_title(name: &str, rft: &str) -> String {
    fit(vec![l!("Build {name} {rft} : runes et objets | ATMapp", "{name} {rft} build: runes and items | ATMapp"), l!("Build {name} {rft} | ATMapp", "{name} {rft} build | ATMapp")], 60)
}
fn t_desc(name: &str, er: &str, wr: f64, g: f64, tier: &str, ks: &str, item: &str) -> String {
    let head = l!("{} de victoires pour {name} {er} sur {} parties classées, tier {tier}", "{name} {er}: {} win rate over {} ranked games, tier {tier}", pct(wr), int(g));
    let ks_it = match (ks.is_empty(), item.is_empty()) {
        (false, false) => l!(". {ks} en rune principale, {item} en premier objet.", ". {ks} keystone, {item} as first item."),
        (false, true) => l!(". {ks} en rune principale.", ". {ks} keystone."),
        _ => ".".into(),
    };
    fit(vec![format!("{head}{ks_it}"), format!("{head}.")], 155)
}
/// H1 de la fiche : le nom en grand, la suite plus legere sur la meme ligne (en-tete de la reference)
fn t_h1(name: &str, rf: &str) -> String {
    l!("<span class=\"a-h1n\">{}</span> <span class=\"a-h1s\">build {rf} : runes, objets et compétences</span>", "<span class=\"a-h1n\">{}</span> <span class=\"a-h1s\">{rf} build: runes, items and skills</span>", esc(name))
}
/// reponse courte : niveau du champion, runes, objets, sorts (2 a 4 phrases, la tournure suit les chiffres)
fn t_answer(name: &str, role: &str, sc: &str, e: &Value, ndet: f64, ks: &[Value], sec: Option<&Value>, path: Option<&Value>, core: &[String], spells: Option<String>, skill: Option<&Value>) -> String {
    let (n, er) = (esc(name), en_role(role));
    let (wr, g, t) = (f(&e["wr"]), int(f(&e["g"])), esc(s(&e["tier"])));
    let mut a = match wr {
        w if w >= 52.0 => l!("{n} gagne {} de ses parties {er}, sur {g} parties classées {sc} : tier {t}.", "{n} wins {} of {g} ranked games {er} {sc}: tier {t}.", pct(w)),
        w if w >= 50.0 => l!("Avec {} de victoires, {n} est tier {t} {er}, sur {g} parties classées {sc}.", "At a {} win rate, {n} is tier {t} {er}, over {g} ranked games {sc}.", pct(w)),
        w if w >= 48.0 => l!("Tier {t} {er}, {n} reste juste sous les 50 % : {} de victoires sur {g} parties classées {sc}.", "Tier {t} {er}, {n} sits just under 50%: {} win rate over {g} ranked games {sc}.", pct(w)),
        w => l!("{n} peine {er} : {} de victoires sur {g} parties classées {sc}, tier {t}.", "{n} struggles {er}: {} win rate over {g} ranked games {sc}, tier {t}.", pct(w)),
    };
    if let Some(k) = ks.first() {
        let sec = sec.map(|x| l!(", avec {} en arbre secondaire", ", with {} as secondary tree", esc(s(&x["name"])))).unwrap_or_default();
        let base = int(ndet);
        match ks.get(1) {
            Some(k2) if f(&k["pick"]) < 70.0 => a.push_str(&l!(
                " Sur les {base} parties dont nous avons le détail des runes, deux runes se partagent le poste : {} (choisie dans {} des parties, {} de victoires) et {} (choisie dans {}){sec}.",
                " Across the {base} games with full rune data, two keystones split the role: {} (picked in {} of games, {} win rate) and {} (picked in {}){sec}.",
                esc(s(&k["name"])),
                pct(f(&k["pick"])),
                pct(f(&k["wr"])),
                esc(s(&k2["name"])),
                pct(f(&k2["pick"]))
            )),
            _ => a.push_str(&l!(
                " La rune {} est prise dans {} des {base} parties dont nous avons le détail des runes ({} de victoires){sec}.",
                " {} is taken in {} of the {base} games with full rune data ({} win rate){sec}.",
                esc(s(&k["name"])),
                pct(f(&k["pick"])),
                pct(f(&k["wr"]))
            )),
        }
    }
    match path {
        Some(pa) => {
            let it: Vec<String> = arr(&pa["items"]).iter().map(|x| esc(s(&x["name"]))).collect();
            if it.len() == 3 {
                a.push_str(&l!(
                    " Le chemin d'objets le plus joué est {}, {} puis {} ({} de victoires sur {} parties).",
                    " The most played item path is {}, {}, then {} ({} win rate over {} games).",
                    it[0],
                    it[1],
                    it[2],
                    pct(f(&pa["wr"])),
                    int(f(&pa["g"]))
                ));
            }
        }
        None if !core.is_empty() => a.push_str(&l!(" Objets les plus construits : {}.", " Most built items: {}.", core.join(", "))),
        None => {}
    }
    match (spells, skill) {
        (Some(sp), Some(sk)) => a.push_str(&l!(" Sorts : {sp} ; compétences montées {}.", " Spells: {sp}; skill order {}.", order(s(&sk["order"])))),
        (Some(sp), None) => a.push_str(&l!(" Sorts : {sp}.", " Spells: {sp}.")),
        _ => {}
    }
    a
}
fn h_runes(name: &str, role: &str) -> String {
    if crate::i18n::en() {
        return format!("{} runes {}", esc(name), en_role(role));
    }
    format!("Runes {} {}", de(name), en_role(role))
}
/// paragraphe sous « Runes » : d'ou viennent les chiffres, puis la seconde rune comparee a la premiere
/// (les chiffres de la premiere sont deja dans la reponse et le tableau)
fn t_keystone(name: &str, role: &str, ndet: f64, k: &Value, k2: Option<&Value>) -> String {
    let en = crate::i18n::en();
    let mut p = if en {
        format!("<p>These runes come from the {} {} games {} with full rune data, sorted from most to least picked.", int(ndet), esc(name), en_role(role))
    } else {
        format!("<p>Ces runes viennent des {} parties {} {} dont nous avons le détail, classées de la plus choisie à la moins choisie.", int(ndet), de(name), en_role(role))
    };
    if let Some(x) = k2 {
        let d = diff(f(&x["wr"]), f(&k["wr"]));
        if d.abs() >= 1.0 {
            p.push_str(&if en {
                format!(" {} has a win rate {} {} than {}, over {} games.", esc(s(&x["name"])), points(d), if d > 0.0 { "higher" } else { "lower" }, esc(s(&k["name"])), int(f(&x["g"])))
            } else {
                format!(" {} gagne {} de {} {}, sur {} parties.", esc(s(&x["name"])), points(d), if d > 0.0 { "plus" } else { "moins" }, que(s(&k["name"])), int(f(&x["g"])))
            });
        }
    }
    p.push_str("</p>");
    p
}
fn h_pages() -> &'static str {
    t("Pages de runes complètes", "Full rune pages")
}
/// une page de runes complete : `vis` = les icones (rune cle, trois runes, arbre secondaire et ses deux runes)
fn t_page_row(vis: &str, names: &[String], shards: &[&str], pick: f64, wr: f64, g: f64) -> String {
    let sh = if shards.is_empty() { String::new() } else { format!("<p class=\"a-shards\"><span class=\"sr-only\">{}</span>{}</p>", t("Fragments : ", "Shards: "), shards.iter().map(|x| format!("<span class=\"a-chip\">{x}</span>")).collect::<String>()) };
    l!("<li>{vis}{sh}<p>{}. Jouée dans {} des pages, {} de victoires sur {} parties.</p></li>", "<li>{vis}{sh}<p>{}. Played in {} of pages, {} win rate over {} games.</p></li>", names.join(", "), pct(pick), pct(wr), int(g))
}
/// icones d'une page de runes : rune cle (40), trois runes de l'arbre principal (28), arbre secondaire (20) et ses deux runes (28)
fn rune_vis(pg: &Value) -> String {
    let p: Vec<String> = arr(&pg["perks"]).iter().filter_map(|x| x.as_i64()).map(|x| x.to_string()).collect();
    if p.len() < 6 {
        return String::new();
    }
    let n = |i: usize| s(&pg["names"][i]).to_string();
    let minor = |r: std::ops::Range<usize>| r.map(|i| icon("rune", &p[i], 28, &n(i))).collect::<String>();
    let tree = |k: &str| pg[k].as_i64().map(|x| icon("rune", &x.to_string(), 20, "")).unwrap_or_default();
    format!(
        "<div class=\"a-runes\" aria-hidden=\"true\"><span class=\"a-rtree\">{}{}{}</span><span class=\"a-rtree\">{}{}</span></div>",
        tree("primary"),
        icon("rune", &p[0], 40, &n(0)),
        minor(1..4),
        tree("sub"),
        minor(4..6)
    )
}
fn h_items(name: &str) -> String {
    if crate::i18n::en() {
        return format!("{} items: starting items, build order, boots", esc(name));
    }
    format!("Objets {} : départ, ordre d'achat, bottes", de(name))
}
fn t_items_base(ndet: f64, nstart: f64, npaths: f64) -> String {
    let mut p = l!("<p>Objets finis et bottes relevés sur les {} parties dont nous avons le détail des objets.", "<p>Completed items and boots from the {} games with full item data.", int(ndet));
    if nstart >= 10.0 {
        p.push_str(&l!(" Les départs viennent des {} parties dont nous avons la chronologie", " Starting items come from the {} games with a timeline", int(nstart)));
        if npaths >= 10.0 {
            p.push_str(&l!(", l'ordre d'achat des {} où trois objets finis ont été achetés", ", build order from the {} where three completed items were bought", int(npaths)));
        }
        p.push('.');
    }
    p.push_str("</p>");
    p
}
fn h_start() -> &'static str {
    t("Objets de départ", "Starting items")
}
fn h_paths() -> &'static str {
    t("Ordre d'achat des trois premiers objets", "Build order of the first three items")
}
fn h_core() -> &'static str {
    t("Objets finis les plus construits", "Most built completed items")
}
fn h_boots() -> &'static str {
    t("Bottes", "Boots")
}
fn t_skills_base(ndet: f64, nsk: f64) -> String {
    l!("<p>Sorts d'invocateur relevés sur {} parties, ordre des compétences sur {} parties.</p>", "<p>Summoner spells from {} games, skill order from {} games.</p>", int(ndet), int(nsk))
}
fn t_levels(pick: f64, wr: f64, g: f64, seq: &[String]) -> String {
    l!(
        "<p>Montée niveau par niveau la plus fréquente ({} des {} parties relevées, {} de victoires) : {}.</p>",
        "<p>Most common level-by-level order ({} of the {} games recorded, {} win rate): {}.</p>",
        pct(pick),
        int(g),
        pct(wr),
        seq.join(", ")
    )
}
fn h_ranks(name: &str) -> String {
    if crate::i18n::en() {
        return format!("{} win rate by rank", esc(name));
    }
    format!("Le winrate {} selon le rang", de(name))
}
fn t_ranks(name: &str, low: f64, high: f64) -> String {
    let n = esc(name);
    let d = diff(high, low);
    if d >= 1.5 {
        l!(
            "<p>{n} gagne plus à haut niveau : {} de victoires de Fer à Or, {} en Diamant et au-dessus ({} de plus).</p>",
            "<p>{n} does better at higher ranks: {} win rate from Iron to Gold, {} in Diamond and above ({} higher).</p>",
            pct(low),
            pct(high),
            points(d)
        )
    } else if d <= -1.5 {
        l!(
            "<p>Les rangs bas réussissent mieux à {n} : {} de victoires de Fer à Or, {} en Diamant et au-dessus ({} de moins).</p>",
            "<p>Lower ranks get more out of {n}: {} win rate from Iron to Gold, {} in Diamond and above ({} lower).</p>",
            pct(low),
            pct(high),
            points(d)
        )
    } else {
        l!(
            "<p>Le rang change peu de chose pour {n} : {} de victoires de Fer à Or, {} en Diamant et au-dessus.</p>",
            "<p>Rank barely matters for {n}: {} win rate from Iron to Gold, {} in Diamond and above.</p>",
            pct(low),
            pct(high)
        )
    }
}
fn h_mu(name: &str) -> String {
    l!("Matchups : contre qui {} gagne ou perd sa voie", "Matchups: who {} wins or loses lane against", esc(name))
}
fn t_mu_intro(key: &str, name: &str, g10: Option<f64>, mixed: bool) -> String {
    let n = esc(name);
    let en = crate::i18n::en();
    let mut p = String::from("<p>");
    if let Some(g) = g10 {
        p.push_str(&match g {
            g if g >= 50.0 => l!("{n} sort de la 10e minute avec {} d'avance en moyenne sur son adversaire de voie. ", "At 10 minutes, {n} is {} ahead of the lane opponent on average. ", pieces(g)),
            g if g <= -50.0 => l!("À 10 minutes, {n} a en moyenne {} de retard sur son adversaire de voie. ", "At 10 minutes, {n} is {} behind the lane opponent on average. ", pieces(g)),
            g if en => format!("At 10 minutes, the gold gap between {n} and the lane opponent is within {}. ", pieces(g)),
            g => format!("À 10 minutes, l'écart d'or {} avec son adversaire de voie tient en {}. ", de(name), pieces(g)),
        });
    }
    if mixed {
        p.push_str(&l!("Les face-à-face ci-dessous comptent toutes ses voies. ", "The matchups below cover every lane {n} plays. "));
    }
    p.push_str(&if en {
        format!(
            "The tables below list the opponents {n} beats most and least often, ranked by the lower bound of the 95% confidence interval: a rarely played matchup can't jump ahead of a well-measured one. Every other matchup is on the <a href=\"/champion/{}/counters\">{n} counters</a> page.</p>",
            esc(key)
        )
    } else {
        format!(
            "Les tableaux ci-dessous donnent les adversaires contre qui {n} gagne le plus et le moins souvent, classés par la borne basse de l'intervalle de confiance à 95 % : un duel peu joué ne passe pas devant un duel bien mesuré. Tous les autres sont sur la page <a href=\"/champion/{}/counters\">counters {}</a>.</p>",
            esc(key),
            de(name)
        )
    });
    p
}
fn h_roles(name: &str) -> String {
    l!("{} aux autres postes", "{} in other roles", esc(name))
}
fn h_modes(name: &str) -> String {
    l!("{} en ARAM et en Arena", "{} in ARAM and Arena", esc(name))
}

// ---------------------------------------------------------------- textes : counters

fn c_title(name: &str, rft: &str, role: &str) -> String {
    if crate::i18n::en() {
        let w = if role == "JUNGLE" { "in the jungle" } else { "in lane" };
        return fit(
            vec![
                format!("{name} {rft} counters: who beats {name} {w}? | ATMapp"),
                format!("{name} {rft} counters: who beats {name}? | ATMapp"),
                format!("{name} {rft} counters | ATMapp"),
                format!("{name} counters | ATMapp"),
            ],
            60,
        );
    }
    let w = if role == "JUNGLE" { "en jungle" } else { "en voie" };
    fit(
        vec![
            format!("Counter {name} {rft} : qui bat {name} {w} ? | ATMapp"),
            format!("Counter {name} {rft} : qui bat {name} ? | ATMapp"),
            format!("Counter {name} {rft} | ATMapp"),
            format!("Counter {name} | ATMapp"),
        ],
        60,
    )
}
fn c_desc(name: &str, role: &str, e: &Value, named: &[&Opp], window: Option<&(String, f64, f64)>) -> String {
    let er = en_role(role);
    let fit = |c: Vec<String>, max: usize| fit(c.into_iter().map(|x| jg(x, role)).collect(), max);
    let tail = window.map(|w| l!(" Échange à chercher aux niveaux {}.", " Look for trades at levels {}.", band(&w.0))).unwrap_or_default();
    let Some(c1) = named.first() else {
        return fit(
            vec![
                l!(
                    "{name} {er} : {} de victoires sur {} parties classées. Adversaires de voie classés par borne basse, avec parties et or à 10 min.{tail}",
                    "{name} {er}: {} win rate over {} ranked games. Lane opponents ranked by lower bound, with games and gold at 10 min.{tail}",
                    pct(f(&e["wr"])),
                    int(f(&e["g"]))
                ),
                l!(
                    "{name} {er} : {} de victoires sur {} parties classées. Adversaires de voie classés par borne basse.",
                    "{name} {er}: {} win rate over {} ranked games. Lane opponents ranked by lower bound.",
                    pct(f(&e["wr"])),
                    int(f(&e["g"]))
                ),
            ],
            155,
        );
    };
    let head = l!("{0} de victoires pour {1} contre {name} {er} sur {2} parties de voie", "{1} wins {0} against {name} {er} over {2} lane games", pct(100.0 - c1.wr), c1.name, int(c1.g));
    let rest = if named.len() >= 3 { l!(". {} et {} suivent", ". {} and {} come next", named[1].name, named[2].name) } else { String::new() };
    // sans fenetre d'echange ni 2e et 3e counters, la description tomberait sous 70 caracteres : ce que la page montre en plus
    let tail = if tail.is_empty() { l!(" Or à 10 min de chaque adversaire et comment jouer contre {name}.", " Gold at 10 min for each opponent and how to play against {name}.") } else { tail };
    fit(vec![format!("{head}{rest}.{tail}"), format!("{head}{rest}."), format!("{head}.")], 155)
}
fn c_h1(name: &str, role: &str) -> String {
    l!("Counter {} {} : qui gagne contre {} et comment", "{} counters {}: who beats {} and how", esc(name), en_role(role), esc(name))
}
fn c_answer(name: &str, role: &str, sc: &str, e: &Value, named: &[&Opp], counters: &[&Opp], prey: Option<&Opp>, window: Option<&(String, f64, f64)>) -> String {
    let (n, er) = (esc(name), en_role(role));
    let mut a = if let Some(c1) = named.first() {
        let x1 = 100.0 - c1.wr;
        let mut a = match x1 {
            x if x >= 55.0 => l!(
                "Contre {n} {er}, {} est le counter le plus net sur un gros échantillon : {} de victoires sur {} parties de voie {sc}",
                "Against {n} {er}, {} is the clearest counter on a large sample: {} win rate over {} lane games {sc}",
                esc(&c1.name),
                pct(x),
                int(c1.g)
            ),
            x if x >= 52.0 => l!("Contre {n} {er}, {} gagne {} des {} parties de voie {sc}", "Against {n} {er}, {} wins {} of {} lane games {sc}", esc(&c1.name), pct(x), int(c1.g)),
            x => l!(
                "{n} a peu de vrais counters {er} : parmi les duels à plus de {} parties, {} gagne {} des {} parties de voie {sc}",
                "{n} has few real counters {er}: among matchups with more than {} games, {} wins {} of {} lane games {sc}",
                int(NAME_MIN),
                esc(&c1.name),
                pct(x),
                int(c1.g)
            ),
        };
        match c1.g10.map(|g| -g) {
            Some(g) if g >= 1.0 => a.push_str(&l!(", avec {} d'avance à 10 minutes.", ", with a {} lead at 10 minutes.", pieces(g))),
            Some(g) if g <= -1.0 => a.push_str(&l!(", malgré {} de retard à 10 minutes.", ", despite being {} behind at 10 minutes.", pieces(g))),
            _ => a.push('.'),
        }
        if named.len() >= 3 {
            a.push_str(&l!(
                " Suivent {} ({} de victoires sur {} parties) et {} ({} sur {} parties).",
                " Next come {} ({} win rate over {} games) and {} ({} over {} games).",
                esc(&named[1].name),
                pct(100.0 - named[1].wr),
                int(named[1].g),
                esc(&named[2].name),
                pct(100.0 - named[2].wr),
                int(named[2].g)
            ));
        }
        a
    } else if let Some(c1) = counters.first() {
        l!(
            "Aucun adversaire affronté plus de {} fois en voie ne bat {n} {er} ({sc}). Sur des échantillons plus petits, {} gagne {} de ses {} parties de voie contre {n}.",
            "No opponent faced more than {} times in lane beats {n} {er} ({sc}). On smaller samples, {} wins {} of {} lane games against {n}.",
            int(NAME_MIN),
            esc(&c1.name),
            pct(100.0 - c1.wr),
            int(c1.g)
        )
    } else {
        l!(
            "Aucun adversaire de voie à plus de {} parties ne bat {n} {er} ({sc}) : {n} gagne {} de ses {} parties classées.",
            "No lane opponent with more than {} games beats {n} {er} ({sc}): {n} wins {} of {} ranked games.",
            int(MU_ROW_MIN),
            pct(f(&e["wr"])),
            int(f(&e["g"]))
        )
    };
    if let Some(w) = window {
        a.push_str(&l!(
            " Le moment de chercher l'échange : niveaux {}, où {n} ne prend que {} des kills ({} duels).",
            " The time to look for trades: levels {}, where {n} only gets {} of the kills ({} duels).",
            band(&w.0),
            pct(w.1),
            int(w.2)
        ));
    }
    if let Some(o) = prey {
        a.push_str(&l!(
            " À éviter face à {n} : {0}, qui perd {1} de ses {2} parties de voie contre {n}.",
            " Don't pick {0} into {n}: {0} loses {1} of {2} lane games against {n}.",
            esc(&o.name),
            pct(o.wr),
            int(o.g)
        ));
    }
    a
}
fn ch_counters(name: &str, role: &str) -> String {
    l!("Les champions qui battent {} {}", "Champions that beat {} {}", esc(name), en_role(role))
}
fn ch_prey(name: &str) -> String {
    if crate::i18n::en() {
        return format!("Opponents {} dominates", esc(name));
    }
    format!("Les adversaires {} domine", que(name))
}
fn ch_howto(name: &str) -> String {
    l!("Comment jouer contre {}", "How to play against {}", esc(name))
}
fn c_howto_intro(name: &str, g: f64) -> String {
    l!(
        "<p>Ce qui suit vient de {} parties de voie contre {}, face à un adversaire identifié. Un duel compte un kill entre les deux joueurs de la voie, des niveaux 1 à 10.</p>",
        "<p>What follows comes from {} lane games against {} with a known opponent. A duel counts a kill between the two lane players, from level 1 to 10.</p>",
        int(g),
        esc(name)
    )
}
fn c_rule_duel_weak(name: &str, lab: &str, wr: f64, n: f64) -> String {
    l!("Cherchez l'échange aux niveaux {} : {} n'y gagne que {} de ses duels ({} duels).", "Look for trades at levels {}: {} only wins {} of duels there ({} duels).", band(lab), esc(name), pct(wr), int(n))
}
fn c_rule_duel_strong(name: &str, lab: &str, wr: f64, n: f64) -> String {
    if crate::i18n::en() {
        return format!("Avoid fighting at levels {}: that's {} best window, with {} of duels won ({} duels).", band(lab), poss(name), pct(wr), int(n));
    }
    format!("Évitez le combat aux niveaux {} : c'est la meilleure fenêtre {}, avec {} de duels gagnés ({} duels).", band(lab), de(name), pct(wr), int(n))
}
fn c_rule_gold(name: &str, g10: f64, g15: Option<f64>) -> String {
    let n = esc(name);
    let at15 = g15.map(|x| l!(", {} à 15 minutes", ", {} at 15 minutes", gold(x))).unwrap_or_default();
    if g10 >= 0.0 {
        l!("{n} prend de l'avance tôt : {} pièces d'or en moyenne sur son adversaire de voie à 10 minutes{at15}.", "{n} gets ahead early: {} gold on average over the lane opponent at 10 minutes{at15}.", gold(g10))
    } else {
        l!(
            "{n} part derrière : {} pièces d'or en moyenne à 10 minutes face à son adversaire de voie{at15}. C'est la fenêtre pour punir {n}.",
            "{n} starts behind: {} gold on average at 10 minutes against the lane opponent{at15}. That's the window to punish {n}.",
            gold(g10)
        )
    }
}
fn c_rule_fb(name: &str, fb: f64) -> String {
    if fb >= 50.0 {
        l!("{} fait le premier kill de la voie dans {} des parties.", "{} gets the first kill in lane in {} of games.", esc(name), pct(fb))
    } else {
        l!("{} ne fait le premier kill de la voie que dans {} des parties.", "{} only gets the first kill in lane in {} of games.", esc(name), pct(fb))
    }
}
fn ch_items(name: &str) -> String {
    l!("Objets les plus construits contre {}", "Most built items against {}", esc(name))
}
fn ch_self(name: &str) -> String {
    l!("Si vous jouez {}", "If you play {}", esc(name))
}
fn c_self(key: &str, name: &str, role: &str, wr: f64, g: f64, worst: Option<&Opp>) -> String {
    let n = esc(name);
    let mut p = l!("<p>{n} gagne {} de ses {} parties classées {}. ", "<p>{n} wins {} of {} ranked games {}. ", pct(wr), int(g), en_role(role));
    if let Some(o) = worst {
        p.push_str(&l!("Bannir {} évite le matchup le plus dur parmi ceux joués plus de {} fois. ", "Banning {} removes the hardest matchup among those played more than {} times. ", esc(&o.name), int(NAME_MIN)));
    }
    p.push_str(&l!("Runes, objets et ordre des compétences : <a href=\"/champion/{}\">build {n}</a>.</p>", "Runes, items and skill order: <a href=\"/champion/{}\">{n} build</a>.</p>", esc(key)));
    p
}

// ---------------------------------------------------------------- textes : ARAM, Arena, Mayhem

fn m_title(name: &str, mode: &str, mf: &str) -> String {
    let what = if mode == "arena" { t("augments et objets", "augments and items") } else { t("objets et winrate", "items and win rate") };
    fit(vec![l!("Build {name} {mf} : {what} | ATMapp", "{name} {mf} build: {what} | ATMapp"), l!("Build {name} {mf} | ATMapp", "{name} {mf} build | ATMapp")], 60)
}
fn m_desc(name: &str, mode: &str, mf: &str, e: &Value, top: &[String]) -> String {
    let head = if mode == "arena" {
        l!("{name} apparaît dans {} des parties d'Arena relevées ({} parties)", "{name} shows up in {} of recorded Arena games ({} games)", pct(f(&e["pr"])), int(f(&e["g"])))
    } else {
        l!("{} de victoires pour {name} en {mf} sur {} parties", "{name} has a {} win rate in {mf} over {} games", pct(f(&e["wr"])), int(f(&e["g"])))
    };
    let tail = if mode == "arena" { t("Augments et objets les plus choisis.", "Most picked augments and items.") } else { t("Objets les plus construits et leur winrate.", "Most built items and their win rate.") };
    match top.first() {
        Some(it) => fit(vec![l!("{head}. {it} en tête des objets, hors bottes. {tail}", "{head}. {it} is the top item, boots aside. {tail}"), format!("{head}. {tail}")], 155),
        None => fit(vec![format!("{head}. {tail}")], 155),
    }
}
fn m_h1(name: &str, mf: &str) -> String {
    l!("Build {} en {mf}", "{} {mf} build", esc(name))
}
fn m_answer(name: &str, mode: &str, mf: &str, e: &Value, top: &[String], aug: &[String], pos: Option<(usize, usize)>, ranked: Option<(f64, &str)>) -> String {
    let (n, g) = (esc(name), int(f(&e["g"])));
    let rank = pos.map(|(i, tot)| l!("{}e sur {tot} champions", "#{} of {tot} champions", i + 1)).unwrap_or_default();
    let mut a = if mode == "arena" {
        l!("En Arena, {n} apparaît dans {} des parties relevées ({g} parties).", "In Arena, {n} shows up in {} of recorded games ({g} games).", pct(f(&e["pr"])))
    } else {
        match f(&e["wr"]) {
            w if w >= 53.0 => l!("{n} fait partie des champions qui gagnent le plus en {mf} : {} de victoires sur {g} parties, {rank}.", "{n} is one of the highest win rate champions in {mf}: {} over {g} games, {rank}.", pct(w)),
            w if w >= 50.0 => l!("En {mf}, {n} gagne {} de ses {g} parties et se classe {rank}.", "In {mf}, {n} wins {} of {g} games and ranks {rank}.", pct(w)),
            w if crate::i18n::en() => format!("{n} wins less than half of {mf} games: {} over {g} games, {rank}.", pct(w)),
            w => format!("{n} gagne moins d'une partie {} sur deux : {} sur {g} parties, {rank}.", de(mf), pct(w)),
        }
    };
    if !aug.is_empty() {
        a.push_str(&l!(" Augments les plus choisis : {}.", " Most picked augments: {}.", aug.join(", ")));
    }
    if !top.is_empty() {
        a.push_str(&l!(" Objets les plus construits, hors bottes : {}.", " Most built items, boots aside: {}.", top.join(", ")));
    }
    if let (Some((wr, role)), false) = (ranked, mode == "arena") {
        let d = diff(f(&e["wr"]), wr);
        if d.abs() >= 0.5 {
            a.push_str(&l!(
                " C'est {} de {} qu'en classé {}, où {n} est à {}.",
                " That's {} {} than ranked games {}, where {n} sits at {}.",
                points(d),
                if d > 0.0 { t("plus", "higher") } else { t("moins", "lower") },
                en_role(role),
                pct(wr)
            ));
        } else {
            a.push_str(&l!(" Presque le même taux qu'en classé {} ({}).", " Almost the same rate as ranked games {} ({}).", en_role(role), pct(wr)));
        }
    }
    a
}
fn mh_items(name: &str, mf: &str) -> String {
    if crate::i18n::en() {
        return format!("{} items in {mf}", esc(name));
    }
    format!("Objets {} en {mf}", de(name))
}
fn mh_augs(name: &str) -> String {
    l!("Augments les plus choisis sur {}", "Most picked augments on {}", esc(name))
}
fn m_items_best(name: &str, item: &str, wr: f64, g: f64) -> String {
    l!("<p>Parmi ces objets, {} donne le meilleur taux de victoire à {} : {} sur {} parties.</p>", "<p>Of these items, {} gives {} the best win rate: {} over {} games.</p>", esc(item), esc(name), pct(wr), int(g))
}
fn m_no_wr() -> &'static str {
    t(
        "<p>Riot interdit de publier le taux de victoire, la place ou le classement tirés des augments et des objets d'Arena : la page donne leur fréquence.</p>",
        "<p>Riot doesn't allow publishing win rate, placement or rankings drawn from Arena augments and items, so this page shows how often they're picked.</p>",
    )
}
fn mh_ranked(name: &str) -> String {
    l!("{} en partie classée", "{} in ranked", esc(name))
}
fn mh_tier(name: &str, mf: &str) -> String {
    if crate::i18n::en() {
        return format!("Where {} ranks in the {mf} tier list", esc(name));
    }
    format!("Place {} dans la tier list {mf}", de(name))
}

// ---------------------------------------------------------------- donnees : voie (face-a-face)

#[derive(Clone, Default)]
struct Opp {
    key: String,
    /// identifiant Data Dragon du portrait
    img: String,
    name: String,
    /// parties de voie (source unique : tier::pair_at, les memes que sur la page du matchup)
    g: f64,
    /// victoires du champion de la page contre cet adversaire
    wr: f64,
    /// borne basse (95 %) du winrate du champion de la page / de l'adversaire
    lb: f64,
    lbf: f64,
    /// winrate habituel de l'adversaire
    base: f64,
    /// ecart d'or du champion de la page a 10 min
    g10: Option<f64>,
}
impl Opp {
    fn new(key: &str, name: &str, g: f64, w: f64, base: f64, g10: Option<f64>) -> Self {
        let r1 = |x: f64| (x * 10.0).round() / 10.0;
        Opp { key: key.into(), img: key.into(), name: name.into(), g, wr: if g > 0.0 { r1(w * 100.0 / g) } else { 0.0 }, lb: wilson_lb(w, g), lbf: wilson_lb(g - w, g), base, g10 }
    }
}
#[derive(Default)]
struct Lane {
    opps: Vec<Opp>,
    /// ecart d'or a 10 et 15 min : (somme ponderee, parties)
    gold: [(f64, f64); 2],
    /// duels par tranche de niveaux : (tranche, gagnes, perdus)
    duels: Vec<(String, f64, f64)>,
    /// premier kill de la voie : (kills, parties)
    fb: (f64, f64),
    /// objets construits par l'adversaire : (nom, parties, victoires de l'adversaire, identifiant de l'icone)
    items: Vec<(String, f64, f64, String)>,
}
impl Lane {
    fn g(&self) -> f64 {
        self.opps.iter().map(|o| o.g).sum()
    }
    fn gold_at(&self, i: usize) -> Option<f64> {
        (self.gold[i].1 >= 100.0).then(|| self.gold[i].0 / self.gold[i].1)
    }
    /// adversaires qui battent le champion (tableau : au moins MU_ROW_MIN parties), du plus sur au moins sur
    fn counters(&self) -> Vec<&Opp> {
        let mut v: Vec<&Opp> = self.opps.iter().filter(|o| o.g >= MU_ROW_MIN && o.wr < 50.0).collect();
        v.sort_by(|a, b| b.lbf.total_cmp(&a.lbf));
        v
    }
    /// adversaires que le champion bat, du plus sur au moins sur
    fn prey(&self) -> Vec<&Opp> {
        let mut v: Vec<&Opp> = self.opps.iter().filter(|o| o.g >= MU_ROW_MIN && o.wr > 50.0).collect();
        v.sort_by(|a, b| b.lb.total_cmp(&a.lb));
        v
    }
    /// tranches de niveaux de la phase de voie assez fournies : (tranche, part des kills du champion, duels)
    fn lane_bands(&self) -> Vec<(String, f64, f64)> {
        self.duels.iter().filter(|x| LANE_BANDS.contains(&x.0.as_str()) && x.1 + x.2 >= DUEL_RULE_MIN).map(|x| (x.0.clone(), x.1 / (x.1 + x.2) * 100.0, x.1 + x.2)).collect()
    }
    /// tranche ou le champion perd nettement ses duels (part <= 45 %)
    fn weak_band(&self) -> Option<(String, f64, f64)> {
        self.lane_bands().into_iter().filter(|x| x.1 <= 45.0).min_by(|a, b| a.1.total_cmp(&b.1))
    }
    /// tranche ou le champion gagne nettement ses duels (part >= 55 %)
    fn strong_band(&self) -> Option<(String, f64, f64)> {
        self.lane_bands().into_iter().filter(|x| x.1 >= 55.0).max_by(|a, b| a.1.total_cmp(&b.1))
    }
}
/// seulement ceux qu'on peut nommer (assez de parties)
fn named<'a>(v: &[&'a Opp]) -> Vec<&'a Opp> {
    v.iter().filter(|o| o.g >= NAME_MIN).copied().collect()
}

/// tous les face-a-face de voie du champion a ce poste (parties classees de la vue par defaut)
fn lane(app: &App, key: &str, role: &str) -> Lane {
    let tl = app.tier.tierlist("ranked", None, &app.dd);
    // adversaires classes a ce poste seulement (pas un Thresh support face a un Yasuo joue en bot)
    let mut keys: Vec<&str> = arr(&tl["champs"]).iter().filter(|c| role.is_empty() || s(&c["role"]) == role).map(|c| s(&c["key"])).collect();
    keys.sort_unstable();
    keys.dedup();
    let r = (!role.is_empty()).then_some(role);
    let mut l = Lane::default();
    let mut items: HashMap<String, (f64, f64, String)> = HashMap::new();
    for o in keys.into_iter().filter(|o| !o.eq_ignore_ascii_case(key)) {
        let m = app.tier.matchup2_at(key, o, r, None, None, &app.dd);
        let g = f(&m["g"]);
        if g <= 0.0 {
            continue;
        }
        let me = &m["me"];
        let at = |min: i64| arr(&me["phase"]).iter().find(|p| p["min"].as_i64() == Some(min)).map(|p| (f(&p["gold"]), f(&p["n"])));
        for (i, mk) in [10, 15].into_iter().enumerate() {
            if let Some((gd, n)) = at(mk) {
                l.gold[i].0 += gd * n;
                l.gold[i].1 += n;
            }
        }
        for (i, d) in arr(&me["duels"]).iter().enumerate() {
            if l.duels.len() <= i {
                l.duels.push((s(&d["lv"]).to_string(), 0.0, 0.0));
            }
            l.duels[i].1 += f(&d["w"]);
            l.duels[i].2 += f(&d["l"]);
        }
        if !me["fb"].is_null() {
            l.fb.0 += f(&me["fb"]) * f(&me["fbn"]) / 100.0;
            l.fb.1 += f(&me["fbn"]);
        }
        for it in arr(&m["him"]["items"]).iter().filter(|x| x["boots"] != true) {
            let e = items.entry(s(&it["name"]).to_string()).or_default();
            e.0 += f(&it["g"]);
            e.1 += f(&it["g"]) * f(&it["wr"]) / 100.0;
            e.2 = vid(&it["id"]);
        }
        let mut o = Opp::new(s(&m["b"]), s(&m["nameB"]), g, f(&m["w"]), f(&m["wrB"]), at(10).filter(|x| x.1 >= 30.0).map(|x| x.0));
        o.img = app.dd.champ_by_id(s(&m["b"])).id;
        l.opps.push(o);
    }
    l.items = items.into_iter().filter(|(n, _)| !n.is_empty()).map(|(n, (g, w, id))| (n, g, w, id)).collect();
    l.items.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap_or(std::cmp::Ordering::Equal));
    l
}

/// groupes de rangs (cle de la tier list, libelle francais, libelle anglais) ; le cache garde la cle, le libelle se
/// choisit au rendu (le cache est construit hors de la requete, sans langue)
const RANKS: [(&str, &str, &str); 7] = [
    ("fer-bronze", "Fer et Bronze", "Iron and Bronze"),
    ("argent", "Argent", "Silver"),
    ("or", "Or", "Gold"),
    ("platine", "Platine", "Platinum"),
    ("emeraude", "Émeraude", "Emerald"),
    ("diamant", "Diamant", "Diamond"),
    ("master", "Maître et plus", "Master and above"),
];
fn rank_label(slug: &str) -> &'static str {
    RANKS.iter().find(|x| x.0 == slug).map(|x| t(x.1, x.2)).unwrap_or("")
}

/// Ce que la page build lit en dehors des donnees du champion
#[derive(Default)]
struct Ctx {
    lane: Lane,
    /// (cle du groupe de rangs dans RANKS, winrate, parties)
    ranks: Vec<(&'static str, f64, f64)>,
    /// ARAM : (winrate, parties)
    aram: Option<(f64, f64)>,
    /// Arena : (taux de selection, parties) ; regle Riot : pas de resultat
    arena: Option<(f64, f64)>,
    /// build des one-tricks et Challengers (tier::otp()["build"]), noms des objets des departs et ordres ajoutes
    otp: Value,
    /// classement des one-tricks (tier::otp()["players"], sans les joueurs venus des videos) et leurs dernieres
    /// parties (["games"], noms des objets et des runes ajoutes pour les bulles)
    otp_players: Vec<Value>,
    otp_games: Vec<Value>,
    n_otp: f64,
    /// videos de Challengers sur le champion : nombre seulement (le bloc est rendu par le script, jamais ici :
    /// pas de nom de createur ni de chaine dans le texte lu par les moteurs)
    n_videos: usize,
    /// identifiant Data Dragon du champion (cle des videos)
    champ_id: String,
    /// competences (passif, Q, W, E, R) : touche, sorte d'image, fichier, nom
    abil: Vec<(String, String, String, String)>,
    /// rang du champion dans son poste (tier list par defaut) : (place, nombre)
    rank_role: Option<(usize, usize)>,
    /// rangees des arbres de runes (id de l'arbre -> rangees d'ids) et noms des runes
    trees: Vec<(i64, Vec<Vec<i64>>)>,
    rune_names: Vec<(i64, String)>,
    /// photos quotidiennes (horodatage, winrate, pickrate) pour les courbes
    trend: Vec<(i64, f64, Option<f64>)>,
}
fn mode_entry(app: &App, mode: &str, key: &str) -> Option<Value> {
    arr(&app.tier.tierlist(mode, None, &app.dd)["champs"]).iter().find(|c| s(&c["key"]).eq_ignore_ascii_case(key)).cloned()
}
type RankMap = HashMap<String, Vec<(&'static str, f64, f64)>>;
/// Winrate par rang de tous les champions. Les tierlists par rang copient toute la base et les stats
/// sont rechargees toutes les une ou deux minutes : on garde la table 30 min, reconstruite dans un fil a part.
/// La premiere table est faite au demarrage (warm_ranks) ; si elle manque encore, la page l'attend : sinon la
/// premiere page servie sortait sans cette section et restait ainsi 5 min en cache, differente de l'autre langue.
static RANK_CACHE: std::sync::Mutex<Option<(std::time::Instant, Arc<RankMap>)>> = std::sync::Mutex::new(None);
static RANK_BUSY: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

fn build_ranks(app: &App) -> Arc<RankMap> {
    let mut m: RankMap = HashMap::new();
    for (r, _, _) in RANKS {
        let tl = app.tier.tierlist("ranked", Some(r), &app.dd);
        for c in arr(&tl["champs"]).iter().filter(|c| f(&c["g"]) >= 30.0) {
            m.entry(format!("{}|{}", s(&c["key"]).to_lowercase(), s(&c["role"]))).or_default().push((r, f(&c["wr"]), f(&c["g"])));
        }
    }
    let m = Arc::new(m);
    *RANK_CACHE.lock().unwrap_or_else(|e| e.into_inner()) = Some((std::time::Instant::now(), m.clone()));
    m
}

/// table des rangs calculee au demarrage du serveur
pub(crate) fn warm_ranks(app: &Arc<App>) {
    let _ = rank_map(app);
}

fn rank_map(app: &Arc<App>) -> Option<Arc<RankMap>> {
    let cur = RANK_CACHE.lock().unwrap_or_else(|e| e.into_inner()).clone();
    let Some((t, m)) = cur else { return Some(build_ranks(app)) };
    if t.elapsed().as_secs() > 1800 && !RANK_BUSY.swap(true, std::sync::atomic::Ordering::SeqCst) {
        let app = app.clone();
        std::thread::spawn(move || {
            build_ranks(&app);
            RANK_BUSY.store(false, std::sync::atomic::Ordering::SeqCst);
        });
    }
    Some(m)
}

fn ctx(app: &Arc<App>, key: &str, role: &str) -> Ctx {
    let mut c = ctx0(app, key, role);
    let o = app.tier.otp(key, &app.dd);
    c.n_otp = f(&o["nPlayers"]);
    c.otp_players = arr(&o["players"]).iter().filter(|p| s(&p["src"]) != "video").take(10).cloned().collect();
    let nm = |k: &str, id: i64| -> String {
        match k {
            "item" => app.dd.item(id).map(|i| i.name).unwrap_or_default(),
            _ => app.dd.rune(id).map(|r| r.name).unwrap_or_default(),
        }
    };
    c.otp_games = arr(&o["games"])
        .iter()
        .map(|g| {
            let mut g = g.clone();
            let order: Vec<i64> = arr(&g["order"]).iter().filter_map(|x| x.as_i64()).take(7).collect();
            let ids: Vec<i64> = if order.is_empty() { arr(&g["items"]).iter().filter_map(|x| x.as_i64()).filter(|x| *x > 0).collect() } else { order.clone() };
            let t: Vec<Value> = arr(&g["order_t"]).to_vec();
            g["its"] = json!(ids.iter().enumerate().map(|(i, id)| json!({ "id": id, "name": nm("item", *id), "t": if order.is_empty() { Value::Null } else { t.get(i).cloned().unwrap_or(Value::Null) } })).collect::<Vec<_>>());
            // page de runes en texte « 8100:8112,...|8200:8226,...|... » : rune cle et arbre secondaire
            let rp = s(&g["rp"]).to_string();
            let mut parts = rp.split('|');
            let ks = parts.next().and_then(|a| a.split(':').nth(1)).and_then(|x| x.split(',').next()).and_then(|x| x.parse::<i64>().ok()).or(g["key"].as_i64());
            let sub = parts.next().and_then(|b| b.split(':').next()).and_then(|x| x.parse::<i64>().ok());
            g["runes"] = json!([ks, sub].iter().flatten().map(|id| json!({ "id": id, "name": nm("rune", *id) })).collect::<Vec<_>>());
            g
        })
        .collect();
    c.champ_id = app.dd.champ_by_id(key).id;
    // place dans le poste (ordre de la tier list), arbres de runes et noms, photos quotidiennes
    let tl = app.tier.tierlist("ranked", None, &app.dd);
    let in_role: Vec<&Value> = arr(&tl["champs"]).iter().filter(|x| s(&x["role"]) == role).collect();
    c.rank_role = in_role.iter().position(|x| s(&x["key"]).eq_ignore_ascii_case(key)).map(|i| (i + 1, in_role.len()));
    for t in [8000, 8100, 8200, 8300, 8400] {
        let rows = app.dd.tree(t);
        if let Some(r) = app.dd.rune(t) {
            c.rune_names.push((t, r.name));
        }
        for id in rows.iter().flatten() {
            if let Some(r) = app.dd.rune(*id) {
                c.rune_names.push((*id, r.name));
            }
        }
        c.trees.push((t, rows));
    }
    c.trend = app.tier.trend(key, role);
    c.n_videos = app.videos.query(Some(&c.champ_id), None, 8).len();
    c
}
fn ctx0(app: &Arc<App>, key: &str, role: &str) -> Ctx {
    let ranks = rank_map(app).and_then(|m| m.get(&format!("{}|{role}", key.to_lowercase())).cloned()).unwrap_or_default();
    Ctx {
        lane: lane(app, key, role),
        ranks,
        aram: mode_entry(app, "aram", key).map(|e| (f(&e["wr"]), f(&e["g"]))),
        arena: mode_entry(app, "arena", key).map(|e| (f(&e["pr"]), f(&e["g"]))),
        otp_players: Vec::new(),
        otp_games: Vec::new(),
        n_otp: 0.0,
        n_videos: 0,
        champ_id: String::new(),
        abil: vec![],
        rank_role: None,
        trees: vec![],
        rune_names: vec![],
        trend: vec![],
        otp: {
            let mut b = app.tier.otp(key, &app.dd)["build"].clone();
            for k in ["starts", "paths"] {
                if let Some(l) = b[k].as_array_mut() {
                    for x in l.iter_mut() {
                        let named: Vec<Value> = arr(&x["items"]).iter().map(|i| json!({ "id": i, "name": app.dd.item(i.as_i64().unwrap_or(0)).map(|it| it.name).unwrap_or_default() })).collect();
                        x["items"] = json!(named);
                    }
                }
            }
            b
        },
    }
}

/// Page indexee ? build et counters : tout champion joue en classe. ARAM, Mayhem : au moins ARAM_MIN parties
/// dans le mode sur le patch en cours ET au moins 300 mots de contenu. Arena : en plus, les donnees doivent etre
/// sur le patch de la vue par defaut (pas l'ancien agregat cumule).
pub fn indexable_champion(app: &App, key: &str, mode: &str) -> bool {
    match mode {
        "aram" | "arena" | "mayhem" => mode_page(app, key, mode).map(|m| m.index).unwrap_or(false),
        _ => arr(&app.tier.tierlist("ranked", None, &app.dd)["champs"]).iter().any(|c| s(&c["key"]).eq_ignore_ascii_case(key)),
    }
}

// ---------------------------------------------------------------- page build (classe)

fn spells_of(x: &Value) -> Option<String> {
    let n: Vec<&str> = arr(&x["spells"]).iter().map(|y| spell_fr(s(y))).filter(|y| !y.is_empty()).collect();
    (!n.is_empty()).then(|| n.join(t(" et ", " and ")))
}

/// « Comment jouer X ? » : au moins deux faits tires des chiffres (duels par niveau, or, competences, objets
/// au-dessus du winrate moyen du champion), sinon pas de question
fn how_to_play(name: &str, lane: &Lane, ewr: f64, sk: Option<&Value>, path: Option<&Value>) -> Option<String> {
    let n = esc(name);
    let mut facts = vec![];
    if let Some(b) = lane.strong_band() {
        facts.push(l!(
            "{n} gagne {} des duels de voie aux niveaux {} ({} duels) : c'est le moment de chercher l'échange.",
            "{n} wins {} of lane duels at levels {} ({} duels): that's the time to look for trades.",
            pct(b.1),
            band(&b.0),
            int(b.2)
        ));
    }
    if let Some(b) = lane.weak_band() {
        facts.push(l!(
            "Aux niveaux {}, {n} ne prend que {} des kills ({} duels) : mieux vaut jouer la sécurité.",
            "At levels {}, {n} only gets {} of the kills ({} duels): better to play safe.",
            band(&b.0),
            pct(b.1),
            int(b.2)
        ));
    }
    if let Some(g10) = lane.gold_at(0).filter(|g| g.abs() >= 100.0) {
        let g15 = lane.gold_at(1).map(|x| l!(", {} à 15 minutes", ", {} at 15 minutes", gold(x))).unwrap_or_default();
        facts.push(l!(
            "À 10 minutes, {n} a en moyenne {} pièces d'or d'écart avec son adversaire de voie{g15}.",
            "At 10 minutes, {n} averages a {} gold difference against the lane opponent{g15}.",
            gold(g10)
        ));
    }
    if let Some(k) = sk.filter(|k| f(&k["wr"]) >= ewr) {
        facts.push(l!(
            "Ordre des compétences : {}, {} de victoires contre {} en moyenne pour {n}.",
            "Skill order {}: {} win rate, against {} for {n} overall.",
            order(s(&k["order"])),
            pct(f(&k["wr"])),
            pct(ewr)
        ));
    }
    if let Some(p) = path.filter(|p| f(&p["wr"]) > ewr) {
        let it: Vec<String> = arr(&p["items"]).iter().map(|x| esc(s(&x["name"]))).collect();
        facts.push(if crate::i18n::en() {
            format!("The {} path wins {} over {} games, above {} average.", it.join(", "), pct(f(&p["wr"])), int(f(&p["g"])), poss(name))
        } else {
            format!("Le chemin {} gagne {} sur {} parties, au-dessus de la moyenne {}.", it.join(", "), pct(f(&p["wr"])), int(f(&p["g"])), de(name))
        });
    }
    (facts.len() >= 2).then(|| facts.join(" "))
}

/// barre de controles d'une page de champion : modes et postes sont des liens (pages du serveur), le bouton
/// ouvre la vue interactive (patch, rang) ; puis les ancres des sections presentes dans `body`
fn champ_controls(key: &str, mode: &str, modes: &[&str], roles: &[(String, String, f64)], body: &str) -> String {
    let cur = |b: bool| if b { " aria-current=\"page\"" } else { "" };
    let k = esc(key);
    let mut c = format!("<div class=\"a-controls a-ch-controls\">{}", tabs_nav());
    for m in std::iter::once("ranked").chain(modes.iter().copied()) {
        let href = if m == "ranked" { format!("/champion/{k}") } else { format!("/champion/{k}/{m}") };
        c.push_str(&format!("<a href=\"{href}\"{}>{}</a>", cur(m == mode), if m == "ranked" { t("Classé", "Ranked") } else { mode_fr(m) }));
    }
    c.push_str("</nav>");
    if roles.len() > 1 {
        c.push_str(t("<nav class=\"a-seg\" aria-label=\"Poste\">", "<nav class=\"a-seg\" aria-label=\"Role\">"));
        for (href, label, on) in roles {
            c.push_str(&format!("<a href=\"{href}\"{}>{label}</a>", cur(*on > 0.0)));
        }
        c.push_str("</nav>");
    }
    c.push_str(&format!("<div class=\"a-push\">{}</div></div>", live_btn()));
    let anchors: Vec<String> = [
        ("runes", "Runes"),
        ("objets", t("Objets", "Items")),
        ("competences", t("Sorts et compétences", "Spells and skills")),
        ("rangs", t("Rangs", "Ranks")),
        ("matchups", "Matchups"),
        ("augments", "Augments"),
        ("objets-mode", t("Objets", "Items")),
        ("questions", t("Questions", "FAQ")),
    ]
    .iter()
    .filter(|(id, _)| body.contains(&format!("id=\"{id}\"")))
    .map(|(id, l)| format!("<a href=\"#{id}\">{l}</a>"))
    .collect();
    if anchors.len() >= 3 {
        c.push_str(&l!("<nav class=\"a-anchors\" aria-label=\"Sections de la page\">{}</nav>", "<nav class=\"a-anchors\" aria-label=\"Page sections\">{}</nav>", anchors.join("")));
    }
    c
}
/// ouverture de la barre des modes (reperee par ranked() pour y glisser les pastilles de poste)
fn tabs_nav() -> &'static str {
    t("<nav class=\"a-tabs\" aria-label=\"Mode de jeu\">", "<nav class=\"a-tabs\" aria-label=\"Game mode\">")
}
/// bouton de la vue interactive (remplace par ranked() par la pastille de patch et l'icone de reglages)
fn live_btn() -> &'static str {
    t("<button type=\"button\" class=\"a-btn\" data-live>Changer de patch, de rang ou de tri</button>", "<button type=\"button\" class=\"a-btn\" data-live>Change patch, rank or sort</button>")
}
fn build_controls(d: &Value, cx: &Ctx, body: &str) -> String {
    let key = s(&d["key"]);
    let mut modes = vec![];
    if cx.aram.is_some() {
        modes.push("aram");
    }
    if cx.arena.is_some() {
        modes.push("arena");
    }
    // les postes sont dans la banniere (role_pills), pas dans la barre de controles
    champ_controls(key, "ranked", &modes, &[], body)
}
/// pastilles de poste de la banniere : icone, poste, part des parties du champion ; la pastille active en or
fn role_pills(d: &Value, role: &str) -> String {
    let key = s(&d["key"]);
    let rl = arr(&d["roles"]);
    if rl.len() < 2 {
        return String::new();
    }
    let main = rl.iter().max_by(|a, b| f(&a["pr"]).total_cmp(&f(&b["pr"]))).map(|r| s(&r["role"])).unwrap_or("");
    let tot: f64 = rl.iter().map(|r| f(&r["pr"])).sum::<f64>().max(0.01);
    let pills: String = rl
        .iter()
        .filter(|r| !role_fr(s(&r["role"])).is_empty())
        .map(|r| {
            let ro = s(&r["role"]);
            let href = if ro == main { format!("/champion/{}", esc(key)) } else { format!("/champion/{}/ranked/{ro}", esc(key)) };
            format!("<a href=\"{href}\"{}>{}<b>{}</b><small>{}</small></a>", if ro == role { " aria-current=\"page\"" } else { "" }, role_svg(ro), if ro == "BOTTOM" { "ADC" } else { role_fr(ro) }, pct(f(&r["pr"]) / tot * 100.0))
        })
        .collect();
    l!("<nav class=\"a-bn-r\" aria-label=\"Poste\">{pills}</nav>", "<nav class=\"a-bn-r\" aria-label=\"Role\">{pills}</nav>")
}

fn ranked(d: &Value, cx: &Ctx, path: String, main: bool) -> Meta {
    let key = s(&d["key"]);
    let name = s(&d["name"]);
    let e = &d["entry"];
    let role = s(&e["role"]);
    let (rf, rft) = (role_fr(role), rf_t(role));
    let n = esc(name);
    let ndet = f(&d["n"]["detail"]).max(f(&d["g"]));
    let ks = arr(&d["runes"]["keystones"]);
    let sec = arr(&d["runes"]["secondary"]);
    let core = arr(&d["items"]["core"]);
    let core3: Vec<String> = core.iter().take(3).map(|x| esc(s(&x["name"]))).collect();
    // chemins d'achat : echantillon plus petit (chronologies), on ne les cite qu'avec assez de parties
    let paths: Vec<&Value> = arr(&d["paths"]).iter().filter(|p| f(&p["g"]) >= 50.0).collect();
    let path1 = paths.first().copied().filter(|p| f(&p["g"]) >= 100.0);
    let sp1 = arr(&d["spells"]).first().and_then(spells_of);
    let sk = arr(&d["skills"]);
    let ewr = f(&e["wr"]);
    let mut b = String::new();
    let mut qa: Vec<(String, String)> = vec![];

    // runes : pages completes (icones + phrase) a gauche, runes cles et arbres secondaires a droite
    let pages = arr(&d["pages"]);
    let shards_of = |pg: &Value| -> Vec<&str> { arr(&pg["perks"]).iter().filter_map(|x| x.as_i64()).map(shard_fr).filter(|x| !x.is_empty()).collect() };
    let mut pg_html = String::new();
    if !pages.is_empty() {
        pg_html.push_str(&format!("<div class=\"a-rpages\"><h3 class=\"a-sub\">{}</h3><ol>", h_pages()));
        for pg in pages {
            let names: Vec<String> = arr(&pg["names"]).iter().map(|x| esc(s(x))).collect();
            pg_html.push_str(&t_page_row(&rune_vis(pg), &names, &shards_of(pg), f(&pg["pick"]), f(&pg["wr"]), f(&pg["g"])));
        }
        pg_html.push_str("</ol></div>");
    }
    // runes cles puis arbres secondaires : lignes du design d'origine (icone, nom, part, winrate a droite)
    let ks_rows: Vec<String> = ks.iter().map(|k| rl(&icon("rune", &vid(&k["id"]), 32, ""), &esc(s(&k["name"])), k, true)).collect();
    let sec_rows: Vec<String> = sec.iter().map(|k| rl(&icon("rune", &vid(&k["id"]), 32, ""), &esc(s(&k["name"])), k, false)).collect();
    let rune_lists = format!("{}{}", rls(t("Rune principale", "Keystone"), &ks_rows), rls(t("Arbre secondaire", "Secondary tree"), &sec_rows));
    let sub = ks.first().map(|k| t_keystone(name, role, ndet, k, ks.get(1))).unwrap_or_default();
    // le panneau des runes et celui des sorts et competences vont cote a cote (plus bas)
    let runes_panel = panel("h2", "runes", &h_runes(name, role), &sub, &format!("{pg_html}{rune_lists}"), "");
    // FAQ runes : la page complete (pas dans la reponse courte), sinon pas de question
    if let Some(pg) = pages.first() {
        let names: Vec<String> = arr(&pg["names"]).iter().map(|x| esc(s(x))).collect();
        let sh = shards_of(pg);
        let sh = if sh.is_empty() { String::new() } else { l!(", fragments {}", ", shards {}", sh.join(", ")) };
        qa.push((
            l!("Quelles sont les meilleures runes pour {n} {} ?", "What are the best runes for {n} {}?", en_role(role)),
            l!(
                "La page complète la plus jouée est {}{sh} : {} de victoires sur {} parties, choisie dans {} des pages relevées.",
                "The most played full page is {}{sh}: {} win rate over {} games, picked in {} of recorded pages.",
                names.join(", "),
                pct(f(&pg["wr"])),
                int(f(&pg["g"])),
                pct(f(&pg["pick"]))
            ),
        ));
    }

    // objets : un panneau, un tableau par groupe (memes colonnes alignees), icones devant les noms
    let st = arr(&d["start"]);
    let boots = arr(&d["items"]["boots"]);
    let mut items_panel = String::new();
    if !st.is_empty() || !core.is_empty() {
        let it_ic = |x: &Value| icon("item", &vid(&x["id"]), 32, "");
        let tiles = |h: &str, l: &[Value]| if l.is_empty() { String::new() } else { format!("<h3 class=\"a-sub\">{h}</h3><ul class=\"a-its\">{}</ul>", l.iter().map(item_tile).collect::<String>()) };
        let mut ib = String::new();
        // build complet dans l'ordre : depart, bottes, puis les trois premiers objets finis dans l'ordre d'achat le plus
        // frequent, les suivants classes par popularite
        {
            let full_ic = |x: &Value| icon("item", &vid(&x["id"]), 48, s(&x["name"]));
            let then = "<i class=\"a-then\" aria-hidden=\"true\">›</i>";
            let mut seen: Vec<String> = vec![];
            let mut steps: Vec<String> = vec![];
            if let Some(x) = st.first() {
                steps.push(format!("<span class=\"a-fb-g\">{}</span>", arr(&x["items"]).iter().map(|i| icon("item", &vid(&i["id"]), 40, s(&i["name"]))).collect::<String>()));
            }
            if let Some(b) = boots.first() {
                seen.push(vid(&b["id"]));
                steps.push(full_ic(b));
            }
            let first3: Vec<&Value> = match path1 {
                Some(p) => arr(&p["items"]).iter().collect(),
                None => core.iter().take(3).collect(),
            };
            for x in first3.iter().copied().chain(core.iter()) {
                let id = vid(&x["id"]);
                if steps.len() >= 8 || seen.contains(&id) {
                    continue;
                }
                seen.push(id);
                steps.push(full_ic(x));
            }
            if steps.len() >= 3 {
                ib.push_str(&format!("<h3 class=\"a-sub\">{}</h3><div class=\"a-fb\">{}</div>", t("Build complet dans l'ordre", "Full build in order"), steps.join(then)));
            }
        }
        ib.push_str(&tiles(h_core(), core));
        ib.push_str(&tiles(h_boots(), boots));
        let st_rows: Vec<String> = st
            .iter()
            .map(|x| {
                let it: Vec<String> = arr(&x["items"]).iter().map(|i| if f(&i["n"]) > 1.0 { format!("{} x{}", esc(s(&i["name"])), f(&i["n"]) as i64) } else { esc(s(&i["name"])) }).collect();
                let ic: String = arr(&x["items"]).iter().map(it_ic).collect();
                rl(&ic, &it.join(" + "), x, true)
            })
            .collect();
        let path_rows: Vec<String> = paths
            .iter()
            .map(|p| {
                let ic = arr(&p["items"]).iter().map(it_ic).collect::<Vec<_>>().join("<i class=\"a-then\" aria-hidden=\"true\">›</i>");
                rl(&ic, &arr(&p["items"]).iter().map(|x| esc(s(&x["name"]))).collect::<Vec<_>>().join(t(" puis ", " then ")), p, true)
            })
            .collect();
        // departs et ordres d'achat : deux listes cote a cote seulement a nombre de lignes egal
        let pair = if !st_rows.is_empty() && st_rows.len() == path_rows.len() { " a-pair" } else { "" };
        ib.push_str(&format!("<div class=\"a-duo{pair}\"><div>{}</div><div>{}</div></div>", rls(h_start(), &st_rows), rls(h_paths(), &path_rows)).replace("<div></div>", ""));
        items_panel = panel("h2", "objets", &h_items(name), &t_items_base(ndet, f(&d["n"]["start"]), f(&d["n"]["paths"])), &ib, "");
    }
    // FAQ build : seulement si elle ajoute un fait (l'objet fini qui gagne le plus sur au moins 500 parties)
    let top_wr = core.iter().filter(|x| f(&x["g"]) >= 500.0).max_by(|a, b| f(&a["wr"]).total_cmp(&f(&b["wr"])));
    if let Some(x) = top_wr {
        let most = match path1 {
            Some(p) => l!(
                "Le chemin le plus joué est {} ({} de victoires sur {} parties).",
                "The most played path is {} ({} win rate over {} games).",
                arr(&p["items"]).iter().map(|x| esc(s(&x["name"]))).collect::<Vec<_>>().join(t(" puis ", " then ")),
                pct(f(&p["wr"])),
                int(f(&p["g"]))
            ),
            None => l!("Les objets les plus construits sont {}.", "The most built items are {}.", core3.join(", ")),
        };
        qa.push((
            timely(&d["scope"], l!("Quel est le meilleur build {n} actuel ?", "What's the current best {n} build?")),
            l!(
                "{most} Parmi les objets finis construits dans au moins 500 parties, {} gagne le plus : {} sur {} parties.",
                "{most} Among completed items built in at least 500 games, {} wins the most: {} over {} games.",
                esc(s(&x["name"])),
                pct(f(&x["wr"])),
                int(f(&x["g"]))
            ),
        ));
    }

    // sorts et competences
    let sp: Vec<String> = arr(&d["spells"])
        .iter()
        .filter_map(|x| spells_of(x).map(|n| rl(&arr(&x["spells"]).iter().map(|y| icon("spell", s(y), 32, "")).collect::<String>(), &n, x, false)))
        .collect();
    let lv = arr(&d["lvl"]).first();
    if !sp.is_empty() || !sk.is_empty() {
        let skr: Vec<String> = sk.iter().map(|x| rl(&format!("<span class=\"a-ord\">{}</span>", s(&x["order"]).chars().map(|c| c.to_string()).collect::<Vec<_>>().join(" › ")), &l!("{} en premier, puis {}", "{} first, then {}", s(&x["order"]).chars().next().unwrap_or(' '), s(&x["order"]).chars().nth(1).unwrap_or(' ')), x, false)).collect();
        // la priorite la plus jouee en grosses touches (Q › W › E), puis chaque variante en ligne
        let big = sk.first().map(|x| format!("<p class=\"a-keys\">{}</p>", s(&x["order"]).chars().map(|c| format!("<kbd class=\"a-key\">{c}</kbd>")).collect::<Vec<_>>().join("<span aria-hidden=\"true\">›</span>"))).unwrap_or_default();
        let mut sb = format!(
            "{}{}{big}{}",
            rls(t("Sorts d'invocateur", "Summoner spells"), &sp),
            if skr.is_empty() { "" } else { t("<h3 class=\"a-sub\">Compétences montées en priorité</h3>", "<h3 class=\"a-sub\">Skill priority</h3>") },
            rls("", &skr)
        );
        if let Some(lv1) = lv {
            let seq: Vec<String> = s(&lv1["seq"]).chars().enumerate().map(|(i, c)| l!("niveau {} : {}", "level {}: {}", i + 1, c)).collect();
            if !seq.is_empty() {
                sb.push_str(&format!(
                    "<h3 class=\"a-sub\">{}</h3>{}<div class=\"a-note\">{}</div>",
                    t("Niveau par niveau", "Level by level"),
                    level_grid(s(&lv1["seq"])),
                    t_levels(f(&lv1["pick"]), f(&lv1["wr"]), f(&d["n"]["lvl"]).max(f(&lv1["g"])), &seq)
                ));
            }
        }
        // runes et competences cote a cote (panneaux de meme hauteur), puis les objets
        b.push_str(&format!("<div class=\"a-panels a-2 a-build2\">{runes_panel}{}</div>", panel("h2", "competences", h_skills(), &t_skills_base(ndet, f(&d["n"]["skills"]).max(1.0)), &sb, "")));
        b.push_str(&items_panel);
        items_panel.clear();
        if let Some(k) = sk.first() {
            let start = lv.map(|lv1| l!(" Les trois premiers niveaux les plus joués : {}.", " Most played first three levels: {}.", s(&lv1["seq"]).chars().take(3).map(|c| c.to_string()).collect::<Vec<_>>().join(", "))).unwrap_or_default();
            qa.push((
                l!("Quel ordre de compétences sur {n} ?", "What skill order should {n} use?"),
                l!(
                    "{} dans {} des {} parties relevées, pour {} de victoires.{start}",
                    "{} in {} of the {} recorded games, for a {} win rate.{start}",
                    order(s(&k["order"])),
                    pct(f(&k["pick"])),
                    int(f(&d["n"]["skills"]).max(1.0)),
                    pct(f(&k["wr"]))
                ),
            ));
        }
    }

    // sans sorts ni competences : runes puis objets, l'un sous l'autre
    if !b.contains("id=\"runes\"") {
        b.push_str(&runes_panel);
    }
    b.push_str(&items_panel);
    // fin des grilles de detail (runes, sorts, competences, objets) : le reste de la page suit les blocs des OTP
    b.push_str(DPM_SPLIT);
    // rang
    if cx.ranks.len() >= 4 {
        let avg = |r: &[(&str, f64, f64)]| {
            let g: f64 = r.iter().map(|x| x.2).sum();
            (g > 0.0).then(|| r.iter().map(|x| x.1 * x.2).sum::<f64>() / g)
        };
        let low: Vec<_> = cx.ranks.iter().filter(|r| ["fer-bronze", "argent", "or"].contains(&r.0)).cloned().collect();
        let high: Vec<_> = cx.ranks.iter().filter(|r| ["diamant", "master"].contains(&r.0)).cloned().collect();
        let sub = match (avg(&low), avg(&high)) {
            (Some(lo), Some(hi)) => t_ranks(name, lo, hi),
            _ => String::new(),
        };
        let rows: Vec<String> = cx.ranks.iter().map(|r| format!("<tr>{}{}{}</tr>", name_th("", rank_label(r.0)), wr_td(r.1, r.2, None), games_td(r.2, ""))).collect();
        b.push_str(&panel("h2", "rangs", &h_ranks(name), &sub, &tbl(&h_ranks(name), &[(t("Rang", "Rank"), ""), h_wr(), (t("Parties", "Games"), " class=\"n\"")], &rows, ""), "").replacen("class=\"a-panel\"", "class=\"a-panel a-narrow\"", 1));
    }

    // matchups (resume, le detail est sur la page counters) : memes listes et meme classement que les counters,
    // deux panneaux de k lignes chacun (egaux par construction)
    let (cs, ps) = (cx.lane.counters(), cx.lane.prey());
    let k = cs.len().min(ps.len()).min(5);
    // « Bon contre / Contré par » juste sous l'en-tete (demande d'Edwin du 2026-12-13), puis le build des OTP
    let mut top = String::new();
    if k >= 1 {
        let total: f64 = arr(&d["roles"]).iter().map(|r| f(&r["pr"])).sum();
        let mixed = total > 0.0 && f(&e["pr"]) / total < 0.85;
        // note compacte sous les cartes : deux lignes visibles, « Lire la suite » sans script, texte entier dans le HTML
        let mu_prose = format!(
            "<div class=\"a-munote\"><h2 id=\"matchups\">{}</h2><input class=\"a-bv-r\" type=\"checkbox\" id=\"mu-more\"><div class=\"a-munote-t\">{}</div><label for=\"mu-more\">{}</label></div>",
            h_mu(name),
            t_mu_intro(key, name, cx.lane.gold_at(0), mixed),
            t("Lire la suite", "Read more")
        );
        // cartes des matchups (reference) ; les listes restent classees par la borne basse a 95 %
        top.push_str(&mu_cards(&ps, &cs, k, key, name, role, ewr));
        top.push_str(&mu_prose);
        let nc = named(&cs);
        if !nc.is_empty() {
            let w: Vec<String> = nc.iter().take(3).map(|o| l!("{} ({} de victoires pour {n} sur {} parties)", "{} ({n} wins {} over {} games)", esc(&o.name), pct(o.wr), int(o.g))).collect();
            qa.push((
                l!("Quels face-à-face sont les plus durs pour {n} ?", "Which matchups are hardest for {n}?"),
                l!(
                    "Parmi les adversaires affrontés plus de {} fois en voie : {}. La liste complète est sur la page <a href=\"/champion/{}/counters\">counters</a>.",
                    "Among opponents faced more than {} times in lane: {}. The full list is on the <a href=\"/champion/{}/counters\">counters</a> page.",
                    int(NAME_MIN),
                    w.join(", "),
                    esc(key)
                ),
            ));
        }
    }
    if let Some(a) = how_to_play(name, &cx.lane, ewr, sk.first(), path1) {
        qa.push((l!("Comment jouer {n} {} ?", "How to play {n} {}?", en_role(role)), a));
    }

    // autres postes
    let others: Vec<String> = arr(&d["roles"])
        .iter()
        .filter(|r| s(&r["role"]) != role && !role_fr(s(&r["role"])).is_empty())
        .map(|r| {
            l!(
                "<a href=\"/champion/{}/ranked/{}\">{n} {}</a> (tier {}, {} de victoires, {} de taux de sélection)",
                "<a href=\"/champion/{}/ranked/{}\">{n} {}</a> (tier {}, {} win rate, {} pick rate)",
                esc(key),
                s(&r["role"]),
                en_role(s(&r["role"])),
                esc(s(&r["tier"])),
                pct(f(&r["wr"])),
                pct(f(&r["pr"]))
            )
        })
        .collect();
    if !others.is_empty() {
        b.push_str(&l!(
            "<h2>{}</h2><p>{n} se joue aussi {} : {}.</p>",
            "<h2>{}</h2><p>{n} is also played {}: {}.</p>",
            h_roles(name),
            if others.len() > 1 { t("à d'autres postes", "in other roles") } else { t("à un autre poste", "in another role") },
            others.join(t(" ; ", "; "))
        ));
    }

    // autres modes
    let mut modes = vec![];
    if let Some((wr, g)) = cx.aram {
        modes.push(l!("<a href=\"/champion/{}/aram\">en ARAM</a>, {n} gagne {} de ses {} parties", "<a href=\"/champion/{}/aram\">in ARAM</a>, {n} wins {} of {} games", esc(key), pct(wr), int(g)));
    }
    if let Some((pr, g)) = cx.arena {
        modes.push(l!("<a href=\"/champion/{}/arena\">en Arena</a>, {n} apparaît dans {} des {} parties relevées", "<a href=\"/champion/{}/arena\">in Arena</a>, {n} shows up in {} of {} recorded games", esc(key), pct(pr), int(g)));
    }
    if !modes.is_empty() {
        b.push_str(&l!("<h2>{}</h2><p>Hors classé, {}.</p>", "<h2>{}</h2><p>Outside ranked: {}.</p>", h_modes(name), modes.join(t(" ; ", "; "))));
    }

    let wr_q = l!(
        "{} {} sur {} parties classées, tier {}{}.",
        "{} {} over {} ranked games, tier {}{}.",
        pct(ewr),
        en_role(role),
        int(f(&e["g"])),
        esc(s(&e["tier"])),
        match e["dwr"].as_f64() {
            Some(x) if x >= 0.5 => l!(", en hausse de {} sur la dernière journée", ", up {} over the last day", points(x)),
            Some(x) if x <= -0.5 => l!(", en baisse de {} sur la dernière journée", ", down {} over the last day", points(x)),
            _ => String::new(),
        }
    );
    let wr_ask = if crate::i18n::en() { format!("What is {} win rate?", poss(name)) } else { format!("Quel est le winrate {} ?", de(name)) };
    qa.insert(1.min(qa.len()), (wr_ask, wr_q));
    b.push_str(&faq(name, &qa));

    b.push_str(&links(
        &if crate::i18n::en() { format!("After the {n} build") } else { format!("Après le build {}", de(name)) },
        &[
            l!("<a href=\"/champion/{}/counters\">Qui bat {n} {} : counters et conseils</a>", "<a href=\"/champion/{}/counters\">Who beats {n} {}: counters and tips</a>", esc(key), en_role(role)),
            l!("<a href=\"/tierlist/ranked/{role}\">Tier list {rf} : les champions les mieux classés</a>", "<a href=\"/tierlist/ranked/{role}\">{rf} tier list: the top-rated champions</a>"),
            t("<a href=\"/\">L'application ATMapp</a>, qui affiche l'écart d'or par voie pendant la partie", "<a href=\"/\">The ATMapp app</a>, which shows the gold gap per lane during the game").to_string(),
        ],
    ));

    let ksn = ks.first().map(|k| s(&k["name"]).to_string()).unwrap_or_default();
    let first = path1.and_then(|p| arr(&p["items"]).first()).or(core.first()).map(|x| s(&x["name"]).to_string()).unwrap_or_default();
    let mut m = Meta::new(path, t_title(name, rft), t_desc(name, en_role(role), ewr, f(&e["g"]), s(&e["tier"]), &ksn, &first));
    m.h1 = t_h1(name, rf);
    m.image = format!("/api/splash/{}", s(&d["champ"]));
    m.pic = head_pic(s(&d["champ"]));
    // l'ecusson est dans la bande des chiffres cles, pas dans l'en-tete (reference)
    m.badge = String::new();
    m.aside = head_splash(s(&d["champ"]));
    // banniere d'origine : nom, « Build Classé Jungle » et la portee reelle des donnees (jamais un seul patch si cumule)
    let sc = &d["scope"];
    let scope_lbl = if sc["legacy"] == true { l!("patchs {} à {}", "patches {} to {}", esc(s(&sc["from"])), esc(s(&sc["patch"]))) } else { format!("patch {}", esc(s(&sc["patch"]))) };
    m.bn_name = l!("{n}<span class=\"a-bn-x\">Build, runes et counters {}, {scope_lbl}</span>", "{n}<span class=\"a-bn-x\">Build, runes and counters {}, {scope_lbl}</span>", en_role(role));
    // sous le nom : les competences, puis la reponse courte (main_html) ; onglets en bas de la carte (plus bas)
    m.bn_sub = abilities_row(cx);
    let (grids, rest) = b.split_once(DPM_SPLIT).map(|(a, r)| (a.to_string(), r.to_string())).unwrap_or((b.clone(), String::new()));
    // ordre voulu par Edwin (2026-12-13, 2e avis) : build, matchups, build des OTP, puis runes / sorts et
    // competences / objets, ensuite le classement et les parties des OTP
    let b0 = format!("{}{}{top}{}{grids}{}{}{rest}", kpi_strip(e, cx), build_card(d, cx), otp_block(&cx.otp, name), otp_tables(cx, name), trend_charts(cx, name));
    m.bn_pills = champ_tabs(&b0);
    // barre de filtres : la portee des donnees en pastille et une icone de reglages (vue interactive)
    let chip = if sc["legacy"] == true { format!("{} → {}", esc(s(&sc["from"])), esc(s(&sc["patch"]))) } else { esc(s(&sc["patch"])) };
    let (lab_patch, lab_live) = if crate::i18n::en() { (format!("Patches: {chip}. Change patch, rank or sort"), "Change patch, rank or sort") } else { (format!("Patchs : {chip}. Changer de patch, de rang ou de tri"), "Changer de patch, de rang ou de tri") };
    let compact = format!("<button type=\"button\" class=\"a-fchip\" data-live aria-label=\"{lab_patch}\">{chip}<i aria-hidden=\"true\">▾</i></button><button type=\"button\" class=\"a-ficon\" data-live aria-label=\"{lab_live}\"><svg viewBox=\"0 0 24 24\" width=\"18\" height=\"18\" aria-hidden=\"true\"><path d=\"M4 6h10M18 6h2M4 12h4M12 12h8M4 18h12M20 18h0\" stroke=\"currentColor\" stroke-width=\"2\" stroke-linecap=\"round\"/><circle cx=\"16\" cy=\"6\" r=\"2\" fill=\"none\" stroke=\"currentColor\" stroke-width=\"2\"/><circle cx=\"10\" cy=\"12\" r=\"2\" fill=\"none\" stroke=\"currentColor\" stroke-width=\"2\"/><circle cx=\"18\" cy=\"18\" r=\"2\" fill=\"none\" stroke=\"currentColor\" stroke-width=\"2\"/></svg></button>");
    b = format!("{}{b0}", build_controls(d, cx, &b0).replace(live_btn(), &compact).replace(tabs_nav(), &format!("{}{}", role_pills(d, role), tabs_nav())));
    m.answer = jg(t_answer(name, role, &scope_in(&d["scope"]), e, ndet, ks, sec.first(), path1, &core3, sp1, sk.first()), role);
    m.fresh = fresh_ranked(&d["scope"], f(&e["g"]));
    m.crumbs = vec![(l!("Tier list {rf}", "{rf} tier list"), format!("/tierlist/ranked/{role}")), (l!("Build {name} {rf}", "{name} {rf} build"), m.path.clone())];
    m.body = jg(b, role);
    // les autres postes sont des sections de la page principale, pas des pages a indexer
    m.index = main;
    m
}

// ---------------------------------------------------------------- page counters

fn counters_page(d: &Value, lane: &Lane) -> Meta {
    let key = s(&d["key"]);
    let name = s(&d["name"]);
    let e = &d["entry"];
    let role = s(&e["role"]);
    let (rf, rft) = (role_fr(role), rf_t(role));
    let n = esc(name);
    let (cs, ps) = (lane.counters(), lane.prey());
    let counters: Vec<&Opp> = cs.iter().take(10).copied().collect();
    let prey: Vec<&Opp> = ps.iter().take(8).copied().collect();
    let (nc, np) = (named(&cs), named(&ps));
    let window = lane.weak_band();
    let mut b = String::new();
    let mut qa: Vec<(String, String)> = vec![];

    if !counters.is_empty() {
        let sub = l!(
            "<p>Classés par la borne basse de l'intervalle de confiance à 95 % du winrate de l'adversaire, sur au moins {} parties de voie : un counter mesuré sur peu de parties ne passe pas devant un counter bien mesuré.</p>",
            "<p>Ranked by the lower bound of the 95% confidence interval of the opponent's win rate, over at least {} lane games: a counter measured on few games can't jump ahead of a well-measured one.</p>",
            int(MU_ROW_MIN)
        );
        let has_gold = counters.iter().any(|o| o.g10.is_some());
        let wcol = l!("Victoires contre {n}", "Win rate vs {n}");
        let mut head = vec![
            ("Champion", ""),
            (wcol.as_str(), " class=\"n\""),
            (t("Borne basse à 95 %", "95% lower bound"), " class=\"n\" data-pri=\"2\""),
            (t("Écart avec son winrate habituel (points)", "Gap to usual win rate (points)"), " class=\"n\" data-pri=\"2\""),
            (t("Parties", "Games"), " class=\"n\" data-pri=\"2\""),
        ];
        if has_gold {
            head.push((t("Avance en or à 10 min", "Gold lead at 10 min"), " class=\"n\" data-pri=\"3\""));
        }
        head.push((t("Face-à-face", "Matchup"), " data-pri=\"3\""));
        let rows: Vec<String> = counters
            .iter()
            .map(|o| {
                let gap = diff(100.0 - o.wr, o.base);
                let mut r = format!(
                    "<tr>{}{}<td class=\"n\" data-v=\"{}\" data-pri=\"2\">{}</td><td class=\"n a-sgn\" data-v=\"{gap}\" data-pri=\"2\">{}</td>{}",
                    champ_th(&o.img, &o.key, &o.name),
                    wr_td(100.0 - o.wr, o.g, None),
                    o.lbf,
                    pct(o.lbf),
                    spt(gap),
                    games_td(o.g, " data-pri=\"2\"")
                );
                if has_gold {
                    r.push_str(&match o.g10 {
                        Some(g) => format!("<td class=\"n\" data-v=\"{}\" data-pri=\"3\"><span class=\"a-cell\"><span>{}</span><i class=\"a-dv\" style=\"--d:{:.2}\" aria-hidden=\"true\"></i></span></td>", -g, gold(-g), (-g / 500.0).clamp(-1.0, 1.0)),
                        None => "<td class=\"n\" data-v=\"0\" data-pri=\"3\"></td>".into(),
                    });
                }
                r.push_str(&l!("<td data-pri=\"3\"><a class=\"a-more\" href=\"{}\">{} contre {n}</a></td></tr>", "<td data-pri=\"3\"><a class=\"a-more\" href=\"{}\">{} vs {n}</a></td></tr>", mu_url(key, &o.key, role), esc(&o.name)));
                r
            })
            .collect();
        b.push_str(&panel("h2", "counters", &ch_counters(name, role), &sub, &tbl(&ch_counters(name, role), &head, &rows, ""), ""));
        if !nc.is_empty() {
            let li: Vec<String> = nc.iter().take(3).map(|o| l!("{} ({} de victoires sur {} parties)", "{} ({} win rate over {} games)", esc(&o.name), pct(100.0 - o.wr), int(o.g))).collect();
            qa.push((
                l!("Qui counter {n} {} ?", "Who counters {n} {}?", en_role(role)),
                l!("Parmi les adversaires affrontés plus de {} fois en voie, classés par borne basse : {}.", "Among opponents faced more than {} times in lane, ranked by lower bound: {}.", int(NAME_MIN), li.join(", ")),
            ));
            let best = nc.iter().max_by(|a, b| diff(100.0 - a.wr, a.base).total_cmp(&diff(100.0 - b.wr, b.base)));
            if let Some(o) = best.filter(|o| diff(100.0 - o.wr, o.base) >= 1.0) {
                qa.push((
                    l!("Quel champion gagne le plus contre {n} par rapport à son niveau habituel ?", "Which champion gains the most against {n} compared to their usual win rate?"),
                    l!(
                        "{} gagne {} contre {n}, soit {} de plus que son winrate habituel de {}, sur {} parties de voie.",
                        "{} wins {} against {n}, {} above a usual win rate of {}, over {} lane games.",
                        esc(&o.name),
                        pct(100.0 - o.wr),
                        points(diff(100.0 - o.wr, o.base)),
                        pct(o.base),
                        int(o.g)
                    ),
                ));
            }
        }
    }

    if !prey.is_empty() {
        let wcol = if crate::i18n::en() { format!("{n} win rate") } else { format!("Victoires {}", de(name)) };
        let rows: Vec<String> = prey
            .iter()
            .map(|o| {
                l!(
                    "<tr>{}{}<td class=\"n\" data-v=\"{}\" data-pri=\"2\">{}</td>{}<td data-pri=\"3\"><a class=\"a-more\" href=\"{}\">{n} contre {}</a></td></tr>",
                    "<tr>{}{}<td class=\"n\" data-v=\"{}\" data-pri=\"2\">{}</td>{}<td data-pri=\"3\"><a class=\"a-more\" href=\"{}\">{n} vs {}</a></td></tr>",
                    champ_th(&o.img, &o.key, &o.name),
                    wr_td(o.wr, o.g, None),
                    o.lb,
                    pct(o.lb),
                    games_td(o.g, ""),
                    mu_url(key, &o.key, role),
                    esc(&o.name)
                )
            })
            .collect();
        let head = [(t("Adversaire", "Opponent"), ""), (wcol.as_str(), " class=\"n\""), (t("Borne basse à 95 %", "95% lower bound"), " class=\"n\" data-pri=\"2\""), (t("Parties", "Games"), " class=\"n\""), (t("Face-à-face", "Matchup"), " data-pri=\"3\"")];
        b.push_str(&panel("h2", "domine", &ch_prey(name), "", &tbl(&ch_prey(name), &head, &rows, ""), ""));
        if !np.is_empty() {
            let li: Vec<String> = np.iter().take(3).map(|o| l!("{} ({} pour {n} sur {} parties)", "{} ({} for {n} over {} games)", esc(&o.name), pct(o.wr), int(o.g))).collect();
            qa.push((
                l!("Quels adversaires sont les plus faciles pour {n} ?", "Which opponents are easiest for {n}?"),
                l!("Ceux contre qui {n} gagne le plus sûrement en voie, sur plus de {} parties : {}.", "The ones {n} beats most reliably in lane, over more than {} games: {}.", int(NAME_MIN), li.join(", ")),
            ));
        }
    }

    // comment jouer contre : regles tirees des chiffres seulement, phase de voie (niveaux 1 a 10)
    let mut rules = vec![];
    let mut short = vec![];
    if let Some(w) = &window {
        rules.push(c_rule_duel_weak(name, &w.0, w.1, w.2));
        short.push(l!("prendre l'échange aux niveaux {} ({} des kills pour {n})", "trade at levels {} ({} of kills for {n})", band(&w.0), pct(w.1)));
    }
    if let Some(s2) = lane.strong_band() {
        rules.push(c_rule_duel_strong(name, &s2.0, s2.1, s2.2));
        short.push(l!("éviter le duel aux niveaux {} ({} des kills pour {n})", "avoid fighting at levels {} ({} of kills for {n})", band(&s2.0), pct(s2.1)));
    }
    if let Some(g10) = lane.gold_at(0).filter(|g| g.abs() >= 100.0) {
        rules.push(c_rule_gold(name, g10, lane.gold_at(1)));
    }
    if lane.fb.1 >= 200.0 {
        let fb = lane.fb.0 / lane.fb.1 * 100.0;
        if (fb - 50.0).abs() >= 5.0 {
            rules.push(c_rule_fb(name, fb));
        }
    }
    if !rules.is_empty() {
        b.push_str(&format!("<h2>{}</h2>", ch_howto(name)));
        b.push_str(&c_howto_intro(name, lane.g()));
        b.push_str(&format!("<ul>{}</ul>", rules.iter().map(|r| format!("<li>{r}</li>")).collect::<String>()));
        let a = if short.is_empty() {
            rules[0].clone()
        } else {
            let tot: f64 = lane.lane_bands().iter().map(|x| x.2).sum();
            let txt = short.join(t(" et ", " and "));
            let mut c = txt.chars();
            let txt = c.next().map(|x| x.to_uppercase().collect::<String>() + c.as_str()).unwrap_or_default();
            l!("{txt}, d'après {} duels de voie relevés.", "{txt}, based on {} recorded lane duels.", int(tot))
        };
        qa.push((l!("Comment jouer contre {n} {} ?", "How to play against {n} {}?", en_role(role)), a));
    }
    let items: Vec<&(String, f64, f64, String)> = lane.items.iter().filter(|x| x.1 >= 100.0).take(8).collect();
    if !items.is_empty() {
        let rows: Vec<String> = items.iter().map(|x| format!("<tr>{}{}{}</tr>", name_th(&icon("item", &x.3, 28, ""), &esc(&x.0)), games_td(x.1, ""), wr_td(x.2 / x.1 * 100.0, x.1, None))).collect();
        let tb = tbl(&ch_items(name), &[(t("Objet", "Item"), ""), (t("Parties", "Games"), " class=\"n\""), (t("Victoires de l'adversaire", "Opponent win rate"), " class=\"n\"")], &rows, "");
        b.push_str(&panel("h3", "objets-contre", &ch_items(name), "", &tb, "").replacen("class=\"a-panel\"", "class=\"a-panel a-narrow\"", 1));
    }

    b.push_str(&format!("<h2>{}</h2>", ch_self(name)));
    b.push_str(&c_self(key, name, role, f(&e["wr"]), f(&e["g"]), nc.first().copied()));

    let trend = match e["dwr"].as_f64() {
        Some(x) if x >= 0.5 => l!(" Winrate en hausse de {} sur la dernière journée.", " Win rate up {} over the last day.", points(x)),
        Some(x) if x <= -0.5 => l!(" Winrate en baisse de {} sur la dernière journée.", " Win rate down {} over the last day.", points(x)),
        _ => String::new(),
    };
    let lvl_q = if crate::i18n::en() { format!("How strong is {n} right now?") } else { format!("Quel est le niveau {} en ce moment ?", de(name)) };
    qa.push((
        timely(&d["scope"], lvl_q),
        l!("Tier {} {} : {} de victoires sur {} parties classées.{trend}", "Tier {} {}: {} win rate over {} ranked games.{trend}", esc(s(&e["tier"])), en_role(role), pct(f(&e["wr"])), int(f(&e["g"]))),
    ));
    b.push_str(&faq(name, &qa));

    let mut next = vec![
        l!("<a href=\"/champion/{}\">Build {n} {rf} : runes et objets</a>", "<a href=\"/champion/{}\">{n} {rf} build: runes and items</a>", esc(key)),
        l!("<a href=\"/tierlist/ranked/{role}\">Tier list {rf}</a>", "<a href=\"/tierlist/ranked/{role}\">{rf} tier list</a>"),
    ];
    for o in counters.iter().take(3) {
        next.push(l!("<a href=\"{}\">{} face à {n}, minute par minute</a>", "<a href=\"{}\">{} vs {n}, minute by minute</a>", mu_url(key, &o.key, role), esc(&o.name)));
    }
    b.push_str(&links(&if crate::i18n::en() { format!("After the {n} counters") } else { format!("Après les counters {}", de(name)) }, &next));

    let mut m = Meta::new(format!("/champion/{key}/counters"), c_title(name, rft, role), c_desc(name, role, e, &nc, window.as_ref()));
    m.image = format!("/api/splash/{key}");
    m.h1 = c_h1(name, role);
    m.pic = head_pic(s(&d["champ"]));
    m.answer = jg(c_answer(name, role, &scope_in(&d["scope"]), e, &nc, &counters, np.first().copied(), window.as_ref()), role);
    m.fresh = fresh_ranked(&d["scope"], f(&e["g"]));
    let crumb = if crate::i18n::en() { format!("{name} counters") } else { format!("Counters {}", de(name).replace("&amp;", "&")) };
    m.crumbs = vec![(l!("Build {name} {rf}", "{name} {rf} build"), format!("/champion/{key}")), (crumb, m.path.clone())];
    m.body = jg(b, role);
    m
}

// ---------------------------------------------------------------- page ARAM, Arena, Mayhem

fn other_mode(d: &Value, mode: &str, path: String, pos: Option<(usize, usize)>, ranked: Option<(f64, String, String)>) -> Meta {
    let key = s(&d["key"]);
    let name = s(&d["name"]);
    let e = &d["entry"];
    let mf = mode_fr(mode);
    let n = esc(name);
    let arena = mode == "arena";
    let core = arr(&d["items"]["core"]);
    let top: Vec<String> = core.iter().filter(|x| x["boots"] != true).take(3).map(|x| esc(s(&x["name"]))).collect();
    let augs = arr(&d["augments"]["popular"]);
    // certains noms d'augments sont des phrases terminees par un point
    let an = |x: &Value| esc(s(&x["name"]).trim_end_matches('.'));
    let aug3: Vec<String> = augs.iter().take(3).map(an).collect();
    let mut b = String::new();
    let mut qa: Vec<(String, String)> = vec![];

    if !augs.is_empty() {
        let rows: Vec<String> = augs.iter().map(|x| format!("<tr>{}{}{}</tr>", name_th(&icon("aug", &vid(&x["id"]), 28, ""), &an(x)), rate_td(Some(f(&x["pick"])), 100.0, ""), games_td(f(&x["g"]), ""))).collect();
        let tb = tbl(&mh_augs(name), &[("Augment", ""), h_pick(), (t("Parties", "Games"), " class=\"n\"")], &rows, "");
        b.push_str(&panel("h2", "augments", &mh_augs(name), "", &tb, ""));
        let li: Vec<String> = augs.iter().take(3).map(|x| format!("{} ({})", an(x), pct(f(&x["pick"])))).collect();
        let ans = if crate::i18n::en() { format!("The most picked by {n} players: {}.", li.join(", ")) } else { format!("Les plus choisis par les joueurs {} : {}.", de(name), li.join(", ")) };
        qa.push((l!("Quels augments prendre sur {n} en {mf} ?", "Which augments to take on {n} in {mf}?"), ans));
    }
    if !core.is_empty() {
        let wr = core.iter().any(|x| x.get("wr").is_some());
        let (h_item, h_built, h_games) = ((t("Objet", "Item"), ""), (t("Construit", "Built"), " class=\"n\""), (t("Parties", "Games"), " class=\"n\""));
        let head: Vec<(&str, &str)> = if wr { vec![h_item, h_built, h_wr(), h_games] } else { vec![h_item, h_built, h_games] };
        let rows: Vec<String> = core
            .iter()
            .map(|x| {
                let w = if wr { wr_td(f(&x["wr"]), f(&x["g"]), None) } else { String::new() };
                format!("<tr>{}{}{w}{}</tr>", name_th(&icon("item", &vid(&x["id"]), 28, ""), &esc(s(&x["name"]))), rate_td(Some(f(&x["pick"])), 100.0, ""), games_td(f(&x["g"]), ""))
            })
            .collect();
        let best = core.iter().filter(|x| f(&x["g"]) >= 30.0 && x.get("wr").is_some()).max_by(|a, b| f(&a["wr"]).partial_cmp(&f(&b["wr"])).unwrap_or(std::cmp::Ordering::Equal));
        let foot = best.map(|x| m_items_best(name, s(&x["name"]), f(&x["wr"]), f(&x["g"]))).unwrap_or_default();
        b.push_str(&panel("h2", "objets-mode", &mh_items(name, mf), "", &tbl(&mh_items(name, mf), &head, &rows, ""), &foot));
        let li: Vec<String> = core
            .iter()
            .filter(|x| x["boots"] != true)
            .take(3)
            .map(|x| if wr { l!("{} (construit dans {} des parties, {} de victoires)", "{} (built in {} of games, {} win rate)", esc(s(&x["name"])), pct(f(&x["pick"])), pct(f(&x["wr"]))) } else { format!("{} ({})", esc(s(&x["name"])), pct(f(&x["pick"]))) })
            .collect();
        qa.push((
            if arena { l!("Quels objets construire sur {n} en Arena ?", "What items to build on {n} in Arena?") } else { l!("Quel est le meilleur build {n} en {mf} ?", "What's the best {n} build in {mf}?") },
            l!("Objets les plus construits sur {} parties, hors bottes : {}.", "Most built items over {} games, boots aside: {}.", int(f(&e["g"])), li.join(", ")),
        ));
    }
    if arena {
        b.push_str(m_no_wr());
    }
    if let (Some((i, tot)), false) = (pos, arena) {
        b.push_str(&format!("<h2>{}</h2>", mh_tier(name, mf)));
        let what = l!("{} de victoires", "a {} win rate", pct(f(&e["wr"])));
        b.push_str(&l!(
            "<p>Tier {} et {}e sur {tot} champions dans la <a href=\"/tierlist/{mode}\">tier list {mf}</a>, avec {what}. {n} apparaît dans {} des parties du mode.</p>",
            "<p>Tier {} and #{} of {tot} champions in the <a href=\"/tierlist/{mode}\">{mf} tier list</a>, with {what}. {n} shows up in {} of games in this mode.</p>",
            esc(s(&e["tier"])),
            i + 1,
            pct(f(&e["pr"]))
        ));
        let q = if crate::i18n::en() { format!("How strong is {n} in {mf}?") } else { format!("Quel est le niveau {} en {mf} ?", de(name)) };
        qa.push((q, l!("Tier {}, {}e sur {tot} champions, {what} sur {} parties.", "Tier {}, #{} of {tot} champions, {what} over {} games.", esc(s(&e["tier"])), i + 1, int(f(&e["g"])))));
    }
    if let Some((wr, role, roles)) = &ranked {
        b.push_str(&l!("<h2>{}</h2><p>En classé, {n} se joue {roles}.</p>", "<h2>{}</h2><p>In ranked, {n} is played {roles}.</p>", mh_ranked(name)));
        if !arena {
            let d = diff(f(&e["wr"]), *wr);
            qa.push((
                l!("Plus de victoires en {mf} qu'en classé pour {n} ?", "Does {n} win more in {mf} than in ranked?"),
                l!(
                    "{} : {} de victoires en {mf} contre {} en classé {}.",
                    "{}: {} win rate in {mf} against {} in ranked games {}.",
                    if d >= 0.5 { t("Oui", "Yes") } else if d <= -0.5 { t("Non", "No") } else { t("À peu près le même", "About the same") },
                    pct(f(&e["wr"])),
                    pct(*wr),
                    en_role(role)
                ),
            ));
        }
    }
    b.push_str(&faq(name, &qa));
    if crate::i18n::en() {
        b.push_str(&links(
            &format!("After the {n} {mf} build"),
            &[format!("<a href=\"/champion/{}\">{n} ranked build, runes included</a>", esc(key)), format!("<a href=\"/tierlist/{mode}\">All champions in {mf}</a>")],
        ));
    } else {
        b.push_str(&links(
            &format!("Après le build {mf} {}", de(name)),
            &[format!("<a href=\"/champion/{}\">Build classé {}, runes comprises</a>", esc(key), de(name)), format!("<a href=\"/tierlist/{mode}\">Tous les champions en {mf}</a>")],
        ));
    }

    let names: Vec<String> = core.iter().filter(|x| x["boots"] != true).take(1).map(|x| s(&x["name"]).to_string()).collect();
    let mut m = Meta::new(path, m_title(name, mode, mf), m_desc(name, mode, mf, e, &names));
    m.image = format!("/api/splash/{key}");
    m.h1 = m_h1(name, mf);
    m.pic = head_pic(s(&d["champ"]));
    m.aside = head_splash(s(&d["champ"]));
    m.tiles = if arena {
        tiles(&[(t("Présence", "Presence"), pct(f(&e["pr"])), ""), (t("Parties", "Games"), int(f(&e["g"])), "")])
    } else {
        m.badge = tier_badge(s(&e["tier"]));
        tiles(&[(t("Winrate", "Win rate"), pct(f(&e["wr"])), wr_class(f(&e["wr"]), f(&e["g"]))), (t("Pickrate", "Pick rate"), pct(f(&e["pr"])), ""), (t("Parties", "Games"), int(f(&e["g"])), "")])
    };
    m.answer = m_answer(name, mode, mf, e, &top, &aug3, if arena { None } else { pos }, ranked.as_ref().map(|(w, r, _)| (*w, r.as_str())));
    m.fresh = fresh_line(s(&d["patch"]), f(&e["g"]));
    m.crumbs = vec![(l!("Tier list {mf}", "{mf} tier list"), format!("/tierlist/{mode}")), (l!("{name} en {mf}", "{name} in {mf}"), m.path.clone())];
    m.body = b;
    m
}

/// page d'un mode (ARAM, Arena, Mayhem) avec sa regle d'indexation
fn mode_page(app: &App, key: &str, mode: &str) -> Option<Meta> {
    let d = app.tier.champion(key, mode, None, &app.dd)?;
    let ck = s(&d["key"]).to_string();
    let tl = app.tier.tierlist(mode, None, &app.dd);
    let all = arr(&tl["champs"]);
    let pos = all.iter().position(|c| s(&c["key"]) == ck).map(|p| (p, all.len()));
    let rk = app.tier.tierlist("ranked", None, &app.dd);
    let mut rr: Vec<&Value> = arr(&rk["champs"]).iter().filter(|c| s(&c["key"]) == ck).collect();
    rr.sort_by(|a, b| f(&b["pr"]).partial_cmp(&f(&a["pr"])).unwrap_or(std::cmp::Ordering::Equal));
    let ranked = rr.first().map(|c| {
        let roles: Vec<String> = rr
            .iter()
            .map(|c| l!("<a href=\"/champion/{}/ranked/{}\">{}</a> (tier {}, {} de victoires)", "<a href=\"/champion/{}/ranked/{}\">{}</a> (tier {}, {} win rate)", esc(&ck), s(&c["role"]), en_role(s(&c["role"])), esc(s(&c["tier"])), pct(f(&c["wr"]))))
            .collect();
        (f(&c["wr"]), s(&c["role"]).to_string(), roles.join(", "))
    });
    let mut m = other_mode(&d, mode, format!("/champion/{ck}/{mode}"), pos, ranked);
    // barre de controles (avant le compte des mots : son bouton y etait deja, rendu par live_button)
    let modes: Vec<&str> = ["aram", "arena", "mayhem"].into_iter().filter(|x| *x == mode || mode_entry(app, x, &ck).is_some()).collect();
    m.body = format!("{}{}", champ_controls(&ck, mode, &modes, &[], &m.body), m.body);
    let sc = app.tier.scope();
    let cur_ok = tl["patch"] == current_patch(app);
    let enough = f(&d["entry"]["g"]) >= ARAM_MIN && prose_words(&m) >= 300;
    let arena_ok = mode != "arena" || (sc["legacy"] != true && tl["patch"] == sc["patch"]);
    m.index = cur_ok && enough && arena_ok;
    m.updated = stamp(app);
    Some(m)
}

// ---------------------------------------------------------------- routes

pub async fn champion(State(app): St, h: HeaderMap, Path(p): Path<Vec<(String, String)>>) -> Response {
    let get = |k: &str| p.iter().find(|x| x.0 == k).map(|x| x.1.clone());
    let key = get("key").unwrap_or_default();
    if get("mode").as_deref() == Some("counters") {
        return counters_resp(&app, &h, &key);
    }
    let mode = mode_of(&get("mode").unwrap_or_default());
    if mode != "ranked" {
        return match mode_page(&app, &key, mode) {
            Some(m) => render(&app, &h, m),
            None => not_found(&app, &h),
        };
    }
    let role = get("role").filter(|r| ROLES.iter().any(|x| x.0 == r));
    let Some(d) = app.tier.champion(&key, mode, role.as_deref(), &app.dd) else {
        return not_found(&app, &h);
    };
    let ck = s(&d["key"]).to_string();
    // adresse canonique : /champion/X (poste principal), /champion/X/ranked/ROLE
    let main_role = |r: &str| app.tier.champion(&key, "ranked", None, &app.dd).map(|x| s(&x["entry"]["role"]) == r).unwrap_or(false);
    let (path, main) = match &role {
        None => (format!("/champion/{ck}"), true),
        Some(r) if main_role(r) => (format!("/champion/{ck}"), true),
        Some(r) => (format!("/champion/{ck}/ranked/{r}"), false),
    };
    let mut cx = ctx(&app, &ck, s(&d["entry"]["role"]));
    cx.abil = app.dd.abilities(s(&d["champ"])).await;
    let mut m = ranked(&d, &cx, path, main);
    m.updated = stamp(&app);
    render(&app, &h, m)
}

fn counters_resp(app: &App, h: &HeaderMap, key: &str) -> Response {
    let Some(d) = app.tier.champion(key, "ranked", None, &app.dd) else {
        return not_found(app, h);
    };
    let lane = lane(app, s(&d["key"]), s(&d["entry"]["role"]));
    let mut m = counters_page(&d, &lane);
    m.updated = stamp(app);
    render(app, h, m)
}

pub async fn counters(State(app): St, h: HeaderMap, Path(key): Path<String>) -> Response {
    counters_resp(&app, &h, &key)
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    fn champ(name: &str, role: &str, wr: f64, pick: f64) -> Value {
        serde_json::json!({
            "key": name.replace(['\'', ' '], ""), "name": name, "patch": "16.24", "scope": { "patch": "16.24", "band": "emerald_plus" }, "g": 6300,
            "n": { "detail": 6300, "skills": 6100, "start": 4900, "lvl": 4800, "paths": 2100 },
            "entry": { "role": role, "tier": "S", "wr": wr, "pr": 9.4, "br": 4.0, "g": 66813, "dwr": 0.7 },
            "roles": [{ "role": role, "tier": "S", "wr": wr, "pr": 9.4 }, { "role": "TOP", "tier": "C", "wr": 47.1, "pr": 0.3 }],
            "runes": { "keystones": [{ "name": "Électrocution", "pick": pick, "wr": 50.0, "g": 4863 }, { "name": "Comète arcanique", "pick": 10.0, "wr": 52.0, "g": 600 }], "secondary": [{ "name": "Sorcellerie", "pick": 75.0, "wr": 49.7 }] },
            "pages": [{ "perks": [8112, 5005], "names": ["Électrocution", "Goût du sang"], "pick": 53.6, "wr": 49.7, "g": 2329 }],
            "spells": [{ "spells": ["SummonerFlash", "SummonerDot"], "pick": 56.3, "wr": 49.4 }],
            "skills": [{ "order": "QWE", "pick": 89.6, "wr": 50.7 }],
            "lvl": [{ "seq": "QWEQQRQWQWR", "pick": 65.5, "wr": 50.8, "g": 3100 }],
            "start": [{ "items": [{ "name": "Anneau de Doran", "n": 1 }, { "name": "Potion de soin", "n": 2 }], "pick": 99.3, "wr": 50.3, "g": 4841 }],
            "paths": [{ "items": [{ "name": "Malfaisance" }, { "name": "Bottes de sorcier" }, { "name": "Coiffe de Rabadon" }], "pick": 21.0, "wr": 52.1, "g": 900 }],
            "items": { "core": [{ "name": "Malfaisance", "pick": 62.5, "wr": 50.2, "g": 3497 }, { "name": "Coiffe de Rabadon", "pick": 40.0, "wr": 54.2, "g": 2200 }], "boots": [{ "name": "Bottes de sorcier", "pick": 70.0, "wr": 50.1, "g": 3100 }] }
        })
    }
    /// 16 adversaires : g de 300 a 2 550, winrate du champion de 42 a 57 %
    fn lane_fx() -> Lane {
        let opps = (0..16)
            .map(|i| {
                let g = 300.0 + i as f64 * 150.0;
                Opp::new(&format!("C{i}"), &format!("Champ{i}"), g, g * (42.0 + i as f64) / 100.0, 50.0, Some(-200.0 + i as f64 * 30.0))
            })
            .collect();
        Lane {
            opps,
            gold: [(120.0 * 5000.0, 5000.0), (310.0 * 4800.0, 4800.0)],
            duels: vec![("1-2".into(), 400.0, 380.0), ("3-5".into(), 900.0, 700.0), ("6-8".into(), 500.0, 650.0), ("14-18".into(), 30.0, 2.0)],
            fb: (2400.0, 5000.0),
            items: vec![("Sablier de Zhonya".into(), 900.0, 470.0, "3157".into()), ("Voile de la banshee".into(), 420.0, 230.0, String::new())],
        }
    }
    fn check(m: &Meta) {
        assert!(m.title.chars().count() <= 60, "title {}", m.title);
        assert!(m.desc.chars().count() <= 155, "desc {}", m.desc);
        let h = main_html(m);
        assert_eq!(h.matches("<h1").count(), 1);
        assert!(words(m) >= 300, "{} words", words(m));
        for bad in ['—', '–', '“', '”', '’'] {
            assert!(!h.contains(bad) && !m.title.contains(bad) && !m.desc.contains(bad), "{bad}");
        }
        assert!(!h.contains("FAQPage") && m.faq.is_empty());
        for bad in ["-0,0", "pts", "1 pièces", "partie de ARAM", "sorts dans l'ordre", "14 à 18", "11 à 13"] {
            assert!(!h.contains(bad) && !m.desc.contains(bad), "{bad} : {h}");
        }
    }
    /// texte visible d'une page entiere (titre, meta, contenu), sans balises
    fn text(m: &Meta) -> String {
        let mut t = format!("{} {} ", m.title, m.desc);
        let mut tag = false;
        for c in main_html(m).chars() {
            match c {
                '<' => tag = true,
                '>' => {
                    tag = false;
                    t.push(' ')
                }
                _ if !tag => t.push(c),
                _ => {}
            }
        }
        t
    }
    /// aucun pronom, adjectif ou participe genre pour un champion
    pub(crate) fn no_gender(t: &str) {
        let t = format!(" {} ", t.replace(['.', ',', ':', ';', '(', ')', '?'], " "));
        for bad in [" il ", " Il ", " elle ", " Elle ", " ils ", " elles ", "-t-il", "-t-elle", " le bat", "qui le ", "contre lui", " lui ", " battu", " battue", " seul ", " seule ", "finit premier", "finit première", "est-il", "est-elle"] {
            assert!(!t.contains(bad), "« {bad} » dans : {t}");
        }
    }

    #[test]
    fn build_page() {
        let cx = Ctx { lane: lane_fx(), ranks: vec![("fer-bronze", 48.0, 900.0), ("argent", 49.0, 900.0), ("or", 50.0, 900.0), ("diamant", 52.0, 900.0), ("master", 53.0, 700.0)], aram: Some((52.3, 345.0)), arena: Some((4.1, 1001.0)), otp: Value::Null, otp_players: vec![], otp_games: vec![], n_otp: 0.0, n_videos: 0, champ_id: String::new(), abil: vec![], rank_role: None, trees: vec![], rune_names: vec![], trend: vec![] };
        let m = ranked(&champ("Ahri", "MIDDLE", 50.6, 87.0), &cx, "/champion/Ahri".into(), true);
        check(&m);
        assert!(m.index && m.answer.starts_with("Avec 50,6 % de victoires"));
        // le chiffre de rune dit de combien de parties il vient, et n'est pas repete trois fois
        assert!(m.answer.contains("des 6\u{202f}300 parties dont nous avons le détail des runes"), "{}", m.answer);
        assert!(main_html(&m).matches("87,0 %").count() <= 2);
        assert!(m.body.contains("/matchup/ahri-vs-c0/mid") && m.body.contains("/champion/Ahri/counters"));
        assert!(m.body.contains("Comment jouer Ahri en mid"));
        // la phrase d'ouverture suit les chiffres
        let m2 = ranked(&champ("Zed", "MIDDLE", 53.0, 60.0), &cx, "/champion/Zed".into(), true);
        assert!(m2.answer.starts_with("Zed gagne") && m2.answer.contains("deux runes"));
        let long = ranked(&champ("Nunu & Willump", "JUNGLE", 47.0, 90.0), &cx, "/champion/Nunu".into(), true);
        assert!(long.title.chars().count() <= 60);
        assert!(!text(&long).replace("l'écart d'or par voie", "").contains(" voie"), "{}", text(&long));
        let bot = ranked(&champ("Jinx", "BOTTOM", 51.0, 90.0), &cx, "/champion/Jinx".into(), true);
        assert!(bot.title.contains("ADC") && bot.answer.contains("en bot") && !bot.answer.contains("ADC"));
    }

    #[test]
    fn counters_nommes_au_dessus_de_1000() {
        let m = counters_page(&champ("Ahri", "MIDDLE", 50.6, 87.0), &lane_fx());
        check(&m);
        // Champ0 (300 parties) a le pire winrate pour Ahri mais ne peut pas etre nomme ; Champ5 (1 050) si
        assert!(!m.answer.contains("Champ0") && !m.desc.contains("Champ0"), "{}", m.answer);
        assert!(m.answer.contains("Champ5") && m.body.contains("Comment jouer contre Ahri"), "{}", m.answer);
        assert!(m.title.starts_with("Counter Ahri Mid"));
        // aucun counter a 1 000 parties : le plus solide est cite avec ses parties, sans superlatif
        let mut small = lane_fx();
        small.opps.retain(|o| o.g < 1000.0);
        let m = counters_page(&champ("Ahri", "MIDDLE", 50.6, 87.0), &small);
        assert!(m.answer.starts_with("Aucun adversaire affronté plus de 1\u{202f}000 fois") && !m.answer.contains("le plus net"), "{}", m.answer);
    }

    #[test]
    fn aucun_pronom_genre() {
        let cx = Ctx { lane: lane_fx(), ranks: vec![("fer-bronze", 48.0, 900.0), ("argent", 49.0, 900.0), ("or", 50.0, 900.0), ("diamant", 54.0, 900.0), ("master", 55.0, 700.0)], aram: Some((52.3, 345.0)), arena: Some((4.1, 1001.0)), otp: Value::Null, otp_players: vec![], otp_games: vec![], n_otp: 0.0, n_videos: 0, champ_id: String::new(), abil: vec![], rank_role: None, trees: vec![], rune_names: vec![], trend: vec![] };
        let roles = [("Ahri", "MIDDLE"), ("Jinx", "BOTTOM"), ("Camille", "TOP"), ("Caitlyn", "BOTTOM"), ("Kai'Sa", "BOTTOM"), ("Leona", "UTILITY"), ("Yasuo", "MIDDLE"), ("Lee Sin", "JUNGLE"), ("Garen", "TOP"), ("Thresh", "UTILITY")];
        for (i, (name, role)) in roles.iter().enumerate() {
            let wr = 46.0 + i as f64; // ouvertures et tournures differentes selon le winrate
            no_gender(&text(&ranked(&champ(name, role, wr, 60.0 + i as f64 * 4.0), &cx, format!("/champion/{name}"), true)));
            no_gender(&text(&counters_page(&champ(name, role, wr, 87.0), &lane_fx())));
            let mut d = champ(name, role, wr, 90.0);
            d["entry"] = serde_json::json!({ "tier": "S", "wr": wr + 3.0, "g": 425, "pr": 13.0 });
            for mode in ["aram", "arena"] {
                no_gender(&text(&other_mode(&d, mode, format!("/champion/{name}/{mode}"), Some((3, 120)), Some((wr, role.to_string(), "au top".into())))));
            }
        }
    }

    #[test]
    fn aram_page() {
        let mut d = champ("Jinx", "BOTTOM", 52.0, 90.0);
        d["entry"] = serde_json::json!({ "tier": "S", "wr": 54.1, "g": 425, "pr": 13.0 });
        d["items"]["core"] = serde_json::json!((0..10).map(|i| serde_json::json!({ "name": format!("Objet numéro {i}"), "pick": 60.0 - i as f64 * 5.0, "wr": 50.0 + i as f64 * 0.4, "g": 250 - i * 20, "boots": i == 0 })).collect::<Vec<_>>());
        let m = other_mode(&d, "aram", "/champion/Jinx/aram".into(), Some((3, 120)), Some((51.0, "BOTTOM".into(), "en bot (tier S, 51,0 % de victoires)".into())));
        check(&m);
        assert!(m.answer.contains("3,1 points de plus"), "{}", m.answer);
        // bottes hors de la meta et de la reponse
        assert!(!m.desc.contains("numéro 0") && m.desc.contains("numéro 1"), "{}", m.desc);
        // Arena : taux de selection seulement
        let a = other_mode(&d, "arena", "/champion/Jinx/arena".into(), Some((3, 120)), None);
        assert!(!main_html(&a).contains("place moyenne") && !main_html(&a).contains("premières places"));
        let low = { let mut x = d.clone(); x["entry"]["wr"] = serde_json::json!(48.0); x };
        assert!(other_mode(&low, "aram", "/x".into(), Some((3, 120)), None).answer.contains("d'ARAM"));
    }

    /// pages en anglais : aucun reste de francais dans le texte visible (les noms des donnees de test sont francais)
    #[test]
    fn pages_en_anglais() {
        crate::i18n::sync_scope(true, || {
            let cx = Ctx { lane: lane_fx(), ranks: vec![("fer-bronze", 48.0, 900.0), ("argent", 49.0, 900.0), ("or", 50.0, 900.0), ("diamant", 52.0, 900.0), ("master", 53.0, 700.0)], aram: Some((52.3, 345.0)), arena: Some((4.1, 1001.0)), ..Default::default() };
            let fr = |m: &Meta| {
                let t = text(m);
                for bad in [" parties", "victoires", " sur ", " contre ", " des ", " et ", " à ", "Questions fréquentes", "Objets", "niveau", "pièce", " point ", "il y a"] {
                    assert!(!t.contains(bad), "« {bad} » : {t}");
                }
                if std::env::var("SHOW_EN").is_ok() {
                    println!("\n==== {}\n{}\n{}\n", m.path, m.answer, t);
                }
            };
            let m = ranked(&champ("Ahri", "MIDDLE", 50.6, 87.0), &cx, "/champion/Ahri".into(), true);
            check(&m);
            assert!(m.answer.starts_with("At a 50.6% win rate") && m.title.starts_with("Ahri Mid build"), "{} | {}", m.answer, m.title);
            assert!(m.body.contains("Iron and Bronze") && m.body.contains("aria-label=\"Game mode\""));
            fr(&m);
            fr(&ranked(&champ("Lee Sin", "JUNGLE", 47.0, 90.0), &cx, "/champion/LeeSin".into(), true));
            let c = counters_page(&champ("Ahri", "MIDDLE", 50.6, 87.0), &lane_fx());
            check(&c);
            assert!(c.title.starts_with("Ahri Mid counters") && c.answer.contains("Champ5"), "{}", c.title);
            fr(&c);
            let mut d = champ("Jinx", "BOTTOM", 52.0, 90.0);
            d["entry"] = serde_json::json!({ "tier": "S", "wr": 54.1, "g": 425, "pr": 13.0 });
            let a = other_mode(&d, "aram", "/champion/Jinx/aram".into(), Some((3, 120)), Some((51.0, "BOTTOM".into(), "in bot lane".into())));
            assert!(a.answer.contains("3.1 points higher"), "{}", a.answer);
            fr(&a);
            fr(&other_mode(&d, "arena", "/champion/Jinx/arena".into(), Some((3, 120)), None));
        });
        // le francais ne bouge pas hors de la portee anglaise
        assert!(points(2.1) == "2,1 points" && band("1-2") == "1 et 2");
    }

    #[test]
    fn petits_outils() {
        assert_eq!(mu_url("Zed", "Ahri", "MIDDLE"), "/matchup/ahri-vs-zed/mid");
        assert_eq!(mu_url("Ahri", "Zed", "BOTTOM"), "/matchup/ahri-vs-zed/adc");
        assert_eq!(band("1-2"), "1 et 2");
        assert_eq!(band("14-18"), "14 à 18");
        assert_eq!((gold(-0.3), gold(12.4), pieces(1.0), pieces(-70.0)), ("0".into(), "+12".into(), "1 pièce d'or".into(), "70 pièces d'or".into()));
        assert_eq!((points(1.34), points(2.1), points(-0.04), spt(-0.04)), ("1,3 point".into(), "2,1 points".into(), "0 point".into(), "0".into()));
        // ecart calcule sur les chiffres affiches (49,5 et 50,9 -> 1,4)
        assert_eq!(points(diff(50.94, 49.46)), "1,4 point");
        assert!(wilson_lb(600.0, 1000.0) > wilson_lb(65.0, 100.0));
    }
}
