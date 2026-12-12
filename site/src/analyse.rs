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
    let sc = crate::detail::scores(&vals, mins);
    let mine = m.p.iter().position(|p| p.puuid == puuid).and_then(|n| sc.get(n).copied()).unwrap_or((0, false, false, 0));
    Some(G {
        dmg: me.dmg,
        score: mine.0,
        mvp: mine.1,
        ace: mine.2,
        place: mine.3,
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
    match role {
        "TOP" => "Avant le niveau 6, reste près de ta tour quand la vague est chez toi, et échange seulement quand l'adversaire va chercher un sbire.",
        "JUNGLE" => "Commence du côté de la lane qui gagne, et note quand le jungler adverse apparaît pour deviner son chemin.",
        "MIDDLE" => "Pousse ta vague avant de bouger. Si tu pars sans pousser, tu perds des sbires et des plaques.",
        "BOTTOM" => "Joue le niveau 2 (première vague et trois sbires de la deuxième) et recule quand ton support n'est plus visible.",
        "UTILITY" => "Pose ta balise de rivière avant 3 min et n'engage que si ton ADC peut suivre.",
        _ => "Concentre-toi sur les 10 premières minutes.",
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
    if let Some(x) = gd15 {
        if x < -250.0 {
            weak.push(Note { sev: -x / 500.0, title: "Retard en sortie de lane".into(), fact: format!("{} or à 15 min face à ton vis-à-vis, en moyenne.", r0(x)), tip: lane_tip(&main_role).into() });
        } else if x > 250.0 {
            strong.push(Note { sev: x / 500.0, title: "Avance en sortie de lane".into(), fact: format!("+{} or à 15 min face à ton vis-à-vis, en moyenne.", r0(x)), tip: String::new() });
        }
    }
    if main_role != "UTILITY" {
        if let Some(x) = csd10 {
            if x < -4.0 {
                weak.push(Note {
                    sev: -x / 8.0,
                    title: "Moins de sbires que ton vis-à-vis".into(),
                    fact: format!("{} sbires de retard à 10 min, en moyenne.", r0(-x)),
                    tip: "Fais 10 minutes de last hit en partie d'entraînement avant tes ranked, sans utiliser tes sorts. Repère : 80 sbires à 10 min.".into(),
                });
            } else if x > 5.0 {
                strong.push(Note { sev: x / 8.0, title: "Plus de sbires que ton vis-à-vis".into(), fact: format!("+{} sbires à 10 min, en moyenne.", r0(x)), tip: String::new() });
            }
        }
    }
    if let (Some(tc), true) = (t.csm, main_role != "UTILITY") {
        if csm < tc - 0.8 {
            weak.push(Note {
                sev: (tc - csm) / 1.5,
                title: "Farm trop bas".into(),
                fact: format!("{} sbires par minute (repère en {rf} : {}).", r1(csm), tc),
                tip: "Après un combat ou un objectif, reprends la vague la plus proche avant de faire autre chose.".into(),
            });
        }
    }
    if let Some(x) = early {
        if x > t.early + 0.2 {
            weak.push(Note {
                sev: (x - t.early) / 0.8,
                title: "Morts avant 14 min".into(),
                fact: format!("{} par partie en moyenne (repère : {} au maximum).", r1(x), t.early),
                tip: "Achète une balise de contrôle à chaque retour. Quand le jungler adverse n'est pas visible, n'échange pas loin de ta tour.".into(),
            });
        } else if x < t.early - 0.4 {
            strong.push(Note { sev: (t.early - x) / 0.8, title: "Peu de morts en début de partie".into(), fact: format!("{} mort avant 14 min par partie, en moyenne.", r1(x)), tip: String::new() });
        }
    }
    if vpm < t.vpm * 0.8 {
        weak.push(Note {
            sev: (t.vpm - vpm) / t.vpm * 2.0,
            title: "Vision faible".into(),
            fact: format!("{} de score de vision par minute (repère en {rf} : {}).", r2(vpm), t.vpm),
            tip: "Pose tes balises jaunes dès qu'elles sont rechargées et garde une balise de contrôle dans ton inventaire.".into(),
        });
    } else if vpm > t.vpm * 1.25 {
        strong.push(Note { sev: vpm / t.vpm - 1.0, title: "Bonne vision".into(), fact: format!("{} de vision par minute.", r2(vpm)), tip: String::new() });
    }
    if kp < t.kp - 8.0 {
        weak.push(Note {
            sev: (t.kp - kp) / 20.0,
            title: "Peu présent dans les combats".into(),
            fact: format!("{} % de participation aux kills (repère en {rf} : {} %).", r0(kp), t.kp),
            tip: "Une minute avant un dragon ou un héraut, pousse ta vague et va vers l'objectif.".into(),
        });
    } else if kp > t.kp + 8.0 {
        strong.push(Note { sev: (kp - t.kp) / 20.0, title: "Présent dans les combats".into(), fact: format!("{} % de participation aux kills.", r0(kp)), tip: String::new() });
    }
    if let Some(ts) = t.dshare {
        if dshare < ts - 5.0 {
            weak.push(Note {
                sev: (ts - dshare) / 10.0,
                title: "Peu de dégâts pour ton rôle".into(),
                fact: format!("{} % des dégâts de ton équipe (repère en {rf} : {} %).", r0(dshare), ts),
                tip: "En combat, tape la cible la plus proche que tu peux atteindre sans risque, au lieu d'attendre une ouverture sur le carry.".into(),
            });
        }
    }
    if throws.len() >= 2 {
        weak.push(Note {
            sev: throws.len() as f64 * 0.6,
            title: "Parties perdues avec de l'avance".into(),
            fact: format!("{} défaites avec plus de 700 or d'avance à 15 min.", throws.len()),
            tip: "Quand tu as de l'avance, dépense-la sur une tour, un dragon ou le héraut plutôt que de chercher des kills.".into(),
        });
    }
    if comebacks.len() >= 2 {
        strong.push(Note { sev: comebacks.len() as f64 * 0.5, title: "Parties remontées".into(), fact: format!("{} victoires après avoir été à plus de 700 or de retard à 15 min.", comebacks.len()), tip: String::new() });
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
            title: "Trop de champions différents".into(),
            fact: format!("{} champions sur tes {} dernières parties.", per_champ.len(), set.len()),
            tip: "Limite-toi à 2 ou 3 champions par rôle pour connaître leurs matchups et leurs builds par cœur.".into(),
        });
    }
    // meilleur et pire champion (au moins 4 parties)
    let mut cw: Vec<(String, usize, f64)> = per_champ.iter().filter(|(_, v)| v.len() >= 4).map(|(c, v)| (c.clone(), v.len(), wr_v(v))).collect();
    cw.sort_by(|a, b| b.2.partial_cmp(&a.2).unwrap());
    if let Some((c, n, w)) = cw.first().filter(|x| x.2 >= 60.0) {
        strong.push(Note { sev: (w - 50.0) / 15.0, title: format!("{c}, ton meilleur champion"), fact: format!("{} % de victoires sur {n} parties.", r0(*w)), tip: String::new() });
    }
    if let Some((c, n, w)) = cw.last().filter(|x| x.2 <= 35.0) {
        weak.push(Note {
            sev: (50.0 - w) / 20.0,
            title: format!("{c} en difficulté"),
            fact: format!("{} % de victoires sur {n} parties.", r0(*w)),
            tip: format!("Mets {c} de côté en classé quelques jours, ou relis son build et ses matchups dans Tierlist & Builds."),
        });
    }
    // morts sur toute la partie
    let dpg = d / n;
    if dpg > 6.5 {
        weak.push(Note {
            sev: (dpg - 5.0) / 3.0,
            title: "Trop de morts".into(),
            fact: format!("{} morts par partie en moyenne.", r1(dpg)),
            tip: "Avant d'avancer sans vision, compte les ennemis visibles. S'il en manque deux ou plus, reste derrière ta vague.".into(),
        });
    } else if dpg < 3.5 && set.len() >= 5 {
        strong.push(Note { sev: (4.0 - dpg) / 2.0, title: "Peu de morts".into(), fact: format!("{} morts par partie en moyenne.", r1(dpg)), tip: String::new() });
    }
    // retard d'experience
    if let Some(x) = avg(set.iter().filter_map(|g| g.xpd15.map(|v| v as f64))) {
        if x < -400.0 {
            weak.push(Note {
                sev: -x / 800.0,
                title: "Retard d'expérience".into(),
                fact: format!("{} d'expérience à 15 min face à ton vis-à-vis.", r0(x)),
                tip: "Rentre à la base quand ta vague pousse vers l'adversaire, pas quand elle arrive sous ta tour.".into(),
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
                title: "Parties longues perdues".into(),
                fact: format!("{} % de victoires au-delà de 32 min ({} parties).", r0(w), long.len()),
                tip: "En fin de partie, ne va pas seul sur un côté sans vision. Une mort à ce moment-là coûte souvent le Nashor ou un inhibiteur.".into(),
            });
        } else if w >= 62.0 {
            strong.push(Note { sev: (w - 50.0) / 20.0, title: "Bon en fin de partie".into(), fact: format!("{} % de victoires au-delà de 32 min ({} parties).", r0(w), long.len()), tip: String::new() });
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
                title: "Séries de défaites".into(),
                fact: format!("{} % de victoires dans la partie qui suit une défaite.", r0(w)),
                tip: "Après deux défaites de suite, fais une pause d'un quart d'heure avant de relancer.".into(),
            });
        }
    }
    // changements de role
    if lane.len() >= 10 {
        let share = roles.get(&main_role).copied().unwrap_or(0) as f64 / lane.len() as f64;
        if share < 0.5 {
            weak.push(Note {
                sev: 0.7,
                title: "Beaucoup de changements de rôle".into(),
                fact: format!("{} % de tes parties en {rf}, ton rôle principal.", r0(share * 100.0)),
                tip: "Choisis un rôle principal et un secondaire en sélection, et évite de remplir.".into(),
            });
        }
    }
    // solo kills
    if solo >= 1.5 {
        strong.push(Note { sev: solo / 2.0, title: "Duels gagnés".into(), fact: format!("{} kills en solo par partie.", r1(solo)), tip: String::new() });
    }

    // si peu de points faibles : on ajoute les stats les plus basses par rapport a l'objectif du role (jusqu'a 3 conseils)
    if weak.len() < 3 && lane.len() >= 3 {
        let mut c: Vec<(f64, Note)> = vec![(
            vpm / t.vpm,
            Note { sev: 0.0, title: "À travailler : la vision".into(), fact: format!("{} de score de vision par minute (repère en {rf} : {}).", r2(vpm), t.vpm), tip: "En support ou en jungle, passe à l'oracle dès le premier retour. Dans tous les rôles, une balise de contrôle par retour.".into() },
        ), (
            kp / t.kp,
            Note { sev: 0.0, title: "À travailler : les combats".into(), fact: format!("{} % de participation aux kills (repère : {} %).", r0(kp), t.kp), tip: "Regarde la carte avant chaque objectif neutre et arrive avec 20 secondes d'avance.".into() },
        )];
        if let Some(tc) = t.csm {
            c.push((csm / tc, Note { sev: 0.0, title: "À travailler : le farm".into(), fact: format!("{} sbires par minute (repère en {rf} : {}).", r1(csm), tc), tip: "Après chaque combat ou objectif, reprends la vague la plus proche avant de rentrer.".into() }));
        }
        if let Some(x) = early {
            c.push((t.early / x.max(0.1), Note { sev: 0.0, title: "À travailler : le début de partie".into(), fact: format!("{} morts avant 14 min par partie.", r1(x)), tip: "Avant chaque échange, cherche le jungler adverse sur la carte. Si tu ne sais pas où il est, attends.".into() }));
        }
        c.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap());
        let need = 3 - weak.len();
        // pas deux fois le meme sujet (ex. « Morts avant 14 min » et « le début de partie »)
        let topic = |t: &str| -> &'static str {
            let t = t.to_lowercase();
            if t.contains("vision") || t.contains("balise") { "vision" } else if t.contains("farm") || t.contains("sbire") { "farm" } else if t.contains("14 min") || t.contains("début") { "early" } else if t.contains("combat") || t.contains("participation") { "kp" } else { "" }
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
        ("Pas encore assez de parties classées sur la Faille".to_string(), "Joue quelques ranked, puis relance l'analyse.".to_string())
    } else {
        let v = format!("{wins} victoires sur {} parties", n as usize);
        let g = r0(g15);
        let s = if g15 > 300.0 && wr >= 50.0 {
            format!("En moyenne +{g} or à 15 min sur ton vis-à-vis, et l'avance se transforme en victoires.")
        } else if g15 > 300.0 {
            format!("Tu sors de lane avec +{g} or en moyenne, mais la suite de la partie te coûte des victoires.")
        } else if g15 < -300.0 && wr >= 50.0 {
            format!("Tu sors de lane avec {g} or de retard en moyenne, et tu gagnes quand même la majorité de tes parties.")
        } else if g15 < -300.0 {
            format!("Tu sors de lane avec {g} or de retard en moyenne. C'est là qu'il y a le plus à gagner.")
        } else {
            format!("Lanes équilibrées ({}{g} or à 15 min en moyenne). Les points ci-dessous font la différence.", if g15 >= 0.0 { "+" } else { "" })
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
    let title = if early.unwrap_or(9.0) < 0.6 && (k + a) / d.max(1.0) > 3.0 {
        "L'intouchable"
    } else if g15 > 500.0 {
        "Le tyran de la lane"
    } else if solo > 1.2 {
        "Le duelliste"
    } else if vpm > t.vpm * 1.3 {
        "Le phare de la Faille"
    } else if comebacks.len() >= 2 {
        "Le roi du comeback"
    } else if kp > 65.0 {
        "Toujours dans le combat"
    } else if t.csm.map(|c| csm > c + 0.8).unwrap_or(false) {
        "La machine à farmer"
    } else {
        "Le régulier"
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

/// Nombres a la francaise dans un texte : 1.8 -> 1,8 et 12345 -> 12 345
pub fn fr_nums(s: &str) -> String {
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
                    grouped.push('\u{a0}');
                }
                grouped.push(ch);
            }
            out.push_str(&grouped);
            if i + 1 < c.len() && c[i] == '.' && c[i + 1].is_ascii_digit() {
                out.push(',');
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
    }
}
