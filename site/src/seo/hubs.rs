//! Accueil, /ladder, /studio, /pros, /matchups (hub)

use super::*;
use axum::extract::Query;
use std::collections::HashMap;
use std::time::Duration;
// `t` est souvent une variable locale (la tier list) dans les pages : alias du texte traduit
use crate::i18n::t as tx;

/// parties minimales pour qu'un duel soit liste dans le hub (meme seuil que l'indexation des pages matchup)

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
        "ATMapp, site de statistiques League of Legends en français, calcule builds, tier list et matchups à partir de {} parties classées {sc}, collectées via l'API officielle de Riot Games. Chaque chiffre affiché indique le nombre de parties sur lequel il repose. Chaque page de matchup montre qui prend les kills à chaque palier de niveaux et l'écart d'or minute par minute.{aram}",
        "ATMapp is a League of Legends stats site that computes builds, the tier list and matchups from {} ranked games {sc}, collected through the official Riot Games API. Every number on the site shows how many games it's based on. Each matchup page shows who takes the kills at every level range and the gold gap minute by minute.{aram}",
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
        "<p>Le <a href=\"/ladder\">classement LoL</a> reprend les joueurs Challenger et Grand Maître de 15 serveurs, avec la date de la dernière lecture. La page <a href=\"/pros\">équipes pros</a> regroupe les effectifs de six ligues et les comptes classés de leurs joueurs. Un <a href=\"/search\">profil de joueur</a> se cherche par Riot ID, avec le #tag.</p>",
        "<p>The <a href=\"/ladder\">LoL ladder</a> lists Challenger and Grandmaster players from 15 servers, with the date of the last read. The <a href=\"/pros\">pro teams</a> page has the rosters of six leagues and their players' ranked accounts. You can look up a <a href=\"/search\">player profile</a> by Riot ID, with the #tag.</p>",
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
        "<p>Les parties viennent surtout de quatre serveurs : Amérique du Nord, Corée, Viêt Nam et Europe de l'Ouest. Un champion entre dans la tier list d'un poste à partir de {} parties à ce poste ; son build vient des parties jouées à ce poste quand il y en a au moins 80. Une page de matchup n'est mise en avant qu'au-delà de {} parties du duel sur les deux derniers patchs, avec sa marge d'erreur.</p>\
         <p>Le détail de la collecte et des formules est sur la page <a href=\"/a-propos\">à propos</a>.</p>",
        "<p>Most games come from four servers: North America, Korea, Vietnam and EU West. A champion enters a role's tier list once it has {} games in that role; its build comes from games played in that role when there are at least 80 of them. A matchup page is only featured past {} games of that matchup over the last two patches, with its margin of error.</p>\
         <p>How we collect games and compute the numbers is explained on the <a href=\"/a-propos\">about</a> page.</p>",
        int(min_g),
        int(super::matchup::MU_MIN)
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
fn home_free() -> &'static str {
    t(
        "<h2>Gratuit et sans compte</h2><p>Le site ne demande pas de compte et aucune fonction n'est payante. Il marche dans n'importe quel navigateur, Mac compris. Une application pour Windows sera bientôt disponible.</p>",
        "<h2>Free, no account needed</h2><p>The site doesn't need an account and nothing is paid. It works in any browser, Mac included. A Windows app is coming soon.</p>",
    )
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
        "Le n°1 EUW en Solo/Duo est {name} avec {} LP ({} victoires, {} défaites). Il faut {} LP pour être Challenger sur EUW et {} LP pour Grand Maître, au {date}. Les chiffres viennent de l'API de Riot Games.",
        "The EUW Solo/Duo #1 is {name} with {} LP ({} wins, {} losses). It takes {} LP to be Challenger on EUW and {} LP for Grandmaster, as of {date}. The numbers come from the Riot Games API.",
        int(lp as f64), int(w as f64), int(l as f64), int(cut as f64), int(gm as f64)
    )
}
fn ladder_answer_nodata() -> &'static str {
    t(
        "Le classement liste les joueurs Challenger et Grand Maître de 15 serveurs, en Solo/Duo ou en Flex, triés par points de ligue (LP) avec leurs victoires et défaites. Les chiffres viennent de l'API de Riot Games.",
        "The ladder lists Challenger and Grandmaster players from 15 servers, in Solo/Duo or Flex, sorted by league points (LP) with their wins and losses. The numbers come from the Riot Games API.",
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
        "<p>Le seuil d'un palier est le LP de son dernier joueur. Il bouge tous les jours, au fil des victoires et des défaites du haut du classement. Master n'a pas de seuil : le palier commence à 0 LP, dès la sortie de Diamant I.</p>",
        "<p>A tier's cutoff is the LP of its last player. It moves every day as the top of the ladder wins and loses games. Master has no cutoff: it starts at 0 LP, right after Diamond I.</p>",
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
        "<p>ATMapp lit les ligues Challenger et Grand Maître de chaque serveur dans l'API officielle de Riot Games (league-v4), puis les trie par LP. Les 100 premiers sont affichés dans l'interface ; un clic sur un joueur ouvre son profil : rang, champions joués et détail de ses dernières parties. Pour voir votre propre rang, cherchez votre Riot ID avec le #tag dans la <a href=\"/search\">recherche de profil</a>.</p>",
        "<p>ATMapp reads each server's Challenger and Grandmaster leagues from the official Riot Games API (league-v4), then sorts them by LP. The top 100 are shown in the app; clicking a player opens their profile: rank, champions played and a breakdown of their recent games. To see your own rank, search your Riot ID with the #tag in the <a href=\"/search\">profile search</a>.</p>",
    )
}
fn ladder_pros() -> &'static str {
    t(
        "<h2>Suivre les joueurs pros</h2><p>La page <a href=\"/pros\">équipes pros</a> regroupe les effectifs des ligues majeures et les comptes classés de leurs joueurs. Les champions qui gagnent au plus haut niveau sont dans la <a href=\"/tierlist\">tier list</a>.</p>",
        "<h2>Follow pro players</h2><p>The <a href=\"/pros\">pro teams</a> page has the rosters of the major leagues and their players' ranked accounts. The champions winning at the highest level are in the <a href=\"/tierlist\">tier list</a>.</p>",
    )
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
        "{n} duels de lane à plus de {} parties sur les deux derniers patchs : winrate et sa marge, or à 10 min et build de chaque côté. {} parties classées.",
        "{n} lane matchups with {}+ games over the last two patches: win rate and its margin, gold at 10 min and each side's build. {} ranked games.",
        int(super::matchup::MU_MIN),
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
fn mu_h_know() -> &'static str {
    t("Les duels à connaître", "Matchups to know")
}
fn mu_t_know() -> String {
    l!(
        "Seuls les duels à plus de {} parties sur les deux derniers patchs sont classés. Le champion à gauche gagne.",
        "Only matchups with over {} games over the last two patches are ranked. The champion on the left wins.",
        int(super::matchup::MU_MIN)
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
fn mu_h_read() -> &'static str {
    t("Comment lire un matchup", "How to read a matchup")
}
fn mu_read() -> String {
    l!(
        "<p>Le taux de victoire d'un duel compte les parties où les deux champions étaient face à face dans la même voie. L'écart d'or à 10 minutes dit qui sort de la phase de lane devant : un écart positif avec un taux de victoire bas veut dire que le champion gagne la lane mais perd la partie.</p><p>Plus un duel compte de parties, plus son taux est fiable. Sur 250 parties, la marge d'erreur est d'environ 6 points ; sur 1 000, d'environ 3 points ; sur 5 000, d'environ 1,4 point. Un winrate de 52 % sur 1 000 parties reste donc compatible avec un duel équilibré ; sur 5 000, c'est un vrai avantage. Chaque page de duel écrit sa propre marge.</p><p>Sous {} parties sur les deux derniers patchs, le taux d'un duel varie trop d'un jour à l'autre : ces duels restent consultables mais ne sont pas listés ici.</p>",
        "<p>A matchup's win rate counts the games where both champions faced each other in the same lane. The gold difference at 10 minutes tells you who comes out of laning phase ahead: a positive gap with a low win rate means the champion wins lane but loses the game.</p><p>The more games a matchup has, the more reliable its win rate. At 250 games the margin of error is about 6 points; at 1,000 about 3 points; at 5,000 about 1.4 points. So 52% over 1,000 games still fits an even matchup, while 52% over 5,000 is a real edge. Each matchup page states its own margin.</p><p>Below {} games over the last two patches, a matchup's win rate swings too much from one day to the next: those matchups can still be viewed but aren't listed here.</p>",
        int(super::matchup::MU_MIN)
    )
}
// ---------------------------------------------------------------- pages

/// Derniere lecture reussie du haut du classement EUW, avec sa date. Gardee sur le disque : la cle Riot de
/// developpement expire toutes les 24 h, et sans elle /ladder et l'accueil restaient vides.
#[derive(Clone, serde::Serialize, serde::Deserialize)]
struct Lad {
    top: Vec<Value>,
    cut: i64,
    gcut: i64,
    nc: usize,
    ng: usize,
    at: i64,
}
/// lit le classement chez Riot (`secs` au plus) et le garde ; sans reponse, rend la derniere lecture de moins de 7 jours
async fn euw_lad(app: &App, secs: u64) -> Option<Lad> {
    let file = app.pcache.with_file_name("ladder-euw.json");
    if let Some(l) = tokio::time::timeout(Duration::from_secs(secs), euw_top(app)).await.ok().flatten().filter(|l| !l.top.is_empty()) {
        if let Ok(j) = serde_json::to_string(&l) {
            let _ = std::fs::write(&file, j);
        }
        return Some(l);
    }
    serde_json::from_str::<Lad>(&std::fs::read_to_string(file).ok()?).ok().filter(|l| crate::unix_now() - l.at < 7 * 86400)
}
/// top 5 EUW de l'accueil : (essaye a, lecture), rafraichi en tache de fond. Lu une premiere fois au demarrage
/// (warm_home) ; une page d'accueil demandee avant la fin de cette lecture l'attend (8 s au plus) : sinon la premiere
/// page servie sortait sans le classement et restait ainsi 5 min en cache. Un essai sans reponse est note aussi :
/// sans cela, cle Riot expiree, chaque visite de l'accueil attendait Riot et aucune n'etait gardee en cache.
static HOME_LAD: std::sync::Mutex<Option<(std::time::Instant, Option<Lad>)>> = std::sync::Mutex::new(None);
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
    let mut lad = euw_lad(&a2, 60).await.filter(|l| l.top.len() >= 5);
    if let Some(l) = &mut lad {
        l.top.truncate(5);
        // profils des cinq charges tout de suite : leurs champions les plus joues sortent de ce cache
        if crate::unix_now() - l.at < 3600 {
            for p in &l.top {
                crate::warm_profile(&a2, "euw1", &format!("{}#{}", s(&p["name"]), s(&p["tag"])));
            }
        }
    }
    *HOME_LAD.lock().unwrap_or_else(|e| e.into_inner()) = Some((std::time::Instant::now(), lad));
    HOME_LAD_BUSY.store(false, Ordering::SeqCst);
}
/// classement de l'accueil lu au demarrage du serveur
pub(crate) fn warm_home(app: &Arc<App>) {
    if !app.riot.demo {
        tokio::spawn(ladder_refresh(app.clone()));
    }
}
/// (lecture, premiere lecture encore en cours) ; relu apres 30 min, ou 5 min si la derniere lecture est ancienne
async fn home_ladder(app: &Arc<App>) -> (Option<Lad>, bool) {
    let cur = HOME_LAD.lock().unwrap_or_else(|e| e.into_inner()).clone();
    if app.riot.demo {
        return (None, false);
    }
    let Some((t, lad)) = cur else {
        // tache a part : une attente coupee par le delai n'interrompt pas la lecture
        let _ = tokio::time::timeout(Duration::from_secs(8), tokio::spawn(ladder_refresh(app.clone()))).await;
        let c = HOME_LAD.lock().unwrap_or_else(|e| e.into_inner()).clone();
        return (c.as_ref().and_then(|x| x.1.clone()), c.is_none());
    };
    let ttl = if lad.as_ref().is_some_and(|l| crate::unix_now() - l.at < 3600) { 1800 } else { 300 };
    if t.elapsed() > Duration::from_secs(ttl) && !HOME_LAD_BUSY.load(std::sync::atomic::Ordering::SeqCst) {
        tokio::spawn(ladder_refresh(app.clone()));
    }
    (lad, false)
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
    let (lad, partial) = home_ladder(&app).await;
    // tier list : cinq meilleurs par poste (memes champions et memes taux qu'avant), un <tbody> par poste
    // tier list compacte (reference d'Edwin) : le meilleur champion de chaque poste ; vignette large du champion avec
    // l'icone du poste en coin, ecusson, winrate et son evolution dessous, pickrate
    let period = scope_title(&t["scope"]);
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
        "<section class=\"a-panel a-col a-hp a-hp2\" id=\"tier\" aria-labelledby=\"tier-t\"><header class=\"a-panel-h\"><h2 class=\"a-panel-t\" id=\"tier-t\"><a href=\"/tierlist\">Tier list &amp; builds · {period} <span aria-hidden=\"true\">›</span></a></h2></header><div class=\"a-panel-b\">{tier_tbl}</div></section>"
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
    if let Some(l) = lad.as_ref() {
        regs.push(("euw1", "EUW", l.top.clone()));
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
                tile_img(app.dd.champ_by_id(s(&c["champ"])).key),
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

    // section matchups (maquette) a la place de l'ancien selecteur + tableau
    let showcase = home_mu_showcase(&app, &t, &dl);
    b.push_str(if showcase.is_empty() { &teaser } else { &showcase });
    b.push_str(&picked_html);
    // la phrase des bans et le renvoi vers les stats globales (autrefois au pied du panneau du patch)
    b.push_str(&foot);
    b.push_str(&home_t_tier());
    let counters: Vec<String> = picked.iter().take(4).map(|c| l!("<a href=\"/champion/{}/counters\">counters {}</a>", "<a href=\"/champion/{}/counters\">{} counters</a>", esc(s(&c["key"])), de(&esc(s(&c["name"]))))).collect();
    b.push_str(&format!("<h2>{}</h2>{}", home_h_mu(), home_t_mu(&counters)));
    b.push_str(&format!("<h2>{}</h2>{}", home_h_ladder(), home_t_ladder()));
    b.push_str(&format!("<h2>{}</h2>{}", home_h_method(), home_t_method((games * 0.002).max(30.0))));
    b.push_str(home_free());
    let mut m = Meta::new("/", home_title(), home_desc(games));
    m.image = picked.first().map(|c| format!("/api/splash/{}", esc(s(&c["champ"])))).unwrap_or_default();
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
    let _ = (&top3, &search);
    // logo puis grande recherche centres au-dessus des deux blocs tier list et classement (Edwin, 2026-12-13) ; la
    // recherche de l'en-tete est masquee sur cette page (ui.css, body:has(#homeSearch)), la barre de liens reste
    m.top = format!(
        "<div class=\"a-home2\">{}{}</div>",
        home_tier2(&app, champs, &t["scope"]),
        home_lad2(&app, lad.as_ref())
    );
    m.body = b;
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
    // six par onglet (maquette refs/target_home.jpeg) : les trois premiers dans un bloc souligne d'or
    let top10 = |l: Vec<&'a Value>| super::tierlist::global_order(&l).into_iter().take(6).collect::<Vec<_>>();
    let all = top10(champs.iter().filter(|c| super::tierlist::headline(c)).collect());
    let body = |l: &[&Value], reg: &str, hidden: bool| -> String {
        let ex = super::tierlist::extra_n(app, l, 10);
        let row = |c: &&Value| {
                let (key, role, t) = (s(&c["key"]), s(&c["role"]), s(&c["tier"]));
                format!(
                    "<tr><th scope=\"row\"><a class=\"a-hb-ch\" href=\"/champion/{}\"><img src=\"/api/img/champion/{}.png\" width=\"36\" height=\"36\" alt=\"\" loading=\"lazy\"><span><b>{}</b>{}</span></a></th><td><span class=\"a-hb-tier {}\" aria-label=\"Tier {t}\">{t}</span></td><td class=\"a-hb-wr num\">{}{}</td><td class=\"num\">{}</td><td class=\"a-hb-mu num\">{}</td><td class=\"a-hb-sp\">{}</td><td class=\"a-hb-it\">{}</td></tr>",
                    esc(key),
                    esc(s(&c["champ"])),
                    esc(s(&c["name"])),
                    super::tierlist::role_small(role),
                    tier_cls(t),
                    pct(f(&c["wr"])),
                    delta_chip(c["dwr"].as_f64()),
                    pct(f(&c["pr"])),
                    c["br"].as_f64().map(pct).unwrap_or_default(),
                    super::tierlist::spark(&ex, key, role),
                    super::tierlist::rec_items(&ex, key, role)
                )
            };
        let (a, z) = l.split_at(l.len().min(3));
        let h = if hidden { " hidden" } else { "" };
        format!(
            "<tbody class=\"a-ht-top\" data-hrole=\"{reg}\"{h}>{}</tbody><tbody class=\"a-ht-rest\" data-hrole=\"{reg}\"{h}>{}</tbody>",
            a.iter().map(row).collect::<String>(),
            z.iter().map(row).collect::<String>()
        )
    };
    let mut bodies = body(&all, "", false);
    let mut tabs = format!("<a href=\"/tierlist\" data-hrole=\"\" aria-current=\"true\">{}</a>", tx("Tous", "All"));
    for (r, rn) in ROLES {
        let l = top10(champs.iter().filter(|c| s(&c["role"]) == r && super::tierlist::headline(c)).collect());
        bodies.push_str(&body(&l, r, true));
        let lab = if r == "BOTTOM" { "ADC" } else { rn };
        tabs.push_str(&format!("<a href=\"/tierlist/ranked/{r}\" data-hrole=\"{r}\">{}{lab}</a>", role_svg(r)));
    }
    let period = scope_title(sc);
    let rank = if sc["band"] == "all" { tx("Tous rangs", "All ranks") } else { tx("Émeraude+", "Emerald+") };
    l!(
        "<section class=\"a-hb\" id=\"tier\" aria-labelledby=\"tier-t\"><header class=\"a-hb-h\"><h2 id=\"tier-t\"><a href=\"/tierlist\">Tier list, tous les postes : {period}</a></h2><div class=\"a-hb-ctl\"><nav class=\"a-hb-roles\" aria-label=\"Poste\" data-home-roles>{tabs}</nav><span class=\"a-hb-sel\"><small>Rang</small><a class=\"a-hb-pick\" href=\"/tierlist\">{rank}</a></span><span class=\"a-hb-sel\"><small>Patch</small><a class=\"a-hb-pick\" href=\"/tierlist\">{period}</a></span></div></header><div class=\"a-hb-b\"><table class=\"a-hb-t\"><caption class=\"sr-only\">Meilleurs champions de chaque poste</caption><thead><tr><th scope=\"col\">Champion</th><th scope=\"col\">Tier</th><th scope=\"col\">Winrate</th><th scope=\"col\">Pickrate</th><th scope=\"col\">Banrate</th><th scope=\"col\">Trend</th><th scope=\"col\">Recommandé</th></tr></thead>{bodies}</table></div></section>",
        "<section class=\"a-hb\" id=\"tier\" aria-labelledby=\"tier-t\"><header class=\"a-hb-h\"><h2 id=\"tier-t\"><a href=\"/tierlist\">Tier list, all roles: {period}</a></h2><div class=\"a-hb-ctl\"><nav class=\"a-hb-roles\" aria-label=\"Role\" data-home-roles>{tabs}</nav><span class=\"a-hb-sel\"><small>Rank</small><a class=\"a-hb-pick\" href=\"/tierlist\">{rank}</a></span><span class=\"a-hb-sel\"><small>Patch</small><a class=\"a-hb-pick\" href=\"/tierlist\">{period}</a></span></div></header><div class=\"a-hb-b\"><table class=\"a-hb-t\"><caption class=\"sr-only\">Best champions in each role</caption><thead><tr><th scope=\"col\">Champion</th><th scope=\"col\">Tier</th><th scope=\"col\">Win rate</th><th scope=\"col\">Pick rate</th><th scope=\"col\">Ban rate</th><th scope=\"col\">Trend</th><th scope=\"col\">Recommended</th></tr></thead>{bodies}</table></div></section>"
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
fn home_lad2(app: &Arc<App>, lad: Option<&Lad>) -> String {
    let Some(lad) = lad.filter(|l| l.top.len() >= 3) else { return String::new() };
    let (top, date) = (&lad.top, date_fr(lad.at));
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
        "<section class=\"a-hb a-hb-ld\" id=\"top-euw\" aria-labelledby=\"top-euw-t\"><header class=\"a-hb-h\"><h2 id=\"top-euw-t\"><a href=\"/ladder\">Classement ladder : meilleurs joueurs EUW</a></h2><small>lu le {date}</small></header><ol class=\"a-hb-pod\">{cards}</ol>{tbl}</section>",
        "<section class=\"a-hb a-hb-ld\" id=\"top-euw\" aria-labelledby=\"top-euw-t\"><header class=\"a-hb-h\"><h2 id=\"top-euw-t\"><a href=\"/ladder\">Ladder: top EUW players</a></h2><small>read on {date}</small></header><ol class=\"a-hb-pod\">{cards}</ol>{tbl}</section>"
    )
}
/// Ligue Challenger + Grand Maitre EUW Solo/Duo (cache Riot de 30 min) et pseudos des 10 premiers
async fn euw_top(app: &App) -> Option<Lad> {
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
    Some(Lad { top: named.into_iter().flatten().collect(), cut, gcut, nc: ce.len(), ng: ge.len(), at: crate::unix_now() })
}

pub async fn ladder(State(app): St, h: HeaderMap) -> Response {
    // ponytail: la page attend au plus 6 s la reponse de Riot (cache 30 min) ; sans reponse, la derniere lecture gardee
    let d = euw_lad(&app, 6).await;
    let mut b = String::new();
    let (answer, desc);
    let mut tiles = String::new();
    let mut art = "Yone".to_string();
    match &d {
        Some(Lad { top, cut, gcut, nc, ng, at }) if !top.is_empty() => {
            let first = &top[0];
            let n1 = format!("{}#{}", s(&first["name"]), s(&first["tag"]));
            answer = ladder_answer(&esc(&n1), f(&first["lp"]) as i64, f(&first["w"]) as i64, f(&first["l"]) as i64, *cut, *gcut, &date_fr(*at));
            desc = ladder_desc(Some((&n1, f(&first["lp"]) as i64, *cut)));
            // bandeau : le champion le plus joue du n°1, s'il est connu
            if let Some((c, ..)) = cached_mains(&app, s(&first["name"]), s(&first["tag"])).first() {
                art = c.clone();
            }
            tiles = rf_kpi(&[
                (String::new(), tx("Seuil Challenger", "Challenger cutoff").into(), format!("{} LP", int(*cut as f64))),
                (String::new(), tx("Seuil Grand Maître", "Grandmaster cutoff").into(), format!("{} LP", int(*gcut as f64))),
                (String::new(), tx("Places Challenger", "Challenger spots").into(), int(*nc as f64)),
                (String::new(), tx("Places Grand Maître", "Grandmaster spots").into(), int(*ng as f64)),
            ]);
            b.push_str(&format!("<h2>{}</h2>", ladder_h_top()));
            let av = |p: &Value, px: u32| p["icon"].as_i64().map(|i| format!("<img class=\"rf-pi\" src=\"/api/img/profileicon/{i}.png\" width=\"{px}\" height=\"{px}\" alt=\"\" loading=\"lazy\">")).unwrap_or_else(|| "<span class=\"rf-pi\"></span>".into());
            let who = |p: &Value| format!("/p/euw1/{}/{}", urlencoding::encode(s(&p["name"])), urlencoding::encode(s(&p["tag"])));
            let wl = |p: &Value| {
                let (w, l) = (f(&p["w"]), f(&p["l"]));
                (w, l, w * 100.0 / (w + l).max(1.0))
            };
            // podium : les trois premiers, le n°1 surligne ; puis la suite en liste
            let pod: String = top
                .iter()
                .take(3)
                .enumerate()
                .map(|(i, p)| {
                    let (w, l, wr) = wl(p);
                    format!(
                        "<li class=\"p{}\"><span class=\"rf-pos num\">{}</span>{}<a href=\"{}\"><b>{}</b><small>#{}</small></a><span class=\"rf-v num\">{} LP</span><small class=\"num\">{} {} / {} {} · {}</small></li>",
                        i + 1, i + 1, av(p, 44), who(p), esc(s(&p["name"])), esc(s(&p["tag"])), int(f(&p["lp"])), int(w), tx("V", "W"), int(l), tx("D", "L"), pct(wr)
                    )
                })
                .collect();
            b.push_str(&format!("<ol class=\"rf-pod\">{pod}</ol>"));
            let rows: String = top
                .iter()
                .enumerate()
                .skip(3)
                .map(|(i, p)| {
                    let (w, l, wr) = wl(p);
                    format!(
                        "<li><span class=\"rf-pos num\">{}</span>{}<a href=\"{}\"><b>{}</b><small>#{}</small></a><span class=\"rf-lp num\">{} LP</span><span class=\"rf-bar\" aria-hidden=\"true\"><i style=\"width:{wr:.0}%\"></i></span><span class=\"num\">{}</span><span class=\"rf-g num\">{} {}</span></li>",
                        i + 1, av(p, 28), who(p), esc(s(&p["name"])), esc(s(&p["tag"])), int(f(&p["lp"])), pct(wr), int(w + l), tx("p.", "g")
                    )
                })
                .collect();
            if !rows.is_empty() {
                b.push_str(&format!("<ol class=\"rf-lad\" start=\"4\">{rows}</ol>"));
            }
            b.push_str(&format!("<h2>{}</h2>{}", ladder_h_cut(), ladder_t_cut()));
            b.push_str(&table(&[tx("Palier", "Tier"), tx("Joueurs", "Players"), tx("LP minimum", "Minimum LP")], vec![vec!["Challenger".into(), int(*nc as f64), int(*cut as f64)], vec![tx("Grand Maître", "Grandmaster").into(), int(*ng as f64), int(*gcut as f64)]]));
        }
        _ => {
            answer = ladder_answer_nodata().into();
            desc = ladder_desc(None);
        }
    }
    // serveurs : grille compacte (code du serveur, Solo/Duo, Flex), le nom complet en bulle
    let code = |fr: &str| fr.rsplit('(').next().unwrap_or(fr).trim_end_matches(')').to_string();
    let srv: String = REGIONS
        .iter()
        .map(|(k, fr, en)| format!("<li><b title=\"{}\">{}</b><a href=\"/ladder/{k}/solo\">Solo/Duo</a><a href=\"/ladder/{k}/flex\">Flex</a></li>", esc(tx(fr, en)), esc(&code(fr))))
        .collect();
    b.push_str(&format!("<h2 id=\"serveurs\">{}</h2><ul class=\"rf-srv\">{srv}</ul>", ladder_h_reg()));
    b.push_str(&format!("<h2>{}</h2>{}{}", ladder_h_how(), ladder_how(), ladder_pros()));
    let mut m = Meta::new("/ladder", ladder_title(), desc);
    m.h1 = ladder_h1().into();
    m.answer = answer;
    m.fresh = d.as_ref().map(|l| l!("Classement lu le {}.", "Ladder read on {}.", date_fr(l.at))).unwrap_or_default();
    m.crumbs = vec![(tx("Classement", "Ladder").into(), "/ladder".into())];
    m.amb = rf_splash(&app.dd.champ_by_id(&art).id);
    m.hero = true;
    m.tiles = tiles;
    // choix du serveur et de la file : la grille des serveurs plus bas, Flex en un clic
    m.aside = format!(
        "<nav class=\"rf-ctl\" aria-label=\"{}\"><a href=\"#serveurs\">EUW</a><a href=\"/ladder\" aria-current=\"page\">Solo/Duo</a><a href=\"/ladder/euw1/flex\">Flex</a></nav>",
        tx("Serveur et file", "Server and queue")
    );
    m.body = b;
    render(&app, &h, m)
}

/// ligne d'un classement des hubs refaits : icone(s), nom (avec lien), sous-texte, barre (part du plus haut), valeur
pub(crate) struct RkRow {
    pub(crate) icons: String,
    pub(crate) name: String,
    pub(crate) sub: String,
    pub(crate) bar: Option<f64>,
    pub(crate) val: String,
    /// splash du n°1 (champions seulement)
    pub(crate) art: String,
}
/// panneau de classement (refonte-pages.css .rf-rk) : le n°1 mis en avant sur son splash si `art`, la suite en liste ;
/// `cls` colore la valeur du n°1 (up, dn ou vide)
pub(crate) fn rk(title: &str, col: &str, rows: &[RkRow], cls: &str) -> String {
    let Some(r1) = rows.first() else { return String::new() };
    let mut o = format!("<section class=\"rf-rk\"><h3>{title}<small>{col}</small></h3>");
    let line = |i: usize, r: &RkRow| {
        let mid = match r.bar {
            Some(x) => format!("<span class=\"rf-bar\" aria-hidden=\"true\"><i style=\"width:{:.0}%\"></i></span>", x * 100.0),
            None => String::new(),
        };
        let sub = if r.sub.is_empty() { String::new() } else { format!("<small>{}</small>", r.sub) };
        format!("<li><span class=\"rf-pos num\">{}</span><span class=\"rf-ics\">{}</span><span class=\"rf-nm\"><b>{}</b>{sub}</span>{mid}<span class=\"rf-v num\">{}</span></li>", i + 1, r.icons, r.name, r.val)
    };
    let rest: String = rows.iter().enumerate().skip(if r1.art.is_empty() { 0 } else { 1 }).map(|(i, r)| line(i, r)).collect();
    if !r1.art.is_empty() {
        let sub = if r1.sub.is_empty() { String::new() } else { format!("<small>{}</small>", r1.sub) };
        o.push_str(&format!(
            "<div class=\"rf-r1\" style=\"--rf-img:url({})\"><span class=\"rf-pos num\">1</span><span class=\"rf-ics\">{}</span><span class=\"rf-nm\"><b>{}</b>{sub}</span><span class=\"rf-v num {cls}\">{}</span></div>",
            r1.art, r1.icons, r1.name, r1.val
        ));
    }
    o.push_str(&format!("<ol>{rest}</ol></section>"));
    o
}
/// deux panneaux cote a cote, coupes au meme nombre de lignes (jamais deux listes inegales cote a cote)
pub(crate) fn rk_pair(a: (&str, &str, Vec<RkRow>, &str), b: (&str, &str, Vec<RkRow>, &str), max: usize) -> String {
    let n = a.2.len().min(b.2.len()).min(max);
    if n == 0 {
        return String::new();
    }
    format!("<div class=\"rf-pair\">{}{}</div>", rk(a.0, a.1, &a.2[..n], a.3), rk(b.0, b.1, &b.2[..n], b.3))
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
    let games = hd.games;
    let games_txt = |g: f64| format!("{} {}", int(g), tx("parties", "games"));
    // ligne de champion : icone, nom avec lien, splash pour le n°1
    let crow = |id: &str, sub: String, bar: Option<f64>, val: String| {
        let c = app.dd.champ_by_id(id);
        RkRow { icons: rf_ci(&c.id, 28), name: champ_a(id, &c.name), sub, bar, val, art: rf_splash(&c.id) }
    };
    let wr_rows = |k: &str| arr(&d[k]).iter().map(|x| crow(s(&x["id"]), games_txt(f(&x["g"])), None, pct(f(&x["wr"])))).collect::<Vec<_>>();
    let pmax = hd.played.iter().map(|x| x.2).fold(0.0, f64::max).max(1.0);
    let played: Vec<RkRow> = hd.played.iter().map(|(k, _, g, _)| crow(k, games_txt(*g), Some(g / pmax), pct(g * 100.0 / games.max(1.0)))).collect();
    let bmax = arr(&d["banned"]).iter().map(|x| f(&x["pr"])).fold(0.0, f64::max).max(0.01);
    let banned: Vec<RkRow> = arr(&d["banned"]).iter().map(|x| crow(s(&x["id"]), games_txt(f(&x["g"])), Some(f(&x["pr"]) / bmax), pct(f(&x["pr"])))).collect();
    let mut b = String::new();
    let wr_h = tx("winrate", "win rate");
    let pair = rk_pair((tx("Meilleurs winrates", "Best win rates"), wr_h, wr_rows("best"), "up"), (tx("Pires winrates", "Worst win rates"), wr_h, wr_rows("worst"), "dn"), 5);
    if !pair.is_empty() {
        b.push_str(&format!(
            "<h2 id=\"winrates\">{}</h2><p class=\"rf-lead\">{}</p>{pair}",
            tx("Winrates : les 5 meilleurs et les 5 pires", "Win rates: the top 5 and the bottom 5"),
            tx("Seuls les champions joués dans au moins 150 parties comptent.", "Only champions played in at least 150 games count.")
        ));
    }
    let pair = rk_pair((tx("Les plus joués", "Most played"), tx("présence", "presence"), played, ""), (tx("Les plus bannis", "Most banned"), tx("taux de ban", "ban rate"), banned, ""), 5);
    if !pair.is_empty() {
        b.push_str(&format!(
            "<h2 id=\"presence\">{}</h2><p class=\"rf-lead\">{}</p>{pair}",
            tx("Présence : les plus joués et les plus bannis", "Presence: most played and most banned"),
            tx("Présence : part des parties où le champion est joué. Bans : part des parties où il est banni.", "Presence: share of games where the champion is played. Bans: share of games where it's banned.")
        ));
    }
    // hausses et baisses de winrate sur la derniere journee (tier::history), poste par poste
    let moves: Vec<&Value> = arr(&t["champs"]).iter().filter(|c| f(&c["g"]) >= 1000.0 && c["dwr"].is_number()).collect();
    let mut up: Vec<&Value> = moves.iter().copied().filter(|c| f(&c["dwr"]) >= 0.05).collect();
    let mut down: Vec<&Value> = moves.iter().copied().filter(|c| f(&c["dwr"]) <= -0.05).collect();
    up.sort_by(|a, b| f(&b["dwr"]).total_cmp(&f(&a["dwr"])));
    down.sort_by(|a, b| f(&a["dwr"]).total_cmp(&f(&b["dwr"])));
    if up.len().min(down.len()) >= 3 {
        let mrow = |c: &&Value| {
            let dw = f(&c["dwr"]);
            RkRow {
                icons: rf_ci(s(&c["champ"]), 28),
                name: format!("<a href=\"/champion/{}\">{}</a> <small>{}</small>", esc(s(&c["key"])), esc(s(&c["name"])), role_fr(s(&c["role"]))),
                sub: format!("{} · {}", pct(f(&c["wr"])), games_txt(f(&c["g"]))),
                bar: None,
                val: format!("<span class=\"{}\">{}{}</span>", if dw > 0.0 { "up" } else { "dn" }, if dw > 0.0 { "+" } else { "" }, l!("{} pt", "{} pt", nf1(dw))),
                art: String::new(),
            }
        };
        let pair = rk_pair((studio_h_up(), tx("écart", "change"), up.iter().map(mrow).collect(), ""), (studio_h_down(), tx("écart", "change"), down.iter().map(mrow).collect(), ""), 5);
        b.push_str(&format!("<h2 id=\"hausses\">{}</h2><p class=\"rf-lead\">{}</p>{pair}", tx("Hausses et baisses de winrate", "Win rate gains and drops"), studio_t_moves()));
    }
    // runes et sorts, objets et ordres de competences : deux paires, meme nombre de lignes dans chaque paire
    let ic = |kind: &str, id: &str| icon(kind, id, 28, "");
    let bar_of = |k: &str| arr(&d[k]).iter().map(|x| f(&x["pr"])).fold(0.0, f64::max).max(0.01);
    let brow = |icons: String, name: String, x: &Value, mx: f64| RkRow { icons, name, sub: l!("{} de victoires", "{} win rate", pct(f(&x["wr"]))), bar: Some(f(&x["pr"]) / mx), val: pct(f(&x["pr"])), art: String::new() };
    let (rm, sm, im, km) = (bar_of("keystones"), bar_of("spells"), bar_of("items"), bar_of("skills"));
    let runes: Vec<RkRow> = arr(&d["keystones"]).iter().filter_map(|x| Some(brow(ic("rune", s(&x["id"])), esc(&app.dd.rune(s(&x["id"]).parse().ok()?)?.name), x, rm))).collect();
    let spells: Vec<RkRow> = arr(&d["spells"])
        .iter()
        .filter_map(|x| {
            let ids: Vec<&str> = s(&x["id"]).split('-').collect();
            let n: Vec<&str> = ids.iter().map(|y| spell_fr(y)).collect();
            let icons: String = ids.iter().map(|y| ic("spell", &app.dd.spell(y.parse().unwrap_or(0)))).collect();
            (!n.iter().any(|y| y.is_empty())).then(|| brow(icons, n.join(" + "), x, sm))
        })
        .collect();
    let items: Vec<RkRow> = arr(&d["items"]).iter().filter_map(|x| Some(brow(ic("item", s(&x["id"])), esc(&app.dd.item(s(&x["id"]).parse().ok()?)?.name), x, im))).collect();
    let skills: Vec<RkRow> = arr(&d["skills"]).iter().map(|x| brow(String::new(), s(&x["id"]).chars().map(|c| format!("<kbd class=\"a-key\">{c}</kbd>")).collect::<Vec<_>>().join(" "), x, km)).collect();
    let pick = tx("choisi", "picked");
    let p1 = rk_pair((studio_h_runes(), pick, runes, ""), (studio_h_spells(), pick, spells, ""), 6);
    let p2 = rk_pair((studio_h_items(), tx("construit", "built"), items, ""), (studio_h_skills(), pick, skills, ""), 6);
    if !(p1.is_empty() && p2.is_empty()) {
        b.push_str(&format!(
            "<h2 id=\"build\">{}</h2><p class=\"rf-lead\">{}</p>{p1}{p2}",
            tx("Runes, sorts, objets et ordres de compétences", "Runes, spells, items and skill orders"),
            tx("Part des parties où chaque choix est pris, et le winrate de ces parties.", "Share of games where each choice is taken, and the win rate of those games.")
        ));
    }
    b.push_str(&global_panels(&d["global"]));
    b.push_str(&format!("<h2>{}</h2>{}", studio_h_read(), studio_read()));
    let sc = scope_in(&t["scope"]);
    let (best, worst) = (first("best"), first("worst"));
    // tuiles : parties, meilleur et pire winrate, plus joue, plus banni
    let tile = |x: &Value, k: &str, cls: &str| {
        let c = app.dd.champ_by_id(s(&x["id"]));
        (rf_ci(&c.id, 36), format!("<span class=\"{cls}\">{}</span> <small>{}</small>", pct(f(&x[k])), esc(&c.name)))
    };
    let mut kp = vec![(String::new(), tx("Parties analysées", "Games analysed").to_string(), int(games))];
    if !best.is_null() {
        let (i, v) = tile(&best, "wr", "up");
        kp.push((i, tx("Meilleur winrate", "Best win rate").into(), v));
        let (i, v) = tile(&worst, "wr", "dn");
        kp.push((i, tx("Pire winrate", "Worst win rate").into(), v));
    }
    if let Some((k, n, g, _)) = hd.played.first() {
        kp.push((rf_ci(&app.dd.champ_by_id(k).id, 36), tx("Plus joué", "Most played").into(), format!("{} <small>{}</small>", pct(g * 100.0 / games.max(1.0)), esc(n))));
    }
    let ban1 = first("banned");
    if !ban1.is_null() {
        let (i, v) = tile(&ban1, "pr", "");
        kp.push((i, tx("Plus banni", "Most banned").into(), v));
    }
    let mut m = Meta::new("/studio", studio_title(), studio_desc(games));
    m.h1 = studio_h1();
    m.answer = studio_answer(&with(&best, "wr", tx("de victoires", "win rate")), &with(&worst, "wr", tx("de victoires", "win rate")), &played_sentence(&hd), &ban_sentence(&hd), games, &sc);
    m.fresh = fresh_ranked(&t["scope"], games);
    m.crumbs = vec![(tx("Statistiques", "Stats").into(), "/studio".into())];
    m.updated = stamp(&app);
    m.amb = rf_splash(&app.dd.champ_by_id(if best.is_null() { "Ahri" } else { s(&best["id"]) }).id);
    m.hero = true;
    m.tiles = rf_kpi(&kp);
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
    // poste Leaguepedia -> cle de role_svg (icone de poste, le sigle reste en texte accessible)
    const ROLE: [(&str, &str); 5] = [("Top", "TOP"), ("Jungle", "JUNGLE"), ("Mid", "MIDDLE"), ("Bot", "BOTTOM"), ("Support", "UTILITY")];
    let mut b = String::new();
    if !lg.is_empty() {
        // onglets : une ancre par ligue (toutes les ligues sont dans la page)
        let tabs: String = lg.iter().map(|l| format!("<a href=\"#{}\">{} <small class=\"num\">{}</small></a>", esc(&s(&l["key"]).to_lowercase()), esc(s(&l["key"])), arr(&l["teams"]).len())).collect();
        b.push_str(&format!("<nav class=\"rf-tabs\" aria-label=\"{}\">{tabs}</nav>", tx("Ligues", "Leagues")));
    }
    for l in lg {
        b.push_str(&format!("<h2 id=\"{}\">{}</h2>", esc(&s(&l["key"]).to_lowercase()), pros_h_league(s(&l["key"]), s(&l["name"]), s(&l["region"]))));
        let cards: String = arr(&l["teams"])
            .iter()
            .map(|t| {
                let ps = arr(&t["players"]);
                let n: usize = ps.iter().map(|p| arr(&p["accounts"]).len()).sum();
                let logo = s(&t["logo"]);
                let logo = if logo.is_empty() { String::new() } else { format!("<img src=\"{}\" width=\"40\" height=\"40\" alt=\"\" loading=\"lazy\" onerror=\"this.remove()\">", esc(logo)) };
                // titulaires dans l'ordre des postes, puis le staff
                let rows: String = ROLE
                    .iter()
                    .flat_map(|(r, ab)| ps.iter().filter(move |p| s(&p["role"]) == *r).map(move |p| (ab, p)))
                    .map(|(ab, p)| {
                        let k = arr(&p["accounts"]).len();
                        let a = if k == 0 { String::new() } else { format!("<span class=\"rf-acc num\">{}</span>", if crate::i18n::en() { format!("{k} account{}", if k > 1 { "s" } else { "" }) } else { plural(k as f64, "compte") }) };
                        let ph = s(&p["photo"]);
                        let ph = if ph.is_empty() { "<span class=\"rf-ph\"></span>".to_string() } else { format!("<img class=\"rf-ph\" src=\"{}\" width=\"32\" height=\"32\" alt=\"\" loading=\"lazy\">", esc(ph)) };
                        format!("<li><span class=\"rf-ro\" title=\"{}\">{}<span class=\"sr-only\">{}</span></span>{ph}<b>{}</b>{a}</li>", esc(s(&p["role"])), crate::seo::role_svg(ab), esc(s(&p["role"])), esc(s(&p["id"])))
                    })
                    .collect();
                let staff: Vec<String> = ps.iter().filter(|p| !ROLE.iter().any(|(r, _)| s(&p["role"]) == *r)).map(|p| esc(s(&p["id"]))).collect();
                let staff = if staff.is_empty() { String::new() } else { format!("<p class=\"rf-co\">{} {}</p>", tx("Staff :", "Staff:"), staff.join(", ")) };
                format!(
                    "<li class=\"rf-tm\"><div class=\"rf-th\">{logo}<div><b>{}</b><small>{}</small></div><span class=\"rf-v num\">{n}<small>{}</small></span></div><ol>{rows}</ol>{staff}</li>",
                    esc(s(&t["name"])),
                    esc(s(&t["short"])),
                    tx("comptes classés", "ranked accounts")
                )
            })
            .collect();
        b.push_str(&format!("<ol class=\"rf-tms\">{cards}</ol>"));
    }
    let keys: Vec<String> = lg.iter().map(|l| esc(s(&l["key"]))).collect();
    let (desc, answer) = if lg.is_empty() { (pros_desc_nodata().to_string(), pros_answer_nodata().to_string()) } else { (pros_desc(teams, lg.len(), acc), pros_answer(year, &keys, teams, all.len(), acc)) };
    let mut m = Meta::new("/pros", pros_title(), desc);
    m.h1 = pros_h1().into();
    m.answer = answer;
    m.crumbs = vec![(tx("Équipes pros", "Pro teams").into(), "/pros".into())];
    m.amb = rf_splash("Azir");
    m.hero = true;
    if !lg.is_empty() {
        m.tiles = rf_kpi(&[
            (String::new(), tx("Ligues", "Leagues").into(), lg.len().to_string()),
            (String::new(), tx("Équipes", "Teams").into(), teams.to_string()),
            (String::new(), tx("Joueurs et coachs", "Players and coaches").into(), int(all.len() as f64)),
            (String::new(), tx("Joueurs avec un compte classé", "Players with a ranked account").into(), int(acc as f64)),
        ]);
    }
    m.body = b;
    // brief 10-pros : hub indexable seulement avec l'angle « ce que jouent les pros en soloQ », pas encore calcule
    m.index = false;
    render(&app, &h, m)
}

/// Accueil, section matchups (maquette 2026-12-15) : le duel indexe le plus joue mis en avant (deux fiches, barre de
/// victoire, or et niveau a 15 min, courbe de l'ecart d'or de 5 a 25 min, build de chaque cote), puis le choix de deux
/// champions et les duels les plus joues de chaque poste. Tous les chiffres viennent de matchup2_at (page du duel).
fn home_mu_showcase(app: &App, t: &Value, dl: &[Duel]) -> String {
    let Some(d) = dl.iter().max_by(|a, b| a.g.total_cmp(&b.g)) else { return String::new() };
    let m = app.tier.matchup2_at(&d.ka, &d.kb, Some(d.role), Some(crate::tier::WINDOW), None, &app.dd);
    if m.is_null() {
        return String::new();
    }
    let (me, him) = (&m["me"], &m["him"]);
    let g = f(&m["g"]);
    let wa = f(&m["wr"]);
    let row = |k: &str| arr(&t["champs"]).iter().find(|c| s(&c["key"]) == k && s(&c["role"]) == d.role).cloned().unwrap_or(Value::Null);
    let (ra, rb) = (row(&d.ka), row(&d.kb));
    let href = mu_href(&d.ka, &d.kb, d.role);
    let rn = if d.role == "BOTTOM" { "ADC" } else { role_fr(d.role) };
    let card = |k: &str, name: &str, r: &Value, side: &Value, wr: f64, cls: &str| -> String {
        let img = app.dd.champ_by_id(k).id;
        // sorts d'invocateur : le build du champion a ce poste (le face-a-face ne les compte pas)
        let sp: String = app.tier.champion(k, "ranked", Some(d.role), &app.dd)
            .and_then(|c| arr(&c["spells"]).first().map(|x| arr(&x["spells"]).iter().map(|y| icon("spell", s(y), 30, s(y).trim_start_matches("Summoner"))).collect()))
            .unwrap_or_default();
        let sp = if sp.is_empty() { sp } else { format!("<span class=\"a-hm-sp\">{sp}</span>") };
        let glob = if r.is_null() {
            String::new()
        } else {
            format!("<li><span>{}</span><b class=\"num\">{}</b>{}</li>", tx("Global", "Overall"), pct(f(&r["wr"])), tier_badge(s(&r["tier"])))
        };
        format!(
            "<div class=\"a-hm-c {cls}\"><img src=\"/api/img/champion/{}.png\" width=\"64\" height=\"64\" alt=\"\" loading=\"lazy\"><div><b>{}</b><small>{}</small><ul>{glob}<li>{}</li></ul></div>{sp}</div>",
            esc(&img),
            esc(name),
            esc(rn),
            format!(
                "<span>{}</span><b class=\"num {}\">{}</b><small class=\"num\">{}</small>",
                tx("Duel", "Matchup"),
                if wr >= 50.0 { "up" } else { "down" },
                pct(wr),
                l!("{} parties", "{} games", int(f(&side["g"]).max(0.0)))
            )
        )
    };
    let bar = format!(
        "<div class=\"a-hm-bar\"><div class=\"a-hm-bl\"><span class=\"num\">{} · {}</span><i>VS</i><span class=\"num\">{} · {}</span></div><div class=\"a-hm-track\" style=\"--hm:{:.1}%\"><span></span></div><small>{}</small></div>",
        pct(wa), esc(&d.na), esc(&d.nb), pct(100.0 - wa), wa,
        l!("{} parties jouées", "{} games played", int(g))
    );
    // phase de lane vue depuis le gagnant du duel
    let ph: Vec<(f64, f64, f64)> = arr(&me["phase"]).iter().map(|p| (f(&p["min"]), f(&p["gold"]), f(&p["lvl"]))).collect();
    let at15 = ph.iter().find(|p| p.0 == 15.0);
    let mut chips = String::new();
    if let Some(p) = at15 {
        chips.push_str(&l!("<li>Or à 15 min : <b class=\"num\">{} PO</b></li>", "<li>Gold at 15 min: <b class=\"num\">{}g</b></li>", signed(p.1)));
        chips.push_str(&l!("<li>Niveau à 15 min : <b class=\"num\">{}</b></li>", "<li>Level at 15 min: <b class=\"num\">{}</b></li>", format!("{}{:.1}", if p.2 > 0.0 { "+" } else { "" }, p.2).replace('.', if crate::i18n::en() { "." } else { "," })));
    }
    chips.push_str(&l!("<li>Avantage : <b>{}</b> ({})</li>", "<li>Edge: <b>{}</b> ({})</li>", esc(&d.na), pct(wa)));
    // courbe : ecart d'or moyen du gagnant, 5 a 25 min
    let chart = if ph.len() >= 3 {
        let (w, h, l, r, tp, bt) = (560.0, 200.0, 28.0, 28.0, 34.0, 26.0);
        let maxg = ph.iter().map(|p| p.1).fold(f64::MIN, f64::max).max(1.0);
        let ming = ph.iter().map(|p| p.1).fold(f64::MAX, f64::min).min(0.0);
        let x = |i: usize| l + (w - l - r) * i as f64 / (ph.len() - 1) as f64;
        let y = |v: f64| tp + (h - tp - bt) * (1.0 - (v - ming) / (maxg - ming).max(1.0));
        let pts: Vec<String> = ph.iter().enumerate().map(|(i, p)| format!("{:.1},{:.1}", x(i), y(p.1))).collect();
        let area = format!("{:.1},{:.1} {} {:.1},{:.1}", x(0), y(ming), pts.join(" "), x(ph.len() - 1), y(ming));
        let dots: String = ph
            .iter()
            .enumerate()
            .map(|(i, p)| format!(
                "<circle cx=\"{:.1}\" cy=\"{:.1}\" r=\"4\"/><text x=\"{:.1}\" y=\"{:.1}\" class=\"v\">{}</text><text x=\"{:.1}\" y=\"{:.1}\" class=\"m\">{} min</text>",
                x(i), y(p.1), x(i), y(p.1) - 10.0, signed(p.1), x(i), h - 6.0, p.0 as i64
            ))
            .collect();
        format!(
            "<figure class=\"a-hm-ch\"><figcaption><b>{}</b><small>{}</small></figcaption><svg viewBox=\"0 0 {w} {h}\" role=\"img\" aria-label=\"{}\"><defs><linearGradient id=\"hmg\" x1=\"0\" y1=\"0\" x2=\"0\" y2=\"1\"><stop offset=\"0\" stop-color=\"#6f8cff\" stop-opacity=\".35\"/><stop offset=\"1\" stop-color=\"#6f8cff\" stop-opacity=\"0\"/></linearGradient></defs><polygon points=\"{area}\" fill=\"url(#hmg)\"/><polyline points=\"{}\" fill=\"none\" stroke=\"#7b93ff\" stroke-width=\"2.5\"/>{dots}</svg></figure>",
            tx("Écart d'or moyen par minute", "Average gold difference by minute"),
            l!("Avance de {} sur {} de 5 à 25 minutes", "{}'s lead over {} from 5 to 25 minutes", esc(&d.na), esc(&d.nb)),
            l!("Écart d'or de {} : {}", "{} gold difference: {}", esc(&d.na), ph.iter().map(|p| format!("{} min {}", p.0 as i64, signed(p.1))).collect::<Vec<_>>().join(", ")),
            pts.join(" ")
        )
    } else {
        String::new()
    };
    // build d'un cote : rune cle, ordre des competences, 4 objets cles
    let build = |k: &str, name: &str, side: &Value| -> String {
        let ks = arr(&side["keys"]);
        let rune = ks.first().map(|x| format!(
            "<div class=\"a-hm-r\"><img src=\"/api/img/rune/{}.png\" width=\"34\" height=\"34\" alt=\"{}\"><span><b>{}</b><small class=\"num\">{}</small></span><span class=\"alts\">{}</span></div>",
            f(&x["id"]) as i64, esc(s(&x["name"])), esc(s(&x["name"])),
            l!("{} des parties · {} de victoires", "{} picked · {} win rate", pct(f(&x["pick"])), pct(f(&x["wr"]))),
            ks.iter().skip(1).take(2).map(|y| format!("<img class=\"alt\" src=\"/api/img/rune/{}.png\" width=\"22\" height=\"22\" alt=\"{}\">", f(&y["id"]) as i64, esc(s(&y["name"])))).collect::<String>()
        )).unwrap_or_default();
        let sk = arr(&side["skills"]).first().map(|x| s(&x["order"]).chars().map(|c| format!("<kbd>{c}</kbd>")).collect::<Vec<_>>().join("<i>›</i>")).unwrap_or_default();
        let its: String = arr(&side["items"]).iter().filter(|x| x["boots"] != true).take(4).map(|x| format!(
            "<li><img src=\"/api/img/item/{}.png\" width=\"40\" height=\"40\" alt=\"{}\"><small class=\"num\">{}</small></li>", f(&x["id"]) as i64, esc(s(&x["name"])), pct(f(&x["pick"]))
        )).collect();
        format!(
            "<div class=\"a-hm-b\"><h4><img src=\"/api/img/champion/{}.png\" width=\"20\" height=\"20\" alt=\"\">{} · {}</h4>{}{}{}</div>",
            esc(&app.dd.champ_by_id(k).id), esc(name), esc(rn),
            if rune.is_empty() { String::new() } else { format!("<h5>{}</h5>{rune}", tx("Rune principale", "Keystone")) },
            if sk.is_empty() { String::new() } else { format!("<h5>{}</h5><div class=\"a-hm-sk\">{sk}</div>", tx("Compétences", "Skills")) },
            if its.is_empty() { String::new() } else { format!("<h5>{}</h5><ul class=\"a-hm-it\">{its}</ul>", tx("Objets clés", "Core items")) }
        )
    };
    let builds = format!("{}{}", build(&d.ka, &d.na, me), build(&d.kb, &d.nb, him));
    // liste des champions pour la comparaison : nom affiche -> cle et poste principal (le plus joue)
    let mut main: Vec<(String, String, String, f64)> = vec![];
    for c in arr(&t["champs"]) {
        let (k, n, r, g) = (s(&c["key"]), s(&c["name"]), s(&c["role"]), f(&c["g"]));
        match main.iter_mut().find(|x| x.0 == k) {
            Some(x) if g > x.3 => { x.2 = r.to_string(); x.3 = g; }
            Some(_) => {}
            None => main.push((k.to_string(), n.to_string(), r.to_string(), g)),
        }
    }
    main.sort_by(|a, b| a.1.cmp(&b.1));
    let options: String = main.iter().map(|x| format!("<option value=\"{}\"></option>", esc(&x.1))).collect();
    let champs_json = esc(&serde_json::to_string(&main.iter().map(|x| (x.1.to_lowercase(), (x.0.to_lowercase(), role_slug(&x.2), x.0.clone()))).collect::<std::collections::BTreeMap<_, _>>()).unwrap_or_default());
    // duels les plus joues de chaque poste
    let pop: String = ROLES
        .iter()
        .filter_map(|(r, rn)| dl.iter().filter(|x| x.role == *r).max_by(|a, b| a.g.total_cmp(&b.g)).map(|x| (x, r, rn)))
        .map(|(x, r, rn)| format!(
            "<li><span class=\"a-hm-role\">{}{}</span><a href=\"{}\">{} vs {}</a><span class=\"num\">{}</span></li>",
            role_svg(r), esc(if *r == "BOTTOM" { "ADC" } else { rn }), mu_href(&x.ka, &x.kb, x.role), esc(&x.na), esc(&x.nb), pct(x.wr)
        ))
        .collect();
    format!(
        "<section class=\"a-hm\" aria-labelledby=\"hm-t\"><header class=\"a-hm-h\"><h2 id=\"hm-t\"><a href=\"{href}\">{} vs {}</a></h2><span>{} · {}</span></header>\
<div class=\"a-hm-duel\">{}{bar}{}</div><ul class=\"a-hm-chips\">{chips}</ul>\
<div class=\"a-hm-grid\"><div><h3>{}</h3>{chart}</div><div><h3>{}</h3><div class=\"a-hm-bs\">{builds}</div></div></div>\
<div class=\"a-hm-grid a-hm-foot\"><div><h3>{}</h3><form class=\"a-hm-cmp\" action=\"/matchups\" method=\"get\" data-champs=\"{champs_json}\"><label><span class=\"sr-only\">{}</span><input id=\"hm-a\" name=\"a\" list=\"hm-list\" autocomplete=\"off\" placeholder=\"{}\"></label><i>vs</i><label><span class=\"sr-only\">{}</span><input id=\"hm-b\" name=\"b\" list=\"hm-list\" autocomplete=\"off\" placeholder=\"{}\"></label><button type=\"submit\">{}</button><datalist id=\"hm-list\">{options}</datalist><p class=\"a-hm-err\" hidden></p></form></div><div><h3>{}</h3><ul class=\"a-hm-pop\">{pop}</ul></div></div></section>",
        esc(&d.na), esc(&d.nb), esc(rn), l!("Patch {}", "Patch {}", pn(&m["patch"])),
        card(&d.ka, &d.na, &ra, me, wa, "l"),
        card(&d.kb, &d.nb, &rb, him, 100.0 - wa, "r"),
        tx("Évolution du duel : or et niveau", "How the matchup unfolds: gold and level"),
        tx("Builds recommandés dans ce duel", "Recommended builds in this matchup"),
        tx("Comparer deux autres champions", "Compare two other champions"),
        tx("Champion", "Champion"), tx("Champion", "Champion"), tx("Adversaire", "Opponent"), tx("Adversaire", "Opponent"), tx("Comparer", "Compare"),
        tx("Duels les plus joués par poste", "Most played matchups by role")
    )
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
            let wr = f(&app.tier.pair_at(&x.a, &x.b, Some(x.role), Some(crate::tier::WINDOW), None)["wr"]);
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
        let m = app.tier.matchup2_at(&d.ka, &d.kb, Some(d.role), Some(crate::tier::WINDOW), None, &app.dd);
        arr(&m["me"]["phase"]).iter().find(|x| f(&x["min"]) as i64 == 10).map(|x| f(&x["gold"]))
    };
    l.sort_by(|a, b| b.g.partial_cmp(&a.g).unwrap());
    let mut b = picker(&t);

    // les duels a connaitre : deux classements de 10 lignes cote a cote (refonte-pages.css .rf-rk), le n°1 sur son splash
    let pics = |d: &Duel, px: u32| {
        let (ia, ib) = (app.dd.champ_by_id(&d.ka).id, app.dd.champ_by_id(&d.kb).id);
        format!("<span class=\"rf-mp\">{}{}</span>", icon("champion", &ia, px, ""), icon("champion", &ib, px, ""))
    };
    let row = |d: &Duel, sub: String| RkRow { icons: pics(d, 28), name: link(d), sub, bar: None, val: pct(d.wr), art: rf_splash(&app.dd.champ_by_id(&d.ka).id) };
    let played: Vec<&Duel> = l.iter().take(10).collect();
    let rows_p: Vec<RkRow> = played
        .iter()
        .map(|d| {
            let gold = gold10(d).map(|x| l!(" · or à 10 min {} pour {}", " · gold at 10 min {} for {}", signed(x), esc(&d.na))).unwrap_or_default();
            row(d, format!("{} · {}{gold}", role_fr(d.role), l!("{} parties", "{} games", int(d.g))))
        })
        .collect();
    let mut skew: Vec<&Duel> = l.iter().collect();
    skew.sort_by(|a, b| b.wr.partial_cmp(&a.wr).unwrap());
    skew.truncate(10);
    let rows_s: Vec<RkRow> = skew.iter().map(|d| row(d, format!("{} · {}", role_fr(d.role), l!("{} parties", "{} games", int(d.g))))).collect();
    let pair = rk_pair((mu_h_played(), tx("victoires du premier", "first champion's win rate"), rows_p, ""), (mu_h_skew(), tx("victoires du gagnant", "winner's win rate"), rows_s, ""), 10);
    if !pair.is_empty() {
        b.push_str(&format!("<h2>{}</h2><p class=\"rf-lead\">{}</p>{pair}", mu_h_know(), mu_t_know()));
    }

    let rows: Vec<String> = ROLES
        .iter()
        .map(|(r, rn)| {
            // tous les duels indexes, en colonnes regulieres (certains n'avaient aucun autre lien entrant) : 12 visibles, le
            // reste replie
            let x: Vec<String> = l.iter().filter(|d| d.role == *r).map(|d| format!("<li style=\"margin:0;padding:2px 0;break-inside:avoid\">{}</li>", link(d))).collect();
            let ul = |v: &[String]| format!("<ul style=\"columns:9.5rem;margin:0;padding:0;list-style:none;max-width:none\">{}</ul>", v.concat());
            let (a, z) = x.split_at(x.len().min(12));
            let more = if z.is_empty() { String::new() } else { format!("<details><summary>{}</summary>{}</details>", l!("{} autres matchups", "{} more matchups", z.len()), ul(z)) };
            format!("<tr><th scope=\"row\"><a href=\"/tierlist/ranked/{r}\">{rn}</a></th><td class=\"a-links\" style=\"width:100%\">{}{more}</td></tr>", ul(a))
        })
        .collect();
    b.push_str(&panel("h2", "postes", mu_h_role(), "", &tbl_rows(mu_h_role(), &[(tx("Poste", "Role"), ""), (mu_h_played(), "")], &rows, " a-roles-mu"), ""));
    b.push_str(&format!("<h2>{}</h2>{}", mu_h_read(), mu_read()));
    let top: Vec<String> = played.iter().take(3).map(|d| l!("{} ({} pour {} sur {} parties)", "{} ({} for {} over {} games)", link(d), pct(d.wr), esc(&d.na), int(d.g))).collect();
    let mut m = Meta::new("/matchups", mu_title(), mu_desc(l.len(), games));
    m.h1 = mu_h1().into();
    m.answer = mu_answer(&top);
    m.fresh = fresh_ranked(&t["scope"], games);
    m.crumbs = vec![("Matchups".into(), "/matchups".into())];
    m.updated = stamp(&app);
    let mut kp = vec![(String::new(), tx("Parties analysées", "Games analysed").to_string(), int(games))];
    if let Some(d) = played.first() {
        kp.push((String::new(), tx("Duel le plus joué", "Most played matchup").into(), format!("{} <small>{}</small>", l!("{} contre {}", "{} vs {}", esc(&d.na), esc(&d.nb)), l!("{} parties", "{} games", int(d.g)))));
    }
    if let Some(d) = skew.first() {
        kp.push((String::new(), tx("Plus gros écart", "Biggest gap").into(), format!("{} <small>{}</small>", l!("{} contre {}", "{} vs {}", esc(&d.na), esc(&d.nb)), pct(d.wr))));
    }
    kp.push((String::new(), tx("Écarts mesurés", "Gaps measured").into(), tx("à 5, 10, 15, 20 et 25 min", "at 5, 10, 15, 20 and 25 min").into()));
    m.tiles = rf_kpi(&kp);
    m.amb = rf_splash(&played.first().map(|d| app.dd.champ_by_id(&d.ka).id).unwrap_or_else(|| "Ahri".into()));
    m.hero = true;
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
            assert_eq!(pros_h_league("LCK", "LoL Champions Korea", "Corée"), "LCK: LoL Champions Korea (Korea)");
            assert!(!home_free().contains('é') && !mu_read().contains('é') && mu_read().contains("Below 250 games"));
        });
        // francais inchange
        assert_eq!(et(&["Pyke".into(), "Yasuo".into()]), "Pyke et Yasuo");
        assert_eq!(de("Ahri"), "d'Ahri");
        assert_eq!(pros_h_league("LCK", "LoL Champions Korea", "Corée"), "LCK : LoL Champions Korea (Corée)");
    }
}
