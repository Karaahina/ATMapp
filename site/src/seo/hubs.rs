//! Accueil, /ladder, /studio, /pros, /matchups (hub)

use super::*;
use axum::extract::Query;
use std::collections::HashMap;
use std::time::Duration;
// `t` est souvent une variable locale (la tier list) dans les pages : alias du texte traduit
use crate::i18n::t as tx;

/// parties minimales pour qu'un duel soit liste dans le hub (meme seuil que l'indexation des pages matchup)

fn faq_html(q: &[(String, String)]) -> String {
    let mut b = format!("<h2>{}</h2>", t("Questions fréquentes", "Frequently asked questions"));
    for (q, a) in q {
        b.push_str(&format!("<h3>{q}</h3><p>{a}</p>"));
    }
    b
}
/// « de Jhin », « d'Ezreal » (anglais : le nom seul, « Ezreal counters »)
fn de(name: &str) -> String {
    if crate::i18n::en() {
        return name.to_string();
    }
    // pas de Y : « de Yuumi », « de Yasuo » (consonne a l'oral)
    if name.starts_with(['A', 'E', 'I', 'O', 'U', 'É', 'Â']) { format!("d'{name}") } else { format!("de {name}") }
}
fn signed(x: f64) -> String {
    format!("{}{}", if x > 0.0 { "+" } else { "" }, int(x))
}
/// /matchup/{a}-vs-{b}/{poste} : cles en minuscules, ordre alphabetique
fn mu_href(ka: &str, kb: &str, role: &str) -> String {
    let (a, b) = (ka.to_lowercase(), kb.to_lowercase());
    let (a, b) = if a <= b { (a, b) } else { (b, a) };
    format!("/matchup/{}-vs-{}/{}", esc(&a), esc(&b), role_slug(role))
}
fn et(l: &[String]) -> String {
    match l {
        [] => String::new(),
        [a] => a.clone(),
        [init @ .., last] => l!("{} et {last}", "{} and {last}", init.join(", ")),
    }
}
/// Chiffres de tete partages par l'accueil et /studio (une seule source : la tier list classee par defaut),
/// pour que les deux pages disent la meme chose.
struct Heads {
    games: f64,
    /// le ou les plus bannis (egalite au dixieme affiche), lien vers leur page
    banned: Vec<String>,
    ban_r: f64,
    /// champions les plus joues, tous postes classes confondus : (cle, nom, parties, victoires en %)
    played: Vec<(String, String, f64, f64)>,
}
fn heads(t: &Value) -> Heads {
    let champs = arr(&t["champs"]);
    let mut bans: Vec<(&str, &str, f64)> = vec![];
    let mut tot: Vec<(String, String, f64, f64)> = vec![];
    for c in champs {
        let k = s(&c["key"]);
        if c["br"].is_number() && !bans.iter().any(|x| x.0 == k) {
            bans.push((k, s(&c["name"]), f(&c["br"])));
        }
        let (g, w) = (f(&c["g"]), f(&c["g"]) * f(&c["wr"]) / 100.0);
        match tot.iter_mut().find(|x| x.0 == k) {
            Some(x) => {
                x.2 += g;
                x.3 += w;
            }
            None => tot.push((k.into(), s(&c["name"]).into(), g, w)),
        }
    }
    let ban_r = bans.iter().map(|x| x.2).fold(0.0, f64::max);
    let mut top: Vec<(&str, &str, f64)> = bans.into_iter().filter(|x| ban_r > 0.0 && pct(x.2) == pct(ban_r)).collect();
    top.sort_by(|a, b| a.1.cmp(b.1));
    tot.sort_by(|a, b| b.2.partial_cmp(&a.2).unwrap());
    tot.truncate(10);
    Heads {
        games: f(&t["matches"]),
        banned: top.iter().map(|x| champ_a(x.0, x.1)).collect(),
        ban_r,
        played: tot.into_iter().map(|(k, n, g, w)| (k, n, g, w * 100.0 / g.max(1.0))).collect(),
    }
}
/// « Champion le plus banni : Pyke et Yasuo, à égalité, retirés chacun de 28,6 % des parties où les bans sont comptés. »
fn ban_sentence(h: &Heads) -> String {
    match h.banned.len() {
        0 => String::new(),
        1 => l!("Champion le plus banni : {}, retiré de {} des parties où les bans sont comptés.", "Most banned champion: {}, removed from {} of games where bans are counted.", h.banned[0], pct(h.ban_r)),
        _ => l!("Champions les plus bannis : {}, à égalité, retirés chacun de {} des parties où les bans sont comptés.", "Most banned champions: {}, tied, each removed from {} of games where bans are counted.", et(&h.banned), pct(h.ban_r)),
    }
}
/// « Ezreal est le champion le plus joué, tous postes confondus : 139 687 parties, soit 19,5 % des parties. »
fn played_sentence(h: &Heads) -> String {
    h.played.first().map(|(k, n, g, _)| l!("{} est le champion le plus joué, tous postes confondus : {} parties, soit {} des parties.", "{} is the most played champion across all roles: {} games, or {} of all games.", champ_a(k, n), int(*g), pct(g * 100.0 / h.games.max(1.0)))).unwrap_or_default()
}
fn champ_rows(app: &App) -> (std::sync::Arc<Value>, f64) {
    let t = app.tier.tierlist("ranked", None, &app.dd);
    let g = f(&t["matches"]);
    (t, g)
}

// ---------------------------------------------------------------- textes : accueil

fn home_title() -> &'static str {
    t("ATMapp : stats, builds et tier list LoL en français", "ATMapp: LoL stats, builds and tier list")
}
fn home_desc(games: f64) -> String {
    l!(
        "{} parties classées de League of Legends analysées : builds, runes, tier list et matchups calculés via l'API Riot. Classements et stats globales.",
        "{} League of Legends ranked games analyzed: builds, runes, tier list and matchups computed from the Riot API. Ladder and global stats.",
        int(games)
    )
}
fn home_h1() -> &'static str {
    t("Stats LoL en français, calculées sur nos propres parties", "LoL stats computed from our own games")
}
fn home_answer(games: f64, aram: f64, sc: &str) -> String {
    let aram = if aram > 0.0 { l!(" À part, {} parties d'ARAM alimentent la tier list du mode.", " Separately, {} ARAM games feed the ARAM tier list.", int(aram)) } else { String::new() };
    l!(
        "ATMapp, site de statistiques League of Legends en français, calcule builds, tier list et matchups à partir de {} parties classées {sc}, collectées via l'API officielle de Riot Games. Chaque chiffre affiché indique le nombre de parties sur lequel il repose.{aram}",
        "ATMapp is a League of Legends stats site that computes builds, the tier list and matchups from {} ranked games {sc}, collected through the official Riot Games API. Every number on the site shows how many games it's based on.{aram}",
        int(games)
    )
}
fn home_h_tier() -> String {
    t("Tier list : les cinq meilleurs champions par poste", "Tier list: the top five champions per role").into()
}
fn home_t_tier() -> String {
    l!(
        "<p>Le tableau de la tier list ci-dessus montre le premier champion de chaque poste, parmi ceux joués dans au moins {} % des parties du poste. Chaque nom ouvre le build du champion ; la <a href=\"/tierlist\">tier list</a> complète donne les tiers, le pickrate et le taux de ban de tous les champions.</p>",
        "<p>The tier list table above shows the top champion in each role, among those played in at least {}% of that role's games. Each name opens the champion's build; the full <a href=\"/tierlist\">tier list</a> has the tiers, pick rate and ban rate of every champion.</p>",
        super::tierlist::HEAD_PR
    )
}
fn home_h_picked() -> &'static str {
    t("Champions les plus joués en classé, par poste", "Most played champions in ranked, by role")
}
fn home_h_mu() -> &'static str {
    t("Matchups et counters : qui gagne la lane", "Matchups and counters: who wins lane")
}
fn home_t_mu(counters: &[String]) -> String {
    l!(
        "<p>Le <a href=\"/matchups\">hub des matchups</a> classe les duels de lane les plus joués et les plus déséquilibrés, avec l'écart d'or à 5, 10, 15, 20 et 25 minutes. Pour savoir qui bat un champion précis, sa page counters liste ses adversaires les plus difficiles : {}.</p>",
        "<p>The <a href=\"/matchups\">matchups hub</a> ranks the most played and most lopsided lane matchups, with the gold difference at 5, 10, 15, 20 and 25 minutes. To find out who beats a given champion, its counters page lists its hardest opponents: {}.</p>",
        counters.join(", ")
    )
}
fn home_h_ladder() -> &'static str {
    t("Classement des joueurs et équipes pros", "Player ladder and pro teams")
}
fn home_t_ladder() -> &'static str {
    t(
        "<p>Le <a href=\"/ladder\">classement LoL</a> reprend les joueurs Challenger et Grand Maître de 15 serveurs, relus toutes les 30 minutes. La page <a href=\"/pros\">équipes pros</a> regroupe les effectifs de six ligues et les comptes classés de leurs joueurs. Un <a href=\"/search\">profil de joueur</a> se cherche par Riot ID, avec le #tag.</p>",
        "<p>The <a href=\"/ladder\">LoL ladder</a> lists Challenger and Grandmaster players from 15 servers, refreshed every 30 minutes. The <a href=\"/pros\">pro teams</a> page has the rosters of six leagues and their players' ranked accounts. You can look up a <a href=\"/search\">player profile</a> by Riot ID, with the #tag.</p>",
    )
}
fn home_h_studio() -> String {
    t("Statistiques globales des parties classées", "Global ranked stats").into()
}
fn home_t_studio() -> &'static str {
    t(
        "<p>La page <a href=\"/studio\">statistiques globales</a> réunit aussi les champions les plus joués, les plus bannis, les meilleurs et les pires taux de victoire, puis les runes, sorts, objets et ordres de compétences les plus pris sur l'ensemble des parties.</p>",
        "<p>The <a href=\"/studio\">global stats</a> page also has the most played and most banned champions, the best and worst win rates, and the most picked runes, summoner spells, items and skill orders across all games.</p>",
    )
}
fn home_h_method() -> &'static str {
    t("Comment sont calculées nos stats", "How our stats are computed")
}
fn home_t_method(min_g: f64) -> String {
    l!(
        "<p>Les parties viennent surtout de quatre serveurs : Amérique du Nord, Corée, Viêt Nam et Europe de l'Ouest. Un champion entre dans la tier list d'un poste à partir de {} parties à ce poste ; son build vient des parties jouées à ce poste quand il y en a au moins 80. Une page de matchup n'est mise en avant qu'au-delà de 1 000 parties du duel.</p>\
         <p>Le détail de la collecte et des formules est sur la page <a href=\"/a-propos\">à propos</a>.</p>",
        "<p>Most games come from four servers: North America, Korea, Vietnam and EU West. A champion enters a role's tier list once it has {} games in that role; its build comes from games played in that role when there are at least 80 of them. A matchup page is only featured past 1,000 games of that matchup.</p>\
         <p>How we collect games and compute the numbers is explained on the <a href=\"/a-propos\">about</a> page.</p>",
        int(min_g)
    )
}
// pas de section sur l'appli Windows tant que l'installeur n'existe pas (decision d'Edwin, lot 3)
fn home_search_ph() -> &'static str {
    t("Joueur#TAG, champion, équipe pro", "Player#TAG, champion, pro team")
}
fn home_search_label() -> &'static str {
    t("Rechercher un joueur, un champion ou une équipe", "Search for a player, a champion or a team")
}
fn home_search_go() -> &'static str {
    t("Rechercher", "Search")
}
fn home_h_mu_top() -> &'static str {
    t("Matchups les plus joués, un par poste", "Most played matchups, one per role")
}
fn home_f_mu() -> &'static str {
    t("<a href=\"/matchups\">Choisir un autre matchup</a>", "<a href=\"/matchups\">Pick another matchup</a>")
}
fn home_h_lad() -> &'static str {
    t("Top 5 EUW en Solo/Duo", "EUW Solo/Duo top 5")
}
fn home_mu_pick() -> &'static str {
    t("Comparer deux champions", "Compare two champions")
}
/// petit drapeau en SVG (nos traces, pas d'image ni d'emoji) : Union europeenne, Coree, Etats-Unis, Viet Nam
pub(crate) fn flag_svg(region: &str) -> String {
    let body = match region {
        "euw1" | "eun1" => r##"<rect width="24" height="16" fill="#1f4fbf"/><g fill="#f5c400"><circle cx="12" cy="3.5" r="1"/><circle cx="12" cy="12.5" r="1"/><circle cx="7.5" cy="8" r="1"/><circle cx="16.5" cy="8" r="1"/><circle cx="8.8" cy="4.8" r="1"/><circle cx="15.2" cy="4.8" r="1"/><circle cx="8.8" cy="11.2" r="1"/><circle cx="15.2" cy="11.2" r="1"/></g>"##,
        "kr" => r##"<rect width="24" height="16" fill="#f4f4f4"/><path d="M8.4 8a3.6 3.6 0 0 1 7.2 0z" fill="#cd2e3a"/><path d="M8.4 8a3.6 3.6 0 0 0 7.2 0z" fill="#0047a0"/><g stroke="#111" stroke-width=".8"><path d="M3.5 3.5l2 1.5M3 5l2 1.5M19 10l2 1.5M18.5 11.5l2 1.5M18.5 4.5l2-1.5M19 6l2-1.5M3 11l2 1.5M3.5 12.5l2-1.5"/></g>"##,
        "na1" => r##"<rect width="24" height="16" fill="#f4f4f4"/><g fill="#b22234"><rect y="0" width="24" height="1.8"/><rect y="3.6" width="24" height="1.8"/><rect y="7.2" width="24" height="1.8"/><rect y="10.8" width="24" height="1.8"/><rect y="14.2" width="24" height="1.8"/></g><rect width="10" height="8.6" fill="#3c3b6e"/>"##,
        "vn2" => r##"<rect width="24" height="16" fill="#da251d"/><path d="M12 3.6l1.2 3.4h3.6l-2.9 2.1 1.1 3.4-3-2.1-3 2.1 1.1-3.4-2.9-2.1h3.6z" fill="#ffcd00"/>"##,
        _ => return String::new(),
    };
    format!("<svg class=\"a-flag\" viewBox=\"0 0 24 16\" width=\"20\" height=\"14\" aria-hidden=\"true\">{body}</svg>")
}
fn home_f_lad() -> &'static str {
    t("<a href=\"/ladder\">Classement EUW complet</a>", "<a href=\"/ladder\">Full EUW ladder</a>")
}
fn home_facts() -> [&'static str; 4] {
    if crate::i18n::en() {
        ["Most played", "Most banned", "Best win rate in a role", "Biggest rise"]
    } else {
        ["Le plus joué", "Le plus banni", "Meilleur winrate à un poste", "Plus forte hausse"]
    }
}
fn home_fact_played(share: f64) -> String {
    l!("{} des parties", "{} of games", pct(share))
}
fn home_fact_banned(br: f64) -> String {
    l!("banni dans {}", "banned in {}", pct(br))
}
fn home_faq(games: f64) -> Vec<(String, String)> {
    if crate::i18n::en() {
        return vec![
            ("Where do ATMapp's stats come from?".into(), format!("From the official Riot Games API. ATMapp collects the ranked games itself, {} so far, and computes every number from those games.", int(games))),
            ("How is ATMapp different from a regular tracker?".into(), "The stats are computed from our own games, and every rate shows how many games it's based on. Matchups give the gold difference at 5, 10, 15, 20 and 25 minutes, and pages below the game threshold aren't featured.".into()),
            ("Is ATMapp free?".into(), "Yes. The site doesn't need an account and nothing is paid.".into()),
            ("Does the app work on Mac?".into(), "No, the app is Windows only. The site works in any browser, Mac included.".into()),
        ];
    }
    vec![
        ("D'où viennent les stats ATMapp ?".into(), format!("De l'API officielle de Riot Games. ATMapp collecte lui-même les parties classées, {} à ce jour, et calcule tous les chiffres à partir de ces parties.", int(games))),
        ("En quoi ATMapp diffère-t-il d'un tracker classique ?".into(), "Les stats sont calculées sur nos propres parties et chaque taux affiche son nombre de parties. Les duels donnent l'écart d'or à 5, 10, 15, 20 et 25 minutes, et les pages sous le seuil de parties ne sont pas mises en avant.".into()),
        ("ATMapp est-il gratuit ?".into(), "Oui. Le site ne demande pas de compte et aucune fonction n'est payante.".into()),
        ("L'appli marche-t-elle sur Mac ?".into(), "Non, l'application est pour Windows seulement. Le site fonctionne dans n'importe quel navigateur, Mac compris.".into()),
    ]
}

// ---------------------------------------------------------------- textes : classements

fn ladder_title() -> &'static str {
    t("Classement LoL EUW : top joueurs en soloQ | ATMapp", "LoL EUW ladder: top solo queue players | ATMapp")
}
fn ladder_desc(top: Option<(&str, i64, i64)>) -> String {
    match top {
        Some((n, lp, cut)) => l!(
            "{} LP pour le n°1 EUW, {n}, et {} LP pour entrer en Challenger. Classement Solo/Duo et Flex de 15 serveurs, via l'API Riot.",
            "{} LP for EUW's #1, {n}, and {} LP to make Challenger. Solo/Duo and Flex ladder for 15 servers, from the Riot API.",
            int(lp as f64),
            int(cut as f64)
        ),
        None => t(
            "15 serveurs, Solo/Duo et Flex : joueurs Challenger et Grand Maître classés par LP, avec victoires et défaites, via l'API de Riot Games.",
            "15 servers, Solo/Duo and Flex: Challenger and Grandmaster players ranked by LP, with wins and losses, from the Riot Games API.",
        )
        .into(),
    }
}
fn ladder_h1() -> &'static str {
    t("Classement LoL EUW : les meilleurs joueurs en soloQ", "LoL EUW ladder: the best solo queue players")
}
fn ladder_answer(name: &str, lp: i64, w: i64, l: i64, cut: i64, gm: i64, date: &str) -> String {
    l!(
        "Le n°1 EUW en Solo/Duo est {name} avec {} LP ({} victoires, {} défaites). Il faut {} LP pour être Challenger sur EUW et {} LP pour Grand Maître, au {date}. Les chiffres viennent de l'API de Riot Games et sont relus toutes les 30 minutes.",
        "The EUW Solo/Duo #1 is {name} with {} LP ({} wins, {} losses). It takes {} LP to be Challenger on EUW and {} LP for Grandmaster, as of {date}. The numbers come from the Riot Games API and are refreshed every 30 minutes.",
        int(lp as f64), int(w as f64), int(l as f64), int(cut as f64), int(gm as f64)
    )
}
fn ladder_answer_nodata() -> &'static str {
    t(
        "Le classement liste les joueurs Challenger et Grand Maître de 15 serveurs, en Solo/Duo ou en Flex, triés par points de ligue (LP) avec leurs victoires et défaites. Les chiffres viennent de l'API de Riot Games et sont relus toutes les 30 minutes.",
        "The ladder lists Challenger and Grandmaster players from 15 servers, in Solo/Duo or Flex, sorted by league points (LP) with their wins and losses. The numbers come from the Riot Games API and are refreshed every 30 minutes.",
    )
}
fn ladder_h_top() -> &'static str {
    t("Meilleurs joueurs EUW en Solo/Duo", "Top EUW Solo/Duo players")
}
fn ladder_h_cut() -> &'static str {
    t("Seuils Challenger et Grand Maître sur EUW", "Challenger and Grandmaster cutoffs on EUW")
}
fn ladder_t_cut() -> &'static str {
    t(
        "<p>Le seuil d'un palier est le LP de son dernier joueur. Il bouge tous les jours, au fil des victoires et des défaites du haut du classement.</p>",
        "<p>A tier's cutoff is the LP of its last player. It moves every day as the top of the ladder wins and loses games.</p>",
    )
}
fn ladder_h_reg() -> &'static str {
    t("Classement par serveur, en Solo/Duo ou en Flex", "Ladder by server, Solo/Duo or Flex")
}
fn ladder_h_how() -> &'static str {
    t("Comment est construit ce classement", "How this ladder is built")
}
fn ladder_how() -> &'static str {
    t(
        "<p>ATMapp lit les ligues Challenger et Grand Maître de chaque serveur dans l'API officielle de Riot Games (league-v4), puis les trie par LP. Les 100 premiers sont affichés dans l'interface ; un clic sur un joueur ouvre son profil : rang, champions joués et détail de ses dernières parties.</p>",
        "<p>ATMapp reads each server's Challenger and Grandmaster leagues from the official Riot Games API (league-v4), then sorts them by LP. The top 100 are shown in the app; clicking a player opens their profile: rank, champions played and a breakdown of their recent games.</p>",
    )
}
fn ladder_pros() -> &'static str {
    t(
        "<h2>Suivre les joueurs pros</h2><p>La page <a href=\"/pros\">équipes pros</a> regroupe les effectifs des ligues majeures et les comptes classés de leurs joueurs. Les champions qui gagnent au plus haut niveau sont dans la <a href=\"/tierlist\">tier list</a>.</p>",
        "<h2>Follow pro players</h2><p>The <a href=\"/pros\">pro teams</a> page has the rosters of the major leagues and their players' ranked accounts. The champions winning at the highest level are in the <a href=\"/tierlist\">tier list</a>.</p>",
    )
}
fn ladder_faq(cut: Option<(i64, i64)>, top: Option<&str>) -> Vec<(String, String)> {
    let mut v = vec![];
    if let Some((c, g)) = cut {
        v.push((
            t("Quel est le seuil Challenger sur EUW ?", "What's the Challenger cutoff on EUW?").into(),
            l!(
                "{} LP en Solo/Duo aujourd'hui. Grand Maître commence à {} LP. Les deux seuils bougent chaque jour avec les LP des joueurs.",
                "{} LP in Solo/Duo today. Grandmaster starts at {} LP. Both cutoffs move every day with players' LP.",
                int(c as f64),
                int(g as f64)
            ),
        ));
    }
    if let Some(n) = top {
        v.push((t("Qui est numéro 1 EUW ?", "Who is #1 on EUW?").into(), l!("{n}, en tête de la ligue Challenger Solo/Duo à la dernière lecture du classement.", "{n}, top of the Solo/Duo Challenger league at the last ladder read.")));
    }
    v.push((
        t("Comment voir mon classement ?", "How do I see my rank?").into(),
        t(
            "Cherchez votre Riot ID avec le #tag dans la <a href=\"/search\">recherche de profil</a> : la page affiche votre rang, vos LP et vos dernières parties.",
            "Search your Riot ID with the #tag in the <a href=\"/search\">profile search</a>: the page shows your rank, LP and recent games.",
        )
        .into(),
    ));
    v.push((
        t("Combien de LP pour Master ?", "How much LP for Master?").into(),
        t(
            "Aucun : Master commence à 0 LP, dès la sortie de Diamant I. Les paliers Grand Maître et Challenger dépendent ensuite des LP des autres joueurs.",
            "None: Master starts at 0 LP, right after Diamond I. Grandmaster and Challenger then depend on other players' LP.",
        )
        .into(),
    ));
    v
}
const REGIONS: [(&str, &str, &str); 15] = [
    ("euw1", "Europe de l'Ouest (EUW)", "Europe West (EUW)"), ("eun1", "Europe Nord et Est (EUNE)", "Europe Nordic & East (EUNE)"), ("na1", "Amérique du Nord (NA)", "North America (NA)"), ("kr", "Corée (KR)", "Korea (KR)"),
    ("br1", "Brésil (BR)", "Brazil (BR)"), ("la1", "Amérique latine Nord (LAN)", "Latin America North (LAN)"), ("la2", "Amérique latine Sud (LAS)", "Latin America South (LAS)"), ("oc1", "Océanie (OCE)", "Oceania (OCE)"),
    ("tr1", "Turquie (TR)", "Turkey (TR)"), ("ru", "Russie (RU)", "Russia (RU)"), ("jp1", "Japon (JP)", "Japan (JP)"), ("me1", "Moyen-Orient (ME)", "Middle East (ME)"), ("sg2", "Asie du Sud-Est (SG)", "Southeast Asia (SG)"),
    ("tw2", "Taïwan (TW)", "Taiwan (TW)"), ("vn2", "Viêt Nam (VN)", "Vietnam (VN)"),
];

// ---------------------------------------------------------------- textes : statistiques

fn studio_title() -> String {
    t("Stats LoL : champions, runes et objets en classé | ATMapp", "LoL stats: champions, runes and items in ranked | ATMapp").into()
}
fn studio_desc(games: f64) -> String {
    l!(
        "{} parties classées : champions les plus joués et bannis, meilleurs winrates, runes, sorts et objets les plus pris.",
        "{} ranked games: most played and most banned champions, best win rates, most picked runes, summoner spells and items.",
        int(games)
    )
}
fn studio_h1() -> String {
    t("Stats LoL : qui gagne, qui perd, qui est banni", "LoL stats: who wins, who loses, who gets banned").into()
}
fn studio_answer(best: &str, worst: &str, played: &str, banned: &str, games: f64, sc: &str) -> String {
    l!(
        "Sur {} parties classées de League of Legends {sc}, {best} a le meilleur taux de victoire et {worst} le plus faible. {played} {banned}",
        "Across {} League of Legends ranked games {sc}, {best} has the best win rate and {worst} the worst. {played} {banned}",
        int(games)
    )
}
/// (cle des donnees, titre, colonne du taux, colonne du nombre)
const STUDIO_SECTIONS: [(&str, &str, &str, &str); 3] = [
    ("banned", "Champions les plus bannis", "Banni dans", "Bans"),
    ("best", "Meilleurs taux de victoire", "Présence", "Parties"),
    ("worst", "Plus faibles taux de victoire", "Présence", "Parties"),
];
const STUDIO_SECTIONS_EN: [(&str, &str, &str, &str); 3] = [
    ("banned", "Most banned champions", "Banned in", "Bans"),
    ("best", "Best win rates", "Presence", "Games"),
    ("worst", "Worst win rates", "Presence", "Games"),
];
fn studio_h_runes() -> &'static str {
    t("Runes principales les plus jouées", "Most played keystones")
}
fn studio_h_spells() -> &'static str {
    t("Sorts d'invocateur les plus pris", "Most picked summoner spells")
}
fn studio_h_items() -> &'static str {
    t("Objets finis les plus construits", "Most built finished items")
}
fn studio_h_skills() -> &'static str {
    t("Ordres de compétences les plus fréquents", "Most common skill orders")
}
fn studio_h_up() -> &'static str {
    t("Plus fortes hausses de winrate", "Biggest win rate gains")
}
fn studio_h_down() -> &'static str {
    t("Plus fortes baisses de winrate", "Biggest win rate drops")
}
fn studio_t_moves() -> &'static str {
    t(
        "Écart sur la dernière journée, poste par poste, pour les champions joués dans plus de 1\u{202f}000 parties.",
        "Change over the last day, role by role, for champions played in more than 1,000 games.",
    )
}
fn studio_h_side() -> &'static str {
    t("Victoires selon le côté et le premier objectif", "Win rate by side and first objective")
}
fn studio_h_dur() -> &'static str {
    t("Durée des parties", "Game length")
}
/// premiers objectifs (cle de tier::global_of) : qui gagne quand une equipe le prend la premiere
const STUDIO_FIRST: [(&str, &str, &str); 7] = [
    ("blood", "Équipe qui fait le premier sang", "Team that gets first blood"),
    ("tower", "Équipe qui détruit la première tour", "Team that takes the first tower"),
    ("dragon", "Équipe qui tue le premier dragon", "Team that kills the first dragon"),
    ("herald", "Équipe qui tue le premier héraut", "Team that kills the first Herald"),
    ("grubs", "Équipe qui tue les premières larves", "Team that kills the first Voidgrubs"),
    ("baron", "Équipe qui tue le premier baron", "Team that kills the first Baron"),
    ("inhib", "Équipe qui détruit le premier inhibiteur", "Team that takes the first inhibitor"),
];
/// minute mediane d'un histogramme en tranches de 5 min (interpolee dans sa tranche)
fn median_min(dur: &[f64]) -> f64 {
    let n: f64 = dur.iter().sum();
    let mut cum = 0.0;
    for (i, x) in dur.iter().enumerate() {
        if *x > 0.0 && cum + x >= n / 2.0 {
            return 5.0 * i as f64 + 5.0 * (n / 2.0 - cum) / x;
        }
        cum += x;
    }
    0.0
}
/// Panneaux cote / premier objectif / duree ; vide tant que la vue n'a pas assez de parties avec ces compteurs
fn global_panels(g: &Value) -> String {
    let n = f(&g["n"]);
    if n <= 0.0 {
        return String::new();
    }
    let side = arr(&g["side"]);
    let mut rows: Vec<String> = [t("Équipe du côté bleu", "Blue side team"), t("Équipe du côté rouge", "Red side team")]
        .iter()
        .zip(side)
        .map(|(l, w)| format!("<tr><th scope=\"row\">{l}</th>{}{}</tr>", wr_td(f(w) * 100.0 / n, n, None), games_td(n, "")))
        .collect();
    for (k, fr, en) in STUDIO_FIRST {
        let x = &g["first"][k];
        if f(&x["g"]) > 0.0 {
            rows.push(format!("<tr><th scope=\"row\">{}</th>{}{}</tr>", t(fr, en), wr_td(f(&x["w"]) * 100.0 / f(&x["g"]), f(&x["g"]), None), games_td(f(&x["g"]), "")));
        }
    }
    let (games_h, wins_h) = (tx("Parties", "Games"), tx("Victoires", "Win rate"));
    let t1 = panel(
        "h2",
        "cotes",
        studio_h_side(),
        &l!("<p>{} parties classées</p>", "<p>{} ranked games</p>", int(n)),
        &tbl_rows(studio_h_side(), &[(t("Équipe", "Team"), ""), (wins_h, " class=\"n\""), (games_h, " class=\"n\"")], &rows, ""),
        "",
    );
    let dur: Vec<f64> = arr(&g["dur"]).iter().map(f).collect();
    let (lo, hi) = (dur.iter().position(|x| *x > 0.0).unwrap_or(0), dur.iter().rposition(|x| *x > 0.0).unwrap_or(0));
    let mx = dur.iter().cloned().fold(0.0, f64::max).max(1.0);
    let lab = |i: usize| if i >= 12 { t("60 min et plus", "60+ min").to_string() } else { l!("{} à {} min", "{} to {} min", i * 5, i * 5 + 5) };
    let bars: String = (lo..=hi).map(|i| format!("<li style=\"--h:{:.1}\"><span class=\"num\">{}</span><i></i><small>{}</small></li>", dur[i] * 100.0 / mx, pct(dur[i] * 100.0 / n), if i >= 12 { "60+".to_string() } else { (i * 5).to_string() })).collect();
    let trs: Vec<String> = (lo..=hi).map(|i| format!("<tr><th scope=\"row\">{}</th><td class=\"n\">{}</td>{}</tr>", lab(i), pct(dur[i] * 100.0 / n), games_td(dur[i], ""))).collect();
    let med = median_min(&dur);
    let chart = l!(
        "<ol class=\"a-durh\" role=\"img\" aria-label=\"Répartition des parties par durée, médiane {} minutes\">{bars}</ol><details class=\"a-durt\"><summary>Voir les chiffres</summary>{}</details>",
        "<ol class=\"a-durh\" role=\"img\" aria-label=\"Games by length, median {} minutes\">{bars}</ol><details class=\"a-durt\"><summary>Show the numbers</summary>{}</details>",
        med.round(),
        tbl_rows(studio_h_dur(), &[(t("Durée", "Length"), ""), (t("Part", "Share"), " class=\"n\""), (games_h, " class=\"n\"")], &trs, "")
    );
    let t2 = panel("h2", "duree", studio_h_dur(), &l!("<p>médiane {} min · {} parties classées, par tranche de 5 minutes</p>", "<p>median {} min · {} ranked games, in 5-minute buckets</p>", med.round(), int(n)), &chart, "");
    format!("<div class=\"a-panels a-2\">{t1}{t2}</div>")
}
fn studio_h_read() -> &'static str {
    t("Comment lire ces statistiques", "How to read these stats")
}
fn studio_read() -> &'static str {
    t(
        "<p>La présence est la part des parties où le champion est joué. Les plus joués comptent ses parties à tous les postes où il est classé dans la tier list. Les taux de victoire ne comptent que les champions joués dans au moins 150 parties, pour écarter les picks trop rares. Les objets retenus coûtent au moins 2\u{202f}200 pièces d'or : ce sont des objets finis. Pour le classement poste par poste, voir la <a href=\"/tierlist\">tier list</a>.</p>",
        "<p>Presence is the share of games where the champion is played. The most played list counts a champion's games in every role where it's ranked in the tier list. Win rates only count champions played in at least 150 games, to leave out rare picks. Items listed cost at least 2,200 gold, so they're finished items. For the role-by-role ranking, see the <a href=\"/tierlist\">tier list</a>.</p>",
    )
}
fn studio_faq(scope: &Value, best: &str, best_wr: f64, banned: &str, games: f64, sc: &str) -> Vec<(String, String)> {
    vec![
        (
            timely(scope, t("Quels champions sont forts en ce moment ?", "Which champions are strong right now?").into()),
            l!(
                "{best} gagne le plus : {} de victoires. Le tableau des meilleurs taux de victoire donne les dix premiers, et la <a href=\"/tierlist\">tier list</a> les classe par poste.",
                "{best} wins the most: {} win rate. The best win rates table gives the top ten, and the <a href=\"/tierlist\">tier list</a> ranks them by role.",
                pct(best_wr)
            ),
        ),
        (t("Quel est le champion le plus banni ?", "Which champion is banned the most?").into(), banned.to_string()),
        (
            t("Sur quelles parties sont calculés ces chiffres ?", "Which games are these numbers based on?").into(),
            l!(
                "Sur {} parties classées {sc}, collectées via l'API officielle de Riot Games. La ligne de mise à jour sous le titre indique les patchs couverts.",
                "{} ranked games {sc}, collected through the official Riot Games API. The update line under the title shows which patches are covered.",
                int(games)
            ),
        ),
    ]
}

// ---------------------------------------------------------------- textes : pros

fn pros_title() -> &'static str {
    t("Équipes pros LoL et leurs comptes soloQ | ATMapp", "LoL pro teams and their solo queue accounts | ATMapp")
}
fn pros_desc(teams: usize, leagues: usize, acc: usize) -> String {
    l!(
        "{teams} équipes de {leagues} ligues pros : effectif, poste de chaque joueur et {acc} joueurs avec un compte classé suivi.",
        "{teams} teams from {leagues} pro leagues: rosters, each player's role and {acc} players with a tracked ranked account."
    )
}
fn pros_desc_nodata() -> &'static str {
    t(
        "6 ligues pros (LEC, LCK, LPL, LCS, CBLOL, LCP) : effectif de chaque équipe, poste des joueurs et comptes classés suivis.",
        "6 pro leagues (LEC, LCK, LPL, LCS, CBLOL, LCP): every team's roster, player roles and tracked ranked accounts.",
    )
}
fn pros_answer_nodata() -> &'static str {
    t(
        "Les effectifs des six ligues majeures (LEC, LCK, LPL, LCS, CBLOL et LCP), avec le poste de chaque joueur. Dans l'interface, chaque joueur renvoie vers ses comptes classés pour suivre ses parties en soloQ.",
        "Rosters of the six major leagues (LEC, LCK, LPL, LCS, CBLOL and LCP), with each player's role. In the app, every player links to their ranked accounts so you can follow their solo queue games.",
    )
}
fn pros_h1() -> &'static str {
    t("Équipes pros LoL : effectifs et comptes classés", "LoL pro teams: rosters and ranked accounts")
}
fn pros_answer(year: i32, leagues: &[String], teams: usize, players: usize, acc: usize) -> String {
    l!(
        "{teams} équipes de {} ligues ({}) composent la saison {year}, soit {players} joueurs et coachs. {acc} joueurs ont au moins un compte classé connu, ouvert dans l'interface pour suivre leurs parties en soloQ.",
        "The {year} season has {teams} teams across {} leagues ({}), for {players} players and coaches. {acc} players have at least one known ranked account, which you can open in the app to follow their solo queue games.",
        leagues.len(),
        leagues.join(", ")
    )
}
fn pros_h_league(key: &str, name: &str, region: &str) -> String {
    // region : en francais dans crate::pros::LEAGUES (cache des effectifs, partage entre les langues)
    let region = if crate::i18n::en() {
        match region {
            "Corée" => "Korea",
            "Chine" => "China",
            "Amérique du Nord" => "North America",
            "Brésil" => "Brazil",
            "Pacifique" => "Pacific",
            r => r,
        }
    } else {
        region
    };
    l!("{} : {} ({})", "{}: {} ({})", esc(key), esc(name), esc(region))
}

// ---------------------------------------------------------------- textes : hub matchups

fn mu_title() -> &'static str {
    t("Matchups LoL : winrate et or à 10 min par duel | ATMapp", "LoL matchups: win rate and gold at 10 min per lane | ATMapp")
}
fn mu_desc(n: usize, games: f64) -> String {
    l!(
        "{n} duels de lane à plus de 1 000 parties : winrate, écart d'or à 10 minutes et build de chaque côté. Calcul sur {} parties classées.",
        "{n} lane matchups with over 1,000 games: win rate, gold difference at 10 minutes and the build on each side. Based on {} ranked games.",
        int(games)
    )
}
fn mu_h1() -> &'static str {
    t("Matchups LoL : comparez deux champions en lane", "LoL matchups: compare two champions in lane")
}
fn mu_answer(top: &[String]) -> String {
    l!(
        "Les duels de lane les plus joués : {}. Chaque page de matchup donne le taux de victoire du face-à-face, l'écart d'or et de niveau à 5, 10, 15, 20 et 25 minutes, et le build de chaque côté.",
        "The most played lane matchups: {}. Each matchup page gives the head-to-head win rate, the gold and level difference at 5, 10, 15, 20 and 25 minutes, and the build on each side.",
        top.join(t(" ; ", "; "))
    )
}
fn mu_h_played() -> &'static str {
    t("Duels les plus joués", "Most played matchups")
}
fn mu_h_skew() -> &'static str {
    t("Duels les plus déséquilibrés", "Most lopsided matchups")
}
fn mu_t_skew() -> &'static str {
    t(
        "<p>Les plus gros écarts de taux de victoire parmi les duels à plus de 1 000 parties. Le champion à gauche gagne.</p>",
        "<p>The biggest win rate gaps among matchups with over 1,000 games. The champion on the left wins.</p>",
    )
}
fn mu_h_role() -> &'static str {
    t("Matchups par poste", "Matchups by role")
}
fn mu_h_pick() -> &'static str {
    t("Choisir deux champions", "Pick two champions")
}
fn mu_pick_slots() -> [&'static str; 2] {
    [t("Champion", "Champion"), t("Adversaire", "Opponent")]
}
fn mu_pick_empty() -> &'static str {
    t("Choisir", "Pick")
}
fn mu_pick_all() -> &'static str {
    t("Tous", "All")
}
fn mu_pick_filter() -> &'static str {
    t("Filtrer un champion", "Filter champions")
}
fn mu_pick_swap() -> &'static str {
    t("Échanger les deux champions", "Swap the two champions")
}
fn mu_h_quick() -> &'static str {
    t("Accès rapide : les deux duels les plus joués de chaque poste", "Quick access: the two most played matchups in each role")
}
fn mu_h_read() -> &'static str {
    t("Comment lire un matchup", "How to read a matchup")
}
fn mu_read() -> &'static str {
    t(
        "<p>Le taux de victoire d'un duel compte les parties où les deux champions étaient face à face dans la même voie. L'écart d'or à 10 minutes dit qui sort de la phase de lane devant : un écart positif avec un taux de victoire bas veut dire que le champion gagne la lane mais perd la partie.</p><p>Plus un duel compte de parties, plus son taux est fiable. Sur 1 000 parties, la marge d'erreur est d'environ 3 points ; sur 5 000, d'environ 1,4 point.</p>",
        "<p>A matchup's win rate counts the games where both champions faced each other in the same lane. The gold difference at 10 minutes tells you who comes out of laning phase ahead: a positive gap with a low win rate means the champion wins lane but loses the game.</p><p>The more games a matchup has, the more reliable its win rate. At 1,000 games the margin of error is about 3 points; at 5,000 it's about 1.4 points.</p>",
    )
}
fn mu_faq(counter: Option<(&str, &str)>) -> Vec<(String, String)> {
    let ex = counter
        .map(|(k, n)| l!(" Par exemple, les <a href=\"/champion/{}/counters\">counters {}</a>.", " For example, <a href=\"/champion/{}/counters\">{} counters</a>.", esc(k), de(&esc(n))))
        .unwrap_or_default();
    if crate::i18n::en() {
        return vec![
            ("How do I pick a counter?".into(), format!("Open the enemy champion's counters page, then pick a champion you're comfortable on among those that beat it over at least 1,000 games.{ex}")),
            ("Is a 52% win rate in a matchup significant?".into(), "Over 1,000 games, no: the margin of error is about 3 points, so 52% still fits an even matchup. Over 5,000 games the margin drops to 1.4 points and 52% becomes a real edge.".into()),
            ("Why don't some matchups get a featured page?".into(), "Below 1,000 games, a matchup's win rate swings too much from one day to the next. Those matchups can still be viewed but aren't listed here.".into()),
        ];
    }
    vec![
        ("Comment choisir un counter ?".into(), format!("Ouvrez la page counters du champion adverse, puis gardez un champion que vous maîtrisez parmi ceux qui le battent sur au moins 1 000 parties.{ex}")),
        ("Un winrate de 52 % dans un duel est-il significatif ?".into(), "Sur 1 000 parties, non : la marge d'erreur est d'environ 3 points, donc 52 % reste compatible avec un duel équilibré. Sur 5 000 parties, la marge tombe à 1,4 point et 52 % devient un vrai avantage.".into()),
        ("Pourquoi certains duels n'ont pas de page mise en avant ?".into(), "Sous 1 000 parties, le taux de victoire d'un duel varie trop d'un jour à l'autre. Ces duels restent consultables mais ne sont pas listés ici.".into()),
    ]
}

// ---------------------------------------------------------------- pages

/// top 5 EUW de l'accueil : (lu a, joueurs), rafraichi en tache de fond toutes les 30 minutes. Lu une premiere fois
/// au demarrage (warm_home) ; une page d'accueil demandee avant la fin de cette lecture l'attend (8 s au plus) :
/// sinon la premiere page servie sortait sans le classement et restait ainsi 5 min en cache.
static HOME_LAD: std::sync::Mutex<Option<(std::time::Instant, Vec<Value>)>> = std::sync::Mutex::new(None);
static HOME_LAD_BUSY: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
async fn ladder_refresh(a2: Arc<App>) {
    use std::sync::atomic::Ordering;
    if HOME_LAD_BUSY.swap(true, Ordering::SeqCst) {
        // lecture deja en cours : attendre sa fin
        while HOME_LAD_BUSY.load(Ordering::SeqCst) {
            tokio::time::sleep(Duration::from_millis(100)).await;
        }
        return;
    }
    if let Some((top, ..)) = euw_top(&a2).await.filter(|d| d.0.len() >= 5) {
        let top: Vec<Value> = top.into_iter().take(5).collect();
        // profils des cinq charges tout de suite : leurs champions les plus joues sortent de ce cache
        for p in &top {
            crate::warm_profile(&a2, "euw1", &format!("{}#{}", s(&p["name"]), s(&p["tag"])));
        }
        *HOME_LAD.lock().unwrap_or_else(|e| e.into_inner()) = Some((std::time::Instant::now(), top));
    }
    HOME_LAD_BUSY.store(false, Ordering::SeqCst);
}
/// classement de l'accueil lu au demarrage du serveur
pub(crate) fn warm_home(app: &Arc<App>) {
    if !app.riot.demo {
        tokio::spawn(ladder_refresh(app.clone()));
    }
}
async fn home_ladder(app: &Arc<App>) -> Option<Vec<Value>> {
    let cur = HOME_LAD.lock().unwrap_or_else(|e| e.into_inner()).clone();
    let stale = cur.as_ref().map(|(t, _)| t.elapsed() > Duration::from_secs(1800)).unwrap_or(true);
    if stale && !app.riot.demo {
        if cur.is_none() {
            // tache a part : une attente coupee par le delai n'interrompt pas la lecture
            let _ = tokio::time::timeout(Duration::from_secs(8), tokio::spawn(ladder_refresh(app.clone()))).await;
            return HOME_LAD.lock().unwrap_or_else(|e| e.into_inner()).clone().map(|x| x.1);
        }
        if !HOME_LAD_BUSY.load(std::sync::atomic::Ordering::SeqCst) {
            tokio::spawn(ladder_refresh(app.clone()));
        }
    }
    cur.map(|x| x.1)
}
/// Accueil : recherche, puis trois panneaux de cinq lignes (tier list par poste, matchups les plus joues, top EUW
/// quand il est deja en cache), les champions les plus joues en cartes, le patch en quatre chiffres, la prose.
/// `?role=` choisit le poste du panneau tier list sans script (le script bascule sur place).
pub async fn home(State(app): St, h: HeaderMap, Query(_q): Query<HashMap<String, String>>) -> Response {
    let (t, games) = champ_rows(&app);
    let modes = app.tier.modes_info();
    let champs = arr(&t["champs"]);
    let hd = heads(&t);
    // top EUW : lu dans une copie en memoire remplie en tache de fond (jamais d'attente de Riot ni du scan des
    // joueurs pendant le rendu) ; absent tant que la premiere lecture n'a pas abouti
    let lad = home_ladder(&app).await;
    // tier list : cinq meilleurs par poste (memes champions et memes taux qu'avant), un <tbody> par poste
    // tier list compacte (reference d'Edwin) : le meilleur champion de chaque poste ; vignette large du champion avec
    // l'icone du poste en coin, ecusson, winrate et son evolution dessous, pickrate
    let patch = s(&t["scope"]["patch"]).to_string();
    let rows: String = ROLES
        .iter()
        .filter_map(|(r, _)| {
            // le premier du poste dans l'ordre de la tier list (score : winrate lisse et popularite)
            champs.iter().find(|c| s(&c["role"]) == *r && super::tierlist::headline(c))
        })
        .map(|c| {
            let d = c["dwr"].as_f64().filter(|d| d.abs() >= 0.05);
            let dl = d.map(|d| format!("<small class=\"a-dlt{}\">{}{}</small>", if d > 0.0 { " up" } else { "" }, if d > 0.0 { "+" } else { "−" }, pct(d.abs()))).unwrap_or_default();
            format!(
                "<tr><th scope=\"row\"><a class=\"a-hc\" href=\"/champion/{}\"><span class=\"a-hc-pic\"><img src=\"/api/splash/{}?v={DDV}\" width=\"75\" height=\"42\" alt=\"\" loading=\"lazy\" decoding=\"async\">{}</span><b>{}</b></a></th><td class=\"c\">{}</td><td class=\"n a-wr {}\" data-v=\"{:.2}\"><span class=\"a-hc-wr\">{}</span>{dl}</td><td class=\"n a-m-pick\" data-v=\"{:.2}\">{}</td></tr>",
                esc(s(&c["key"])),
                esc(s(&c["champ"])),
                role_svg(s(&c["role"])),
                esc(s(&c["name"])),
                tier_badge(s(&c["tier"])),
                super::wr_class(f(&c["wr"]), f(&c["g"])),
                f(&c["wr"]),
                pct(f(&c["wr"])),
                f(&c["pr"]),
                pct(f(&c["pr"]))
            )
        })
        .collect();
    let tier_tbl = format!(
        "<table class=\"a-tbl a-htl\"><caption>{}</caption><thead><tr><th scope=\"col\">Champion</th><th scope=\"col\" class=\"c\">Tier</th><th scope=\"col\" class=\"n\">{}</th><th scope=\"col\" class=\"n\">{}</th></tr></thead><tbody>{rows}</tbody></table>",
        home_h_tier(),
        tx("Winrate", "Win rate"),
        tx("Pickrate", "Pick rate")
    );
    let tier_panel = format!(
        "<section class=\"a-panel a-col a-hp a-hp2\" id=\"tier\" aria-labelledby=\"tier-t\"><header class=\"a-panel-h\"><h2 class=\"a-panel-t\" id=\"tier-t\"><a href=\"/tierlist\">{} Tier list &amp; builds <span aria-hidden=\"true\">›</span></a></h2></header><div class=\"a-panel-b\">{tier_tbl}</div></section>",
        esc(&patch)
    );

    // matchups : le duel indexe le plus joue de chaque poste, le gagnant a gauche
    let dl = duels(&app, &t);
    let img = |k: &str| app.dd.champ_by_id(k).id;
    let mu_rows: Vec<String> = ROLES
        .iter()
        .filter_map(|(r, rn)| dl.iter().find(|d| d.role == *r).map(|d| (d, rn)))
        .map(|(d, rn)| {
            format!(
                "<tr><th scope=\"row\"><a class=\"a-champ a-duel-l\" href=\"{}\">{}<span>{} <small>vs</small> {} <small>{rn}</small></span></a></th>{}{}</tr>",
                mu_href(&d.ka, &d.kb, d.role),
                pair_pics(&img(&d.ka), &img(&d.kb), 28),
                esc(&d.na),
                esc(&d.nb),
                who_wr_td(d),
                games_td(d.g, "")
            )
        })
        .collect();
    let mu_panel = panel(
        "h2",
        "duels-joues",
        home_h_mu_top(),
        "",
        &tbl_rows(home_h_mu_top(), &[(tx("Duel", "Matchup"), ""), (tx("Victoires", "Win rate"), " class=\"n\""), (tx("Parties", "Games"), " class=\"n\"")], &mu_rows, ""),
        home_f_mu(),
    )
    .replacen("class=\"a-panel\"", "class=\"a-panel a-col\"", 1);

    // top 5 Solo/Duo par serveur : pseudo sans #tag et sans lien vers le profil (decision RGPD d'Edwin), embleme,
    // LP, taux. EUW toujours (lu en tache de fond) ; KR et NA seulement si le classement est deja en cache.
    let mut regs: Vec<(&str, &str, Vec<Value>)> = vec![];
    if let Some(top) = lad.as_ref() {
        regs.push(("euw1", "EUW", top.clone()));
    }
    for (r, rn) in [("kr", "KR"), ("na1", "NA")] {
        if let Some(v) = crate::ladder_cached(r) {
            let rows: Vec<Value> = arr(&v["rows"]).iter().filter(|x| !s(&x["name"]).is_empty()).take(5).cloned().collect();
            if rows.len() == 5 {
                regs.push((r, rn, rows));
            }
        }
    }
    let lad_panel = if regs.is_empty() {
        String::new()
    } else {
        let mut tabs = String::new();
        let mut bodies = String::new();
        for (i, (r, rn, top)) in regs.iter().enumerate() {
            let rows: String = top
                .iter()
                .take(5)
                .enumerate()
                .map(|(j, p)| {
                    let (w, l) = (f(&p["w"]), f(&p["l"]));
                    let wr = w * 100.0 / (w + l).max(1.0);
                    let tier = if s(&p["tier"]).is_empty() { "CHALLENGER" } else { s(&p["tier"]) };
                    let av = p["icon"].as_i64().map(|i| format!("<img class=\"a-hl-av\" src=\"/api/img/profileicon/{i}.png\" width=\"32\" height=\"32\" alt=\"\" loading=\"lazy\">")).unwrap_or_default();
                    format!(
                        "<tr><td class=\"n a-rk\">{}</td><th scope=\"row\"><span class=\"a-hl-p\">{av}<b>{}</b></span></th><td class=\"n a-lp\"><img src=\"/ranks/mini/{}.svg\" alt=\"\" width=\"20\" height=\"18\">{} LP</td><td class=\"n\" data-v=\"{wr:.2}\"><span class=\"a-wrchip {}\">{}</span></td></tr>",
                        j + 1,
                        esc(s(&p["name"])),
                        esc(tier),
                        int(f(&p["lp"])),
                        super::wr_class(wr, w + l),
                        pct(wr).replace(",0 %", " %").replace(".0%", "%")
                    )
                })
                .collect();
            tabs.push_str(&format!("<a href=\"/ladder/{r}/solo\" data-reg=\"{r}\"{}>{}{rn}</a>", if i == 0 { " aria-current=\"true\"" } else { "" }, flag_svg(r)));
            bodies.push_str(&format!("<tbody data-reg=\"{r}\"{}>{rows}</tbody>", if i == 0 { "" } else { " hidden" }));
        }
        // en-tete du panneau : les onglets de serveur (le titre reste pour les lecteurs d'ecran et les moteurs)
        let seg = format!("<nav class=\"a-regs\" aria-label=\"{}\" data-home-regs>{tabs}</nav>", tx("Serveur", "Server"));
        let (hl, fl) = (home_h_lad(), home_f_lad());
        l!(
            "<section class=\"a-panel a-col a-hp a-hp3\" id=\"top-euw\" aria-labelledby=\"top-euw-t\"><header class=\"a-panel-h\"><h2 class=\"a-panel-t sr-only\" id=\"top-euw-t\">{hl}</h2>{seg}</header><div class=\"a-panel-b\"><table class=\"a-tbl a-hlad\"><caption>{hl}</caption><thead><tr><th scope=\"col\" class=\"n a-rk\"><span class=\"sr-only\">Rang</span></th><th scope=\"col\">Joueur</th><th scope=\"col\" class=\"n\">Tier</th><th scope=\"col\" class=\"n\">Winrate</th></tr></thead>{bodies}</table></div><footer class=\"a-panel-f\">{fl}</footer></section>",
            "<section class=\"a-panel a-col a-hp a-hp3\" id=\"top-euw\" aria-labelledby=\"top-euw-t\"><header class=\"a-panel-h\"><h2 class=\"a-panel-t sr-only\" id=\"top-euw-t\">{hl}</h2>{seg}</header><div class=\"a-panel-b\"><table class=\"a-tbl a-hlad\"><caption>{hl}</caption><thead><tr><th scope=\"col\" class=\"n a-rk\"><span class=\"sr-only\">Rank</span></th><th scope=\"col\">Player</th><th scope=\"col\" class=\"n\">Tier</th><th scope=\"col\" class=\"n\">Win rate</th></tr></thead>{bodies}</table></div><footer class=\"a-panel-f\">{fl}</footer></section>"
        )
    };
    let mut b = String::new();

    // champions les plus joues : cartes (image du champion, nom, poste, parties, taux), lien vers le build
    let mut picked: Vec<&Value> = champs.iter().collect();
    picked.sort_by(|a, b| f(&b["g"]).partial_cmp(&f(&a["g"])).unwrap());
    picked.truncate(8);
    let cards: String = picked
        .iter()
        .map(|c| {
            let (g, wr) = (f(&c["g"]), f(&c["wr"]));
            l!(
                "<li><a class=\"a-splash\" href=\"/champion/{}\">{}<b>{}</b><span>{} · {} parties · <span class=\"{}\">{}</span></span></a></li>",
                "<li><a class=\"a-splash\" href=\"/champion/{}\">{}<b>{}</b><span>{} · {} games · <span class=\"{}\">{}</span></span></a></li>",
                esc(s(&c["key"])),
                splash_img(s(&c["champ"])),
                esc(s(&c["name"])),
                role_fr(s(&c["role"])),
                int(g),
                super::wr_class(wr, g),
                pct(wr)
            )
        })
        .collect();
    let picked_html = format!("<h2>{}</h2><p>{}</p><ul class=\"a-splashes\">{cards}</ul>", home_h_picked(), played_sentence(&hd));
    let facts_l = home_facts();

    // le patch en quatre chiffres : un panneau, quatre cases separees par un filet (pas quatre cartes)
    let fact = |label: &str, c: &Value, val: String| {
        format!(
            "<li><small>{label}</small><a class=\"a-champ\" href=\"/champion/{}\">{}{}</a><span class=\"num\">{val}</span></li>",
            esc(s(&c["key"])),
            icon("champion", s(&c["champ"]), 40, ""),
            esc(s(&c["name"]))
        )
    };
    let mut facts = String::new();
    if let Some((k, ..)) = hd.played.first() {
        if let Some(c) = champs.iter().find(|c| s(&c["key"]) == k) {
            facts.push_str(&fact(facts_l[0], c, home_fact_played(hd.played[0].2 * 100.0 / hd.games.max(1.0))));
        }
    }
    // le ou les plus bannis (egalite au dixieme affiche, comme ban_sentence)
    let mut ban: Vec<&Value> = vec![];
    for c in champs.iter().filter(|c| c["br"].is_number() && hd.ban_r > 0.0 && pct(f(&c["br"])) == pct(hd.ban_r)) {
        if !ban.iter().any(|x| x["key"] == c["key"]) {
            ban.push(c);
        }
    }
    ban.sort_by(|a, b| s(&a["name"]).cmp(s(&b["name"])));
    if !ban.is_empty() {
        let who: Vec<String> = ban.iter().map(|c| format!("<a class=\"a-champ\" href=\"/champion/{}\">{}{}</a>", esc(s(&c["key"])), icon("champion", s(&c["champ"]), 40, ""), esc(s(&c["name"])))).collect();
        facts.push_str(&format!("<li><small>{}</small><span class=\"a-facts-c\">{}</span><span class=\"num\">{}</span></li>", facts_l[1], who.join(""), home_fact_banned(hd.ban_r)));
    }
    if let Some(c) = champs.iter().filter(|c| super::tierlist::headline(c)).max_by(|a, b| f(&a["wr"]).total_cmp(&f(&b["wr"]))) {
        facts.push_str(&fact(facts_l[2], c, l!("<span class=\"{}\">{}</span> en {}", "<span class=\"{}\">{}</span> in {}", super::wr_class(f(&c["wr"]), f(&c["g"])), pct(f(&c["wr"])), role_fr(s(&c["role"])))));
    }
    // meme filtre que les hausses de /studio (plus de 1 000 parties, au moins 0,05 point)
    if let Some(c) = champs.iter().filter(|c| f(&c["g"]) >= 1000.0 && f(&c["dwr"]) >= 0.05).max_by(|a, b| f(&a["dwr"]).total_cmp(&f(&b["dwr"]))) {
        facts.push_str(&fact(facts_l[3], c, l!("{} en {}", "{} in {}", delta_chip(c["dwr"].as_f64()), role_fr(s(&c["role"])))));
    }
    let foot = format!("{}{}", if hd.banned.is_empty() { String::new() } else { format!("<p>{}</p>", ban_sentence(&hd)) }, home_t_studio());
    let patch_panel = format!(
        "<section class=\"a-panel a-col a-hp a-hp1\" id=\"patch\" aria-labelledby=\"patch-t\"><header class=\"a-panel-h\"><p class=\"a-hp-k\">{}</p><h2 class=\"a-panel-t\" id=\"patch-t\">{}</h2></header><div class=\"a-panel-b\"><ul class=\"a-facts\">{facts}</ul></div><footer class=\"a-panel-f\"><a href=\"/studio\">{} <span aria-hidden=\"true\">›</span></a></footer></section>",
        tx("Stats du patch", "Patch stats"),
        home_h_studio(),
        tx("Voir les stats", "See the stats")
    );
    // en haut de page (Meta::top) : logo et recherche centres, puis trois panneaux compacts ; la prose suit
    let top3 = format!("<div class=\"a-panels a-home3\">{patch_panel}{tier_panel}{lad_panel}</div>");
    // selecteur de duel en accroche (deux cases « ? », ouvre le hub) et les duels les plus joues
    let teaser = format!(
        "<section class=\"a-mu-teaser\"><a class=\"a-mu-pick\" href=\"/matchups\"><span class=\"a-mu-q\" aria-hidden=\"true\">?</span><span class=\"a-mu-vs\">vs</span><span class=\"a-mu-q\" aria-hidden=\"true\">?</span><b>{}</b></a>{mu_panel}</section>",
        home_mu_pick()
    );

    b.push_str(&teaser);
    b.push_str(&picked_html);
    // la phrase des bans et le renvoi vers les stats globales (autrefois au pied du panneau du patch)
    b.push_str(&foot);
    b.push_str(&home_t_tier());
    let counters: Vec<String> = picked.iter().take(4).map(|c| l!("<a href=\"/champion/{}/counters\">counters {}</a>", "<a href=\"/champion/{}/counters\">{} counters</a>", esc(s(&c["key"])), de(&esc(s(&c["name"]))))).collect();
    b.push_str(&format!("<h2>{}</h2>{}", home_h_mu(), home_t_mu(&counters)));
    b.push_str(&format!("<h2>{}</h2>{}", home_h_ladder(), home_t_ladder()));
    b.push_str(&format!("<h2>{}</h2>{}", home_h_method(), home_t_method((games * 0.002).max(30.0))));
    b.push_str(&super::faq_html(&home_faq(games)));
    let mut m = Meta::new("/", home_title(), home_desc(games));
    m.h1 = home_h1().into();
    m.answer = home_answer(games, f(&modes["aram"]["matches"]), &scope_in(&t["scope"]));
    m.fresh = fresh_ranked(&t["scope"], games);
    m.updated = stamp(&app);
    // la recherche, au centre de l'en-tete (le script la branche comme celle de l'en-tete)
    let search = format!(
        "<form class=\"a-hs\" id=\"homeSearch\" action=\"/search\" method=\"get\" role=\"search\" autocomplete=\"off\"><svg viewBox=\"0 0 24 24\" width=\"20\" height=\"20\" aria-hidden=\"true\"><path d=\"M10 3a7 7 0 0 1 5.6 11.2l5.1 5.1-1.4 1.4-5.1-5.1A7 7 0 1 1 10 3zm0 2a5 5 0 1 0 0 10 5 5 0 0 0 0-10z\" fill=\"currentColor\"/></svg><input class=\"a-hs-q\" name=\"id\" placeholder=\"{}\" aria-label=\"{}\" enterkeyhint=\"search\"><select name=\"region\" aria-label=\"{}\"><option value=\"euw1\">EUW</option></select><kbd>Ctrl K</kbd><button class=\"a-btn primary\" type=\"submit\">{}</button></form>",
        home_search_ph(),
        home_search_label(),
        tx("Serveur", "Server"),
        home_search_go()
    );
    let _ = &top3;
    // logo puis grande recherche centres au-dessus des deux blocs tier list et classement (Edwin, 2026-12-13) ; la
    // recherche de l'en-tete est masquee sur cette page (ui.css, body:has(#homeSearch)), la barre de liens reste
    m.top = format!(
        "<div class=\"a-hsh\"><img class=\"a-hsh-logo\" src=\"/logo-full.png\" width=\"600\" height=\"114\" alt=\"\">{search}</div><div class=\"a-home2\">{}{}</div>",
        home_tier2(&app, champs, &t["scope"]),
        home_lad2(&app, lad.as_deref())
    );
    m.body = b;
    let partial = lad.is_none() && !app.riot.demo;
    let mut r = render(&app, &h, m);
    if partial {
        // classement pas encore lu : la page n'est pas gardee en cache (lib.rs ssr_cache), la visite suivante l'aura
        r.headers_mut().insert("x-atm-partial", axum::http::HeaderValue::from_static("1"));
    }
    r
}


/// classe de couleur d'un tier sur l'accueil (memes couleurs que les ecussons du site, tokens.css --tier-*)
fn tier_cls(t: &str) -> &'static str {
    match t {
        "S+" => "sp",
        "S" => "s",
        "A" => "a",
        "B" => "b",
        "C" => "c",
        _ => "d",
    }
}
/// bloc « Tier list 16.24 — tous les postes » de l'accueil (maquette C du 2026-12-13, maquettes.html) : sans cadre,
/// titre souligne d'or, postes en boutons groupes (le script bascule sur place, chaque poste a son <tbody> ; sans
/// script ce sont des liens), un seul lien rang · region · patch, tableau a largeurs fixes (rien ne deborde).
fn home_tier2<'a>(app: &Arc<App>, champs: &'a [Value], sc: &Value) -> String {
    // dix par onglet, tries comme la page /tierlist (tier puis score) : pas de S+ sous un S
    let top10 = |l: Vec<&'a Value>| super::tierlist::global_order(&l).into_iter().take(10).collect::<Vec<_>>();
    let all = top10(champs.iter().filter(|c| super::tierlist::headline(c)).collect());
    let body = |l: &[&Value], reg: &str, hidden: bool| -> String {
        let ex = super::tierlist::extra(app, l);
        let rows: String = l
            .iter()
            .map(|c| {
                let (key, role, t) = (s(&c["key"]), s(&c["role"]), s(&c["tier"]));
                format!(
                    "<tr><th scope=\"row\"><a class=\"a-hb-ch\" href=\"/champion/{}\"><img src=\"/api/img/champion/{}.png\" width=\"36\" height=\"36\" alt=\"\" loading=\"lazy\"><span><b>{}</b>{}</span></a></th><td><span class=\"a-hb-tier {}\" aria-label=\"Tier {t}\">{t}</span></td><td class=\"a-hb-wr num\">{}{}</td><td class=\"num\">{}</td><td class=\"a-hb-mu num\">{}</td><td class=\"a-hb-it\">{}</td></tr>",
                    esc(key),
                    esc(s(&c["champ"])),
                    esc(s(&c["name"])),
                    super::tierlist::role_small(role),
                    tier_cls(t),
                    pct(f(&c["wr"])),
                    delta_chip(c["dwr"].as_f64()),
                    pct(f(&c["pr"])),
                    c["br"].as_f64().map(pct).unwrap_or_default(),
                    super::tierlist::rec_items(&ex, key, role)
                )
            })
            .collect();
        format!("<tbody data-hrole=\"{reg}\"{}>{rows}</tbody>", if hidden { " hidden" } else { "" })
    };
    let mut bodies = body(&all, "", false);
    let mut tabs = format!("<a href=\"/tierlist\" data-hrole=\"\" aria-current=\"true\">{}</a>", tx("Tous", "All"));
    for (r, rn) in ROLES {
        let l = top10(champs.iter().filter(|c| s(&c["role"]) == r && super::tierlist::headline(c)).collect());
        bodies.push_str(&body(&l, r, true));
        let lab = if r == "BOTTOM" { "ADC" } else { rn };
        tabs.push_str(&format!("<a href=\"/tierlist/ranked/{r}\" data-hrole=\"{r}\">{}{lab}</a>", role_svg(r)));
    }
    let patch = s(&sc["patch"]);
    let rank = if sc["band"] == "all" { tx("Tous rangs", "All ranks") } else { tx("Émeraude+", "Emerald+") };
    let patches = if sc["legacy"] == true { l!("{} à {}", "{} to {}", esc(s(&sc["from"])), esc(patch)) } else { esc(patch) };
    l!(
        "<section class=\"a-hb\" id=\"tier\" aria-labelledby=\"tier-t\"><header class=\"a-hb-h\"><h2 id=\"tier-t\"><a href=\"/tierlist\">Tier list {} : tous les postes</a></h2><div class=\"a-hb-ctl\"><nav class=\"a-hb-roles\" aria-label=\"Poste\" data-home-roles>{tabs}</nav><a class=\"a-hb-pick\" href=\"/tierlist\">{rank} · EUW · {patches}</a></div></header><div class=\"a-hb-b\"><table class=\"a-hb-t\"><caption class=\"sr-only\">Meilleurs champions de chaque poste</caption><thead><tr><th scope=\"col\">Champion</th><th scope=\"col\">Tier</th><th scope=\"col\">Winrate</th><th scope=\"col\">Pickrate</th><th scope=\"col\">Bans</th><th scope=\"col\">Build</th></tr></thead>{bodies}</table></div></section>",
        "<section class=\"a-hb\" id=\"tier\" aria-labelledby=\"tier-t\"><header class=\"a-hb-h\"><h2 id=\"tier-t\"><a href=\"/tierlist\">Patch {} tier list, all roles</a></h2><div class=\"a-hb-ctl\"><nav class=\"a-hb-roles\" aria-label=\"Role\" data-home-roles>{tabs}</nav><a class=\"a-hb-pick\" href=\"/tierlist\">{rank} · EUW · {patches}</a></div></header><div class=\"a-hb-b\"><table class=\"a-hb-t\"><caption class=\"sr-only\">Best champions in each role</caption><thead><tr><th scope=\"col\">Champion</th><th scope=\"col\">Tier</th><th scope=\"col\">Win rate</th><th scope=\"col\">Pick rate</th><th scope=\"col\">Bans</th><th scope=\"col\">Build</th></tr></thead>{bodies}</table></div></section>",
        esc(patch)
    )
}
/// champions les plus joues d'un joueur, seulement si son profil est deja dans notre cache (sinon rien)
/// (id, parties, victoires) des trois champions les plus joues sur ses dernieres parties classees
fn cached_mains(app: &App, name: &str, tag: &str) -> Vec<(String, i64, i64)> {
    for n in [20, 10] {
        let ckey = format!("euw1|{}|{n}|ranked", format!("{name}#{tag}").to_lowercase());
        if let Some(d) = std::fs::read_to_string(crate::profile_file(app, &ckey)).ok().and_then(|x| serde_json::from_str::<Value>(&x).ok()) {
            let c: Vec<_> = arr(&d["v"]["report"]["champs"]).iter().take(3).filter_map(|c| Some((c["champ"].as_str()?.to_string(), c["g"].as_i64().unwrap_or(0), c["w"].as_i64().unwrap_or(0)))).collect();
            if !c.is_empty() {
                return c;
            }
        }
    }
    vec![]
}
/// bloc « Classement ladder — meilleurs joueurs EUW » : podium en trois cartes teintees or, bleu-gris, cuivre (images
/// ref/DESIGN CLASSEMENT LADDER.png), puis les rangs 4 et 5 dans un tableau encadre (images ref/ladder sous forme de
/// tableau.png)
fn home_lad2(app: &Arc<App>, top: Option<&[Value]>) -> String {
    let Some(top) = top.filter(|t| t.len() >= 3) else { return String::new() };
    let crest = |p: &Value| if s(&p["tier"]).is_empty() { "CHALLENGER".to_string() } else { s(&p["tier"]).to_string() };
    let av = |p: &Value, px: u32| p["icon"].as_i64().map(|i| format!("<img class=\"a-hb-av\" src=\"/api/img/profileicon/{i}.png\" width=\"{px}\" height=\"{px}\" alt=\"\" loading=\"lazy\">")).unwrap_or_default();
    let img = |c: &str, px: u32| format!("<img src=\"/api/img/champion/{}.png\" width=\"{px}\" height=\"{px}\" alt=\"\" loading=\"lazy\">", esc(c));
    let cname = |c: &str| esc(&app.dd.champ_by_id(c).name);
    // rangs 4-5 : icones seules (nom au survol)
    let mains = |p: &Value| cached_mains(app, s(&p["name"]), s(&p["tag"])).iter().map(|(c, ..)| img(c, 26).replace("alt=\"\"", &format!("alt=\"{0}\" title=\"{0}\"", cname(c)))).collect::<String>();
    // podium : une ligne par champion, icone, nom, parties et winrate
    let pod_mains = |p: &Value| {
        cached_mains(app, s(&p["name"]), s(&p["tag"]))
            .iter()
            .map(|(c, g, w)| format!("<li>{}<b>{}</b><small class=\"num\">{g} {} · {:.0}{}</small></li>", img(c, 32), cname(c), tx("p.", "g"), *w as f64 * 100.0 / (*g).max(1) as f64, tx(" %", "%")))
            .collect::<String>()
    };
    let wl = |p: &Value| {
        let (w, l) = (f(&p["w"]), f(&p["l"]));
        (w, l, w * 100.0 / (w + l).max(1.0))
    };
    let lp = |p: &Value| format!("<span class=\"a-hb-lp num\"><img src=\"/ranks/mini/{}.svg\" alt=\"\" width=\"22\" height=\"20\">{} LP</span>", esc(&crest(p)), int(f(&p["lp"])));
    // « Plus joues » : sur les trois cartes ou sur aucune (des cartes de hauteurs de contenu differentes laissent un
    // trou) ; un profil manquant est charge en arriere-plan pour le rendu suivant
    let ms: Vec<String> = top.iter().take(3).map(|p| pod_mains(p)).collect();
    for (p, m) in top.iter().zip(&ms) {
        if m.is_empty() {
            crate::warm_profile(app, "euw1", &format!("{}#{}", s(&p["name"]), s(&p["tag"])));
        }
    }
    let with_mains = ms.iter().all(|m| !m.is_empty());
    let cards: String = top
        .iter()
        .take(3)
        .enumerate()
        .map(|(i, p)| {
            let (w, l, wr) = wl(p);
            let m = if with_mains { ms[i].as_str() } else { "" };
            format!(
                "<li class=\"p{}\"><span class=\"a-hb-k\">#{}</span>{}<b>{}</b><small>#{}</small>{}<small class=\"num\">{} {} / {} {} ({} WR)</small>{}</li>",
                i + 1,
                i + 1,
                av(p, 64),
                esc(s(&p["name"])),
                esc(s(&p["tag"])),
                lp(p),
                int(w),
                tx("V", "W"),
                int(l),
                tx("D", "L"),
                pct(wr),
                if m.is_empty() { String::new() } else { format!("<span class=\"a-hb-mnw\"><small>{}</small><ul>{m}</ul></span>", tx("Plus joués", "Most played")) }
            )
        })
        .collect();
    let rows: String = top
        .iter()
        .enumerate()
        .skip(3)
        .take(2)
        .map(|(i, p)| {
            let (w, l, wr) = wl(p);
            format!(
                "<tr><td class=\"a-hb-k\">#{}</td><th scope=\"row\"><span class=\"a-hb-pl\">{}<span><b>{}</b><small>#{}</small></span></span></th><td>{}</td><td><span class=\"a-hb-wr2\"><span class=\"num\"><b>{}</b><small>{} {} / {} {}</small></span><i style=\"--w:{wr:.1}%\" aria-hidden=\"true\"></i></span></td><td><span class=\"a-hb-mn\">{}</span></td></tr>",
                i + 1,
                av(p, 36),
                esc(s(&p["name"])),
                esc(s(&p["tag"])),
                lp(p),
                pct(wr),
                int(w),
                tx("V", "W"),
                int(l),
                tx("D", "L"),
                mains(p)
            )
        })
        .collect();
    let tbl = if rows.is_empty() {
        String::new()
    } else {
        l!(
            "<div class=\"a-hb-lw\"><table class=\"a-hb-lt\"><caption class=\"sr-only\">Rangs 4 et 5 du classement EUW</caption><thead><tr><th scope=\"col\">Rang</th><th scope=\"col\">Joueur</th><th scope=\"col\">LP</th><th scope=\"col\">Winrate</th><th scope=\"col\">Plus joués</th></tr></thead><tbody>{rows}</tbody></table></div>",
            "<div class=\"a-hb-lw\"><table class=\"a-hb-lt\"><caption class=\"sr-only\">EUW ladder ranks 4 and 5</caption><thead><tr><th scope=\"col\">Rank</th><th scope=\"col\">Player</th><th scope=\"col\">LP</th><th scope=\"col\">Win rate</th><th scope=\"col\">Most played</th></tr></thead><tbody>{rows}</tbody></table></div>"
        )
    };
    l!(
        "<section class=\"a-hb a-hb-ld\" id=\"top-euw\" aria-labelledby=\"top-euw-t\"><header class=\"a-hb-h\"><h2 id=\"top-euw-t\"><a href=\"/ladder\">Classement ladder : meilleurs joueurs EUW</a></h2></header><ol class=\"a-hb-pod\">{cards}</ol>{tbl}</section>",
        "<section class=\"a-hb a-hb-ld\" id=\"top-euw\" aria-labelledby=\"top-euw-t\"><header class=\"a-hb-h\"><h2 id=\"top-euw-t\"><a href=\"/ladder\">Ladder: top EUW players</a></h2></header><ol class=\"a-hb-pod\">{cards}</ol>{tbl}</section>"
    )
}
/// Ligue Challenger + Grand Maitre EUW Solo/Duo (cache Riot de 30 min) et pseudos des 10 premiers
async fn euw_top(app: &App) -> Option<(Vec<Value>, i64, i64, usize, usize)> {
    if app.riot.demo {
        return None;
    }
    let plat = "euw1.api.riotgames.com";
    let ttl = Some(Duration::from_secs(1800));
    let (c, g) = tokio::join!(
        app.riot.get(plat, "/lol/league/v4/challengerleagues/by-queue/RANKED_SOLO_5x5", ttl),
        app.riot.get(plat, "/lol/league/v4/grandmasterleagues/by-queue/RANKED_SOLO_5x5", ttl)
    );
    let (c, g) = (c.ok()?, g.ok()?);
    let lp = |e: &Value| e["leaguePoints"].as_i64().unwrap_or(0);
    let (ce, ge) = (arr(&c["entries"]), arr(&g["entries"]));
    let cut = ce.iter().map(lp).min()?;
    let gcut = ge.iter().map(lp).min()?;
    let mut top: Vec<&Value> = ce.iter().collect();
    top.sort_by_key(|e| -lp(e));
    top.truncate(10);
    let named = futures::future::join_all(top.iter().map(|e| async move {
        let pu = s(&e["puuid"]);
        // pseudo Riot actuel d'abord (cache 24 h) : celui de notre base de joueurs peut dater d'avant un changement de
        // pseudo, et l'ancien pseudo pointe alors vers un autre compte (profil et champions faux)
        let acc = app.riot.get("europe.api.riotgames.com", &format!("/riot/account/v1/accounts/by-puuid/{pu}"), Some(Duration::from_secs(86400))).await.ok();
        let (n, t) = match (acc, app.players.by_puuid(pu)) {
            (Some(a), _) if !s(&a["gameName"]).is_empty() => (s(&a["gameName"]).to_string(), s(&a["tagLine"]).to_string()),
            (_, Some(p)) => (p.name, p.tag),
            _ => return None,
        };
        // photo de profil (gardee 24 h)
        let icon = match app.riot.get_low(plat, &format!("/lol/summoner/v4/summoners/by-puuid/{pu}"), Some(Duration::from_secs(86400))).await {
            Ok(sm) => sm["profileIconId"].clone(),
            Err(_) => Value::Null,
        };
        (!n.is_empty()).then(|| json!({ "name": n, "tag": t, "icon": icon, "lp": lp(e), "w": e["wins"], "l": e["losses"] }))
    }))
    .await;
    Some((named.into_iter().flatten().collect(), cut, gcut, ce.len(), ge.len()))
}

pub async fn ladder(State(app): St, h: HeaderMap) -> Response {
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs() as i64).unwrap_or(0);
    // ponytail: la page attend au plus 6 s la reponse de Riot (cache 30 min) ; sans reponse, elle sort sans le top EUW
    let d = tokio::time::timeout(Duration::from_secs(6), euw_top(&app)).await.ok().flatten();
    let mut b = String::new();
    let (answer, desc, faq);
    match &d {
        Some((top, cut, gcut, nc, ng)) if !top.is_empty() => {
            let first = &top[0];
            let n1 = format!("{}#{}", s(&first["name"]), s(&first["tag"]));
            answer = ladder_answer(&esc(&n1), f(&first["lp"]) as i64, f(&first["w"]) as i64, f(&first["l"]) as i64, *cut, *gcut, &date_fr(now));
            desc = ladder_desc(Some((&n1, f(&first["lp"]) as i64, *cut)));
            faq = ladder_faq(Some((*cut, *gcut)), Some(&esc(&n1)));
            b.push_str(&format!("<h2>{}</h2>", ladder_h_top()));
            // podium du design d'origine : les trois premiers en cartes (rang en or / argent / bronze, embleme,
            // Riot ID, LP en grand, victoires et defaites) ; le tableau complet suit, depuis le rang 1
            let pod: String = top
                .iter()
                .take(3)
                .enumerate()
                .map(|(i, p)| {
                    let (n, t) = (s(&p["name"]), s(&p["tag"]));
                    let (w, l) = (f(&p["w"]), f(&p["l"]));
                    let tier = if f(&p["lp"]) as i64 >= *cut { "CHALLENGER" } else { "GRANDMASTER" };
                    // carte du podium (reference) : rang, nom en or et #tag, embleme et LP en grand, bilan, parties
                    format!(
                        "<li class=\"a-pd p{}\"><span class=\"a-pd-n num\">{}</span><a class=\"a-pd-who\" href=\"/p/euw1/{}/{}\"><b>{}</b><small>#{}</small></a><b class=\"a-pd-lp num\"><img src=\"/ranks/mini/{tier}.svg\" alt=\"\" width=\"30\" height=\"26\">{} LP</b><small class=\"a-pd-wl\">{} {} / {} {} ({})</small><span class=\"a-pd-g\"><b class=\"num\">{}</b><small>{}</small></span></li>",
                        i + 1, i + 1, urlencoding::encode(n), urlencoding::encode(t), esc(n), esc(t), int(f(&p["lp"])), int(w), tx("V", "W"), int(l), tx("D", "L"), pct(w * 100.0 / (w + l).max(1.0)), int(w + l), tx("parties", "games")
                    )
                })
                .collect();
            // seuils Challenger et Grand Maitre en barres (reference)
            b.push_str(&format!(
                "<div class=\"a-cuts\"><p><span>{}</span><b class=\"num\"><img src=\"/ranks/mini/CHALLENGER.svg\" alt=\"\" width=\"26\" height=\"22\">{}<small> LP</small></b></p><p><span>{}</span><b class=\"num\"><img src=\"/ranks/mini/GRANDMASTER.svg\" alt=\"\" width=\"26\" height=\"22\">{}<small> LP</small></b></p></div>",
                tx("Seuil Challenger", "Challenger cutoff"),
                int(*cut as f64),
                tx("Seuil Grand Maître", "Grandmaster cutoff"),
                int(*gcut as f64)
            ));
            b.push_str(&format!("<ol class=\"a-podium\">{pod}</ol>"));
            // un tableau de composants (barre V/D, taux a l'echelle de couleur) ; memes chiffres en texte
            let rows: String = top
                .iter()
                .enumerate()
                .map(|(i, p)| {
                    let (n, t) = (s(&p["name"]), s(&p["tag"]));
                    let (w, l) = (f(&p["w"]), f(&p["l"]));
                    let wr = w * 100.0 / (w + l).max(1.0);
                    format!(
                        "<tr><td class=\"a-rk\">{}</td><th scope=\"row\"><a class=\"a-ladn\" href=\"/p/euw1/{}/{}\"><b>{}</b><small>#{}</small></a></th><td class=\"n a-lp\"><img src=\"/ranks/mini/{}.svg\" alt=\"\" width=\"20\" height=\"18\">{} LP</td><td class=\"a-lad-wl\"><div class=\"a-wl2\" style=\"--p:{:.1}%\"><span>{} {} / {} {}</span><b class=\"a-wrchip {}\">{}</b></div></td></tr>",
                        i + 1, urlencoding::encode(n), urlencoding::encode(t), esc(n), esc(t), if f(&p["lp"]) as i64 >= *cut { "CHALLENGER" } else { "GRANDMASTER" }, int(f(&p["lp"])), wr, int(w), tx("V", "W"), int(l), tx("D", "L"), super::wr_class(wr, w + l), pct(wr)
                    )
                })
                .collect();
            let ht = ladder_h_top();
            b.push_str(&l!(
                "<section class=\"a-panel\"><div class=\"a-panel-b\"><table class=\"a-tbl a-lad\"><caption>{ht}</caption><thead><tr><th scope=\"col\" class=\"a-rk\">Rang</th><th scope=\"col\">Joueur</th><th scope=\"col\" class=\"n\">LP</th><th scope=\"col\">Bilan et winrate</th></tr></thead><tbody>{rows}</tbody></table></div></section>",
                "<section class=\"a-panel\"><div class=\"a-panel-b\"><table class=\"a-tbl a-lad\"><caption>{ht}</caption><thead><tr><th scope=\"col\" class=\"a-rk\">Rank</th><th scope=\"col\">Player</th><th scope=\"col\" class=\"n\">LP</th><th scope=\"col\">Wins, losses and win rate</th></tr></thead><tbody>{rows}</tbody></table></div></section>"
            ));
            b.push_str(&format!("<h2>{}</h2>{}", ladder_h_cut(), ladder_t_cut()));
            b.push_str(&table(&[tx("Palier", "Tier"), tx("Joueurs", "Players"), tx("LP minimum", "Minimum LP")], vec![vec!["Challenger".into(), int(*nc as f64), int(*cut as f64)], vec![tx("Grand Maître", "Grandmaster").into(), int(*ng as f64), int(*gcut as f64)]]));
        }
        _ => {
            answer = ladder_answer_nodata().into();
            desc = ladder_desc(None);
            faq = ladder_faq(None, None);
        }
    }
    b.push_str(&format!("<h2>{}</h2>", ladder_h_reg()));
    b.push_str(&table(&[tx("Serveur", "Server"), "Solo/Duo", "Flex"], REGIONS.iter().map(|(k, fr, en)| vec![tx(fr, en).to_string(), format!("<a href=\"/ladder/{k}/solo\">Solo/Duo</a>"), format!("<a href=\"/ladder/{k}/flex\">Flex</a>")]).collect()));
    b.push_str(&format!("<h2>{}</h2>{}{}", ladder_h_how(), ladder_how(), ladder_pros()));
    b.push_str(&faq_html(&faq));
    let mut m = Meta::new("/ladder", ladder_title(), desc);
    m.h1 = ladder_h1().into();
    m.answer = answer;
    m.fresh = if d.is_some() { l!("Classement lu le {}, relu toutes les 30 minutes.", "Ladder read on {}, refreshed every 30 minutes.", date_fr(now)) } else { tx("Classements relus toutes les 30 minutes via l'API de Riot Games.", "Ladders refreshed every 30 minutes from the Riot Games API.").into() };
    m.crumbs = vec![(tx("Classement", "Ladder").into(), "/ladder".into())];
    m.body = b;
    render(&app, &h, m)
}

pub async fn studio(State(app): St, h: HeaderMap) -> Response {
    // ponytail: calcul (~0,5 s) a chaque visite de cette page ; reprendre le cache de /api/studio si les robots insistent
    let a2 = app.clone();
    let d = tokio::task::spawn_blocking(move || a2.tier.studio(&a2.dd)).await.unwrap_or(Value::Null);
    let first = |k: &str| arr(&d[k]).first().cloned().unwrap_or(Value::Null);
    let cname = |x: &Value| champ_a(s(&x["id"]), &app.dd.champ_by_id(s(&x["id"])).name);
    let with = |x: &Value, k: &str, what: &str| format!("{} ({} {what})", cname(x), pct(f(&x[k])));
    // plus joues et plus bannis : memes chiffres que l'accueil (tier list classee par defaut)
    let (t, _) = champ_rows(&app);
    let hd = heads(&t);
    // ligne d'un classement : premiere cellule (nom), taux avec barre (pleine pour le plus haut), victoires (echelle), nombre
    let srow = |th: String, rate: f64, max: f64, wr: f64, g: f64| format!("<tr>{th}{}{}{}</tr>", rate_td(Some(rate), max, ""), wr_td(wr, g, None), games_td(g, " data-pri=\"2\""));
    let cth = |id: &str, key: &str, name: &str| champ_th(&app.dd.champ_by_id(id).id, key, name);
    let stbl = |cap: &str, h: [&str; 4], rows: &[String]| {
        super::tbl_rows(cap, &[(h[0], ""), (h[1], " class=\"n\""), (h[2], " class=\"n\""), (h[3], " class=\"n\" data-pri=\"2\"")], rows, " a-top1")
    };
    let max_of = |l: &[Value], k: &str| l.iter().map(|x| f(&x[k])).fold(0.0, f64::max);
    // classements de champions : autant de lignes dans chaque panneau (jamais deux listes inegales cote a cote)
    let lists: Vec<(&str, &str, Vec<String>, [&str; 4])> = {
        let pmax = hd.played.iter().map(|x| x.2 * 100.0 / hd.games.max(1.0)).fold(0.0, f64::max);
        let (wins_h, games_h) = (tx("Victoires", "Win rate"), tx("Parties", "Games"));
        let mut v = vec![("joues", tx("Champions les plus joués", "Most played champions"), hd.played.iter().map(|(k, n, g, wr)| srow(cth(k, k, n), g * 100.0 / hd.games.max(1.0), pmax, *wr, *g)).collect::<Vec<_>>(), ["Champion", tx("Présence", "Presence"), wins_h, games_h])];
        for (k, title, col, ncol) in if crate::i18n::en() { STUDIO_SECTIONS_EN } else { STUDIO_SECTIONS } {
            let l = arr(&d[k]);
            let mx = max_of(l, "pr");
            let rows: Vec<String> = l.iter().map(|x| srow(cth(s(&x["id"]), s(&x["id"]), &app.dd.champ_by_id(s(&x["id"])).name), f(&x["pr"]), mx, f(&x["wr"]), f(&x["g"]))).map(|r| if k == "banned" { r.replace("a-m-pick\"", "a-m-pick\" data-m=\"ban\"") } else { r }).collect();
            v.push((k, title, rows, ["Champion", col, tx("Victoires quand il est joué", "Win rate when played"), ncol]));
        }
        v.retain(|x| !x.2.is_empty());
        v
    };
    let mut b = String::new();
    let n = lists.iter().map(|x| x.2.len()).min().unwrap_or(0).min(10);
    let panels: String = lists.iter().map(|(id, title, rows, h)| panel("h2", id, title, "", &stbl(title, *h, &rows[..n]), "")).collect();
    b.push_str(&format!("<div class=\"a-panels a-2\">{panels}</div>"));
    // hausses et baisses de winrate sur la derniere journee (tier::history), poste par poste
    let moves: Vec<&Value> = arr(&t["champs"]).iter().filter(|c| f(&c["g"]) >= 1000.0 && c["dwr"].is_number()).collect();
    let mut up: Vec<&Value> = moves.iter().copied().filter(|c| f(&c["dwr"]) >= 0.05).collect();
    let mut down: Vec<&Value> = moves.iter().copied().filter(|c| f(&c["dwr"]) <= -0.05).collect();
    up.sort_by(|a, b| f(&b["dwr"]).total_cmp(&f(&a["dwr"])));
    down.sort_by(|a, b| f(&a["dwr"]).total_cmp(&f(&b["dwr"])));
    let k = up.len().min(down.len()).min(5);
    if k >= 3 {
        let mrow = |c: &&Value| {
            format!(
                "<tr><th scope=\"row\"><a class=\"a-champ\" href=\"/champion/{}\"><img src=\"/api/img/champion/{}.png\" width=\"28\" height=\"28\" alt=\"\" loading=\"lazy\">{} <small>{}</small></a></th>{}{}</tr>",
                esc(s(&c["key"])),
                esc(s(&c["champ"])),
                esc(s(&c["name"])),
                role_fr(s(&c["role"])),
                wr_td(f(&c["wr"]), f(&c["g"]), c["dwr"].as_f64()),
                games_td(f(&c["g"]), " data-pri=\"2\"")
            )
        };
        let mt = |cap: &str, l: &[&Value]| super::tbl_rows(cap, &[("Champion", ""), (tx("Victoires", "Win rate"), " class=\"n\""), (tx("Parties", "Games"), " class=\"n\" data-pri=\"2\"")], &l.iter().take(k).map(mrow).collect::<Vec<_>>(), "");
        let sub = format!("<p>{}</p>", studio_t_moves());
        b.push_str(&format!(
            "<div class=\"a-panels a-2\">{}{}</div>",
            panel("h2", "hausses", studio_h_up(), &sub, &mt(studio_h_up(), &up), ""),
            panel("h2", "baisses", studio_h_down(), &sub, &mt(studio_h_down(), &down), "")
        ));
    }
    b.push_str(&global_panels(&d["global"]));
    // runes, sorts, objets, competences : quatre panneaux de meme longueur
    let ic = |kind: &str, id: &str| icon(kind, id, 28, "");
    let nm = |icons: String, name: &str| format!("<th scope=\"row\"><span class=\"a-nm\"><span class=\"a-ics\">{icons}</span><span>{name}</span></span></th>");
    let build: Vec<(&str, &str, Vec<String>, [&str; 4])> = {
        let rmax = |k: &str| max_of(arr(&d[k]), "pr");
        let mut v = vec![];
        let (rm, sm, im, km) = (rmax("keystones"), rmax("spells"), rmax("items"), rmax("skills"));
        let (wins_h, games_h) = (tx("Victoires", "Win rate"), tx("Parties", "Games"));
        v.push(("runes", studio_h_runes(), arr(&d["keystones"]).iter().filter_map(|x| Some(srow(nm(ic("rune", s(&x["id"])), &esc(&app.dd.rune(s(&x["id"]).parse().ok()?)?.name)), f(&x["pr"]), rm, f(&x["wr"]), f(&x["g"])))).collect::<Vec<_>>(), ["Rune", tx("Choisie", "Picked"), wins_h, games_h]));
        v.push((
            "sorts",
            studio_h_spells(),
            arr(&d["spells"])
                .iter()
                .filter_map(|x| {
                    let ids: Vec<&str> = s(&x["id"]).split('-').collect();
                    let n: Vec<&str> = ids.iter().map(|y| spell_fr(y)).collect();
                    let icons: String = ids.iter().map(|y| ic("spell", &app.dd.spell(y.parse().unwrap_or(0)))).collect();
                    (!n.iter().any(|y| y.is_empty())).then(|| srow(nm(icons, &n.join(" + ")), f(&x["pr"]), sm, f(&x["wr"]), f(&x["g"])))
                })
                .collect(),
            [tx("Sorts", "Spells"), tx("Choisis", "Picked"), wins_h, games_h],
        ));
        v.push(("objets", studio_h_items(), arr(&d["items"]).iter().filter_map(|x| Some(srow(nm(ic("item", s(&x["id"])), &esc(&app.dd.item(s(&x["id"]).parse().ok()?)?.name)), f(&x["pr"]), im, f(&x["wr"]), f(&x["g"])))).collect(), [tx("Objet", "Item"), tx("Construit", "Built"), wins_h, games_h]));
        v.push((
            "competences",
            studio_h_skills(),
            arr(&d["skills"]).iter().map(|x| srow(nm(String::new(), &s(&x["id"]).chars().map(|c| format!("<kbd class=\"a-key\">{c}</kbd>")).collect::<Vec<_>>().join(tx(" puis ", " then "))), f(&x["pr"]), km, f(&x["wr"]), f(&x["g"]))).collect(),
            [tx("Ordre", "Order"), tx("Choisi", "Picked"), wins_h, games_h],
        ));
        v.retain(|x| !x.2.is_empty());
        v
    };
    let n = build.iter().map(|x| x.2.len()).min().unwrap_or(0).min(10);
    let panels: String = build.iter().map(|(id, title, rows, h)| panel("h2", id, title, "", &stbl(title, *h, &rows[..n]), "")).collect();
    b.push_str(&format!("<div class=\"a-panels a-2\">{panels}</div>"));
    b.push_str(&format!("<h2>{}</h2>{}", studio_h_read(), studio_read()));
    let games = hd.games;
    let sc = scope_in(&t["scope"]);
    let (best, worst) = (first("best"), first("worst"));
    b.push_str(&super::faq_html(&studio_faq(&t["scope"], &cname(&best), f(&best["wr"]), &ban_sentence(&hd), games, &sc)));
    let mut m = Meta::new("/studio", studio_title(), studio_desc(games));
    m.h1 = studio_h1();
    m.answer = studio_answer(&with(&best, "wr", tx("de victoires", "win rate")), &with(&worst, "wr", tx("de victoires", "win rate")), &played_sentence(&hd), &ban_sentence(&hd), games, &sc);
    m.fresh = fresh_ranked(&t["scope"], games);
    m.crumbs = vec![(tx("Statistiques", "Stats").into(), "/studio".into())];
    m.updated = stamp(&app);
    m.body = b;
    render(&app, &h, m)
}

pub async fn pros(State(app): St, h: HeaderMap) -> Response {
    let year = 1970 + (std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0) / 31_556_952) as i32;
    // ponytail: au plus 8 s d'attente des effectifs (cache 24 h) ; au-dela la page sort sans tableaux
    let d = if app.riot.demo { Value::Null } else { tokio::time::timeout(Duration::from_secs(8), app.pros.get(year)).await.unwrap_or(Value::Null) };
    let lg = arr(&d["leagues"]);
    let teams: usize = lg.iter().map(|l| arr(&l["teams"]).len()).sum();
    let all: Vec<&Value> = lg.iter().flat_map(|l| arr(&l["teams"])).flat_map(|t| arr(&t["players"])).collect();
    let acc = all.iter().filter(|p| !arr(&p["accounts"]).is_empty()).count();
    let mut b = String::new();
    for l in lg {
        b.push_str(&format!("<h2>{}</h2>", pros_h_league(s(&l["key"]), s(&l["name"]), s(&l["region"]))));
        b.push_str(&table(
            &[tx("Équipe", "Team"), tx("Joueurs et postes", "Players and roles"), tx("Comptes classés", "Ranked accounts")],
            arr(&l["teams"])
                .iter()
                .map(|t| {
                    let ps = arr(&t["players"]);
                    let n = ps.iter().map(|p| arr(&p["accounts"]).len()).sum::<usize>();
                    vec![esc(s(&t["name"])), ps.iter().map(|p| format!("{} ({})", esc(s(&p["id"])), esc(&s(&p["role"]).to_lowercase()))).collect::<Vec<_>>().join(", "), n.to_string()]
                })
                .collect(),
        ));
    }
    let keys: Vec<String> = lg.iter().map(|l| esc(s(&l["key"]))).collect();
    let (desc, answer) = if lg.is_empty() { (pros_desc_nodata().to_string(), pros_answer_nodata().to_string()) } else { (pros_desc(teams, lg.len(), acc), pros_answer(year, &keys, teams, all.len(), acc)) };
    let mut m = Meta::new("/pros", pros_title(), desc);
    m.h1 = pros_h1().into();
    m.answer = answer;
    m.crumbs = vec![(tx("Équipes pros", "Pro teams").into(), "/pros".into())];
    m.body = b;
    // brief 10-pros : hub indexable seulement avec l'angle « ce que jouent les pros en soloQ », pas encore calcule
    m.index = false;
    render(&app, &h, m)
}

struct Duel {
    role: &'static str,
    ka: String,
    na: String,
    kb: String,
    nb: String,
    /// taux de victoire de a (a = le gagnant du duel)
    wr: f64,
    g: f64,
}

/// Duels de lane du hub : exactement les matchups indexes (meme liste que le sitemap et le robots des pages,
/// super::matchup::indexed_matchups), le gagnant a gauche. Taux de victoire : meme source que la page du duel.
fn duels(app: &App, t: &Value) -> Vec<Duel> {
    let name = |k: &str| arr(&t["champs"]).iter().find(|c| s(&c["key"]) == k).map(|c| s(&c["name"]).to_string()).unwrap_or_else(|| k.to_string());
    super::matchup::indexed_matchups(app)
        .iter()
        .map(|x| {
            let wr = f(&app.tier.pair_at(&x.a, &x.b, Some(x.role), None, None)["wr"]);
            let (ka, kb, wr) = if wr >= 50.0 { (&x.a, &x.b, wr) } else { (&x.b, &x.a, 100.0 - wr) };
            Duel { role: x.role, ka: ka.clone(), na: name(ka), kb: kb.clone(), nb: name(kb), wr, g: x.g }
        })
        .collect()
}

/// Selecteur de duel : deux cases (champion, adversaire), filtre par poste et par nom, puis la grille de tous les
/// champions classes. Sans script, chaque portrait est un lien vers la page du champion (index lisible par les
/// moteurs) ; le script remplit les cases et ouvre /matchup/a-vs-b/poste quand les deux sont choisis.
/// Un champion apparait sous un poste s'il y joue au moins 5 % de ses parties.
fn picker(t: &Value) -> String {
    let mut ch: Vec<(String, String, String, f64, Vec<(&str, f64)>)> = vec![];
    for c in arr(&t["champs"]) {
        let (k, r, g) = (s(&c["key"]), s(&c["role"]), f(&c["g"]));
        if k.is_empty() {
            continue;
        }
        match ch.iter_mut().find(|x| x.0 == k) {
            Some(x) => {
                x.3 += g;
                x.4.push((r, g));
            }
            None => ch.push((k.into(), s(&c["name"]).into(), s(&c["champ"]).into(), g, vec![(r, g)])),
        }
    }
    ch.sort_by(|a, b| a.1.cmp(&b.1));
    let fold = |n: &str| n.to_lowercase().replace(['é', 'è', 'ê'], "e").replace(['â', 'à'], "a").replace('ï', "i").chars().filter(|c| c.is_ascii_alphanumeric()).collect::<String>();
    let grid: String = ch
        .iter()
        .map(|(k, n, im, tot, rs)| {
            let roles: Vec<&str> = rs.iter().filter(|(_, g)| *g >= tot * 0.05).map(|(r, _)| *r).collect();
            format!(
                "<li><a href=\"/champion/{}\" data-k=\"{}\" data-r=\"{}\" data-n=\"{}\">{}<span>{}</span></a></li>",
                esc(k),
                esc(k),
                roles.join(" "),
                esc(&fold(n)),
                icon("champion", im, 48, ""),
                esc(n)
            )
        })
        .collect();
    let slot = |i: usize, label: &str| {
        format!(
            "<button type=\"button\" class=\"a-slot\" data-slot=\"{i}\" aria-pressed=\"{}\"><span class=\"a-slot-pt\"></span><span><small>{label}</small><b>{}</b></span></button>",
            if i == 0 { "true" } else { "false" },
            mu_pick_empty()
        )
    };
    let roles: String = std::iter::once(format!("<button type=\"button\" data-role=\"\" aria-pressed=\"true\">{}</button>", mu_pick_all()))
        .chain(ROLES.iter().map(|(r, rn)| format!("<button type=\"button\" class=\"a-rb\" data-role=\"{r}\" data-l=\"{rn}\" aria-pressed=\"false\">{}</button>", role_btn_inner(r, rn))))
        .collect();
    let (slots, filter) = (mu_pick_slots(), mu_pick_filter());
    format!(
        "<section class=\"a-panel a-pick\" data-pick aria-labelledby=\"pick-t\"><header class=\"a-panel-h\"><div><h2 class=\"a-panel-t\" id=\"pick-t\">{}</h2></div></header>\
         <div class=\"a-pick-top\"><div class=\"a-pick-slots\">{}<button type=\"button\" class=\"a-btn text a-pick-swap\" data-swap aria-label=\"{}\">⇄</button>{}</div>\
         <div class=\"a-pick-bar\"><div class=\"a-seg\" role=\"group\" aria-label=\"{}\">{roles}</div><input class=\"a-input a-pick-q\" type=\"search\" placeholder=\"{filter}\" aria-label=\"{filter}\"></div></div>\
         <ul class=\"a-pick-g\">{grid}</ul></section>",
        mu_h_pick(),
        slot(0, slots[0]),
        mu_pick_swap(),
        slot(1, slots[1]),
        tx("Poste", "Role")
    )
}
/// premiere cellule d'une ligne de duel : deux portraits, « A contre B », lien vers la page du duel
fn duel_th(app: &App, d: &Duel) -> String {
    l!(
        "<th scope=\"row\"><a class=\"a-champ a-duel-l\" href=\"{}\">{}<span>{} contre {}</span></a></th>",
        "<th scope=\"row\"><a class=\"a-champ a-duel-l\" href=\"{}\">{}<span>{} vs {}</span></a></th>",
        mu_href(&d.ka, &d.kb, d.role),
        pair_pics(&app.dd.champ_by_id(&d.ka).id, &app.dd.champ_by_id(&d.kb).id, 28),
        esc(&d.na),
        esc(&d.nb)
    )
}
/// taux du gagnant, nom ecrit devant (le tableau dit qui gagne, pas seulement combien)
fn who_wr_td(d: &Duel) -> String {
    wr_td(d.wr, d.g, None).replacen("<span class=\"a-cell\"><span>", &format!("<span class=\"a-cell\"><small class=\"a-who\">{}</small><span>", esc(&d.na)), 1)
}

pub async fn matchups_hub(State(app): St, h: HeaderMap) -> Response {
    let (t, games) = champ_rows(&app);
    let mut l = duels(&app, &t);
    let link = |d: &Duel| l!("<a href=\"{}\">{} contre {}</a>", "<a href=\"{}\">{} vs {}</a>", mu_href(&d.ka, &d.kb, d.role), esc(&d.na), esc(&d.nb));
    // or a 10 min du gagnant, au poste du duel (le meme chiffre que sur la page du duel)
    let gold10 = |d: &Duel| -> Option<f64> {
        let m = app.tier.matchup2_at(&d.ka, &d.kb, Some(d.role), None, None, &app.dd);
        arr(&m["me"]["phase"]).iter().find(|x| f(&x["min"]) as i64 == 10).map(|x| f(&x["gold"]))
    };
    l.sort_by(|a, b| b.g.partial_cmp(&a.g).unwrap());
    let mut b = picker(&t);

    // acces rapide : les deux duels les plus joues de chaque poste, en tuiles (images des deux champions)
    let img = |k: &str| app.dd.champ_by_id(k).id;
    let quick: String = ROLES
        .iter()
        .flat_map(|(r, rn)| l.iter().filter(move |d| d.role == *r).take(2).map(move |d| (d, rn)))
        .map(|(d, rn)| {
            l!(
                "<li><a class=\"a-vs\" href=\"{}\"><span class=\"a-vs-i\">{}{}</span><b>{} vs {}</b><small>{rn} · {} <span class=\"{}\">{}</span> · {} parties</small></a></li>",
                "<li><a class=\"a-vs\" href=\"{}\"><span class=\"a-vs-i\">{}{}</span><b>{} vs {}</b><small>{rn} · {} <span class=\"{}\">{}</span> · {} games</small></a></li>",
                mu_href(&d.ka, &d.kb, d.role),
                splash_img(&img(&d.ka)),
                splash_img(&img(&d.kb)),
                esc(&d.na),
                esc(&d.nb),
                esc(&d.na),
                super::wr_class(d.wr, d.g),
                pct(d.wr),
                int(d.g)
            )
        })
        .collect();
    if !quick.is_empty() {
        b.push_str(&format!("<h2>{}</h2><ul class=\"a-vs-g\">{quick}</ul>", mu_h_quick()));
    }

    let played: Vec<&Duel> = l.iter().take(12).collect();
    let rows: Vec<String> = played
        .iter()
        .map(|d| {
            let g10 = gold10(d);
            let gcell = match g10 {
                Some(x) => format!("<td class=\"n\" data-v=\"{x}\" data-pri=\"2\"><span class=\"a-cell\"><small class=\"a-who\">{}</small><span>{}</span><i class=\"a-dv\" style=\"--d:{:.2}\" aria-hidden=\"true\"></i></span></td>", esc(&d.na), signed(x), x / 500.0),
                None => "<td class=\"n\" data-pri=\"2\"></td>".into(),
            };
            format!("<tr>{}<td data-pri=\"2\">{}</td>{}{gcell}{}</tr>", duel_th(&app, d), role_fr(d.role), who_wr_td(d), games_td(d.g, ""))
        })
        .collect();
    let (duel_h, role_h, games_h) = (tx("Duel", "Matchup"), tx("Poste", "Role"), tx("Parties", "Games"));
    let head = [(duel_h, ""), (role_h, " data-pri=\"2\""), (tx("Victoires", "Win rate"), " class=\"n\""), (tx("Or à 10 min", "Gold at 10 min"), " class=\"n\" data-pri=\"2\""), (games_h, " class=\"n\"")];
    b.push_str(&panel("h2", "joues", mu_h_played(), "", &tbl_rows(mu_h_played(), &head, &rows, ""), ""));

    let mut skew: Vec<&Duel> = l.iter().collect();
    skew.sort_by(|a, b| b.wr.partial_cmp(&a.wr).unwrap());
    skew.truncate(10);
    let rows: Vec<String> = skew.iter().map(|d| format!("<tr>{}<td data-pri=\"2\">{}</td>{}{}</tr>", duel_th(&app, d), role_fr(d.role), who_wr_td(d), games_td(d.g, ""))).collect();
    let head = [(duel_h, ""), (role_h, " data-pri=\"2\""), (tx("Victoires du gagnant", "Winner's win rate"), " class=\"n\""), (games_h, " class=\"n\"")];
    b.push_str(&panel("h2", "desequilibres", mu_h_skew(), mu_t_skew(), &tbl_rows(mu_h_skew(), &head, &rows, ""), ""));

    let rows: Vec<String> = ROLES
        .iter()
        .map(|(r, rn)| {
            let x: Vec<String> = l.iter().filter(|d| d.role == *r).take(6).map(link).collect();
            format!("<tr><th scope=\"row\"><a href=\"/tierlist/ranked/{r}\">{rn}</a></th><td class=\"a-links\">{}</td></tr>", x.join(", "))
        })
        .collect();
    b.push_str(&panel("h2", "postes", mu_h_role(), "", &tbl_rows(mu_h_role(), &[(role_h, ""), (mu_h_played(), "")], &rows, " a-roles-mu"), ""));
    b.push_str(&format!("<h2>{}</h2>{}", mu_h_read(), mu_read()));
    b.push_str(&super::faq_html(&mu_faq(skew.first().map(|d| (d.kb.as_str(), d.nb.as_str())))));
    let top: Vec<String> = played.iter().take(3).map(|d| l!("{} ({} pour {} sur {} parties)", "{} ({} for {} over {} games)", link(d), pct(d.wr), esc(&d.na), int(d.g))).collect();
    let mut m = Meta::new("/matchups", mu_title(), mu_desc(l.len(), games));
    m.h1 = mu_h1().into();
    m.answer = mu_answer(&top);
    m.fresh = fresh_ranked(&t["scope"], games);
    m.crumbs = vec![("Matchups".into(), "/matchups".into())];
    m.updated = stamp(&app);
    m.body = b;
    render(&app, &h, m)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn panneaux_cote_objectifs_duree() {
        // pas de donnees : pas de panneau (jamais « pas assez de donnees »)
        assert_eq!(global_panels(&Value::Null), "");
        let g = json!({ "n": 6000.0, "side": [2900.0, 3100.0], "first": { "blood": { "g": 6000.0, "w": 3400.0 }, "baron": { "g": 4000.0, "w": 3200.0 } },
                        "dur": [0.0, 0.0, 300.0, 900.0, 1500.0, 1600.0, 1000.0, 500.0, 150.0, 40.0, 10.0, 0.0, 0.0] });
        let h = global_panels(&g);
        assert!(h.contains("Équipe du côté rouge") && h.contains("Équipe qui fait le premier sang") && h.contains("Équipe qui tue le premier baron"));
        assert!(!h.contains("premier dragon"), "objectif absent : pas de ligne");
        // 10 a 55 min : 10 barres ; mediane dans la tranche 25-30 min
        assert_eq!(h.matches("<li style=").count(), 9);
        let m = median_min(&[0.0, 0.0, 300.0, 900.0, 1500.0, 1600.0, 1000.0, 500.0, 150.0, 40.0, 10.0, 0.0, 0.0]);
        assert!((25.0..30.0).contains(&m), "mediane {m}");
        assert!(!h.contains('—') && !h.contains('–'));
        // anglais : memes panneaux, aucun texte francais
        let e = crate::i18n::sync_scope(true, || global_panels(&g));
        assert!(e.contains("Red side team") && e.contains("Team that gets first blood") && e.contains("Show the numbers"), "{e}");
        assert!(!e.contains("Équipe") && !e.contains("parties"));
    }

    #[test]
    fn hubs_en_anglais() {
        crate::i18n::sync_scope(true, || {
            assert_eq!(et(&["Pyke".into(), "Yasuo".into()]), "Pyke and Yasuo");
            assert!(mu_faq(Some(("Ahri", "Ahri")))[0].1.contains("Ahri counters</a>"));
            assert_eq!(pros_h_league("LCK", "LoL Champions Korea", "Corée"), "LCK: LoL Champions Korea (Korea)");
            let q = ladder_faq(Some((1500, 600)), Some("X#1"));
            assert!(q[0].1.starts_with("1,500 LP") && q.iter().all(|(a, b)| !a.contains('é') && !b.contains('é')));
            assert!(home_faq(1000.0)[0].1.contains("1,000 so far"));
        });
        // francais inchange
        assert_eq!(et(&["Pyke".into(), "Yasuo".into()]), "Pyke et Yasuo");
        assert_eq!(de("Ahri"), "d'Ahri");
        assert_eq!(pros_h_league("LCK", "LoL Champions Korea", "Corée"), "LCK : LoL Champions Korea (Corée)");
    }
}
