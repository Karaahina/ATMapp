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

fn lane_tip(role: &str) -> &'static str {
    match role {
        "TOP" => "Avant le niveau 6, reste près de ta tour quand ta vague est chez toi et ne trade que quand l'adversaire va chercher un sbire.",
        "JUNGLE" => "Commence ton chemin du côté où ta lane gagne, et note l'heure du premier gank adverse pour deviner son chemin.",
        "MIDDLE" => "Pousse ta vague avant de bouger : un mid qui part sans pousser perd des sbires et des plaques à chaque roam.",
        "BOTTOM" => "Joue autour du niveau 2 (première vague + 3 sbires de la deuxième) et recule quand ton support n'est plus visible.",
        "UTILITY" => "Place ta ward de rivière avant la 3e minute et engage seulement quand ton ADC peut suivre.",
        _ => "Concentre-toi sur les 10 premières minutes : chaque vague et chaque mort comptent double.",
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
            weak.push(Note { sev: -x / 500.0, title: "Tu sors de ta lane en retard".into(), fact: format!("{} or à 15 min face à ton vis-à-vis, en moyenne.", r0(x)), tip: lane_tip(&main_role).into() });
        } else if x > 250.0 {
            strong.push(Note { sev: x / 500.0, title: "Tu gagnes ta lane".into(), fact: format!("+{} or à 15 min face à ton vis-à-vis, en moyenne.", r0(x)), tip: String::new() });
        }
    }
    if main_role != "UTILITY" {
        if let Some(x) = csd10 {
            if x < -4.0 {
                weak.push(Note {
                    sev: -x / 8.0,
                    title: "Tu perds la guerre des sbires".into(),
                    fact: format!("{} sbires de retard à 10 min sur ton vis-à-vis.", r0(-x)),
                    tip: "10 minutes de last hit en partie personnalisée avant de lancer une ranked : vise 80 sbires à 10 min, sans sorts.".into(),
                });
            } else if x > 5.0 {
                strong.push(Note { sev: x / 8.0, title: "Tu farmes mieux que ton adversaire".into(), fact: format!("+{} sbires à 10 min en moyenne.", r0(x)), tip: String::new() });
            }
        }
    }
    if let (Some(tc), true) = (t.csm, main_role != "UTILITY") {
        if csm < tc - 0.8 {
            weak.push(Note {
                sev: (tc - csm) / 1.5,
                title: "Tu laisses trop d'or sur la carte".into(),
                fact: format!("{} sbires par minute, l'objectif en {rf} est {}.", r1(csm), tc),
                tip: "Entre deux combats, reviens toujours sur la vague la plus proche avant de chercher autre chose.".into(),
            });
        }
    }
    if let Some(x) = early {
        if x > t.early + 0.2 {
            weak.push(Note {
                sev: (x - t.early) / 0.8,
                title: "Tu meurs trop tôt".into(),
                fact: format!("{} morts avant 14 min par partie.", r1(x)),
                tip: "Achète une balise de contrôle à chaque retour et regarde la mini-carte à chaque vague : si le jungler adverse n'est pas visible, recule.".into(),
            });
        } else if x < t.early - 0.4 {
            strong.push(Note { sev: (t.early - x) / 0.8, title: "Tu ne donnes rien en début de partie".into(), fact: format!("Seulement {} mort avant 14 min par partie.", r1(x)), tip: String::new() });
        }
    }
    if vpm < t.vpm * 0.8 {
        weak.push(Note {
            sev: (t.vpm - vpm) / t.vpm * 2.0,
            title: "Tu joues dans le noir".into(),
            fact: format!("{} de score de vision par minute, l'objectif en {rf} est {}.", r2(vpm), t.vpm),
            tip: "Pose tes deux balises jaunes dès qu'elles sont prêtes et garde une balise de contrôle sur toi toute la partie.".into(),
        });
    } else if vpm > t.vpm * 1.25 {
        strong.push(Note { sev: vpm / t.vpm - 1.0, title: "Tu éclaires la carte".into(), fact: format!("{} de vision par minute.", r2(vpm)), tip: String::new() });
    }
    if kp < t.kp - 8.0 {
        weak.push(Note {
            sev: (t.kp - kp) / 20.0,
            title: "Tu es loin des combats".into(),
            fact: format!("{} % de participation aux kills, l'objectif en {rf} est {} %.", r0(kp), t.kp),
            tip: "Quand un dragon ou un héraut apparaît dans moins d'une minute, sois déjà en route avec ta vague poussée.".into(),
        });
    } else if kp > t.kp + 8.0 {
        strong.push(Note { sev: (kp - t.kp) / 20.0, title: "Tu es dans tous les combats".into(), fact: format!("{} % de participation aux kills.", r0(kp)), tip: String::new() });
    }
    if let Some(ts) = t.dshare {
        if dshare < ts - 5.0 {
            weak.push(Note {
                sev: (ts - dshare) / 10.0,
                title: "Tu fais peu de dégâts pour ton rôle".into(),
                fact: format!("{} % des dégâts de ton équipe, l'objectif en {rf} est {} %.", r0(dshare), ts),
                tip: "En combat, place-toi pour frapper la cible la plus proche sans risque plutôt que d'attendre l'ouverture parfaite.".into(),
            });
        }
    }
    if throws.len() >= 2 {
        weak.push(Note {
            sev: throws.len() as f64 * 0.6,
            title: "Tu perds des parties déjà gagnées".into(),
            fact: format!("{} défaites alors que tu avais plus de 700 or d'avance à 15 min.", throws.len()),
            tip: "Avec de l'avance, transforme-la en objectifs : tour, dragon, héraut. Une avance qui ne prend rien finit par fondre.".into(),
        });
    }
    if comebacks.len() >= 2 {
        strong.push(Note { sev: comebacks.len() as f64 * 0.5, title: "Tu ne lâches jamais".into(), fact: format!("{} victoires après avoir été à plus de 700 or de retard à 15 min.", comebacks.len()), tip: String::new() });
    }
    // aucun point faible net : on montre quand meme la stat la plus basse par rapport a l'objectif du role
    if weak.is_empty() && lane.len() >= 3 {
        let mut c: Vec<(f64, Note)> = vec![(
            vpm / t.vpm,
            Note { sev: 0.0, title: "Ton prochain palier : la vision".into(), fact: format!("{} de vision par minute pour un objectif de {} en {rf}.", r2(vpm), t.vpm), tip: "Remplace ta balise jaune par l'oracle dès le premier retour si tu joues support ou jungle, et pose une balise de contrôle par retour.".into() },
        ), (
            kp / t.kp,
            Note { sev: 0.0, title: "Ton prochain palier : les combats".into(), fact: format!("{} % de participation aux kills pour un objectif de {} %.", r0(kp), t.kp), tip: "Regarde la carte à chaque objectif neutre : arriver 20 secondes plus tôt suffit souvent à transformer un combat.".into() },
        )];
        if let Some(tc) = t.csm {
            c.push((csm / tc, Note { sev: 0.0, title: "Ton prochain palier : le farm".into(), fact: format!("{} sbires par minute pour un objectif de {} en {rf}.", r1(csm), tc), tip: "Après chaque combat ou objectif, reprends la vague la plus proche avant de retourner en base.".into() }));
        }
        if let Some(x) = early {
            c.push((t.early / x.max(0.1), Note { sev: 0.0, title: "Ton prochain palier : survivre plus tôt".into(), fact: format!("{} morts avant 14 min par partie.", r1(x)), tip: "Avant chaque trade, demande-toi où est le jungler adverse. Sans réponse, attends.".into() }));
        }
        c.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap());
        if let Some((_, n)) = c.into_iter().next() {
            weak.push(n);
        }
    }
    weak.sort_by(|a, b| b.sev.partial_cmp(&a.sev).unwrap());
    strong.sort_by(|a, b| b.sev.partial_cmp(&a.sev).unwrap());
    let note_js = |v: &[Note]| -> Value { json!(v.iter().map(|x| json!({ "title": x.title, "fact": x.fact, "tip": x.tip })).collect::<Vec<_>>()) };

    // verdict
    let g15 = gd15.unwrap_or(0.0);
    let (verdict, sub) = if lane.len() < 3 {
        ("Pas encore assez de parties classées sur la Faille".to_string(), "Joue quelques ranked puis relance l'analyse.".to_string())
    } else if g15 > 300.0 && wr >= 50.0 {
        ("Domine sa lane et le confirme".into(), "Les avances prises tôt se transforment en victoires.".into())
    } else if g15 > 300.0 {
        ("Gagne sa lane, puis perd la partie".into(), "Le retard ne vient pas de la lane : c'est la suite qui coûte des parties.".into())
    } else if g15 < -300.0 && wr >= 50.0 {
        ("Perd sa lane mais retourne les parties".into(), "Le milieu et la fin de partie compensent des débuts difficiles.".into())
    } else if g15 < -300.0 {
        ("La lane fait mal, et tout part de là".into(), "Corriger les 15 premières minutes changera le plus de résultats.".into())
    } else {
        ("Régulier en lane, tout se joue sur les détails".into(), "Ni avance ni retard à 15 min : les points ci-dessous feront la différence.".into())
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
        "verdict_sub": sub,
        "weak": note_js(&weak[..weak.len().min(3)]),
        "strong": note_js(&strong[..strong.len().min(3)]),
        "grid": { "arch": ARCH, "rows": grid },
        "opps": opps,
        "champs": champs,
        "form": games.iter().take(20).map(|g| g.win).collect::<Vec<_>>(),
        "wrapped": wrapped,
    })
}
