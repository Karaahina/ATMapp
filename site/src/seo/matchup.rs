//! /matchup/{a}-vs-{b}/{role} (une page par paire et par poste, ordre alphabetique) et la page /matchups.
//! Les phrases changent avec les donnees (duel serre ou tranche, avance d'or tot ou tard) et, a donnees de meme
//! forme, entre plusieurs tournures choisies par la paire : deux pages ne se lisent pas comme un publipostage.
//! Les conseils ne sortent que s'ils ont du sens : phase de voie (niveaux 1 a 10), assez de duels, une part de
//! kills nette (hors 45-55 %), jamais un ordre de competences ou un depart sous le winrate moyen du champion.

use super::*;
use crate::i18n::en;
use axum::extract::Path;

/// parties de voie minimales, patch actuel + precedent (tier::WINDOW), pour qu'un matchup soit indexe et dans le
/// sitemap. 16/12/2026 : 1 000 sur un seul patch ne laissait que 3 paires ; a 250 parties, l'intervalle a 95 % fait
/// environ ±6 points et la page l'ecrit (t_margin).
pub(crate) const MU_MIN: f64 = 250.0;
/// au plus tant de matchups indexes, les plus joues (ledger 2026-12-12 : environ 200 pour commencer)
pub(crate) const INDEX_MAX: usize = 200;
/// kills minimum dans une tranche de niveaux pour l'afficher dans le tableau
const DUEL_MIN: f64 = 12.0;
/// kills minimum dans une tranche de niveaux pour en tirer une phrase ou un conseil
const DUEL_RULE_MIN: f64 = 100.0;
/// tranches de niveaux de la phase de voie (au-dela, ce sont des combats d'equipe)
const LANE_BANDS: [&str; 4] = ["1-2", "3-5", "6-8", "9-10"];
/// parties minimales pour conseiller un depart ou un ordre de competences
const TIP_MIN: f64 = 100.0;
const ROLE_KEYS: [&str; 5] = ["TOP", "JUNGLE", "MIDDLE", "BOTTOM", "UTILITY"];

// ---------------------------------------------------------------- textes

/// poste dans une phrase : « en mid », « en bot »
fn rw(role: &str) -> &'static str {
    match role {
        "TOP" => "top",
        "JUNGLE" => "jungle",
        "MIDDLE" => "mid",
        "BOTTOM" => "bot",
        _ => "support",
    }
}
/// poste dans un titre : « ADC », ce que les joueurs tapent
fn rt(role: &str) -> &'static str {
    if role == "BOTTOM" {
        "ADC"
    } else {
        rw(role)
    }
}
/// poste apres un verbe : « en mid », « in mid lane »
fn rin(role: &str) -> String {
    if !en() {
        return format!("en {}", rw(role));
    }
    match role {
        "TOP" => "in top lane",
        "JUNGLE" => "in the jungle",
        "MIDDLE" => "in mid lane",
        "BOTTOM" => "in bot lane",
        _ => "as support",
    }
    .into()
}
/// tournure choisie par la paire (stable d'une relecture a l'autre) parmi n
fn pick(seed: &str, n: usize) -> usize {
    let mut h: u64 = 0xcbf29ce484222325;
    for b in seed.bytes() {
        h ^= b as u64;
        h = h.wrapping_mul(0x100000001b3);
    }
    (h % n as u64) as usize
}
/// nom court pour un titre trop long : « Nunu et Willump » -> « Nunu », « Maître Yi » -> « Yi »
fn short(n: &str) -> &str {
    let w: Vec<&str> = n.split_whitespace().collect();
    match w.as_slice() {
        [first, ..] if w.len() > 1 && (first.ends_with('.') || *first == "Maître" || *first == "Master") => w.last().copied().unwrap_or(n),
        [first, ..] => first,
        _ => n,
    }
}
fn t_title(a: &str, b: &str, role: &str) -> String {
    let r = rt(role);
    if en() {
        return [format!("{a} vs {b} {r}: win rate and gold | ATMapp"), format!("{} vs {} {r}: win rate and gold | ATMapp", short(a), short(b)), format!("{} vs {} {r}: win rate | ATMapp", short(a), short(b))]
            .into_iter()
            .find(|t| t.chars().count() <= 60)
            .unwrap_or_else(|| format!("{} vs {} | ATMapp", short(a), short(b)));
    }
    [format!("{a} vs {b} {r} : winrate et or | ATMapp"), format!("{} vs {} {r} : winrate et or | ATMapp", short(a), short(b)), format!("{} vs {} {r} : winrate | ATMapp", short(a), short(b))]
        .into_iter()
        .find(|t| t.chars().count() <= 60)
        .unwrap_or_else(|| format!("{} vs {} | ATMapp", short(a), short(b)))
}
/// meta : qui gagne, puis un fait propre a la paire (or a 15 min, palier de duels, premier kill)
fn t_desc(a: &str, b: &str, role: &str, wr: f64, g: f64, sc: &str, tails: &[String]) -> String {
    let head = l!("{a} gagne {} contre {b} en {} sur {} parties ({sc}).", "{a} has a {} win rate vs {b} {} over {} games ({sc}).", pct(wr), if en() { rin(role) } else { rw(role).into() }, int(g));
    tails.iter().map(|t| format!("{head} {t}")).chain(std::iter::once(head.clone())).find(|d| d.chars().count() <= 155).unwrap_or(head)
}
fn t_h1(a: &str, b: &str, role: &str) -> String {
    format!("{a} vs {b} {}", rin(role))
}
/// qui gagne, de combien, sur combien de parties (du : « des patchs 14.24 à 16.24 cumulés, tous rangs »),
/// puis l'or a 15 min et le premier kill
fn t_answer_raw(a: &str, b: &str, role: &str, wr: f64, g: f64, du: &str, gold: &[(i64, f64, f64)], fb: Option<f64>) -> String {
    if en() {
        return t_answer_en(a, b, role, wr, g, du, gold, fb);
    }
    let r = rw(role);
    let v = pick(&format!("{a}{b}"), 2);
    let (w, l, ww) = if wr >= 50.0 { (a, b, wr) } else { (b, a, 100.0 - wr) };
    let d = ww - 50.0;
    let (pg, gg) = (pct(wr), int(g));
    // or a 15 min du point de vue du gagnant de la partie
    let wg = at(gold, 15).map(|x| if w == a { x } else { -x }).unwrap_or(0.0);
    let mut s = if d < 1.0 && wg.abs() >= 300.0 {
        format!("Le duel {a} contre {b} en {r} finit presque à égalité : {a} gagne {pg} des {gg} parties classées {du}.")
    } else if d < 1.0 {
        [format!("{a} et {b} se valent en {r} : {a} gagne {pg} des {gg} parties classées {du} en face-à-face."), format!("Pas de favori entre {a} et {b} en {r} : {pg} de victoires pour {a} sur {gg} parties classées {du}.")][v].clone()
    } else if d >= 6.0 {
        format!("{l} souffre contre {w} en {r} : {} de victoires seulement sur {gg} parties classées {du}.", pct(100.0 - ww))
    } else if d >= 3.0 {
        [format!("{w} bat {l} en {r} dans {} des {gg} parties classées {du}.", pct(ww)), format!("Avantage {w} contre {l} en {r} : {} de victoires sur {gg} parties classées {du}.", pct(ww))][v].clone()
    } else if wg >= 150.0 {
        format!("{w} mène la lane et la partie contre {l} en {r} : {} de victoires sur {gg} parties classées {du}.", pct(ww))
    } else if wg <= -150.0 {
        format!("Malgré une lane plus difficile, {w} gagne {} de ses parties contre {l} en {r} ({gg} parties classées {du}).", pct(ww))
    } else {
        [format!("{w} prend un léger avantage sur {l} en {r}, avec {} de victoires sur {gg} parties classées {du}.", pct(ww)), format!("Sur {gg} parties classées {du}, {w} gagne {} de ses duels contre {l} en {r}, un petit avantage.", pct(ww))][v].clone()
    };
    if let Some(x) = at(gold, 15) {
        let (lead, other) = if x >= 0.0 { (a, b) } else { (b, a) };
        let ax = x.abs();
        s.push(' ');
        if ax < 10.0 {
            s.push_str("À 15 minutes, les deux champions ont le même or.");
        } else if ax < 150.0 {
            s.push_str(&[format!("À 15 minutes, l'or reste serré : {lead} n'a que {} d'avance.", pieces(ax)), format!("L'écart d'or reste faible à 15 minutes ({} pour {lead}).", pieces(ax))][v]);
        } else if lead == w || d < 1.0 {
            s.push_str(&format!("{lead} sort de la phase de lane avec {} d'avance à 15 minutes", pieces(ax)));
            match at(gold, 25) {
                Some(y) if y.signum() != x.signum() && y.abs() >= 10.0 => s.push_str(&format!(", puis {other} repasse devant à 25 minutes.")),
                Some(y) if y.abs() > ax + 150.0 => s.push_str(&format!(" et l'écart monte à {} à 25 minutes.", int(y.abs()))),
                Some(y) if y.abs() < ax - 150.0 => s.push_str(&format!(", mais l'écart retombe à {} à 25 minutes.", int(y.abs()))),
                _ => s.push('.'),
            }
        } else {
            s.push_str(&format!("{lead} a pourtant {} d'avance à 15 minutes, mais {w} gagne plus souvent la partie : son avantage arrive après la lane.", pieces(ax)));
        }
    }
    // premier kill : seulement quand un cote le prend nettement
    if let Some(p) = fb {
        let (fw, fp) = if p >= 50.0 { (a, p) } else { (b, 100.0 - p) };
        if fp >= 55.0 {
            s.push(' ');
            s.push_str(&[format!("{fw} signe le premier kill du duel dans {} des parties où l'un tue l'autre.", pct(fp)), format!("Le premier kill entre les deux revient à {fw} dans {} des cas.", pct(fp))][v]);
        }
    }
    s
}
/// t_answer_raw en anglais (memes cas, memes chiffres)
fn t_answer_en(a: &str, b: &str, role: &str, wr: f64, g: f64, du: &str, gold: &[(i64, f64, f64)], fb: Option<f64>) -> String {
    let r = rin(role);
    let v = pick(&format!("{a}{b}"), 2);
    let (w, l, ww) = if wr >= 50.0 { (a, b, wr) } else { (b, a, 100.0 - wr) };
    let d = ww - 50.0;
    let (pg, gg) = (pct(wr), int(g));
    let wg = at(gold, 15).map(|x| if w == a { x } else { -x }).unwrap_or(0.0);
    let mut s = if d < 1.0 && wg.abs() >= 300.0 {
        format!("{a} vs {b} {r} is close to even: {a} wins {pg} of {gg} ranked games {du}.")
    } else if d < 1.0 {
        [format!("{a} and {b} are evenly matched {r}: {a} wins {pg} of {gg} head-to-head ranked games {du}."), format!("Neither {a} nor {b} is favored {r}: {a} has a {pg} win rate over {gg} ranked games {du}.")][v].clone()
    } else if d >= 6.0 {
        format!("{l} struggles against {w} {r}, winning only {} of {gg} ranked games {du}.", pct(100.0 - ww))
    } else if d >= 3.0 {
        [format!("{w} beats {l} {r} in {} of {gg} ranked games {du}.", pct(ww)), format!("{w} has the edge over {l} {r}: a {} win rate over {gg} ranked games {du}.", pct(ww))][v].clone()
    } else if wg >= 150.0 {
        format!("{w} leads the lane and the game against {l} {r}: a {} win rate over {gg} ranked games {du}.", pct(ww))
    } else if wg <= -150.0 {
        format!("{w} still wins {} of games against {l} {r} despite a tougher lane ({gg} ranked games {du}).", pct(ww))
    } else {
        [format!("{w} has a slight edge over {l} {r}, with a {} win rate over {gg} ranked games {du}.", pct(ww)), format!("Over {gg} ranked games {du}, {w} wins {} of games against {l} {r}, a small edge.", pct(ww))][v].clone()
    };
    if let Some(x) = at(gold, 15) {
        let (lead, other) = if x >= 0.0 { (a, b) } else { (b, a) };
        let ax = x.abs();
        s.push(' ');
        if ax < 10.0 {
            s.push_str("At 15 minutes, both champions have the same gold.");
        } else if ax < 150.0 {
            s.push_str(&[format!("Gold stays close at 15 minutes: {lead} is only {} ahead.", pieces(ax)), format!("The gold gap at 15 minutes is small ({} for {lead}).", pieces(ax))][v]);
        } else if lead == w || d < 1.0 {
            s.push_str(&format!("{lead} comes out of the laning phase {} ahead at 15 minutes", pieces(ax)));
            match at(gold, 25) {
                Some(y) if y.signum() != x.signum() && y.abs() >= 10.0 => s.push_str(&format!(", then {other} pulls ahead by 25 minutes.")),
                Some(y) if y.abs() > ax + 150.0 => s.push_str(&format!(" and the gap grows to {} by 25 minutes.", pieces(y))),
                Some(y) if y.abs() < ax - 150.0 => s.push_str(&format!(", but the gap shrinks to {} by 25 minutes.", pieces(y))),
                _ => s.push('.'),
            }
        } else {
            s.push_str(&format!("{lead} is {} ahead at 15 minutes, yet {w} wins more games: {w}'s edge comes after laning.", pieces(ax)));
        }
    }
    if let Some(p) = fb {
        let (fw, fp) = if p >= 50.0 { (a, p) } else { (b, 100.0 - p) };
        if fp >= 55.0 {
            s.push(' ');
            s.push_str(&[format!("{fw} gets the first kill in {} of games where one of them kills the other.", pct(fp)), format!("The first kill between them goes to {fw} {} of the time.", pct(fp))][v]);
        }
    }
    s
}
/// marge du winrate (intervalle de Wilson a 95 %) : la taille de l'echantillon dit combien croire le chiffre
fn t_margin(a: &str, wr: f64, g: f64) -> String {
    let w = wr * g / 100.0;
    let (lo, hi) = (crate::tier::wilson_lb(w, g), 100.0 - crate::tier::wilson_lb(g - w, g));
    if en() {
        return format!("Over {} games, {a}'s true win rate sits between {} and {} (95% confidence interval).", int(g), pct(lo), pct(hi));
    }
    format!("Sur {} parties, le winrate réel {} se situe entre {} et {} (intervalle de confiance à 95 %).", int(g), de_(a), pct(lo), pct(hi))
}
/// meme texte, en jungle on parle du debut de partie et pas de la lane
fn t_answer(a: &str, b: &str, role: &str, wr: f64, g: f64, du: &str, gold: &[(i64, f64, f64)], fb: Option<f64>) -> String {
    jungle(t_answer_raw(a, b, role, wr, g, du, gold, fb), role)
}
fn jungle(t: String, role: &str) -> String {
    if role != "JUNGLE" {
        return t;
    }
    if en() {
        return [
            ("comes out of the laning phase", "comes out of the early game"),
            ("a tougher lane", "a tougher early game"),
            ("leads the lane and the game", "leads the early game and wins more often"),
            ("after laning", "after the early game"),
            ("Play the lane safe", "Play the early game safe"),
            ("your lane lead", "your early lead"),
            ("Hold the lane", "Hold on"),
            ("lane duels", "early-game duels"),
            ("laning phase", "early game"),
            ("the lane", "the early game"),
        ]
        .iter()
        .fold(t, |t, (p, q)| t.replace(p, q));
    }
    [
        ("sort de la phase de lane", "sort du début de partie"),
        ("une lane plus difficile", "un début de partie plus difficile"),
        ("mène la lane et la partie", "mène le début de partie et gagne plus souvent"),
        ("après la lane", "après le début de partie"),
        ("Jouez la lane sans forcer", "Jouez le début de partie sans forcer"),
        ("l'avance de lane", "l'avance du début de partie"),
        ("Tenez la lane", "Tenez bon"),
        ("duels de voie", "duels de début de partie"),
        ("phase de voie", "début de partie"),
        ("la lane", "le début de partie"),
    ]
    .iter()
    .fold(t, |t, (p, q)| t.replace(p, q))
}
/// « 1 pièce d'or », « 70 pièces d'or »
fn pieces(x: f64) -> String {
    let r = x.abs().round();
    if en() {
        return format!("{} gold", int(r));
    }
    format!("{} pièce{} d'or", int(r), if r >= 2.0 { "s" } else { "" })
}
fn h_gold(a: &str, b: &str) -> String {
    l!("Écart d'or et de niveau entre {a} et {b}, <em>de 5 à 25 minutes</em>", "{a} vs {b} gold and level diff, <em>5 to 25 minutes</em>")
}
fn t_gold(a: &str, b: &str, n: f64, gold: &[(i64, f64, f64)]) -> String {
    let v = pick(&format!("{b}{a}"), 3);
    if en() {
        return t_gold_en(a, b, n, gold, v);
    }
    let mut s = String::from("<p>");
    s.push_str(&[
        format!("Relevés à 5, 10, 15, 20 et 25 minutes sur les {} parties dont nous avons la chronologie. Un chiffre positif veut dire que {a} est devant.", int(n)),
        format!("Les {} parties dont nous avons la chronologie donnent l'écart toutes les cinq minutes, du point de vue de {a} : positif quand {a} mène.", int(n)),
        format!("Écart vu côté {a}, mesuré toutes les cinq minutes sur {} chronologies de parties ; un chiffre négatif signifie que {b} est devant.", int(n)),
    ][v]);
    let first = gold.iter().find(|x| x.1.abs() >= 10.0);
    let flip = first.and_then(|f0| gold.iter().find(|x| x.0 > f0.0 && x.1.abs() >= 10.0 && x.1.signum() != f0.1.signum()).map(|x| (f0, x)));
    if let Some((f0, x)) = flip {
        let (p, q) = if f0.1 > 0.0 { (a, b) } else { (b, a) };
        s.push_str(&format!(" {p} est devant à {} minutes, puis {q} prend l'avantage à partir de {} minutes.", f0.0, x.0));
    } else if let Some(pk) = gold.iter().max_by(|x, y| x.1.abs().total_cmp(&y.1.abs())).filter(|x| x.1.abs() >= 10.0) {
        let lead = if pk.1 > 0.0 { a } else { b };
        s.push_str(&[format!(" L'avance de {lead} culmine à {} minutes : {}.", pk.0, pieces(pk.1)), format!(" Le plus gros écart tombe à {} minutes, {} pour {lead}.", pk.0, pieces(pk.1))][v % 2]);
        if pk.2.abs() >= 0.3 {
            s.push_str(&format!(" {lead} a alors {} niveau d'avance en moyenne.", nf1(pk.2.abs())));
        }
    }
    s.push_str("</p>");
    s
}
fn t_gold_en(a: &str, b: &str, n: f64, gold: &[(i64, f64, f64)], v: usize) -> String {
    let mut s = String::from("<p>");
    s.push_str(&[
        format!("Measured at 5, 10, 15, 20 and 25 minutes over the {} games we have a timeline for. A positive number means {a} is ahead.", int(n)),
        format!("The {} games with a timeline give the gap every five minutes from {a}'s side: positive when {a} is ahead.", int(n)),
        format!("Gap seen from {a}'s side, measured every five minutes over {} game timelines; a negative number means {b} is ahead.", int(n)),
    ][v]);
    let first = gold.iter().find(|x| x.1.abs() >= 10.0);
    let flip = first.and_then(|f0| gold.iter().find(|x| x.0 > f0.0 && x.1.abs() >= 10.0 && x.1.signum() != f0.1.signum()).map(|x| (f0, x)));
    if let Some((f0, x)) = flip {
        let (p, q) = if f0.1 > 0.0 { (a, b) } else { (b, a) };
        s.push_str(&format!(" {p} is ahead at {} minutes, then {q} takes over from {} minutes on.", f0.0, x.0));
    } else if let Some(pk) = gold.iter().max_by(|x, y| x.1.abs().total_cmp(&y.1.abs())).filter(|x| x.1.abs() >= 10.0) {
        let lead = if pk.1 > 0.0 { a } else { b };
        s.push_str(&[format!(" {lead}'s lead peaks at {} minutes: {}.", pk.0, pieces(pk.1)), format!(" The biggest gap comes at {} minutes, {} for {lead}.", pk.0, pieces(pk.1))][v % 2]);
        if pk.2.abs() >= 0.3 {
            s.push_str(&format!(" {lead} is then {} levels ahead on average.", nf1(pk.2.abs())));
        }
    }
    s.push_str("</p>");
    s
}
/// mot court de l'en-tete du duel, tire du taux de victoire
fn t_verdict(a: &str, b: &str, wr: f64) -> String {
    let (w, ww) = if wr >= 50.0 { (a, wr) } else { (b, 100.0 - wr) };
    if en() {
        return match ww - 50.0 {
            d if d < 1.0 => "Even matchup".into(),
            d if d < 3.0 => format!("Slight edge to {w}"),
            d if d < 6.0 => format!("Edge to {w}"),
            _ => format!("{w} dominates"),
        };
    }
    match ww - 50.0 {
        d if d < 1.0 => "Duel équilibré".into(),
        d if d < 3.0 => format!("Léger avantage {w}"),
        d if d < 6.0 => format!("Avantage {w}"),
        _ => format!("{w} domine"),
    }
}
fn wr_of(a: &str) -> String {
    if en() { format!("{a} win rate") } else { format!("Taux de victoire {}", de_(a)) }
}
fn tile_gold(a: &str) -> String {
    if en() {
        return format!("{a} gold diff at 15 min");
    }
    format!("Or {} à 15 min", de_(a))
}
fn tile_lvl(a: &str) -> String {
    if en() {
        return format!("{a} level diff at 15 min");
    }
    format!("Niveaux {} à 15 min", de_(a))
}
fn tile_games() -> &'static str {
    t("Parties du duel", "Games in this matchup")
}
fn tile_fb() -> &'static str {
    t("Premier kill du duel", "First kill between them")
}
/// titre d'une section du duel : la question en blanc, le reste a la teinte de la section
fn h_when() -> &'static str {
    t("Qui gagne le duel, <em>et à quel moment</em>", "Who wins the matchup, <em>and when</em>")
}
/// ancres de la page, sous l'en-tete
fn nav_labels() -> [(&'static str, &'static str); 6] {
    [
        ("quand", t("Qui gagne et quand", "Who wins and when")),
        ("builds", t("Runes et builds", "Runes and builds")),
        ("or", t("Or et niveaux", "Gold and levels")),
        ("fiche", t("Fiche du patch", "Patch stats")),
        ("counters", "Counters"),
        ("replays", "Replays"),
    ]
}
fn h_duels(a: &str, b: &str) -> String {
    l!("Kills entre {a} et {b} <em>selon le niveau de {a}</em>", "Kills between {a} and {b} <em>by {a}'s level</em>")
}
/// lecture des duels de la phase de voie (niveaux 1 a 10, tranches assez fournies) : (niveaux, part de kills de `a`)
fn t_duels(a: &str, b: &str, d: &[(String, f64, f64, f64)]) -> String {
    let lane: Vec<&(String, f64, f64, f64)> = d.iter().filter(|x| LANE_BANDS.contains(&x.0.as_str()) && x.2 + x.3 >= DUEL_RULE_MIN).collect();
    let (Some(best), Some(worst)) = (lane.iter().max_by(|x, y| x.1.total_cmp(&y.1)), lane.iter().min_by(|x, y| x.1.total_cmp(&y.1))) else { return String::new() };
    let (bl, wl) = (band(&best.0), band(&worst.0));
    if en() {
        let p = if best.1 < 55.0 && worst.1 > 45.0 {
            format!("No level range decides it between {a} and {b} from level 1 to 10: {a} gets between {} and {} of the kills depending on level.", pct(worst.1), pct(best.1))
        } else if worst.1 >= 50.0 {
            format!("{a} wins most lane duels, especially at levels {bl}, with {} of the kills.", pct(best.1))
        } else if best.1 <= 50.0 {
            format!("{b} wins most lane duels from level 1 to 10. The gap is widest at levels {wl}, where {a} gets only {} of the kills.", pct(worst.1))
        } else if best.1 >= 55.0 && worst.1 <= 45.0 {
            format!("{a} has the upper hand at levels {bl} with {} of the kills. {b} takes over at levels {wl}, where {a} drops to {}.", pct(best.1), pct(worst.1))
        } else if best.1 >= 55.0 {
            format!("The clearest swing is at levels {bl}: {a} gets {} of the kills there.", pct(best.1))
        } else {
            format!("The clearest swing is at levels {wl}: {a} gets only {} of the kills there.", pct(worst.1))
        };
        return format!("<p>{p}</p>");
    }
    let p = if best.1 < 55.0 && worst.1 > 45.0 {
        format!("Aucun palier ne tranche entre {a} et {b} de niveau 1 à 10 : {a} prend entre {} et {} des kills selon le niveau.", pct(worst.1), pct(best.1))
    } else if worst.1 >= 50.0 {
        format!("{a} gagne la majorité des duels de voie, surtout aux niveaux {bl}, avec {} des kills.", pct(best.1))
    } else if best.1 <= 50.0 {
        format!("{b} gagne la majorité des duels de voie du niveau 1 au niveau 10. L'écart est le plus grand aux niveaux {wl}, où {a} ne prend que {} des kills.", pct(worst.1))
    } else if best.1 >= 55.0 && worst.1 <= 45.0 {
        format!("{a} prend le dessus aux niveaux {bl} avec {} des kills. {b} reprend la main aux niveaux {wl}, où {a} tombe à {}.", pct(best.1), pct(worst.1))
    } else if best.1 >= 55.0 {
        format!("Le palier le plus net est aux niveaux {bl} : {a} y prend {} des kills.", pct(best.1))
    } else {
        format!("Le palier le plus net est aux niveaux {wl} : {a} n'y prend que {} des kills.", pct(worst.1))
    };
    format!("<p>{p}</p>")
}
/// « 1-2 » -> « 1 et 2 », « 3-5 » -> « 3 à 5 »
fn band(l: &str) -> String {
    match l.split_once('-') {
        Some((a, b)) if b.parse::<i64>().ok() == a.parse::<i64>().ok().map(|x| x + 1) => l!("{a} et {b}", "{a} and {b}"),
        Some((a, b)) => l!("{a} à {b}", "{a} to {b}"),
        None => l.to_string(),
    }
}
fn t_rune(v: usize, who: &str, vs: &str, role: &str, k0: &str, pick: f64, wr: f64, g: f64, usual: &str) -> String {
    if en() {
        return if usual.is_empty() || usual == k0 {
            [
                format!("{who} keeps the usual keystone, {k0}, in {} of the {} games recorded against {vs} ({} win rate).", pct(pick), int(g), pct(wr)),
                format!("No rune change here: {k0} stays {who}'s pick in this matchup, taken in {} of {} recorded games ({} win rate).", pct(pick), int(g), pct(wr)),
            ][v]
                .clone()
        } else {
            format!("Against {vs}, {who} mostly takes {k0} ({} of {} recorded games, {} win rate), while {who}'s most played keystone {} is {usual}.", pct(pick), int(g), pct(wr), rin(role))
        };
    }
    if usual.is_empty() || usual == k0 {
        [
            format!("{who} garde sa rune habituelle, {k0}, dans {} des {} parties relevées contre {vs} ({} de victoires).", pct(pick), int(g), pct(wr)),
            format!("Rien ne change côté runes : {k0} reste le choix {} dans ce duel, pris dans {} des {} parties relevées ({} de victoires).", de_(who), pct(pick), int(g), pct(wr)),
        ][v]
            .clone()
    } else {
        format!("Contre {vs}, {who} prend surtout {k0} ({} des {} parties relevées, {} de victoires), alors que sa rune la plus jouée en {} est {usual}.", pct(pick), int(g), pct(wr), rw(role))
    }
}
/// « de X » (elide() corrige ensuite « de Ahri » en « d'Ahri »)
fn de_(n: &str) -> String {
    format!("de {n}")
}
fn t_items(v: usize, i0: &str, p0: f64, ib: &str, wb: f64, gb: f64) -> String {
    if en() {
        return if i0 == ib {
            format!("{i0} is both the most built item ({} of games) and the one that wins most ({} win rate).", pct(p0), pct(wb))
        } else {
            [
                format!("The most built item is {i0} ({} of games). The one that wins most is {ib}, with a {} win rate over {} games.", pct(p0), pct(wb), int(gb)),
                format!("{ib} brings the most wins ({} over {} games), ahead of {i0}, which is built in {} of games.", pct(wb), int(gb), pct(p0)),
            ][v]
                .clone()
        };
    }
    if i0 == ib {
        format!("{i0} est à la fois l'objet le plus construit ({} des parties) et celui qui gagne le plus ({} de victoires).", pct(p0), pct(wb))
    } else {
        [
            format!("L'objet le plus construit est {i0} ({} des parties). Celui qui gagne le plus est {ib}, avec {} de victoires sur {} parties.", pct(p0), pct(wb), int(gb)),
            format!("{ib} rapporte le plus de victoires ({} sur {} parties), devant {i0}, pourtant construit dans {} des parties.", pct(wb), int(gb), pct(p0)),
        ][v]
            .clone()
    }
}
fn h_play(x: &str, y: &str) -> String {
    l!("Comment jouer {x} contre {y}", "How to play {x} vs {y}")
}
fn tip_duel_good(v: usize, y: &str, lv: &str, share: f64, k: f64) -> String {
    if en() {
        return [
            format!("Look for trades at levels {lv}: that's where you win the most fights against {y} ({} of {} kills).", pct(share), int(k)),
            format!("Your window: levels {lv}, with {} of the {} kills in the matchup against {y}.", pct(share), int(k)),
            format!("Force fights at levels {lv}, where {y} loses the most ({} of {} kills go your way).", pct(share), int(k)),
        ][v % 3]
            .clone();
    }
    [
        format!("Cherchez les échanges aux niveaux {lv} : c'est là que vous gagnez le plus de duels contre {y} ({} des {} kills).", pct(share), int(k)),
        format!("Votre fenêtre : niveaux {lv}, avec {} des {} kills du duel contre {y}.", pct(share), int(k)),
        format!("Forcez le combat aux niveaux {lv}, le palier où {y} perd le plus ({} des {} kills pour vous).", pct(share), int(k)),
    ][v % 3]
        .clone()
}
fn tip_duel_none(y: &str, lv: &str, share: f64, k: f64) -> String {
    if en() {
        return format!("Play the lane safe: {y} wins most kills at every level range of the laning phase, and the worst stretch is levels {lv} ({} for you over {} kills).", pct(share), int(k));
    }
    format!("Jouez la lane sans forcer : {y} gagne la majorité des kills à chaque palier de la phase de voie, et le pire moment est aux niveaux {lv} ({} pour vous sur {} kills).", pct(share), int(k))
}
fn tip_duel_bad(v: usize, y: &str, lv: &str, share: f64, k: f64) -> String {
    if en() {
        return [
            format!("Back off at levels {lv}, where {y} wins {} of the {} kills.", pct(100.0 - share), int(k)),
            format!("At levels {lv}, {y} gets {} of the {} kills: play away from the wave.", pct(100.0 - share), int(k)),
            format!("Careful at levels {lv}: out of {} kills, {} go to {y}.", int(k), pct(100.0 - share)),
        ][v % 3]
            .clone();
    }
    [
        format!("Reculez aux niveaux {lv}, où {y} remporte {} des {} kills.", pct(100.0 - share), int(k)),
        format!("Aux niveaux {lv}, {y} prend {} des {} kills : jouez loin de la vague.", pct(100.0 - share), int(k)),
        format!("Méfiance aux niveaux {lv} : sur {} kills, {} reviennent à {y}.", int(k), pct(100.0 - share)),
    ][v % 3]
        .clone()
}
fn tip_gold(x: &str, g10: f64, g20: Option<f64>) -> Option<String> {
    if en() {
        return if g10 >= 150.0 {
            Some(format!("Make your lane lead count: {x} averages {} more at 10 minutes.", pieces(g10)))
        } else if g10 <= -150.0 {
            Some(match g20 {
                Some(y) if y >= -10.0 => format!("Hold the lane: {x} is {} behind at 10 minutes but catches up by 20 minutes.", pieces(g10)),
                Some(y) if y > g10 + 150.0 => format!("Giving up a little gold is fine: {x} is {} behind at 10 minutes, down to {} by 20 minutes.", pieces(g10), pieces(y)),
                _ => format!("Don't fall further behind than usual: {x} is already {} behind at 10 minutes.", pieces(g10)),
            })
        } else {
            None
        };
    }
    if g10 >= 150.0 {
        Some(format!("Convertissez l'avance de lane : {x} a en moyenne {} de plus à 10 minutes.", pieces(g10)))
    } else if g10 <= -150.0 {
        Some(match g20 {
            Some(y) if y >= -10.0 => format!("Tenez la lane : {x} a {} de retard à 10 minutes mais revient à hauteur à 20 minutes.", pieces(g10)),
            Some(y) if y > g10 + 150.0 => format!("Acceptez de céder un peu d'or : {x} a {} de retard à 10 minutes, ramené à {} à 20 minutes.", pieces(g10), int(-y)),
            _ => format!("Évitez de perdre plus que la moyenne : {x} a déjà {} de retard à 10 minutes.", pieces(g10)),
        })
    } else {
        None
    }
}
fn tip_start(st: &str, wr: f64, g: f64, avg: f64) -> String {
    if en() {
        return format!("Best start by win rate: {st}, at {} over {} games (champion average: {}).", pct(wr), int(g), pct(avg));
    }
    format!("Départ le plus gagnant : {st}, avec {} de victoires sur {} parties (moyenne du champion : {}).", pct(wr), int(g), pct(avg))
}
fn tip_skills(v: usize, x: &str, o: &str, wr: f64, g: f64, avg: f64) -> String {
    if en() {
        return [
            format!("Level your abilities {}: {} win rate over {} games, against {} on average.", order(o), pct(wr), int(g), pct(avg)),
            format!("Going {} wins {} over {} games in this matchup, above {x}'s usual {}.", order(o), pct(wr), int(g), pct(avg)),
            format!("Skill order {}: {} games, {} win rate ({x} average: {}).", order(o), int(g), pct(wr), pct(avg)),
        ][v % 3]
            .clone();
    }
    [
        format!("Montez les compétences dans l'ordre {} : {} de victoires sur {} parties, contre {} en moyenne.", order(o), pct(wr), int(g), pct(avg)),
        format!("L'ordre {} gagne {} sur {} parties dans ce duel, au-dessus des {} habituels de {x}.", order(o), pct(wr), int(g), pct(avg)),
        format!("Côté compétences, {} : {} parties, {} de victoires (moyenne de {x} : {}).", order(o), int(g), pct(wr), pct(avg)),
    ][v % 3]
        .clone()
}
fn h_links(a: &str, b: &str) -> String {
    l!("Builds, counters et autres duels de {a} et {b}", "{a} and {b} builds, counters and other matchups")
}
fn l_build(key: &str, n: &str) -> String {
    l!("<a href=\"/champion/{key}\">Build de {n}</a>", "<a href=\"/champion/{key}\">{n} build</a>")
}
fn l_counters(key: &str, n: &str) -> String {
    l!("<a href=\"/champion/{key}/counters\">Qui counter {n}</a>", "<a href=\"/champion/{key}/counters\">Who counters {n}</a>")
}
fn l_related(path: &str, x: &str, y: &str, role: &str, g: f64) -> String {
    if en() {
        return format!("<a href=\"{path}\">{x} vs {y} {}</a> ({} games)", rin(role), int(g));
    }
    format!("<a href=\"{path}\">{x} vs {y} en {}</a> ({} parties)", rw(role), int(g))
}
// ---------------------------------------------------------------- postes et adresses

/// poste de la paire : celui ou les deux champions sont le plus joues ensemble (taux de pick multiplies)
fn pair_role(t: &Value, a: &str, b: &str) -> &'static str {
    let pr = |k: &str, r: &str| arr(&t["champs"]).iter().find(|c| s(&c["key"]).eq_ignore_ascii_case(k) && s(&c["role"]) == r).map(|c| f(&c["pr"])).unwrap_or(0.0);
    let best = ROLE_KEYS.iter().map(|r| (*r, pr(a, r) * pr(b, r))).max_by(|x, y| x.1.total_cmp(&y.1)).filter(|x| x.1 > 0.0);
    // aucun poste commun : poste principal de a
    best.map(|x| x.0).unwrap_or_else(|| ROLE_KEYS.iter().map(|r| (*r, pr(a, r))).max_by(|x, y| x.1.total_cmp(&y.1)).map(|x| x.0).unwrap_or("MIDDLE"))
}
/// paire dans l'ordre de l'adresse (alphabetique, sans casse)
fn sorted_pair<'a>(a: &'a str, b: &'a str) -> (&'a str, &'a str) {
    if a.to_lowercase() <= b.to_lowercase() {
        (a, b)
    } else {
        (b, a)
    }
}
fn canonical(a: &str, b: &str, role: &str) -> String {
    let (x, y) = sorted_pair(a, b);
    let sl = role_slug(role);
    format!("/matchup/{}-vs-{}/{}", x.to_lowercase(), y.to_lowercase(), if sl.is_empty() { "mid" } else { sl })
}
/// cles des champions classes (une fois chacune)
fn keys(t: &Value) -> Vec<String> {
    let mut seen = std::collections::HashSet::new();
    arr(&t["champs"]).iter().map(|c| s(&c["key"]).to_string()).filter(|k| !k.is_empty() && seen.insert(k.clone())).collect()
}

/// Un matchup indexe : adresse, cles (ordre de l'adresse), poste, parties de voie (tier::pair_at)
#[derive(Clone)]
pub(crate) struct Indexed {
    pub path: String,
    pub a: String,
    pub b: String,
    pub role: &'static str,
    pub g: f64,
}
static INDEXED: std::sync::Mutex<Option<(usize, Arc<Vec<Indexed>>)>> = std::sync::Mutex::new(None);
/// Matchups indexes (sitemap, robots de la page, compte de la page /matchups) : paires avec au moins MU_MIN parties
/// de voie sur la vue par defaut, au poste ou elles se jouent, les INDEX_MAX plus jouees. Recalcule a chaque
/// nouvelle tierlist (relecture des stats).
// ponytail: cle = adresse de la tierlist en memoire ; passer a un numero de version si la reutilisation d'adresse gene
pub(crate) fn indexed_matchups(app: &App) -> Arc<Vec<Indexed>> {
    // tierlist francaise quelle que soit la langue : une liste par langue changerait la cle a chaque alternance
    // FR/EN et relancerait le calcul de toutes les paires (le resultat ne contient que des cles et des adresses)
    let t = crate::i18n::sync_scope(false, || app.tier.tierlist("ranked", None, &app.dd));
    let id = Arc::as_ptr(&t) as usize;
    if let Some((k, v)) = INDEXED.lock().unwrap_or_else(|e| e.into_inner()).as_ref() {
        if *k == id {
            return v.clone();
        }
    }
    let ks = keys(&t);
    let mut out = vec![];
    for (i, a) in ks.iter().enumerate() {
        for b in &ks[i + 1..] {
            let r = pair_role(&t, a, b);
            let g = f(&app.tier.pair_at(a, b, Some(r), Some(crate::tier::WINDOW), None)["g"]);
            if g >= MU_MIN {
                let (x, y) = sorted_pair(a, b);
                out.push(Indexed { path: canonical(a, b, r), a: x.to_string(), b: y.to_string(), role: r, g });
            }
        }
    }
    out.sort_by(|p, q| q.g.total_cmp(&p.g).then(p.path.cmp(&q.path)));
    out.truncate(INDEX_MAX);
    let v = Arc::new(out);
    *INDEXED.lock().unwrap_or_else(|e| e.into_inner()) = Some((id, v.clone()));
    v
}

/// adresses canoniques des matchups indexables
pub fn sitemap_matchups(app: &App) -> Vec<String> {
    let mut out: Vec<String> = indexed_matchups(app).iter().map(|x| x.path.clone()).collect();
    out.sort();
    out
}

// ---------------------------------------------------------------- donnees

/// rune cle habituelle du champion a ce poste, pour la comparer a celle du duel
#[derive(Default)]
struct Usual {
    rune: String,
}
fn usual(app: &App, key: &str, role: &str) -> Usual {
    let Some(d) = app.tier.champion_at(key, "ranked", Some(role), Some(crate::tier::WINDOW), None, &app.dd) else { return Usual::default() };
    Usual { rune: s(&d["runes"]["keystones"][0]["name"]).to_string() }
}

/// (minute, or, niveaux) du point de vue de `v`
fn curve(v: &Value) -> Vec<(i64, f64, f64)> {
    arr(&v["phase"]).iter().map(|x| (f(&x["min"]) as i64, f(&x["gold"]), f(&x["lvl"]))).collect()
}
fn at(gold: &[(i64, f64, f64)], m: i64) -> Option<f64> {
    gold.iter().find(|x| x.0 == m).map(|x| x.1)
}
/// tranches de niveaux affichables : (niveaux, part des kills, kills, morts)
fn duels(v: &Value) -> Vec<(String, f64, f64, f64)> {
    arr(&v["duels"]).iter().filter(|x| f(&x["w"]) + f(&x["l"]) >= DUEL_MIN).map(|x| (s(&x["lv"]).to_string(), f(&x["wr"]), f(&x["w"]), f(&x["l"]))).collect()
}
/// « de Ahri » -> « d'Ahri », « que Irelia » -> « qu'Irelia »
fn elide(mut t: String, names: &[String]) -> String {
    if en() {
        return t;
    }
    for n in names.iter().filter(|n| n.starts_with(['A', 'E', 'I', 'O', 'U', 'É', 'È'])) {
        for (p, q) in [("de ", "d'"), ("De ", "D'"), ("que ", "qu'")] {
            t = t.replace(&format!(" {p}{n}"), &format!(" {q}{n}")).replace(&format!(">{p}{n}"), &format!(">{q}{n}"));
            if t.starts_with(&format!("{p}{n}")) {
                t = format!("{q}{}", &t[p.len()..]);
            }
        }
    }
    t
}
fn signed(x: f64) -> String {
    let r = x.round();
    if r == 0.0 {
        return "0".into();
    }
    format!("{}{}", if r > 0.0 { "+" } else { "" }, int(r))
}
/// niveaux d'avance a une decimale, sans « -0,0 »
fn signed1(x: f64) -> String {
    let r = (x * 10.0).round() / 10.0;
    if r == 0.0 {
        return "0".into();
    }
    format!("{}{}", if r > 0.0 { "+" } else { "" }, nf1(r))
}
/// competences d'un champion (touche, sorte d'image, fichier, nom), lues par render_pair dans Data Dragon
type Abil = [(String, String, String, String)];

/// pourcentage d'une partie du total des parties d'un cote
fn share(n: f64, g: f64) -> f64 {
    n * 100.0 / g.max(1.0)
}
/// icone de competence (touche en pastille) ; la touche seule si Data Dragon ne la connait pas
fn skill_ic(ab: &Abil, k: char) -> String {
    match ab.iter().find(|a| a.0.starts_with(k)) {
        Some((_, kind, file, nm)) => format!("<span class=\"a-sk\"><img src=\"/api/img/{kind}/{}\" width=\"30\" height=\"30\" alt=\"{}\" loading=\"lazy\"><b>{k}</b></span>", esc(file), esc(nm)),
        None => format!("<kbd class=\"a-key\">{k}</kbd>"),
    }
}

/// donnees de la page hors du face-a-face : competences, fiche de chaque champion a ce poste (tier, page de runes
/// complete, sorts, counters), arbres de runes et replays video du duel. Vide dans les tests.
#[derive(Default)]
struct Extra {
    ab_a: Vec<(String, String, String, String)>,
    ab_b: Vec<(String, String, String, String)>,
    ca: Value,
    cb: Value,
    names: Vec<(i64, String)>,
    vids: Vec<Value>,
    /// skins des deux champions (Dd::skin_ids), pour les images du plan de lane
    sk: [Vec<i64>; 2],
}
impl Extra {
    fn rname(&self, id: i64) -> String {
        self.names.iter().find(|x| x.0 == id).map(|x| esc(&x.1)).unwrap_or_default()
    }
}

/// titre sans ses mots colores (legende de tableau)
fn plain(t: &str) -> String {
    t.replace("<em>", "").replace("</em>", "")
}
/// majuscule en tete de phrase
fn cap(t: &str) -> String {
    let mut c = t.chars();
    c.next().map(|x| x.to_uppercase().chain(c).collect()).unwrap_or_default()
}
/// teintes des deux champions, ecartees d'au moins 70 degres : deux champions de la meme couleur restent lisibles sur un
/// meme graphique
fn tones(ia: &str, ib: &str) -> (i64, i64) {
    apart(tone(ia), tone(ib))
}
fn apart(a: i64, b: i64) -> (i64, i64) {
    let d = (b - a + 540).rem_euclid(360) - 180;
    if d.abs() >= 50 { (a, b) } else { (a, (a + if d < 0 { -70 } else { 70 }).rem_euclid(360)) }
}
/// les deux splash face a face, separes en biais (atm.css .mx-i)
pub(super) fn duel_art(ia: &str, ib: &str, first: bool) -> String {
    let one = |id: &str, cls: &str| format!("<div class=\"mx-i {cls}\" style=\"--h:{}\"><img src=\"{}\" width=\"1215\" height=\"717\" alt=\"\" {}></div>", tone(id), rf_splash(id), if first { "fetchpriority=\"high\"" } else { "loading=\"lazy\" decoding=\"async\"" });
    format!("{}{}", one(ia, "l"), one(ib, "r"))
}
/// barre partagee en deux : part de `a` a sa teinte, le reste a celle de `b`, repere a 50 %
fn split_bar(p: f64) -> String {
    format!("<td class=\"md-bar\"><i style=\"--w:{p:.1}%\"></i></td>")
}
/// icone de rune avec son nom en bulle et en texte alternatif
fn rune_ic(ex: &Extra, id: i64, px: u32) -> String {
    let n = ex.rname(id);
    format!("<img class=\"a-ic\" src=\"/api/img/rune/{id}.png\" width=\"{px}\" height=\"{px}\" alt=\"{n}\" title=\"{n}\" loading=\"lazy\">")
}

/// carte « build contre » d'un cote (reference « matchup refont 2 ») : en-tete (portrait, nom, poste, winrate
/// global, splash art, phrase sur la rune et les objets), runes (page complete de la rune cle la plus jouee dans ce
/// duel, puis les autres runes cles), sorts et ordre des competences, depart et objets cles. Toujours quatre blocs :
/// les deux cartes partagent leurs rangees (subgrid). La page complete et les sorts viennent de la fiche du champion
/// a ce poste (tous adversaires) : le duel seul ne les enregistre pas, la carte le dit.
#[allow(clippy::too_many_arguments)]
fn build_card(v: usize, x: &Value, who: &str, vs: &str, role: &str, u: &Usual, ab: &Abil, side: &str, img: &str, wr_glob: f64, champ: &Value, ex: &Extra, h: i64) -> String {
    if x.is_null() {
        return String::new();
    }
    let g = f(&x["g"]);
    let keys = arr(&x["keys"]);
    let it = arr(&x["items"]);
    // phrase d'en-tete : rune cle (habituelle ou non), objet le plus construit et celui qui gagne le plus
    let mut p = String::new();
    if let Some(k0) = keys.first() {
        p.push_str(&t_rune(v, who, vs, role, &esc(s(&k0["name"])), f(&k0["pick"]), f(&k0["wr"]), g, &esc(&u.rune)));
    }
    let best = it.iter().filter(|i| f(&i["pick"]) >= 15.0 && f(&i["g"]) >= TIP_MIN && i["boots"] != true).max_by(|p, q| f(&p["wr"]).total_cmp(&f(&q["wr"])));
    if let (Some(i0), Some(ib)) = (it.first(), best) {
        p.push(' ');
        p.push_str(&t_items(v, &esc(s(&i0["name"])), f(&i0["pick"]), &esc(s(&ib["name"])), f(&ib["wr"]), f(&ib["g"])));
    }
    let head = format!(
        "<header class=\"bd-h\"><img class=\"bd-bg\" src=\"/api/splash/{img}?v={DDV}\" width=\"1215\" height=\"717\" alt=\"\" loading=\"lazy\" decoding=\"async\"><span class=\"bd-pt\">{}</span><div><h3>{who} <span>· {}</span></h3><small class=\"bd-pill num\">{}</small></div><p>{p}</p></header>",
        icon("champion", img, 56, ""),
        role_fr(role),
        l!("{} winrate global", "{} overall win rate", pct(wr_glob)),
    );
    let wrs = |wr: f64, g: f64| format!("<span class=\"{}\">{}</span>", wr_class(wr, g), pct(wr));
    let rune = |k: &Value, px: u32| format!("{}<span><b>{}</b><small class=\"num\">{} · {} WR</small></span>", icon("rune", &vid(&k["id"]), px, ""), esc(s(&k["name"])), pct(f(&k["pick"])), wrs(f(&k["wr"]), f(&k["g"])));
    let runes = match keys.split_first() {
        Some((k0, rest)) => {
            let alts = if rest.is_empty() { String::new() } else { format!("<ul class=\"bd-alt\">{}</ul>", rest.iter().map(|k| format!("<li>{}</li>", rune(k, 32))).collect::<String>()) };
            let kid = k0["id"].as_i64().unwrap_or(0);
            // page complete la plus jouee avec cette rune cle (fiche du champion a ce poste)
            let page = arr(&champ["pages"]).iter().find(|pg| kid > 0 && pg["perks"][0].as_i64() == Some(kid));
            let perks: Vec<i64> = page.map(|pg| arr(&pg["perks"]).iter().filter_map(|x| x.as_i64()).collect()).unwrap_or_default();
            let tree = |t: &Value| format!("<h5>{}{}</h5>", icon("rune", &vid(t), 22, ""), ex.rname(t.as_i64().unwrap_or(0)));
            let body = match page.filter(|_| perks.len() >= 9) {
                Some(pg) => format!(
                    "<div class=\"bd-rp\"><div>{}<div class=\"bd-k0\">{}</div><span class=\"bd-ics\">{}</span></div><div>{}<span class=\"bd-ics\">{}</span><ul class=\"bd-sh\">{}</ul></div></div>{alts}<p class=\"bd-note\">{}</p>",
                    tree(&pg["primary"]),
                    rune(k0, 44),
                    perks[1..4].iter().map(|id| rune_ic(ex, *id, 36)).collect::<String>(),
                    tree(&pg["sub"]),
                    perks[4..6].iter().map(|id| rune_ic(ex, *id, 36)).collect::<String>(),
                    perks[6..9].iter().map(|id| format!("<li><img class=\"a-ic\" src=\"/api/img/rune/{id}.png\" width=\"20\" height=\"20\" alt=\"\" loading=\"lazy\">{}</li>", shard_fr(*id))).collect::<String>(),
                    l!(
                        "Page complète la plus jouée avec {} {}, tous adversaires confondus ({} de ces parties).",
                        "Most played full page with {} {}, across all opponents ({} of those games).",
                        esc(s(&k0["name"])),
                        rin(role),
                        pct(f(&pg["pick"]))
                    )
                ),
                None => format!("<div class=\"bd-k0\">{}</div>{alts}", rune(k0, 44)),
            };
            format!("<div class=\"bd-s\"><h4>{}</h4>{body}</div>", l!("Runes contre {vs}", "Runes vs {vs}"))
        }
        None => "<div></div>".into(),
    };
    // sorts d'invocateur (fiche du champion a ce poste) et ordre des competences (ce duel)
    let spells = arr(&champ["spells"]).first().map(|x| {
        let ics: String = arr(&x["spells"]).iter().map(|y| icon("spell", s(y), 40, spell_fr(s(y)))).collect();
        format!("<div class=\"bd-sp\"><span class=\"bd-ics\">{ics}</span><small class=\"num\">{}</small></div>", l!("{} au poste", "{} in role", pct(f(&x["pick"]))))
    });
    let order = arr(&x["skills"]).first().filter(|k| !s(&k["order"]).is_empty()).map(|k| {
        let o = s(&k["order"]);
        let ics = o.chars().map(|c| skill_ic(ab, c)).collect::<Vec<_>>().join("<i aria-hidden=\"true\">›</i>");
        format!(
            "<span class=\"bd-ics\">{ics}</span><div class=\"bd-mx\"><b>Max {}</b><small class=\"num\">{} · {} WR</small></div>",
            o.chars().map(|c| c.to_string()).collect::<Vec<_>>().join(" &gt; "),
            pct(share(f(&k["g"]), g)),
            wrs(f(&k["wr"]), f(&k["g"]))
        )
    });
    let skills = if spells.is_none() && order.is_none() {
        "<div></div>".to_string()
    } else {
        format!(
            "<div class=\"bd-s\"><h4>{}</h4><div class=\"bd-sk\">{}{}</div></div>",
            if spells.is_some() { t("Sorts et ordre des compétences", "Spells and skill order") } else { t("Ordre des compétences", "Skill order") },
            spells.unwrap_or_default(),
            order.unwrap_or_default()
        )
    };
    let start = arr(&x["starts"]).first().map(|st| {
        format!(
            "<div class=\"bd-st\"><h5>{}</h5><span class=\"bd-ics\">{}</span><small class=\"num\"><b>{} pick</b> {} WR</small></div>",
            t("Départ", "Start"),
            arr(&st["items"]).iter().map(|i| icon("item", &vid(i), 40, "")).collect::<String>(),
            pct(share(f(&st["g"]), g)),
            wrs(f(&st["wr"]), f(&st["g"]))
        )
    });
    let core: String = it
        .iter()
        .take(6)
        .map(|i| format!("<li>{}<small class=\"num\"><b>{}</b> {}</small></li>", icon("item", &vid(&i["id"]), 48, &esc(s(&i["name"]))), pct(f(&i["pick"])), wrs(f(&i["wr"]), f(&i["g"]))))
        .collect();
    let equip = if start.is_none() && core.is_empty() {
        "<div></div>".to_string()
    } else {
        format!(
            "<div class=\"bd-s\"><h4>{}</h4><div class=\"bd-eq\">{}{}</div></div>",
            l!("Équipement contre {vs}", "Items vs {vs}"),
            start.unwrap_or_default(),
            if core.is_empty() { String::new() } else { format!("<div class=\"bd-co\"><h5>{}</h5><ul>{core}</ul></div>", t("Objets clés, présence et winrate", "Core items, presence and win rate")) }
        )
    };
    format!("<section class=\"bd {side}\" style=\"--h:{h}\">{head}{runes}{skills}{equip}</section>")
}

/// fiche des deux champions a ce poste (tier, winrate, pickrate, banrate, parties), valeur la plus haute marquee
fn patch_card(na: &str, nb: &str, role: &str, ia: &str, ib: &str, ea: &Value, eb: &Value, patch: &str) -> String {
    if !ea.is_object() || !eb.is_object() || s(&ea["tier"]).is_empty() || s(&eb["tier"]).is_empty() {
        return String::new();
    }
    const TIERS: [&str; 6] = ["D", "C", "B", "A", "S", "S+"];
    let rank = |t: &str| TIERS.iter().position(|x| *x == t).unwrap_or(0) as f64;
    let row = |label: &str, va: String, vb: String, na_: f64, nb_: f64, cls: (&str, &str)| {
        let (wa, wb) = if na_ > nb_ { (" on", "") } else if nb_ > na_ { ("", " on") } else { ("", "") };
        // part de chaque cote dans la barre du milieu (valeurs brutes, sauf le tier)
        let p = if na_ + nb_ > 0.0 { na_ * 100.0 / (na_ + nb_) } else { 50.0 };
        format!("<li><b class=\"num a{wa} {}\">{va}</b><span>{label}<i style=\"--w:{p:.1}%\"></i></span><b class=\"num b{wb} {}\">{vb}</b></li>", cls.0, cls.1)
    };
    let (ta, tb) = (s(&ea["tier"]), s(&eb["tier"]));
    let rows = [
        row("Tier", tier_badge(ta), tier_badge(tb), rank(ta) + 1.0, rank(tb) + 1.0, ("", "")),
        row(t("Winrate au poste", "Win rate in role"), pct(f(&ea["wr"])), pct(f(&eb["wr"])), f(&ea["wr"]), f(&eb["wr"]), (wr_class(f(&ea["wr"]), f(&ea["g"])), wr_class(f(&eb["wr"]), f(&eb["g"])))),
        row("Pickrate", pct(f(&ea["pr"])), pct(f(&eb["pr"])), f(&ea["pr"]), f(&eb["pr"]), ("", "")),
        row("Banrate", pct(f(&ea["br"])), pct(f(&eb["br"])), f(&ea["br"]), f(&eb["br"]), ("", "")),
        row(t("Parties au poste", "Games in role"), int(f(&ea["g"])), int(f(&eb["g"])), f(&ea["g"]), f(&eb["g"]), ("", "")),
    ]
    .concat();
    let line = |n: &str, e: &Value| {
        l!(
            "{n} : tier {}, {} de victoires, {} de pickrate et {} de banrate",
            "{n}: tier {}, {} win rate, {} pick rate and {} ban rate",
            esc(s(&e["tier"])),
            pct(f(&e["wr"])),
            pct(f(&e["pr"])),
            pct(f(&e["br"]))
        )
    };
    let (ha, hb) = tones(ia, ib);
    format!(
        "<section class=\"band wb tone-white md md-pc\" id=\"fiche\" style=\"--h:{ha};--ha:{ha};--hb:{hb}\"><div class=\"wb-t\"><div><h2>{}</h2><p>{}{}{}.</p></div><div class=\"md-cmp\"><div class=\"md-cmp-h\"><span>{}{na}</span><span>{nb}{}</span></div><ul>{rows}</ul></div></div></section>",
        l!("{na} et {nb} {} <em>au patch {patch}</em>", "{na} and {nb} {} <em>on patch {patch}</em>", rin(role)),
        line(na, ea),
        t(" ; ", "; "),
        line(nb, eb),
        icon("champion", ia, 40, ""),
        icon("champion", ib, 40, "")
    )
}

/// autres counters de chaque champion a ce poste (champions qui le battent le plus souvent), meme nombre de lignes
/// des deux cotes ; chaque ligne mene a la page de ce duel
#[allow(clippy::too_many_arguments)]
fn counters_card(na: &str, nb: &str, ka: &str, kb: &str, role: &str, ca: &Value, cb: &Value, (ha, hb): (i64, i64)) -> String {
    let weak = |c: &Value, other: &str| -> Vec<Value> { arr(&c["matchups"]["weak"]).iter().filter(|x| !s(&x["key"]).eq_ignore_ascii_case(other)).cloned().collect() };
    let (wa, wb) = (weak(ca, kb), weak(cb, ka));
    let n = wa.len().min(wb.len()).min(5);
    if n == 0 {
        return String::new();
    }
    let col = |who: &str, me: &str, list: &[Value], h: i64| {
        let li: String = list
            .iter()
            .take(n)
            .map(|x| {
                let k = s(&x["key"]);
                let w = 100.0 - f(&x["wr"]);
                format!(
                    "<li><a href=\"{}\">{}<span><b>{}</b><small class=\"num\">{games}</small></span><span class=\"num {}\">{}</span></a></li>",
                    canonical(k, me, role),
                    icon("champion", &esc(s(&x["champ"])), 44, ""),
                    esc(s(&x["name"])),
                    wr_class(w, f(&x["g"])),
                    pct(w),
                    games = plural(f(&x["g"]), t("partie", "game"))
                )
            })
            .collect();
        format!("<div class=\"a-panel md-ck\" style=\"--h:{h}\"><h3>{}</h3><ul>{li}</ul></div>", l!("Counters de {who}", "{who} counters"))
    };
    let min = f(&ca["matchups"]["min"]).max(f(&cb["matchups"]["min"]));
    format!(
        "<section class=\"band md-ct\" id=\"counters\" style=\"--h:{hb}\"><div class=\"band-h\"><h2>{}</h2><p>{}</p></div><div class=\"md-2\">{}{}</div></section>",
        l!("Autres counters de {na} et {nb} <em>{}</em>", "Other <em>{na} and {nb}</em> counters {}", rin(role)),
        l!(
            "Les champions qui battent le plus souvent chacun des deux {}, avec le winrate du counter sur au moins {} parties.",
            "The champions that beat each of them most often {}, with the counter's win rate over at least {} games.",
            rin(role),
            int(min)
        ),
        col(na, ka, &wa, ha),
        col(nb, kb, &wb, hb)
    )
}

/// replays video du duel (chaines de parties de haut niveau), ce sens du duel d'abord
fn replays(na: &str, nb: &str, vids: &[Value]) -> String {
    if vids.is_empty() {
        return String::new();
    }
    let li: String = vids
        .iter()
        .take(4)
        .map(|v| {
            let id = esc(s(&v["id"]));
            let tier = s(&v["tier"]);
            let tier = tier.chars().next().map(|c| format!("{c}{}", tier[c.len_utf8()..].to_lowercase())).unwrap_or_default();
            format!(
                "<li><a href=\"https://www.youtube.com/watch?v={id}\" target=\"_blank\" rel=\"noopener nofollow\"><img src=\"https://i.ytimg.com/vi/{id}/mqdefault.jpg\" width=\"320\" height=\"180\" alt=\"\" loading=\"lazy\"><b>{}</b><small>{} · {} {} · patch {} · {} min</small></a></li>",
                esc(s(&v["title"])),
                esc(s(&v["channel"])),
                esc(&s(&v["reg"]).to_uppercase()),
                esc(&tier),
                super::pn(&v["patch"]),
                (f(&v["dur"]) / 60.0).round()
            )
        })
        .collect();
    format!(
        "<section class=\"band md-vd\" id=\"replays\" style=\"--h:328;--n:{}\"><div class=\"band-h\"><h2>{}</h2><p>{}</p></div><ul>{li}</ul></section>",
        vids.len().min(4),
        l!("Replays vidéo <em>de {na} contre {nb}</em>", "{na} vs {nb} <em>video replays</em>"),
        t("Parties de joueurs de haut niveau publiées sur YouTube (nouvel onglet).", "High elo games published on YouTube (opens in a new tab).")
    )
}

/// kills minimum dans une tranche de niveaux pour en tirer un point fort ou faible
const WHEN_MIN: f64 = 40.0;

/// plans de lane rediges (site/data/plans/*.json : {role, pairs: {"A|B": {fr, en}}}, cles Data Dragon triees), lus une fois
fn plans() -> &'static std::collections::HashMap<String, Value> {
    static P: std::sync::OnceLock<std::collections::HashMap<String, Value>> = std::sync::OnceLock::new();
    P.get_or_init(|| {
        let mut out = std::collections::HashMap::new();
        for e in std::fs::read_dir(crate::base_dir().join("data").join("plans")).into_iter().flatten().flatten() {
            let Some(v) = std::fs::read_to_string(e.path()).ok().and_then(|t| serde_json::from_str::<Value>(&t).ok()) else { continue };
            for (k, p) in v["pairs"].as_object().into_iter().flatten() {
                out.insert(format!("{}:{k}", s(&v["role"])), p.clone());
            }
        }
        out
    })
}

/// plan redige du duel dans la langue de la page (cles Data Dragon triees), s'il existe
fn plan_of(role: &str, ka: &str, kb: &str) -> Option<&'static Value> {
    let key = if ka <= kb { format!("{role}:{ka}|{kb}") } else { format!("{role}:{kb}|{ka}") };
    plans().get(&key).map(|p| &p[if en() { "en" } else { "fr" }]).filter(|p| p["steps"].as_array().is_some_and(|a| !a.is_empty()))
}

/// premier niveau couvert par un jalon, d'apres son libelle (FR ou EN) ; None si on ne sait pas le placer
fn step_lo(at: &str) -> Option<u32> {
    let a = at.to_lowercase();
    let has = |w: &[&str]| w.iter().any(|x| a.contains(x));
    // « niveau 11 » et « niveau 16 » d'abord : ils contiennent « niveau 1 »
    if has(&["niveau 11", "level 11"]) { Some(11) }
    else if has(&["niveau 16", "level 16"]) { Some(14) }
    else if has(&["1-2", "niveau 2", "level 2", "invade", "niveau 1", "level 1"]) { Some(1) }
    else if has(&["niveau 3", "level 3"]) { Some(3) }
    else if has(&["niveau 6", "level 6"]) { Some(6) }
    else if has(&["retour", "premier objet", "first back", "first item", "roam", "niveau 9", "level 9"]) { Some(9) }
    else if has(&["milieu", "mid game", "mid-game"]) { Some(11) }
    else if has(&["fin", "late", "3 objets", "3 items", "combats", "teamfight"]) { Some(14) }
    else { None }
}

/// jalons du plan en cartes illustrees (un skin du favori, different sur chaque carte, le moment en grand, ecart d'or au
/// meme moment)
fn plan_cards(p: &Value, ka: &str, kb: &str, na: &str, nb: &str, gold: &[(i64, f64, f64)], sk: &[Vec<i64>; 2]) -> String {
    let st: Vec<&Value> = p["steps"].as_array().map(|a| a.iter().collect()).unwrap_or_default();
    let side = |k: &str| if k == ka { Some(("a", na)) } else if k == kb { Some(("b", nb)) } else { None };
    let mut used = [0usize; 2];
    let mut art = |k: &str| {
        let i = (k == kb) as usize;
        used[i] += 1;
        match sk[i].get((used[i] - 1) % sk[i].len().max(1)) {
            Some(id) => format!("<img src=\"/api/skin/tile/{}/{id}\" width=\"380\" height=\"380\" alt=\"\" loading=\"lazy\" decoding=\"async\">", id / 1000),
            None => format!("<img src=\"/api/loading/{}\" width=\"308\" height=\"560\" alt=\"\" loading=\"lazy\" decoding=\"async\">", esc(k)),
        }
    };
    let items: String = st.iter().map(|x| {
        let (fav, at_) = (s(&x["fav"]), s(&x["at"]));
        let lo = step_lo(at_);
        let (lv, mn) = match lo {
            Some(1) => ("1-2", 5), Some(3) => ("3", 10), Some(6) => ("6", 15), Some(9) => ("9", 15), Some(11) => ("11", 20), Some(_) => ("14+", 25), None => ("", 0),
        };
        // « Premier objet » : le niveau en petit ; « Niveau 3 » le dit deja
        let lvh = if lv.is_empty() || at_.contains(|c: char| c.is_ascii_digit()) { String::new() } else { format!("<small class=\"num\">{} {lv}</small>", t("niveau", "level")) };
        let gd = at(gold, mn).filter(|_| mn > 0).map(|g| format!("<span class=\"gd num {}\"><b>+{} {}</b> · {mn} min</span>",
            if g >= 0.0 { "a" } else { "b" }, int(g.abs().round()), esc(if g >= 0.0 { na } else { nb }))).unwrap_or_default();
        let (c, pics, who) = match side(fav) {
            Some((c, n)) => (c, art(fav), esc(n)),
            None => ("eq", format!("{}{}", art(ka), art(kb)), t("Égal", "Even").to_string()),
        };
        format!("<li class=\"{c}\"><div class=\"md-pi\">{pics}<b class=\"lv\">{}{lvh}</b></div><span class=\"who\">{who}</span><p>{}</p>{gd}</li>", esc(at_), esc(s(&x["text"])))
    }).collect();
    format!("<ol class=\"md-j\" style=\"--n:{}\">{items}</ol>", st.len())
}

/// « Qui gagne le duel, et quand » : part des kills entre les deux a chaque palier de niveaux, puis points forts et
/// faibles de chacun tires des memes donnees (kills par niveau, ecart d'or, premier kill). Point de vue de a.
fn when_sec(m: &Value, na: &str, nb: &str, gold: &[(i64, f64, f64)], role: &str, sk: &[Vec<i64>; 2]) -> String {
    let me = &m["me"];
    let du = duels(me);
    if du.len() < 3 {
        return String::new();
    }
    let (ia, ib) = (esc(s(&m["imgA"])), esc(s(&m["imgB"])));
    let (ha, hb) = tones(&ia, &ib);
    let sub = |lv: &str| match lv {
        "1-2" => t("Premiers niveaux", "First levels"),
        "3-5" => t("Avant l'ultime", "Before ultimate"),
        "6-8" => t("Ultime débloqué", "Ultimate unlocked"),
        "9-10" => t("Milieu de lane", "Mid lane phase"),
        "11-13" => t("Ultime rang 2", "Ultimate rank 2"),
        _ => t("Ultime rang 3, fin de partie", "Ultimate rank 3, late game"),
    };
    // courbe de domination, niveau 1 a 18 a l'echelle : au-dessus de la ligne, a prend les kills (bleu) ; en dessous, b
    // (rouge). Un point par palier, au milieu de ses niveaux ; « pic » quand un champion prend la main d'un coup.
    let span_of = |lv: &str| -> (f64, f64) {
        let mut p = lv.split('-').filter_map(|x| x.parse::<f64>().ok());
        let lo = p.next().unwrap_or(1.0);
        (lo, p.next().unwrap_or(lo))
    };
    let xl = |lv: f64| (lv - 1.0) / 17.0 * 100.0; // en % de la largeur
    let dev = du.iter().map(|x| (x.1 - 50.0).abs()).fold(0.0, f64::max).max(5.0) + 1.0;
    let yp = |v: f64| 50.0 - (v - 50.0) / dev * 38.0; // en % de la hauteur, 12 % de marge en haut et en bas
    let pts: Vec<(f64, f64)> = du.iter().map(|x| { let (lo, hi) = span_of(&x.0); (xl((lo + hi) / 2.0), yp(x.1)) }).collect();
    let line = pts.iter().map(|(x, y)| format!("{:.1},{:.1}", x * 10.0, y * 2.0)).collect::<Vec<_>>().join(" ");
    let area = format!("0,100 0,{:.1} {line} 1000,{:.1} 1000,100", pts[0].1 * 2.0, pts[pts.len() - 1].1 * 2.0);
    // « pic » : un champion prend 5 points de plus que son adversaire d'un palier a l'autre ; liste sous l'axe, point plus gros
    let (mut dots, mut spikes) = (String::new(), String::new());
    for (i, x) in du.iter().enumerate() {
        let few = if x.2 + x.3 < WHEN_MIN { " few" } else { "" };
        let d = if i > 0 && x.2 + x.3 >= WHEN_MIN && du[i - 1].2 + du[i - 1].3 >= WHEN_MIN { x.1 - du[i - 1].1 } else { 0.0 };
        if d.abs() >= 5.0 {
            let (k, nm, img) = if d > 0.0 { ("a", na, &ia) } else { ("b", nb, &ib) };
            let lo = x.0.split('-').next().unwrap_or("");
            spikes.push_str(&format!("<li class=\"{k}\">{}{}</li>", icon("champion", img, 24, ""), l!("Pic de {nm}, niv. {}", "{nm} spike, lv. {}", esc(lo))));
        }
        let (who, v) = if x.1 >= 50.0 { ("a", x.1) } else { ("b", 100.0 - x.1) };
        // la courbe arrive ou repart par le cote de la valeur : la valeur passe de l'autre cote du point
        let near = || [i.checked_sub(1), Some(i + 1)].into_iter().flatten().filter_map(|j| pts.get(j)).map(|p| pts[i].1 - p.1);
        let (hi, lo) = (near().fold(0.0, f64::max), near().fold(0.0, |a, d| f64::max(a, -d)));
        let flip = if (who == "a" && hi > 6.0 && hi > lo) || (who == "b" && lo > 6.0 && lo > hi) { " flip" } else { "" };
        dots.push_str(&format!("<span class=\"cv-p {who}{few}{flip}{}\" style=\"left:{:.2}%;top:{:.2}%\" title=\"{}\"><b class=\"num\">{}</b></span>",
            if d.abs() >= 5.0 { " sp" } else { "" },
            pts[i].0, pts[i].1, l!("Niveaux {} ({}) : {} des kills pour {}", "Levels {} ({}): {} of kills for {}", esc(&x.0), sub(&x.0), pct(v), if who == "a" { na } else { nb }), pct(v)));
    }
    if !spikes.is_empty() {
        spikes = format!("<ul class=\"cv-s\">{spikes}</ul>");
    }
    let ticks: String = [(1, ""), (2, ""), (3, ""), (6, t("ultime", "ult")), (9, ""), (11, t("rang 2", "rank 2")), (14, ""), (18, "max")]
        .iter().map(|(lv, s)| format!("<span style=\"left:{:.2}%\"><b>{lv}</b><small>{s}</small></span>", xl(*lv as f64))).collect();
    let (ka, kb) = (s(&m["imgA"]), s(&m["imgB"]));
    let plan = plan_of(role, ka, kb);
    // les plans citent des chiffres du jour de leur redaction (site/data/plans, 2026-12-15) : le dire, les tableaux
    // de la page suivent les donnees et s'en ecartent. Date a changer quand les plans sont relus.
    let steps = plan.map(|p| format!("{}<p class=\"fresh\">{}</p>", plan_cards(p, ka, kb, na, nb, gold, sk), l!("Les phrases de ce plan citent les chiffres du {} ; les graphiques et les tableaux de la page suivent les données actuelles.", "The sentences of this plan quote the numbers of {}; the charts and tables on this page follow current data.", date_fr(1797336000)))).unwrap_or_default();
    let chart = format!(
        "<figure class=\"md-cv\" role=\"img\" aria-label=\"{}\"><div class=\"cv-a\">\
<span class=\"cv-who a\">{}<span>{}</span></span><span class=\"cv-who b\">{}<span>{}</span></span>\
<svg viewBox=\"0 0 1000 200\" preserveAspectRatio=\"none\" aria-hidden=\"true\"><defs>\
<clipPath id=\"cv-ca\"><rect width=\"1000\" height=\"100\"/></clipPath><clipPath id=\"cv-cb\"><rect y=\"100\" width=\"1000\" height=\"100\"/></clipPath></defs>\
<polygon class=\"a\" points=\"{area}\" clip-path=\"url(#cv-ca)\"/><polygon class=\"b\" points=\"{area}\" clip-path=\"url(#cv-cb)\"/>\
<line x1=\"0\" y1=\"100\" x2=\"1000\" y2=\"100\"/><polyline points=\"{line}\"/></svg>{dots}</div>\
<div class=\"cv-x\">{ticks}</div>{spikes}</figure>",
        esc(&du.iter().map(|x| format!("{} {} : {} {}", t("niveaux", "levels"), x.0, na, pct(x.1))).collect::<Vec<_>>().join(", ")),
        icon("champion", &ia, 48, ""), l!("Au-dessus : {na} prend les kills", "Above: {na} gets the kills"),
        icon("champion", &ib, 48, ""), l!("En dessous : {nb} prend les kills", "Below: {nb} gets the kills")
    );
    // resume en une phrase : avant 6, de 6 a 10, a partir de 11 (kills cumules)
    let span = |lo: &[&str]| -> Option<f64> {
        let (w, l) = du.iter().filter(|x| lo.contains(&x.0.as_str())).fold((0.0, 0.0), |a, x| (a.0 + x.2, a.1 + x.3));
        (w + l >= WHEN_MIN).then(|| w * 100.0 / (w + l))
    };
    let say = |p: Option<f64>, when: &str| -> Option<String> {
        let p = p?;
        Some(if p >= 52.0 {
            l!("{when}, {na} prend {} des kills", "{when}, {na} takes {} of the kills", pct(p))
        } else if p <= 48.0 {
            l!("{when}, {nb} prend {} des kills", "{when}, {nb} takes {} of the kills", pct(100.0 - p))
        } else {
            l!("{when}, les kills s'équilibrent", "{when}, kills are even")
        })
    };
    let parts: Vec<String> = [
        say(span(&["1-2", "3-5"]), t("Avant le niveau 6", "Before level 6")),
        say(span(&["6-8", "9-10"]), t("du niveau 6 au niveau 10", "from level 6 to 10")),
        say(span(&["11-13", "14-18"]), t("à partir du niveau 11", "from level 11 on")),
    ]
    .into_iter()
    .flatten()
    .collect();
    let lead = if let Some(l) = plan.map(|p| s(&p["lead"])).filter(|l| !l.is_empty()) { format!("<p class=\"md-lead\">{}</p>", esc(l)) } else if parts.is_empty() { String::new() } else { format!("<p class=\"md-lead\">{}.</p>", elide(cap(&parts.join(t(" ; ", "; "))), &[na.to_string(), nb.to_string()])) };
    // points forts : (0 = a, 1 = b, point fort du gagnant, point faible de l'autre)
    // (0 = a, 1 = b, phrase du gagnant, phrase de l'autre, libelle court, valeur cote gagnant, valeur cote perdant)
    let mut facts: Vec<(usize, String, String, String, String, String)> = vec![];
    for x in du.iter().filter(|x| x.2 + x.3 >= WHEN_MIN) {
        let (who, p) = if x.1 >= 53.0 { (0, x.1) } else if x.1 <= 47.0 { (1, 100.0 - x.1) } else { continue };
        facts.push((who, l!("Gagne les duels aux niveaux {} : {} des kills", "Wins fights at levels {}: {} of kills", esc(&x.0), pct(p)), l!("Perd les duels aux niveaux {} : {} des kills seulement", "Loses fights at levels {}: only {} of kills", esc(&x.0), pct(100.0 - p)),
            l!("niv. {}", "lv. {}", esc(&x.0)), pct(p), pct(100.0 - p)));
    }
    if let Some(g10) = at(gold, 10).filter(|g| g.abs() >= 150.0) {
        facts.push((if g10 > 0.0 { 0 } else { 1 }, l!("{} d'avance à 10 minutes", "{} ahead at 10 minutes", pieces(g10)), l!("{} de retard à 10 minutes", "{} behind at 10 minutes", pieces(g10)),
            t("or à 10 min", "gold at 10 min").to_string(), format!("+{}", int(g10.abs().round())), format!("−{}", int(g10.abs().round()))));
    }
    if let (Some(a), Some(b)) = (at(gold, 15), at(gold, 25)) {
        let d = b - a;
        if d.abs() >= 200.0 {
            facts.push((if d > 0.0 { 0 } else { 1 }, l!("Creuse l'écart de {} entre 15 et 25 minutes", "Extends the gap by {} from 15 to 25 minutes", pieces(d)), l!("Perd {} de plus entre 15 et 25 minutes", "Falls {} further behind from 15 to 25 minutes", pieces(d)),
                t("or 15-25 min", "gold 15-25 min").to_string(), format!("+{}", int(d.abs().round())), format!("−{}", int(d.abs().round()))));
        }
    }
    if f(&me["fbn"]) >= 30.0 {
        let p = f(&me["fb"]);
        if (p - 50.0).abs() >= 5.0 {
            let (who, q) = if p > 50.0 { (0, p) } else { (1, 100.0 - p) };
            facts.push((who, l!("Premier kill du duel dans {} des cas", "First kill of the duel {} of the time", pct(q)), l!("Concède le premier kill dans {} des cas", "Gives up the first kill {} of the time", pct(q)),
                t("1er kill", "first kill").to_string(), pct(q), pct(100.0 - q)));
        }
    }
    // echanges courts (burst) et longs, d'apres les degats recus par la victime (nouvelles donnees du Collector)
    let tr: Vec<f64> = me["tr"].as_array().map(|a| a.iter().map(f).collect()).unwrap_or_default();
    if tr.len() == 4 {
        for (w, l, fr_w, en_w, fr_l, en_l, lab) in [
            (tr[0], tr[1], "Gagne les échanges courts (burst) : {} des kills", "Wins short trades (burst): {} of kills", "Perd les échanges courts (burst) : {} des kills seulement", "Loses short trades (burst): only {} of kills", t("échanges courts", "short trades")),
            (tr[2], tr[3], "Gagne les échanges longs : {} des kills", "Wins extended trades: {} of kills", "Perd les échanges longs : {} des kills seulement", "Loses extended trades: only {} of kills", t("échanges longs", "long trades")),
        ] {
            if w + l < WHEN_MIN {
                continue;
            }
            let p = w * 100.0 / (w + l);
            if (p - 50.0).abs() < 3.0 {
                continue;
            }
            let (who, q) = if p > 50.0 { (0, p) } else { (1, 100.0 - p) };
            facts.push((who, t(fr_w, en_w).replace("{}", &pct(q)), t(fr_l, en_l).replace("{}", &pct(100.0 - q)), lab.to_string(), pct(q), pct(100.0 - q)));
        }
    }
    // part des kills de a au niveau exact (1, 2, 3, 6, 11, 16, 18), quand il y a assez de kills a ce niveau
    let (lw, ll) = (me["lvw"].as_array().cloned().unwrap_or_default(), me["lvl"].as_array().cloned().unwrap_or_default());
    let at_lv = |v: &[Value], i: usize| v.get(i).map(f).unwrap_or(0.0);
    let lvs: String = [1usize, 2, 3, 6, 11, 16, 18].iter().filter_map(|&lv| {
        let (w, l) = (at_lv(&lw, lv - 1), at_lv(&ll, lv - 1));
        (w + l >= 30.0).then(|| {
            let p = w * 100.0 / (w + l);
            let c = if p >= 53.0 { "a" } else if p <= 47.0 { "b" } else { "eq" };
            format!("<tr class=\"{c}\"><th scope=\"row\">{}</th><td class=\"num\">{}</td>{}<td class=\"num\">{}</td></tr>", l!("Niveau {lv}", "Level {lv}"), pct(p), split_bar(p), pct(100.0 - p))
        })
    }).collect();
    let lv_table = if lvs.is_empty() {
        String::new()
    } else {
        format!("<div class=\"a-panel md-lv\"><table class=\"md-t\"><caption>{}</caption><thead><tr><th scope=\"col\">{}</th><th scope=\"col\">{na}</th><td></td><th scope=\"col\">{nb}</th></tr></thead><tbody>{lvs}</tbody></table></div>",
            t("Part des kills du duel au niveau exact", "Share of duel kills at the exact level"), t("Niveau", "Level"))
    };
    // panneau « Tips » a deux colonnes : conseils du plan numerotes + chiffres courts tires de nos donnees
    // (▲ gagne, ▼ perd ; la phrase complete reste dans title), illustrations des deux champions en filigrane
    let card = |i: usize, name: &str, key: &str| -> String {
        let st = |up: bool, long: &str, lab: &str, v: &str| format!("<span class=\"st {}\" title=\"{long}\">{lab} <b class=\"num\">{v}</b></span>", if up { "up" } else { "dn" });
        let good: String = facts.iter().filter(|x| x.0 == i).map(|x| st(true, &x.1, &x.3, &x.4)).collect();
        let bad: String = facts.iter().filter(|x| x.0 != i).map(|x| st(false, &x.2, &x.3, &x.5)).collect();
        let tips: String = plan.map(|p| p["tips"][key].as_array().into_iter().flatten().map(|x| format!("<li>{}</li>", esc(s(x)))).collect()).unwrap_or_default();
        if good.is_empty() && bad.is_empty() && tips.is_empty() {
            return String::new();
        }
        let c = if i == 0 { "a" } else { "b" };
        format!(
            "<div class=\"a-panel md-tp {c}\" style=\"--h:{}\"><h3>{}<span>{}</span></h3>{}{}</div>",
            if i == 0 { ha } else { hb },
            icon("champion", key, 44, ""),
            if tips.is_empty() { l!("{name} dans ce duel", "{name} in this matchup") } else { l!("Si tu joues {name}", "If you play {name}") },
            if tips.is_empty() { String::new() } else { format!("<ol>{tips}</ol>") },
            if good.is_empty() && bad.is_empty() { String::new() } else { format!("<p class=\"s\">{good}{bad}</p>") }
        )
    };
    let sides = format!("{}{}", card(0, na, ka), card(1, nb, kb));
    format!(
        "<section class=\"md md-w\" id=\"quand\" style=\"--ha:{ha};--hb:{hb}\"><h2>{}</h2>{lead}<div class=\"md-c{}\"><div class=\"a-panel\">{chart}</div>{lv_table}</div>{steps}{}</section>",
        h_when(),
        if lv_table.is_empty() { " one" } else { "" },
        if sides.is_empty() { String::new() } else { format!("<div class=\"md-2\">{sides}</div>") }
    )
}

/// en-tete du duel (images de reference d'Edwin et duel de l'accueil) : les deux splash face a face, H1 en deux grands
/// noms, taux de victoire de chaque cote, barre partagee, quatre chiffres ; puis la reponse courte et les ancres.
/// Reperes @crumbs@ et @fresh@ : remplaces par main_html.
fn mu_hero(m: &Value, na: &str, nb: &str, role: &str, gold: &[(i64, f64, f64)], answer: &str, body: &str) -> String {
    let (ka, kb) = (esc(s(&m["a"])), esc(s(&m["b"])));
    let (ia, ib) = (esc(s(&m["imgA"])), esc(s(&m["imgB"])));
    let (g, wr) = (f(&m["g"]), f(&m["wr"]));
    let (ha, hb) = tones(&ia, &ib);
    let glob = |w: f64| l!("Winrate global : <b class=\"num {}\">{}</b>", "Overall win rate: <b class=\"num {}\">{}</b>", wr_class(w, 1e9), pct(w));
    let side = |n: &str, w: f64, all: f64, cls: &str| format!("<div class=\"mx-s {cls}\"><b class=\"num mx-p {}\">{}</b><ul><li>{}</li><li>{}</li></ul></div>", wr_class(w, g), pct(w), wr_of(n), glob(all));
    // taille des noms : le mot le plus long tient dans sa moitie
    let n = na.split(' ').chain(nb.split(' ')).map(|w| w.chars().count()).max().unwrap_or(8).max(7);
    let banner = format!(
        "<header class=\"hx mdx\" style=\"--n:{n}\">{}<div class=\"mdx-in\">@crumbs@<h1><a href=\"/champion/{ka}\" style=\"--h:{ha}\">{na}</a> <i>vs</i> <a href=\"/champion/{kb}\" style=\"--h:{hb}\">{nb}</a> <small>{}</small></h1>\
         <div class=\"mx-d\">{}<p class=\"mdx-v\">{}{}</p>{}</div><div class=\"mdx-t {}\" style=\"--w:{wr:.1}%\" role=\"img\" aria-label=\"{na} {}, {nb} {}\"></div>",
        duel_art(&ia, &ib, true),
        rin(role),
        side(na, wr, f(&m["wrA"]), "l"),
        role_svg(role),
        t_verdict(na, nb, wr),
        side(nb, 100.0 - wr, f(&m["wrB"]), "r"),
        if wr >= 50.0 { "win" } else { "lose" },
        pct(wr),
        pct(100.0 - wr)
    );
    let tile = |l: &str, v: String, c: &str| format!("<li><b class=\"num{c}\">{v}</b><span>{l}</span></li>");
    let sg = |v: &str| if v.starts_with('-') { " dn" } else if v.starts_with('+') { " up" } else { "" };
    let mut tl = vec![tile(tile_games(), int(g), "")];
    if let Some(x) = gold.iter().find(|x| x.0 == 15) {
        let (gv, lv) = (signed(x.1), signed1(x.2));
        tl.push(tile(&tile_gold(na), gv.clone(), sg(&gv)));
        tl.push(tile(&tile_lvl(na), lv.clone(), sg(&lv)));
    }
    let me = &m["me"];
    if f(&me["fbn"]) >= 30.0 {
        let p = f(&me["fb"]);
        let (fw, fp) = if p >= 50.0 { (na, p) } else { (nb, 100.0 - p) };
        tl.push(tile(tile_fb(), format!("{} <small>{fw}</small>", pct(fp)), ""));
    } else {
        let (fw, fp) = if wr >= 50.0 { (na, wr) } else { (nb, 100.0 - wr) };
        tl.push(tile(t("Part de victoires du favori", "Favourite's win share"), format!("{} <small>{fw}</small>", pct(fp)), ""));
    }
    let nav: String = nav_labels().iter().filter(|(id, _)| body.contains(&format!("id=\"{id}\""))).map(|(id, l)| format!("<a href=\"#{id}\">{l}</a>")).collect();
    format!(
        "{banner}<ul class=\"mdx-k\">{}</ul></div></header><div class=\"mdx-a\"><div class=\"answer\"><p>{answer}</p></div><div>@fresh@<a class=\"a-btn\" href=\"/matchups\">{}</a></div></div><nav class=\"a-seg mdx-n\" aria-label=\"{}\">{nav}</nav>",
        tl.concat(),
        t("Rechercher un matchup", "Find a matchup"),
        t("Sections de la page", "Page sections")
    )
}

/// « Comment jouer x contre y » : duels de la phase de voie du point de vue de x, or, depart, ordre des
/// competences. avg : winrate habituel de x (aucun conseil en dessous)
fn play(v: &Value, x: &str, y: &str, avg: f64) -> String {
    if v.is_null() {
        return String::new();
    }
    let mut tips = vec![];
    let sv = pick(&format!("{x}>{y}"), 3);
    let lane: Vec<(String, f64, f64, f64)> = duels(v).into_iter().filter(|d| LANE_BANDS.contains(&d.0.as_str()) && d.2 + d.3 >= DUEL_RULE_MIN).collect();
    let best = lane.iter().max_by(|p, q| p.1.total_cmp(&q.1));
    let worst = lane.iter().min_by(|p, q| p.1.total_cmp(&q.1));
    if let (Some(b), Some(w)) = (best, worst) {
        if b.1 >= 55.0 {
            tips.push(tip_duel_good(sv, y, &band(&b.0), b.1, b.2 + b.3));
        } else if b.1 < 50.0 && w.1 <= 45.0 {
            tips.push(tip_duel_none(y, &band(&w.0), w.1, w.2 + w.3));
        }
        if w.1 <= 45.0 && b.1 >= 50.0 {
            tips.push(tip_duel_bad(sv + 1, y, &band(&w.0), w.1, w.2 + w.3));
        }
    }
    let g = curve(v);
    if let Some(t) = at(&g, 10).and_then(|g10| tip_gold(x, g10, at(&g, 20))) {
        tips.push(t);
    }
    let st = arr(&v["starts"]).iter().filter(|k| f(&k["g"]) >= TIP_MIN && f(&k["wr"]) >= avg).max_by(|p, q| f(&p["wr"]).total_cmp(&f(&q["wr"])));
    if let Some(k) = st {
        let it: Vec<String> = arr(&k["items"]).iter().map(|i| esc(s(&i["name"]).trim())).filter(|n| !n.is_empty()).collect();
        if !it.is_empty() {
            tips.push(tip_start(&it.join(" + "), f(&k["wr"]), f(&k["g"]), avg));
        }
    }
    if let Some(k) = arr(&v["skills"]).first().filter(|k| f(&k["g"]) >= TIP_MIN && f(&k["wr"]) >= avg) {
        tips.push(tip_skills(sv + 2, x, s(&k["order"]), f(&k["wr"]), f(&k["g"]), avg));
    }
    if tips.is_empty() {
        return String::new();
    }
    format!("<div><h2>{}</h2><ul>{}</ul></div>", h_play(x, y), tips.iter().map(|t| format!("<li>{t}</li>")).collect::<String>())
}

struct Page {
    title: String,
    desc: String,
    h1: String,
    answer: String,
    body: String,
    /// en-tete du duel (splash, H1, taux de victoire, reponse, ancres), avec les reperes @crumbs@ et @fresh@
    head: String,
}

/// toute la page a partir des donnees de matchup2 (point de vue a = m["a"]) ; sans acces a l'appli, donc testable
fn compose(m: &Value, role: &str, ua: &Usual, ub: &Usual, related: &[(String, String, String, f64, String, String)], ex: &Extra) -> Page {
    let (ka, kb) = (esc(s(&m["a"])), esc(s(&m["b"])));
    let (ra, rb) = (s(&m["nameA"]), s(&m["nameB"]));
    let (na, nb) = (esc(ra), esc(rb));
    let v = pick(&format!("{ka}|{kb}"), 2);
    let (g, wr, sc, du) = (f(&m["g"]), f(&m["wr"]), scope_short(&m["scope"]), scope_in(&m["scope"]));
    let (me, him) = (&m["me"], &m["him"]);
    let gold = curve(me);
    let mut body = when_sec(m, &na, &nb, &gold, role, &ex.sk);
    // runes et builds : deux cartes de meme gabarit (quatre blocs chacune), cote a cote
    let (ia, ib) = (esc(s(&m["imgA"])), esc(s(&m["imgB"])));
    let (ha, hb) = tones(&ia, &ib);
    let st = format!("--ha:{ha};--hb:{hb}");
    let ca_ = build_card(v, me, &na, &nb, role, ua, &ex.ab_a, "a", &ia, f(&m["wrA"]), &ex.ca, ex, ha);
    let cb_ = build_card(1 - v, him, &nb, &na, role, ub, &ex.ab_b, "b", &ib, f(&m["wrB"]), &ex.cb, ex, hb);
    if !ca_.is_empty() || !cb_.is_empty() {
        body.push_str(&format!("<section class=\"band md-bd\" id=\"builds\" style=\"--h:312\"><h2>{}</h2><div class=\"bds\">{ca_}{cb_}</div></section>", l!("Runes et builds : <em>{na} contre {nb}</em>", "Runes and builds: <em>{na} vs {nb}</em>")));
    }
    // or et niveaux a gauche, kills par palier a droite : deux blocs de meme hauteur
    let mut pair = String::new();
    if !gold.is_empty() {
        let (c1, c2) = (l!("Or de {na}", "{na} gold"), l!("Niveaux de {na}", "{na} levels"));
        let th: String = gold.iter().map(|x| format!("<th scope=\"col\" class=\"n\">{} min</th>", x.0)).collect();
        let sg = |v: &str| if v.starts_with('-') { "dn" } else if v.starts_with('+') { "up" } else { "" };
        let r1: String = gold.iter().map(|x| { let v = signed(x.1); format!("<td class=\"n {}\">{v}</td>", sg(&v)) }).collect();
        let r2: String = gold.iter().map(|x| { let v = signed1(x.2); format!("<td class=\"n {}\">{v}</td>", sg(&v)) }).collect();
        let ph: Vec<(f64, f64, f64)> = gold.iter().map(|x| (x.0 as f64, x.1, x.2)).collect();
        pair.push_str(&format!(
            "<section id=\"or\"><h2>{}</h2>{}<div class=\"a-panel\">{}<table class=\"a-tbl md-g\"><caption>{}</caption><thead><tr><th scope=\"col\">Minute</th>{th}</tr></thead><tbody><tr><th scope=\"row\">{c1}</th>{r1}</tr><tr><th scope=\"row\">{c2}</th>{r2}</tr></tbody></table></div></section>",
            h_gold(&na, &nb),
            t_gold(&na, &nb, f(&me["n"]), &gold),
            super::home::gold_chart(&ph, &na, &nb),
            plain(&h_gold(&na, &nb))
        ));
    }
    let du_ = duels(me);
    if !du_.is_empty() {
        let (c0, c1, c2, c3) = (l!("Niveaux de {na}", "{na} level"), l!("Kills de {na}", "{na} kills"), l!("Kills de {nb}", "{nb} kills"), l!("Part de {na}", "{na} share"));
        let rows: String = du_
            .iter()
            .map(|x| format!("<tr class=\"{}\"><th scope=\"row\">{}</th><td class=\"num\">{}</td>{}<td class=\"num\">{}</td><td class=\"num {}\">{}</td></tr>", if x.1 >= 50.0 { "a" } else { "b" }, esc(&x.0), int(x.2), split_bar(x.1), int(x.3), wr_class(x.1, x.2 + x.3), pct(x.1)))
            .collect();
        pair.push_str(&format!(
            "<section id=\"duels\"><h2>{}</h2>{}<div class=\"a-panel\"><table class=\"md-t\"><caption>{}</caption><thead><tr><th scope=\"col\">{c0}</th><th scope=\"col\">{c1}</th><td></td><th scope=\"col\">{c2}</th><th scope=\"col\">{c3}</th></tr></thead><tbody>{rows}</tbody></table></div></section>",
            h_duels(&na, &nb),
            Some(t_duels(&na, &nb, &du_)).filter(|x| !x.is_empty()).unwrap_or_else(|| "<p></p>".into()),
            plain(&h_duels(&na, &nb))
        ));
    }
    if !pair.is_empty() {
        body.push_str(&format!("<section class=\"band md md-gd\" style=\"--h:{ha};{st}\">{pair}</section>"));
    }
    body.push_str(&patch_card(&na, &nb, role, &ia, &ib, &ex.ca["entry"], &ex.cb["entry"], &super::pn(&m["patch"])));
    body.push_str(&counters_card(&na, &nb, &ka, &kb, role, &ex.ca, &ex.cb, (ha, hb)));
    body.push_str(&replays(&na, &nb, &ex.vids));
    let tips = format!("{}{}", jungle(play(me, &na, &nb, f(&m["wrA"])), role), jungle(play(him, &nb, &na, f(&m["wrB"])), role));

    let ul = |v: Vec<String>| if v.is_empty() { String::new() } else { format!("<ul class=\"md-l\">{}</ul>", v.iter().map(|l| format!("<li>{l}</li>")).collect::<String>()) };
    let one = |img: &str, l: String| format!("{}{l}", icon("champion", img, 36, ""));
    let links = format!(
        "{}{}",
        ul(vec![one(&ia, l_build(&ka, &na)), one(&ia, l_counters(&ka, &na)), one(&ib, l_build(&kb, &nb)), one(&ib, l_counters(&kb, &nb))]),
        ul(related.iter().map(|(p, x, y, rg, ix, iy)| format!("{}{}", pair_pics(ix, iy, 36), l_related(&esc(p), &esc(x), &esc(y), role, *rg))).collect())
    );
    body.push_str(&format!(
        "<section class=\"band md-e\" style=\"--h:{ha}\">{}<h2>{}</h2>{links}</section>",
        if tips.is_empty() { String::new() } else { format!("<div class=\"md-tx\">{tips}</div>") },
        h_links(&na, &nb)
    ));

    // fin de meta propre a la paire : or a 15 min, palier de duels, premier kill
    let mut tails = vec![];
    if let Some(x) = at(&gold, 15).filter(|x| x.abs() >= 100.0) {
        tails.push(l!("{} mène de {} à 15 min.", "{} is {} ahead at 15 min.", if x > 0.0 { &na } else { &nb }, pieces(x)));
    }
    let lane_best = du_.iter().filter(|d| LANE_BANDS.contains(&d.0.as_str()) && d.2 + d.3 >= DUEL_RULE_MIN).max_by(|p, q| (p.1 - 50.0).abs().total_cmp(&(q.1 - 50.0).abs()));
    if let Some(d) = lane_best.filter(|d| (d.1 - 50.0).abs() >= 5.0) {
        tails.push(l!("Aux niveaux {}, {na} prend {} des kills.", "At levels {}, {na} gets {} of the kills.", band(&d.0), pct(d.1)));
    }
    if v == 1 {
        tails.reverse();
    }
    let fb = (f(&me["fbn"]) >= 30.0).then(|| f(&me["fb"]));
    let mut ns: Vec<String> = vec![na.clone(), nb.clone()];
    ns.extend(related.iter().flat_map(|r| [esc(&r.1), esc(&r.2)]));
    let el = |x: String| elide(x, &ns);
    let answer = format!("{} {}", t_answer(&na, &nb, role, wr, g, &du, &gold, fb), t_margin(&na, wr, g));
    Page {
        title: el(t_title(ra, rb, role)),
        desc: el(jungle(t_desc(ra, rb, role, wr, g, &sc, &tails), role)),
        h1: t_h1(&na, &nb, role),
        head: el(mu_hero(m, &na, &nb, role, &gold, &answer, &body)),
        answer: el(answer),
        body: el(body),
    }
}

/// autres duels indexes de a ou b au meme poste, les plus joues d'abord
fn related(app: &App, a: &str, b: &str, role: &str) -> Vec<(String, String, String, f64, String, String)> {
    let n = |z: &str| app.dd.champ_by_id(z).name;
    let im = |z: &str| app.dd.champ_by_id(z).id;
    let mut out: Vec<(String, String, String, f64, String, String)> = indexed_matchups(app)
        .iter()
        .filter(|x| x.role == role && !(x.a.eq_ignore_ascii_case(a) && x.b.eq_ignore_ascii_case(b)))
        .filter(|x| [a, b].iter().any(|k| x.a.eq_ignore_ascii_case(k) || x.b.eq_ignore_ascii_case(k)))
        .map(|x| (x.path.clone(), n(&x.a), n(&x.b), x.g, im(&x.a), im(&x.b)))
        .collect();
    out.truncate(5);
    out
}

/// fiches des deux champions a ce poste, competences, noms des runes et replays du duel (voir Extra)
async fn extra(app: &App, m: &Value, role: &str) -> Extra {
    let (a, b) = (s(&m["a"]), s(&m["b"]));
    let champ = |k: &str| app.tier.champion_at(k, "ranked", Some(role), None, None, &app.dd).unwrap_or(Value::Null);
    let mut names = vec![];
    for t in [8000, 8100, 8200, 8300, 8400] {
        for id in std::iter::once(t).chain(app.dd.tree(t).into_iter().flatten()) {
            if let Some(r) = app.dd.rune(id) {
                names.push((id, r.name));
            }
        }
    }
    let eq = |x: &Value, y: &str| x.as_str().is_some_and(|z| z.eq_ignore_ascii_case(y));
    // replays de moins de deux ans seulement (objets et runes changent ; un replay de 2020 ne montre plus le duel)
    let cut = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs() as f64).unwrap_or(0.0) - 2.0 * 365.0 * 86400.0;
    let all: Vec<Value> = app.videos.query(Some(a), Some(b), 400).into_iter().filter(|x| f(&x["ts"]) >= cut).collect();
    let mut vids: Vec<Value> = all.iter().filter(|x| eq(&x["champ"], a) && eq(&x["vs"], b)).take(4).cloned().collect();
    vids.extend(all.iter().filter(|x| eq(&x["champ"], b) && eq(&x["vs"], a)).take(4 - vids.len().min(4)).cloned());
    let sk = if plan_of(role, s(&m["imgA"]), s(&m["imgB"])).is_some() { [app.dd.skin_ids(s(&m["imgA"])).await, app.dd.skin_ids(s(&m["imgB"])).await] } else { Default::default() };
    Extra { sk, ab_a: app.dd.abilities(s(&m["imgA"])).await, ab_b: app.dd.abilities(s(&m["imgB"])).await, ca: champ(a), cb: champ(b), names, vids }
}

/// page d'un duel. `role` : poste demande dans l'adresse (None = ancienne adresse /matchups/a/b, rendue sans redirection)
async fn render_pair(app: &App, h: &HeaderMap, x: &str, y: &str, role: Option<&str>) -> Response {
    let probe = app.tier.matchup(x, y);
    if f(&probe["g"]) <= 0.0 {
        return not_found(app, h);
    }
    let (ka, kb) = sorted_pair(s(&probe["a"]), s(&probe["b"]));
    let t = app.tier.tierlist("ranked", None, &app.dd);
    let r = pair_role(&t, ka, kb);
    let path = canonical(ka, kb, r);
    if let Some(req) = role {
        if format!("/matchup/{x}-vs-{y}/{req}") != path {
            return (StatusCode::MOVED_PERMANENTLY, [(header::LOCATION, path)]).into_response();
        }
    }
    let m = app.tier.matchup2_at(ka, kb, Some(r), Some(crate::tier::WINDOW), None, &app.dd);
    let g = f(&m["g"]);
    let pg = compose(&m, r, &usual(app, ka, r), &usual(app, kb, r), &related(app, ka, kb, r), &extra(app, &m, r).await);
    let mut p = Meta::new(path, pg.title, pg.desc);
    p.image = format!("/api/splash/{ka}");
    p.h1 = pg.h1;
    p.answer = pg.answer;
    p.fresh = fresh_ranked(&m["scope"], g);
    p.crumbs = vec![("Matchups".into(), "/matchups".into()), (format!("{} vs {}", s(&m["nameA"]), s(&m["nameB"])), p.path.clone())];
    p.updated = stamp(app);
    p.body = pg.body;
    p.pic = pg.head;
    p.hero = true;
    p.index = indexed_matchups(app).iter().any(|x| x.path == p.path);
    render(app, h, p)
}

/// /matchup/{a}-vs-{b}/{role}
pub async fn page(State(app): St, h: HeaderMap, Path((pair, role)): Path<(String, String)>) -> Response {
    match pair.split_once("-vs-") {
        Some((x, y)) if !x.is_empty() && !y.is_empty() => render_pair(&app, &h, x, y, Some(&role)).await,
        _ => not_found(&app, &h),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn side(wr: f64, gold: [f64; 5], kw: [f64; 6], kl: [f64; 6], rune: &str, items: [&str; 3]) -> Value {
        let lab = ["1-2", "3-5", "6-8", "9-10", "11-13", "14-18"];
        json!({
            "g": 2400, "wr": wr, "n": 1800, "fb": 57.0, "fbn": 1500,
            "keys": [{ "name": rune, "pick": 81.0, "wr": wr, "g": 1950 }, { "name": "Comète arcanique", "pick": 12.0, "wr": 49.0, "g": 290 }],
            "items": (items.iter().enumerate().map(|(i, n)| json!({ "name": n, "pick": 70.0 - i as f64 * 20.0, "wr": wr + i as f64, "g": 1600 - i * 400 })).collect::<Vec<_>>()),
            "starts": [{ "items": [{ "name": "Anneau de Doran" }, { "name": "Potion de soin" }], "g": 1500, "wr": wr }],
            "skills": [{ "order": "QEW", "g": 1700, "wr": wr }],
            "phase": ([5, 10, 15, 20, 25].iter().enumerate().map(|(i, m)| json!({ "min": m, "gold": gold[i], "lvl": gold[i] / 400.0, "n": 1800 })).collect::<Vec<_>>()),
            "duels": ((0..6).map(|i| json!({ "lv": lab[i], "w": kw[i], "l": kl[i], "wr": kw[i] * 100.0 / (kw[i] + kl[i]) })).collect::<Vec<_>>()),
        })
    }
    fn fixture(a: &str, na: &str, b: &str, nb: &str, wr: f64, gold: [f64; 5]) -> Value {
        let neg = gold.map(|x| -x);
        json!({ "a": a, "b": b, "nameA": na, "nameB": nb, "g": 2400, "wr": wr, "wrA": 50.8, "wrB": 49.1, "patch": "16.24", "scope": { "patch": "16.24", "band": "emerald_plus" },
            "me": side(wr, gold, [140., 190., 120., 160., 50., 30.], [130., 120., 180., 170., 40., 5.], "Électrocution", ["Ceinture-roquette hextech", "Sablier de Zhonya", "Coiffe de Rabadon"]),
            "him": side(100.0 - wr, neg, [130., 120., 180., 170., 40., 5.], [140., 190., 120., 160., 50., 30.], "Premier coup", ["Lame du Rôdeur", "Hydre vorace", "Ange gardien"]) })
    }
    fn words(p: &Page) -> usize {
        let mut t = String::new();
        let mut tag = false;
        for c in format!("{} {}", p.answer, p.body).chars() {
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

    #[test]
    fn duel_trades_and_exact_levels() {
        let mut me = side(48.0, [20., 27., -64., -369., -701.], [380., 700., 400., 300., 280., 200.], [320., 690., 520., 360., 380., 240.], "Conquérant", ["A", "B", "C"]);
        // Ezreal perd les echanges courts, gagne les longs ; niveau 1 : 60 kills sur 100
        me["tr"] = json!([30.0, 70.0, 80.0, 40.0]);
        me["lvw"] = json!([60.0, 10.0]);
        me["lvl"] = json!([40.0, 5.0]);
        let h = when_sec(&json!({ "me": me, "imgA": "Ezreal", "imgB": "Kaisa" }), "Ezreal", "Kai'Sa", &[], "BOTTOM", &Default::default());
        assert!(h.contains("70,0") || h.contains("70.0"), "{h}");
        assert!(h.contains("courts") || h.contains("short"));
        assert!(h.contains("<h2>Qui gagne") || h.contains("<h2>Who wins"), "titre de section");
        assert!(h.contains("longs") || h.contains("extended"));
        assert!(h.contains("md-lv") && (h.contains("Niveau 1") || h.contains("Level 1")));
        assert!(!h.contains("Niveau 2") && !h.contains("Level 2"), "niveau 2 sous le seuil de 30 kills");
        // anciennes donnees sans ces champs : pas de tableau
        let old = side(48.0, [0.; 5], [100.; 6], [100.; 6], "x", ["A", "B", "C"]);
        assert!(!when_sec(&json!({ "me": old, "imgA": "a", "imgB": "b" }), "A", "B", &[], "BOTTOM", &Default::default()).contains("md-lv"));
    }

    #[test]
    fn indexable_matchup_page() {
        let u = Usual { rune: "Électrocution".into() };
        let rel = vec![("/matchup/ahri-vs-syndra/mid".to_string(), "Ahri".to_string(), "Syndra".to_string(), 1500.0, "Ahri".to_string(), "Syndra".to_string())];
        let pairs = [
            fixture("Ahri", "Ahri", "Zed", "Zed", 52.4, [60., 180., 320., 450., 520.]),
            fixture("TwistedFate", "Twisted Fate", "AurelionSol", "Aurelion Sol", 46.0, [-40., 160., 260., -90., -400.]),
            fixture("Nunu", "Nunu et Willump", "MasterYi", "Maître Yi", 50.3, [5., 2., 4., -3., 8.]),
            fixture("Caitlyn", "Caitlyn", "Kaisa", "Kai'Sa", 47.5, [-120., -210., -180., 30., 90.]),
        ];
        let mut opens = std::collections::HashSet::new();
        for (i, m) in pairs.iter().enumerate() {
            let role = if i == 3 { "BOTTOM" } else { "MIDDLE" };
            let p = compose(m, role, &u, &Usual::default(), &rel, &Extra::default());
            assert!(p.title.chars().count() <= 60, "{}", p.title);
            assert!(p.desc.chars().count() <= 155, "{}", p.desc);
            assert!(words(&p) >= 300, "{} mots : {}", words(&p), p.title);
            let all = format!("{} {} {} {}", p.title, p.desc, p.answer, p.body);
            assert!(!all.contains('—') && !all.contains('–'));
            assert!(p.body.contains("/champion/") && p.body.contains("/counters") && !p.body.contains("a-faq"));
            // graphique dessine a l'echelle depuis les valeurs du serveur, tableau a cote ; en-tete du duel
            assert!(p.body.contains("class=\"gc\"") && p.body.contains("<rect class=") && p.body.contains("md-g"), "{}", p.title);
            assert!(p.body.contains("class=\"bd a\"") && p.body.contains("class=\"bd b\""), "{}", p.title);
            assert!(p.head.contains("<h1><a ") && p.head.contains("mdx-t") && p.head.contains("mdx-k") && p.head.contains("@crumbs@") && p.head.contains(&p.answer) && !p.head.contains("—"));
            // garde-fous des conseils : pas de niveaux de combat d'equipe, pas de « sorts » pour Q/W/E, pas de -0,0
            for bad in ["14 à 18", "11 à 13", "Montez les sorts", "-0,0", "50,0 % des kills", " ils ", "1 pièces"] {
                assert!(!all.contains(bad), "{bad} : {all}");
            }
            crate::seo::champion::tests::no_gender(&all.replace(['<', '>'], " "));
            // les huit premiers mots, chiffres masques, different d'une page a l'autre
            let open: String = p.answer.split_whitespace().take(8).map(|w| w.chars().map(|c| if c.is_ascii_digit() { '#' } else { c }).collect::<String>()).collect::<Vec<_>>().join(" ");
            assert!(opens.insert(open));
            if i == 3 {
                assert!(p.title.contains("ADC") && p.h1.ends_with("en bot"));
            }
        }
        assert_eq!(t_title("Nunu et Willump", "Maître Yi", "JUNGLE"), "Nunu et Willump vs Maître Yi jungle : winrate et or | ATMapp");
        assert_eq!(short("Dr. Mundo"), "Mundo");
        assert_eq!(["Niveaux 1-2", "Level 11", "Niveau 16", "Niveau 6", "First back"].map(step_lo), [Some(1), Some(11), Some(14), Some(6), Some(9)]);
        // teintes proches ecartees de 70 degres, de part et d'autre du zero ; teintes deja lointaines gardees
        assert_eq!((apart(300, 310), apart(10, 350), apart(40, 200)), ((300, 10), (10, 300), (40, 200)));
        assert_eq!(canonical("Zed", "Ahri", "MIDDLE"), "/matchup/ahri-vs-zed/mid");
        assert_eq!(canonical("Zed", "Ahri", "BOTTOM"), "/matchup/ahri-vs-zed/adc");
        assert_eq!(elide("Kills de Ahri et que Irelia".into(), &["Ahri".into(), "Irelia".into()]), "Kills d'Ahri et qu'Irelia");
        assert_eq!((signed1(-0.04), signed1(0.26), signed(-0.4)), ("0".into(), "+0,3".into(), "0".into()));
    }

    #[test]
    fn matchup_en_anglais() {
        let u = Usual { rune: "Electrocute".into() };
        let pairs = [
            (fixture("Ahri", "Ahri", "Zed", "Zed", 52.4, [60., 180., 320., 450., 520.]), "MIDDLE"),
            (fixture("Nunu", "Nunu & Willump", "MasterYi", "Master Yi", 50.3, [5., 2., 4., -3., 8.]), "JUNGLE"),
            (fixture("Caitlyn", "Caitlyn", "Kaisa", "Kai'Sa", 47.5, [-120., -210., -180., 30., 90.]), "BOTTOM"),
        ];
        // noms d'objets et de runes du gabarit en anglais (Data Dragon les rend en anglais sur une page anglaise)
        let en_names = [("Anneau de Doran", "Doran's Ring"), ("Potion de soin", "Health Potion"), ("Sablier de Zhonya", "Zhonya's Hourglass"), ("Coiffe de Rabadon", "Rabadon's Deathcap"), ("Lame du Rôdeur", "Stalker's Blade")];
        for (m, role) in &pairs {
            let m: Value = serde_json::from_str(&en_names.iter().fold(m.to_string(), |s, (a, b)| s.replace(a, b))).unwrap();
            let p = crate::i18n::sync_scope(true, || compose(&m, role, &u, &Usual::default(), &[], &Extra::default()));
            assert!(p.title.chars().count() <= 60 && p.title.contains(": win rate"), "{}", p.title);
            assert!(p.desc.chars().count() <= 155, "{}", p.desc);
            let all = format!("{} {} {} {} {} {}", p.title, p.desc, p.h1, p.answer, p.body, p.head);
            for bad in [" de ", " des ", " en ", "parties", "pièce", "Niveaux", "Objets", " %", "à ", "—"] {
                assert!(!all.contains(bad), "{bad} : {all}");
            }
            assert!(all.contains("Who counters") && all.contains("games"), "{all}");
            if *role == "JUNGLE" {
                assert!(!p.answer.contains("lane"), "{}", p.answer);
            }
        }
        assert_eq!(crate::i18n::sync_scope(true, || t_title("Nunu & Willump", "Master Yi", "JUNGLE")), "Nunu vs Yi jungle: win rate and gold | ATMapp");
    }

    #[test]
    fn sections_du_duel() {
        // fiche du patch, page de runes complete, sorts, counters (meme nombre de lignes des deux cotes), replays
        let weak = |n: usize, foe: &str| (0..n).map(|i| json!({ "champ": format!("C{i}"), "key": if i == 0 { foe.to_string() } else { format!("C{i}") }, "name": format!("C{i}"), "g": 500, "wr": 44.0 })).collect::<Vec<_>>();
        let champ = |tier: &str, w: Vec<Value>| json!({ "entry": { "tier": tier, "wr": 50.7, "pr": 9.4, "br": 4.0, "g": 73653 },
            "pages": [{ "primary": 8100, "sub": 8200, "perks": [0, 8139, 8140, 8106, 8226, 8210, 5005, 5008, 5001], "pick": 54.7 }],
            "spells": [{ "spells": ["SummonerFlash", "SummonerDot"], "pick": 56.5 }], "matchups": { "min": 100, "weak": w } });
        let mut m = fixture("Ahri", "Ahri", "Zed", "Zed", 49.6, [-35., -211., -509., -793., -1114.]);
        m["me"]["keys"][0]["id"] = json!(8112);
        let mut ex = Extra { ca: champ("S+", weak(6, "Zed")), cb: champ("A", weak(4, "Ahri")), vids: vec![json!({ "id": "abc", "title": "Ahri Mid vs Zed", "channel": "Replays", "reg": "kr", "tier": "MASTER", "patch": "25.14", "dur": 2071 })], ..Default::default() };
        ex.ca["pages"][0]["perks"][0] = json!(8112);
        for en in [false, true] {
            let p = crate::i18n::sync_scope(en, || compose(&m, "MIDDLE", &Usual::default(), &Usual::default(), &[], &ex));
            assert!(p.body.contains("md-pc") && p.body.contains("bd-rp") && p.body.contains("bd-sp") && p.body.contains("i.ytimg.com/vi/abc/"), "{}", p.body);
            // Zed exclu des counters d'Ahri et Ahri de ceux de Zed : 3 lignes de chaque cote (le plus petit des deux)
            let ct = &p.body[p.body.find("md-ct").unwrap()..];
            let ct = &ct[..ct.find("</section>").unwrap()];
            assert_eq!(ct.matches("<li>").count(), 6, "{ct}");
            assert!(ct.contains("/matchup/ahri-vs-c1/mid") && ct.contains("56,0 %") != en);
            if en {
                // nouvelles sections seulement (les noms d'objets du gabarit sont en francais)
                let part = |cls: &str| { let x = &p.body[p.body.find(cls).unwrap()..]; x[..x.find("</section>").unwrap()].to_string() };
                let txt = ["md-pc", "md-ct", "md-vd", "bd-note", "bd-sp"].map(part).concat();
                for bad in [" de ", " des ", " en ", "parties", "Counters de", "au poste", "Page compl"] {
                    assert!(!txt.contains(bad), "{bad} : {txt}");
                }
            }
        }
    }

    #[test]
    fn conseils_gardes() {
        // ordre de competences et depart sous le winrate moyen du champion : pas de conseil
        let mut m = fixture("Yasuo", "Yasuo", "Yone", "Yone", 46.4, [-10., -20., -15., 5., 10.]);
        let t = play(&m["me"], "Yasuo", "Yone", 50.5);
        assert!(!t.contains("compétences") && !t.contains("Départ"), "{t}");
        // tranche 14-18 tres favorable mais hors phase de voie, et 50 % n'est pas un avantage
        m["me"]["duels"] = json!([{ "lv": "1-2", "w": 100, "l": 100, "wr": 50.0 }, { "lv": "14-18", "w": 90, "l": 30, "wr": 75.0 }]);
        let t = play(&m["me"], "Yasuo", "Yone", 40.0);
        assert!(!t.contains("niveaux") && !t.contains("14"), "{t}");
    }
}
