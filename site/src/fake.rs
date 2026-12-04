// Mode demo : fabrique des reponses au format exact de l'API Riot (comptes, rangs, maitrise, parties, timelines,
// partie en direct). Tout est deterministe : le meme pseudo donne toujours le meme joueur.
// Chaque joueur fictif a un profil (role, champions, forces/faiblesses) pour que l'analyse ait du sens.
use crate::ddragon::BUILTIN;
use serde_json::{json, Value};

fn fnv(s: &str) -> u64 {
    let mut h: u64 = 0xcbf29ce484222325;
    for b in s.bytes() {
        h ^= b as u64;
        h = h.wrapping_mul(0x100000001b3);
    }
    h
}
struct Rng(u64);
impl Rng {
    fn new(seed: u64) -> Self {
        Rng(seed ^ 0x9E3779B97F4A7C15)
    }
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }
    fn f(&mut self) -> f64 {
        (self.next() % 1_000_000) as f64 / 1_000_000.0
    }
    fn range(&mut self, a: i64, b: i64) -> i64 {
        a + (self.next() % ((b - a + 1) as u64)) as i64
    }
    fn normal(&mut self) -> f64 {
        (0..6).map(|_| self.f()).sum::<f64>() - 3.0
    }
    fn pick<'a, T>(&mut self, v: &'a [T]) -> &'a T {
        &v[(self.next() % v.len() as u64) as usize]
    }
}

fn hex(s: &str) -> String {
    s.bytes().map(|b| format!("{b:02x}")).collect()
}
fn unhex(s: &str) -> Option<String> {
    let b: Option<Vec<u8>> = (0..s.len() / 2).map(|i| u8::from_str_radix(s.get(i * 2..i * 2 + 2)?, 16).ok()).collect();
    String::from_utf8(b?).ok()
}
fn puuid_of(name: &str, tag: &str) -> String {
    format!("demo-{}", hex(&format!("{name}#{tag}")))
}
fn who(puuid: &str) -> (String, String) {
    let s = puuid.strip_prefix("demo-").and_then(unhex).unwrap_or_else(|| "Inconnu#EUW".into());
    let (n, t) = s.split_once('#').unwrap_or((&s, "EUW"));
    (n.to_string(), t.to_string())
}

const ROLES: [&str; 5] = ["TOP", "JUNGLE", "MIDDLE", "BOTTOM", "UTILITY"];
fn pool(role: &str) -> &'static [&'static str] {
    match role {
        "TOP" => &["Garen", "Darius", "Fiora", "Sett", "Ornn", "Malphite"],
        "JUNGLE" => &["LeeSin", "Vi", "Viego", "Sejuani", "Kayn", "Graves"],
        "MIDDLE" => &["Ahri", "Zed", "Syndra", "Orianna", "Yasuo", "Fizz", "Katarina", "Talon", "Akali", "Veigar"],
        "BOTTOM" => &["Jinx", "Kaisa", "Ezreal", "Caitlyn", "Vayne", "Jhin"],
        _ => &["Thresh", "Nautilus", "Leona", "Lulu", "Nami", "Morgana", "Lux"],
    }
}
fn key_of(id: &str) -> i64 {
    BUILTIN.iter().find(|c| c.0 == id).map(|c| c.2).unwrap_or(1)
}
fn arch_of(id: &str) -> &'static str {
    BUILTIN.iter().find(|c| c.0 == id).map(|c| c.3.split(' ').next().unwrap_or("Fighter")).unwrap_or("Fighter")
}
const NAMES: [&str; 18] = [
    "Pingu Flash", "Tilted Teemo", "Wardless", "MidOrFeed", "Le Sanglier", "Baron Volé", "Smurf de Lyon", "Cs à 4", "Kamikaze Yuumi",
    "Gank Raté", "Ping Bleu", "Ult dans le vide", "Botlane Tranquille", "Le Retour", "Zhonya Trop Tard", "Faker du 93", "Nid de Poule", "Ward Jaune",
];
const TIERS: [&str; 9] = ["IRON", "BRONZE", "SILVER", "GOLD", "PLATINUM", "EMERALD", "DIAMOND", "MASTER", "GRANDMASTER"];
const DIVS: [&str; 4] = ["IV", "III", "II", "I"];

/// Profil fictif d'un joueur (stable pour un meme puuid)
struct Prof {
    role: &'static str,
    champs: Vec<&'static str>,
    bias: f64,              // gold diff moyen a 15 min
    weak_arch: &'static str, // archetype qui lui pose probleme
    early: f64,
    vpm_f: f64,
    csm: f64,
    skill: f64,
}
fn prof(puuid: &str) -> Prof {
    let mut r = Rng::new(fnv(puuid));
    let role = *r.pick(&ROLES);
    let p = pool(role);
    let mut champs: Vec<&'static str> = vec![];
    while champs.len() < 4 {
        let c = *r.pick(p);
        if !champs.contains(&c) {
            champs.push(c);
        }
    }
    Prof {
        role,
        champs,
        bias: r.range(-650, 750) as f64,
        weak_arch: *r.pick(&["Tank", "Fighter", "Assassin", "Mage", "Marksman"]),
        early: 0.4 + r.f() * 1.8,
        vpm_f: 0.55 + r.f() * 0.9,
        csm: 5.6 + r.f() * 2.8,
        skill: r.normal() * 0.25,
    }
}

fn account(name: &str, tag: &str) -> Value {
    json!({ "puuid": puuid_of(name, tag), "gameName": name, "tagLine": tag })
}

fn league(puuid: &str) -> Value {
    let mut r = Rng::new(fnv(puuid) ^ 7);
    let t = r.range(1, 8) as usize;
    let tier = TIERS[t];
    let apex = tier == "MASTER" || tier == "GRANDMASTER";
    let w = r.range(40, 260);
    let l = (w as f64 * (0.8 + r.f() * 0.4)) as i64;
    let mut out = vec![json!({ "queueType": "RANKED_SOLO_5x5", "tier": tier, "rank": if apex { "I" } else { DIVS[r.range(0, 3) as usize] },
        "leaguePoints": if apex { r.range(40, 900) } else { r.range(0, 99) }, "wins": w, "losses": l, "puuid": puuid })];
    if r.f() > 0.4 {
        out.push(json!({ "queueType": "RANKED_FLEX_SR", "tier": TIERS[(t.max(1) - 1).min(6)], "rank": DIVS[r.range(0, 3) as usize],
            "leaguePoints": r.range(0, 99), "wins": r.range(10, 60), "losses": r.range(10, 60), "puuid": puuid }));
    }
    json!(out)
}

fn mastery_top(puuid: &str, count: usize) -> Value {
    let p = prof(puuid);
    let mut r = Rng::new(fnv(puuid) ^ 11);
    let mut list: Vec<&str> = p.champs.clone();
    for c in pool(p.role).iter().chain(pool(ROLES[(ROLES.iter().position(|x| *x == p.role).unwrap() + 2) % 5]).iter()) {
        if !list.contains(c) {
            list.push(c);
        }
    }
    let mut pts = 280_000 + r.range(0, 500_000);
    let v: Vec<Value> = list
        .iter()
        .take(count)
        .map(|c| {
            let lvl = if pts > 100_000 { 10 + pts / 150_000 } else if pts > 21_600 { 7 } else { 5 };
            let o = json!({ "puuid": puuid, "championId": key_of(c), "championLevel": lvl, "championPoints": pts, "lastPlayTime": 1_764_000_000_000i64 });
            pts = (pts as f64 * (0.35 + r.f() * 0.35)) as i64;
            o
        })
        .collect();
    json!(v)
}

/// Une partie complete (ou sa timeline) : tout est recalcule a partir de l'identifiant.
fn game(id: &str, want_tl: bool) -> Option<Value> {
    let body = id.strip_prefix("EUW1_")?;
    let (pu, idx) = body.rsplit_once('_')?;
    let puuid = format!("demo-{pu}");
    let idx: u64 = idx.parse().ok()?;
    let p = prof(&puuid);
    let (me_name, me_tag) = who(&puuid);
    let mut r = Rng::new(fnv(&puuid) ^ (idx * 7919 + 1));
    let my_team = if r.f() < 0.5 { 100 } else { 200 };
    let my_role = if r.f() < 0.82 { p.role } else { *r.pick(&ROLES) };
    let my_champ = if my_role == p.role { if r.f() < 0.55 { p.champs[0] } else { *r.pick(&p.champs) } } else { *r.pick(pool(my_role)) };
    let mins = r.range(21, 37) as f64 + r.f();
    // participants : 5 roles x 2 equipes, champions sans doublon
    let mut used = vec![my_champ];
    let mut ps: Vec<(i64, i64, &str, &str, String, String, bool)> = vec![];
    for (ti, team) in [100, 200].iter().enumerate() {
        for (ri, role) in ROLES.iter().enumerate() {
            let pid = (ti * 5 + ri + 1) as i64;
            let mine = *team == my_team && *role == my_role;
            let champ = if mine {
                my_champ
            } else {
                let mut c = *r.pick(pool(role));
                let mut tries = 0;
                while used.contains(&c) && tries < 20 {
                    c = *r.pick(pool(role));
                    tries += 1;
                }
                used.push(c);
                c
            };
            let (name, tag) = if mine {
                (me_name.clone(), me_tag.clone())
            } else {
                let mut n = NAMES[(r.next() % NAMES.len() as u64) as usize].to_string();
                while n == me_name || ps.iter().any(|x| x.4 == n) {
                    n = NAMES[(r.next() % NAMES.len() as u64) as usize].to_string();
                }
                (n, "EUW".to_string())
            };
            ps.push((pid, *team, *role, champ, name, tag, mine));
        }
    }
    let opp_champ = ps.iter().find(|x| x.1 != my_team && x.2 == my_role).map(|x| x.3).unwrap_or("Garen");
    let mut gd15 = p.bias + r.normal() * 650.0;
    if arch_of(opp_champ) == p.weak_arch {
        gd15 -= 1100.0;
    }
    if my_champ == p.champs[0] {
        gd15 += 250.0;
    }
    let gd10 = gd15 * 0.62 + r.normal() * 150.0;
    let win = r.f() < 1.0 / (1.0 + (-(gd15 / 1100.0 + p.skill)).exp());
    let early_d = (p.early + r.normal() * 0.6).round().max(0.0) as i64;
    let win_team = if win { my_team } else if my_team == 100 { 200 } else { 100 };

    if want_tl {
        let mut f10 = serde_json::Map::new();
        let mut f15 = serde_json::Map::new();
        for x in &ps {
            let base = |m: f64| -> (f64, f64, f64) {
                match x.2 {
                    "UTILITY" => (2300.0 * m, 8.0 * m, 3600.0 * m),
                    "JUNGLE" => (3200.0 * m, 52.0 * m, 4300.0 * m),
                    _ => (3400.0 * m, 72.0 * m, 4500.0 * m),
                }
            };
            let lane_sign = if x.2 == my_role { if x.1 == my_team { 0.5 } else { -0.5 } } else { 0.0 };
            for (m, gd, map) in [(1.0, gd10, &mut f10), (1.65, gd15, &mut f15)] {
                let (g, cs, xp) = base(m);
                let noise = if lane_sign == 0.0 { r.normal() * 250.0 } else { 0.0 };
                let gold = g + lane_sign * gd + noise;
                let csv = cs + lane_sign * gd / 32.0 + noise / 40.0;
                map.insert(
                    x.0.to_string(),
                    json!({ "participantId": x.0, "totalGold": gold.round() as i64, "minionsKilled": (csv * 0.85).max(0.0).round() as i64,
                            "jungleMinionsKilled": (csv * 0.15).max(0.0).round() as i64, "xp": (xp + lane_sign * gd * 0.8).round() as i64 }),
                );
            }
        }
        let my_pid = ps.iter().find(|x| x.6).map(|x| x.0).unwrap_or(1);
        let mut events = vec![];
        for _ in 0..early_d {
            events.push(json!({ "type": "CHAMPION_KILL", "timestamp": r.range(150_000, 830_000), "victimId": my_pid, "killerId": if my_pid > 5 { 1 } else { 6 } }));
        }
        let mut frames: Vec<Value> = (0..=mins as usize).map(|i| json!({ "timestamp": i * 60_000, "participantFrames": {}, "events": [] })).collect();
        frames[10]["participantFrames"] = Value::Object(f10);
        frames[15]["participantFrames"] = Value::Object(f15);
        frames[5]["events"] = json!(events);
        // achats et competences (pour l'ordre d'achat et l'ordre des sorts)
        let build = [(1055i64, 0.2), (2003, 0.2), (1036, 4.0), (3006, 7.0), (6672, 12.0), (3036, 18.0), (3031, 23.0), (3072, 27.0)];
        let order = [1, 2, 3, 1, 1, 4, 1, 2, 1, 2, 4, 2, 2, 3, 3, 4, 3, 3];
        for x in &ps {
            for (it, mn) in build {
                let t = ((mn * 60_000.0) + r.f() * 40_000.0) as i64;
                let fi = ((t / 60_000) as usize + 1).min(frames.len() - 1);
                if let Some(a) = frames[fi]["events"].as_array_mut() { a.push(json!({ "type": "ITEM_PURCHASED", "timestamp": t, "participantId": x.0, "itemId": it })); }
            }
            let mut t = 0i64;
            for (lvl, sk) in order.iter().enumerate() {
                t += if lvl == 1 { r.range(80_000, 140_000) } else { r.range(60_000, 110_000) };
                let fi = ((t / 60_000) as usize + 1).min(frames.len() - 1);
                if let Some(a) = frames[fi]["events"].as_array_mut() {
                    a.push(json!({ "type": "SKILL_LEVEL_UP", "timestamp": t, "participantId": x.0, "skillSlot": sk, "levelUpType": "NORMAL" }));
                    a.push(json!({ "type": "LEVEL_UP", "timestamp": t, "participantId": x.0, "level": lvl + 2 }));
                }
            }
        }
        return Some(json!({ "metadata": { "matchId": id }, "info": { "frames": frames } }));
    }

    let parts: Vec<Value> = ps
        .iter()
        .map(|x| {
            let won = x.1 == win_team;
            let sup = x.2 == "UTILITY";
            let csm = if x.6 { p.csm + r.normal() * 0.5 } else if sup { 1.0 + r.f() } else if x.2 == "JUNGLE" { 5.5 + r.f() } else { 6.0 + r.f() * 2.5 };
            let cs = if x.6 && sup { (mins * 1.2) as i64 } else { (csm * mins) as i64 };
            let k = if sup { r.range(0, 4) } else { r.range(1, 11) } + if won { 2 } else { 0 } + if x.6 && gd15 > 0.0 { 2 } else { 0 };
            let d = r.range(1, 8) + if won { 0 } else { 2 } + if x.6 { early_d.min(3) } else { 0 };
            let a = if sup { r.range(6, 20) } else { r.range(2, 12) } + if won { 4 } else { 0 };
            let vpm = if sup { 1.9 } else if x.2 == "JUNGLE" { 1.0 } else { 0.7 } * if x.6 { p.vpm_f * 1.25 } else { 0.8 + r.f() * 0.5 };
            let items: Vec<i64> = vec![3031, 3006, 6672, 3036, 3072, 0, 3340];
            let pu = if x.6 { puuid.clone() } else { puuid_of(&x.4, &x.5) };
            json!({
                "participantId": x.0, "puuid": pu, "riotIdGameName": x.4, "riotIdTagline": x.5, "teamId": x.1, "teamPosition": x.2,
                "championName": x.3, "championId": key_of(x.3), "kills": k, "deaths": d, "assists": a, "totalMinionsKilled": (cs as f64 * 0.85) as i64,
                "neutralMinionsKilled": (cs as f64 * 0.15) as i64, "goldEarned": (mins * if sup { 290.0 } else { 410.0 }) as i64 + k * 300,
                "totalDamageDealtToChampions": ((if sup { 7000.0 } else { 14000.0 }) + k as f64 * 1900.0 + r.f() * 6000.0) as i64,
                "visionScore": (vpm * mins) as i64, "wardsPlaced": (vpm * mins * 0.5) as i64, "visionWardsBoughtInGame": r.range(0, 6),
                "challenges": { "soloKills": if x.6 { r.range(0, if gd15 > 0.0 { 3 } else { 1 }) } else { r.range(0, 2) } },
                "win": won, "champLevel": r.range(13, 18), "item0": items[0], "item1": items[1], "item2": items[2], "item3": items[3],
                "item4": if won { items[4] } else { 0 }, "item5": items[5], "item6": items[6], "summoner1Id": 4, "summoner2Id": if x.2 == "JUNGLE" { 11 } else if sup { 14 } else { 12 },
                "perks": { "statPerks": { "offense": 5008, "flex": 5008, "defense": 5011 }, "styles": [
                    { "description": "primaryStyle", "style": 8000, "selections": [{ "perk": 8010 }, { "perk": 9111 }, { "perk": 9104 }, { "perk": 8299 }] },
                    { "description": "subStyle", "style": 8400, "selections": [{ "perk": 8444 }, { "perk": 8242 }] }] },
                "spell1Casts": r.range(60, 200), "spell2Casts": r.range(20, 80), "spell3Casts": r.range(20, 90), "spell4Casts": r.range(3, 14),
                "summoner1Casts": r.range(2, 7), "summoner2Casts": r.range(2, 6),
                "allInPings": r.range(0, 4), "assistMePings": r.range(0, 5), "enemyMissingPings": r.range(0, 8), "onMyWayPings": r.range(0, 6), "getBackPings": r.range(0, 3), "dangerPings": r.range(0, 3),
                "wardsKilled": r.range(0, 8), "detectorWardsPlaced": r.range(0, 5), "damageDealtToObjectives": r.range(1000, 30000), "totalDamageTaken": r.range(12000, 40000),
                "totalHeal": r.range(1000, 12000), "turretPlatesTaken": r.range(0, 5), "firstBloodKill": false, "timeCCingOthers": r.range(5, 60)
            })
        })
        .collect();
    let day = 86_400_000i64;
    Some(json!({ "metadata": { "matchId": id }, "info": {
        "queueId": 420, "gameDuration": (mins * 60.0) as i64, "gameStartTimestamp": 1_764_700_000_000i64 - idx as i64 * day / 3,
        "participants": parts, "teams": ([100, 200].iter().map(|t| json!({ "teamId": t, "win": *t == win_team,
            "bans": [{ "championId": 157 }, { "championId": 238 }, { "championId": 555 }, { "championId": 122 }, { "championId": 64 }],
            "objectives": { "baron": { "kills": if *t == win_team { 1 } else { 0 } }, "dragon": { "kills": if *t == win_team { 3 } else { 1 } }, "riftHerald": { "kills": 1 },
                "horde": { "kills": 3 }, "tower": { "kills": if *t == win_team { 9 } else { 3 } }, "inhibitor": { "kills": if *t == win_team { 1 } else { 0 } }, "champion": { "kills": 0 } } })).collect::<Vec<_>>()) } }))
}

fn live(puuid: &str) -> Value {
    let p = prof(puuid);
    let (n, t) = who(puuid);
    let mut r = Rng::new(fnv(puuid) ^ 99);
    let mut used = vec![];
    let mut parts = vec![];
    for team in [100, 200] {
        for role in ROLES {
            let mine = team == 100 && role == p.role;
            let c = if mine { p.champs[0] } else {
                let mut c = *r.pick(pool(role));
                while used.contains(&c) { c = *r.pick(pool(role)); }
                c
            };
            used.push(c);
            let (nm, tg) = if mine { (n.clone(), t.clone()) } else { (NAMES[(r.next() % NAMES.len() as u64) as usize].to_string(), "EUW".into()) };
            parts.push(json!({ "puuid": if mine { puuid.to_string() } else { puuid_of(&nm, &tg) }, "teamId": team, "championId": key_of(c),
                "riotId": format!("{nm}#{tg}"), "spell1Id": 4, "spell2Id": if role == "JUNGLE" { 11 } else if role == "UTILITY" { 14 } else { 12 } }));
        }
    }
    json!({ "gameId": 1, "gameMode": "CLASSIC", "gameQueueConfigId": 420, "gameLength": 734, "participants": parts })
}

/// Repond a un chemin de l'API Riot (None = 404)
pub fn respond(path: &str) -> Option<Value> {
    let path = path.split('?').collect::<Vec<_>>();
    let (p, q) = (path[0], path.get(1).copied().unwrap_or(""));
    let seg: Vec<String> = p.split('/').map(|s| urlencoding::decode(s).map(|c| c.into_owned()).unwrap_or_default()).collect();
    let s: Vec<&str> = seg.iter().map(|x| x.as_str()).collect();
    let qp = |k: &str| q.split('&').find_map(|kv| kv.strip_prefix(&format!("{k}="))).and_then(|v| v.parse::<i64>().ok());
    match s.as_slice() {
        ["", "riot", "account", "v1", "accounts", "by-riot-id", n, t] => Some(account(n, t)),
        ["", "riot", "account", "v1", "accounts", "by-puuid", pu] => {
            let (n, t) = who(pu);
            Some(account(&n, &t))
        }
        ["", "lol", "summoner", "v4", "summoners", "by-puuid", pu] => {
            let mut r = Rng::new(fnv(pu));
            Some(json!({ "puuid": pu, "profileIconId": r.range(1, 28), "summonerLevel": r.range(60, 640) }))
        }
        ["", "lol", "league", "v4", "entries", "by-puuid", pu] => Some(league(pu)),
        ["", "lol", "champion-mastery", "v4", "champion-masteries", "by-puuid", pu, "top"] => Some(mastery_top(pu, qp("count").unwrap_or(3) as usize)),
        ["", "lol", "champion-mastery", "v4", "champion-masteries", "by-puuid", pu, "by-champion", cid] => {
            let mut r = Rng::new(fnv(pu) ^ fnv(cid));
            let pts = if r.f() < 0.2 { r.range(500, 9000) } else { r.range(12_000, 600_000) };
            Some(json!({ "championId": cid.parse::<i64>().unwrap_or(0), "championLevel": if pts > 100_000 { 10 + pts / 150_000 } else if pts > 21_600 { 7 } else { 4 }, "championPoints": pts }))
        }
        ["", "lol", "match", "v5", "matches", "by-puuid", pu, "ids"] => {
            let start = qp("start").unwrap_or(0);
            let count = qp("count").unwrap_or(20).min(100);
            let tag = pu.strip_prefix("demo-").unwrap_or(pu);
            if start >= 100 {
                return Some(json!([]));
            }
            Some(json!((start..start + count).map(|i| format!("EUW1_{tag}_{i}")).collect::<Vec<_>>()))
        }
        ["", "lol", "match", "v5", "matches", id, "timeline"] => game(id, true),
        ["", "lol", "match", "v5", "matches", id] => game(id, false),
        ["", "lol", "league", "v4", lg, "by-queue", _] if lg.ends_with("leagues") => {
            let gm = lg.starts_with("grand");
            let mut r = Rng::new(fnv(lg));
            let entries: Vec<Value> = NAMES.iter().enumerate().map(|(i, n)| {
                let lp = if gm { 700 - i as i64 * 9 } else { 1900 - i as i64 * 37 } + r.range(0, 8);
                json!({ "puuid": puuid_of(n, "EUW"), "leaguePoints": lp, "wins": r.range(200, 700), "losses": r.range(180, 600) })
            }).collect();
            Some(json!({ "tier": if gm { "GRANDMASTER" } else { "CHALLENGER" }, "entries": entries }))
        }
        ["", "lol", "spectator", "v5", "active-games", "by-summoner", pu] => {
            // la moitie des joueurs fictifs sont "en partie"
            if fnv(pu) % 2 == 0 || who(pu).0.to_lowercase().contains("demo") { Some(live(pu)) } else { None }
        }
        _ => None,
    }
}
