// Analyse d'une partie enregistree, facon analyste : chronologie officielle Riot (kills, morts, objectifs,
// achats, niveaux, or / cs / xp minute par minute, positions sur la carte) et conseils tires des chiffres.
use crate::ddragon::Dd;
use serde_json::{json, Value};

fn i(v: &Value) -> i64 {
    v.as_i64().or_else(|| v.as_f64().map(|f| f as i64)).unwrap_or(0)
}
fn mmss(s: i64) -> String {
    format!("{}:{:02}", s / 60, s % 60)
}

/// Zone de la carte (Faille de l'invocateur, 0..14870), vue depuis l'equipe `team` (100 = bleue, en bas a gauche).
pub fn zone(x: i64, y: i64, team: i64) -> &'static str {
    use crate::i18n::t;
    let mine_low = team == 100; // ma base est en bas a gauche
    let (mine, theirs) = (t("ta base", "your base"), t("la base ennemie", "the enemy base"));
    if x < 3200 && y < 3200 {
        return if mine_low { mine } else { theirs };
    }
    if x > 11600 && y > 11600 {
        return if mine_low { theirs } else { mine };
    }
    let diag = (x - y).abs();
    if diag < 1300 {
        return t("la voie du milieu", "mid lane");
    }
    if x < 2300 || y > 12500 {
        return t("la voie du haut", "top lane");
    }
    if y < 2300 || x > 12500 {
        return t("la voie du bas", "bot lane");
    }
    let anti = (x + y - 14800).abs();
    if anti < 1500 {
        return if x < y { t("la rivière (haut)", "the river (top side)") } else { t("la rivière (bas)", "the river (bot side)") };
    }
    let low_half = x + y < 14800;
    if low_half == mine_low {
        t("ta jungle", "your jungle")
    } else {
        t("la jungle ennemie", "the enemy jungle")
    }
}

/// libelle des tours (repere aussi pour ignorer les tours dans les objectifs perdus)
fn tower() -> &'static str {
    crate::i18n::t("Tour", "Tower")
}

/// Reperes de CS a 10 min selon le poste (niveau correct / tres bon)
fn cs_ref(pos: &str) -> (i64, i64) {
    match pos {
        "JUNGLE" => (55, 70),
        "UTILITY" => (0, 0),
        _ => (70, 85),
    }
}

/// `m` : partie (match-v5), `t` : chronologie, `puuid` : le joueur. `refs` : builds de reference (page Matchups) ou Null.
pub fn analyse(m: &Value, t: &Value, puuid: &str, dd: &Dd, refs: &Value) -> Value {
    let info = &m["info"];
    let ps = info["participants"].as_array().cloned().unwrap_or_default();
    let Some(me) = ps.iter().find(|p| p["puuid"].as_str() == Some(puuid)).cloned() else { return Value::Null };
    let pid = i(&me["participantId"]);
    let team = i(&me["teamId"]);
    let pos = me["teamPosition"].as_str().unwrap_or("").to_string();
    let opp = ps.iter().find(|q| i(&q["teamId"]) != team && !pos.is_empty() && q["teamPosition"] == pos.as_str()).cloned();
    let opid = opp.as_ref().map(|o| i(&o["participantId"])).unwrap_or(0);
    let cname = |p: i64| -> String { ps.iter().find(|q| i(&q["participantId"]) == p).map(|q| dd.champ_by_id(q["championName"].as_str().unwrap_or("")).name).unwrap_or_else(|| "?".into()) };
    let cimg = |p: i64| -> String { ps.iter().find(|q| i(&q["participantId"]) == p).map(|q| dd.champ_by_id(q["championName"].as_str().unwrap_or("")).id).unwrap_or_default() };
    let same_team = |p: i64| ps.iter().find(|q| i(&q["participantId"]) == p).map(|q| i(&q["teamId"]) == team).unwrap_or(false);
    let frames = t["info"]["frames"].as_array().cloned().unwrap_or_default();
    let pf = |m: usize, p: i64| -> Value { frames.get(m).map(|f| f["participantFrames"][p.to_string()].clone()).unwrap_or(Value::Null) };
    let dur = i(&info["gameDuration"]);
    let win = me["win"].as_bool().unwrap_or(false);

    // ---- minute par minute : or, cs, niveau, ecart avec le vis-a-vis et entre equipes
    let mut curve = vec![];
    for (n, f) in frames.iter().enumerate() {
        let a = pf(n, pid);
        let b = if opid > 0 { pf(n, opid) } else { Value::Null };
        let cs = |v: &Value| i(&v["minionsKilled"]) + i(&v["jungleMinionsKilled"]);
        let (mut tg, mut eg) = (0, 0);
        if let Some(o) = f["participantFrames"].as_object() {
            for (k, v) in o {
                let p: i64 = k.parse().unwrap_or(0);
                if same_team(p) { tg += i(&v["totalGold"]) } else { eg += i(&v["totalGold"]) }
            }
        }
        curve.push(json!({ "min": n, "gold": i(&a["totalGold"]), "cs": cs(&a), "lvl": i(&a["level"]), "xp": i(&a["xp"]),
            "oGold": i(&b["totalGold"]), "oCs": cs(&b), "oLvl": i(&b["level"]), "teamGd": tg - eg,
            "x": i(&a["position"]["x"]), "y": i(&a["position"]["y"]) }));
    }

    // ---- evenements
    let (mut kills, mut deaths, mut items, mut objs, mut lv) = (vec![], vec![], vec![], vec![], vec![]);
    let mut olv: Vec<(i64, i64)> = vec![];
    let mut skills: Vec<i64> = vec![];
    let mut wards = 0;
    for f in &frames {
        for e in f["events"].as_array().map(|a| a.as_slice()).unwrap_or(&[]) {
            let ts = i(&e["timestamp"]) / 1000;
            let ty = e["type"].as_str().unwrap_or("");
            match ty {
                "CHAMPION_KILL" => {
                    let (k, v) = (i(&e["killerId"]), i(&e["victimId"]));
                    let assists: Vec<i64> = e["assistingParticipantIds"].as_array().map(|a| a.iter().map(i).collect()).unwrap_or_default();
                    let (x, y) = (i(&e["position"]["x"]), i(&e["position"]["y"]));
                    let minute = (ts / 60) as usize;
                    if v == pid {
                        // contexte de la mort : ennemis impliques, allies proches, or en poche, ecart d'or
                        let enemies = 1 + assists.len() as i64;
                        let me_f = pf(minute, pid);
                        let near_allies = ps.iter().filter(|q| i(&q["teamId"]) == team && i(&q["participantId"]) != pid).filter(|q| {
                            let fq = pf(minute, i(&q["participantId"]));
                            let (qx, qy) = (i(&fq["position"]["x"]), i(&fq["position"]["y"]));
                            ((qx - x).pow(2) + (qy - y).pow(2)) < 2500_i64.pow(2)
                        }).count();
                        let gd = if opid > 0 { i(&me_f["totalGold"]) - i(&pf(minute, opid)["totalGold"]) } else { 0 };
                        deaths.push(json!({ "t": ts, "x": x, "y": y, "zone": zone(x, y, team), "killer": cname(k), "killerImg": cimg(k),
                            "enemies": enemies, "allies": near_allies, "unspent": i(&me_f["currentGold"]), "gd": gd,
                            "shutdown": i(&e["shutdownBounty"]), "lvl": i(&me_f["level"]) }));
                    } else if k == pid || assists.contains(&pid) {
                        kills.push(json!({ "t": ts, "x": x, "y": y, "zone": zone(x, y, team), "victim": cname(v), "victimImg": cimg(v), "mine": k == pid,
                            "bounty": i(&e["bounty"]) + i(&e["shutdownBounty"]) }));
                    }
                }
                "ITEM_PURCHASED" if i(&e["participantId"]) == pid => {
                    let id = i(&e["itemId"]);
                    if let Some(it) = dd.item(id) {
                        if (it.complete && it.gold >= 2000) || (it.boots && it.gold > 500) {
                            items.push(json!({ "t": ts, "id": id, "name": it.name, "boots": it.boots }));
                        }
                    }
                }
                "ITEM_UNDO" if i(&e["participantId"]) == pid => {
                    let b = i(&e["beforeId"]);
                    if let Some(k) = items.iter().rposition(|x| i(&x["id"]) == b) {
                        items.remove(k);
                    }
                }
                "SKILL_LEVEL_UP" if i(&e["participantId"]) == pid && e["levelUpType"] != "EVOLVE" => skills.push(i(&e["skillSlot"])),
                "LEVEL_UP" => {
                    let l = i(&e["level"]);
                    if [6, 11, 16].contains(&l) {
                        if i(&e["participantId"]) == pid {
                            lv.push(json!({ "lvl": l, "t": ts }));
                        } else if i(&e["participantId"]) == opid {
                            olv.push((l, ts));
                        }
                    }
                }
                "WARD_PLACED" if i(&e["creatorId"]) == pid => wards += 1,
                "ELITE_MONSTER_KILL" | "BUILDING_KILL" => {
                    let k = i(&e["killerId"]);
                    let ours = if ty == "BUILDING_KILL" { i(&e["teamId"]) != team } else { i(&e["killerTeamId"]) == team };
                    let assists: Vec<i64> = e["assistingParticipantIds"].as_array().map(|a| a.iter().map(i).collect()).unwrap_or_default();
                    let label: String = if ty == "ELITE_MONSTER_KILL" {
                        match e["monsterType"].as_str().unwrap_or("") {
                            "DRAGON" if crate::i18n::en() => match e["monsterSubType"].as_str().unwrap_or("") {
                                "FIRE_DRAGON" => "Infernal Drake", "WATER_DRAGON" => "Ocean Drake", "AIR_DRAGON" => "Cloud Drake", "EARTH_DRAGON" => "Mountain Drake",
                                "HEXTECH_DRAGON" => "Hextech Drake", "CHEMTECH_DRAGON" => "Chemtech Drake", "ELDER_DRAGON" => "Elder Dragon", _ => "Dragon" }.into(),
                            "DRAGON" => format!("Dragon {}", match e["monsterSubType"].as_str().unwrap_or("") {
                                "FIRE_DRAGON" => "infernal", "WATER_DRAGON" => "océan", "AIR_DRAGON" => "nuages", "EARTH_DRAGON" => "montagne",
                                "HEXTECH_DRAGON" => "hextech", "CHEMTECH_DRAGON" => "chemtech", "ELDER_DRAGON" => "ancestral", _ => "" }),
                            "BARON_NASHOR" => "Baron".into(),
                            "RIFTHERALD" => crate::i18n::t("Héraut", "Rift Herald").into(),
                            "HORDE" => crate::i18n::t("Larves", "Voidgrubs").into(),
                            "ATAKHAN" => "Atakhan".into(),
                            _ => continue,
                        }
                    } else {
                        match e["buildingType"].as_str().unwrap_or("") {
                            "TOWER_BUILDING" => tower().into(),
                            "INHIBITOR_BUILDING" => crate::i18n::t("Inhibiteur", "Inhibitor").into(),
                            _ => continue,
                        }
                    };
                    objs.push(json!({ "t": ts, "label": label, "ours": ours, "me": k == pid || assists.contains(&pid) }));
                }
                _ => {}
            }
        }
    }
    let skill_str: String = skills.iter().take(18).map(|s| match s { 1 => 'Q', 2 => 'W', 3 => 'E', 4 => 'R', _ => '?' }).collect();

    // ---- chiffres cles
    let at = |mn: usize| curve.get(mn).cloned().unwrap_or(Value::Null);
    let c10 = at(10);
    let c15 = at(15.min(curve.len().saturating_sub(1)));
    let cs10 = i(&c10["cs"]);
    let gd10 = i(&c10["gold"]) - i(&c10["oGold"]);
    let gd15 = i(&c15["gold"]) - i(&c15["oGold"]);
    let mins = (dur as f64 / 60.0).max(1.0);
    let team_kills: i64 = ps.iter().filter(|q| i(&q["teamId"]) == team).map(|q| i(&q["kills"])).sum::<i64>().max(1);
    let kp = ((i(&me["kills"]) + i(&me["assists"])) as f64 * 100.0 / team_kills as f64).round() as i64;
    let vision_pm = i(&me["visionScore"]) as f64 / mins;
    let first_item = items.iter().find(|x| !x["boots"].as_bool().unwrap_or(false)).map(|x| i(&x["t"]));
    let my6 = lv.iter().find(|x| i(&x["lvl"]) == 6).map(|x| i(&x["t"]));
    let op6 = olv.iter().find(|x| x.0 == 6).map(|x| x.1);

    // ---- conseils (du plus important au moins important)
    let mut tips: Vec<(i32, String, &str)> = vec![];
    let early: Vec<&Value> = deaths.iter().filter(|d| i(&d["t"]) < 840).collect();
    if early.len() >= 2 {
        let zones: Vec<&str> = early.iter().map(|d| d["zone"].as_str().unwrap_or("")).collect();
        // zones de la langue de la requete (voir zone)
        let river = zones.iter().filter(|z| z.contains("rivière") || z.contains("ennemie") || z.contains("river") || z.contains("enemy")).count();
        let sub = if river == 0 { String::new() } else { l!(", dont {river} dans la rivière ou la jungle ennemie", ", {river} of them in the river or the enemy jungle") };
        tips.push((90, l!("{} morts avant 14 min{}. Avant d'avancer, cherche le jungler adverse sur la mini-carte. S'il n'est pas visible, pars du principe qu'il est près de toi.",
            "{} deaths before 14 min{}. Before you step forward, look for the enemy jungler on the minimap. If you can't see them, assume they're close to you.",
            early.len(), sub), "bad"));
    }
    let outnumbered: Vec<&Value> = deaths.iter().filter(|d| i(&d["enemies"]) >= 3 && i(&d["allies"]) == 0).collect();
    if !outnumbered.is_empty() {
        tips.push((85, l!("{} morts seul contre 3 ennemis ou plus (à {}). En milieu de partie, reste avec ton équipe, ou pousse seul uniquement quand les 5 adversaires sont visibles.",
            "{} deaths alone against 3 or more enemies (at {}). In mid game, stay with your team, or only split push when all 5 enemies are visible.",
            outnumbered.len(), outnumbered.iter().take(3).map(|d| mmss(i(&d["t"]))).collect::<Vec<_>>().join(", ")), "bad"));
    }
    let rich: Vec<&Value> = deaths.iter().filter(|d| i(&d["unspent"]) >= 1300).collect();
    if !rich.is_empty() {
        tips.push((70, l!("{} morts avec plus de 1 300 or non dépensés (jusqu'à {} or). Rentre acheter avant de te battre.",
            "{} deaths with more than 1300 unspent gold (up to {} gold). Back and buy before you fight.",
            rich.len(), rich.iter().map(|d| i(&d["unspent"])).max().unwrap_or(0)), "bad"));
    }
    // objectifs perdus juste apres une mort
    let mut lost = vec![];
    for d in &deaths {
        let td = i(&d["t"]);
        if let Some(o) = objs.iter().find(|o| !o["ours"].as_bool().unwrap_or(true) && i(&o["t"]) > td && i(&o["t"]) - td <= 60 && !o["label"].as_str().unwrap_or("").starts_with(tower())) {
            lost.push(l!("{} à {}", "{} at {}", o["label"].as_str().unwrap_or(""), mmss(i(&o["t"]))));
        }
    }
    lost.dedup();
    if !lost.is_empty() {
        tips.push((80, l!("Objectif perdu dans la minute qui a suivi ta mort : {}. Avant un objectif, reste en vie et près de ton équipe.", "Objective lost within a minute of your death: {}. Before an objective, stay alive and close to your team.", lost.join(", ")), "bad"));
    }
    let (ok, great) = cs_ref(&pos);
    if ok > 0 && !c10.is_null() {
        if cs10 < ok {
            tips.push((75, l!("{cs10} CS à 10 min (repère : {ok}, très bon : {great}). Une vague ratée, c'est environ 125 or. Fais 10 min de last hit en entraînement avant de jouer.", "{cs10} CS at 10 min (benchmark: {ok}, very good: {great}). A missed wave is worth about 125 gold. Do 10 minutes of last hitting in Practice Tool before you queue."), "bad"));
        } else if cs10 >= great {
            tips.push((40, l!("{cs10} CS à 10 min, très bon début de partie.", "{cs10} CS at 10 min, a very good start."), "good"));
        }
    }
    if opid > 0 && !c10.is_null() {
        if gd10 <= -500 {
            // retard : negatif en francais (« -600 or de retard »), positif en anglais (« 600 gold behind »)
            let s = if crate::i18n::en() { format!("{} gold behind {} at 10 min. In this matchup, play safe and wait for your jungler.", -gd10, cname(opid)) } else { format!("{} or de retard sur {} à 10 min. Dans ce matchup, joue prudent et attends ton jungler.", gd10, cname(opid)) };
            tips.push((65, s, "bad"));
        } else if gd10 >= 500 {
            let at15 = if gd15 > gd10 { l!(", +{gd15} à 15 min", ", +{gd15} at 15 min") } else { String::new() };
            tips.push((45, l!("+{gd10} or sur {} à 10 min{}.", "+{gd10} gold over {} at 10 min{}.", cname(opid), at15), "good"));
        }
    }
    if let (Some(a), Some(b)) = (my6, op6) {
        if a - b >= 45 {
            tips.push((55, l!("{} a eu son niveau 6 {} s avant toi ({} contre {}). Méfie-toi de son ultime à ce moment-là.", "{} hit level 6 {}s before you ({} vs {}). Watch out for their ultimate at that point.", cname(opid), a - b, mmss(b), mmss(a)), "bad"));
        } else if b - a >= 45 {
            tips.push((35, l!("Niveau 6 atteint {} s avant {}, le bon moment pour engager.", "Level 6 reached {}s before {}, a good window to go in.", b - a, cname(opid)), "good"));
        }
    }
    if let Some(fi) = first_item {
        if pos != "UTILITY" && fi > 15 * 60 {
            tips.push((50, l!("Premier objet complet à {}, c'est tard. Évite de rentrer avec peu d'or et prends les vagues sans risque.", "First completed item at {}, which is late. Avoid backing with little gold and take waves when it's safe.", mmss(fi)), "bad"));
        }
    }
    let vref = if pos == "UTILITY" { 2.0 } else if pos == "JUNGLE" { 1.2 } else { 0.8 };
    if vision_pm < vref * 0.7 {
        tips.push((45, l!("Vision : {:.1} par minute (repère pour ton poste : {:.1}). Une balise de contrôle à chaque retour, et des balises posées avant les objectifs.", "Vision: {:.1} per minute (benchmark for your role: {:.1}). Buy a Control Ward every time you back, and ward before objectives.", vision_pm, vref), "bad"));
    }
    if i(&me["detectorWardsPlaced"]) == 0 && dur > 1200 {
        tips.push((40, crate::i18n::t("Aucune balise de contrôle posée de la partie.", "No Control Ward placed all game.").into(), "bad"));
    }
    if kp < 40 && dur > 1200 && pos != "TOP" {
        tips.push((40, l!("Participation aux kills : {kp} %. Va plus souvent aux combats autour des objectifs.", "Kill participation: {kp}%. Join more fights around objectives."), "bad"));
    } else if kp >= 65 {
        tips.push((30, l!("Participation aux kills : {kp} %.", "Kill participation: {kp}%."), "good"));
    }
    // build par rapport aux meilleurs joueurs (page Matchups)
    let src = if refs["otp"].is_object() { &refs["otp"] } else { &refs["me"] };
    if src.is_object() {
        let pro: Vec<i64> = src["items"].as_array().map(|a| a.iter().filter(|x| !x["boots"].as_bool().unwrap_or(false)).take(3).map(|x| i(&x["id"])).collect()).unwrap_or_default();
        let mine: Vec<i64> = items.iter().map(|x| i(&x["id"])).collect();
        let missing: Vec<String> = pro.iter().filter(|p| !mine.contains(p)).filter_map(|p| dd.item(*p).map(|x| x.name)).collect();
        if !missing.is_empty() && !mine.is_empty() {
            tips.push((35, l!("Contre {}, les meilleurs joueurs prennent souvent {}, absent de ton build.", "Against {}, top players often build {}, which is missing from your build.", opp.as_ref().map(|o| dd.champ_by_id(o["championName"].as_str().unwrap_or("")).name).unwrap_or_default(), missing.join(", ")), "info"));
        }
        if let Some(sk) = src["skills"][0]["order"].as_str() {
            let mut cnt = [0; 4];
            let mut order = vec![];
            for &s in &skills {
                if (1..=3).contains(&s) {
                    cnt[s as usize] += 1;
                    if cnt[s as usize] == 5 { order.push(['Q', 'W', 'E'][s as usize - 1]) }
                }
            }
            let mine_o: String = order.into_iter().collect();
            if mine_o.len() >= 2 && !sk.starts_with(&mine_o[..1]) {
                tips.push((30, l!("Tu as monté {} en premier ; les meilleurs joueurs montent {} ({}).", "You maxed {} first; top players max {} first ({}).", &mine_o[..1], &sk[..1], sk), "info"));
            }
        }
    }
    tips.sort_by(|a, b| b.0.cmp(&a.0));
    json!({
        "id": m["metadata"]["matchId"], "start": i(&info["gameStartTimestamp"]), "dur": dur, "win": win, "queue": i(&info["queueId"]),
        "champ": dd.champ_by_id(me["championName"].as_str().unwrap_or("")).name, "champImg": dd.champ_by_id(me["championName"].as_str().unwrap_or("")).id,
        "pos": pos, "team": team, "k": i(&me["kills"]), "d": i(&me["deaths"]), "a": i(&me["assists"]),
        "cs": i(&me["totalMinionsKilled"]) + i(&me["neutralMinionsKilled"]), "dmg": i(&me["totalDamageDealtToChampions"]), "gold": i(&me["goldEarned"]),
        "vision": i(&me["visionScore"]), "kp": kp, "cs10": cs10, "gd10": gd10, "gd15": gd15,
        "opp": opp.as_ref().map(|o| json!({ "name": dd.champ_by_id(o["championName"].as_str().unwrap_or("")).name, "img": dd.champ_by_id(o["championName"].as_str().unwrap_or("")).id, "key": o["championName"] })),
        "curve": curve, "kills": kills, "deaths": deaths, "items": items, "objs": objs, "levels": lv, "skills": skill_str, "wards": wards,
        "tips": tips.iter().map(|(_, t, k)| json!({ "text": crate::analyse::fr_nums(t), "kind": k })).collect::<Vec<_>>(),
    })
}

#[cfg(test)]
mod tests {
    #[test]
    fn zones() {
        assert_eq!(super::zone(1000, 1000, 100), "ta base");
        assert_eq!(super::zone(7400, 7400, 100), "la voie du milieu");
        assert_eq!(super::zone(1500, 9000, 100), "la voie du haut");
        assert_eq!(super::zone(9500, 5300, 100), "la rivière (bas)");
        assert_eq!(super::zone(4000, 7000, 100), "ta jungle");
        assert_eq!(super::zone(4000, 7000, 200), "la jungle ennemie");
        assert_eq!(crate::i18n::sync_scope(true, || super::zone(4000, 7000, 200)), "the enemy jungle");
    }
}

#[cfg(test)]
mod demo {
    #[test]
    fn analyse_demo() {
        let m = crate::fake::respond("/lol/match/v5/matches/EUW1_x_3").unwrap();
        let t = crate::fake::respond("/lol/match/v5/matches/EUW1_x_3/timeline").unwrap();
        let pu = m["info"]["participants"][0]["puuid"].as_str().unwrap().to_string();
        let dd = crate::ddragon::Dd::new(std::env::temp_dir().join("atm-test-dd"));
        let v = super::analyse(&m, &t, &pu, &dd, &serde_json::Value::Null);
        assert!(v.is_object());
        let mut short = v.clone();
        short["curve"] = serde_json::json!(v["curve"].as_array().map(|a| a.len()));
        println!("{}", serde_json::to_string_pretty(&short).unwrap());    }
}
