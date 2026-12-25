//! /tierlist, /tierlist/:mode, /tierlist/ranked/:role

use super::*;
use axum::extract::Path;

/// « au top », « en jungle »... (pour les phrases)
pub(crate) fn role_at(r: &str) -> &'static str {
    match r {
        "TOP" => t("au top", "in top lane"),
        "JUNGLE" => t("en jungle", "in the jungle"),
        "MIDDLE" => t("au mid", "in mid lane"),
        "BOTTOM" => t("en bot", "in bot lane"),
        "UTILITY" => t("en support", "at support"),
        _ => "",
    }
}
/// nom du poste dans un titre : « ADC » pour le bot (c'est ce que les joueurs tapent), sinon le nom du poste
fn role_title(r: &str) -> &'static str {
    if r == "BOTTOM" { "ADC" } else { role_fr(r) }
}

/// Tete d'un poste (reponse, questions frequentes, accueil) : seulement un pick courant. Releve du
/// 2026-12-12 (patchs 14.24 a 16.24) : a 1 % de pickrate, Vel'Koz (1,01 %) passait encore en tete des bots ;
/// a 2 %, les tetes de chaque poste sont des picks courants (Zeri, Xayah, Miss Fortune en bot).
pub(crate) const HEAD_PR: f64 = 2.0;
/// et au moins 1 000 parties : marge d'erreur d'environ 3 points (meme seuil que les matchups)
pub(crate) const HEAD_G: f64 = 1000.0;
pub(crate) fn headline(c: &Value) -> bool {
    f(&c["pr"]) >= HEAD_PR && f(&c["g"]) >= HEAD_G
}
/// parties minimales d'un champion pour figurer dans la tier list d'un mode (ARAM, Arena, Mayhem) :
/// sous 100 parties, un taux de victoire varie de plus de 10 points
pub(crate) const MODE_MIN_G: f64 = 100.0;
/// parties du mode sous lesquelles sa tier list n'est pas indexee (ni dans le sitemap)
pub(crate) const MODE_INDEX_G: f64 = 10000.0;
/// la tier list d'un mode est-elle indexable ? (meme regle pour le meta robots et le sitemap)
pub(crate) fn indexable_mode(app: &App, mode: &str) -> bool {
    let t = app.tier.tierlist(mode, None, &app.dd);
    !arr(&t["champs"]).is_empty() && f(&t["matches"]) >= MODE_INDEX_G && (mode != "arena" || t["patch"] == current_patch(app))
}

// ---------------------------------------------------------------- textes

fn t_title_all(p: &str) -> String {
    l!("Tier list LoL {p} : meilleurs champions par poste | ATMapp", "LoL tier list {p}: best champions for every role | ATMapp")
}
/// « best top laners », « meilleurs champions top » : les mots des recherches par poste (rapport du 16/12/2026)
fn t_title_role(r: &str, p: &str) -> String {
    if crate::i18n::en() {
        return match r {
            "TOP" => format!("Best top laners: LoL top tier list (patch {p}) | ATMapp"),
            "JUNGLE" => format!("Best jungle champions: LoL tier list (patch {p}) | ATMapp"),
            "MIDDLE" => format!("Best mid laners: LoL mid tier list (patch {p}) | ATMapp"),
            "BOTTOM" => format!("Best ADC: LoL ADC tier list (patch {p}) | ATMapp"),
            _ => format!("Best supports: LoL support tier list (patch {p}) | ATMapp"),
        };
    }
    match r {
        "BOTTOM" => format!("Meilleurs ADC : tier list LoL {p} | ATMapp"),
        _ => format!("Meilleurs champions {} : tier list LoL {p} | ATMapp", role_fr(r).to_lowercase()),
    }
}
fn t_title_mode(mf: &str) -> String {
    l!("Tier list {mf} LoL : meilleurs champions | ATMapp", "LoL {mf} tier list: best champions | ATMapp")
}
fn t_desc_all(games: f64, n: usize, sc: &str) -> String {
    l!("{} parties classées {sc} : {n} champions classés de S+ à D sur les 5 postes, avec winrate, pickrate et taux de ban.", "{} ranked games {sc}: {n} champions rated S+ to D across all 5 roles, with win rate, pick rate and ban rate.", int(games))
}
fn t_desc_role(rl: &str, games: f64, top: &[String], sc: &str) -> String {
    l!("{} parties classées {sc} : {} en tête de la tier list {rl}. Winrate, pickrate et bans de chaque pick.", "{} ranked games {sc}: {} top the {rl} tier list. Win rate, pick rate and bans for every pick.", int(games), top.join(", "))
}
fn t_desc_mode(mf: &str, games: f64, n: usize) -> String {
    l!("{} parties d'{mf} : {n} champions à au moins {} parties, avec leur tier, leur taux de victoire et leur nombre de parties.", "{} {mf} games: {n} champions with at least {} games each, with their tier, win rate and games played.", int(games), int(MODE_MIN_G))
}
fn t_h1_all() -> String {
    t("Tier list LoL : les meilleurs champions des cinq postes", "LoL tier list: the best champions in all five roles").into()
}
fn t_h1_role(r: &str, rn: &str) -> String {
    if r == "BOTTOM" { t("Tier list bot (ADC) LoL : meilleurs champions en classé", "LoL bot (ADC) tier list: best champions in ranked").into() } else { l!("Tier list {rn} LoL : meilleurs champions en classé", "LoL {rn} tier list: best champions in ranked") }
}
fn t_h1_mode(mf: &str) -> String {
    l!("Tier list {mf} : meilleurs champions", "{mf} tier list: best champions")
}
/// « Zeri (52,1 % sur 34 842 parties) »
fn wr_n(c: &Value) -> String {
    l!("{} ({} sur {} parties)", "{} ({} over {} games)", champ_a(s(&c["key"]), s(&c["name"])), pct(f(&c["wr"])), int(f(&c["g"])))
}
/// les memes champions, tries par le taux de victoire affiche
fn by_wr(l: &[&Value]) -> Vec<String> {
    let mut v = l.to_vec();
    v.sort_by(|a, b| f(&b["wr"]).partial_cmp(&f(&a["wr"])).unwrap());
    v.iter().map(|c| wr_n(c)).collect()
}
fn et(l: &[String]) -> String {
    match l {
        [] => String::new(),
        [a] => a.clone(),
        [init @ .., last] => format!("{}{}{last}", init.join(", "), t(" et ", " and ")),
    }
}
fn t_answer_role(at: &str, heads: &[&Value], n: usize, splus: usize, games: f64, sc: &str) -> String {
    let names: Vec<String> = heads.iter().map(|c| esc(s(&c["name"]))).collect();
    l!(
        "Sur {} parties classées de League of Legends {sc}, les champions les mieux classés {at} parmi les picks courants (au moins {} % de pickrate) sont {}. Par taux de victoire : {}. Le classement range {n} champions joués à ce poste, dont {splus} en tier S+, à partir de parties collectées via l'API de Riot Games.",
        "Across {} League of Legends ranked games {sc}, the highest-rated champions {at} among common picks (at least {}% pick rate) are {}. By win rate: {}. The ranking covers {n} champions played in this role, {splus} of them in S+ tier, built from games collected through the Riot Games API.",
        int(games),
        HEAD_PR,
        et(&names),
        by_wr(heads).join(", ")
    )
}
fn t_answer_all(best: &[String], games: f64, sc: &str) -> String {
    l!(
        "Sur {} parties classées de League of Legends {sc}, le champion le mieux classé de chaque poste parmi les picks courants : {}. Chaque champion est noté dans son poste selon son taux de victoire et sa popularité.",
        "Across {} League of Legends ranked games {sc}, the highest-rated common pick in each role: {}. Each champion is rated within its role on win rate and popularity.",
        int(games),
        best.join(", ")
    )
}
fn t_answer_mode(mf: &str, top: &[String], n: usize, games: f64, arena: bool) -> String {
    let crit = if arena { t("leur place moyenne et leur taux de première place", "average placement and first-place rate") } else { t("leur taux de victoire et leur popularité", "win rate and popularity") };
    l!(
        "La tier list {mf} de League of Legends repose sur {} parties du mode, un petit échantillon : sur 100 parties, un taux de victoire varie d'environ 10 points. {n} champions dépassent {} parties et sont classés selon {crit}. En tête : {}.",
        "The League of Legends {mf} tier list is based on {} games of the mode, a small sample: over 100 games, a win rate can swing by about 10 points. {n} champions pass {} games and are ranked by {crit}. At the top: {}.",
        int(games),
        int(MODE_MIN_G),
        top.join(", ")
    )
}
fn h_role_table(rl: &str) -> String {
    l!("Classement complet des champions {rl}", "Every {rl} champion, ranked")
}
/// titre d'une colonne du classement par poste
fn h_role_top(rl: &str) -> String {
    l!("Les 10 meilleurs champions {rl}", "The 10 best {rl} champions")
}
fn t_role_more(r: &str, rl: &str, n: usize) -> String {
    l!(
        "<a href=\"/tierlist/ranked/{r}\">Les {n} champions {rl} classés</a> avec leur taux de ban · mis à jour en continu",
        "<a href=\"/tierlist/ranked/{r}\">All {n} ranked {rl} champions</a> with their ban rate · updated continuously"
    )
}
fn h_all_table() -> &'static str {
    t("Classement de tous les champions, <em>tous postes</em>", "Every champion in <em>every role</em>, ranked")
}
/// commande qui deplie la fin du tableau unique (TL_FIRST lignes visibles, le reste est dans la page)
fn t_all_rows(n: usize) -> String {
    l!("Afficher les {n} lignes du classement", "Show all {n} rows of the ranking")
}
fn h_by_role() -> &'static str {
    t("Le top 10 <em>de chaque poste</em>", "The top 10 <em>in each role</em>")
}
fn t_by_role() -> &'static str {
    t("Chaque champion est noté face aux autres champions de son poste : un tier S en jungle ne se compare pas à un tier S en support.", "Each champion is rated against the others in its role: an S tier jungler can't be compared with an S tier support.")
}
/// ordre du classement global : tier d'abord (calcule dans chaque poste), puis score ; meme ordre dans app.js tierlist()
pub(super) fn global_order<'a>(champs: &[&'a Value]) -> Vec<&'a Value> {
    let rank = |c: &Value| ["S+", "S", "A", "B", "C", "D"].iter().position(|t| *t == s(&c["tier"])).unwrap_or(6);
    let mut l = champs.to_vec();
    l.sort_by(|a, b| rank(a).cmp(&rank(b)).then(f(&b["score"]).total_cmp(&f(&a["score"]))));
    l
}
/// champions en S+ ou S mais sous le seuil de tete de poste
fn t_rare(at: &str, l: &[String]) -> String {
    l!(
        "<p>Picks rares qui gagnent {at} : {}. Classés en S+ ou S, ils restent sous {} % de pickrate, trop peu joués pour être cités en tête du poste.</p>",
        "<p>Rare picks that win {at}: {}. They're rated S+ or S but stay under {}% pick rate, too rarely played to be listed at the top of the role.</p>",
        et(l),
        HEAD_PR
    )
}
fn h_climb(at: &str) -> String {
    l!("Les picks les plus sûrs {at} <em>pour monter en classé</em>", "Safest picks {at} <em>to climb ranked</em>")
}
fn t_climb(at: &str, med: f64) -> String {
    l!(
        "<p>Parmi les champions joués {at} dans au moins {} parties (la moitié la plus jouée du poste), ceux qui gagnent le plus. Beaucoup de parties et un bon taux de victoire : c'est le profil le moins risqué pour grimper.</p>",
        "<p>The champions with the best win rate among those played {at} in at least {} games (the most-played half of the role). Lots of games and a good win rate: that's the lowest-risk profile for climbing.</p>",
        int(med)
    )
}
fn h_method() -> &'static str {
    t("Comment ATMapp <em>calcule les tiers</em>", "How ATMapp <em>calculates tiers</em>")
}
fn t_method(min_g: f64) -> String {
    l!(
        "<p>Le score part du taux de victoire, lissé : chaque champion reçoit 150 parties fictives à 50 %, ce qui ramène vers la moyenne un pick peu joué. S'y ajoute un bonus de popularité, proportionnel au logarithme du pickrate.</p>\
         <p>Un champion n'est cité en tête d'un poste (réponse, accueil) qu'avec au moins {} % de pickrate et {} parties. Il entre dans un poste avec au moins 0,2 % des parties collectées à ce poste ({} parties aujourd'hui) et 10 % de ses propres parties. Les champions sont ensuite rangés dans leur poste, et leur place donne le tier :</p>",
        "<p>The score starts from win rate, smoothed: each champion gets 150 virtual games at 50%, which pulls a rarely played pick back toward the average. A popularity bonus is added on top, proportional to the log of pick rate.</p>\
         <p>A champion is only listed at the top of a role (answer, home page) with at least {}% pick rate and {} games. It enters a role with at least 0.2% of the games collected in that role ({} games today) and 10% of its own games. Champions are then ranked within their role, and their position sets the tier:</p>",
        HEAD_PR,
        int(HEAD_G),
        int(min_g)
    )
}
const TIER_BANDS: [(&str, &str); 6] = [("S+", "6 % premiers du poste"), ("S", "de 6 à 18 %"), ("A", "de 18 à 40 %"), ("B", "de 40 à 70 %"), ("C", "de 70 à 90 %"), ("D", "10 % derniers")];
const TIER_BANDS_EN: [(&str, &str); 6] = [("S+", "Top 6% of the role"), ("S", "6 to 18%"), ("A", "18 to 40%"), ("B", "40 to 70%"), ("C", "70 to 90%"), ("D", "Bottom 10%")];
/// rangs comptes par la vue par defaut, et pourquoi un champion a deux lignes
fn t_method_scope(emerald_plus: bool) -> String {
    let ranks = if emerald_plus {
        t(
            "Par défaut, la tier list compte les parties Émeraude, Diamant, Maître, Grand Maître et Challenger. Le filtre de rang passe à tous les rangs ou recalcule le classement sur les seules parties du rang choisi, de Fer à Maître et plus.",
            "By default, the tier list counts Emerald, Diamond, Master, Grandmaster and Challenger games. The rank filter switches to all ranks, or recalculates the ranking using only games from the rank you pick, from Iron to Master and above.",
        )
    } else {
        t("La tier list compte tous les rangs, de Fer à Challenger. Le filtre de rang recalcule le classement sur les seules parties du rang choisi.", "The tier list counts every rank, from Iron to Challenger. The rank filter recalculates the ranking using only games from the rank you pick.")
    };
    l!(
        "<p>{ranks}</p><p>Un champion joué à plusieurs postes a une ligne par poste : son tier dépend des autres champions du même poste.</p>",
        "<p>{ranks}</p><p>A champion played in several roles gets one row per role: its tier depends on the other champions in the same role.</p>"
    )
}
fn t_other_roles(links: &[String]) -> String {
    l!(
        "<h2>Tier list des autres postes</h2><p>{}. Méthode et seuils sur la <a href=\"/tierlist\">tier list de tous les postes</a>.</p>",
        "<h2>Tier lists for other roles</h2><p>{}. Method and thresholds are on the <a href=\"/tierlist\">all-roles tier list</a>.</p>",
        links.join(", ")
    )
}
fn h_modes() -> &'static str {
    t("Tier list <em>ARAM et Arena</em>", "<em>ARAM and Arena</em> tier lists")
}
fn t_modes() -> &'static str {
    t(
        "<p>Les modes hors classé ont leur propre classement : la <a href=\"/tierlist/aram\">tier list ARAM</a>, notée au taux de victoire, et la <a href=\"/tierlist/arena\">tier list Arena</a>, notée à la place moyenne. Pour un duel précis, passez par les <a href=\"/matchups\">matchups</a>.</p>",
        "<p>Unranked modes have their own rankings: the <a href=\"/tierlist/aram\">ARAM tier list</a>, rated by win rate, and the <a href=\"/tierlist/arena\">Arena tier list</a>, rated by average placement. For a specific lane duel, head to <a href=\"/matchups\">matchups</a>.</p>",
    )
}
fn t_mode_method(arena: bool) -> String {
    if arena {
        l!(
            "<h2>Comment la tier list Arena est calculée</h2><p>En Arena, une partie se joue à huit duos et finit sur une place de 1 à 8. Le score suit la place moyenne, lissée par 60 parties fictives à la 4,5e place, avec un bonus de popularité. Seuil d'entrée : {} parties par champion.</p>",
            "<h2>How the Arena tier list is calculated</h2><p>An Arena game is played by eight duos and ends with a placement from 1st to 8th. The score follows average placement, smoothed by 60 virtual games at 4.5th place, plus a popularity bonus. Entry threshold: {} games per champion.</p>",
            int(MODE_MIN_G)
        )
    } else {
        l!(
            "<h2>Comment la tier list ARAM est calculée</h2><p>Le score suit le taux de victoire, lissé par 150 parties fictives à 50 %, avec un bonus de popularité. Seuil d'entrée : {} parties par champion.</p>",
            "<h2>How the ARAM tier list is calculated</h2><p>The score follows win rate, smoothed by 150 virtual games at 50%, plus a popularity bonus. Entry threshold: {} games per champion.</p>",
            int(MODE_MIN_G)
        )
    }
}
fn t_mode_back() -> &'static str {
    t("<p>Retour à la <a href=\"/tierlist\">tier list classée</a>, poste par poste.</p>", "<p>Back to the <a href=\"/tierlist\">ranked tier list</a>, role by role.</p>")
}
/// calcul du tier d'un poste, sur sa page (la methode complete est sur /tierlist)
fn t_role_method(at: &str, n: usize, min_g: f64) -> String {
    l!(
        "<p>Les {n} champions joués {at} dans au moins {} parties reçoivent un score : taux de victoire lissé plus un bonus de popularité. Leur place dans le poste donne le tier, de S+ à D.</p>",
        "<p>The {n} champions played {at} in at least {} games get a score: smoothed win rate plus a popularity bonus. Their position within the role sets the tier, from S+ to D.</p>",
        int(min_g)
    )
}

// ---------------------------------------------------------------- page

/// colonnes de la maquette (2026-12-13) : tendance (photos quotidiennes du winrate) et objets recommandes (les 5
/// objets finis les plus construits, nos parties), par « cle|poste ». Rien d'invente : moins de 3 photos, pas de courbe.
pub(crate) struct Extra {
    snaps: Vec<Value>,
    items: std::collections::HashMap<String, Vec<(i64, String)>>,
}
pub(crate) fn extra(app: &App, l: &[&Value]) -> Extra {
    extra_n(app, l, 5)
}
/// `n` objets recommandes par ligne (accueil : 10, en deux rangees de 5 comme la maquette)
pub(crate) fn extra_n(app: &App, l: &[&Value], n: usize) -> Extra {
    let items = l.iter().map(|c| (format!("{}|{}", s(&c["key"]), s(&c["role"])), app.tier.core_items(s(&c["key"]), s(&c["role"]), n, &app.dd))).collect();
    Extra { snaps: app.tier.snaps(), items }
}
/// courbe du winrate jour par jour (14 photos au plus) : ambre si elle monte, bleue si elle baisse
pub(crate) fn spark(ex: &Extra, key: &str, role: &str) -> String {
    let k = format!("{key}|{role}");
    let v: Vec<f64> = ex.snaps.iter().filter_map(|x| x["wr"][&k].as_f64()).collect();
    let v = &v[v.len().saturating_sub(14)..];
    if v.len() < 3 {
        return String::new();
    }
    let (lo, hi) = v.iter().fold((f64::MAX, f64::MIN), |(a, b), x| (a.min(*x), b.max(*x)));
    let span = (hi - lo).max(0.4);
    let n = (v.len() - 1) as f64;
    let pts: Vec<String> = v.iter().enumerate().map(|(i, x)| format!("{:.1},{:.1}", i as f64 * 56.0 / n, 18.0 - (x - lo) / span * 16.0)).collect();
    let up = v[v.len() - 1] >= v[0];
    l!(
        "<svg class=\"a-spark {}\" viewBox=\"0 0 56 20\" width=\"56\" height=\"20\" role=\"img\" aria-label=\"Winrate sur {} jours : de {} à {}\"><polyline points=\"{}\"/></svg>",
        "<svg class=\"a-spark {}\" viewBox=\"0 0 56 20\" width=\"56\" height=\"20\" role=\"img\" aria-label=\"Win rate over {} days: {} to {}\"><polyline points=\"{}\"/></svg>",
        if up { "up" } else { "down" },
        v.len(),
        pct(v[0]),
        pct(v[v.len() - 1]),
        pts.join(" ")
    )
}
pub(crate) fn rec_items(ex: &Extra, key: &str, role: &str) -> String {
    ex.items
        .get(&format!("{key}|{role}"))
        .map(|l| l.iter().map(|(id, n)| format!("<img src=\"/api/img/item/{id}.png\" width=\"22\" height=\"22\" alt=\"{}\" loading=\"lazy\">", esc(n))).collect())
        .unwrap_or_default()
}
/// libelle du poste sous le nom du champion (icone + nom court)
pub(crate) fn role_small(r: &str) -> String {
    let l = match r {
        "TOP" => "Top",
        "JUNGLE" => "Jungle",
        "MIDDLE" => "Mid",
        "BOTTOM" => "ADC",
        "UTILITY" => "Support",
        _ => return String::new(),
    };
    format!("<small class=\"a-tl-r\">{}{l}</small>", role_svg(r))
}

/// tableau d'une tier list : rang, champion, tier, winrate (echelle + barre), pickrate et bans (barres), parties.
/// Les barres et les couleurs sont dans le HTML (variables CSS) : rien ne depend du script.
fn tl_table(caption: &str, l: &[&Value], arena: bool, ex: Option<&Extra>) -> String {
    tl_table_multi(caption, &[("", l.to_vec())], arena, ex)
}
/// meme tableau, une ou plusieurs listes : une <tbody data-hrole="POSTE"> par liste, la premiere visible (accueil :
/// le script bascule d'un poste a l'autre sur place)
pub(crate) fn tl_table_multi(caption: &str, lists: &[(&str, Vec<&Value>)], arena: bool, ex: Option<&Extra>) -> String {
    let Some((_, first)) = lists.first().filter(|x| !x.1.is_empty()) else { return String::new() };
    let bans = !arena && first.iter().any(|c| c["br"].is_number());
    let mut h = format!("<table class=\"a-tbl a-tlt\" data-sortable><caption>{}</caption><thead><tr><th scope=\"col\" class=\"n a-rk\">#</th><th scope=\"col\">Champion</th><th scope=\"col\" class=\"c\" data-sort>Tier</th>", esc(caption));
    if arena {
        h.push_str(t("<th scope=\"col\" class=\"n\" data-sort>1re place</th><th scope=\"col\" class=\"n\" data-sort=\"asc\">Place moyenne</th>", "<th scope=\"col\" class=\"n\" data-sort>1st place</th><th scope=\"col\" class=\"n\" data-sort=\"asc\">Avg. placement</th>"));
    } else {
        h.push_str(t("<th scope=\"col\" class=\"n\" data-sort>Winrate</th><th scope=\"col\" class=\"n\" data-sort>Pickrate</th>", "<th scope=\"col\" class=\"n\" data-sort>Win rate</th><th scope=\"col\" class=\"n\" data-sort>Pick rate</th>"));
        if bans {
            h.push_str(t("<th scope=\"col\" class=\"n\" data-sort data-pri=\"2\">Banrate</th>", "<th scope=\"col\" class=\"n\" data-sort data-pri=\"2\">Bans</th>"));
        }
    }
    h.push_str(t("<th scope=\"col\" class=\"n\" data-sort data-pri=\"2\">Parties</th>", "<th scope=\"col\" class=\"n\" data-sort data-pri=\"2\">Games</th>"));
    if ex.is_some() {
        h.push_str(t("<th scope=\"col\" class=\"c\" data-pri=\"3\">Tendance</th><th scope=\"col\" data-pri=\"3\">Recommandé</th>", "<th scope=\"col\" class=\"c\" data-pri=\"3\">Trend</th><th scope=\"col\" data-pri=\"3\">Recommended</th>"));
    }
    h.push_str("</tr></thead>");
    for (n, (reg, l)) in lists.iter().enumerate() {
        h.push_str(&if lists.len() == 1 { "<tbody>".to_string() } else { format!("<tbody data-hrole=\"{reg}\"{}>", if n == 0 { "" } else { " hidden" }) });
        h.push_str(&tl_rows(l, arena, bans, ex));
        h.push_str("</tbody>");
    }
    h.push_str("</table>");
    h
}
fn tl_rows(l: &[&Value], arena: bool, bans: bool, ex: Option<&Extra>) -> String {
    let max = |k: &str| l.iter().map(|c| f(&c[k])).fold(0.0, f64::max);
    let (mpr, mbr, mt1) = (max("pr"), max("br"), max("top1"));
    let mut h = String::new();
    for (i, c) in l.iter().enumerate() {
        let g = f(&c["g"]);
        let th = champ_th(s(&c["champ"]), s(&c["key"]), s(&c["name"]));
        let th = if ex.is_some() { format!("<th scope=\"row\"><a class=\"a-champ\" href=\"/champion/{}\"><img src=\"/api/img/champion/{}.png\" width=\"40\" height=\"40\" alt=\"\" loading=\"lazy\"><span><b>{}</b>{}</span></a></th>", esc(s(&c["key"])), esc(s(&c["champ"])), esc(s(&c["name"])), role_small(s(&c["role"]))) } else { th };
        h.push_str(&format!("<tr><td class=\"n a-rk\">{}</td>{th}<td class=\"c\" data-v=\"{}\">{}</td>", i + 1, f(&c["score"]), tier_badge(s(&c["tier"]))));
        if arena {
            h.push_str(&rate_td(Some(f(&c["top1"])), mt1, ""));
            h.push_str(&format!("<td class=\"n\" data-v=\"{}\">{}</td>", f(&c["pl"]), nf1(f(&c["pl"]))));
        } else {
            h.push_str(&wr_td(f(&c["wr"]), g, c["dwr"].as_f64()));
            h.push_str(&rate_td(Some(f(&c["pr"])), mpr, ""));
            if bans {
                h.push_str(&rate_td(c["br"].as_f64(), mbr, " data-pri=\"2\" data-m=\"ban\""));
            }
        }
        h.push_str(&format!("<td class=\"n a-g\" data-v=\"{g}\" data-pri=\"2\">{}</td>", int(g)));
        if let Some(ex) = ex {
            h.push_str(&format!("<td class=\"c a-tl-sp\" data-pri=\"3\">{}</td><td class=\"a-tl-it\" data-pri=\"3\">{}</td>", spark(ex, s(&c["key"]), s(&c["role"])), rec_items(ex, s(&c["key"]), s(&c["role"]))));
        }
        h.push_str("</tr>");
    }
    h
}
/// lignes visibles du tableau unique avant « afficher tout » (r-lists.css .tl-long)
const TL_FIRST: usize = 50;
/// panneau d'un classement : titre (h2), portraits par tier facultatifs, tableau. Au-dela de TL_FIRST lignes, la suite est
/// dans la page mais repliee : une case a cocher la deplie, le filtre par nom cherche dans tout (CSS seul, aucun script).
fn panel(id: &str, title: &str, board: &str, table: &str, rows: usize) -> String {
    let long = rows > TL_FIRST + 20;
    let more = if long { format!("<label class=\"hb-more tl-more\"><input type=\"checkbox\" class=\"sr-only\">{}</label>", t_all_rows(rows)) } else { String::new() };
    let h = if title.is_empty() { String::new() } else { format!("<h2 class=\"tl-h\" id=\"{id}\">{title}</h2>") };
    format!("<section class=\"a-panel tl-p{}\"{}>{h}{board}{table}{more}</section>", if long { " tl-long" } else { "" }, if title.is_empty() { String::new() } else { format!(" aria-labelledby=\"{id}\"") })
}
/// la tier list d'un coup d'oeil : une ligne par tier, les portraits dans l'ordre du score (jumeau : app.js tlBoard)
fn board(l: &[&Value], arena: bool) -> String {
    let rows: String = TIER_BANDS
        .iter()
        .filter_map(|(tier, _)| {
            let li: String = l
                .iter()
                .filter(|c| s(&c["tier"]) == *tier)
                .map(|c| {
                    let n = esc(s(&c["name"]));
                    let v = if arena { nf1(f(&c["pl"])) } else { pct(f(&c["wr"])) };
                    format!("<li><a href=\"/champion/{}\" title=\"{n} · {v}\"><img src=\"/api/img/champion/{}.png\" width=\"52\" height=\"52\" alt=\"{n}\" loading=\"lazy\"></a></li>", esc(s(&c["key"])), esc(s(&c["champ"])))
                })
                .collect();
            (!li.is_empty()).then(|| format!("<li>{}<ul>{li}</ul></li>", tier_shield(tier, true)))
        })
        .collect();
    format!("<ol class=\"tl-b\" aria-label=\"{}\">{rows}</ol>", t("Champions par tier", "Champions by tier"))
}
/// cartes a l'image du champion, cinq de front : (ligne du haut, teinte, champion, ligne du bas)
fn cards(app: &App, l: &[(String, i64, &Value, String)]) -> String {
    let li: String = l
        .iter()
        .map(|(top, h, c, bot)| {
            format!(
                "<li style=\"--h:{h}\"><a href=\"/champion/{}\">{}<span class=\"tl-ct\">{top}</span><b>{}</b><span class=\"num\">{bot}</span></a></li>",
                esc(s(&c["key"])),
                tile_img(app.dd.champ_by_id(s(&c["champ"])).key),
                esc(s(&c["name"]))
            )
        })
        .collect();
    format!("<ul class=\"tl-5\">{li}</ul>")
}
fn wr_b(c: &Value) -> String {
    format!("<b class=\"{}\">{}</b>", wr_class(f(&c["wr"]), f(&c["g"])), pct(f(&c["wr"])))
}

/// barre de controles : modes et postes sont des liens (pages du serveur) ; rang, patch et filtre sont rendus
/// desactives et actives par le script (ils recalculent la vue interactive), pour que rien ne bouge au chargement.
fn controls(app: &App, mode: &str, role: Option<&str>, sc: &Value, _patch: &str, rank: Option<&str>, exact: bool) -> String {
    let cur = |b: bool| if b { " aria-current=\"page\"" } else { "" };
    let mut c = String::from("<div class=\"a-controls\" data-tl-controls>");
    let rq = rank.map(|r| format!("?rank={r}")).unwrap_or_default();
    if mode != "ranked" {
        c.push_str(&format!("<nav class=\"a-tabs\" aria-label=\"{}\"><a href=\"/tierlist\">{}</a>", t("Mode de jeu", "Game mode"), t("Classé", "Ranked")));
        for m in ["aram", "arena", "mayhem"].into_iter().filter(|m| *m == mode || (*m != "mayhem" && !arr(&app.tier.tierlist(m, None, &app.dd)["champs"]).is_empty())) {
            c.push_str(&format!("<a href=\"/tierlist/{m}\"{}>{}</a>", cur(m == mode), mode_fr(m)));
        }
        c.push_str("</nav>");
    } else {
        // un seul groupe : tous les postes, puis chaque poste (ARAM et Arena sont dans le menu)
        c.push_str(&format!("<nav class=\"a-seg\" aria-label=\"{}\"><a href=\"/tierlist{rq}\"{}>{}</a>", t("Poste", "Role"), cur(role.is_none()), t("Tous<span> les postes</span>", "All<span> roles</span>")));
        for (r, rn) in ROLES {
            let l = if r == "BOTTOM" { "ADC" } else { rn };
            c.push_str(&format!("<a href=\"/tierlist/ranked/{r}{rq}\"{}>{}<span>{l}</span></a>", cur(role == Some(r)), role_svg(r)));
        }
        c.push_str("</nav>");
    }
    c.push_str("<div class=\"a-push\">");
    if mode == "ranked" {
        let p = scope_title(sc);
        // filtre de rang : pastilles avec l'embleme, vrais liens (?rank=) vers la page du serveur
        let base = match role { Some(r) => format!("/tierlist/ranked/{r}"), None => "/tierlist".to_string() };
        let first = if sc["legacy"] == true { t("Tous rangs", "All ranks") } else { t("Émeraude+", "Emerald+") };
        let mut groups: Vec<(&str, &str, &[&str])> = vec![("", first, if sc["legacy"] == true { &["IRON", "GOLD", "CHALLENGER"] } else { &["EMERALD"] })];
        groups.extend([
            ("fer-bronze", t("Fer-Bronze", "Iron-Bronze"), &["IRON"][..]),
            ("argent", t("Argent", "Silver"), &["SILVER"][..]),
            ("or", t("Or", "Gold"), &["GOLD"][..]),
            ("platine", t("Platine", "Platinum"), &["PLATINUM"][..]),
            ("emeraude", t("Émeraude", "Emerald"), &["EMERALD"][..]),
            ("diamant", t("Diamant", "Diamond"), &["DIAMOND"][..]),
            ("master", t("Master+", "Master+"), &["MASTER"][..]),
        ]);
        if sc["legacy"] != true {
            groups.push(("tous", t("Tous rangs", "All ranks"), &["IRON", "GOLD", "CHALLENGER"]));
        }
        let cur_r = rank.unwrap_or("");
        let chips: String = groups
            .iter()
            .map(|(k, l, ic)| {
                let href = if k.is_empty() { base.clone() } else { format!("{base}?rank={k}") };
                let on = *k == cur_r;
                format!(
                    "<a class=\"a-rkc\" href=\"{href}\" rel=\"nofollow\"{} title=\"{l}\">{}<span>{l}</span></a>",
                    if on { " aria-current=\"page\"" } else { "" },
                    ic.iter().map(|r| format!("<img src=\"/ranks/mini/{r}.svg\" alt=\"\" width=\"20\" height=\"18\">")).collect::<String>()
                )
            })
            .collect();
        let (cur_l, cur_i) = groups.iter().find(|g| g.0 == cur_r).map(|g| (g.1, g.2[0])).unwrap_or((first, "EMERALD"));
        c.push_str(&format!(
            "<details class=\"a-pill a-pill-rk\"><summary><img src=\"/ranks/mini/{cur_i}.svg\" alt=\"\" width=\"22\" height=\"20\"><span class=\"sr-only\">{}</span> <b>{cur_l}</b></summary><div class=\"a-rankf\" id=\"tlrank\" role=\"group\" aria-label=\"{}\">{chips}</div></details><label class=\"a-pill\"><select class=\"a-select\" id=\"tlpatch\" aria-label=\"Patch\" disabled><option>{p}</option></select></label>",
            t("Rang :", "Rank:"),
            t("Rang", "Rank")
        ));
    }
    let fq = t("Filtrer un champion", "Filter champions");
    c.push_str(&format!("<input type=\"search\" class=\"a-input\" id=\"tlq\" placeholder=\"{fq}\" aria-label=\"{fq}\" disabled></div></div>"));
    if rank.is_some() && !exact {
        c.push_str(&format!("<p class=\"a-rknote\">{}</p>", t(
            "Winrate du champion dans ce rang, tous postes confondus ; le pickrate par poste et les bans sont ceux de tous les rangs. Le détail par rang et par poste arrive avec les prochaines parties collectées.",
            "Champion win rate in this rank, all roles combined; pick rate by role and bans are from all ranks. The per-rank, per-role detail arrives with the next games we collect."
        )));
    }
    c
}

pub async fn tierlist(State(app): St, h: HeaderMap, p: Option<Path<Vec<(String, String)>>>, q: axum::extract::Query<std::collections::HashMap<String, String>>) -> Response {
    let p = p.map(|x| x.0).unwrap_or_default();
    let get = |k: &str| p.iter().find(|x| x.0 == k).map(|x| x.1.clone());
    let mode = mode_of(&get("mode").unwrap_or_default());
    let role = get("role").filter(|r| ROLES.iter().any(|x| x.0 == r) && mode == "ranked");
    // filtre de rang (?rank=or ...) : page du serveur, meme mise en page, pas indexee (canonique = sans filtre)
    let rank: Option<String> = q.get("rank").filter(|r| mode == "ranked" && (crate::tier::rank_tiers(r).is_some() || r.as_str() == "tous")).cloned();
    let t = app.tier.tierlist(mode, rank.as_deref(), &app.dd);
    let patch = s(&t["patch"]).to_string();
    let games = f(&t["matches"]);
    // les chiffres affiches sont ceux du rang choisi : la phrase, la ligne de donnees et la description le disent
    let mut scope = t["scope"].clone();
    if let Some(r) = &rank {
        scope["band"] = json!(r);
    }
    let sc = scope_in(&scope);
    let champs: Vec<&Value> = arr(&t["champs"]).iter().collect();
    let names = |l: &[&Value]| -> Vec<String> { l.iter().take(3).map(|c| esc(s(&c["name"]))).collect() };
    let min_g = (games * 0.002).max(30.0);
    let mut b = String::new();
    let mut tiles = String::new();
    let (path, title, desc, h1, answer);
    match &role {
        Some(r) => {
            let rn = role_fr(r);
            // anglais : le poste garde sa majuscule (« Mid tier list »)
            let rl = if crate::i18n::en() { rn.to_string() } else { rn.to_lowercase() };
            let at = role_at(r);
            let l: Vec<&Value> = champs.iter().copied().filter(|c| s(&c["role"]) == r).collect();
            // tetes du poste : ordre du score, picks courants seulement
            let heads: Vec<&Value> = l.iter().copied().filter(|c| headline(c)).take(3).collect();
            let rare: Vec<String> = l.iter().filter(|c| !headline(c) && matches!(s(&c["tier"]), "S+" | "S")).map(|c| l!("{} ({} sur {} parties, {} de pickrate)", "{} ({} over {} games, {} pick rate)", champ_a(s(&c["key"]), s(&c["name"])), pct(f(&c["wr"])), int(f(&c["g"])), pct(f(&c["pr"])))).collect();
            let splus = l.iter().filter(|c| s(&c["tier"]) == "S+").count();
            // picks surs : moitie la plus jouee du poste, tries par taux de victoire
            let mut gs: Vec<f64> = l.iter().map(|c| f(&c["g"])).collect();
            gs.sort_by(|a, b| b.partial_cmp(a).unwrap());
            let med = gs.get(gs.len() / 2).copied().unwrap_or(0.0);
            let mut climb: Vec<&Value> = l.iter().copied().filter(|c| f(&c["g"]) >= med).collect();
            climb.sort_by(|a, b| f(&b["wr"]).partial_cmp(&f(&a["wr"])).unwrap());
            climb.truncate(5);
            answer = t_answer_role(at, &heads, l.len(), splus, games, &sc);
            b.push_str(&controls(&app, mode, Some(r), &t["scope"], &patch, rank.as_deref(), t["exact"] == true));
            let tbl = h_role_table(&rl);
            b.push_str(&panel("tl-role", &tbl, &board(&l, false), &tl_table(&tbl, &l, false, Some(&extra(&app, &l))), l.len()));
            let rare = if rare.is_empty() { String::new() } else { t_rare(at, &rare) };
            if !climb.is_empty() {
                let cs: Vec<(String, i64, &Value, String)> = climb
                    .iter()
                    .map(|c| (tier_badge(s(&c["tier"])), tone(s(&c["champ"])), *c, format!("{} <small>{}</small>", wr_b(c), l!("{} parties", "{} games", int(f(&c["g"]))))))
                    .collect();
                b.push_str(&format!("<section class=\"band\" style=\"--h:{}\"><div class=\"band-h\"><h2>{}</h2>{}</div>{}{rare}</section>", role_tone(r), h_climb(at), t_climb(at, med), cards(&app, &cs)));
            } else {
                b.push_str(&rare);
            }
            let links: Vec<String> = ROLES.iter().filter(|x| x.0 != r).map(|x| l!("<a href=\"/tierlist/ranked/{}\">tier list {}</a>", "<a href=\"/tierlist/ranked/{}\">{} tier list</a>", x.0, if crate::i18n::en() { x.1.to_string() } else { x.1.to_lowercase() })).collect();
            b.push_str(&format!("<section class=\"band wb tone-white\" style=\"--h:{}\"><div class=\"wb-t\"><div>{}</div><div>{}</div></div></section>", role_tone(r), t_other_roles(&links), t_role_method(at, l.len(), min_g)));
            path = format!("/tierlist/ranked/{r}");
            title = t_title_role(r, &pn(&t["scope"]["patch"]));
            desc = t_desc_role(&rl, games, &names(&heads), &sc);
            h1 = t_h1_role(r, rn);
        }
        None if mode == "ranked" => {
            let best: Vec<String> = ROLES.iter().filter_map(|(r, _)| champs.iter().find(|c| s(&c["role"]) == *r && headline(c)).map(|c| format!("{} {}", wr_n(c), role_at(r)))).collect();
            answer = t_answer_all(&best, games, &sc);
            // le meilleur champion de chaque poste (image, poste, nom, winrate), pose sur le bas du bandeau
            let cs: Vec<(String, i64, &Value, String)> = ROLES
                .iter()
                .filter_map(|(r, _)| champs.iter().find(|c| s(&c["role"]) == *r && headline(c)).map(|c| (*r, *c)))
                .map(|(r, c)| (format!("{}{}", role_svg(r), role_title(r)), role_tone(r), c, format!("{} <small>WR</small>", wr_b(c))))
                .collect();
            tiles = format!("<section class=\"tl-top\" aria-label=\"{}\">{}</section>", crate::i18n::t("Meilleur champion de chaque poste", "Best champion in each role"), cards(&app, &cs));
            b.push_str(&controls(&app, mode, None, &t["scope"], &patch, rank.as_deref(), t["exact"] == true));
            // un seul classement, tous postes (Edwin, 2026-12-24) ; le detail par poste suit en colonnes
            let all = global_order(&champs);
            let cap = h_all_table().replace("<em>", "").replace("</em>", "");
            b.push_str(&panel("tl-all", h_all_table(), "", &tl_table(&cap, &all, false, Some(&extra(&app, &all))), all.len()));
            let cols: String = ROLES
                .iter()
                .map(|(r, rn)| {
                    let rl = if crate::i18n::en() { rn.to_string() } else { rn.to_lowercase() };
                    let rl = if *r == "BOTTOM" { "ADC".to_string() } else { rl };
                    let l: Vec<&Value> = all.iter().copied().filter(|c| s(&c["role"]) == *r).collect();
                    let li: String = l
                        .iter()
                        .take(10)
                        .map(|c| {
                            format!(
                                "<li><a href=\"/champion/{}\">{}<span><b>{}</b><small>{}<span class=\"num {}\">{}</span></small></span></a></li>",
                                esc(s(&c["key"])),
                                icon("champion", s(&c["champ"]), 40, ""),
                                esc(s(&c["name"])),
                                tier_badge(s(&c["tier"])),
                                wr_class(f(&c["wr"]), f(&c["g"])),
                                pct(f(&c["wr"]))
                            )
                        })
                        .collect();
                    format!("<li style=\"--h:{}\"><h3>{}<span>{}</span></h3><ol>{li}</ol><p>{}</p></li>", role_tone(r), role_svg(r), h_role_top(&rl), t_role_more(r, &rl, l.len()))
                })
                .collect();
            b.push_str(&format!("<section class=\"band\" style=\"--h:328\"><div class=\"band-h\"><h2>{}</h2><p>{}</p></div><ul class=\"ro-g tl-ro\">{cols}</ul></section>", h_by_role(), t_by_role()));
            let tb = if crate::i18n::en() { &TIER_BANDS_EN } else { &TIER_BANDS };
            // part de chaque tier : la barre est a l'echelle (6, 12, 22, 30, 20, 10 % du poste)
            let bands: String = tb.iter().zip([6, 12, 22, 30, 20, 10]).map(|((a, z), w)| format!("<tr><td class=\"c\">{}</td><td><span class=\"tl-ds\" style=\"--w:{w}\">{z}</span></td></tr>", tier_badge(a))).collect();
            b.push_str(&format!(
                "<section class=\"band wb tone-white\" style=\"--h:308\"><h2>{}</h2><div class=\"wb-t\"><div>{}{}</div><table class=\"a-tbl tl-d\">{}<tbody>{bands}</tbody></table></div></section>",
                h_method(),
                t_method(min_g),
                t_method_scope(s(&t["scope"]["band"]) == "emerald_plus"),
                crate::i18n::t(
                    "<caption>Tiers et place dans le poste</caption><thead><tr><th scope=\"col\" class=\"c\">Tier</th><th scope=\"col\">Place dans le poste</th></tr></thead>",
                    "<caption>Tiers and position within the role</caption><thead><tr><th scope=\"col\" class=\"c\">Tier</th><th scope=\"col\">Position in the role</th></tr></thead>"
                )
            ));
            // ARAM et Arena : une image par mode, son champion de tete
            let md: String = ["aram", "arena"]
                .iter()
                .filter_map(|m| {
                    let x = app.tier.tierlist(m, None, &app.dd);
                    let c = arr(&x["champs"]).iter().find(|c| f(&c["g"]) >= MODE_MIN_G)?;
                    let id = s(&c["champ"]);
                    let v = if *m == "arena" { l!("{} de 1re place", "{} first place", pct(f(&c["top1"]))) } else { format!("{} WR", pct(f(&c["wr"]))) };
                    Some(format!(
                        "<li style=\"--h:{}\"><a href=\"/tierlist/{m}\"><img src=\"{}\" width=\"1215\" height=\"717\" alt=\"\" loading=\"lazy\"><b>{}</b><span>{} · <span class=\"num\">{v}</span></span></a></li>",
                        tone(id),
                        rf_splash(id),
                        l!("Tier list {}", "{} tier list", mode_fr(m)),
                        esc(s(&c["name"]))
                    ))
                })
                .collect();
            b.push_str(&format!("<section class=\"band\" style=\"--h:312\"><div class=\"band-h\"><h2>{}</h2>{}</div><ul class=\"tl-md\">{md}</ul></section>", h_modes(), t_modes()));
            path = "/tierlist".into();
            title = t_title_all(&pn(&t["scope"]["patch"]));
            desc = t_desc_all(games, champs.len(), &sc);
            h1 = t_h1_all();
        }
        None => {
            let arena = mode == "arena";
            let mf = mode_fr(mode);
            // ponytail: seuil applique a l'affichage ; les tiers viennent de tier.rs (seuil 0,4 % du mode, 15 parties min)
            let l: Vec<&Value> = champs.iter().copied().filter(|c| f(&c["g"]) >= MODE_MIN_G).collect();
            let top3: Vec<&Value> = l.iter().copied().take(3).collect();
            let top: Vec<String> = if arena {
                let mut v = top3.clone();
                v.sort_by(|a, b| f(&b["top1"]).partial_cmp(&f(&a["top1"])).unwrap());
                v.iter().map(|c| l!("{} ({} de 1re place sur {} parties)", "{} ({} first-place rate over {} games)", champ_a(s(&c["key"]), s(&c["name"])), pct(f(&c["top1"])), int(f(&c["g"])))).collect()
            } else {
                by_wr(&top3)
            };
            answer = t_answer_mode(mf, &top, l.len(), games, arena);
            b.push_str(&controls(&app, mode, None, &t["scope"], &patch, rank.as_deref(), t["exact"] == true));
            b.push_str(&panel("", "", &board(&l, arena), &tl_table(&l!("Tier list {mf}", "{mf} tier list"), &l, arena, None), l.len()));
            b.push_str(&format!("<section class=\"band wb tone-white\" style=\"--h:308\">{}{}</section>", t_mode_method(arena), t_mode_back()));
            path = format!("/tierlist/{mode}");
            title = t_title_mode(mf);
            desc = t_desc_mode(mf, games, l.len());
            h1 = t_h1_mode(mf);
        }
    }
    let mut m = Meta::new(path, title, desc);
    m.h1 = h1;
    m.answer = answer;
    m.fresh = if mode == "ranked" { fresh_ranked(&scope, games) } else { fresh_line(&patch, games) };
    m.crumbs = vec![("Tier list".into(), "/tierlist".into())];
    if m.path != "/tierlist" {
        let label = match &role {
            Some(r) => l!("Tier list {}", "{} tier list", if crate::i18n::en() { role_fr(r).to_string() } else { role_fr(r).to_lowercase() }),
            None => l!("Tier list {}", "{} tier list", mode_fr(mode)),
        };
        m.crumbs.push((label, m.path.clone()));
    }
    m.image = champs.iter().find(|c| role.as_deref().map_or(true, |r| s(&c["role"]) == r) && (mode != "ranked" || headline(c))).map(|c| format!("/api/splash/{}", esc(s(&c["champ"])))).unwrap_or_default();
    // bandeau : le meme champion que l'image de partage
    if !m.image.is_empty() {
        m.amb = format!("{}?v={DDV}", m.image);
    }
    m.hero = true;
    // liste d'un poste : la teinte du poste ; tous les postes : celle du site ; mode : celle du champion de tete
    m.hue = if mode == "ranked" { Some(role_tone(role.as_deref().unwrap_or(""))) } else { None };
    m.tiles = tiles;
    m.updated = stamp(&app);
    m.body = b;
    m.index = rank.is_none() && (mode == "ranked" || indexable_mode(&app, mode));
    render(&app, &h, m)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn tete_de_poste() {
        // Singed mid, 0,28 % de pickrate et S+ : jamais en tete ; Ekko, 4,45 % sur 31 936 parties : oui
        assert!(!headline(&json!({ "pr": 0.28, "g": 2011.0 })));
        assert!(!headline(&json!({ "pr": 1.01, "g": 7241.0 })));
        assert!(headline(&json!({ "pr": 4.45, "g": 31936.0 })));
        assert!(!headline(&json!({ "pr": 5.0, "g": 900.0 })));
        // liste de reponse triee par le taux affiche
        let a = json!({ "key": "A", "name": "A", "wr": 51.0, "g": 1000.0 });
        let b = json!({ "key": "B", "name": "B", "wr": 53.0, "g": 1000.0 });
        let l = by_wr(&[&a, &b]);
        assert!(l[0].contains(">B<") && l[1].contains(">A<"));
        assert_eq!(et(&["a".into(), "b".into(), "c".into()]), "a, b et c");
        assert_eq!(role_at("BOTTOM"), "en bot");
        // anglais
        crate::i18n::sync_scope(true, || {
            assert_eq!(et(&["a".into(), "b".into(), "c".into()]), "a, b and c");
            assert_eq!(t_title_role("BOTTOM", "26.24"), "Best ADC: LoL ADC tier list (patch 26.24) | ATMapp");
            assert_eq!(t_h1_mode("ARAM"), "ARAM tier list: best champions");
            assert!(t_answer_role(role_at("MIDDLE"), &[&a], 40, 2, 1000.0, "in patch 16.24").starts_with("Across 1,000 League of Legends ranked games in patch 16.24, the highest-rated champions in mid lane"));
        });
        // classement global : tier d'abord, score ensuite
        let (x, y, z) = (json!({ "tier": "A", "score": 9.0 }), json!({ "tier": "S", "score": 1.0 }), json!({ "tier": "S", "score": 2.0 }));
        let o = global_order(&[&x, &y, &z]);
        assert!(std::ptr::eq(o[0], &z) && std::ptr::eq(o[1], &y) && std::ptr::eq(o[2], &x));
    }
}
