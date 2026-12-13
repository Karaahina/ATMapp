// Analyse d'un joueur a partir de ses parties : resume par partie (gold diff vs vis-a-vis...), moyennes,
// bilan coach (points faibles / forts + conseils), carte des matchups et faits marquants pour le "Wrapped".
use crate::ddragon::Dd;
use crate::matches::{CMatch, CTl};
use serde::Serialize;
use serde_json::{json, Value};
use std::collections::BTreeMap;

#[derive(Serialize, Clone)]
pub struct G {
    pub id: String,
    pub queue: i64,
    pub ts: i64,
    pub mins: f64,
    pub champ: String,
    pub champ_name: String,
    pub pos: String,
    pub win: bool,
    pub k: i64,
    pub d: i64,
    pub a: i64,
    pub cs: i64,
    pub csm: f64,
    pub gold: i64,
    pub vision: i64,
    pub vpm: f64,
    pub kp: f64,
    pub dshare: f64,
    pub solo: i64,
    pub level: i64,
    pub items: Vec<i64>,
    pub spells: Vec<i64>,
    pub opp: Option<String>,
    pub opp_name: Option<String>,
    pub opp_arch: Option<String>,
    pub gd10: Option<i64>,
    pub gd15: Option<i64>,
    pub csd10: Option<i64>,
    pub xpd15: Option<i64>,
    pub early: Option<i64>,
    pub lane: bool, // partie de Faille avec un vis-a-vis (compte pour le bilan)
    pub dmg: i64,
    pub score: i64,  // note /100 dans la partie
    pub mvp: bool,
    pub ace: bool,
    pub place: usize,
    pub team: i64,  // 100 bleu, 200 rouge
    pub rune: i64,  // rune principale (0 si la partie a ete gardee avant)
    pub sub: i64,   // arbre secondaire
    pub ps: Vec<P10>, // les joueurs de la partie, equipe bleue puis rouge
}

/// Un joueur de la partie, pour la ligne de l'historique (champion, Riot ID, equipe)
#[derive(Serialize, Clone)]
pub struct P10 {
    pub champ: String,
    pub name: String,
    pub tag: String,
    pub team: i64,
    /// poste (TOP, JUNGLE, MIDDLE, BOTTOM, UTILITY) ; vide hors Faille
    pub pos: String,
}

pub fn game_for(puuid: &str, m: &CMatch, tl: Option<&CTl>, dd: &Dd) -> Option<G> {
    let me = m.p.iter().find(|p| p.puuid == puuid)?;
    let mins = (m.dur / 60.0).max(1.0);
    let team_k: i64 = m.p.iter().filter(|p| p.team == me.team).map(|p| p.k).sum();
    let team_d: i64 = m.p.iter().filter(|p| p.team == me.team).map(|p| p.dmg).sum();
    let opp = if me.pos.is_empty() { None } else { m.p.iter().find(|p| p.team != me.team && p.pos == me.pos) };
    let fr = |t: &std::collections::HashMap<String, crate::matches::Fr>, pid: i64| t.get(&pid.to_string()).copied();
    let (mut gd10, mut gd15, mut csd10, mut xpd15, mut early) = (None, None, None, None, None);
    if let Some(t) = tl {
        early = Some(t.early.get(&me.pid.to_string()).copied().unwrap_or(0));
        if let Some(o) = opp {
            if let (Some(a), Some(b)) = (fr(&t.at10, me.pid), fr(&t.at10, o.pid)) {
                gd10 = Some(a.gold - b.gold);
                csd10 = Some(a.cs - b.cs);
            }
            if let (Some(a), Some(b)) = (fr(&t.at15, me.pid), fr(&t.at15, o.pid)) {
                gd15 = Some(a.gold - b.gold);
                xpd15 = Some(a.xp - b.xp);
            }
        }
    }
    let c = dd.champ_by_id(&me.champ);
    let vals: Vec<Value> = m.p.iter().map(|p| json!({ "team": p.team, "k": p.k, "d": p.d, "a": p.a, "dmg": p.dmg, "gold": p.gold, "vision": p.vision, "cs": p.cs, "win": p.win })).collect();
    // partie annulee (remake) : aucune note (detail::is_remake, sur la duree reelle)
    let sc = if crate::detail::is_remake(&vals, m.dur) { vec![] } else { crate::detail::scores(&vals, mins) };
    let mine = m.p.iter().position(|p| p.puuid == puuid).and_then(|n| sc.get(n).copied()).unwrap_or((0, false, false, 0));
    Some(G {
        dmg: me.dmg,
        score: mine.0,
        mvp: mine.1,
        ace: mine.2,
        place: mine.3,
        team: me.team,
        rune: me.rune,
        sub: me.sub,
        ps: {
            let mut v: Vec<&crate::matches::CP> = m.p.iter().collect();
            v.sort_by_key(|p| p.team);
            v.into_iter().map(|p| P10 { champ: dd.champ_by_id(&p.champ).id, name: p.name.clone(), tag: p.tag.clone(), team: p.team, pos: p.pos.clone() }).collect()
        },
        id: m.id.clone(),
        queue: m.queue,
        ts: m.ts,
        mins,
        champ: c.id.clone(),
        champ_name: c.name.clone(),
        pos: me.pos.clone(),
        win: me.win,
        k: me.k,
        d: me.d,
        a: me.a,
        cs: me.cs,
        csm: me.cs as f64 / mins,
        gold: me.gold,
        vision: me.vision,
        vpm: me.vision as f64 / mins,
        kp: if team_k > 0 { (me.k + me.a) as f64 * 100.0 / team_k as f64 } else { 0.0 },
        dshare: if team_d > 0 { me.dmg as f64 * 100.0 / team_d as f64 } else { 0.0 },
        solo: me.solo,
        level: me.level,
        items: me.items.clone(),
        spells: me.spells.clone(),
        opp: opp.map(|o| dd.champ_by_id(&o.champ).id),
        opp_name: opp.map(|o| dd.champ_by_id(&o.champ).name),
        opp_arch: opp.map(|o| dd.archetype(&o.champ)),
        gd10,
        gd15,
        csd10,
        xpd15,
        early,
        lane: opp.is_some() && m.p.len() == 10 && m.dur >= 15.0 * 60.0,
    })
}

fn avg(v: impl Iterator<Item = f64>) -> Option<f64> {
    let (mut s, mut n) = (0.0, 0.0);
    for x in v {
        s += x;
        n += 1.0;
    }
    if n > 0.0 { Some(s / n) } else { None }
}
fn r0(x: f64) -> f64 {
    x.round()
}
fn r1(x: f64) -> f64 {
    (x * 10.0).round() / 10.0
}
fn r2(x: f64) -> f64 {
    (x * 100.0).round() / 100.0
}

struct Target {
    csm: Option<f64>,
    vpm: f64,
    kp: f64,
    dshare: Option<f64>,
    early: f64,
}
fn target(role: &str) -> Target {
    match role {
        "TOP" => Target { csm: Some(7.0), vpm: 0.75, kp: 45.0, dshare: Some(22.0), early: 1.0 },
        "JUNGLE" => Target { csm: Some(5.8), vpm: 1.1, kp: 60.0, dshare: Some(17.0), early: 1.0 },
        "MIDDLE" => Target { csm: Some(7.5), vpm: 0.8, kp: 52.0, dshare: Some(25.0), early: 1.0 },
        "BOTTOM" => Target { csm: Some(8.0), vpm: 0.7, kp: 52.0, dshare: Some(25.0), early: 0.9 },
        "UTILITY" => Target { csm: None, vpm: 2.0, kp: 60.0, dshare: None, early: 1.3 },
        _ => Target { csm: Some(7.0), vpm: 0.8, kp: 50.0, dshare: Some(20.0), early: 1.0 },
    }
}
pub fn role_fr(r: &str) -> &'static str {
    match r {
        "TOP" => "top",
        "JUNGLE" => "jungle",
        "MIDDLE" => "mid",
        "BOTTOM" => "ADC",
        "UTILITY" => "support",
        _ => "flex",
    }
}

struct Note {
    sev: f64,
    title: String,
    fact: String,
    tip: String,
}

fn games_sorted<'a>(v: &'a [&'a G]) -> Vec<&'a &'a G> {
    let mut out: Vec<&&G> = v.iter().collect();
    out.sort_by_key(|g| g.ts);
    out
}

fn lane_tip(role: &str) -> &'static str {
    use crate::i18n::t;
    match role {
        "TOP" => t("Avant le niveau 6, rester près de sa tour quand la vague est de son côté, et n'échanger que quand l'adversaire va chercher un sbire.", "Before level 6, stay near your tower when the wave is on your side, and only trade when your opponent goes for a last hit."),
        "JUNGLE" => t("Commencer du côté de la lane qui gagne, et noter quand le jungler adverse apparaît pour deviner son chemin.", "Start on the side of the winning lane, and note when the enemy jungler shows up to guess their path."),
        "MIDDLE" => t("Pousser la vague avant de bouger : partir sans pousser coûte des sbires et des plaques.", "Push the wave before you roam: leaving without pushing costs you minions and plates."),
        "BOTTOM" => t("Jouer le niveau 2 (première vague et trois sbires de la deuxième) et reculer quand le support n'est plus visible.", "Play for level 2 (first wave plus three minions of the second) and back off when the enemy support drops out of sight."),
        "UTILITY" => t("Poser la balise de rivière avant 3 min et n'engager que si l'ADC peut suivre.", "Ward the river before 3 min and only engage when your ADC can follow."),
        _ => t("Travailler les 10 premières minutes.", "Work on your first 10 minutes."),
    }
}


pub fn report(games: &[G], dd: &Dd) -> Value {
    let lane: Vec<&G> = games.iter().filter(|g| g.lane).collect();
    let n_all = games.len();
    // role principal
    let mut roles: BTreeMap<String, usize> = BTreeMap::new();
    for g in &lane {
        *roles.entry(g.pos.clone()).or_default() += 1;
    }
    let main_role = roles.iter().max_by_key(|(_, n)| **n).map(|(r, _)| r.clone()).unwrap_or_default();
    let t = target(&main_role);
    let set: Vec<&G> = if lane.is_empty() { games.iter().collect() } else { lane.clone() };
    let n = set.len().max(1) as f64;
    let wins = set.iter().filter(|g| g.win).count();
    let (k, d, a) = (set.iter().map(|g| g.k).sum::<i64>() as f64, set.iter().map(|g| g.d).sum::<i64>() as f64, set.iter().map(|g| g.a).sum::<i64>() as f64);
    let csm = avg(set.iter().map(|g| g.csm)).unwrap_or(0.0);
    let vpm = avg(set.iter().map(|g| g.vpm)).unwrap_or(0.0);
    let kp = avg(set.iter().map(|g| g.kp)).unwrap_or(0.0);
    let dshare = avg(set.iter().map(|g| g.dshare)).unwrap_or(0.0);
    let gd10 = avg(set.iter().filter_map(|g| g.gd10.map(|x| x as f64)));
    let gd15 = avg(set.iter().filter_map(|g| g.gd15.map(|x| x as f64)));
    let csd10 = avg(set.iter().filter_map(|g| g.csd10.map(|x| x as f64)));
    let early = avg(set.iter().filter_map(|g| g.early.map(|x| x as f64)));
    let solo = avg(set.iter().map(|g| g.solo as f64)).unwrap_or(0.0);
    let ahead: Vec<&&G> = set.iter().filter(|g| g.gd15.map(|x| x > 0).unwrap_or(false)).collect();
    let behind: Vec<&&G> = set.iter().filter(|g| g.gd15.map(|x| x < 0).unwrap_or(false)).collect();
    let wr_of = |v: &[&&G]| if v.is_empty() { None } else { Some(r0(v.iter().filter(|g| g.win).count() as f64 * 100.0 / v.len() as f64)) };
    let throws: Vec<&&G> = set.iter().filter(|g| !g.win && g.gd15.map(|x| x >= 700).unwrap_or(false)).collect();
    let comebacks: Vec<&&G> = set.iter().filter(|g| g.win && g.gd15.map(|x| x <= -700).unwrap_or(false)).collect();
    let wr = wins as f64 * 100.0 / n;

    // ---- bilan coach ----
    let mut weak: Vec<Note> = vec![];
    let mut strong: Vec<Note> = vec![];
    let rf = role_fr(&main_role);
    // texte fixe dans la langue de la requete
    let tr = |fr: &str, en: &str| -> String { crate::i18n::t(fr, en).to_string() };
    if let Some(x) = gd15 {
        if x < -250.0 {
            weak.push(Note { sev: -x / 500.0, title: tr("Retard en sortie de lane", "Behind after laning"), fact: l!("{} or à 15 min face au vis-à-vis, en moyenne.", "{} gold vs your lane opponent at 15 min, on average.", r0(x)), tip: lane_tip(&main_role).into() });
        } else if x > 250.0 {
            strong.push(Note { sev: x / 500.0, title: tr("Avance en sortie de lane", "Ahead after laning"), fact: l!("+{} or à 15 min face au vis-à-vis, en moyenne.", "+{} gold vs your lane opponent at 15 min, on average.", r0(x)), tip: String::new() });
        }
    }
    if main_role != "UTILITY" {
        if let Some(x) = csd10 {
            if x < -4.0 {
                weak.push(Note {
                    sev: -x / 8.0,
                    title: tr("Moins de sbires que le vis-à-vis", "Fewer CS than your lane opponent"),
                    fact: l!("{} sbires de retard à 10 min, en moyenne.", "{} CS behind at 10 min, on average.", r0(-x)),
                    tip: tr("Faire 10 minutes de last hit en partie d'entraînement avant les ranked, sans utiliser de sorts. Repère : 80 sbires à 10 min.", "Do 10 minutes of last hitting in Practice Tool before ranked, without using spells. Benchmark: 80 CS at 10 min."),
                });
            } else if x > 5.0 {
                strong.push(Note { sev: x / 8.0, title: tr("Plus de sbires que le vis-à-vis", "More CS than your lane opponent"), fact: l!("+{} sbires à 10 min, en moyenne.", "+{} CS at 10 min, on average.", r0(x)), tip: String::new() });
            }
        }
    }
    if let (Some(tc), true) = (t.csm, main_role != "UTILITY") {
        if csm < tc - 0.8 {
            weak.push(Note {
                sev: (tc - csm) / 1.5,
                title: tr("Farm trop bas", "Low farm"),
                fact: l!("{} sbires par minute (repère en {rf} : {}).", "{} CS per minute ({rf} benchmark: {}).", r1(csm), tc),
                tip: tr("Après un combat ou un objectif, reprendre la vague la plus proche avant de faire autre chose.", "After a fight or an objective, catch the nearest wave before doing anything else."),
            });
        }
    }
    if let Some(x) = early {
        if x > t.early + 0.2 {
            weak.push(Note {
                sev: (x - t.early) / 0.8,
                title: tr("Morts avant 14 min", "Deaths before 14 min"),
                fact: l!("{} par partie en moyenne (repère : {} au maximum).", "{} per game on average (benchmark: {} at most).", r1(x), t.early),
                tip: tr("Acheter une balise de contrôle à chaque retour. Quand le jungler adverse n'est pas visible, ne pas échanger loin de sa tour.", "Buy a Control Ward every time you back. When the enemy jungler isn't visible, don't trade far from your tower."),
            });
        } else if x < t.early - 0.4 {
            strong.push(Note { sev: (t.early - x) / 0.8, title: tr("Peu de morts en début de partie", "Few early deaths"), fact: l!("{} mort avant 14 min par partie, en moyenne.", "{} deaths before 14 min per game, on average.", r1(x)), tip: String::new() });
        }
    }
    if vpm < t.vpm * 0.8 {
        weak.push(Note {
            sev: (t.vpm - vpm) / t.vpm * 2.0,
            title: tr("Vision faible", "Low vision"),
            fact: l!("{} de score de vision par minute (repère en {rf} : {}).", "{} vision score per minute ({rf} benchmark: {}).", r2(vpm), t.vpm),
            tip: tr("Poser les balises jaunes dès qu'elles sont rechargées et garder une balise de contrôle dans l'inventaire.", "Place your Stealth Wards as soon as they're back up and keep a Control Ward in your inventory."),
        });
    } else if vpm > t.vpm * 1.25 {
        strong.push(Note { sev: vpm / t.vpm - 1.0, title: tr("Bonne vision", "Good vision"), fact: l!("{} de vision par minute.", "{} vision score per minute.", r2(vpm)), tip: String::new() });
    }
    if kp < t.kp - 8.0 {
        weak.push(Note {
            sev: (t.kp - kp) / 20.0,
            title: tr("Peu présent dans les combats", "Missing fights"),
            fact: l!("{} % de participation aux kills (repère en {rf} : {} %).", "{}% kill participation ({rf} benchmark: {}%).", r0(kp), t.kp),
            tip: tr("Une minute avant un dragon ou un héraut, pousser sa vague et aller vers l'objectif.", "A minute before a dragon or Herald, push your wave and head to the objective."),
        });
    } else if kp > t.kp + 8.0 {
        strong.push(Note { sev: (kp - t.kp) / 20.0, title: tr("Présent dans les combats", "Always in the fights"), fact: l!("{} % de participation aux kills.", "{}% kill participation.", r0(kp)), tip: String::new() });
    }
    if let Some(ts) = t.dshare {
        if dshare < ts - 5.0 {
            weak.push(Note {
                sev: (ts - dshare) / 10.0,
                title: tr("Peu de dégâts pour le poste", "Low damage for the role"),
                fact: l!("{} % des dégâts de l'équipe (repère en {rf} : {} %).", "{}% of team damage ({rf} benchmark: {}%).", r0(dshare), ts),
                tip: tr("En combat, taper la cible la plus proche atteignable sans risque, au lieu d'attendre une ouverture sur le carry.", "In fights, hit the closest target you can reach safely instead of waiting for an opening on the carry."),
            });
        }
    }
    if throws.len() >= 2 {
        weak.push(Note {
            sev: throws.len() as f64 * 0.6,
            title: tr("Parties perdues avec de l'avance", "Thrown leads"),
            fact: l!("{} défaites avec plus de 700 or d'avance à 15 min.", "{} losses with a lead of more than 700 gold at 15 min.", throws.len()),
            tip: tr("Avec de l'avance, la dépenser sur une tour, un dragon ou le héraut plutôt que de chercher des kills.", "When you're ahead, spend the lead on a tower, a dragon or the Herald instead of hunting kills."),
        });
    }
    if comebacks.len() >= 2 {
        strong.push(Note { sev: comebacks.len() as f64 * 0.5, title: tr("Parties remontées", "Comebacks"), fact: l!("{} victoires après avoir été à plus de 700 or de retard à 15 min.", "{} wins after being more than 700 gold behind at 15 min.", comebacks.len()), tip: String::new() });
    }
    // ---- conseils supplementaires ----
    let wr_v = |v: &[&&G]| v.iter().filter(|g| g.win).count() as f64 * 100.0 / v.len().max(1) as f64;
    // pool de champions
    let mut per_champ: BTreeMap<String, Vec<&&G>> = BTreeMap::new();
    for g in &set {
        per_champ.entry(g.champ_name.clone()).or_default().push(g);
    }
    if set.len() >= 12 && per_champ.len() as f64 >= set.len() as f64 * 0.5 {
        weak.push(Note {
            sev: 0.9,
            title: tr("Trop de champions différents", "Too many different champions"),
            fact: l!("{} champions sur les {} dernières parties.", "{} champions in the last {} games.", per_champ.len(), set.len()),
            tip: tr("Se limiter à 2 ou 3 champions par poste pour connaître leurs matchups et leurs builds par cœur.", "Stick to 2 or 3 champions per role so you know their matchups and builds by heart."),
        });
    }
    // meilleur et pire champion (au moins 4 parties)
    let mut cw: Vec<(String, usize, f64)> = per_champ.iter().filter(|(_, v)| v.len() >= 4).map(|(c, v)| (c.clone(), v.len(), wr_v(v))).collect();
    cw.sort_by(|a, b| b.2.partial_cmp(&a.2).unwrap());
    if let Some((c, n, w)) = cw.first().filter(|x| x.2 >= 60.0) {
        strong.push(Note { sev: (w - 50.0) / 15.0, title: l!("{c}, meilleur champion", "{c}, best champion"), fact: l!("{} % de victoires sur {n} parties.", "{}% win rate over {n} games.", r0(*w)), tip: String::new() });
    }
    if let Some((c, n, w)) = cw.last().filter(|x| x.2 <= 35.0) {
        weak.push(Note {
            sev: (50.0 - w) / 20.0,
            title: l!("{c} en difficulté", "Struggling on {c}"),
            fact: l!("{} % de victoires sur {n} parties.", "{}% win rate over {n} games.", r0(*w)),
            tip: l!("Mettre {c} de côté en classé quelques jours, ou relire son build et ses matchups dans Tierlist & Builds.", "Bench {c} in ranked for a few days, or go over their build and matchups in Tier list & Builds."),
        });
    }
    // morts sur toute la partie
    let dpg = d / n;
    if dpg > 6.5 {
        weak.push(Note {
            sev: (dpg - 5.0) / 3.0,
            title: tr("Trop de morts", "Too many deaths"),
            fact: l!("{} morts par partie en moyenne.", "{} deaths per game on average.", r1(dpg)),
            tip: tr("Avant d'avancer sans vision, compter les ennemis visibles. S'il en manque deux ou plus, rester derrière sa vague.", "Before walking into fog, count the enemies you can see. If two or more are missing, stay behind your wave."),
        });
    } else if dpg < 3.5 && set.len() >= 5 {
        strong.push(Note { sev: (4.0 - dpg) / 2.0, title: tr("Peu de morts", "Few deaths"), fact: l!("{} morts par partie en moyenne.", "{} deaths per game on average.", r1(dpg)), tip: String::new() });
    }
    // retard d'experience
    if let Some(x) = avg(set.iter().filter_map(|g| g.xpd15.map(|v| v as f64))) {
        if x < -400.0 {
            weak.push(Note {
                sev: -x / 800.0,
                title: tr("Retard d'expérience", "XP deficit"),
                fact: l!("{} d'expérience à 15 min face au vis-à-vis.", "{} XP vs your lane opponent at 15 min.", r0(x)),
                tip: tr("Rentrer à la base quand la vague pousse vers l'adversaire, pas quand elle arrive sous sa tour.", "Back when the wave is pushing toward the enemy, not when it's crashing into your tower."),
            });
        }
    }
    // parties longues
    let long: Vec<&&G> = set.iter().filter(|g| g.mins >= 32.0).collect();
    if long.len() >= 4 {
        let w = wr_v(&long);
        if w <= 40.0 {
            weak.push(Note {
                sev: (50.0 - w) / 20.0,
                title: tr("Parties longues perdues", "Losing long games"),
                fact: l!("{} % de victoires au-delà de 32 min ({} parties).", "{}% win rate past 32 min ({} games).", r0(w), long.len()),
                tip: tr("En fin de partie, ne pas aller seul sur un côté sans vision. Une mort à ce moment-là coûte souvent le Nashor ou un inhibiteur.", "Late game, don't go to a side lane alone without vision. One death at that point often costs Baron or an inhibitor."),
            });
        } else if w >= 62.0 {
            strong.push(Note { sev: (w - 50.0) / 20.0, title: tr("Bon en fin de partie", "Strong late game"), fact: l!("{} % de victoires au-delà de 32 min ({} parties).", "{}% win rate past 32 min ({} games).", r0(w), long.len()), tip: String::new() });
        }
    }
    // enchainement des defaites
    let mut chrono: Vec<&&G> = games_sorted(&set);
    chrono.dedup_by(|a, b| a.id == b.id);
    let after_loss: Vec<&&G> = chrono.windows(2).filter(|w| !w[0].win).map(|w| w[1]).collect();
    if after_loss.len() >= 5 {
        let w = wr_v(&after_loss);
        if w <= 38.0 {
            weak.push(Note {
                sev: (50.0 - w) / 15.0,
                title: tr("Séries de défaites", "Losing streaks"),
                fact: l!("{} % de victoires dans la partie qui suit une défaite.", "{}% win rate in the game right after a loss.", r0(w)),
                tip: tr("Après deux défaites de suite, faire une pause d'un quart d'heure avant de relancer.", "After two losses in a row, take a 15-minute break before you queue again."),
            });
        }
    }
    // changements de role
    if lane.len() >= 10 {
        let share = roles.get(&main_role).copied().unwrap_or(0) as f64 / lane.len() as f64;
        if share < 0.5 {
            weak.push(Note {
                sev: 0.7,
                title: tr("Beaucoup de changements de rôle", "Lots of role changes"),
                fact: l!("{} % des parties en {rf}, le poste principal.", "{}% of games as {rf}, your main role.", r0(share * 100.0)),
                tip: tr("Choisir un poste principal et un secondaire en sélection, et éviter de remplir.", "Pick a main and a secondary role in champ select, and avoid Fill."),
            });
        }
    }
    // solo kills
    if solo >= 1.5 {
        strong.push(Note { sev: solo / 2.0, title: tr("Duels gagnés", "Wins duels"), fact: l!("{} kills en solo par partie.", "{} solo kills per game.", r1(solo)), tip: String::new() });
    }

    // si peu de points faibles : on ajoute les stats les plus basses par rapport a l'objectif du role (jusqu'a 3 conseils)
    if weak.len() < 3 && lane.len() >= 3 {
        let mut c: Vec<(f64, Note)> = vec![(
            vpm / t.vpm,
            Note { sev: 0.0, title: tr("À travailler : la vision", "To work on: vision"), fact: l!("{} de score de vision par minute (repère en {rf} : {}).", "{} vision score per minute ({rf} benchmark: {}).", r2(vpm), t.vpm), tip: tr("En support ou en jungle, passe à l'oracle dès le premier retour. Dans tous les rôles, une balise de contrôle par retour.", "As support or jungler, swap to Oracle Lens on your first back. In every role, buy one Control Ward per back.") },
        ), (
            kp / t.kp,
            Note { sev: 0.0, title: tr("À travailler : les combats", "To work on: fights"), fact: l!("{} % de participation aux kills (repère : {} %).", "{}% kill participation (benchmark: {}%).", r0(kp), t.kp), tip: tr("Regarder la carte avant chaque objectif neutre et arriver avec 20 secondes d'avance.", "Check the map before every neutral objective and get there 20 seconds early.") },
        )];
        if let Some(tc) = t.csm {
            c.push((csm / tc, Note { sev: 0.0, title: tr("À travailler : le farm", "To work on: farming"), fact: l!("{} sbires par minute (repère en {rf} : {}).", "{} CS per minute ({rf} benchmark: {}).", r1(csm), tc), tip: tr("Après chaque combat ou objectif, reprendre la vague la plus proche avant de rentrer.", "After every fight or objective, catch the nearest wave before you back.") }));
        }
        if let Some(x) = early {
            c.push((t.early / x.max(0.1), Note { sev: 0.0, title: tr("À travailler : le début de partie", "To work on: early game"), fact: l!("{} morts avant 14 min par partie.", "{} deaths before 14 min per game.", r1(x)), tip: tr("Avant chaque échange, chercher le jungler adverse sur la carte, et attendre tant qu'il n'est pas repéré.", "Before every trade, find the enemy jungler on the map, and wait until you've spotted them.") }));
        }
        c.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap());
        let need = 3 - weak.len();
        // pas deux fois le meme sujet (ex. « Morts avant 14 min » et « le début de partie ») ; mots francais et anglais
        let topic = |t: &str| -> &'static str {
            let t = format!("{} ", t.to_lowercase());
            if t.contains("vision") || t.contains("balise") { "vision" } else if t.contains("farm") || t.contains("sbire") || t.contains(" cs ") { "farm" } else if t.contains("14 min") || t.contains("début") || t.contains("early") { "early" } else if t.contains("combat") || t.contains("participation") || t.contains("fight") { "kp" } else { "" }
        };
        let mut added = 0;
        for (ratio, n) in c.into_iter() {
            if added >= need || ratio >= 1.0 {
                break;
            }
            let tp = topic(&n.title);
            if !weak.iter().any(|w| w.title == n.title || (!tp.is_empty() && topic(&w.title) == tp)) {
                weak.push(n);
                added += 1;
            }
        }
    }
    weak.sort_by(|a, b| b.sev.partial_cmp(&a.sev).unwrap());
    strong.sort_by(|a, b| b.sev.partial_cmp(&a.sev).unwrap());
    let note_js = |v: &[Note]| -> Value { json!(v.iter().map(|x| json!({ "title": fr_nums(&x.title), "fact": fr_nums(&x.fact), "tip": fr_nums(&x.tip) })).collect::<Vec<_>>()) };

    // verdict
    let g15 = gd15.unwrap_or(0.0);
    let (verdict, sub) = if lane.len() < 3 {
        (l!("{} parties classées sur la Faille", "{} ranked Summoner's Rift games", lane.len()), tr("Le bilan se calcule à partir de 3 parties classées avec un vis-à-vis.", "The review needs at least 3 ranked games with a lane opponent."))
    } else {
        let v = l!("{wins} victoires sur {} parties", "{wins} wins in {} games", n as usize);
        let g = r0(g15);
        // retard : nombre negatif en francais (« -400 or de retard »), positif en anglais (« 400 gold behind »)
        let gb = -g;
        let s = if g15 > 300.0 && wr >= 50.0 {
            l!("Sortie de lane : +{g} or à 15 min sur le vis-à-vis en moyenne, et l'avance se transforme en victoires.", "Laning: +{g} gold over your lane opponent at 15 min on average, and the lead turns into wins.")
        } else if g15 > 300.0 {
            l!("Sortie de lane : +{g} or en moyenne, mais la suite de la partie coûte des victoires.", "Laning: +{g} gold on average, but the rest of the game costs you wins.")
        } else if g15 < -300.0 && wr >= 50.0 {
            if crate::i18n::en() { format!("Laning: {gb} gold behind on average, yet you still win most of your games.") } else { format!("Sortie de lane : {g} or de retard en moyenne, et pourtant la majorité des parties sont gagnées.") }
        } else if g15 < -300.0 {
            if crate::i18n::en() { format!("Laning: {gb} gold behind on average. That's where you have the most to gain.") } else { format!("Sortie de lane : {g} or de retard en moyenne. C'est là qu'il y a le plus à gagner.") }
        } else {
            l!("Lanes équilibrées ({}{g} or à 15 min en moyenne). Les points ci-dessous font la différence.", "Even lanes ({}{g} gold at 15 min on average). The points below make the difference.", if g15 >= 0.0 { "+" } else { "" })
        };
        (v, s)
    };


    // ---- carte des matchups : mes champions x archetype adverse ----
    const ARCH: [&str; 6] = ["Tank", "Fighter", "Assassin", "Mage", "Marksman", "Support"];
    let mut by_champ: BTreeMap<String, Vec<&G>> = BTreeMap::new();
    for g in &lane {
        by_champ.entry(g.champ.clone()).or_default().push(g);
    }
    let mut champ_rows: Vec<(String, Vec<&G>)> = by_champ.into_iter().collect();
    champ_rows.sort_by(|a, b| b.1.len().cmp(&a.1.len()));
    let cell = |v: &[&&G]| -> Value {
        if v.is_empty() {
            return Value::Null;
        }
        let w = v.iter().filter(|g| g.win).count();
        json!({ "g": v.len(), "w": w, "gd15": avg(v.iter().filter_map(|g| g.gd15.map(|x| x as f64))).map(r0) })
    };
    let grid: Vec<Value> = champ_rows
        .iter()
        .take(6)
        .map(|(c, gs)| {
            let cells: Vec<Value> = ARCH
                .iter()
                .map(|ar| {
                    let v: Vec<&&G> = gs.iter().filter(|g| g.opp_arch.as_deref() == Some(*ar)).collect();
                    cell(&v)
                })
                .collect();
            let all: Vec<&&G> = gs.iter().collect();
            json!({ "champ": c, "name": dd.champ_by_id(c).name, "all": cell(&all), "cells": cells })
        })
        .collect();
    // matchups precis (champion adverse)
    let mut vs: BTreeMap<String, Vec<&G>> = BTreeMap::new();
    for g in &lane {
        if let Some(o) = &g.opp {
            vs.entry(o.clone()).or_default().push(g);
        }
    }
    let mut opps: Vec<Value> = vs
        .iter()
        .map(|(o, gs)| {
            let w = gs.iter().filter(|g| g.win).count();
            let gd = avg(gs.iter().filter_map(|g| g.gd15.map(|x| x as f64))).map(r0);
            json!({ "champ": o, "name": dd.champ_by_id(o).name, "arch": dd.archetype(o), "g": gs.len(), "w": w, "gd15": gd,
                    "score": (w as f64 - (gs.len() - w) as f64) * 1000.0 + gd.unwrap_or(0.0) })
        })
        .collect();
    opps.sort_by(|a, b| b["score"].as_f64().unwrap_or(0.0).partial_cmp(&a["score"].as_f64().unwrap_or(0.0)).unwrap());

    // ---- champions joues ----
    let champs: Vec<Value> = champ_rows
        .iter()
        .map(|(c, gs)| {
            let w = gs.iter().filter(|g| g.win).count();
            let (kk, dd_, aa) = (gs.iter().map(|g| g.k).sum::<i64>(), gs.iter().map(|g| g.d).sum::<i64>(), gs.iter().map(|g| g.a).sum::<i64>());
            json!({ "champ": c, "name": dd.champ_by_id(c).name, "g": gs.len(), "w": w, "kda": r2((kk + aa) as f64 / dd_.max(1) as f64),
                    "csm": r1(avg(gs.iter().map(|g| g.csm)).unwrap_or(0.0)), "gd15": avg(gs.iter().filter_map(|g| g.gd15.map(|x| x as f64))).map(r0) })
        })
        .collect();

    // ---- Wrapped ----
    use crate::i18n::t as tt;
    let title = if early.unwrap_or(9.0) < 0.6 && (k + a) / d.max(1.0) > 3.0 {
        tt("L'intouchable", "The Untouchable")
    } else if g15 > 500.0 {
        tt("Le tyran de la lane", "Lane Bully")
    } else if solo > 1.2 {
        tt("Le duelliste", "The Duelist")
    } else if vpm > t.vpm * 1.3 {
        tt("Le phare de la Faille", "Lighthouse of the Rift")
    } else if comebacks.len() >= 2 {
        tt("Le roi du comeback", "Comeback King")
    } else if kp > 65.0 {
        tt("Toujours dans le combat", "Always in the Fight")
    } else if t.csm.map(|c| csm > c + 0.8).unwrap_or(false) {
        tt("La machine à farmer", "Farming Machine")
    } else {
        tt("Le régulier", "Mr. Consistent")
    };
    let best_lead = set.iter().filter(|g| g.gd15.is_some()).max_by_key(|g| g.gd15.unwrap());
    let max_k = set.iter().max_by_key(|g| g.k);
    let best_champ = champs.iter().filter(|c| c["g"].as_u64().unwrap_or(0) >= 2).max_by(|a, b| {
        let f = |c: &Value| c["w"].as_f64().unwrap_or(0.0) / c["g"].as_f64().unwrap_or(1.0);
        f(a).partial_cmp(&f(b)).unwrap()
    });
    let nemesis = opps.iter().rev().find(|o| o["g"].as_u64().unwrap_or(0) > o["w"].as_u64().unwrap_or(0)).cloned();
    let hours = games.iter().map(|g| g.mins).sum::<f64>() / 60.0;
    let wrapped = json!({
        "title": title,
        "role": role_fr(&main_role),
        "main": champs.first().cloned(),
        "best": best_champ.cloned(),
        "nemesis": nemesis,
        "lead": best_lead.map(|g| json!({ "champ": g.champ, "name": g.champ_name, "opp": g.opp_name, "gd15": g.gd15, "win": g.win })),
        "kills": max_k.map(|g| json!({ "champ": g.champ, "name": g.champ_name, "k": g.k, "d": g.d, "a": g.a, "win": g.win })),
        "hours": r1(hours),
        "games": n_all,
    });

    json!({
        "games": n_all,
        "lane_games": lane.len(),
        "role": main_role,
        "role_fr": role_fr(&main_role),
        "stats": {
            "wr": r0(wr), "wins": wins, "n": set.len(), "kda": r2((k + a) / d.max(1.0)), "k": r1(k / n), "d": r1(d / n), "a": r1(a / n),
            "csm": r1(csm), "vpm": r2(vpm), "kp": r0(kp), "dshare": r0(dshare), "solo": r1(solo),
            "gd10": gd10.map(r0), "gd15": gd15.map(r0), "csd10": csd10.map(r1), "early": early.map(r1),
            "wr_ahead": wr_of(&ahead), "wr_behind": wr_of(&behind), "n_ahead": ahead.len(), "n_behind": behind.len(),
            "throws": throws.len(), "comebacks": comebacks.len()
        },
        "targets": { "csm": t.csm, "vpm": t.vpm, "kp": t.kp, "dshare": t.dshare, "early": t.early },
        // reperes de chaque poste (etiquettes des parties jouees hors du poste principal)
        "role_targets": (["TOP", "JUNGLE", "MIDDLE", "BOTTOM", "UTILITY"].iter().map(|r| { let x = target(r); (r.to_string(), json!({ "csm": x.csm, "vpm": x.vpm, "kp": x.kp, "dshare": x.dshare, "early": x.early })) }).collect::<serde_json::Map<String, Value>>()),
        "verdict": verdict,
        "verdict_sub": fr_nums(&sub),
        "weak": note_js(&weak[..weak.len().min(3)]),
        "strong": note_js(&strong[..strong.len().min(3)]),
        "grid": { "arch": ARCH, "rows": grid },
        "opps": opps,
        "champs": champs,
        "form": games.iter().take(20).map(|g| g.win).collect::<Vec<_>>(),
        "wrapped": wrapped,
    })
}

/// Nombres a la francaise dans un texte : 1.8 -> 1,8 et 12345 -> 12 345 (en anglais : 1.8 et 12,345)
pub fn fr_nums(s: &str) -> String {
    let (sep, dec) = if crate::i18n::en() { (',', '.') } else { ('\u{a0}', ',') };
    let c: Vec<char> = s.chars().collect();
    let mut out = String::with_capacity(s.len() + 8);
    let mut i = 0;
    while i < c.len() {
        if c[i].is_ascii_digit() && (i == 0 || !(c[i - 1].is_ascii_alphanumeric() || c[i - 1] == '.' || c[i - 1] == ':')) {
            let st = i;
            while i < c.len() && c[i].is_ascii_digit() {
                i += 1;
            }
            let int: String = c[st..i].iter().collect();
            let mut grouped = String::new();
            let n = int.len();
            for (k, ch) in int.chars().enumerate() {
                if k > 0 && (n - k) % 3 == 0 && n >= 4 {
                    grouped.push(sep);
                }
                grouped.push(ch);
            }
            out.push_str(&grouped);
            if i + 1 < c.len() && c[i] == '.' && c[i + 1].is_ascii_digit() {
                out.push(dec);
                i += 1;
                while i < c.len() && c[i].is_ascii_digit() {
                    out.push(c[i]);
                    i += 1;
                }
            }
            continue;
        }
        out.push(c[i]);
        i += 1;
    }
    out
}

#[cfg(test)]
mod fr_tests {
    #[test]
    fn nombres() {
        assert_eq!(super::fr_nums("1.8 par partie, +1208 or, 12:30, x2"), "1,8 par partie, +1\u{a0}208 or, 12:30, x2");
        assert_eq!(crate::i18n::sync_scope(true, || super::fr_nums("1.8 per game, +1208 gold, 12:30")), "1.8 per game, +1,208 gold, 12:30");
    }
    #[test]
    fn bilan_anglais() {
        let dd = crate::ddragon::Dd::new(std::env::temp_dir().join("atm-test-dd"));
        let r = crate::i18n::sync_scope(true, || super::report(&[], &dd));
        assert_eq!(r["verdict"], "0 ranked Summoner's Rift games");
        assert_eq!(r["wrapped"]["title"], "Mr. Consistent");
        let w = r["weak"].to_string();
        assert!(w.contains("benchmark") && !w.contains("repère"), "{w}");
        assert_eq!(super::report(&[], &dd)["verdict"], "0 parties classées sur la Faille");
    }
}
