//! /champion/:key (build du poste principal), /champion/:key/counters, /champion/:key/ranked/:role,
//! /champion/:key/aram|arena|mayhem
//!
//! En tete : les textes (titres, phrases, FAQ), qui changent selon les chiffres. En dessous : les donnees.
//! Regles de texte : aucun pronom ni accord au masculin ou au feminin pour un champion (on repete le nom ou
//! on tourne la phrase autrement) ; chaque chiffre de runes, objets, sorts ou competences dit de combien de
//! parties il vient ; un adversaire n'est NOMME (reponse, meta, FAQ) qu'au-dessus de NAME_MIN parties de voie.

use super::*;
use crate::i18n::t;
use crate::tier::{wilson_lb, MU_ROW_MIN, PATHS_MIN, WINDOW};
use axum::extract::Path;
use std::collections::HashMap;

/// parties minimales dans un mode (ARAM, Arena) au patch en cours pour que la page soit indexee
pub(crate) const ARAM_MIN: f64 = 300.0;
/// mots de texte suivi d'une page Arena ou Mayhem indexee
const PROSE_MIN: usize = 300;
/// parties de voie minimales (patch actuel + precedent, tier::WINDOW) pour nommer un adversaire dans une reponse, une
/// meta ou une FAQ : le seuil du tableau. 16/12/2026 : 1 000 sur un seul patch ne nommait aucun counter (Garen : un
/// seul a 150) ; a 100 parties l'intervalle a 95 % fait environ ±10 points, d'ou le classement par borne basse et le
/// nombre de parties ecrit a cote de chaque nom.
pub(crate) const NAME_MIN: f64 = MU_ROW_MIN;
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
/// adresse du build d'un champion a un poste : /champion/X au poste principal, sinon /champion/X/ranked/ROLE
fn role_href(key: &str, role: &str, main: &str) -> String {
    if role == main { format!("/champion/{}", esc(key)) } else { format!("/champion/{}/ranked/{role}", esc(key)) }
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
// ---------------------------------------------------------------- composants de la fiche (r-champion.css, prefixe cp-)

/// parties d'une ligne (absentes des donnees pour certains tableaux : la couleur du winrate reste alors pleine)
fn games_of(x: &Value) -> f64 {
    x["g"].as_f64().unwrap_or(f64::MAX)
}
/// teinte d'une bande : celle du champion, tournee de `d` degres (les fonds changent par etapes, sans quitter le ton)
fn hue(id: &str, d: i64) -> i64 {
    (super::tone(id) + d).rem_euclid(360)
}
/// barre d'une part (0 a 100), a la teinte de la page
fn bar(v: f64) -> String {
    format!("<i class=\"cp-bar\" style=\"--v:{:.1}%\" aria-hidden=\"true\"></i>", v.clamp(0.0, 100.0))
}
/// section de la fiche : titre, phrase sur la source des chiffres, contenu
fn sec(id: &str, title: &str, lead: &str, body: &str) -> String {
    let lead = if lead.is_empty() { String::new() } else { format!("<div class=\"cp-lead\">{lead}</div>") };
    format!("<section class=\"cp-s\" id=\"{id}\" aria-labelledby=\"{id}-t\"><header class=\"cp-h\"><h2 id=\"{id}-t\">{title}</h2>{lead}</header>{body}</section>")
}
/// la meme section dans une bande d'un bord a l'autre, a sa teinte
fn in_band(section: String, h: i64) -> String {
    section.replacen("class=\"cp-s\"", &format!("class=\"cp-s band\" style=\"--h:{h}\""), 1)
}
/// ligne d'une liste (runes, sorts, competences, departs, bottes) : icones, nom, part et parties, barre de la part,
/// winrate a droite, colore par l'echelle
fn rl(icons: &str, name: &str, x: &Value, games: bool) -> String {
    let p = f(&x["pick"]);
    let sub = if games && x["g"].is_number() { l!("{} des parties · {}", "{} of games · {}", pct(p), int(f(&x["g"]))) } else { l!("{} des parties", "{} of games", pct(p)) };
    format!(
        "<li><span class=\"cp-ic\">{icons}</span><span class=\"cp-rt\"><b>{name}</b><small>{sub}</small>{}</span><b class=\"cp-rv num {}\">{}</b></li>",
        bar(p),
        wr_class(f(&x["wr"]), games_of(x)),
        pct(f(&x["wr"]))
    )
}
/// liste de lignes rl sous un sous-titre ; rien si aucune ligne
fn rls(h: &str, rows: &[String]) -> String {
    if rows.is_empty() {
        return String::new();
    }
    format!("<div class=\"cp-l\"><div class=\"cp-lh\"><h3>{h}</h3><span>{}</span></div><ul class=\"cp-rs\">{}</ul></div>", t("Victoires", "Win rate"), rows.concat())
}
/// tuile d'objet ou d'augment : icone, nom, winrate (absent en Arena, regle Riot : la part prend sa place), part, parties
fn tile(icons: &str, x: &Value, name: &str, wr: bool) -> String {
    let (p, g) = (f(&x["pick"]), int(f(&x["g"])));
    let (big, sub) = if wr {
        (
            format!("<b class=\"num {}\">{}</b> <small>{}</small>", wr_class(f(&x["wr"]), games_of(x)), pct(f(&x["wr"])), t("de victoires", "win rate")),
            l!("{} des parties · {g}", "{} of games · {g}", pct(p)),
        )
    } else {
        (format!("<b class=\"num\">{}</b> <small>{}</small>", pct(p), t("des parties", "of games")), l!("{g} parties", "{g} games"))
    };
    format!("<li><span class=\"cp-ic\">{icons}</span><b class=\"cp-in\">{name}</b><span class=\"cp-iv\">{big}</span><small class=\"cp-ig\">{sub}</small>{}</li>", bar(p))
}
/// grille de tuiles : le nombre de colonnes est choisi pour qu'aucune rangee ne finisse sur une case seule
fn tiles_grid(li: &[String]) -> String {
    let n = match li.len() {
        x @ 0..=5 => x,
        6 | 9 => 3,
        10 => 5,
        _ => 4,
    };
    format!("<ul class=\"cp-its\" style=\"--n:{n}\">{}</ul>", li.concat())
}
/// bande blanche des chiffres cles, sous le bandeau : (valeur en HTML, libelle)
fn kpis(h: i64, l: &[(String, &str)]) -> String {
    let li: String = l.iter().map(|(v, n)| format!("<li>{v}<small>{n}</small></li>")).collect();
    format!("<ul class=\"cp-kpi band tone-white\" style=\"--h:{h}\">{li}</ul>")
}
fn big(cls: &str, v: String) -> String {
    format!("<b class=\"num {cls}\">{v}</b>")
}
/// parties minimum (des one-tricks retenus) pour afficher leur build
const OTP_MIN: f64 = 30.0;
/// build des one-tricks : a gauche ce qu'ils jouent (rune cle, sorts, competences, objets, departs, ordres d'achat), a
/// droite leurs allies et adversaires (10 parties au moins) ; deux blocs de meme hauteur
fn otp_block(b: &Value, name: &str, cx: &Ctx) -> String {
    let g = f(&b["g"]);
    if g < OTP_MIN {
        return String::new();
    }
    let n = esc(name);
    let wrs = |wr: f64, g: f64| format!("<b class=\"num {}\">{}</b>", wr_class(wr, g), pct(wr));
    let row = |h: &str, inner: String| if inner.is_empty() { String::new() } else { format!("<div class=\"cp-dr\"><h3>{h}</h3><div>{inner}</div></div>") };
    let keys: String = arr(&b["keystones"]).iter().take(2).map(|k| format!("<span class=\"cp-ot\">{}<span><b>{}</b><small class=\"num\">{}</small></span></span>", icon("rune", &vid(&k["id"]), 40, ""), esc(s(&k["name"])), pct(f(&k["pick"])))).collect();
    let sp = arr(&b["spells"]).first().map(|x| format!("<span class=\"cp-ot\"><span class=\"cp-ic\">{}</span><small class=\"num\">{}</small></span>", arr(&x["spells"]).iter().map(|y| icon("spell", s(y), 40, spell_fr(s(y)))).collect::<String>(), pct(f(&x["pick"])))).unwrap_or_default();
    let sk = arr(&b["skills"]).first().map(|x| s(&x["order"])).filter(|o| !o.is_empty()).map(|o| format!("{}<span class=\"sr-only\">{}</span>", o.chars().map(|c| key_ic(cx, c)).collect::<Vec<_>>().join(THEN), order(o))).unwrap_or_default();
    let it: String = arr(&b["items"]["core"]).iter().chain(arr(&b["items"]["boots"]).iter().take(1)).map(|x| icon("item", &vid(&x["id"]), 44, s(&x["name"]))).collect();
    let sets = |k: &str, sep: &str| -> String {
        arr(&b[k])
            .iter()
            .take(3)
            .map(|x| {
                let ics = arr(&x["items"]).iter().map(|i| icon("item", &vid(&i["id"]), 36, s(&i["name"]))).collect::<Vec<_>>().join(sep);
                format!("<span class=\"cp-ot\"><span class=\"cp-ic\">{ics}</span><small>{} · {}</small></span>", games(f(&x["g"])), wrs(f(&x["wr"]), f(&x["g"])))
            })
            .collect()
    };
    let left = format!(
        "{}{}{}{}{}{}",
        row(t("Rune clé", "Keystone"), keys),
        row(t("Sorts", "Spells"), sp),
        row(t("Compétences", "Skills"), sk),
        row(t("Objets", "Items"), it),
        row(t("Départ", "Start"), sets("starts", "")),
        row(t("Ordre des objets", "Item order"), sets("paths", THEN))
    );
    let champs = |l: &Value| -> String {
        arr(l)
            .iter()
            .map(|c| l!("<li><a href=\"/champion/{}\">{}</a>{}<span class=\"sr-only\"> {} sur {}</span></li>", "<li><a href=\"/champion/{}\">{}</a>{}<span class=\"sr-only\"> {} over {}</span></li>", esc(s(&c["key"])), icon("champion", s(&c["champ"]), 56, s(&c["name"])), wrs(f(&c["wr"]), f(&c["g"])), esc(s(&c["name"])), games(f(&c["g"]))))
            .collect()
    };
    let right: String = [(t("Meilleurs alliés", "Best allies"), &b["with"]["best"]), (t("Contre qui ça gagne", "Wins against"), &b["foes"]["easy"]), (t("Contre qui ça perd", "Loses against"), &b["foes"]["hard"])]
        .iter()
        .map(|(h, l)| {
            let x = champs(l);
            if x.is_empty() { x } else { format!("<div><h3>{h}</h3><ul class=\"cp-op\">{x}</ul></div>") }
        })
        .collect();
    let right = if right.is_empty() { right } else { format!("<div class=\"a-panel cp-ob\">{right}</div>") };
    sec(
        "otp",
        &if crate::i18n::en() { format!("{n} <em>OTP build</em>") } else { format!("Build des OTP <em>{}</em>", de(name)) },
        &if crate::i18n::en() {
            format!("<p>Based on the {} highest-ranked, most dedicated {n} one-tricks: {} ranked game{}, {} win rate.</p>", int(f(&b["nTop"])), int(g), if g == 1.0 { "" } else { "s" }, pct(f(&b["wr"])))
        } else {
            format!("<p>D'après les {} one-tricks les plus haut classés et les plus assidus sur {n}, {} classées, {} de victoires.</p>", int(f(&b["nTop"])), plural(g, "partie"), pct(f(&b["wr"])))
        },
        &format!("<div class=\"cp-2\"><div class=\"a-panel cp-oa\">{left}</div>{right}</div>"),
    )
}
/// fleche entre deux etapes (objets, competences)
const THEN: &str = "<i class=\"cp-then\" aria-hidden=\"true\">›</i>";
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
/// lignes visibles du tableau des dernieres parties ; les suivantes s'ouvrent au clic (sans script)
const OTP_ROWS: usize = 6;
/// classement des one-tricks (les trois premiers en cartes or, argent, bronze) et leurs dernieres parties ; rien sans
/// joueur ni partie
fn otp_tables(cx: &Ctx, name: &str) -> String {
    let n = esc(name);
    let mut out = String::new();
    if !cx.otp_players.is_empty() {
        let link = |o: &Value| format!("/p/{}/{}/{}", if s(&o["reg"]).is_empty() { "euw1" } else { s(&o["reg"]) }, urlencoding::encode(s(&o["n"])), urlencoding::encode(s(&o["t"])));
        // rang avec sa division (« DIAMOND I ») : l'embleme et le nom traduit viennent du rang seul
        let base = |o: &Value| s(&o["tier"]).split(' ').next().unwrap_or("").to_string();
        let tier_l = |o: &Value| {
            let b = base(o);
            s(&o["tier"]).replacen(&b, TIER_FR.iter().find(|x| x.0 == b).map(|x| t(x.1, x.2)).unwrap_or(&b), 1)
        };
        let lp = |o: &Value| if f(&o["lp"]) > 0.0 { format!(" <span class=\"num\">{} LP</span>", int(f(&o["lp"]))) } else { String::new() };
        let wr = |o: &Value| (wr_class(f(&o["wr"]), f(&o["g"]).max(10.0)), pct(f(&o["wr"])));
        let head = cx.otp_players.len() >= 3;
        let cards: String = cx
            .otp_players
            .iter()
            .take(if head { 3 } else { 0 })
            .enumerate()
            .map(|(i, o)| {
                let (c, w) = wr(o);
                let em = if s(&o["tier"]).is_empty() { String::new() } else { format!("<img class=\"cp-em\" src=\"/ranks/{}.png\" alt=\"\" width=\"84\" height=\"84\" loading=\"lazy\">", esc(&base(o))) };
                format!(
                    "<li class=\"p{0}\"><span class=\"pl-k\">#{0}</span>{em}<a class=\"pl-n\" href=\"{1}\">{2} <small>#{3}</small></a><span class=\"cp-pr\">{4}{5}</span><dl><div><dt>{6}</dt><dd class=\"num\">{7}</dd></div><div><dt>{8}</dt><dd class=\"num\">{9}</dd></div><div><dt>{10}</dt><dd class=\"num {c}\">{w}</dd></div></dl></li>",
                    i + 1,
                    link(o),
                    esc(s(&o["n"])),
                    esc(s(&o["t"])),
                    esc(&tier_l(o)),
                    lp(o),
                    l!("Parties sur {n}", "Games on {n}"),
                    int(f(&o["g"])),
                    t("Part de ses parties", "Share of games"),
                    pct(f(&o["share"])),
                    t("Victoires", "Win rate")
                )
            })
            .collect();
        let rows: Vec<String> = cx
            .otp_players
            .iter()
            .enumerate()
            .skip(if head { 3 } else { 0 })
            .map(|(i, o)| {
                let (c, w) = wr(o);
                let rk = if s(&o["tier"]).is_empty() { String::new() } else { format!("<span class=\"cp-rk1\"><img src=\"/ranks/mini/{}.svg\" alt=\"\" width=\"26\" height=\"24\">{}{}</span>", esc(&base(o)), esc(&tier_l(o)), lp(o)) };
                format!(
                    "<tr><td class=\"n a-rk\">{}</td><th scope=\"row\"><a class=\"a-champ\" href=\"{}\"><span>{} <small>#{}</small></span></a></th><td data-pri=\"2\">{rk}</td><td class=\"n\">{}</td><td class=\"n\" data-pri=\"2\">{}</td><td class=\"n cp-w {c}\"><b>{w}</b><i class=\"pl-b\" style=\"--w:{:.0}%\" aria-hidden=\"true\"></i></td></tr>",
                    i + 1,
                    link(o),
                    esc(s(&o["n"])),
                    esc(s(&o["t"])),
                    int(f(&o["g"])),
                    pct(f(&o["share"])),
                    f(&o["wr"])
                )
            })
            .collect();
        let np = cx.n_otp.max(cx.otp_players.len() as f64);
        let en = crate::i18n::en();
        let table = tbl_rows(
            &if en { format!("{n} one-tricks") } else { format!("One-tricks {}", de(name)) },
            &[("#", " class=\"n a-rk\""), (t("Joueur", "Player"), ""), (t("Rang", "Rank"), " data-pri=\"2\""), (&l!("Parties sur {n}", "Games on {n}"), " class=\"n\""), (t("Part de ses parties", "Share of games"), " class=\"n\" data-pri=\"2\""), (t("Victoires", "Win rate"), " class=\"n\"")],
            &rows,
            " cp-ott",
        );
        out.push_str(&sec(
            "one-tricks",
            &if en { format!("{n} <span class=\"cp-nb\">one-tricks:</span> <em>leaderboard</em>") } else { format!("<span class=\"cp-nb\">One-tricks</span> {}\u{a0}: <em>classement</em>", de(name)) },
            &if en {
                format!("<p>{} player{} tracked · at least 40% of their games on {n} · ranked by rank and games on {n} combined</p>", int(np), if np == 1.0 { "" } else { "s" })
            } else {
                format!("<p>{} suivis · au moins 40 % de leurs parties sur {n} · classés par rang et par nombre de parties sur {n}</p>", plural(np, "joueur"))
            },
            &format!("{}{}", if cards.is_empty() { cards } else { format!("<ol class=\"pod cp-pod\">{cards}</ol>") }, if table.is_empty() { table } else { format!("<div class=\"a-panel cp-t\">{table}</div>") }),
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
                let vs = if s(&g["vsImg"]).is_empty() { String::new() } else { l!("{}<small>contre {}</small>", "{}<small>vs {}</small>", icon("champion", s(&g["vsImg"]), 36, ""), esc(s(&g["vsName"]))) };
                let runes: String = arr(&g["runes"]).iter().map(|r| tip_img(icon("rune", &vid(&r["id"]), 32, ""), s(&r["name"]), &tid())).collect();
                let spells: String = arr(&g["spellIds"]).iter().map(|x| icon("spell", s(x), 32, spell_fr(s(x)))).collect();
                let items: String = arr(&g["its"])
                    .iter()
                    .map(|x| {
                        let lab = match x["t"].as_i64() {
                            Some(t) if t >= 0 => format!("{} · {t} min", s(&x["name"])),
                            _ => s(&x["name"]).to_string(),
                        };
                        tip_img(icon("item", &vid(&x["id"]), 34, ""), &lab, &tid())
                    })
                    .collect();
                format!(
                    "<tr class=\"{0}\"><td><b class=\"{0}\">{1}</b><small>{2}</small></td><th scope=\"row\">{3}<small>{reg}</small></th><td><span class=\"a-kda\">{4}<span class=\"s\"> / </span><span class=\"d\">{5}</span><span class=\"s\"> / </span><span class=\"a\">{6}</span></span></td><td data-pri=\"2\"><span class=\"cp-vs\">{vs}</span></td><td data-pri=\"2\"><span class=\"cp-ic\">{runes}{spells}</span></td><td class=\"cp-gi\"><span class=\"cp-ic\">{items}</span></td></tr>",
                    if win { "up" } else { "dn" },
                    if win { t("Victoire", "Victory") } else { t("Défaite", "Defeat") },
                    g["at"].as_i64().map(|a| ago_ms(a, now)).unwrap_or_default(),
                    esc(s(&g["n"])),
                    g["k"].as_i64().unwrap_or(0),
                    g["d"].as_i64().unwrap_or(0),
                    g["a"].as_i64().unwrap_or(0)
                )
            })
            .collect();
        let table = tbl_rows(
            &l!("Dernières parties des one-tricks sur {n}", "Latest {n} one-trick games"),
            &[(t("Résultat", "Result"), ""), (t("Joueur", "Player"), ""), ("KDA", ""), (t("Adversaire", "Opponent"), " data-pri=\"2\""), (t("Runes et sorts", "Runes and spells"), " data-pri=\"2\""), (t("Objets", "Items"), "")],
            &rows,
            " cp-gm",
        );
        let (ck, lab) = if rows.len() > OTP_ROWS + 1 {
            ("<input class=\"cp-more-i\" type=\"checkbox\" id=\"gm-more\">", l!("<label class=\"hb-more\" for=\"gm-more\">Voir les {} parties</label>", "<label class=\"hb-more\" for=\"gm-more\">Show all {} games</label>", rows.len()))
        } else {
            ("", String::new())
        };
        out.push_str(&sec(
            "otp-games",
            &l!("Dernières parties <em>des one-tricks sur {n}</em>", "Latest {n} <em>one-trick games</em>"),
            &format!("<p>{}</p>", if timed { t("objets dans l'ordre d'achat, minute dans la bulle", "items in purchase order, minute in the tooltip") } else { t("objets de fin de partie", "end-of-game items") }),
            &format!("<div class=\"a-panel cp-t\">{ck}{table}{lab}</div>"),
        ));
    }
    // videos : place reservee, remplie par le script (app.js videoShelf) ; seulement si le serveur en connait
    if cx.n_videos > 0 {
        out.push_str(&format!("<div id=\"vid-slot\" class=\"cp-vids band\" style=\"--h:{}\" data-champ=\"{}\" data-name=\"{n}\"></div>", hue(&cx.champ_id, 24), esc(&cx.champ_id)));
    }
    out
}
// ---------------------------------------------------------------- page de champion a la maniere de la reference
fn h_skills() -> &'static str {
    t("Sorts d'invocateur <em>et ordre des compétences</em>", "Summoner spells <em>and skill order</em>")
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
        .map(|(k, kind, file, nm)| format!("<li><img src=\"/api/img/{kind}/{}\" width=\"44\" height=\"44\" alt=\"{}\"><span>{k}</span></li>", esc(file), esc(nm)))
        .collect();
    l!("<ul class=\"cp-ab\" aria-label=\"Compétences\">{li}</ul>", "<ul class=\"cp-ab\" aria-label=\"Abilities\">{li}</ul>")
}
/// icone d'une competence par sa touche (Q, W, E, R), la lettre seule si l'icone manque
fn key_ic(cx: &Ctx, k: char) -> String {
    match cx.abil.iter().find(|a| a.0.starts_with(k)) {
        Some((_, kind, file, nm)) => format!("<span class=\"cp-key\"><img src=\"/api/img/{kind}/{}\" width=\"44\" height=\"44\" alt=\"{}\" loading=\"lazy\"><b>{k}</b></span>", esc(file), esc(nm)),
        None => format!("<kbd class=\"cp-key\">{k}</kbd>"),
    }
}
fn keys(cx: &Ctx, order: &str) -> String {
    order.chars().map(|c| key_ic(cx, c)).collect::<Vec<_>>().join(THEN)
}
/// ancres des sections presentes dans la page : barre collee sous l'en-tete au defilement (app.js allume la section lue)
fn champ_tabs(body: &str) -> String {
    let l: String = [
        ("dpm-build", "Build"),
        ("mu-cards", "Matchups"),
        ("otp", "OTPs"),
        ("runes", "Runes"),
        ("competences", t("Sorts et compétences", "Spells and skills")),
        ("objets", t("Objets", "Items")),
        ("augments", "Augments"),
        ("objets-mode", t("Objets", "Items")),
        ("one-tricks", "One-tricks"),
        ("rangs", t("Rangs", "Ranks")),
        ("jouer", t("Conseils", "Tips")),
    ]
    .iter()
    .filter(|(id, _)| body.contains(&format!("id=\"{id}\"")))
    .map(|(id, l)| format!("<a href=\"#{id}\">{l}</a>"))
    .collect();
    l!("<nav class=\"a-ctabs cp-nav\" aria-label=\"Sections de la page\">{l}</nav>", "<nav class=\"a-ctabs cp-nav\" aria-label=\"Page sections\">{l}</nav>")
}
/// chiffres cles d'une fiche classee : tier, place au poste, winrate (echelle), choix, bans, parties
fn kpi_strip(e: &Value, cx: &Ctx) -> String {
    let mut l: Vec<(String, &str)> = vec![(super::tier_shield(s(&e["tier"]), true), t("niveau", "tier"))];
    if let Some((i, n)) = cx.rank_role {
        l.push((big("", format!("{i}<i>\u{a0}/\u{a0}{n}</i>")), t("rang", "rank")));
    }
    l.push((big(wr_class(f(&e["wr"]), f(&e["g"])), pct(f(&e["wr"]))), t("winrate", "win rate")));
    l.push((big("", pct(f(&e["pr"]))), t("pickrate", "pick rate")));
    if let Some(br) = e["br"].as_f64() {
        l.push((big("", pct(br)), t("banrate", "ban rate")));
    }
    l.push((big("", int(f(&e["g"]))), t("parties", "games")));
    kpis(super::tone(&cx.champ_id), &l)
}
/// trois premiers objets du build : le chemin d'achat le plus joue s'il a assez de parties, sinon les plus construits
fn first3<'a>(d: &'a Value, path1: Option<&'a Value>) -> Vec<&'a Value> {
    match path1 {
        Some(p) => arr(&p["items"]).iter().collect(),
        None => arr(&d["items"]["core"]).iter().take(3).collect(),
    }
}
/// carte « build », lisible d'un coup d'oeil : onglets des pages de runes les plus jouees (rune cle et arbre secondaire,
/// ce qui les distingue, parties, winrate), chacune avec ses arbres complets (choisies allumees, autres estompees) ;
/// a droite sorts, ordre des competences, depart et bottes, puis les objets. Onglets en boutons radio : sans script.
fn build_card(d: &Value, cx: &Ctx, path1: Option<&Value>) -> String {
    let rname = |id: i64| cx.rune_names.iter().find(|x| x.0 == id).map(|x| x.1.clone()).unwrap_or_default();
    let ric = |id: i64, on: bool, px: u32| {
        format!("<img class=\"{}\" src=\"/api/img/rune/{id}.png\" width=\"{px}\" height=\"{px}\" alt=\"{}\">", if on { "on" } else { "off" }, if on { esc(&rname(id)) } else { String::new() })
    };
    let tree = |id: i64| cx.trees.iter().find(|t| t.0 == id).map(|t| t.1.clone()).unwrap_or_default();
    let pages = arr(&d["pages"]);
    let top_g = pages.first().map(|p| f(&p["g"])).unwrap_or(0.0);
    // variantes : jusqu'a 3 pages, chacune avec au moins 100 parties et 5 % des parties de la premiere
    // (aucune a 100 parties : la plus jouee seule, son nombre de parties est ecrit dans l'onglet)
    let vars: Vec<&Value> = pages.iter().enumerate().filter(|(i, p)| *i == 0 || f(&p["g"]) >= 100.0_f64.max(top_g * 0.05)).map(|x| x.1).take(3).collect();
    let perks_of = |p: &Value| -> Vec<i64> { arr(&p["perks"]).iter().filter_map(|x| x.as_i64()).collect() };
    let mut tabs = String::new();
    let mut radios = String::new();
    let mut trees = String::new();
    for (i, pg) in vars.iter().enumerate() {
        let perks = perks_of(pg);
        let prim = tree(pg["primary"].as_i64().unwrap_or(0));
        let sub = tree(pg["sub"].as_i64().unwrap_or(0));
        if prim.is_empty() || perks.is_empty() {
            continue;
        }
        // ce qui distingue cette page des autres : ses deux premieres runes qu'aucune autre n'a
        let own: Vec<String> = perks.iter().skip(1).take(5).filter(|x| vars.len() > 1 && vars.iter().enumerate().all(|(j, o)| j == i || !perks_of(o).contains(x))).take(2).map(|x| esc(&rname(*x))).filter(|x| !x.is_empty()).collect();
        let own = if own.is_empty() { String::new() } else { format!(" · {}", own.join(", ")) };
        radios.push_str(&format!("<input class=\"cp-vr\" type=\"radio\" name=\"bv\" id=\"bv{i}\"{}>", if i == 0 { " checked" } else { "" }));
        tabs.push_str(&format!(
            "<label for=\"bv{i}\"><span class=\"cp-ic\">{}{}</span><span class=\"cp-vt\"><b>{} · {}</b><small>{}{own}</small></span><b class=\"num {}\">{}</b></label>",
            ric(perks[0], true, 40),
            icon("rune", &vid(&pg["sub"]), 26, ""),
            esc(&rname(perks[0])),
            esc(&rname(pg["sub"].as_i64().unwrap_or(0))),
            games(f(&pg["g"])),
            wr_class(f(&pg["wr"]), f(&pg["g"])),
            pct(f(&pg["wr"]))
        ));
        let p_rows: String = prim
            .iter()
            .enumerate()
            .map(|(r, row)| format!("<div{}>{}</div>", if r == 0 { " class=\"k\"" } else { "" }, row.iter().map(|id| ric(*id, perks.contains(id), if r == 0 { 48 } else { 36 })).collect::<String>()))
            .collect();
        let s_rows: String = sub.iter().skip(1).map(|row| format!("<div>{}</div>", row.iter().map(|id| ric(*id, perks.contains(id), 32)).collect::<String>())).collect();
        // fragments : trois rangees de trois icones, le fragment choisi allume
        const SHARD_ROWS: [[i64; 3]; 3] = [[5008, 5005, 5007], [5008, 5010, 5001], [5011, 5013, 5001]];
        let chosen: Vec<i64> = perks.iter().skip(6).copied().collect();
        let sh: String = SHARD_ROWS
            .iter()
            .enumerate()
            .map(|(r, row)| {
                let on = |id: &i64| chosen.get(r) == Some(id);
                format!("<div class=\"sh\">{}</div>", row.iter().map(|id| format!("<img class=\"{}\" src=\"/api/img/rune/{id}.png\" width=\"24\" height=\"24\" alt=\"{}\">", if on(id) { "on" } else { "off" }, if on(id) { shard_fr(*id) } else { "" })).collect::<String>())
            })
            .collect();
        trees.push_str(&format!("<div class=\"cp-tr2\" data-v=\"{i}\"><div class=\"cp-tree\">{p_rows}</div><div class=\"cp-tree s\">{s_rows}{sh}</div></div>"));
    }
    // quatre reponses courtes, chacune avec sa part des parties et son winrate
    let fig = |x: &Value| format!("<small class=\"num\">{} <b class=\"{}\">{}</b></small>", pct(f(&x["pick"])), wr_class(f(&x["wr"]), games_of(x)), pct(f(&x["wr"])));
    let cell = |h: &str, inner: String, x: Option<&Value>| if inner.is_empty() { String::new() } else { format!("<div><h3>{h}</h3><div class=\"cp-ic\">{inner}</div>{}</div>", x.map(fig).unwrap_or_default()) };
    let first = |v: &'_ Value| arr(v).first().cloned();
    let (sp, sk, st, bo) = (first(&d["spells"]), first(&d["skills"]), first(&d["start"]), first(&d["items"]["boots"]));
    let cells = format!(
        "{}{}{}{}",
        cell(t("Sorts d'invocateurs", "Summoner spells"), sp.as_ref().map(|x| arr(&x["spells"]).iter().map(|y| icon("spell", s(y), 44, spell_fr(s(y)))).collect()).unwrap_or_default(), sp.as_ref()),
        cell(t("Ordre des compétences", "Skill order"), sk.as_ref().map(|x| keys(cx, s(&x["order"]))).unwrap_or_default(), sk.as_ref()),
        cell(t("Départ", "Starting items"), st.as_ref().map(|x| arr(&x["items"]).iter().map(|i| icon("item", &vid(&i["id"]), 44, s(&i["name"]))).collect()).unwrap_or_default(), st.as_ref()),
        cell(t("Bottes", "Boots"), bo.as_ref().map(|x| icon("item", &vid(&x["id"]), 44, s(&x["name"]))).unwrap_or_default(), bo.as_ref())
    );
    // les trois objets du coeur, nommes, puis les suivants au choix
    let core = arr(&d["items"]["core"]);
    let f3 = first3(d, path1);
    let ids: Vec<String> = f3.iter().map(|x| vid(&x["id"])).collect();
    let main: String = f3
        .iter()
        .map(|x| {
            // un chemin d'achat n'a que les noms : la part et le winrate viennent de la liste des objets finis
            let full = core.iter().find(|c| c["id"] == x["id"]).unwrap_or(x);
            format!("<li>{}<b>{}</b>{}</li>", icon("item", &vid(&x["id"]), 64, ""), esc(s(&x["name"])), if full["g"].is_number() { fig(full) } else { String::new() })
        })
        .collect();
    let rest: String = core.iter().filter(|x| !ids.contains(&vid(&x["id"]))).take(5).map(|x| format!("<li>{}{}</li>", icon("item", &vid(&x["id"]), 44, s(&x["name"])), fig(x))).collect();
    if trees.is_empty() && cells.is_empty() && main.is_empty() {
        return String::new();
    }
    let rest = if rest.is_empty() { rest } else { format!("<div><h3>{}</h3><ul class=\"cp-c5\">{rest}</ul></div>", t("Ensuite, au choix", "Then, pick from")) };
    format!(
        "<section class=\"cp-b\" id=\"dpm-build\" aria-label=\"{}\">{radios}<div class=\"cp-v\">{tabs}</div><div class=\"a-panel cp-bb\">{trees}<div class=\"cp-bc\"><div class=\"cp-4\">{cells}</div><div class=\"cp-i\"><div><h3>{}</h3><ol class=\"cp-c3\">{main}</ol></div>{rest}</div></div></div></section>",
        t("Build le plus joué", "Most played build"),
        t("Objets principaux", "Core items")
    )
}
/// « Matchups pour X » : grandes cartes (image et nom de l'adversaire, ecart avec le winrate moyen du champion, parties,
/// etat de la voie d'apres l'ecart d'or a 10 min), puis la liste complete
fn mu_cards(prey: &[&Opp], counters: &[&Opp], k: usize, key: &str, name: &str, role: &str, ewr: f64, h: i64, prose: &str) -> String {
    let card = |o: &&Opp| {
        let dlt = o.wr - ewr;
        let lane = match o.g10 {
            Some(g) if g >= 150.0 => t("<span class=\"cp-la up\">Bonne lane</span>", "<span class=\"cp-la up\">Good lane</span>"),
            Some(g) if g <= -150.0 => t("<span class=\"cp-la dn\">Mauvaise lane</span>", "<span class=\"cp-la dn\">Bad lane</span>"),
            Some(_) => t("<span class=\"cp-la\">Lane égale</span>", "<span class=\"cp-la\">Even lane</span>"),
            None => "",
        };
        l!(
            "<li><a href=\"{}\"><img src=\"/api/loading/{}?v={}\" width=\"308\" height=\"560\" alt=\"\" loading=\"lazy\" decoding=\"async\"><b class=\"cp-mn\">{}</b><b class=\"num {}\">{}{}</b><small class=\"num\">{}</small><span class=\"sr-only\">{} : {} de victoires pour {}</span>{lane}</a></li>",
            "<li><a href=\"{}\"><img src=\"/api/loading/{}?v={}\" width=\"308\" height=\"560\" alt=\"\" loading=\"lazy\" decoding=\"async\"><b class=\"cp-mn\">{}</b><b class=\"num {}\">{}{}</b><small class=\"num\">{}</small><span class=\"sr-only\">{}: {} win rate for {}</span>{lane}</a></li>",
            mu_url(key, &o.key, role),
            esc(&o.img),
            super::DDV,
            esc(&o.name),
            if dlt >= 0.0 { "up" } else { "dn" },
            if dlt >= 0.0 { "+" } else { "−" },
            pct(dlt.abs()),
            games(o.g),
            esc(&o.name),
            pct(o.wr),
            esc(name)
        )
    };
    let good: String = prey.iter().take(k).map(card).collect();
    let bad: String = counters.iter().take(k).map(card).collect();
    l!(
        "<section class=\"cp-s band cp-mu\" id=\"mu-cards\" style=\"--h:{h}\" aria-label=\"Matchups pour {}\"><header class=\"cp-h\"><h2 id=\"matchups\">{}</h2><div class=\"cp-lead\">{prose}</div></header><div class=\"cp-mg k{k}\" style=\"--k:{k}\"><div><h3 class=\"up\">Bon contre</h3><ul>{good}</ul></div><div><h3 class=\"dn\">Mauvais contre</h3><ul>{bad}</ul></div></div><a class=\"a-btn\" href=\"/champion/{}/counters\">Matchups pour {} : liste complète</a></section>",
        "<section class=\"cp-s band cp-mu\" id=\"mu-cards\" style=\"--h:{h}\" aria-label=\"{} matchups\"><header class=\"cp-h\"><h2 id=\"matchups\">{}</h2><div class=\"cp-lead\">{prose}</div></header><div class=\"cp-mg k{k}\" style=\"--k:{k}\"><div><h3 class=\"up\">Good against</h3><ul>{good}</ul></div><div><h3 class=\"dn\">Bad against</h3><ul>{bad}</ul></div></div><a class=\"a-btn\" href=\"/champion/{}/counters\">{} matchups: full list</a></section>",
        esc(name),
        h_mu(name),
        esc(key),
        esc(name)
    )
}
/// jour et mois d'un horodatage, sans l'annee : « 9 décembre », « December 9 »
fn day(ts: i64) -> String {
    let d = date_fr(ts);
    d.split_once(',').map(|x| x.0.to_string()).or_else(|| d.rsplit_once(' ').map(|x| x.0.to_string())).unwrap_or(d)
}
/// courbes des derniers jours (winrate, pickrate) : seulement avec au moins 3 photos sur au moins 2 jours
fn trend_charts(cx: &Ctx, name: &str) -> String {
    let t = &cx.trend;
    if t.len() < 3 || t.last().map(|x| x.0).unwrap_or(0) - t.first().map(|x| x.0).unwrap_or(0) < 2 * 86400 {
        return String::new();
    }
    let (d0, d1) = (day(t[0].0), day(t[t.len() - 1].0));
    let chart = |title: String, vals: Vec<f64>, wr: bool| -> String {
        let (lo, hi) = vals.iter().fold((f64::MAX, f64::MIN), |(a, b), v| (a.min(*v), b.max(*v)));
        let span = (hi - lo).max(0.5);
        let n = (vals.len() - 1).max(1) as f64;
        let y = |v: f64| 92.0 - (v - lo) / span * 84.0;
        let pts: String = vals.iter().enumerate().map(|(i, v)| format!("{:.2},{:.2}", i as f64 * 100.0 / n, y(*v))).collect::<Vec<_>>().join(" ");
        let (a, z) = (vals[0], *vals.last().unwrap_or(&0.0));
        let c = if wr { wr_class(z, 1000.0) } else { "" };
        let d = diff(z, a);
        let step = if d.abs() < 0.05 { String::new() } else { format!("<span class=\"num {}\">{}{}</span>", if !wr { "" } else if d > 0.0 { "up" } else { "dn" }, if d > 0.0 { "+" } else { "−" }, points(d)) };
        let marks = format!("<span class=\"num\" style=\"top:{:.0}%\">{}</span><span class=\"num\" style=\"top:{:.0}%\">{}</span>", y(hi), pct(hi), y(lo), pct(lo));
        l!(
            "<figure class=\"a-panel cp-tr\" role=\"img\" aria-label=\"{title} : de {} à {}\"><figcaption>{title}</figcaption><p><b class=\"num {c}\">{}</b>{step}</p><div class=\"cp-tg\"><svg viewBox=\"0 0 100 100\" preserveAspectRatio=\"none\" aria-hidden=\"true\"><polygon points=\"0,100 {pts} 100,100\"/><polyline points=\"{pts}\"/></svg>{marks}</div><div class=\"cp-td\"><span>{d0}</span><span>{d1}</span></div></figure>",
            "<figure class=\"a-panel cp-tr\" role=\"img\" aria-label=\"{title}: from {} to {}\"><figcaption>{title}</figcaption><p><b class=\"num {c}\">{}</b>{step}</p><div class=\"cp-tg\"><svg viewBox=\"0 0 100 100\" preserveAspectRatio=\"none\" aria-hidden=\"true\"><polygon points=\"0,100 {pts} 100,100\"/><polyline points=\"{pts}\"/></svg>{marks}</div><div class=\"cp-td\"><span>{d0}</span><span>{d1}</span></div></figure>",
            pct(a),
            pct(z),
            pct(z)
        )
    };
    let wr: Vec<f64> = t.iter().map(|x| x.1).collect();
    let pr: Vec<f64> = t.iter().filter_map(|x| x.2).collect();
    let en = crate::i18n::en();
    let mut c = chart(if en { format!("{} win rate over the last few days", esc(name)) } else { format!("Winrate {} des derniers jours", de(name)) }, wr, true);
    if pr.len() == t.len() {
        c.push_str(&chart(if en { format!("{} pick rate over the last few days", esc(name)) } else { format!("Pickrate {} des derniers jours", de(name)) }, pr, false));
    }
    format!("<div class=\"cp-trs\">{c}</div>")
}
/// winrate par rang : une colonne par rang, barre au-dessus ou au-dessous de la ligne des 50 %
fn rank_chart(ranks: &[(&'static str, f64, f64)]) -> String {
    let (lo, hi) = ranks.iter().fold((50.0f64, 50.0f64), |(a, b), r| (a.min(r.1), b.max(r.1)));
    let span = (hi - lo).max(2.0);
    let y = |v: f64| (hi - v) / span * 100.0;
    let li: String = ranks
        .iter()
        .map(|(k, wr, g)| {
            let c = wr_class(*wr, *g);
            format!(
                "<li><b class=\"num {c}\">{}</b><div class=\"cp-rb\" aria-hidden=\"true\"><i class=\"{c}\" style=\"--t:{:.1}%;--l:{:.1}%\"></i></div><img src=\"/ranks/mini/{}.svg\" alt=\"\" width=\"44\" height=\"40\" loading=\"lazy\"><span>{}</span><small class=\"num\">{}</small></li>",
                pct(*wr),
                y(wr.max(50.0)),
                ((wr - 50.0).abs() / span * 100.0).max(1.5),
                match *k {
                    "fer-bronze" => "BRONZE",
                    "argent" => "SILVER",
                    "or" => "GOLD",
                    "platine" => "PLATINUM",
                    "emeraude" => "EMERALD",
                    "diamant" => "DIAMOND",
                    _ => "MASTER",
                },
                rank_label(k),
                games(*g)
            )
        })
        .collect();
    format!("<ol class=\"a-panel cp-rk\" style=\"--n:{};--m:{:.1}%\">{li}</ol>", ranks.len(), y(50.0))
}
/// grille de montee des competences : 4 lignes (Q, W, E, R, avec l'icone et le nom de la competence) x niveaux
fn level_grid(cx: &Ctx, seq: &str) -> String {
    let lv: Vec<char> = seq.chars().collect();
    if lv.is_empty() {
        return String::new();
    }
    let head: String = (1..=lv.len()).map(|i| format!("<th scope=\"col\">{i}</th>")).collect();
    let rows: String = ['Q', 'W', 'E', 'R']
        .iter()
        .map(|k| {
            let cells: String = lv.iter().enumerate().map(|(i, c)| if c == k { format!("<td class=\"on{}\">{}</td>", if *k == 'R' { " r" } else { "" }, i + 1) } else { "<td></td>".into() }).collect();
            let nm = cx.abil.iter().find(|a| a.0.starts_with(*k)).map(|a| esc(&a.3)).unwrap_or_default();
            format!("<tr><th scope=\"row\"><span class=\"cp-lk\">{}<span>{nm}</span></span></th>{cells}</tr>", key_ic(cx, *k))
        })
        .collect();
    format!("<table class=\"cp-lv\"><caption class=\"sr-only\">{}</caption><thead><tr><td></td>{head}</tr></thead><tbody>{rows}</tbody></table>", t("Compétence montée à chaque niveau", "Skill leveled at each level"))
}
fn links(title: &str, l: &[String]) -> String {
    format!("<h2>{title}</h2><ul>{}</ul>", l.iter().map(|x| format!("<li>{x}</li>")).collect::<String>())
}
/// mots visibles de <main> (sans balises)
#[cfg_attr(not(test), allow(dead_code))]
pub(crate) fn words(m: &Meta) -> usize {
    count_words(&main_html(m))
}
/// mots de texte suivi : sans les tableaux, les tuiles ni le fil d'Ariane (regle d'indexation des pages de mode)
fn prose_words(m: &Meta) -> usize {
    let mut h = main_html(m);
    for (a, b) in [("<table", "</table>"), ("<nav", "</nav>"), ("<ul class=\"cp-its\"", "</ul>"), ("<ul class=\"cp-kpi", "</ul>"), ("<span class=\"a-tier", "</span>")] {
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

fn t_title(name: &str, rft: &str, p: &str) -> String {
    fit(
        vec![
            l!("Build {name} {rft} {p} : runes et objets | ATMapp", "{name} {rft} build {p}: runes and items | ATMapp"),
            l!("Build {name} {rft} {p} | ATMapp", "{name} {rft} build {p} | ATMapp"),
            l!("Build {name} {rft} | ATMapp", "{name} {rft} build | ATMapp"),
        ],
        60,
    )
}
fn t_desc(name: &str, er: &str, p: &str, wr: f64, g: f64, tier: &str, ks: &str, item: &str) -> String {
    let d = de(name).replace("&amp;", "&");
    let best = l!("Meilleur build {d} {er}, patch {p} : ", "Best {name} build {er}, patch {p}: ");
    let head = l!("{} de victoires sur {} parties classées, tier {tier}", "{} win rate over {} ranked games, tier {tier}", pct(wr), int(g));
    let ks_it = match (ks.is_empty(), item.is_empty()) {
        (false, false) => l!(". {ks} en rune principale, {item} en premier objet.", ". {ks} keystone, {item} as first item."),
        (false, true) => l!(". {ks} en rune principale.", ". {ks} keystone."),
        _ => ".".into(),
    };
    let old = l!("{} de victoires pour {name} {er} sur {} parties classées, tier {tier}", "{name} {er}: {} win rate over {} ranked games, tier {tier}", pct(wr), int(g));
    fit(vec![format!("{best}{head}{ks_it}"), format!("{old}{ks_it}"), format!("{best}{head}."), format!("{old}.")], 155)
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
        return format!("{} runes <em>{}</em>", esc(name), en_role(role));
    }
    format!("Runes {} <em>{}</em>", de(name), en_role(role))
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
    let sh = if shards.is_empty() { String::new() } else { format!("<p class=\"cp-sh\"><span class=\"sr-only\">{}</span>{}</p>", t("Fragments : ", "Shards: "), shards.iter().map(|x| format!("<span>{x}</span>")).collect::<String>()) };
    let w = format!("<b class=\"num {}\">{}</b>", wr_class(wr, g), pct(wr));
    l!("<li>{vis}<p><b>{}</b>. Jouée dans {} des pages, {w} de victoires sur {} parties.</p>{sh}</li>", "<li>{vis}<p><b>{}</b>. Played in {} of pages, {w} win rate over {} games.</p>{sh}</li>", names.join(", "), pct(pick), int(g))
}
/// icones d'une page de runes : rune cle, trois runes de l'arbre principal, puis l'arbre secondaire et ses deux runes
fn rune_vis(pg: &Value) -> String {
    let p: Vec<String> = arr(&pg["perks"]).iter().filter_map(|x| x.as_i64()).map(|x| x.to_string()).collect();
    if p.len() < 6 {
        return String::new();
    }
    let minor = |r: std::ops::Range<usize>| r.map(|i| icon("rune", &p[i], 44, s(&pg["names"][i]))).collect::<String>();
    let sub = pg["sub"].as_i64().map(|x| icon("rune", &x.to_string(), 30, "")).unwrap_or_default();
    format!("<div class=\"cp-rn\" aria-hidden=\"true\">{}{}<i></i>{sub}{}</div>", icon("rune", &p[0], 64, s(&pg["names"][0])), minor(1..4), minor(4..6))
}
fn h_items(name: &str) -> String {
    if crate::i18n::en() {
        return format!("{} items: <em>starting items, build order, boots</em>", esc(name));
    }
    format!("Objets {}\u{a0}: <em>départ, ordre d'achat, bottes</em>", de(name))
}
fn t_items_base(ndet: f64, nstart: f64, npaths: f64, core: &[Value]) -> String {
    let mut p = l!("<p>Objets finis et bottes relevés sur les {} parties dont nous avons le détail des objets.", "<p>Completed items and boots from the {} games with full item data.", int(ndet));
    if nstart >= 10.0 {
        p.push_str(&l!(" Les départs viennent des {} parties dont nous avons la chronologie", " Starting items come from the {} games with a timeline", int(nstart)));
        if npaths >= PATHS_MIN {
            p.push_str(&l!(", l'ordre d'achat des {} où trois objets finis ont été achetés", ", build order from the {} where three completed items were bought", int(npaths)));
        }
        p.push('.');
        if npaths < PATHS_MIN {
            p.push_str(&l!(
                " L'ordre d'achat s'affiche à partir de {} parties avec trois objets finis, il y en a {} sur ce poste.",
                " Build order shows from {} games with three completed items; this role has {}.",
                int(PATHS_MIN),
                int(npaths)
            ));
        }
    }
    p.push_str("</p>");
    // l'objet fini qui gagne le plus (500 parties au moins), juste avant la phrase qui dit pourquoi ce taux est gonfle
    if let Some(x) = core.iter().filter(|x| f(&x["g"]) >= 500.0).max_by(|a, b| f(&a["wr"]).total_cmp(&f(&b["wr"]))) {
        p.push_str(&l!(
            "<p>Parmi les objets finis construits dans au moins 500 parties, {} gagne le plus : {} sur {} parties.</p>",
            "<p>Among completed items built in at least 500 games, {} wins the most: {} over {} games.</p>",
            esc(s(&x["name"])),
            pct(f(&x["wr"])),
            int(f(&x["g"]))
        ));
    }
    p.push_str(t_items_wr());
    p
}
/// winrate des objets : biais des objets finis tard (une phrase, sous la base des objets)
pub(crate) fn t_items_wr() -> &'static str {
    t(
        "<p>Le winrate d'un objet fini tard est gonflé : on l'achète surtout dans les parties longues, souvent déjà gagnées.</p>",
        "<p>Late items have an inflated win rate: they're mostly bought in long games that are often already won.</p>",
    )
}
fn h_start() -> &'static str {
    t("Objets de départ", "Starting items")
}
fn h_paths(n: f64) -> String {
    l!("Ordre d'achat des trois premiers objets ({} parties)", "Build order of the first three items ({} games)", int(n))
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
        return format!("{} win rate <em>by rank</em>", esc(name));
    }
    format!("Le winrate {} <em>selon le rang</em>", de(name))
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
    l!("Matchups\u{a0}: <em>contre qui {} gagne ou perd sa voie</em>", "Matchups: <em>who {} wins or loses lane against</em>", esc(name))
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
/// periode des face-a-face, en tete du texte des matchups (ils couvrent deux patchs, le reste de la page un seul)
fn mu_scope(sc: &Value) -> String {
    if sc.is_null() {
        return String::new();
    }
    let mut x = scope_short(sc);
    if let Some(c) = x.get(0..1) {
        x = c.to_uppercase() + &x[1..];
    }
    l!("Face-à-face : {x}.", "Matchups: {x}.")
}
fn h_roles(name: &str) -> String {
    l!("{} <em>aux autres postes</em>", "{} <em>in other roles</em>", esc(name))
}
fn h_modes(name: &str) -> String {
    l!("{} <em>en ARAM et en Arena</em>", "{} <em>in ARAM and Arena</em>", esc(name))
}

// ---------------------------------------------------------------- textes : counters

fn c_title(name: &str, rft: &str, p: &str) -> String {
    fit(
        vec![
            l!("Counter {name} {rft} (patch {p}) : qui bat {name} ? | ATMapp", "{name} {rft} counters (patch {p}): who beats {name}? | ATMapp"),
            l!("Counter {name} {rft} (patch {p}) | ATMapp", "{name} {rft} counters (patch {p}) | ATMapp"),
            l!("Counter {name} {rft} | ATMapp", "{name} {rft} counters | ATMapp"),
            l!("Counter {name} | ATMapp", "{name} counters | ATMapp"),
        ],
        60,
    )
}
fn c_desc(name: &str, role: &str, e: &Value, named: &[&Opp], window: Option<&(String, f64, f64)>) -> String {
    let er = en_role(role);
    let fit = |c: Vec<String>, max: usize| fit(c.into_iter().map(|x| jg(x, role)).collect(), max);
    let tail = window.map(|w| l!(" Échange à chercher aux niveaux {}.", " Look for trades at levels {}.", band(&w.0))).unwrap_or_default();
    if named.is_empty() {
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
    }
    // les 3 premiers counters avec leur winrate, et le plus petit echantillon des trois
    let top: Vec<&&Opp> = named.iter().take(3).collect();
    let li: Vec<String> = top.iter().map(|o| format!("{} ({})", o.name, pct(100.0 - o.wr))).collect();
    let list = match li.len() {
        1 => format!("{}, {}", top[0].name, pct(100.0 - top[0].wr)),
        n => format!("{} {} {}", li[..n - 1].join(", "), t("et", "and"), li[n - 1]),
    };
    let ming = top.iter().map(|o| o.g).fold(f64::MAX, f64::min);
    let d = de(name).replace("&amp;", "&");
    let head = if top.len() > 1 {
        l!("Meilleurs counters {d} {er} : {list} de victoires, sur au moins {} parties de voie chacun.", "Best counters to {name} {er}: {list} win rate, over at least {} lane games each.", int(ming))
    } else {
        l!("Meilleur counter {d} {er} : {list} de victoires sur {} parties de voie.", "Best counter to {name} {er}: {list} win rate over {} lane games.", int(ming))
    };
    let more = l!(" Or à 10 min et comment jouer contre {name}.", " Gold at 10 min and how to play against {name}.");
    fit(vec![format!("{head}{more}"), format!("{head}{tail}"), head], 155)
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
                "Contre {n} {er}, {} est le counter le plus net : {} de victoires sur {} parties de voie {sc}",
                "Against {n} {er}, {} is the clearest counter: {} win rate over {} lane games {sc}",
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
fn ch_counters(name: &str, role: &str, prey: bool) -> String {
    match (prey, crate::i18n::en()) {
        (false, _) => l!("Les champions qui battent {} {}", "Champions that beat {} {}", esc(name), en_role(role)),
        (true, true) => format!("Champions that beat {0} {1}, and the ones {0} dominates", esc(name), en_role(role)),
        (true, false) => format!("Les champions qui battent {} {}, et ceux {} domine", esc(name), en_role(role), que(name)),
    }
}
fn ch_beat(name: &str) -> String {
    l!("Battent {}", "Beat {}", esc(name))
}
fn ch_dom(name: &str) -> String {
    if crate::i18n::en() {
        return format!("{} dominates", esc(name));
    }
    format!("{} les domine", esc(name))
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
        return format!("{} items <em>in {mf}</em>", esc(name));
    }
    format!("Objets {} <em>en {mf}</em>", de(name))
}
fn mh_augs(name: &str) -> String {
    l!("Augments les plus choisis <em>sur {}</em>", "Most picked augments <em>on {}</em>", esc(name))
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
/// ce qui change entre les cinq objets les plus construits du mode et ceux du build classe (hors bottes)
fn item_swap(mode: &[Value], ranked: &[Value], mf: &str) -> String {
    let five = |l: &[Value]| l.iter().filter(|x| x["boots"] != true).take(5).map(|x| s(&x["name"]).to_string()).collect::<Vec<_>>();
    let (a, r) = (five(mode), five(ranked));
    if a.len() < 5 || r.len() < 5 {
        return String::new();
    }
    let only = |x: &[String], y: &[String]| x.iter().filter(|n| !y.contains(n)).map(|n| esc(n)).collect::<Vec<_>>();
    let (new, gone) = (only(&a, &r), only(&r, &a));
    if new.is_empty() {
        return l!(" Les cinq objets les plus construits sont les mêmes en {mf} et en classé.", " The five most built items are the same in {mf} and in ranked.");
    }
    let v = if new.len() > 1 { t("remplacent", "replace") } else { t("remplace", "replaces") };
    l!(
        " Parmi les cinq objets les plus construits, {} {v} {} quand on passe du classé à l'{mf}.",
        " Among the five most built items, {} {v} {} when you go from ranked to {mf}.",
        super::patch::join_and(&new),
        super::patch::join_and(&gone)
    )
}
fn mh_ranked(name: &str) -> String {
    l!("{} <em>en partie classée</em>", "{} <em>in ranked</em>", esc(name))
}
fn mh_tier(name: &str, mf: &str) -> String {
    if crate::i18n::en() {
        return format!("Where {} ranks <em>in the {mf} tier list</em>", esc(name));
    }
    format!("Place {} <em>dans la tier list {mf}</em>", de(name))
}

// ---------------------------------------------------------------- donnees : voie (face-a-face)

#[derive(Clone, Default)]
struct Opp {
    key: String,
    /// identifiant Data Dragon du portrait
    img: String,
    /// numero du champion (vignette du skin de base)
    num: i64,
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
        Opp { key: key.into(), img: key.into(), num: 0, name: name.into(), g, wr: if g > 0.0 { r1(w * 100.0 / g) } else { 0.0 }, lb: wilson_lb(w, g), lbf: wilson_lb(g - w, g), base, g10 }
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
    /// ce que couvrent ces face-a-face (patch actuel + precedent, voir tier::WINDOW)
    scope: Value,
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

/// tous les face-a-face de voie du champion a ce poste (parties classees du patch actuel et du precedent)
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
        let m = app.tier.matchup2_at(key, o, r, Some(WINDOW), None, &app.dd);
        if l.scope.is_null() {
            l.scope = m["scope"].clone();
        }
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
        let c = app.dd.champ_by_id(s(&m["b"]));
        (o.img, o.num) = (c.id, c.key);
        l.opps.push(o);
    }
    l.items = items.into_iter().filter(|(n, _)| !n.is_empty()).map(|(n, (g, w, id))| (n, g, w, id)).collect();
    l.items.sort_by(|a, b| b.1.total_cmp(&a.1).then_with(|| a.0.cmp(&b.0))); // a egalite : ordre fixe (HashMap)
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
    /// numero du champion (image d'un autre splash) et patch de la vue par defaut (filtre de patch)
    champ_num: i64,
    def_patch: String,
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

fn ctx(app: &Arc<App>, key: &str, role: &str, patch: Option<&str>, rank: Option<&str>) -> Ctx {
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
    let ch = app.dd.champ_by_id(key);
    (c.champ_id, c.champ_num, c.def_patch) = (ch.id, ch.key, s(&app.tier.scope()["patch"]).to_string());
    // place dans le poste (ordre de la tier list), arbres de runes et noms, photos quotidiennes
    let tl = app.tier.tierlist_at("ranked", rank, patch, &app.dd);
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
        champ_num: 0,
        def_patch: String::new(),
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

/// Page indexee ? build et counters : tout champion joue en classe. ARAM : au moins ARAM_MIN parties dans le mode sur
/// le patch en cours. Arena, Mayhem : en plus, au moins 300 mots de contenu. Arena : en plus, les donnees doivent etre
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

/// barre de controles, au pied du bandeau : postes (`seg`), modes de jeu, filtres (`push`) ; que des liens et des champs
fn champ_controls(key: &str, mode: &str, modes: &[&str], seg: &str, push: &str) -> String {
    let k = esc(key);
    let mut c = format!("<div class=\"a-controls cp-ctl\">{seg}{}", t("<nav class=\"a-tabs\" aria-label=\"Mode de jeu\">", "<nav class=\"a-tabs\" aria-label=\"Game mode\">"));
    for m in std::iter::once("ranked").chain(modes.iter().copied()) {
        let href = if m == "ranked" { format!("/champion/{k}") } else { format!("/champion/{k}/{m}") };
        c.push_str(&format!("<a href=\"{href}\"{}>{}</a>", if m == mode { " aria-current=\"page\"" } else { "" }, if m == "ranked" { t("Classé", "Ranked") } else { mode_fr(m) }));
    }
    c.push_str(&format!("</nav>{push}</div>"));
    c
}
/// filtres d'une fiche classee : rang (Emeraude et plus, tous) et patch. Le script (app.js) recharge la page du serveur
/// avec ?rank= et ?patch= ; l'adresse canonique reste celle de la fiche.
fn filters(sc: &Value, def_patch: &str) -> String {
    let all = sc["band"] == "all";
    let rk = if sc["legacy"] == true {
        String::new()
    } else {
        let l = [("", t("Émeraude+", "Emerald+"), "EMERALD", !all), ("tous", t("Tous rangs", "All ranks"), "CHALLENGER", all)];
        let img = |i: &str| format!("<img src=\"/ranks/mini/{i}.svg\" alt=\"\" width=\"22\" height=\"20\">");
        let b: String = l.iter().map(|(k, n, i, on)| format!("<button type=\"button\" class=\"a-rkc\" data-v=\"{k}\" aria-pressed=\"{on}\">{}<span>{n}</span></button>", img(i))).collect();
        let cur = l[all as usize];
        format!("<details class=\"a-pill a-pill-rk\"><summary>{}<span class=\"sr-only\">{}</span> <b>{}</b></summary><div class=\"a-rankf\" role=\"group\" aria-label=\"{}\">{b}</div></details>", img(cur.2), t("Rang :", "Rank:"), cur.1, t("Rang", "Rank"))
    };
    let cur = if sc["legacy"] == true { "cumul" } else { s(&sc["patch"]) };
    let mut o: String = arr(&sc["patches"])
        .iter()
        .map(|p| {
            let v = s(&p["patch"]);
            format!("<option value=\"{}\"{}>Patch {}</option>", if v == def_patch { "" } else { v }, if v == cur { " selected" } else { "" }, pn(&p["patch"]))
        })
        .collect();
    if !sc["legacyPatches"].is_null() || cur == "cumul" {
        let l = l!("Patchs {} à {}", "Patches {} to {}", pn(&sc["from"]), pn(&sc["patch"]));
        o.push_str(&format!("<option value=\"cumul\"{}>{}</option>", if cur == "cumul" { " selected" } else { "" }, if cur == "cumul" { l } else { t("Patchs cumulés", "Combined patches").into() }));
    }
    if o.is_empty() {
        o = format!("<option value=\"\">Patch {}</option>", pn(&sc["patch"]));
    }
    format!("<div class=\"a-push\" data-ch-filters>{rk}<label class=\"a-pill\"><select class=\"a-select\" id=\"tlpatch\" aria-label=\"Patch\">{o}</select></label></div>")
}
/// postes du champion : icone, poste, part de ses parties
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
            let href = role_href(key, ro, main);
            format!("<a href=\"{href}\"{}>{}<b>{}</b><small>{}</small></a>", if ro == role { " aria-current=\"page\"" } else { "" }, role_svg(ro), if ro == "BOTTOM" { "ADC" } else { role_fr(ro) }, pct(f(&r["pr"]) / tot * 100.0))
        })
        .collect();
    l!("<nav class=\"a-seg\" aria-label=\"Poste\">{pills}</nav>", "<nav class=\"a-seg\" aria-label=\"Role\">{pills}</nav>")
}

fn ranked(d: &Value, cx: &Ctx, path: String, main: bool) -> Meta {
    let key = s(&d["key"]);
    let name = s(&d["name"]);
    let champ = s(&d["champ"]);
    let e = &d["entry"];
    let role = s(&e["role"]);
    let (rf, rft) = (role_fr(role), rf_t(role));
    let n = esc(name);
    let ndet = f(&d["n"]["detail"]).max(f(&d["g"]));
    let ks = arr(&d["runes"]["keystones"]);
    let sec_t = arr(&d["runes"]["secondary"]);
    let core = arr(&d["items"]["core"]);
    let core3: Vec<String> = core.iter().take(3).map(|x| esc(s(&x["name"]))).collect();
    // chemins d'achat : echantillon plus petit (chronologies), on ne les cite qu'avec assez de parties
    let paths: Vec<&Value> = arr(&d["paths"]).iter().filter(|p| f(&p["g"]) >= 50.0).collect();
    let path1 = paths.first().copied().filter(|p| f(&p["g"]) >= 100.0);
    let sp1 = arr(&d["spells"]).first().and_then(spells_of);
    let sk = arr(&d["skills"]);
    let ewr = f(&e["wr"]);
    let mut b = String::new();

    // runes : pages completes (icones + phrase) a gauche, runes cles et arbres secondaires a droite, meme hauteur
    let shards_of = |pg: &Value| -> Vec<&str> { arr(&pg["perks"]).iter().filter_map(|x| x.as_i64()).map(shard_fr).filter(|x| !x.is_empty()).collect() };
    let pages: String = arr(&d["pages"])
        .iter()
        .map(|pg| {
            let names: Vec<String> = arr(&pg["names"]).iter().map(|x| esc(s(x))).collect();
            t_page_row(&rune_vis(pg), &names, &shards_of(pg), f(&pg["pick"]), f(&pg["wr"]), f(&pg["g"]))
        })
        .collect();
    let pages = if pages.is_empty() { pages } else { format!("<div class=\"a-panel cp-pages\"><h3>{}</h3><ol>{pages}</ol></div>", h_pages()) };
    let ks_rows: Vec<String> = ks.iter().map(|k| rl(&icon("rune", &vid(&k["id"]), 40, ""), &esc(s(&k["name"])), k, true)).collect();
    let sec_rows: Vec<String> = sec_t.iter().map(|k| rl(&icon("rune", &vid(&k["id"]), 32, ""), &esc(s(&k["name"])), k, false)).collect();
    let lead = ks.first().map(|k| t_keystone(name, role, ndet, k, ks.get(1))).unwrap_or_default();
    b.push_str(&sec(
        "runes",
        &h_runes(name, role),
        &lead,
        &format!("<div class=\"cp-2\">{pages}<div class=\"a-panel cp-ls\">{}{}</div></div>", rls(t("Rune principale", "Keystone"), &ks_rows), rls(t("Arbre secondaire", "Secondary tree"), &sec_rows)),
    ));

    // sorts et competences : la montee niveau par niveau en grand, puis sorts et priorites en deux listes egales
    let sp: Vec<String> = arr(&d["spells"])
        .iter()
        .filter_map(|x| spells_of(x).map(|n| rl(&arr(&x["spells"]).iter().map(|y| icon("spell", s(y), 40, "")).collect::<String>(), &n, x, false)))
        .collect();
    let lv = arr(&d["lvl"]).first();
    if !sp.is_empty() || !sk.is_empty() {
        let skr: Vec<String> = sk.iter().map(|x| rl(&keys(cx, s(&x["order"])), &l!("{} en premier, puis {}", "{} first, then {}", s(&x["order"]).chars().next().unwrap_or(' '), s(&x["order"]).chars().nth(1).unwrap_or(' ')), x, false)).collect();
        let mut sb = String::new();
        if let Some(lv1) = lv {
            let seq: Vec<String> = s(&lv1["seq"]).chars().enumerate().map(|(i, c)| l!("niveau {} : {}", "level {}: {}", i + 1, c)).collect();
            if !seq.is_empty() {
                sb.push_str(&format!(
                    "<div class=\"a-panel cp-lvp\"><h3>{}</h3>{}{}</div>",
                    t("Niveau par niveau", "Level by level"),
                    level_grid(cx, s(&lv1["seq"])),
                    t_levels(f(&lv1["pick"]), f(&lv1["wr"]), f(&d["n"]["lvl"]).max(f(&lv1["g"])), &seq)
                ));
            }
        }
        let two: String = [rls(t("Sorts d'invocateur", "Summoner spells"), &sp), rls(t("Compétences montées en priorité", "Skill priority"), &skr)].iter().filter(|x| !x.is_empty()).map(|x| format!("<div class=\"a-panel cp-ls\">{x}</div>")).collect();
        sb.push_str(&format!("<div class=\"cp-2\">{two}</div>"));
        b.push_str(&sec("competences", h_skills(), &t_skills_base(ndet, f(&d["n"]["skills"]).max(1.0)), &sb));
    }

    // objets : le build complet en une frise, les objets finis en tuiles, puis bottes, departs et ordres d'achat
    let st = arr(&d["start"]);
    let boots = arr(&d["items"]["boots"]);
    if !st.is_empty() || !core.is_empty() {
        let it_ic = |x: &Value| icon("item", &vid(&x["id"]), 40, "");
        let mut ib = String::new();
        // depart, bottes, puis les trois premiers objets finis dans l'ordre d'achat le plus frequent, les suivants
        // classes par popularite
        {
            let step = |ics: String, nm: String| format!("<li><span class=\"cp-ic\">{ics}</span><span>{nm}</span></li>");
            let mut seen: Vec<String> = vec![];
            let mut steps: Vec<String> = vec![];
            if let Some(x) = st.first() {
                steps.push(step(arr(&x["items"]).iter().map(|i| icon("item", &vid(&i["id"]), 52, "")).collect(), arr(&x["items"]).iter().map(|i| esc(s(&i["name"]))).collect::<Vec<_>>().join(" + ")));
            }
            for x in boots.iter().take(1).chain(first3(d, path1)).chain(core.iter()) {
                let id = vid(&x["id"]);
                if steps.len() >= 8 || seen.contains(&id) {
                    continue;
                }
                seen.push(id);
                steps.push(step(icon("item", &vid(&x["id"]), 52, ""), esc(s(&x["name"]))));
            }
            if steps.len() >= 3 {
                ib.push_str(&format!("<h3 class=\"cp-h3\">{}</h3><ol class=\"cp-fb\">{}</ol>", t("Build complet dans l'ordre", "Full build in order"), steps.concat()));
            }
        }
        if !core.is_empty() {
            let li: Vec<String> = core.iter().map(|x| tile(&icon("item", &vid(&x["id"]), 64, ""), x, &esc(s(&x["name"])), true)).collect();
            ib.push_str(&format!("<h3 class=\"cp-h3\">{}</h3>{}", h_core(), tiles_grid(&li)));
        }
        // bottes et departs : une seule rangee de tuiles (chaque groupe prend autant de place qu'il a de tuiles)
        let it52 = |x: &Value| icon("item", &vid(&x["id"]), 52, "");
        let boot_li: Vec<String> = boots.iter().map(|x| tile(&it52(x), x, &esc(s(&x["name"])), true)).collect();
        let st_li: Vec<String> = st
            .iter()
            .map(|x| {
                let it: Vec<String> = arr(&x["items"]).iter().map(|i| if f(&i["n"]) > 1.0 { format!("{} x{}", esc(s(&i["name"])), f(&i["n"]) as i64) } else { esc(s(&i["name"])) }).collect();
                tile(&arr(&x["items"]).iter().map(it52).collect::<String>(), x, &it.join(" + "), true)
            })
            .collect();
        let grp: String = [(h_boots(), &boot_li), (h_start(), &st_li)]
            .iter()
            .filter(|(_, l)| !l.is_empty())
            .map(|(h, l)| format!("<div style=\"--n:{}\"><h3 class=\"cp-h3\">{h}</h3><ul class=\"cp-its v\">{}</ul></div>", l.len(), l.concat()))
            .collect();
        ib.push_str(&format!("<div class=\"cp-grp\">{grp}</div>"));
        let path_rows: Vec<String> = paths
            .iter()
            .map(|p| rl(&arr(&p["items"]).iter().map(it_ic).collect::<Vec<_>>().join(THEN), &arr(&p["items"]).iter().map(|x| esc(s(&x["name"]))).collect::<Vec<_>>().join(t(" puis ", " then ")), p, true))
            .collect();
        if !path_rows.is_empty() {
            ib.push_str(&format!("<div class=\"a-panel cp-ls\">{}</div>", rls(&h_paths(f(&d["n"]["paths"])), &path_rows)));
        }
        b.push_str(&in_band(sec("objets", &h_items(name), &t_items_base(ndet, f(&d["n"]["start"]), f(&d["n"]["paths"]), core), &ib), hue(champ, -26)));
    }
    // fin des grilles de detail (runes, sorts, competences, objets) : le reste de la page suit les blocs des OTP
    b.push_str(DPM_SPLIT);
    // rangs, puis les courbes des derniers jours
    let trends = trend_charts(cx, name);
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
        b.push_str(&sec("rangs", &h_ranks(name), &sub, &format!("<div class=\"cp-rt3\">{}{trends}</div>", rank_chart(&cx.ranks))));
    } else if !trends.is_empty() {
        b.push_str(&format!("<div class=\"cp-s\">{trends}</div>"));
    }

    // matchups (resume, le detail est sur la page counters) : meme classement que les counters, k cartes de chaque cote
    let (cs, ps) = (cx.lane.counters(), cx.lane.prey());
    let k = cs.len().min(ps.len()).min(5);
    // « Bon contre / Mauvais contre » juste sous le build (demande d'Edwin du 2026-12-13), puis le build des OTP
    let mut top = String::new();
    if k >= 1 {
        let total: f64 = arr(&d["roles"]).iter().map(|r| f(&r["pr"])).sum();
        let mixed = total > 0.0 && f(&e["pr"]) / total < 0.85;
        let prose = t_mu_intro(key, name, cx.lane.gold_at(0), mixed).replacen("<p>", &format!("<p>{} ", mu_scope(&cx.lane.scope)), 1);
        top = mu_cards(&ps, &cs, k, key, name, role, ewr, hue(champ, 14), &prose);
    }
    // conseils : bande a l'image d'un autre splash du champion
    if let Some(a) = how_to_play(name, &cx.lane, ewr, sk.first(), path1) {
        let img = if cx.champ_num > 0 { format!("<img class=\"hx-i\" src=\"/api/skin/splash/{0}/{0}001\" width=\"1280\" height=\"720\" alt=\"{n}\" loading=\"lazy\" decoding=\"async\">", cx.champ_num) } else { String::new() };
        b.push_str(&l!(
            "<section class=\"hx cp-play\" id=\"jouer\">{img}<div class=\"hx-in\"><h2>Comment jouer {n} <em>{}</em></h2><p>{a}</p></div></section>",
            "<section class=\"hx cp-play\" id=\"jouer\">{img}<div class=\"hx-in\"><h2>How to play {n} <em>{}</em></h2><p>{a}</p></div></section>",
            en_role(role)
        ));
    }

    // autres postes, autres modes, suite de la visite : trois textes cote a cote
    let mut end: Vec<String> = vec![];
    let main_role = arr(&d["roles"]).iter().max_by(|a, b| f(&a["pr"]).total_cmp(&f(&b["pr"]))).map(|r| s(&r["role"])).unwrap_or("");
    let others: Vec<String> = arr(&d["roles"])
        .iter()
        .filter(|r| s(&r["role"]) != role && !role_fr(s(&r["role"])).is_empty())
        .map(|r| {
            l!(
                "<a href=\"{}\">{n} {}</a> (tier {}, {} de victoires, {} de taux de sélection)",
                "<a href=\"{}\">{n} {}</a> (tier {}, {} win rate, {} pick rate)",
                role_href(key, s(&r["role"]), main_role),
                en_role(s(&r["role"])),
                esc(s(&r["tier"])),
                pct(f(&r["wr"])),
                pct(f(&r["pr"]))
            )
        })
        .collect();
    if !others.is_empty() {
        end.push(l!(
            "<h2>{}</h2><p>{n} se joue aussi {} : {}.</p>",
            "<h2>{}</h2><p>{n} is also played {}: {}.</p>",
            h_roles(name),
            if others.len() > 1 { t("à d'autres postes", "in other roles") } else { t("à un autre poste", "in another role") },
            others.join(t(" ; ", "; "))
        ));
    }
    let mut modes = vec![];
    if let Some((wr, g)) = cx.aram {
        modes.push(l!("<a href=\"/champion/{}/aram\">en ARAM</a>, {n} gagne {} de ses {} parties", "<a href=\"/champion/{}/aram\">in ARAM</a>, {n} wins {} of {} games", esc(key), pct(wr), int(g)));
    }
    if let Some((pr, g)) = cx.arena {
        modes.push(l!("<a href=\"/champion/{}/arena\">en Arena</a>, {n} apparaît dans {} des {} parties relevées", "<a href=\"/champion/{}/arena\">in Arena</a>, {n} shows up in {} of {} recorded games", esc(key), pct(pr), int(g)));
    }
    if !modes.is_empty() {
        end.push(l!("<h2>{}</h2><p>Hors classé, {}.</p>", "<h2>{}</h2><p>Outside ranked: {}.</p>", h_modes(name), modes.join(t(" ; ", "; "))));
    }
    end.push(links(
        &if crate::i18n::en() { format!("After the {n} build") } else { format!("Après le build {}", de(name)) },
        &[
            l!("<a href=\"/champion/{}/counters\">Qui bat {n} {} : counters et conseils</a>", "<a href=\"/champion/{}/counters\">Who beats {n} {}: counters and tips</a>", esc(key), en_role(role)),
            l!("<a href=\"/tierlist/ranked/{role}\">Tier list {rf} : les champions les mieux classés</a>", "<a href=\"/tierlist/ranked/{role}\">{rf} tier list: the top-rated champions</a>"),
            t("<a href=\"/overlays\">L'application ATMapp pour Windows</a>, bientôt disponible", "<a href=\"/overlays\">The ATMapp Windows app</a>, coming soon").to_string(),
        ],
    ));
    b.push_str(&ends(&end));

    let ksn = ks.first().map(|k| s(&k["name"]).to_string()).unwrap_or_default();
    let first = path1.and_then(|p| arr(&p["items"]).first()).or(core.first()).map(|x| s(&x["name"]).to_string()).unwrap_or_default();
    let mut m = Meta::new(path, t_title(name, rft, &pn(&d["scope"]["patch"])), t_desc(name, en_role(role), &pn(&d["scope"]["patch"]), ewr, f(&e["g"]), s(&e["tier"]), &ksn, &first));
    m.h1 = t_h1(name, rf);
    m.image = format!("/api/splash/{champ}");
    // bandeau (main_html) : splash, H1, reponse courte, competences, controles
    m.bn_name = champ.to_string();
    m.pic = name.to_string();
    m.bn_sub = abilities_row(cx);
    let ms: Vec<&str> = [("aram", cx.aram.is_some()), ("arena", cx.arena.is_some())].iter().filter(|x| x.1).map(|x| x.0).collect();
    m.bn_pills = champ_controls(key, "ranked", &ms, &role_pills(d, role), &filters(&d["scope"], &cx.def_patch));
    m.tiles = kpi_strip(e, cx);
    let (grids, rest) = b.split_once(DPM_SPLIT).map(|(a, r)| (a.to_string(), r.to_string())).unwrap_or((b.clone(), String::new()));
    // ordre voulu par Edwin (2026-12-13, 2e avis) : build, matchups, build des OTP, puis runes / sorts et
    // competences / objets, ensuite le classement et les parties des OTP
    let (build, tail) = (build_card(d, cx, path1), format!("{top}{}{grids}{}{rest}", otp_block(&cx.otp, name, cx), otp_tables(cx, name)));
    m.answer = jg(t_answer(name, role, &scope_in(&d["scope"]), e, ndet, ks, sec_t.first(), path1, &core3, sp1, sk.first()), role);
    m.fresh = fresh_ranked(&d["scope"], f(&e["g"]));
    m.crumbs = vec![(l!("Tier list {rf}", "{rf} tier list"), format!("/tierlist/ranked/{role}")), (l!("Build {name} {rf}", "{name} {rf} build"), m.path.clone())];
    m.body = jg(format!("{build}{}{tail}", champ_tabs(&format!("{build}{tail}"))), role);
    // les autres postes sont des sections de la page principale, pas des pages a indexer
    m.index = main;
    m
}
/// textes de fin de fiche, cote a cote
fn ends(l: &[String]) -> String {
    format!("<div class=\"tx3 cp-end\">{}</div>", l.iter().map(|x| format!("<div>{x}</div>")).collect::<String>())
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
    let counters: Vec<&Opp> = cs.iter().take(8).copied().collect();
    let prey: Vec<&Opp> = ps.iter().take(8).copied().collect();
    let (nc, np) = (named(&cs), named(&ps));
    let window = lane.weak_band();
    let mut b = String::new();

    // qui le bat, qui il domine : deux rangees d'images (r-lists.css .ct-r), le winrate en grand
    let em = |t: String| t.replacen(&n, &format!("<em>{n}</em>"), 1);
    let card = |o: &Opp, wr: f64, sub: String| {
        format!(
            "<li><a href=\"{}\">{}<b>{}</b><span class=\"num {}\">{}</span>{sub}</a></li>",
            mu_url(key, &o.key, role),
            tile_img(o.num),
            esc(&o.name),
            wr_class(wr, o.g),
            pct(wr)
        )
    };
    let subs = |g: f64, lb: f64, gold: Option<(bool, String)>| {
        format!(
            "<small class=\"num\">{}</small><small class=\"num\">{}</small>{}",
            l!("{} parties", "{} games", int(g)),
            l!("borne basse {}", "lower bound {}", pct(lb)),
            gold.map(|(up, g)| format!("<small class=\"num {}\">{g}</small>", if up { "up" } else { "dn" })).unwrap_or_default()
        )
    };
    let shelf = |title: &str, col: &str, cls: &str, li: String, k: usize| format!("<div class=\"ct-r {cls}{}\" style=\"--n:{k}\"><h3>{title}<small>{col}</small></h3><ul>{li}</ul></div>", if k < 4 { " few" } else { "" });
    if !counters.is_empty() {
        let li_c: String = counters.iter().map(|o| card(o, 100.0 - o.wr, subs(o.g, o.lbf, o.g10.map(|g| (g < 0.0, l!("{} or à 10 min", "{} gold at 10 min", gold(-g))))))).collect();
        let li_p: String = prey.iter().map(|o| card(o, o.wr, subs(o.g, o.lb, None))).collect();
        let wa = l!("victoires contre {n}", "win rate vs {n}");
        let wb = if crate::i18n::en() { format!("{n} win rate") } else { format!("victoires {}", de(name)) };
        let mut pair = shelf(&ch_beat(name), &wa, "up", li_c, counters.len());
        if !prey.is_empty() {
            pair.push_str(&shelf(&ch_dom(name), &wb, "", li_p, prey.len()));
        }
        b.push_str(&format!(
            "<section class=\"ct-b\" id=\"counters\"><div class=\"band-h\"><h2>{}</h2>{}</div>{pair}",
            em(ch_counters(name, role, !prey.is_empty())),
            l!(
                "<p>Classés par la borne basse de l'intervalle de confiance à 95 % du winrate, sur au moins {} parties de voie : un counter mesuré sur peu de parties ne passe pas devant un counter bien mesuré.</p>",
                "<p>Ranked by the lower bound of the 95% confidence interval of the win rate, over at least {} lane games: a counter measured on few games can't jump ahead of a well-measured one.</p>",
                int(MU_ROW_MIN)
            )
        ));
        if !nc.is_empty() {
            let best = nc.iter().max_by(|a, b| diff(100.0 - a.wr, a.base).total_cmp(&diff(100.0 - b.wr, b.base)));
            if let Some(o) = best.filter(|o| diff(100.0 - o.wr, o.base) >= 1.0) {
                b.push_str(&l!(
                    "<p>{} progresse le plus face à {n} : {} de victoires dans ce duel, soit {} de plus que son winrate habituel de {}, sur {} parties de voie.</p>",
                    "<p>{} gains the most from this matchup: {} against {n}, {} above a usual win rate of {}, over {} lane games.</p>",
                    esc(&o.name),
                    pct(100.0 - o.wr),
                    points(diff(100.0 - o.wr, o.base)),
                    pct(o.base),
                    int(o.g)
                ));
            }
        }
        b.push_str("</section>");
    }

    // comment jouer contre : regles tirees des chiffres seulement, phase de voie (niveaux 1 a 10)
    let mut rules = vec![];
    if let Some(w) = &window {
        rules.push(c_rule_duel_weak(name, &w.0, w.1, w.2));
    }
    if let Some(s2) = lane.strong_band() {
        rules.push(c_rule_duel_strong(name, &s2.0, s2.1, s2.2));
    }
    // aucune tranche de niveaux nette : l'ecart reel, pour que la section dise quand meme ce que montrent les duels
    let lb = lane.lane_bands();
    if window.is_none() && lane.strong_band().is_none() && !lb.is_empty() {
        let (lo, hi) = lb.iter().fold((f64::MAX, f64::MIN), |(a, b), x| (a.min(x.1), b.max(x.1)));
        let tot: f64 = lb.iter().map(|x| x.2).sum();
        rules.push(l!(
            "Aucun niveau ne fait la différence : des niveaux 1 à 10, {n} gagne entre {} et {} de ses duels ({} duels).",
            "No level makes the difference: from level 1 to 10, {n} wins between {} and {} of duels ({} duels).",
            pct(lo),
            pct(hi),
            int(tot)
        ));
    }
    match lane.gold_at(0) {
        Some(g10) if g10.abs() >= 100.0 => rules.push(c_rule_gold(name, g10, lane.gold_at(1))),
        Some(g10) => rules.push(l!(
            "À 10 minutes, {n} n'a que {} d'écart moyen avec son adversaire de voie : ni avance ni retard à exploiter tôt.",
            "At 10 minutes, {n} is only {} away from the lane opponent on average: no early lead or deficit to exploit.",
            pieces(g10)
        )),
        None => {}
    }
    if lane.fb.1 >= 200.0 {
        let fb = lane.fb.0 / lane.fb.1 * 100.0;
        if (fb - 50.0).abs() >= 5.0 {
            rules.push(c_rule_fb(name, fb));
        }
    }
    if !rules.is_empty() {
        b.push_str(&format!(
            "<section class=\"band\" style=\"--h:{}\"><div class=\"band-h\"><h2>{}</h2>{}</div><ul class=\"ct-u\">{}</ul></section>",
            tone(s(&d["champ"])),
            em(ch_howto(name)),
            c_howto_intro(name, lane.g()),
            rules.iter().map(|r| format!("<li>{r}</li>")).collect::<String>()
        ));
    }
    b.push_str(&format!(
        "<section class=\"band wb tone-white\" style=\"--h:{}\"><div class=\"band-h\"><h2>{}</h2>{}</div>",
        tone(s(&d["champ"])),
        em(ch_self(name)),
        c_self(key, name, role, f(&e["wr"]), f(&e["g"]), nc.first().copied())
    ));
    let items: Vec<&(String, f64, f64, String)> = lane.items.iter().filter(|x| x.1 >= 100.0).take(8).collect();
    if !items.is_empty() {
        let li: String = items
            .iter()
            .map(|x| {
                let w = x.2 / x.1 * 100.0;
                format!("<li>{}<span><b>{}</b><small class=\"num\">{}</small></span><span class=\"num {}\">{}</span></li>", icon("item", &x.3, 48, ""), esc(&x.0), l!("{} parties", "{} games", int(x.1)), wr_class(w, x.1), pct(w))
            })
            .collect();
        b.push_str(&format!("<div class=\"ct-i\" id=\"objets-contre\"><h3>{}<small>{}</small></h3><ul>{li}</ul></div>", ch_items(name), t("victoires de l'adversaire", "opponent win rate")));
    }
    b.push_str("</section>");

    let mut next = vec![
        l!("<a href=\"/champion/{}\">Build {n} {rf} : runes et objets</a>", "<a href=\"/champion/{}\">{n} {rf} build: runes and items</a>", esc(key)),
        l!("<a href=\"/tierlist/ranked/{role}\">Tier list {rf}</a>", "<a href=\"/tierlist/ranked/{role}\">{rf} tier list</a>"),
    ];
    for o in counters.iter().take(3) {
        next.push(l!("<a href=\"{}\">{} face à {n}, minute par minute</a>", "<a href=\"{}\">{} vs {n}, minute by minute</a>", mu_url(key, &o.key, role), esc(&o.name)));
    }
    b.push_str(&format!("<section class=\"band ct-n\" style=\"--h:312\">{}</section>", links(&if crate::i18n::en() { format!("After the {n} counters") } else { format!("Après les counters {}", de(name)) }, &next)));

    let mut m = Meta::new(format!("/champion/{key}/counters"), c_title(name, rft, &pn(&d["scope"]["patch"])), c_desc(name, role, e, &nc, window.as_ref()));
    m.image = format!("/api/splash/{key}");
    m.h1 = c_h1(name, role);
    // bandeau (refonte-pages.css .rf-hero) : splash du champion, liens Build / Counters / Tier list ; tuiles dessous
    let champ = s(&d["champ"]);
    m.amb = rf_splash(champ);
    m.hero = true;
    let (k, build, tl) = (esc(key), l!("Build {n}", "{n} build"), l!("Tier list {rf}", "{rf} tier list"));
    m.aside = format!(
        "<nav class=\"rf-ctl\" aria-label=\"{}\"><a href=\"/champion/{k}\">{build}</a><a href=\"/champion/{k}/counters\" aria-current=\"page\">Counters</a><a href=\"/tierlist/ranked/{role}\">{tl}</a></nav>",
        t("Pages du champion", "Champion pages")
    );
    let kv = |v: String, l: String| format!("<li><b class=\"num\">{v}</b><span>{l}</span></li>");
    let mut kp = format!(
        "{}{}{}",
        kv(format!("<span class=\"{}\">{}</span>", wr_class(f(&e["wr"]), f(&e["g"])), pct(f(&e["wr"]))), l!("victoires, {n} {}", "win rate, {n} {}", en_role(role))),
        kv(tier_shield(s(&e["tier"]), true), l!("Tier {}", "Tier {}", en_role(role))),
        kv(int(f(&e["g"])), t("Parties analysées", "Games analysed").into())
    );
    if let Some(o) = nc.first() {
        kp.push_str(&kv(format!("{} <small>{}</small>", esc(&o.name), pct(100.0 - o.wr)), t("Counter le plus sûr", "Safest counter").into()));
    }
    if let Some(w) = &window {
        kp.push_str(&kv(l!("niv. {}", "lvl {}", esc(&w.0)), l!("Fenêtre d'échange, {} des kills pour {n}", "Trading window, {} of kills for {n}", pct(w.1))));
    }
    m.tiles = format!("<ul class=\"mdx-k ct-k\">{kp}</ul>");
    let msc = if lane.scope.is_null() { &d["scope"] } else { &lane.scope };
    m.answer = jg(c_answer(name, role, &scope_in(msc), e, &nc, &counters, np.first().copied(), window.as_ref()), role);
    m.fresh = format!("{} {}", fresh_ranked(&d["scope"], f(&e["g"])), mu_scope(&lane.scope)).trim_end().to_string();
    let crumb = if crate::i18n::en() { format!("{name} counters") } else { format!("Counters {}", de(name).replace("&amp;", "&")) };
    m.crumbs = vec![(l!("Build {name} {rf}", "{name} {rf} build"), format!("/champion/{key}")), (crumb, m.path.clone())];
    m.body = jg(b, role);
    m
}

// ---------------------------------------------------------------- page ARAM, Arena, Mayhem

fn other_mode(d: &Value, mode: &str, modes: &[&str], path: String, pos: Option<(usize, usize)>, ranked: Option<(f64, String, String)>, near: &[(String, String, f64)]) -> Meta {
    let key = s(&d["key"]);
    let name = s(&d["name"]);
    let e = &d["entry"];
    let mf = mode_fr(mode);
    let n = esc(name);
    let champ = s(&d["champ"]);
    let arena = mode == "arena";
    let core = arr(&d["items"]["core"]);
    let top: Vec<String> = core.iter().filter(|x| x["boots"] != true).take(3).map(|x| esc(s(&x["name"]))).collect();
    let augs = arr(&d["augments"]["popular"]);
    // certains noms d'augments sont des phrases terminees par un point
    let an = |x: &Value| esc(s(&x["name"]).trim_end_matches('.'));
    let aug3: Vec<String> = augs.iter().take(3).map(an).collect();
    let mut b = String::new();
    let grid = |kind: &str, l: &[Value], wr: bool| tiles_grid(&l.iter().map(|x| tile(&icon(kind, &vid(&x["id"]), 64, ""), x, &an(x), wr)).collect::<Vec<_>>());
    if !augs.is_empty() {
        b.push_str(&sec("augments", &mh_augs(name), if arena { m_no_wr() } else { "" }, &grid("aug", augs, false)));
    }
    if !core.is_empty() {
        let wr = core.iter().any(|x| x.get("wr").is_some());
        let best = core.iter().filter(|x| f(&x["g"]) >= 100.0 && x.get("wr").is_some()).max_by(|a, b| f(&a["wr"]).partial_cmp(&f(&b["wr"])).unwrap_or(std::cmp::Ordering::Equal));
        let mut lead = best.map(|x| m_items_best(name, s(&x["name"]), f(&x["wr"]), f(&x["g"]))).unwrap_or_default();
        // l'objet le plus construit face a celui des trois premiers qui gagne le plus (ARAM, Mayhem : winrate permis)
        let top3: Vec<&Value> = core.iter().filter(|x| x["boots"] != true).take(3).collect();
        if let (true, Some(a), Some(w)) = (wr, top3.first(), top3.iter().max_by(|a, b| f(&a["wr"]).total_cmp(&f(&b["wr"])))) {
            lead.push_str(&if s(&a["name"]) == s(&w["name"]) {
                l!(
                    "<p>{} est à la fois l'objet le plus construit ({} des parties) et celui des trois premiers qui gagne le plus ({}).</p>",
                    "<p>{} is both the most built item ({} of games) and the top winner of the first three ({}).</p>",
                    esc(s(&a["name"])),
                    pct(f(&a["pick"])),
                    pct(f(&a["wr"]))
                )
            } else {
                l!(
                    "<p>{} est l'objet le plus construit ({} des parties, {} de victoires), mais {} gagne plus souvent : {} sur {} parties.</p>",
                    "<p>{} is the most built item ({} of games, {} win rate), but {} wins more often: {} over {} games.</p>",
                    esc(s(&a["name"])),
                    pct(f(&a["pick"])),
                    pct(f(&a["wr"])),
                    esc(s(&w["name"])),
                    pct(f(&w["wr"])),
                    int(f(&w["g"]))
                )
            });
        }
        if arena && augs.is_empty() {
            lead.push_str(m_no_wr());
        }
        let x = sec("objets-mode", &mh_items(name, mf), &lead, &grid("item", core, wr));
        b.push_str(&if augs.is_empty() { x } else { in_band(x, hue(champ, 14)) });
    } else if arena && augs.is_empty() {
        b.push_str(m_no_wr());
    }
    // ARAM, Mayhem : taille de l'echantillon et marge du winrate (intervalle de Wilson a 95 %)
    let (g, w) = (f(&e["g"]), f(&e["g"]) * f(&e["wr"]) / 100.0);
    if !arena && g >= 30.0 {
        let (lo, hi) = (wilson_lb(w, g), 100.0 - wilson_lb(g - w, g));
        let verdict = if lo > 50.0 {
            l!("même au bas de la fourchette, {n} gagne plus d'une partie sur deux.", "even at the low end, {n} wins more than half of these games.")
        } else if hi < 50.0 {
            l!("même au haut de la fourchette, {n} reste sous la moitié de parties gagnées.", "even at the high end, {n} stays below half of games won.")
        } else {
            l!("la fourchette contient 50 %, donc l'écart à une partie sur deux n'est pas encore tranché.", "the range includes 50%, so the gap from an even win rate isn't settled yet.")
        };
        // la fourchette sur une regle, avec le trait des 50 % ; le texte dit la meme chose
        let (a, z) = (lo.min(50.0) - 2.0, hi.max(50.0) + 2.0);
        let x = |v: f64| (v - a) / (z - a) * 100.0;
        let mark = |v: f64, c: &str, l: String| format!("<b class=\"num {c}\" style=\"--x:{:.1}%\">{l}</b>", x(v));
        let ci = format!(
            "<div class=\"a-panel cp-ci\" aria-hidden=\"true\"><div style=\"--lo:{:.1}%;--hi:{:.1}%;--mid:{:.1}%\"><i></i>{}{}{}{}</div></div>",
            x(lo),
            100.0 - x(hi),
            x(50.0),
            mark(lo, "lo", pct(lo)),
            mark(hi, "hi", pct(hi)),
            mark(f(&e["wr"]), &format!("v {}", wr_class(f(&e["wr"]), g)), pct(f(&e["wr"]))),
            mark(50.0, "m", l!("50 %", "50%"))
        );
        b.push_str(&l!(
            "<section class=\"cp-s band cp-cis\" style=\"--h:{}\"><header class=\"cp-h\"><h2>Winrate {} en {mf}\u{a0}: <em>échantillon et marge</em></h2><div class=\"cp-lead\"><p>{} de victoires sur {} parties. Avec cet échantillon, l'intervalle de confiance à 95 % va de {} à {} : {verdict}</p></div></header>{ci}</section>",
            "<section class=\"cp-s band cp-cis\" style=\"--h:{}\"><header class=\"cp-h\"><h2>{} {mf} win rate: <em>sample size and margin</em></h2><div class=\"cp-lead\"><p>{} win rate over {} games. With this sample, the 95% confidence interval runs from {} to {}: {verdict}</p></div></header>{ci}</section>",
            hue(champ, -26),
            if crate::i18n::en() { n.clone() } else { de(name) },
            pct(f(&e["wr"])),
            int(g),
            pct(lo),
            pct(hi)
        ));
    }
    let mut end: Vec<String> = vec![];
    if let (Some((i, tot)), false) = (pos, arena) {
        let mut x = format!("<h2>{}</h2>", mh_tier(name, mf));
        let what = l!("{} de victoires", "a {} win rate", pct(f(&e["wr"])));
        x.push_str(&l!(
            "<p>Tier {} et {}e sur {tot} champions dans la <a href=\"/tierlist/{mode}\">tier list {mf}</a>, avec {what}. {n} apparaît dans {} des parties du mode.</p>",
            "<p>Tier {} and #{} of {tot} champions in the <a href=\"/tierlist/{mode}\">{mf} tier list</a>, with {what}. {n} shows up in {} of games in this mode.</p>",
            esc(s(&e["tier"])),
            i + 1,
            pct(f(&e["pr"]))
        ));
        if !near.is_empty() {
            let li: Vec<String> = near.iter().map(|(w, c, x)| format!("{w} {} ({})", esc(c), pct(*x))).collect();
            x.push_str(&l!("<p>Voisins au classement : {}.</p>", "<p>Neighbours in the ranking: {}.</p>", li.join(t(" ; ", "; "))));
        }
        end.push(x);
    }
    if let Some((_, _, roles)) = &ranked {
        end.push(l!("<h2>{}</h2><p>En classé, {n} se joue {roles}.{}</p>", "<h2>{}</h2><p>In ranked, {n} is played {roles}.{}</p>", mh_ranked(name), item_swap(core, arr(&d["rankedCore"]), mf)));
    }
    end.push(if crate::i18n::en() {
        links(
            &format!("After the {n} {mf} build"),
            &[format!("<a href=\"/champion/{}\">{n} ranked build, runes included</a>", esc(key)), format!("<a href=\"/tierlist/{mode}\">All champions in {mf}</a>")],
        )
    } else {
        links(
            &format!("Après le build {mf} {}", de(name)),
            &[format!("<a href=\"/champion/{}\">Build classé {}, runes comprises</a>", esc(key), de(name)), format!("<a href=\"/tierlist/{mode}\">Tous les champions en {mf}</a>")],
        )
    });
    b.push_str(&ends(&end));

    let names: Vec<String> = core.iter().filter(|x| x["boots"] != true).take(1).map(|x| s(&x["name"]).to_string()).collect();
    let mut m = Meta::new(path, m_title(name, mode, mf), m_desc(name, mode, mf, e, &names));
    m.image = format!("/api/splash/{key}");
    m.h1 = m_h1(name, mf);
    m.bn_name = champ.to_string();
    m.pic = name.to_string();
    m.bn_pills = champ_controls(key, mode, modes, "", "");
    let games = (big("", int(f(&e["g"]))), t("parties", "games"));
    if arena {
        // deux chiffres seulement (pas de winrate en Arena, regle de Riot) : dans le bandeau, pas dans une bande a moitie vide
        m.bn_sub = format!("<ul class=\"cp-f\"><li>{}<small>{}</small></li><li>{}<small>{}</small></li></ul>", big("", pct(f(&e["pr"]))), t("présence", "presence"), games.0, games.1);
    } else {
        let mut l = vec![(super::tier_shield(s(&e["tier"]), true), t("niveau", "tier"))];
        if let Some((i, tot)) = pos {
            l.push((big("", format!("{}<i>\u{a0}/\u{a0}{tot}</i>", i + 1)), t("rang", "rank")));
        }
        l.push((big(wr_class(f(&e["wr"]), f(&e["g"])), pct(f(&e["wr"]))), t("winrate", "win rate")));
        l.push((big("", pct(f(&e["pr"]))), t("pickrate", "pick rate")));
        l.push(games);
        m.tiles = kpis(super::tone(champ), &l);
    }
    m.answer = m_answer(name, mode, mf, e, &top, &aug3, if arena { None } else { pos }, ranked.as_ref().map(|(w, r, _)| (*w, r.as_str())));
    m.fresh = fresh_line(s(&d["patch"]), f(&e["g"]));
    m.crumbs = vec![(l!("Tier list {mf}", "{mf} tier list"), format!("/tierlist/{mode}")), (l!("{name} en {mf}", "{name} in {mf}"), m.path.clone())];
    m.body = b;
    m
}

/// page d'un mode (ARAM, Arena, Mayhem) avec sa regle d'indexation
fn mode_page(app: &App, key: &str, mode: &str) -> Option<Meta> {
    let mut d = app.tier.champion(key, mode, None, &app.dd)?;
    let ck = s(&d["key"]).to_string();
    d["rankedCore"] = app.tier.champion(key, "ranked", None, &app.dd).map_or(Value::Null, |x| x["items"]["core"].clone());
    let tl = app.tier.tierlist(mode, None, &app.dd);
    let all = arr(&tl["champs"]);
    let pos = all.iter().position(|c| s(&c["key"]) == ck).map(|p| (p, all.len()));
    let rk = app.tier.tierlist("ranked", None, &app.dd);
    let mut rr: Vec<&Value> = arr(&rk["champs"]).iter().filter(|c| s(&c["key"]) == ck).collect();
    rr.sort_by(|a, b| f(&b["pr"]).partial_cmp(&f(&a["pr"])).unwrap_or(std::cmp::Ordering::Equal));
    let ranked = rr.first().map(|c| {
        let roles: Vec<String> = rr
            .iter()
            .map(|x| l!("<a href=\"{}\">{}</a> (tier {}, {} de victoires)", "<a href=\"{}\">{}</a> (tier {}, {} win rate)", role_href(&ck, s(&x["role"]), s(&c["role"])), en_role(s(&x["role"])), esc(s(&x["tier"])), pct(f(&x["wr"]))))
            .collect();
        (f(&c["wr"]), s(&c["role"]).to_string(), roles.join(", "))
    });
    // champions juste au-dessus et au-dessous dans la tier list du mode
    let near: Vec<(String, String, f64)> = pos
        .map(|(p, _)| {
            [(p.checked_sub(1), t("juste au-dessus,", "just above,")), (Some(p + 1), t("juste en dessous,", "just below,"))]
                .into_iter()
                .filter_map(|(i, w)| i.and_then(|i| all.get(i)).map(|c| (w.to_string(), s(&c["name"]).to_string(), f(&c["wr"]))))
                .collect()
        })
        .unwrap_or_default();
    let modes: Vec<&str> = ["aram", "arena", "mayhem"].into_iter().filter(|x| *x == mode || mode_entry(app, x, &ck).is_some()).collect();
    let mut m = other_mode(&d, mode, &modes, format!("/champion/{ck}/{mode}"), pos, ranked, if mode == "arena" { &[] } else { &near });
    let sc = app.tier.scope();
    let cur_ok = tl["patch"] == current_patch(app);
    // ARAM : sans leur bloc FAQ ces pages passent sous 300 mots, mais leur demande est mesuree (« jinx aram », releve
    // du 16/12/2026) : le compte des mots ne vaut que pour Arena et Mayhem.
    let enough = f(&d["entry"]["g"]) >= ARAM_MIN && (mode == "aram" || prose_words(&m) >= PROSE_MIN);
    let arena_ok = mode != "arena" || (sc["legacy"] != true && tl["patch"] == sc["patch"]);
    m.index = cur_ok && enough && arena_ok;
    m.updated = stamp(app);
    Some(m)
}

// ---------------------------------------------------------------- routes

/// ?patch= et ?rank=tous : la meme fiche recalculee pour un patch ou tous les rangs (demandee par le script, app.js
/// championPage) ; l'adresse canonique reste celle de la fiche
pub async fn champion(State(app): St, h: HeaderMap, Path(p): Path<Vec<(String, String)>>, axum::extract::Query(q): axum::extract::Query<HashMap<String, String>>) -> Response {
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
    let (patch, rank) = (q.get("patch").map(|x| x.as_str()), q.get("rank").map(|x| x.as_str()));
    // vue sans assez de parties a un poste : pas de fiche
    let Some(d) = app.tier.champion_at(&key, mode, role.as_deref(), patch, rank, &app.dd).filter(|d| (patch.is_none() && rank.is_none()) || !d["entry"].is_null()) else {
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
    let mut cx = ctx(&app, &ck, s(&d["entry"]["role"]), patch, rank);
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
            "key": name.replace(['\'', ' '], ""), "champ": name.replace(['\'', ' '], ""), "name": name, "patch": "16.24", "scope": { "patch": "16.24", "band": "emerald_plus" }, "g": 6300,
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
            scope: Value::Null,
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
        assert!(!h.contains("FAQPage") && !h.contains("a-faq"));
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
        let cx = Ctx { lane: lane_fx(), ranks: vec![("fer-bronze", 48.0, 900.0), ("argent", 49.0, 900.0), ("or", 50.0, 900.0), ("diamant", 52.0, 900.0), ("master", 53.0, 700.0)], aram: Some((52.3, 345.0)), arena: Some((4.1, 1001.0)), otp: Value::Null, otp_players: vec![], otp_games: vec![], n_otp: 0.0, n_videos: 0, champ_id: String::new(), abil: vec![], rank_role: None, trees: vec![], rune_names: vec![], trend: vec![], champ_num: 0, def_patch: String::new() };
        let m = ranked(&champ("Ahri", "MIDDLE", 50.6, 87.0), &cx, "/champion/Ahri".into(), true);
        check(&m);
        assert!(m.index && m.answer.starts_with("Avec 50,6 % de victoires"));
        // le chiffre de rune dit de combien de parties il vient, et n'est pas repete trois fois
        assert!(m.answer.contains("des 6\u{202f}300 parties dont nous avons le détail des runes"), "{}", m.answer);
        assert!(main_html(&m).matches("87,0\u{a0}%").count() <= 2);
        assert!(m.body.contains("/matchup/ahri-vs-c0/mid") && m.body.contains("/champion/Ahri/counters"));
        assert!(m.body.contains("Comment jouer Ahri <em>en mid</em>"));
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
    fn counters_nommes_au_dessus_du_seuil() {
        // Champ0 : pire winrate pour Ahri, mais 120 parties (sous NAME_MIN) : dans le tableau, jamais nomme
        let mut fx = lane_fx();
        fx.opps[0] = Opp::new("C0", "Champ0", 80.0, 80.0 * 0.40, 50.0, None);
        let m = counters_page(&champ("Ahri", "MIDDLE", 50.6, 87.0), &fx);
        check(&m);
        assert!(!m.answer.contains("Champ0") && !m.desc.contains("Champ0"), "{}", m.answer);
        assert!(m.answer.contains("Champ") && m.body.contains("Comment jouer contre <em>Ahri</em>"), "{}", m.answer);
        assert!(m.title.starts_with("Counter Ahri Mid") && m.desc.starts_with("Meilleurs counters d'Ahri"), "{} / {}", m.title, m.desc);
        // aucun counter au seuil : le plus solide est cite avec ses parties, sans superlatif
        let mut small = lane_fx();
        small.opps = (0..4).map(|i| Opp::new(&format!("C{i}"), &format!("Champ{i}"), 80.0, 80.0 * 0.44, 50.0, None)).collect();
        let m = counters_page(&champ("Ahri", "MIDDLE", 50.6, 87.0), &small);
        assert!(m.answer.starts_with("Aucun adversaire de voie à plus de 100 parties") && !m.answer.contains("le plus net"), "{}", m.answer);
    }

    #[test]
    fn aucun_pronom_genre() {
        let cx = Ctx { lane: lane_fx(), ranks: vec![("fer-bronze", 48.0, 900.0), ("argent", 49.0, 900.0), ("or", 50.0, 900.0), ("diamant", 54.0, 900.0), ("master", 55.0, 700.0)], aram: Some((52.3, 345.0)), arena: Some((4.1, 1001.0)), otp: Value::Null, otp_players: vec![], otp_games: vec![], n_otp: 0.0, n_videos: 0, champ_id: String::new(), abil: vec![], rank_role: None, trees: vec![], rune_names: vec![], trend: vec![], champ_num: 0, def_patch: String::new() };
        let roles = [("Ahri", "MIDDLE"), ("Jinx", "BOTTOM"), ("Camille", "TOP"), ("Caitlyn", "BOTTOM"), ("Kai'Sa", "BOTTOM"), ("Leona", "UTILITY"), ("Yasuo", "MIDDLE"), ("Lee Sin", "JUNGLE"), ("Garen", "TOP"), ("Thresh", "UTILITY")];
        for (i, (name, role)) in roles.iter().enumerate() {
            let wr = 46.0 + i as f64; // ouvertures et tournures differentes selon le winrate
            no_gender(&text(&ranked(&champ(name, role, wr, 60.0 + i as f64 * 4.0), &cx, format!("/champion/{name}"), true)));
            no_gender(&text(&counters_page(&champ(name, role, wr, 87.0), &lane_fx())));
            let mut d = champ(name, role, wr, 90.0);
            d["entry"] = serde_json::json!({ "tier": "S", "wr": wr + 3.0, "g": 425, "pr": 13.0 });
            for mode in ["aram", "arena"] {
                no_gender(&text(&other_mode(&d, mode, &["aram", "arena"], format!("/champion/{name}/{mode}"), Some((3, 120)), Some((wr, role.to_string(), "au top".into())), &[])));
            }
        }
    }

    #[test]
    fn aram_page() {
        let mut d = champ("Jinx", "BOTTOM", 52.0, 90.0);
        d["entry"] = serde_json::json!({ "tier": "S", "wr": 54.1, "g": 425, "pr": 13.0 });
        d["items"]["core"] = serde_json::json!((0..10).map(|i| serde_json::json!({ "name": format!("Objet numéro {i}"), "pick": 60.0 - i as f64 * 5.0, "wr": 50.0 + i as f64 * 0.4, "g": 250 - i * 20, "boots": i == 0 })).collect::<Vec<_>>());
        let m = other_mode(&d, "aram", &["aram", "arena"], "/champion/Jinx/aram".into(), Some((3, 120)), Some((51.0, "BOTTOM".into(), "en bot (tier S, 51,0 % de victoires)".into())), &[]);
        check(&m);
        assert!(m.answer.contains("3,1 points de plus"), "{}", m.answer);
        // bottes hors de la meta et de la reponse
        assert!(!m.desc.contains("numéro 0") && m.desc.contains("numéro 1"), "{}", m.desc);
        // Arena : taux de selection seulement
        let a = other_mode(&d, "arena", &["aram", "arena"], "/champion/Jinx/arena".into(), Some((3, 120)), None, &[]);
        assert!(!main_html(&a).contains("place moyenne") && !main_html(&a).contains("premières places"));
        let low = { let mut x = d.clone(); x["entry"]["wr"] = serde_json::json!(48.0); x };
        assert!(other_mode(&low, "aram", &["aram", "arena"], "/x".into(), Some((3, 120)), None, &[]).answer.contains("d'ARAM"));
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
            assert!(m.body.contains("Iron and Bronze") && main_html(&m).contains("aria-label=\"Game mode\""));
            fr(&m);
            fr(&ranked(&champ("Lee Sin", "JUNGLE", 47.0, 90.0), &cx, "/champion/LeeSin".into(), true));
            let c = counters_page(&champ("Ahri", "MIDDLE", 50.6, 87.0), &lane_fx());
            check(&c);
            assert!(c.title.starts_with("Ahri Mid counters") && c.answer.contains("Champ") && c.desc.starts_with("Best counters to Ahri"), "{} | {}", c.title, c.desc);
            fr(&c);
            let mut d = champ("Jinx", "BOTTOM", 52.0, 90.0);
            d["entry"] = serde_json::json!({ "tier": "S", "wr": 54.1, "g": 425, "pr": 13.0 });
            let a = other_mode(&d, "aram", &["aram", "arena"], "/champion/Jinx/aram".into(), Some((3, 120)), Some((51.0, "BOTTOM".into(), "in bot lane".into())), &[]);
            assert!(a.answer.contains("3.1 points higher"), "{}", a.answer);
            fr(&a);
            fr(&other_mode(&d, "arena", &["aram", "arena"], "/champion/Jinx/arena".into(), Some((3, 120)), None, &[]));
        });
        // le francais ne bouge pas hors de la portee anglaise
        assert!(points(2.1) == "2,1 points" && band("1-2") == "1 et 2");
    }

    #[test]
    fn petits_outils() {
        let it = |l: &[&str]| l.iter().map(|n| serde_json::json!({ "name": n })).collect::<Vec<_>>();
        let (x, y) = (it(&["A", "B", "C", "D", "E"]), it(&["C", "B", "A", "F", "G"]));
        assert_eq!(item_swap(&x, &y, "ARAM"), " Parmi les cinq objets les plus construits, D et E remplacent F et G quand on passe du classé à l'ARAM.");
        assert!(item_swap(&x, &x, "ARAM").contains("les mêmes") && item_swap(&x[..4], &y, "ARAM").is_empty());
        assert_eq!(mu_url("Zed", "Ahri", "MIDDLE"), "/matchup/ahri-vs-zed/mid");
        assert_eq!(mu_url("Ahri", "Zed", "BOTTOM"), "/matchup/ahri-vs-zed/adc");
        // tuiles : jamais une case seule sur la derniere rangee ; jour sans l'annee
        let cols = |n: usize| tiles_grid(&vec![String::from("<li></li>"); n]).split("--n:").nth(1).unwrap()[..1].to_string();
        assert_eq!([3, 5, 6, 8, 9, 10].map(cols), ["3", "5", "3", "4", "3", "5"]);
        assert_eq!(day(1797089616), "12 décembre");
        // filtre de patch : la vue par defaut n'a pas de valeur, la vue affichee est choisie, tous rangs coche
        let sc = serde_json::json!({ "band": "all", "patch": "16.23", "patches": [{ "patch": "16.24" }, { "patch": "16.23" }] });
        let fl = filters(&sc, "16.24");
        assert!(fl.contains("<option value=\"\">Patch 26.24</option><option value=\"16.23\" selected>Patch 26.23</option>") && fl.contains("data-v=\"tous\" aria-pressed=\"true\""), "{fl}");
        assert_eq!(band("1-2"), "1 et 2");
        assert_eq!(band("14-18"), "14 à 18");
        assert_eq!((gold(-0.3), gold(12.4), pieces(1.0), pieces(-70.0)), ("0".into(), "+12".into(), "1 pièce d'or".into(), "70 pièces d'or".into()));
        assert_eq!((points(1.34), points(2.1), points(-0.04)), ("1,3 point".into(), "2,1 points".into(), "0 point".into()));
        // ecart calcule sur les chiffres affiches (49,5 et 50,9 -> 1,4)
        assert_eq!(points(diff(50.94, 49.46)), "1,4 point");
        assert!(wilson_lb(600.0, 1000.0) > wilson_lb(65.0, 100.0));
    }
}
