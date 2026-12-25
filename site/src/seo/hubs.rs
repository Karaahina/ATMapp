//! Accueil, /ladder, /studio, /pros, /matchups (hub)

use super::*;
use std::time::Duration;
// `t` est souvent une variable locale (la tier list) dans les pages : alias du texte traduit
use crate::i18n::t as tx;

/// parties minimales pour qu'un duel soit liste dans le hub (meme seuil que l'indexation des pages matchup)

/// « de Jhin », « d'Ezreal » (anglais : le nom seul, « Ezreal counters »)
pub(super) fn de(name: &str) -> String {
    if crate::i18n::en() {
        return name.to_string();
    }
    // pas de Y : « de Yuumi », « de Yasuo » (consonne a l'oral)
    if name.starts_with(['A', 'E', 'I', 'O', 'U', 'É', 'Â']) { format!("d'{name}") } else { format!("de {name}") }
}
pub(super) fn signed(x: f64) -> String {
    format!("{}{}", if x > 0.0 { "+" } else { "" }, int(x))
}
/// /matchup/{a}-vs-{b}/{poste} : cles en minuscules, ordre alphabetique
pub(super) fn mu_href(ka: &str, kb: &str, role: &str) -> String {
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
pub(super) struct Heads {
    pub(super) games: f64,
    /// le ou les plus bannis (egalite au dixieme affiche), lien vers leur page
    pub(super) banned: Vec<String>,
    pub(super) ban_r: f64,
    /// champions les plus joues, tous postes classes confondus : (cle, nom, parties, victoires en %)
    pub(super) played: Vec<(String, String, f64, f64)>,
}
pub(super) fn heads(t: &Value) -> Heads {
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
pub(super) fn ban_sentence(h: &Heads) -> String {
    match h.banned.len() {
        0 => String::new(),
        1 => l!("Champion le plus banni : {}, retiré de {} des parties où les bans sont comptés.", "Most banned champion: {}, removed from {} of games where bans are counted.", h.banned[0], pct(h.ban_r)),
        _ => l!("Champions les plus bannis : {}, à égalité, retirés chacun de {} des parties où les bans sont comptés.", "Most banned champions: {}, tied, each removed from {} of games where bans are counted.", et(&h.banned), pct(h.ban_r)),
    }
}
/// « Ezreal est le champion le plus joué, tous postes confondus : 139 687 parties, soit 19,5 % des parties. »
pub(super) fn played_sentence(h: &Heads) -> String {
    h.played.first().map(|(k, n, g, _)| l!("{} est le champion le plus joué, tous postes confondus : {} parties, soit {} des parties.", "{} is the most played champion across all roles: {} games, or {} of all games.", champ_a(k, n), int(*g), pct(g * 100.0 / h.games.max(1.0)))).unwrap_or_default()
}
pub(super) fn champ_rows(app: &App) -> (std::sync::Arc<Value>, f64) {
    let t = app.tier.tierlist("ranked", None, &app.dd);
    let g = f(&t["matches"]);
    (t, g)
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
    let games = |x: f64| l!("{} parties", "{} games", int(x));
    // une ligne : part de victoires sur une barre de 0 a 100 %, repere a 50 %
    let row = |l: &str, w: f64, x: f64| {
        let wr = w * 100.0 / x;
        format!("<li><span>{l}</span><i class=\"{0}\" aria-hidden=\"true\"><u style=\"width:{wr:.1}%\"></u></i><b class=\"num {0}\">{1}</b><small class=\"num\">{2}</small></li>", wr_class(wr, x), pct(wr), games(x))
    };
    let mut rows: String = [t("Équipe du côté bleu", "Blue side team"), t("Équipe du côté rouge", "Red side team")].iter().zip(side).map(|(l, w)| row(l, f(w), n)).collect();
    for (k, fr, en) in STUDIO_FIRST {
        let x = &g["first"][k];
        if f(&x["g"]) > 0.0 {
            rows.push_str(&row(t(fr, en), f(&x["w"]), f(&x["g"])));
        }
    }
    let games_h = tx("Parties", "Games");
    let dur: Vec<f64> = arr(&g["dur"]).iter().map(f).collect();
    let (lo, hi) = (dur.iter().position(|x| *x > 0.0).unwrap_or(0), dur.iter().rposition(|x| *x > 0.0).unwrap_or(0));
    let mx = dur.iter().cloned().fold(0.0, f64::max).max(1.0);
    let lab = |i: usize| if i >= 12 { t("60 min et plus", "60+ min").to_string() } else { l!("{} à {} min", "{} to {} min", i * 5, i * 5 + 5) };
    let med = median_min(&dur);
    let bars: String = (lo..=hi)
        .map(|i| {
            format!(
                "<li style=\"--v:{:.1}\"{}><span class=\"num\">{}</span><i></i><small>{}</small></li>",
                dur[i] * 100.0 / mx,
                if (med / 5.0) as usize == i { " class=\"on\"" } else { "" },
                pct(dur[i] * 100.0 / n),
                if i >= 12 { "60+".to_string() } else { (i * 5).to_string() }
            )
        })
        .collect();
    let trs: Vec<String> = (lo..=hi).map(|i| format!("<tr><th scope=\"row\">{}</th><td class=\"n\">{}</td>{}</tr>", lab(i), pct(dur[i] * 100.0 / n), games_td(dur[i], ""))).collect();
    let chart = l!(
        "<ol class=\"ps-h\" aria-label=\"Répartition des parties par durée, médiane {} minutes\">{bars}</ol><details><summary>Voir les chiffres</summary>{}</details>",
        "<ol class=\"ps-h\" aria-label=\"Games by length, median {} minutes\">{bars}</ol><details><summary>Show the numbers</summary>{}</details>",
        med.round(),
        tbl_rows(studio_h_dur(), &[(t("Durée", "Length"), ""), (t("Part", "Share"), " class=\"n\""), (games_h, " class=\"n\"")], &trs, "")
    );
    format!(
        "<section class=\"band ps-g\" style=\"--h:306\"><div><h2 id=\"cotes\">{}</h2><p>{}</p><ol class=\"ps-o\">{rows}</ol></div><div><h2 id=\"duree\">{}</h2><p>{}</p>{chart}</div></section>",
        studio_h_side(),
        l!("{} parties classées", "{} ranked games", int(n)),
        studio_h_dur(),
        l!("médiane {} min · {} parties classées, par tranche de 5 minutes", "median {} min · {} ranked games, in 5-minute buckets", med.round(), int(n))
    )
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
    t("Les duels <em>à connaître</em>", "Matchups <em>to know</em>")
}
fn mu_t_know() -> String {
    l!(
        "Seuls les duels à plus de {} parties sur les deux derniers patchs sont classés. Le champion à gauche gagne.",
        "Only matchups with over {} games over the last two patches are ranked. The champion on the left wins.",
        int(super::matchup::MU_MIN)
    )
}
fn mu_h_role() -> &'static str {
    t("Matchups <em>par poste</em>", "Matchups <em>by role</em>")
}
fn mu_h_pick() -> &'static str {
    t("Choisir <em>deux champions</em>", "Pick <em>two champions</em>")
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
    t("Comment lire <em>un matchup</em>", "How to read <em>a matchup</em>")
}
fn mu_read() -> String {
    l!(
        "<p>Le taux de victoire d'un duel compte les parties où les deux champions étaient face à face dans la même voie. L'écart d'or à 10 minutes dit qui sort de la phase de lane devant : un écart positif avec un taux de victoire bas veut dire que le champion gagne la lane mais perd la partie.</p><p>Plus un duel compte de parties, plus son taux est fiable. Sur 250 parties, la marge d'erreur est d'environ 6 points ; sur 1\u{202f}000, d'environ 3 points ; sur 5\u{202f}000, d'environ 1,4 point. Un winrate de 52 % sur 1\u{202f}000 parties reste donc compatible avec un duel équilibré ; sur 5\u{202f}000, c'est un vrai avantage. Chaque page de duel écrit sa propre marge.</p><p>Sous {} parties sur les deux derniers patchs, le taux d'un duel varie trop d'un jour à l'autre : ces duels restent consultables mais ne sont pas listés ici.</p>",
        "<p>A matchup's win rate counts the games where both champions faced each other in the same lane. The gold difference at 10 minutes tells you who comes out of laning phase ahead: a positive gap with a low win rate means the champion wins lane but loses the game.</p><p>The more games a matchup has, the more reliable its win rate. At 250 games the margin of error is about 6 points; at 1,000 about 3 points; at 5,000 about 1.4 points. So 52% over 1,000 games still fits an even matchup, while 52% over 5,000 is a real edge. Each matchup page states its own margin.</p><p>Below {} games over the last two patches, a matchup's win rate swings too much from one day to the next: those matchups can still be viewed but aren't listed here.</p>",
        int(super::matchup::MU_MIN)
    )
}
// ---------------------------------------------------------------- pages

/// Derniere lecture reussie du haut du classement EUW, avec sa date. Gardee sur le disque : la cle Riot de
/// developpement expire toutes les 24 h, et sans elle /ladder et l'accueil restaient vides.
#[derive(Clone, serde::Serialize, serde::Deserialize)]
pub(super) struct Lad {
    pub(super) top: Vec<Value>,
    pub(super) cut: i64,
    pub(super) gcut: i64,
    pub(super) nc: usize,
    pub(super) ng: usize,
    pub(super) at: i64,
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
        l.top.truncate(8);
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
pub(super) async fn home_ladder(app: &Arc<App>) -> (Option<Lad>, bool) {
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
/// champions les plus joues d'un joueur, seulement si son profil est deja dans notre cache (sinon rien)
/// (id, parties, victoires) des trois champions les plus joues sur ses dernieres parties classees
pub(super) fn cached_mains(app: &App, name: &str, tag: &str) -> Vec<(String, i64, i64)> {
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

/// grands chiffres d'une page, poses sur le fond sans cadre (r-patch-players.css .fx) : (icone ou vide, libelle, valeur en HTML)
pub(crate) fn facts(t: &[(String, String, String)]) -> String {
    let li: String = t.iter().map(|(ic, l, v)| format!("<li>{ic}<span>{l}</span><b class=\"num\">{v}</b></li>")).collect();
    format!("<ul class=\"fx\">{li}</ul>")
}

/// sans lecture Riot : les joueurs Challenger vus dans les videos de replay, par serveur (meme bloc que l'accueil)
fn ladder_replays(app: &App) -> String {
    let regs: Vec<_> = [("euw1", "EUW"), ("kr", "KR"), ("na1", "NA")].iter().map(|(r, n)| (*r, *n, super::home::from_replays(app, r))).filter(|x| x.2.len() >= 5).collect();
    if regs.is_empty() {
        return String::new();
    }
    let tabs: String = regs.iter().enumerate().map(|(i, (r, n, _))| format!("<a href=\"/ladder/{r}/solo\" data-reg=\"{r}\"{}>{}<span>{n}</span></a>", if i == 0 { " aria-current=\"true\"" } else { "" }, flag_svg(r))).collect();
    let bodies: String = regs.iter().enumerate().map(|(i, (r, _, l))| format!("<div class=\"hb-p\" data-reg-p=\"{r}\"{}>{}</div>", if i == 0 { "" } else { " hidden" }, super::home::podium(app, l))).collect();
    format!(
        "<section class=\"a-panel hb ld\" aria-labelledby=\"ld-t\"><header class=\"hb-h\"><h2 id=\"ld-t\">{}</h2><nav class=\"a-seg\" aria-label=\"{}\" data-home-regs>{tabs}</nav><p class=\"hb-s\">{} <a href=\"#serveurs\">{}</a></p></header>{bodies}</section>",
        tx("Joueurs Challenger\u{a0}: <em>vus en replay</em>", "Challenger players: <em>seen in replays</em>"),
        tx("Serveur", "Server"),
        tx("LP lus dans leur dernière vidéo, sur 14 jours.", "LP from their latest video, last 14 days."),
        tx("Classement en direct par serveur, plus bas", "Live ladder by server, below")
    )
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
            let mut l = super::home::from_riot(&app, top, true, 10);
            for p in &mut l {
                p.href = Some(format!("/p/euw1/{}/{}", urlencoding::encode(&p.name), urlencoding::encode(&p.tag)));
            }
            // bandeau : le champion le plus joue du n°1, s'il est connu
            if let Some((c, ..)) = l.first().and_then(|p| p.mains.first()) {
                art = c.clone();
            }
            tiles = facts(&[
                (String::new(), tx("Seuil Challenger", "Challenger cutoff").into(), format!("{} LP", int(*cut as f64))),
                (String::new(), tx("Seuil Grand Maître", "Grandmaster cutoff").into(), format!("{} LP", int(*gcut as f64))),
                (String::new(), tx("Places Challenger", "Challenger spots").into(), int(*nc as f64)),
                (String::new(), tx("Places Grand Maître", "Grandmaster spots").into(), int(*ng as f64)),
            ]);
            b.push_str(&format!("<section class=\"a-panel hb ld\" aria-labelledby=\"ld-t\"><header class=\"hb-h\"><h2 id=\"ld-t\">{}</h2></header><div class=\"hb-p\">{}</div></section>", ladder_h_top(), super::home::podium(&app, &l)));
            // paliers : embleme, LP du dernier joueur, nombre de joueurs
            let step = |t: &str, name: &str, players: String, lp: f64| {
                let players = if players.is_empty() { players } else { format!("<small>{} <span class=\"num\">{players}</span></small>", tx("Joueurs", "Players")) };
                format!("<li class=\"{}\"><img src=\"/ranks/{t}.png\" width=\"96\" height=\"96\" alt=\"\" loading=\"lazy\"><div><b>{name}</b><span class=\"num\">{} LP</span><small>{}</small>{players}</div></li>", t.to_lowercase(), int(lp), tx("LP minimum", "Minimum LP"))
            };
            b.push_str(&format!(
                "<section class=\"band\" style=\"--h:350\"><header class=\"band-h\"><h2>{}</h2><div>{}</div></header><ol class=\"ld-cut\">{}{}{}</ol></section>",
                ladder_h_cut(),
                ladder_t_cut(),
                step("MASTER", "Master", String::new(), 0.0),
                step("GRANDMASTER", tx("Grand Maître", "Grandmaster"), int(*ng as f64), *gcut as f64),
                step("CHALLENGER", "Challenger", int(*nc as f64), *cut as f64)
            ));
        }
        _ => {
            answer = ladder_answer_nodata().into();
            desc = ladder_desc(None);
            b.push_str(&ladder_replays(&app));
        }
    }
    // serveurs : 5 par rangee (15 serveurs), drapeau, code et nom, les deux files
    let srv: String = REGIONS
        .iter()
        .map(|(k, fr, en)| {
            let n = tx(fr, en);
            let (name, code) = n.rsplit_once(" (").map(|(a, z)| (a, z.trim_end_matches(')'))).unwrap_or((n, ""));
            format!("<li>{}<b title=\"{}\">{}</b><small>{}</small><a href=\"/ladder/{k}/solo\">Solo/Duo</a><a href=\"/ladder/{k}/flex\">Flex</a></li>", flag_svg(k), esc(n), esc(code), esc(name))
        })
        .collect();
    b.push_str(&format!("<section class=\"band\" style=\"--h:312\"><h2 id=\"serveurs\">{}</h2><ul class=\"ld-srv\">{srv}</ul></section>", ladder_h_reg()));
    b.push_str(&format!("<section class=\"band tone-white tx2\" style=\"--h:308\"><div><h2>{}</h2>{}</div><div>{}</div></section>", ladder_h_how(), ladder_how(), ladder_pros()));
    let mut m = Meta::new("/ladder", ladder_title(), desc);
    m.h1 = ladder_h1().into();
    m.answer = answer;
    m.fresh = d.as_ref().map(|l| l!("Classement lu le {}.", "Ladder read on {}.", date_fr(l.at))).unwrap_or_default();
    m.crumbs = vec![(tx("Classement", "Ladder").into(), "/ladder".into())];
    m.amb = rf_splash(&app.dd.champ_by_id(&art).id);
    m.hue = Some(312);
    m.hero = true;
    m.tiles = tiles;
    // choix du serveur et de la file : la grille des serveurs plus bas, Flex en un clic
    m.aside = format!(
        "<nav class=\"ld-nav\" aria-label=\"{}\"><a class=\"a-opt\" href=\"#serveurs\">{}</a><span class=\"a-seg\"><a href=\"/ladder\" aria-current=\"page\">Solo/Duo</a><a href=\"/ladder/euw1/flex\">Flex</a></span></nav>",
        tx("Serveur et file", "Server and queue"),
        tx("Tous les serveurs", "All servers")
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
/// classement de /studio (r-patch-players.css .ps) : rang, icone, nom et detail, valeur, barre sous la ligne ; le premier
/// sur son splash quand `art` est rempli. `cls` : up (vert), dn (rouge) ou vide
fn ps(title: &str, col: &str, rows: &[RkRow], cls: &str) -> String {
    let li: String = rows
        .iter()
        .enumerate()
        .map(|(i, r)| {
            let art = if i == 0 && !r.art.is_empty() { format!("<img class=\"ps-i\" src=\"{}\" width=\"1215\" height=\"717\" alt=\"\" loading=\"lazy\">", r.art) } else { String::new() };
            let bar = r.bar.map(|x| format!("<i style=\"width:{:.0}%\" aria-hidden=\"true\"></i>", x * 100.0)).unwrap_or_default();
            format!("<li{}>{art}<span class=\"ps-k num\">{}</span>{}<span class=\"ps-n\"><b>{}</b><small>{}</small></span><b class=\"ps-v num\">{}</b>{bar}</li>", if art.is_empty() { "" } else { " class=\"ps-1\"" }, i + 1, r.icons, r.name, r.sub, r.val)
        })
        .collect();
    format!("<section class=\"ps {cls}\"><h3>{title} <small>{col}</small></h3><ol>{li}</ol></section>")
}
/// deux classements cote a cote, coupes au meme nombre de lignes
fn ps_pair(a: (&str, &str, Vec<RkRow>, &str), b: (&str, &str, Vec<RkRow>, &str), max: usize) -> String {
    let n = a.2.len().min(b.2.len()).min(max);
    if n == 0 {
        return String::new();
    }
    format!("<div class=\"ps-2\">{}{}</div>", ps(a.0, a.1, &a.2[..n], a.3), ps(b.0, b.1, &b.2[..n], b.3))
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
    let wr_b = |wr: f64, g: f64| format!("<span class=\"{}\">{}</span>", wr_class(wr, g), pct(wr));
    // winrates : barre = ecart avec 50 %, pleine pour le plus grand ecart des deux listes
    let gap = ["best", "worst"].iter().flat_map(|k| arr(&d[*k]).iter().take(5)).map(|x| (f(&x["wr"]) - 50.0).abs()).fold(0.1, f64::max);
    let wr_rows = |k: &str| {
        arr(&d[k])
            .iter()
            .map(|x| {
                let c = app.dd.champ_by_id(s(&x["id"]));
                RkRow { icons: rf_ci(&c.id, 44), name: champ_a(s(&x["id"]), &c.name), sub: games_txt(f(&x["g"])), bar: Some((f(&x["wr"]) - 50.0).abs() / gap), val: wr_b(f(&x["wr"]), f(&x["g"])), art: rf_splash(&c.id) }
            })
            .collect::<Vec<_>>()
    };
    let mut b = String::new();
    let wr_h = tx("winrate", "win rate");
    let pair = ps_pair((tx("Meilleurs winrates", "Best win rates"), wr_h, wr_rows("best"), "up"), (tx("Pires winrates", "Worst win rates"), wr_h, wr_rows("worst"), "dn"), 5);
    if !pair.is_empty() {
        b.push_str(&format!(
            "<header class=\"band-h ps-t\"><h2 id=\"winrates\">{}</h2><p>{}</p></header>{pair}",
            tx("Winrates : les 5 meilleurs et les 5 pires", "Win rates: the top 5 and the bottom 5"),
            tx("Seuls les champions joués dans au moins 150 parties comptent.", "Only champions played in at least 150 games count.")
        ));
    }
    // presence : une colonne par champion, son image d'ecran de chargement a la hauteur de son taux
    let col = |title: &str, sub: &str, v: Vec<(String, f64, f64)>| {
        let mx = v.iter().map(|x| x.2).fold(0.01, f64::max);
        let li: String = v
            .iter()
            .map(|(id, g, p)| {
                let c = app.dd.champ_by_id(id);
                format!("<li style=\"--v:{:.1}\"><b class=\"num\">{}</b><a href=\"/champion/{}\"><img src=\"/api/loading/{}\" width=\"308\" height=\"560\" alt=\"\" loading=\"lazy\"><span>{}</span></a><small class=\"num\">{}</small></li>", p * 100.0 / mx, pct(*p), esc(id), esc(&c.id), esc(&c.name), games_txt(*g))
            })
            .collect();
        format!("<section><h3>{title} <small>{sub}</small></h3><ol class=\"ps-c\">{li}</ol></section>")
    };
    let played: Vec<_> = hd.played.iter().take(5).map(|(k, _, g, _)| (k.clone(), *g, g * 100.0 / games.max(1.0))).collect();
    let banned: Vec<_> = arr(&d["banned"]).iter().take(5).map(|x| (s(&x["id"]).to_string(), f(&x["g"]), f(&x["pr"]))).collect();
    if played.len() == 5 && banned.len() == 5 {
        b.push_str(&format!(
            "<section class=\"band\" style=\"--h:340\"><header class=\"band-h\"><h2 id=\"presence\">{}</h2><p>{}</p></header><div class=\"ps-2\">{}{}</div></section>",
            tx("Présence : les plus joués et les plus bannis", "Presence: most played and most banned"),
            tx("Présence : part des parties où le champion est joué. Bans : part des parties où il est banni.", "Presence: share of games where the champion is played. Bans: share of games where it's banned."),
            col(tx("Les plus joués", "Most played"), tx("présence", "presence"), played),
            col(tx("Les plus bannis", "Most banned"), tx("taux de ban", "ban rate"), banned)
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
                icons: rf_ci(s(&c["champ"]), 44),
                name: format!("<a href=\"/champion/{}\">{}</a> <small>{}</small>", esc(s(&c["key"])), esc(s(&c["name"])), role_fr(s(&c["role"]))),
                sub: format!("{} · {}", pct(f(&c["wr"])), games_txt(f(&c["g"]))),
                bar: None,
                val: format!("<span class=\"{}\">{}{}</span>", if dw > 0.0 { "up" } else { "dn" }, if dw > 0.0 { "+" } else { "" }, l!("{} pt", "{} pt", nf1(dw))),
                art: String::new(),
            }
        };
        let pair = ps_pair((studio_h_up(), tx("écart", "change"), up.iter().map(mrow).collect(), "up"), (studio_h_down(), tx("écart", "change"), down.iter().map(mrow).collect(), "dn"), 5);
        b.push_str(&format!("<section class=\"band\" style=\"--h:312\"><header class=\"band-h\"><h2 id=\"hausses\">{}</h2><p>{}</p></header>{pair}</section>", tx("Hausses et baisses de winrate", "Win rate gains and drops"), studio_t_moves()));
    }
    // runes et sorts, objets et ordres de competences : deux paires, meme nombre de lignes dans chaque paire
    let ic = |kind: &str, id: &str| icon(kind, id, 40, "");
    let bar_of = |k: &str| arr(&d[k]).iter().map(|x| f(&x["pr"])).fold(0.0, f64::max).max(0.01);
    let brow = |icons: String, name: String, x: &Value, mx: f64| RkRow { icons, name, sub: l!("{} de victoires", "{} win rate", wr_b(f(&x["wr"]), 1000.0)), bar: Some(f(&x["pr"]) / mx), val: pct(f(&x["pr"])), art: String::new() };
    let (rm, sm, im, km) = (bar_of("keystones"), bar_of("spells"), bar_of("items"), bar_of("skills"));
    let runes: Vec<RkRow> = arr(&d["keystones"]).iter().filter_map(|x| Some(brow(ic("rune", s(&x["id"])), esc(&app.dd.rune(s(&x["id"]).parse().ok()?)?.name), x, rm))).collect();
    let spells: Vec<RkRow> = arr(&d["spells"])
        .iter()
        .filter_map(|x| {
            let ids: Vec<&str> = s(&x["id"]).split('-').collect();
            let n: Vec<&str> = ids.iter().map(|y| spell_fr(y)).collect();
            let icons: String = ids.iter().map(|y| ic("spell", &app.dd.spell(y.parse().unwrap_or(0)))).collect();
            (!n.iter().any(|y| y.is_empty())).then(|| brow(format!("<span class=\"ps-sp\">{icons}</span>"), n.join(" + "), x, sm))
        })
        .collect();
    let items: Vec<RkRow> = arr(&d["items"]).iter().filter_map(|x| Some(brow(ic("item", s(&x["id"])), esc(&app.dd.item(s(&x["id"]).parse().ok()?)?.name), x, im))).collect();
    let skills: Vec<RkRow> = arr(&d["skills"]).iter().map(|x| brow(String::new(), format!("<span class=\"mx-k\">{}</span>", s(&x["id"]).chars().map(|c| format!("<kbd>{c}</kbd>")).collect::<Vec<_>>().join("<i>›</i>")), x, km)).collect();
    let pick = tx("choisi", "picked");
    let p1 = ps_pair((studio_h_runes(), pick, runes, ""), (studio_h_spells(), pick, spells, ""), 6);
    let p2 = ps_pair((studio_h_items(), tx("construit", "built"), items, ""), (studio_h_skills(), pick, skills, ""), 6);
    if !(p1.is_empty() && p2.is_empty()) {
        b.push_str(&format!(
            "<section class=\"band\" style=\"--h:328\"><header class=\"band-h\"><h2 id=\"build\">{}</h2><p>{}</p></header>{p1}{p2}</section>",
            tx("Runes, sorts, objets et ordres de compétences", "Runes, spells, items and skill orders"),
            tx("Part des parties où chaque choix est pris, et le winrate de ces parties.", "Share of games where each choice is taken, and the win rate of those games.")
        ));
    }
    b.push_str(&global_panels(&d["global"]));
    b.push_str(&format!("<section class=\"band tone-white pn-how\" style=\"--h:308\"><h2>{}</h2><div>{}</div></section>", studio_h_read(), studio_read()));
    let sc = scope_in(&t["scope"]);
    let (best, worst) = (first("best"), first("worst"));
    // chiffres de tete : parties, meilleur et pire winrate, plus joue, plus banni
    let tile = |x: &Value, k: &str, cls: &str| {
        let c = app.dd.champ_by_id(s(&x["id"]));
        (rf_ci(&c.id, 44), format!("<span class=\"{cls}\">{}</span> <small>{}</small>", pct(f(&x[k])), esc(&c.name)))
    };
    let mut kp = vec![(String::new(), tx("Parties analysées", "Games analysed").to_string(), int(games))];
    if !best.is_null() {
        let (i, v) = tile(&best, "wr", "up");
        kp.push((i, tx("Meilleur winrate", "Best win rate").into(), v));
        let (i, v) = tile(&worst, "wr", "dn");
        kp.push((i, tx("Pire winrate", "Worst win rate").into(), v));
    }
    if let Some((k, n, g, _)) = hd.played.first() {
        kp.push((rf_ci(&app.dd.champ_by_id(k).id, 44), tx("Plus joué", "Most played").into(), format!("{} <small>{}</small>", pct(g * 100.0 / games.max(1.0)), esc(n))));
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
    m.hue = Some(312);
    m.hero = true;
    m.tiles = facts(&kp);
    m.body = b;
    render(&app, &h, m)
}

pub async fn pros(State(app): St, h: HeaderMap) -> Response {
    let year = 1970 + (std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0) / 31_556_952) as i32;
    // la derniere liste gardee sort tout de suite ; plus vieille que 24 h, elle est relue en arriere-plan. Attendre
    // Leaguepedia ici (souvent plus de 30 s) laissait la page sans aucune equipe des que la liste avait un jour.
    let d = if app.riot.demo {
        Value::Null
    } else {
        match app.pros.last() {
            Some(v) => {
                let a2 = app.clone();
                tokio::spawn(async move { a2.pros.get(year).await });
                v
            }
            None => tokio::time::timeout(Duration::from_secs(8), app.pros.get(year)).await.unwrap_or(Value::Null),
        }
    };
    let lg = arr(&d["leagues"]);
    let teams: usize = lg.iter().map(|l| arr(&l["teams"]).len()).sum();
    let all: Vec<&Value> = lg.iter().flat_map(|l| arr(&l["teams"])).flat_map(|t| arr(&t["players"])).collect();
    let acc = all.iter().filter(|p| !arr(&p["accounts"]).is_empty()).count();
    // poste Leaguepedia -> cle de role_svg
    const ROLE: [(&str, &str); 5] = [("Top", "TOP"), ("Jungle", "JUNGLE"), ("Mid", "MIDDLE"), ("Bot", "BOTTOM"), ("Support", "UTILITY")];
    /// serveur Leaguepedia -> plateforme Riot (jumeau de PRO_REG, client.js)
    const REG: [(&str, &str); 12] = [("EUW", "euw1"), ("EUNE", "eun1"), ("NA", "na1"), ("KR", "kr"), ("BR", "br1"), ("LAN", "la1"), ("LAS", "la2"), ("OCE", "oc1"), ("TR", "tr1"), ("JP", "jp1"), ("VN", "vn2"), ("TW", "tw2")];
    let count = |k: usize| if crate::i18n::en() { format!("{k} account{}", if k > 1 { "s" } else { "" }) } else { plural(k as f64, "compte") };
    let player = |p: &Value| {
        let ac = arr(&p["accounts"]);
        let ph = s(&p["photo"]);
        let ph = if ph.is_empty() { String::new() } else { format!("<img class=\"rf-ph\" src=\"{}\" width=\"36\" height=\"36\" alt=\"\" loading=\"lazy\">", esc(ph)) };
        // premier compte complet (serveur connu et #tag) : le nom ouvre son profil
        let name = match ac.iter().find_map(|a| REG.iter().find(|r| r.0 == s(&a["region"]) && !s(&a["tag"]).is_empty()).map(|r| (r.1, a))) {
            Some((reg, a)) => format!("<a href=\"/p/{reg}/{}/{}\">{}</a>", urlencoding::encode(s(&a["name"])), urlencoding::encode(s(&a["tag"])), esc(s(&p["id"]))),
            None => esc(s(&p["id"])),
        };
        let k = if ac.is_empty() { String::new() } else { format!("<small class=\"num\">{}</small>", count(ac.len())) };
        format!("<span class=\"tm-p\">{ph}<span><b>{name}</b>{k}</span></span>")
    };
    // le fond change un peu d'une ligue a l'autre, sans quitter les violets du site
    const HUE: [i64; 6] = [312, 334, 306, 328, 312, 345];
    let mut b = String::new();
    if !lg.is_empty() {
        // onglets : une ancre par ligue (toutes les ligues sont dans la page)
        let tabs: String = lg.iter().map(|l| format!("<a href=\"#{}\">{} <small class=\"num\">{}</small></a>", esc(&s(&l["key"]).to_lowercase()), esc(s(&l["key"])), arr(&l["teams"]).len())).collect();
        b.push_str(&format!("<nav class=\"a-seg tm-t\" aria-label=\"{}\">{tabs}</nav>", tx("Ligues", "Leagues")));
    }
    for (i, l) in lg.iter().enumerate() {
        let rows: Vec<String> = arr(&l["teams"])
            .iter()
            .map(|t| {
                let ps = arr(&t["players"]);
                let n: usize = ps.iter().map(|p| arr(&p["accounts"]).len()).sum();
                let logo = s(&t["logo"]);
                let logo = if logo.is_empty() { String::new() } else { format!("<img src=\"{}\" width=\"44\" height=\"44\" alt=\"\" loading=\"lazy\" onerror=\"this.remove()\">", esc(logo)) };
                let sub: Vec<String> = [esc(s(&t["short"])), if n == 0 { String::new() } else { format!("<span class=\"num\">{n}</span> {}", if n == 1 { tx("compte classé", "ranked account") } else { tx("comptes classés", "ranked accounts") }) }].into_iter().filter(|x| !x.is_empty()).collect();
                let cells: String = ROLE.iter().map(|(r, _)| format!("<td data-r=\"{r}\">{}</td>", ps.iter().filter(|p| s(&p["role"]) == *r).map(|p| player(p)).collect::<String>())).collect();
                let staff: Vec<String> = ps.iter().filter(|p| !ROLE.iter().any(|(r, _)| s(&p["role"]) == *r)).map(|p| esc(s(&p["id"]))).collect();
                format!("<tr><th scope=\"row\"><span class=\"tm-n\">{logo}<span><b>{}</b><small>{}</small></span></span></th>{cells}<td data-r=\"Staff\" class=\"tm-s\">{}</td></tr>", esc(s(&t["name"])), sub.join(" · "), staff.join(", "))
            })
            .collect();
        let title = pros_h_league(s(&l["key"]), s(&l["name"]), s(&l["region"]));
        let icons: Vec<String> = ROLE.iter().map(|(r, k)| format!("{}{r}", role_svg(k))).collect();
        let mut head = vec![(tx("Équipe", "Team"), "")];
        head.extend(icons.iter().map(|x| (x.as_str(), "")));
        head.push(("Staff", ""));
        // tint : le code de la ligue en couleur, son nom ensuite
        let h2 = title.split_once(':').map(|(k, n)| format!("<em>{k}:</em>{n}")).unwrap_or_else(|| title.clone());
        b.push_str(&format!("<section class=\"band tm-l\" style=\"--h:{}\"><h2 id=\"{}\">{h2}</h2>{}</section>", HUE[i % HUE.len()], esc(&s(&l["key"]).to_lowercase()), tbl_rows(&title, &head, &rows, " tm")));
    }
    let keys: Vec<String> = lg.iter().map(|l| esc(s(&l["key"]))).collect();
    let (desc, answer) = if lg.is_empty() { (pros_desc_nodata().to_string(), pros_answer_nodata().to_string()) } else { (pros_desc(teams, lg.len(), acc), pros_answer(year, &keys, teams, all.len(), acc)) };
    let mut m = Meta::new("/pros", pros_title(), desc);
    m.h1 = pros_h1().into();
    m.answer = answer;
    m.crumbs = vec![(tx("Équipes pros", "Pro teams").into(), "/pros".into())];
    m.amb = rf_splash("Azir");
    m.hue = Some(312);
    m.hero = true;
    if !lg.is_empty() {
        m.tiles = facts(&[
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

pub(super) struct Duel {
    pub(super) role: &'static str,
    pub(super) ka: String,
    pub(super) na: String,
    pub(super) kb: String,
    pub(super) nb: String,
    /// taux de victoire de a (a = le gagnant du duel)
    pub(super) wr: f64,
    pub(super) g: f64,
}

/// Duels de lane du hub : exactement les matchups indexes (meme liste que le sitemap et le robots des pages,
/// super::matchup::indexed_matchups), le gagnant a gauche. Taux de victoire : meme source que la page du duel.
pub(super) fn duels(app: &App, t: &Value) -> Vec<Duel> {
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
    ch.sort_by(|a, b| b.3.total_cmp(&a.3)); // les plus joues d'abord
    let fold = |n: &str| n.to_lowercase().replace(['é', 'è', 'ê'], "e").replace(['â', 'à'], "a").replace('ï', "i").chars().filter(|c| c.is_ascii_alphanumeric()).collect::<String>();
    let grid: String = ch
        .iter()
        .map(|(k, n, im, tot, rs)| {
            let roles: Vec<&str> = rs.iter().filter(|(_, g)| *g >= tot * 0.05).map(|(r, _)| *r).collect();
            format!(
                "<li><a href=\"/champion/{0}\" data-k=\"{0}\" data-r=\"{1}\" data-n=\"{2}\" >{3}<span>{4}</span></a></li>",
                esc(k),
                roles.join(" "),
                esc(&fold(n)),
                icon("champion", im, 52, ""),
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
        .chain(ROLES.iter().map(|(r, rn)| format!("<button type=\"button\" data-role=\"{r}\" aria-pressed=\"false\">{}<span>{}</span></button>", role_svg(r), if *r == "BOTTOM" { "ADC" } else { rn })))
        .collect();
    let (slots, filter) = (mu_pick_slots(), mu_pick_filter());
    format!(
        "<section class=\"a-panel dpk\" data-pick aria-labelledby=\"pick-t\"><h2 class=\"tl-h\" id=\"pick-t\">{}</h2>\
         <div class=\"pk-s\">{}<button type=\"button\" class=\"a-btn pk-x\" data-swap aria-label=\"{}\">⇄</button>{}</div>\
         <div class=\"a-controls\"><div class=\"a-seg\" role=\"group\" aria-label=\"{}\">{roles}</div><div class=\"a-push\"><input class=\"a-input a-pick-q\" type=\"search\" placeholder=\"{filter}\" aria-label=\"{filter}\"></div></div>\
         <ul class=\"a-pick-g\">{grid}</ul><label class=\"hb-more tl-more\"><input type=\"checkbox\" class=\"sr-only\">{}</label></section>",
        mu_h_pick(),
        slot(0, slots[0]),
        mu_pick_swap(),
        slot(1, slots[1]),
        tx("Poste", "Role"),
        l!("Afficher les {} champions", "Show all {} champions", ch.len())
    )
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

    // les duels a connaitre : deux classements de 10 lignes cote a cote, le n°1 sur les deux splash
    let ids = |d: &Duel| (app.dd.champ_by_id(&d.ka).id, app.dd.champ_by_id(&d.kb).id);
    let pics = |d: &Duel, px: u32| {
        let (ia, ib) = ids(d);
        pair_pics(&ia, &ib, px)
    };
    let list = |title: &str, col: &str, rows: &[(&Duel, String)]| {
        let li: String = rows
            .iter()
            .enumerate()
            .map(|(i, (d, sub))| {
                let val = format!("<b class=\"num {}\">{}</b>", wr_class(d.wr, d.g), pct(d.wr));
                if i == 0 {
                    let (ia, ib) = ids(d);
                    return format!("<li class=\"vs-1\">{}<span class=\"vs-n\">{}<small>{sub}</small></span>{val}</li>", super::matchup::duel_art(&ia, &ib, false), link(d));
                }
                format!("<li>{}<span class=\"vs-n\">{}<small>{sub}</small></span>{val}<i class=\"vs-t\" style=\"--w:{:.1}%\"></i></li>", pics(d, 40), link(d), d.wr)
            })
            .collect();
        format!("<section class=\"a-panel dvs\"><h3>{title}<small>{col}</small></h3><ol>{li}</ol></section>")
    };
    let games_of = |d: &Duel| format!("{} · {}", role_fr(d.role), l!("{} parties", "{} games", int(d.g)));
    let played: Vec<&Duel> = l.iter().take(10).collect();
    let rows_p: Vec<(&Duel, String)> = played
        .iter()
        .map(|d| {
            let gold = gold10(d).map(|x| l!(" · or à 10 min {} pour {}", " · gold at 10 min {} for {}", signed(x), esc(&d.na))).unwrap_or_default();
            (*d, format!("{}{gold}", games_of(d)))
        })
        .collect();
    let mut skew: Vec<&Duel> = l.iter().collect();
    skew.sort_by(|a, b| b.wr.partial_cmp(&a.wr).unwrap());
    skew.truncate(10);
    let rows_s: Vec<(&Duel, String)> = skew.iter().map(|d| (*d, games_of(d))).collect();
    if !played.is_empty() {
        b.push_str(&format!(
            "<section class=\"band\" style=\"--h:328\"><div class=\"band-h\"><h2>{}</h2><p>{}</p></div><div class=\"md-2\">{}{}</div></section>",
            mu_h_know(),
            mu_t_know(),
            list(mu_h_played(), tx("victoires du premier", "first champion's win rate"), &rows_p),
            list(mu_h_skew(), tx("victoires du gagnant", "winner's win rate"), &rows_s)
        ));
    }

    // tous les duels indexes, par poste (certains n'ont aucun autre lien entrant) : 12 visibles par poste, le reste replie
    let li = |v: &[&Duel]| -> String { v.iter().map(|d| format!("<li>{}<span class=\"vs-n\">{}</span><b class=\"num {}\">{}</b></li>", pics(d, 30), link(d), wr_class(d.wr, d.g), pct(d.wr))).collect() };
    let rows: String = ROLES
        .iter()
        .map(|(r, rn)| {
            let x: Vec<&Duel> = l.iter().filter(|d| d.role == *r).collect();
            // rangees de trois pleines, quatre au plus ; le reste dans le repli
            let k = x.len().min(12);
            let (a, z) = x.split_at(if k < 3 { k } else { k - k % 3 });
            let more = if z.is_empty() { String::new() } else { format!("<details><summary>{}</summary><ul>{}</ul></details>", if z.len() == 1 { tx("1 autre matchup", "1 more matchup").to_string() } else { l!("{} autres matchups", "{} more matchups", z.len()) }, li(z)) };
            format!("<li style=\"--h:{}\"><h3><a href=\"/tierlist/ranked/{r}\">{}{rn}</a></h3><div><ul>{}</ul>{more}</div></li>", role_tone(r), role_svg(r), li(a))
        })
        .collect();
    b.push_str(&format!("<section class=\"band\" id=\"postes\" style=\"--h:312\"><h2>{}</h2><ol class=\"vr\">{rows}</ol></section>", mu_h_role()));
    b.push_str(&format!("<section class=\"band wb tone-white\" style=\"--h:308\"><h2>{}</h2><div class=\"vs-r\">{}</div></section>", mu_h_read(), mu_read()));
    let top: Vec<String> = played.iter().take(3).map(|d| l!("{} ({} pour {} sur {} parties)", "{} ({} for {} over {} games)", link(d), pct(d.wr), esc(&d.na), int(d.g))).collect();
    let mut m = Meta::new("/matchups", mu_title(), mu_desc(l.len(), games));
    m.h1 = mu_h1().into();
    m.answer = mu_answer(&top);
    m.fresh = fresh_ranked(&t["scope"], games);
    m.crumbs = vec![("Matchups".into(), "/matchups".into())];
    m.updated = stamp(&app);
    // bandeau : le duel le plus joue, splash contre splash ; les chiffres de la page dessous
    let fig = |v: String, l: String| format!("<li><b class=\"num\">{v}</b><span>{l}</span></li>");
    let mut kp = fig(int(games), tx("Parties analysées", "Games analysed").into());
    if let Some(d) = played.first() {
        kp.push_str(&fig(l!("{} parties", "{} games", int(d.g)), l!("Duel le plus joué : {} contre {}", "Most played matchup: {} vs {}", esc(&d.na), esc(&d.nb))));
    }
    if let Some(d) = skew.first() {
        kp.push_str(&fig(pct(d.wr), l!("Plus gros écart : {} contre {}", "Biggest gap: {} vs {}", esc(&d.na), esc(&d.nb))));
    }
    kp.push_str(&fig("5, 10, 15, 20, 25 min".into(), tx("Écarts mesurés", "Gaps measured").into()));
    let (ia, ib) = played.first().map(|d| ids(d)).unwrap_or_else(|| ("Ahri".into(), "Zed".into()));
    m.image = format!("/api/splash/{}", esc(&ia));
    m.hero = true;
    m.pic = format!(
        "<header class=\"hx mdx mdx-hub\">{}<div class=\"mdx-in\">@crumbs@<h1>{}</h1><div class=\"answer\"><p>{}</p></div><ul class=\"mdx-k\">{kp}</ul></div></header>@fresh@",
        super::matchup::duel_art(&ia, &ib, true),
        m.h1,
        m.answer
    );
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
            assert!(!mu_read().contains('é') && mu_read().contains("Below 250 games"));
        });
        // francais inchange
        assert_eq!(et(&["Pyke".into(), "Yasuo".into()]), "Pyke et Yasuo");
        assert_eq!(de("Ahri"), "d'Ahri");
        assert_eq!(pros_h_league("LCK", "LoL Champions Korea", "Corée"), "LCK : LoL Champions Korea (Corée)");
    }
}
