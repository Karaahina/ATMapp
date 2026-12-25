//! Accueil : bandeau (logo, H1, recherche), tier list et joueurs cote a cote, bande blanche (reponse courte, methode),
//! dernier patch, duel le plus joue, champions les plus joues par poste, textes. Feuille : atm.css « accueil ».

use super::hubs::{ban_sentence, cached_mains, champ_rows, de, duels, heads, home_ladder, mu_href, played_sentence, signed, Duel, Lad};
use super::*;
use crate::i18n::t as tx;

/// champion du bandeau : le violet du logo, sujet centre en haut de l'image (le logo et la recherche passent dessous)
const ART: &str = "Kaisa";
/// un autre skin officiel de ce champion (Inkshadow Kai'Sa), pour le grand duel plus bas : jamais deux fois la meme image
const ART_2: &str = "/api/skin/splash/145/145048";

// ---------------------------------------------------------------- textes

fn title() -> &'static str {
    t("ATMapp : stats, builds et tier list LoL en français", "ATMapp: LoL stats, builds and tier list")
}
fn desc(games: f64) -> String {
    l!(
        "{} parties classées de League of Legends analysées : builds, runes, tier list et matchups calculés via l'API Riot. Classements et stats globales.",
        "{} League of Legends ranked games analyzed: builds, runes, tier list and matchups computed from the Riot API. Ladder and global stats.",
        int(games)
    )
}
fn h1() -> &'static str {
    t("Stats LoL en français, calculées sur nos propres parties", "LoL stats computed from our own games")
}
fn answer(games: f64, aram: f64, sc: &str) -> String {
    let aram = if aram > 0.0 { l!(" À part, {} parties d'ARAM alimentent la tier list du mode.", " Separately, {} ARAM games feed the ARAM tier list.", int(aram)) } else { String::new() };
    l!(
        "ATMapp, site de statistiques League of Legends en français, calcule builds, tier list et matchups à partir de {} parties classées {sc}, collectées via l'API officielle de Riot Games. Chaque chiffre affiché indique le nombre de parties sur lequel il repose. Chaque page de matchup montre qui prend les kills à chaque palier de niveaux et l'écart d'or minute par minute.{aram}",
        "ATMapp is a League of Legends stats site that computes builds, the tier list and matchups from {} ranked games {sc}, collected through the official Riot Games API. Every number on the site shows how many games it's based on. Each matchup page shows who takes the kills at every level range and the gold gap minute by minute.{aram}",
        int(games)
    )
}
fn t_tier() -> String {
    l!(
        "<p>Le tableau de la tier list ci-dessus montre les premiers champions du patch, tous postes confondus ou poste par poste, parmi ceux joués dans au moins {} % des parties du poste. Chaque nom ouvre le build du champion ; la <a href=\"/tierlist\">tier list</a> complète donne les tiers, le pickrate et le taux de ban de tous les champions.</p>",
        "<p>The tier list table above shows the top champions of the patch, across all roles or one role at a time, among those played in at least {}% of that role's games. Each name opens the champion's build; the full <a href=\"/tierlist\">tier list</a> has the tiers, pick rate and ban rate of every champion.</p>",
        super::tierlist::HEAD_PR
    )
}
fn h_picked() -> &'static str {
    t("Champions les plus joués en classé, <em>par poste</em>", "Most played champions in ranked, <em>by role</em>")
}
fn h_mu() -> &'static str {
    t("Matchups et counters\u{a0}: <em>qui gagne la lane</em>", "Matchups and counters: <em>who wins lane</em>")
}
fn t_mu(counters: &[String]) -> String {
    l!(
        "<p>Le <a href=\"/matchups\">hub des matchups</a> classe les duels de lane les plus joués et les plus déséquilibrés, avec l'écart d'or à 5, 10, 15, 20 et 25 minutes. Pour savoir qui bat un champion précis, sa page counters liste ses adversaires les plus difficiles : {}.</p>",
        "<p>The <a href=\"/matchups\">matchups hub</a> ranks the most played and most lopsided lane matchups, with the gold difference at 5, 10, 15, 20 and 25 minutes. To find out who beats a given champion, its counters page lists its hardest opponents: {}.</p>",
        counters.join(", ")
    )
}
fn h_ladder() -> &'static str {
    t("Classement des joueurs <em>et équipes pros</em>", "Player ladder <em>and pro teams</em>")
}
fn t_ladder() -> &'static str {
    t(
        "<p>Le <a href=\"/ladder\">classement LoL</a> reprend les joueurs Challenger et Grand Maître de 15 serveurs, avec la date de la dernière lecture. La page <a href=\"/pros\">équipes pros</a> regroupe les effectifs de six ligues et les comptes classés de leurs joueurs. Un <a href=\"/search\">profil de joueur</a> se cherche par Riot ID, avec le #tag.</p>",
        "<p>The <a href=\"/ladder\">LoL ladder</a> lists Challenger and Grandmaster players from 15 servers, with the date of the last read. The <a href=\"/pros\">pro teams</a> page has the rosters of six leagues and their players' ranked accounts. You can look up a <a href=\"/search\">player profile</a> by Riot ID, with the #tag.</p>",
    )
}
fn t_studio() -> &'static str {
    t(
        "<p>La page <a href=\"/studio\">statistiques globales</a> réunit aussi les champions les plus joués, les plus bannis, les meilleurs et les pires taux de victoire, puis les runes, sorts, objets et ordres de compétences les plus pris sur l'ensemble des parties.</p>",
        "<p>The <a href=\"/studio\">global stats</a> page also has the most played and most banned champions, the best and worst win rates, and the most picked runes, summoner spells, items and skill orders across all games.</p>",
    )
}
fn h_method() -> &'static str {
    t("Comment sont calculées <em>nos stats</em>", "How our stats <em>are computed</em>")
}
fn t_method(min_g: f64) -> String {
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
fn t_free() -> &'static str {
    t(
        "<h2>Gratuit <em>et sans compte</em></h2><p>Le site ne demande pas de compte et aucune fonction n'est payante. Il marche dans n'importe quel navigateur, Mac compris. Une application pour Windows sera bientôt disponible.</p>",
        "<h2>Free, <em>no account needed</em></h2><p>The site doesn't need an account and nothing is paid. It works in any browser, Mac included. A Windows app is coming soon.</p>",
    )
}
fn h_patch(l: &patch::Last) -> String {
    let n = |k: usize, fr: &str, en: &str| format!("{} {}{}", l.by[k].len(), tx(fr, en), if l.by[k].len() == 1 { "" } else { "s" });
    l!("Patch {}\u{a0}: <span class=\"up\">{}</span>, <span class=\"dn\">{}</span>", "Patch {}: <span class=\"up\">{}</span>, <span class=\"dn\">{}</span>", l.label, n(0, "buff", "buff"), n(1, "nerf", "nerf"))
}
fn t_patch(official: bool) -> &'static str {
    if official {
        t("Les champions que Riot a renforcés et affaiblis, d'après la note officielle. Le premier changement de chacun est écrit sous son nom.", "The champions Riot made stronger and weaker, from the official notes. The first change of each one is written under its name.")
    } else {
        t("Les champions renforcés et affaiblis, lus dans les fichiers du jeu. Le premier changement de chacun est écrit sous son nom.", "The champions made stronger and weaker, read from the game files. The first change of each one is written under its name.")
    }
}

// ---------------------------------------------------------------- page

pub async fn home(State(app): St, h: HeaderMap) -> Response {
    let (t, games) = champ_rows(&app);
    let modes = app.tier.modes_info();
    let champs = arr(&t["champs"]);
    let hd = heads(&t);
    // top EUW : lu dans une copie en memoire remplie en tache de fond (jamais d'attente de Riot pendant le rendu)
    let (lad, partial) = home_ladder(&app).await;
    let dl = duels(&app, &t);
    let mut picked: Vec<&Value> = champs.iter().collect();
    picked.sort_by(|a, b| f(&b["g"]).total_cmp(&f(&a["g"])));

    let mut m = Meta::new("/", title(), desc(games));
    m.image = picked.first().map(|c| format!("/api/splash/{}", esc(s(&c["champ"])))).unwrap_or_default();
    m.h1 = h1().into();
    m.answer = answer(games, f(&modes["aram"]["matches"]), &scope_in(&t["scope"]));
    m.fresh = fresh_ranked(&t["scope"], games);
    m.updated = stamp(&app);

    // bandeau : logo, H1, recherche (le script la branche comme celle de l'en-tete, masquee sur cette page), fraicheur
    let ph = tx("Joueur#TAG, champion, équipe pro", "Player#TAG, champion, pro team");
    let hero = format!(
        "<img class=\"hm-logo\" src=\"/logo-full.png\" width=\"600\" height=\"114\" alt=\"\"><h1>{}</h1>\
         <form class=\"hs\" id=\"homeSearch\" action=\"/search\" method=\"get\" role=\"search\" autocomplete=\"off\"><input name=\"id\" placeholder=\"{ph}\" aria-label=\"{}\" enterkeyhint=\"search\"><select name=\"region\" aria-label=\"{}\"><option value=\"euw1\">EUW</option></select><button type=\"submit\"><svg viewBox=\"0 0 24 24\" width=\"20\" height=\"20\" aria-hidden=\"true\"><path d=\"M10 3a7 7 0 0 1 5.6 11.2l5.1 5.1-1.4 1.4-5.1-5.1A7 7 0 1 1 10 3zm0 2a5 5 0 1 0 0 10 5 5 0 0 0 0-10z\" fill=\"currentColor\"/></svg><span>{}</span></button></form>{}",
        m.h1,
        tx("Rechercher un joueur, un champion ou une équipe", "Search for a player, a champion or a team"),
        tx("Serveur", "Server"),
        tx("Rechercher", "Search"),
        fresh_p(&m)
    );
    let lead = dl.iter().max_by(|a, b| a.g.total_cmp(&b.g));
    m.top = hx(ART, "", "hx-home", &hero);

    // tier list et joueurs, cote a cote, meme hauteur
    let players = players_block(&app, lad.as_ref());
    let mut b = format!("<div class=\"hb2{}\">{}{players}</div><div class=\"hb-n\">{}</div>", if players.is_empty() { " one" } else { "" }, tier_block(&app, champs, &t["scope"]), t_tier());

    // bande blanche : la reponse courte, ses chiffres, la methode
    let mut keys: Vec<&str> = champs.iter().map(|c| s(&c["key"])).collect();
    keys.sort_unstable();
    keys.dedup();
    let fact = |n: f64, l: &str| if n > 0.0 { format!("<li><b class=\"num\">{}</b><span>{l}</span></li>", int(n)) } else { String::new() };
    b.push_str(&format!(
        "<section class=\"band tone-white wb\" style=\"--h:308\" aria-labelledby=\"meth-t\"><ul class=\"wb-f\">{}{}{}{}</ul><div class=\"wb-t\"><div class=\"answer\"><p>{}</p></div><div><h2 id=\"meth-t\">{}</h2>{}</div></div></section>",
        fact(games, tx("parties classées", "ranked games")),
        fact(f(&modes["aram"]["matches"]), tx("parties d'ARAM", "ARAM games")),
        fact(keys.len() as f64, tx("champions classés", "champions ranked")),
        fact(dl.len() as f64, tx("duels de lane détaillés", "lane matchups in detail")),
        m.answer,
        h_method(),
        t_method((games * 0.002).max(30.0))
    ));
    b.push_str(&patch_band(&app));
    b.push_str(&duel_band(&app, &t, &dl, lead));
    b.push_str(&roles_band(&app, &picked, &played_sentence(&hd), &format!("{}{}", if hd.banned.is_empty() { String::new() } else { format!("<p>{}</p>", ban_sentence(&hd)) }, t_studio())));
    let counters: Vec<String> = picked.iter().take(4).map(|c| l!("<a href=\"/champion/{}/counters\">counters {}</a>", "<a href=\"/champion/{}/counters\">{} counters</a>", esc(s(&c["key"])), de(&esc(s(&c["name"]))))).collect();
    b.push_str(&format!(
        "<section class=\"band tx3\" style=\"--h:306\"><div><h2>{}</h2>{}</div><div><h2>{}</h2>{}</div><div>{}</div></section>",
        h_mu(),
        t_mu(&counters),
        h_ladder(),
        t_ladder(),
        t_free()
    ));
    m.body = b;
    let mut r = render(&app, &h, m);
    if partial {
        // classement pas encore lu : la page n'est pas gardee en cache (lib.rs ssr_cache), la visite suivante l'aura
        r.headers_mut().insert("x-atm-partial", axum::http::HeaderValue::from_static("1"));
    }
    r
}

/// lignes par poste dans le bloc tier list (autant que podium + suite du bloc des joueurs : meme hauteur)
const TIER_ROWS: usize = 9;

/// bloc tier list : onglets « Tous » et postes (le script bascule sur place, chaque poste a son <tbody> ; sans script ce
/// sont des liens), meme tableau que /tierlist (super::tierlist::tl_table_multi)
fn tier_block(app: &App, champs: &[Value], sc: &Value) -> String {
    use super::tierlist::{extra_n, global_order, headline, tl_table_multi};
    let top = |r: &str| -> Vec<&Value> { global_order(&champs.iter().filter(|c| headline(c) && (r.is_empty() || s(&c["role"]) == r)).collect::<Vec<_>>()).into_iter().take(TIER_ROWS).collect() };
    let mut lists = vec![("", top(""))];
    let mut tabs = format!("<a href=\"/tierlist\" data-hrole=\"\" aria-current=\"true\">{}</a>", tx("Tous", "All"));
    for (r, rn) in ROLES {
        lists.push((r, top(r)));
        tabs.push_str(&format!("<a href=\"/tierlist/ranked/{r}\" data-hrole=\"{r}\">{}<span>{}</span></a>", role_svg(r), if r == "BOTTOM" { "ADC" } else { rn }));
    }
    let every: Vec<&Value> = lists.iter().flat_map(|l| l.1.iter().copied()).collect();
    let ex = extra_n(app, &every, 5);
    let period = scope_title(sc);
    let (rank, ic) = if sc["band"] == "all" { (tx("Tous rangs", "All ranks"), "GOLD") } else { (tx("Émeraude+", "Emerald+"), "EMERALD") };
    let tbl = tl_table_multi(tx("Meilleurs champions de chaque poste", "Best champions in each role"), &lists, false, Some(&ex));
    l!(
        "<section class=\"a-panel hb\" id=\"tier\" aria-labelledby=\"tier-t\"><header class=\"hb-h\"><h2 id=\"tier-t\"><a href=\"/tierlist\">Tier list, tous les postes\u{a0}: <em>{period}</em></a></h2><nav class=\"a-seg\" aria-label=\"Poste\" data-home-roles>{tabs}</nav><a class=\"a-opt\" href=\"/tierlist\"><img src=\"/ranks/mini/{ic}.svg\" alt=\"\" width=\"22\" height=\"20\"><span class=\"sr-only\">Rang : </span>{rank}</a></header>{tbl}<a class=\"hb-more\" href=\"/tierlist\">Tier list complète</a></section>",
        "<section class=\"a-panel hb\" id=\"tier\" aria-labelledby=\"tier-t\"><header class=\"hb-h\"><h2 id=\"tier-t\"><a href=\"/tierlist\">Tier list, all roles: <em>{period}</em></a></h2><nav class=\"a-seg\" aria-label=\"Role\" data-home-roles>{tabs}</nav><a class=\"a-opt\" href=\"/tierlist\"><img src=\"/ranks/mini/{ic}.svg\" alt=\"\" width=\"22\" height=\"20\"><span class=\"sr-only\">Rank: </span>{rank}</a></header>{tbl}<a class=\"hb-more\" href=\"/tierlist\">Full tier list</a></section>"
    )
}

// ---------------------------------------------------------------- joueurs

/// un joueur du podium ou de la liste : classement Riot (icone, victoires, defaites) ou, sans cle Riot, sa derniere
/// video de replay (LP affiches dans la video, champion joue, adresse)
#[derive(Default)]
pub(super) struct Player {
    pub(super) name: String,
    pub(super) tag: String,
    pub(super) lp: f64,
    pub(super) tier: String,
    pub(super) icon: Option<i64>,
    pub(super) wl: Option<(f64, f64)>,
    /// (champion, parties, victoires) ; sans classement Riot : champions vus en video, le plus frequent d'abord
    pub(super) mains: Vec<(String, i64, i64)>,
    /// adresse YouTube et date de la video
    pub(super) vid: Option<(String, i64)>,
    /// adresse du profil : le nom devient un lien (/ladder)
    pub(super) href: Option<String>,
}
pub(super) fn from_riot(app: &App, v: &[Value], mains: bool, n: usize) -> Vec<Player> {
    v.iter()
        .filter(|p| !s(&p["name"]).is_empty())
        .take(n)
        .map(|p| Player {
            name: s(&p["name"]).into(),
            tag: s(&p["tag"]).into(),
            lp: f(&p["lp"]),
            tier: if s(&p["tier"]).is_empty() { "CHALLENGER".into() } else { s(&p["tier"]).into() },
            icon: p["icon"].as_i64(),
            wl: Some((f(&p["w"]), f(&p["l"]))),
            mains: if mains { cached_mains(app, s(&p["name"]), s(&p["tag"])) } else { vec![] },
            ..Default::default()
        })
        .collect()
}
/// sans classement Riot : les joueurs Challenger d'un serveur aux LP les plus hauts parmi les videos de replay des
/// 14 derniers jours (videos.rs, deja lues pour /watch et les fiches). LP = ceux de la derniere video du joueur.
pub(super) fn from_replays(app: &App, region: &str) -> Vec<Player> {
    let l = app.videos.list.lock().unwrap_or_else(|e| e.into_inner());
    let ts = |v: &Value| v["ts"].as_i64().unwrap_or(0);
    let now = l.iter().map(ts).max().unwrap_or(0);
    let mine = |v: &&Value| s(&v["reg"]) == region && !s(&v["player"]).is_empty() && !s(&v["champ"]).is_empty();
    let id = |v: &Value| format!("{}#{}", s(&v["player"]), s(&v["tag"])).to_lowercase();
    let mut last: std::collections::HashMap<String, &Value> = Default::default();
    for v in l.iter().filter(mine).filter(|v| ts(v) > now - 14 * 86400 && s(&v["tier"]) == "CHALLENGER" && f(&v["lp"]) > 0.0) {
        let e = last.entry(id(v)).or_insert(v);
        if ts(v) > ts(e) {
            *e = v;
        }
    }
    let mut top: Vec<(String, &Value)> = last.into_iter().collect();
    top.sort_by(|a, b| f(&b.1["lp"]).total_cmp(&f(&a.1["lp"])).then(a.0.cmp(&b.0)));
    top.truncate(8);
    let mut mains: Vec<Vec<(String, i64, i64)>> = vec![vec![]; top.len()];
    for v in l.iter().filter(mine).filter(|v| ts(v) > now - 180 * 86400) {
        let k = id(v);
        if let Some(i) = top.iter().position(|x| x.0 == k) {
            match mains[i].iter_mut().find(|c| c.0 == s(&v["champ"])) {
                Some(c) => c.1 += 1,
                None => mains[i].push((s(&v["champ"]).into(), 1, 0)),
            }
        }
    }
    top.iter()
        .zip(mains)
        .map(|((_, v), mut m)| {
            m.sort_by(|a, b| b.1.cmp(&a.1));
            m.truncate(3);
            Player { name: s(&v["player"]).into(), tag: s(&v["tag"]).into(), lp: f(&v["lp"]), tier: "CHALLENGER".into(), mains: m, vid: Some((format!("https://www.youtube.com/watch?v={}", s(&v["id"])), ts(v))), ..Default::default() }
        })
        .collect()
}
/// podium (trois cartes or, argent, bronze) puis la suite en tableau ; reutilisable tel quel sur /ladder
pub(super) fn podium(app: &App, l: &[Player]) -> String {
    let cname = |c: &str| esc(&app.dd.champ_by_id(c).name);
    let pic = |c: &str, px: u32| format!("<img src=\"/api/img/champion/{}.png\" width=\"{px}\" height=\"{px}\" alt=\"{1}\" title=\"{1}\" loading=\"lazy\">", esc(&app.dd.champ_by_id(c).id), cname(c));
    let av = |p: &Player, px: u32| match (p.icon, p.mains.first()) {
        (Some(i), _) => format!("<img class=\"pl-av\" src=\"/api/img/profileicon/{i}.png\" width=\"{px}\" height=\"{px}\" alt=\"\" loading=\"lazy\">"),
        (_, Some(c)) => format!("<img class=\"pl-av\" src=\"/api/img/champion/{}.png\" width=\"{px}\" height=\"{px}\" alt=\"\" loading=\"lazy\">", esc(&app.dd.champ_by_id(&c.0).id)),
        _ => format!("<span class=\"pl-av\" style=\"width:{px}px;height:{px}px\"></span>"),
    };
    let lp = |p: &Player| format!("<span class=\"pl-lp num\"><img src=\"/ranks/mini/{}.svg\" alt=\"\" width=\"24\" height=\"22\">{} LP</span>", esc(&p.tier), int(p.lp));
    let mains = |p: &Player, px: u32| format!("<span class=\"pl-m\">{}</span>", p.mains.iter().take(3).map(|c| pic(&c.0, px)).collect::<String>());
    let replay = |p: &Player| p.vid.as_ref().map(|(u, _)| format!("<a class=\"pl-v\" href=\"{}\" rel=\"nofollow noopener\" target=\"_blank\"><svg viewBox=\"0 0 24 24\" width=\"16\" height=\"16\" aria-hidden=\"true\"><path d=\"M7 4l13 8-13 8z\" fill=\"currentColor\"/></svg>{}</a>", esc(u), tx("Replay", "Replay"))).unwrap_or_default();
    let name = |p: &Player| p.href.as_ref().map_or_else(|| esc(&p.name), |h| format!("<a href=\"{}\">{}</a>", esc(h), esc(&p.name)));
    let rate = |p: &Player| p.wl.map(|(w, l)| (w, l, w * 100.0 / (w + l).max(1.0)));
    let wl = |w: f64, l: f64| format!("{} {} / {} {}", int(w), tx("V", "W"), int(l), tx("D", "L"));
    let cards: String = l
        .iter()
        .take(3)
        .enumerate()
        .map(|(i, p)| {
            let sub = match rate(p) {
                Some((w, l, r)) => format!("<small class=\"num\">{} · <b class=\"{}\">{}</b></small>", wl(w, l), wr_class(r, w + l), pct(r)),
                None => replay(p),
            };
            format!("<li class=\"p{0}\"><span class=\"pl-k\">#{0}</span>{1}<b class=\"pl-n\">{2}</b><small>#{3}</small>{4}{sub}{5}</li>", i + 1, av(p, 72), name(p), esc(&p.tag), lp(p), if p.mains.is_empty() { String::new() } else { mains(p, 32) })
        })
        .collect();
    let riot = l.iter().any(|p| p.wl.is_some());
    let rows: String = l
        .iter()
        .enumerate()
        .skip(3)
        .map(|(i, p)| {
            let c4 = match rate(p) {
                Some((w, l, r)) => format!("<td class=\"pl-w\"><span class=\"num\"><b class=\"{0}\">{1}</b><small>{2}</small></span><i class=\"pl-b {0}\" style=\"--w:{r:.1}%\" aria-hidden=\"true\"></i></td>", wr_class(r, w + l), pct(r), wl(w, l)),
                None => format!("<td class=\"pl-w\">{}</td>", replay(p)),
            };
            format!("<tr><td class=\"n a-rk\">{}</td><th scope=\"row\"><span class=\"pl\">{}<span><b>{}</b><small>#{}</small></span></span></th><td>{}</td>{c4}<td data-pri=\"2\">{}</td></tr>", i + 1, av(p, 40), name(p), esc(&p.tag), lp(p), mains(p, 28))
        })
        .collect();
    let rows = if rows.is_empty() {
        rows
    } else {
        format!(
            "<table class=\"a-tbl pl-t\"><caption>{}</caption><thead><tr><th scope=\"col\" class=\"n a-rk\">#</th><th scope=\"col\">{}</th><th scope=\"col\">LP</th><th scope=\"col\">{}</th><th scope=\"col\" data-pri=\"2\">{}</th></tr></thead><tbody>{rows}</tbody></table>",
            tx("Suite du classement", "Rest of the ranking"),
            tx("Joueur", "Player"),
            if riot { tx("Winrate", "Win rate") } else { tx("Vidéo", "Video") },
            tx("Plus joués", "Most played")
        )
    };
    format!("<ol class=\"pod\">{cards}</ol>{rows}")
}
/// bloc des joueurs : classement Riot d'EUW (et de KR, NA s'ils sont en cache) ; sans lecture Riot, les replays
fn players_block(app: &Arc<App>, lad: Option<&Lad>) -> String {
    let mut regs: Vec<(&str, &str, Vec<Player>)> = vec![];
    let riot = lad.is_some();
    if let Some(l) = lad {
        // profil d'un joueur du podium pas encore en cache : charge en arriere-plan pour le rendu suivant
        for p in l.top.iter().take(3) {
            if cached_mains(app, s(&p["name"]), s(&p["tag"])).is_empty() {
                crate::warm_profile(app, "euw1", &format!("{}#{}", s(&p["name"]), s(&p["tag"])));
            }
        }
        regs.push(("euw1", "EUW", from_riot(app, &l.top, true, 8)));
        for (r, rn) in [("kr", "KR"), ("na1", "NA")] {
            if let Some(v) = crate::ladder_cached(r) {
                regs.push((r, rn, from_riot(app, arr(&v["rows"]), false, 8)));
            }
        }
    } else {
        for (r, rn) in [("euw1", "EUW"), ("kr", "KR"), ("na1", "NA")] {
            regs.push((r, rn, from_replays(app, r)));
        }
    }
    regs.retain(|r| r.2.len() == 8);
    if regs.is_empty() {
        return String::new();
    }
    let on = |i: usize| if i == 0 { " aria-current=\"true\"" } else { "" };
    let tabs: String = regs.iter().enumerate().map(|(i, (r, rn, _))| format!("<a href=\"/ladder/{r}/solo\" data-reg=\"{r}\"{}>{}<span>{rn}</span></a>", on(i), flag_svg(r))).collect();
    let bodies: String = regs.iter().enumerate().map(|(i, (r, _, l))| format!("<div class=\"hb-p\" data-reg-p=\"{r}\"{}>{}</div>", if i == 0 { "" } else { " hidden" }, podium(app, l))).collect();
    let (title, foot) = match lad {
        Some(l) => (
            tx("Classement ladder\u{a0}: <em>meilleurs joueurs EUW</em>", "Ladder: <em>top EUW players</em>").to_string(),
            l!("Classement complet, lu le {}", "Full ladder, read on {}", date_fr(l.at)),
        ),
        None => (tx("Joueurs Challenger\u{a0}: <em>vus en replay</em>", "Challenger players: <em>seen in replays</em>").to_string(), tx("Classement par serveur", "Ladder by server").to_string()),
    };
    let note = if riot { String::new() } else { format!("<p class=\"hb-s\">{}</p>", tx("LP lus dans leur dernière vidéo, sur 14 jours", "LP from their latest video, last 14 days")) };
    format!(
        "<section class=\"a-panel hb\" id=\"top-euw\" aria-labelledby=\"top-euw-t\"><header class=\"hb-h\"><h2 id=\"top-euw-t\"><a href=\"/ladder\">{title}</a></h2><nav class=\"a-seg\" aria-label=\"{}\" data-home-regs>{tabs}</nav>{note}</header>{bodies}<a class=\"hb-more\" href=\"/ladder\">{foot}</a></section>",
        tx("Serveur", "Server")
    )
}

// ---------------------------------------------------------------- patch

/// un changement : l'ancienne valeur et la nouvelle (dans la couleur du sens), puis ce qui change
fn change(line: &str) -> String {
    let (label, before, after, tail) = patch::brief(line);
    let old = if before.is_empty() { String::new() } else { format!("{} → ", esc(&before)) };
    let tail = if tail.is_empty() { tail } else { format!(" ({})", esc(tail.trim())) };
    format!("<span class=\"pb-c\"><span class=\"num\">{old}<em>{}</em></span><small>{}{tail}</small></span>", esc(&after), esc(&label))
}
/// dernier patch : une bande par sens (vert, rouge, ajustements), un champion par case, premier changement sous le nom
fn patch_band(app: &App) -> String {
    let Some(l) = patch::last(app) else { return String::new() };
    let strip = |k: usize, cls: &str, name: String| -> String {
        let v = &l.by[k];
        if v.is_empty() {
            return String::new();
        }
        let li: String = v
            .iter()
            // un seul champion dans la bande : tous ses changements, sur toute la largeur
            .map(|(id, key, n, l)| format!("<li><a href=\"/champion/{}\">{}<b>{}</b>{}</a></li>", esc(key), tile_img(app.dd.champ_by_id(id).key), esc(n), l.iter().take(if v.len() == 1 { 3 } else { 1 }).map(|x| change(x)).collect::<String>()))
            .collect();
        // --n : cases par ligne, neuf au plus ; au-dela, des lignes presque egales (jamais une case seule)
        let per = v.len().div_ceil(v.len().div_ceil(9));
        format!("<div class=\"pb-r {cls}\"><h3>{name}</h3><ul style=\"--n:{per}\">{li}</ul></div>")
    };
    format!(
        "<section class=\"band pb\" id=\"patch\" style=\"--h:345\" aria-labelledby=\"patch-t\"><header class=\"band-h\"><h2 id=\"patch-t\">{}</h2><div><p>{}</p><a class=\"a-btn\" href=\"{}\">{}</a></div></header>{}{}{}</section>",
        h_patch(&l),
        t_patch(l.official),
        l.href,
        l!("Tout le patch {}", "All of patch {}", l.label),
        strip(0, "up", "Buffs".into()),
        strip(1, "dn", "Nerfs".into()),
        strip(2, "ad", tx("Ajustements", "Adjustments").into())
    )
}

// ---------------------------------------------------------------- duel

/// le duel le plus joue : les deux splash face a face, victoires, ecart d'or de 5 a 25 min, build de chaque cote, puis les
/// duels les plus joues de chaque poste et le choix de deux champions. Chiffres de matchup2_at (page du duel).
fn duel_band(app: &App, t: &Value, dl: &[Duel], lead: Option<&Duel>) -> String {
    let Some(d) = lead else { return String::new() };
    let m = app.tier.matchup2_at(&d.ka, &d.kb, Some(d.role), Some(crate::tier::WINDOW), None, &app.dd);
    if m.is_null() {
        return String::new();
    }
    let (me, him, wa) = (&m["me"], &m["him"], f(&m["wr"]));
    let href = mu_href(&d.ka, &d.kb, d.role);
    let rn = if d.role == "BOTTOM" { "ADC" } else { role_fr(d.role) };
    let id = |k: &str| app.dd.champ_by_id(k).id;
    let row = |k: &str| arr(&t["champs"]).iter().find(|c| s(&c["key"]) == k && s(&c["role"]) == d.role);
    let pic = |id: &str| if id == ART { ART_2.to_string() } else { rf_splash(id) };
    let art = |k: &str, cls: &str| format!("<div class=\"mx-i {cls}\" style=\"--h:{}\"><img src=\"{}\" width=\"1215\" height=\"717\" alt=\"\" loading=\"lazy\"></div>", tone(&id(k)), pic(&id(k)));
    let side = |k: &str, side: &Value, wr: f64, cls: &str| -> String {
        let all = row(k).map(|r| format!("<li>{} <b class=\"num {}\">{}</b> {}</li>", tx("Global", "Overall"), wr_class(f(&r["wr"]), f(&r["g"])), pct(f(&r["wr"])), tier_badge(s(&r["tier"])))).unwrap_or_default();
        // sorts d'invocateur : le build du champion a ce poste (le face-a-face ne les compte pas)
        let sp: String = app.tier.champion(k, "ranked", Some(d.role), &app.dd).and_then(|c| arr(&c["spells"]).first().map(|x| arr(&x["spells"]).iter().map(|y| icon("spell", s(y), 28, spell_fr(s(y)))).collect())).unwrap_or_default();
        format!("<div class=\"mx-s {cls}\"><b class=\"num mx-p {}\">{}</b><ul>{all}<li>{}</li><li class=\"mx-sp\">{sp}</li></ul></div>", wr_class(wr, f(&side["g"])), pct(wr), l!("{} parties", "{} games", int(f(&side["g"]))))
    };
    // phase de lane vue depuis le gagnant du duel
    let ph: Vec<(f64, f64, f64)> = arr(&me["phase"]).iter().map(|p| (f(&p["min"]), f(&p["gold"]), f(&p["lvl"]))).collect();
    let sign = |x: f64| if x > 0.0 { "up" } else if x < 0.0 { "dn" } else { "" };
    let mut chips = String::new();
    if let Some(p) = ph.iter().find(|p| p.0 == 15.0) {
        chips.push_str(&l!("<li>Or à 15 min : <b class=\"num {}\">{} PO</b></li>", "<li>Gold at 15 min: <b class=\"num {}\">{}g</b></li>", sign(p.1), signed(p.1)));
        chips.push_str(&l!("<li>Niveau à 15 min : <b class=\"num {}\">{}</b></li>", "<li>Level at 15 min: <b class=\"num {}\">{}</b></li>", sign(p.2), format!("{}{}", if p.2 > 0.0 { "+" } else { "" }, nf1(p.2))));
    }
    chips.push_str(&l!("<li>Avantage : <b>{}</b> ({})</li>", "<li>Edge: <b>{}</b> ({})</li>", esc(&d.na), pct(wa)));
    // build d'un cote : rune cle, ordre des competences, 4 objets cles
    let build = |k: &str, name: &str, side: &Value| -> String {
        let ks = arr(&side["keys"]);
        let rune = ks
            .first()
            .map(|x| {
                format!(
                    "<h4>{}</h4><div class=\"mx-r\"><img src=\"/api/img/rune/{}.png\" width=\"48\" height=\"48\" alt=\"\" loading=\"lazy\"><span><b>{}</b><small class=\"num\">{}</small></span></div>",
                    tx("Rune principale", "Keystone"),
                    f(&x["id"]) as i64,
                    esc(s(&x["name"])),
                    l!("{} des parties · {} de victoires", "{} picked · {} win rate", pct(f(&x["pick"])), pct(f(&x["wr"])))
                )
            })
            .unwrap_or_default();
        let sk = arr(&side["skills"]).first().map(|x| format!("<h4>{}</h4><div class=\"mx-k\">{}</div>", tx("Compétences", "Skills"), s(&x["order"]).chars().map(|c| format!("<kbd>{c}</kbd>")).collect::<Vec<_>>().join("<i>›</i>"))).unwrap_or_default();
        let its: String = arr(&side["items"])
            .iter()
            .filter(|x| x["boots"] != true)
            .take(4)
            .map(|x| format!("<li><img src=\"/api/img/item/{}.png\" width=\"48\" height=\"48\" alt=\"{1}\" title=\"{1}\" loading=\"lazy\"><small class=\"num\">{2}</small></li>", f(&x["id"]) as i64, esc(s(&x["name"])), pct(f(&x["pick"]))))
            .collect();
        let its = if its.is_empty() { its } else { format!("<h4>{}</h4><ul class=\"mx-it\">{its}</ul>", tx("Objets clés", "Core items")) };
        format!("<div class=\"mx-b\" style=\"--h:{}\"><b class=\"mx-bn\">{}{}</b>{rune}{sk}{its}</div>", tone(&id(k)), icon("champion", &id(k), 32, ""), esc(name))
    };
    // liste des champions pour la comparaison : nom affiche -> cle et poste principal (le plus joue)
    let mut main: Vec<(&str, &str, &str, f64)> = vec![];
    for c in arr(&t["champs"]) {
        let (k, n, r, g) = (s(&c["key"]), s(&c["name"]), s(&c["role"]), f(&c["g"]));
        match main.iter_mut().find(|x| x.0 == k) {
            Some(x) if g > x.3 => (x.2, x.3) = (r, g),
            Some(_) => {}
            None => main.push((k, n, r, g)),
        }
    }
    main.sort_by(|a, b| a.1.cmp(b.1));
    let options: String = main.iter().map(|x| format!("<option value=\"{}\"></option>", esc(x.1))).collect();
    let names = esc(&serde_json::to_string(&main.iter().map(|x| (x.1.to_lowercase(), (x.0.to_lowercase(), role_slug(x.2), x.0))).collect::<std::collections::BTreeMap<_, _>>()).unwrap_or_default());
    let pop: String = ROLES
        .iter()
        .filter_map(|(r, rn)| dl.iter().filter(|x| x.role == *r).max_by(|a, b| a.g.total_cmp(&b.g)).map(|x| (x, r, rn)))
        .map(|(x, r, rn)| {
            format!(
                "<li style=\"--h:{}\"><a href=\"{}\"><span class=\"mx-ro\">{}{}</span>{}<b>{} vs {}</b><span class=\"num {}\">{}</span></a></li>",
                role_tone(r),
                mu_href(&x.ka, &x.kb, x.role),
                role_svg(r),
                if *r == "BOTTOM" { "ADC" } else { rn },
                pair_pics(&id(&x.ka), &id(&x.kb), 44),
                esc(&x.na),
                esc(&x.nb),
                wr_class(x.wr, x.g),
                pct(x.wr)
            )
        })
        .collect();
    let (na, nb) = (esc(&d.na), esc(&d.nb));
    let (al, ar, sl, sr) = (art(&d.ka, "l"), art(&d.kb, "r"), side(&d.ka, me, wa, "l"), side(&d.kb, him, 100.0 - wa, "r"));
    let (pa, pwa, pwb) = (pn(&m["patch"]), pct(wa), pct(100.0 - wa));
    let (bl, br, chart) = (build(&d.ka, &d.na, me), build(&d.kb, &d.nb, him), gold_chart(&ph, &na, &nb));
    let (t1, t2) = (tx("Évolution du duel\u{a0}: <em>or et niveau</em>", "How the matchup unfolds: <em>gold and level</em>"), tx("Builds recommandés <em>dans ce duel</em>", "Recommended builds <em>in this matchup</em>"));
    let (t3, t4) = (tx("Duels les plus joués <em>par poste</em>", "Most played matchups <em>by role</em>"), tx("Comparer deux autres champions", "Compare two other champions"));
    let (ch, op, go) = ("Champion", tx("Adversaire", "Opponent"), tx("Comparer", "Compare"));
    format!(
        "<section class=\"band mx\" style=\"--h:312\" aria-labelledby=\"hm-t\">{al}{ar}\
         <header class=\"mx-h\"><h2 id=\"hm-t\"><a href=\"{href}\"><span>{na}</span> <i>vs</i> <span>{nb}</span></a></h2></header>\
         <div class=\"mx-d\">{sl}{sr}</div><div class=\"mx-t\" style=\"--w:{wa:.1}%\" role=\"img\" aria-label=\"{na} {pwa}, {nb} {pwb}\"></div><ul class=\"mx-c\"><li>{rn} · Patch {pa}</li>{chips}</ul>\
         <div class=\"mx-g\"><section class=\"a-panel\"><h3>{t1}</h3>{chart}</section><section class=\"a-panel\"><h3>{t2}</h3><div class=\"mx-bs\">{bl}{br}</div></section></div>\
         <h3 class=\"mx-h3\">{t3}</h3><ul class=\"mx-pop\">{pop}</ul>\
         <form class=\"mx-cmp\" action=\"/matchups\" method=\"get\" data-champs=\"{names}\"><h3>{t4}</h3><label><span class=\"sr-only\">{ch}</span><input id=\"hm-a\" class=\"a-input\" name=\"a\" list=\"hm-list\" autocomplete=\"off\" placeholder=\"{ch}\"></label><i>vs</i><label><span class=\"sr-only\">{op}</span><input id=\"hm-b\" class=\"a-input\" name=\"b\" list=\"hm-list\" autocomplete=\"off\" placeholder=\"{op}\"></label><button class=\"a-btn primary\" type=\"submit\">{go}</button><datalist id=\"hm-list\">{options}</datalist><p class=\"mx-err\" hidden></p></form></section>"
    )
}

/// ecart d'or moyen (minute, or, niveau) vu d'un champion, de 5 a 25 min : une colonne par palier, verte au-dessus de
/// zero, rouge au-dessous, la valeur au bout. `na`, `nb` deja echappes.
pub(super) fn gold_chart(ph: &[(f64, f64, f64)], na: &str, nb: &str) -> String {
    if ph.len() < 3 {
        return String::new();
    }
    let (w, h, top, bot) = (560.0, 300.0, 34.0, 34.0);
    let hi = ph.iter().map(|p| p.1).fold(0.0, f64::max);
    let lo = ph.iter().map(|p| p.1).fold(0.0, f64::min);
    // place pour une valeur ecrite sous une colonne negative
    let bot = if lo < 0.0 { bot + 24.0 } else { bot };
    let y = |v: f64| top + (h - top - bot) * (hi - v) / (hi - lo).max(1.0);
    let step = w / ph.len() as f64;
    let cols: String = ph
        .iter()
        .enumerate()
        .map(|(i, p)| {
            let (x, y0, y1) = (step * (i as f64 + 0.5), y(0.0), y(p.1));
            let (a, b) = if y1 < y0 { (y1, y0) } else { (y0, y1) };
            format!(
                "<rect class=\"{}\" x=\"{:.1}\" y=\"{a:.1}\" width=\"56\" height=\"{:.1}\" rx=\"3\"/><text class=\"v {}\" x=\"{x:.1}\" y=\"{:.1}\">{}</text><text class=\"m\" x=\"{x:.1}\" y=\"{:.1}\">{} min</text>",
                if p.1 < 0.0 { "dn" } else { "up" },
                x - 28.0,
                (b - a).max(2.0),
                if p.1 < 0.0 { "dn" } else { "up" },
                if p.1 < 0.0 { b + 20.0 } else { a - 9.0 },
                signed(p.1),
                h - 8.0,
                p.0 as i64
            )
        })
        .collect();
    let z = y(0.0);
    let title = tx("Écart d'or moyen par minute", "Average gold difference by minute");
    let sub = l!("Avance de {na} sur {nb} de 5 à 25 minutes", "{na}'s lead over {nb} from 5 to 25 minutes");
    let aria = l!("Écart d'or de {na} : {}", "{na} gold difference: {}", ph.iter().map(|p| format!("{} min {}", p.0 as i64, signed(p.1))).collect::<Vec<_>>().join(", "));
    format!("<figure class=\"gc\"><figcaption><b>{title}</b><small>{sub}</small></figcaption><svg viewBox=\"0 0 {w} {h}\" role=\"img\" aria-label=\"{aria}\"><line x1=\"0\" x2=\"{w}\" y1=\"{z:.1}\" y2=\"{z:.1}\"/>{cols}</svg></figure>")
}

// ---------------------------------------------------------------- champions les plus joues

/// une colonne par poste, a la teinte du poste : le plus joue en image, les quatre suivants en lignes
fn roles_band(app: &App, picked: &[&Value], lead: &str, after: &str) -> String {
    let games = |c: &Value| l!("{} parties", "{} games", int(f(&c["g"])));
    let cols: String = ROLES
        .iter()
        .filter_map(|(r, rn)| {
            let l: Vec<&Value> = picked.iter().copied().filter(|c| s(&c["role"]) == *r).take(5).collect();
            let (c, rest) = l.split_first()?;
            let wr = |c: &Value| format!("<span class=\"num {}\">{}</span>", wr_class(f(&c["wr"]), f(&c["g"])), pct(f(&c["wr"])));
            let li: String = rest.iter().map(|c| format!("<li><a href=\"/champion/{}\">{}<span><b>{}</b><small class=\"num\">{}</small></span>{}</a></li>", esc(s(&c["key"])), icon("champion", s(&c["champ"]), 40, ""), esc(s(&c["name"])), games(c), wr(c))).collect();
            Some(format!(
                "<li style=\"--h:{}\"><h3>{}{}</h3><a class=\"ro-1\" href=\"/champion/{}\">{}<span><b>{}</b><small class=\"num\">{}</small></span>{}</a><ol start=\"2\">{li}</ol></li>",
                role_tone(r),
                role_svg(r),
                if *r == "BOTTOM" { "ADC" } else { rn },
                esc(s(&c["key"])),
                tile_img(app.dd.champ_by_id(s(&c["champ"])).key),
                esc(s(&c["name"])),
                games(c),
                wr(c)
            ))
        })
        .collect();
    format!("<section class=\"band ro\" id=\"joues\" style=\"--h:328\" aria-labelledby=\"joues-t\"><header class=\"band-h\"><h2 id=\"joues-t\">{}</h2><p>{lead}</p></header><ul class=\"ro-g\">{cols}</ul><div class=\"ro-a\">{after}</div></section>", h_picked())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn textes_en_anglais() {
        crate::i18n::sync_scope(true, || {
            assert!(!t_free().contains('é') && !t_ladder().contains('é') && !t_studio().contains('é') && !t_method(200.0).contains('é') && !t_tier().contains('é'));
        });
    }
    #[test]
    fn teintes() {
        assert_eq!((tone("Thresh"), tone("PasUnChampion")), (197, 290));
        assert!(hx("Kaisa", "", "", "x").contains("style=\"--h:282\"") && css_bundle(std::path::Path::new("web")).contains("@layer old {"));
    }
    #[test]
    fn colonnes_or() {
        let g = gold_chart(&[(5.0, -55.0, 0.0), (10.0, -34.0, 0.0), (15.0, 38.0, -0.1), (20.0, 387.0, 0.0), (25.0, 830.0, 0.0)], "Kai'Sa", "Ezreal");
        assert_eq!((g.matches("<rect class=\"dn\"").count(), g.matches("<rect class=\"up\"").count()), (2, 3));
        assert!(g.contains(">+830<") && g.contains(">-55<") && gold_chart(&[(5.0, 1.0, 0.0)], "a", "b").is_empty());
    }
}
