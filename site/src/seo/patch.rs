//! /patch (liste des patchs) et /patch/26-24 (changements d'un patch), d'apres les comparaisons de Data Dragon
//! calculees par crate::patch. Adresse au numero officiel (26-24, comme la note de Riot), jamais celui de l'API (16.24).
//! /api/patch/latest : champions modifies au dernier patch, pour l'alerte des OTP (web/patch-alert.js).

use super::*;
use crate::patch::{Change, PatchDiff};
use crate::tier::patch_label;
use axum::extract::Path;

// ---------------------------------------------------------------- textes

fn hub_title() -> &'static str {
    t("Patchs LoL : buffs et nerfs de chaque patch | ATMapp", "LoL patches: buffs and nerfs patch by patch | ATMapp")
}
fn hub_desc(n: usize, last: &str) -> String {
    l!(
        "Les {n} derniers patchs de League of Legends, du {last} au plus ancien : champions et objets modifiés, buffs, nerfs et ajustements de chaque patch.",
        "The last {n} League of Legends patches, from {last} back: champions and items changed, with the buffs, nerfs and adjustments of each patch."
    )
}
fn hub_h1() -> &'static str {
    t("Changements des patchs de League of Legends", "League of Legends patch changes")
}
fn hub_answer(last: &str, champs: usize, items: usize, b: usize, nf: usize, a: usize, skins: usize, n: usize) -> String {
    let sk = if skins == 0 { String::new() } else { l!(", et {} sortent", ", and {} come out", cnt(skins, "nouveau skin", "new skin")).replace("nouveau skins", "nouveaux skins") };
    l!(
        "Le patch le plus récent, le {last}, modifie {} : {}, {} et {}{sk}. La page du <a href=\"/patch/{}\">patch {last}</a> donne les valeurs avant et après de chaque champion. Plus bas : les champions les plus retouchés sur {n} patchs, et le nombre de buffs et de nerfs de chaque patch.",
        "The latest patch, {last}, changes {}: {}, {} and {}{sk}. The <a href=\"/patch/{}\">patch {last}</a> page has the values before and after for each champion. Below: the champions changed most often over {n} patches, and how many buffs and nerfs each patch had.",
        what(champs, items),
        cnt(b, "buff", "buff"),
        cnt(nf, "nerf", "nerf"),
        cnt(a, "ajustement", "adjustment"),
        last.replace('.', "-")
    )
}
/// « 3 buffs », « 1 objet », « 0 items »
fn cnt(n: usize, fr: &str, en: &str) -> String {
    if crate::i18n::en() {
        format!("{n} {en}{}", if n == 1 { "" } else { "s" })
    } else {
        plural(n as f64, fr)
    }
}
/// « 9 champions et 1 objet », sans la partie a zero
fn what(champs: usize, items: usize) -> String {
    let mut v = vec![];
    if champs > 0 || items == 0 {
        v.push(cnt(champs, "champion", "champion"));
    }
    if items > 0 {
        v.push(cnt(items, "objet", "item"));
    }
    join_and(&v)
}
fn page_title(p: &str) -> String {
    l!("Patch {p} LoL : buffs, nerfs et changements | ATMapp", "LoL patch {p}: buffs, nerfs and changes | ATMapp")
}
fn page_desc(p: &str, champs: usize, items: usize) -> String {
    l!(
        "Patch {p} de League of Legends : {} modifiés. Buffs et nerfs par champion, valeurs avant et après, lien vers la note officielle.",
        "League of Legends patch {p}: {} changed. Buffs and nerfs champion by champion, values before and after, link to the official notes.",
        what(champs, items)
    )
}
/// titre visible : les champions les plus joues parmi les buffs et les nerfs du patch (dix pages au meme titre sinon)
fn page_h1(p: &str, up: &[String], dn: &[String]) -> String {
    match (up, dn) {
        ([], []) => l!("Patch {p} : buffs, nerfs et changements", "Patch {p}: buffs, nerfs and changes"),
        (u, []) => l!("Patch {p} : buffs pour {}", "Patch {p}: buffs for {}", join_and(u)),
        ([], d) => l!("Patch {p} : nerfs pour {}", "Patch {p}: nerfs for {}", join_and(d)),
        (u, d) => l!("Patch {p} : buffs pour {}, nerfs pour {}", "Patch {p}: buffs for {}, nerfs for {}", join_and(u), join_and(d)),
    }
}
fn page_answer(p: &str, prev: &str, champs: usize, items: usize, b: usize, n: usize, a: usize) -> String {
    if champs + items == 0 {
        return l!(
            "Les fichiers du jeu du patch {p} gardent les mêmes valeurs que ceux du patch {prev} pour les champions et les objets.",
            "The patch {p} game files keep the same champion and item values as patch {prev}."
        );
    }
    l!(
        "Le patch {p} modifie {} par rapport au patch {prev} : {}, {} et {}.",
        "Patch {p} changes {} compared with patch {prev}: {}, {} and {}.",
        what(champs, items),
        cnt(b, "buff", "buff"),
        cnt(n, "nerf", "nerf"),
        cnt(a, "ajustement", "adjustment")
    )
}
pub(crate) fn join_and(v: &[String]) -> String {
    match v {
        [] => String::new(),
        [a] => a.clone(),
        [rest @ .., last] => format!("{} {} {last}", rest.join(", "), t("et", "and")),
    }
}
/// version de Data Dragon (« 16.24.1 ») -> numero public du patch (« 26.24 ») : le joueur ne voit jamais 16.x
fn dd_patch(v: &str) -> String {
    let mm: Vec<&str> = v.split('.').take(2).collect();
    crate::tier::patch_label(&mm.join("."))
}
fn page_fresh(from: &str, to: &str, official: bool) -> String {
    let (from, to) = (dd_patch(from), dd_patch(to));
    if official {
        return l!(
            "Valeurs reprises des notes officielles de Riot, complétées par les fichiers du jeu (Data Dragon des patchs {from} et {to}).",
            "Values taken from Riot's official notes, completed with the game files (Data Dragon for patches {from} and {to})."
        );
    }
    l!(
        "Valeurs lues dans les fichiers du jeu publiés par Riot (Data Dragon des patchs {from} et {to}).",
        "Values read from the game files Riot publishes (Data Dragon for patches {from} and {to})."
    )
}
fn notes_line(url: &str, p: &str) -> String {
    l!(
        "Les dégâts des sorts et les refontes ne figurent pas dans ces fichiers : la <a href=\"{}\" rel=\"noopener\">note officielle du patch {p}</a> les détaille.",
        "Spell damage and reworks are not in these files: the <a href=\"{}\" rel=\"noopener\">official patch {p} notes</a> cover them.",
        esc(url)
    )
}
fn how_h2() -> &'static str {
    t("Comment chaque changement est classé", "How each change is sorted")
}
fn how_text() -> &'static str {
    t(
        "<p>Un délai de récupération, un coût en mana ou un prix d'objet qui baisse compte comme un buff. Pour les PV, l'armure, la portée ou les dégâts, c'est la hausse qui compte comme un buff.</p>\
         <p>Un champion est classé en buff si toutes ses lignes vont dans ce sens, ou plus de deux fois plus de lignes que dans l'autre sens. La règle est la même pour un nerf ; sinon, c'est un ajustement.</p>",
        "<p>A cooldown, a mana cost or an item price that goes down counts as a buff. For health, armor, range or damage, a higher value counts as a buff.</p>\
         <p>A champion is marked as buffed if all its lines go that way, or if they outnumber the lines going the other way by more than two to one. The same rule applies to nerfs; anything else is an adjustment.</p>",
    )
}
fn ty_label(ty: &str) -> &'static str {
    match ty {
        "buff" => "Buff",
        "nerf" => "Nerf",
        _ => t("Ajustement", "Adjusted"),
    }
}
fn prop_label(c: &Change) -> String {
    let en = crate::i18n::en();
    let s = match c.prop.as_str() {
        "hp" => t("PV de base", "Base health"),
        "hpperlevel" => t("PV par niveau", "Health per level"),
        "mp" => t("Mana de base", "Base mana"),
        "mpperlevel" => t("Mana par niveau", "Mana per level"),
        "movespeed" => t("Vitesse de déplacement", "Move speed"),
        "armor" => t("Armure de base", "Base armor"),
        "armorperlevel" => t("Armure par niveau", "Armor per level"),
        "spellblock" => t("Résistance magique de base", "Base magic resist"),
        "spellblockperlevel" => t("Résistance magique par niveau", "Magic resist per level"),
        "attackrange" => t("Portée d'attaque", "Attack range"),
        "hpregen" => t("Régénération de PV", "Health regen"),
        "hpregenperlevel" => t("Régénération de PV par niveau", "Health regen per level"),
        "mpregen" => t("Régénération de mana", "Mana regen"),
        "mpregenperlevel" => t("Régénération de mana par niveau", "Mana regen per level"),
        "attackdamage" => t("Dégâts d'attaque de base", "Base attack damage"),
        "attackdamageperlevel" => t("Dégâts d'attaque par niveau", "Attack damage per level"),
        "attackspeed" => t("Vitesse d'attaque de base", "Base attack speed"),
        "attackspeedperlevel" => t("Vitesse d'attaque par niveau (%)", "Attack speed per level (%)"),
        "cooldown" => t("Délai de récupération (s)", "Cooldown (s)"),
        "cost" => t("Coût", "Cost"),
        "range" => t("Portée", "Range"),
        "gold" => t("Prix total", "Total cost"),
        "kit" => t("Changement du kit", "Kit change"),
        "new" => t("Ajout", "Added"),
        "removed" => t("Retrait", "Removed"),
        "stat" => return if en { c.label.clone() } else { c.label_fr.clone() },
        p => p,
    };
    s.to_string()
}

// ---------------------------------------------------------------- outils

/// "16.24" -> "26-24" (adresse) ; l'adresse suit le numero officiel, celui de la note de Riot et des recherches
fn slug(api: &str) -> String {
    patch_label(api).replace('.', "-")
}
/// "26-24", "26.24" ou "16.24" -> "16.24" (API).
/// ponytail: inverse local de tier::patch_label ; a deplacer dans tier.rs a cote d'elle
fn api_of(n: &str) -> Option<String> {
    let (a, b) = n.split_once(['-', '.'])?;
    let (a, b): (u32, u32) = (a.parse().ok()?, b.parse().ok()?);
    let a = if (24..30).contains(&a) { a - 10 } else { a };
    Some(format!("{a}.{b}"))
}
/// note de patch officielle (adresse verifiee le 2026-12-15 : league-of-legends-patch-26-N-notes depuis le 26.4,
/// patch-26-N-notes avant)
fn notes_url(api: &str) -> String {
    let label = patch_label(api);
    let (a, b) = label.split_once('.').unwrap_or((&label, ""));
    let (ma, mi): (u32, u32) = (a.parse().unwrap_or(0), b.parse().unwrap_or(0));
    let lang = t("fr-fr", "en-us");
    let s = if ma > 26 || (ma == 26 && mi >= 4) { format!("league-of-legends-patch-{ma}-{mi}-notes") } else { format!("patch-{ma}-{mi}-notes") };
    format!("https://www.leagueoflegends.com/{lang}/news/game-updates/{s}/")
}
fn name(c: &Change) -> &str {
    if crate::i18n::en() { &c.name } else { &c.name_fr }
}
fn num_loc(v: &str) -> String {
    if crate::i18n::en() { v.to_string() } else { v.replace('.', ",") }
}
fn chip(ty: &str) -> String {
    format!("<span class=\"pt-t pt-{ty}\">{}</span>", ty_label(ty))
}
/// changements groupes par champion, objet ou rune, dans l'ordre de leur premiere ligne
fn groups<'a>(d: &'a PatchDiff, kind: &str) -> Vec<Vec<&'a Change>> {
    let mut out: Vec<Vec<&Change>> = vec![];
    for c in d.changes.iter().filter(|c| c.kind == kind) {
        match out.iter_mut().find(|g| g[0].id == c.id) {
            Some(g) => g.push(c),
            None => out.push(vec![c]),
        }
    }
    out.sort_by_key(|g| name(g[0]).to_lowercase());
    out
}
/// (buffs, nerfs, ajustements) par champion et par objet
fn counts(d: &PatchDiff) -> (usize, usize, usize, usize, usize) {
    let (ch, it) = (groups(d, "champion"), groups(d, "item"));
    let all: Vec<&'static str> = ch.iter().chain(it.iter()).chain(groups(d, "rune").iter()).map(|g| crate::patch::verdict(g.iter().copied())).collect();
    (ch.len(), it.len(), all.iter().filter(|x| **x == "buff").count(), all.iter().filter(|x| **x == "nerf").count(), all.iter().filter(|x| **x == "adjust").count())
}
/// poste principal et cle d'adresse de chaque champion (tier list classee : la ligne la plus jouee)
fn champ_roles(app: &App) -> std::collections::HashMap<String, (String, String, f64)> {
    let t = app.tier.tierlist("ranked", None, &app.dd);
    let mut m: std::collections::HashMap<String, (String, String, f64)> = Default::default();
    for c in arr(&t["champs"]) {
        let (id, g) = (s(&c["champ"]).to_string(), f(&c["g"]));
        if m.get(&id).map(|x| x.2 < g).unwrap_or(true) {
            m.insert(id, (s(&c["key"]).to_string(), s(&c["role"]).to_string(), g));
        }
    }
    m
}

/// tableau d'un type de changements (champions, objets, runes) : un groupe de lignes par champion ou objet
fn changes_table(app: &App, d: &PatchDiff, kind: &str, caption: &str) -> String {
    let gs = groups(d, kind);
    if gs.is_empty() {
        return String::new();
    }
    let champ = kind == "champion";
    let roles = if champ { champ_roles(app) } else { Default::default() };
    let notes = notes_url(&d.patch);
    let mut body = String::new();
    for g in &gs {
        let c0 = g[0];
        let (key, role) = roles.get(&c0.id).map(|x| (x.0.clone(), x.1.clone())).unwrap_or_else(|| (c0.id.clone(), String::new()));
        let removed = g.iter().any(|c| c.prop == "removed");
        let pic = if removed { String::new() } else { icon(kind, &c0.id, 24, "") };
        let who = if kind == "champion" && !removed {
            format!("<a class=\"a-champ\" href=\"/champion/{}\">{pic}{}</a>", esc(&key), esc(name(c0)))
        } else {
            format!("<span class=\"a-champ\">{pic}{}</span>", esc(name(c0)))
        };
        let rl = if role.is_empty() { String::new() } else { format!(" <small>{}</small>", role_fr(&role)) };
        let search = format!("{} {} {}", c0.name, c0.name_fr, c0.id).to_lowercase();
        body.push_str(&format!(
            "<tbody id=\"{}\" data-r=\"{}\" data-n=\"{}\"><tr class=\"pt-h\"><th colspan=\"{}\" scope=\"rowgroup\"><div class=\"pt-hn\">{who}{rl}{}</div></th></tr>",
            esc(&c0.id.to_lowercase()),
            esc(&role),
            esc(&search),
            if champ { 5 } else { 4 },
            chip(crate::patch::verdict(g.iter().copied()))
        ));
        for c in g {
            let what = match (c.spell.as_str(), kind) {
                ("", "champion") if c.prop != "kit" && c.prop != "new" && c.prop != "removed" => t("Statistiques", "Stats").to_string(),
                ("", _) => String::new(),
                (k, _) => {
                    let sn = if crate::i18n::en() { &c.spell_name } else { &c.spell_name_fr };
                    format!("<b>{k}</b> {}", esc(sn))
                }
            };
            let vals = match c.prop.as_str() {
                "kit" | "new" | "removed" => format!("<td colspan=\"2\"><a href=\"{}\" rel=\"noopener\">{}</a></td>", esc(&notes), t("Note officielle", "Official notes")),
                _ => {
                    let none = t("aucun", "none");
                    let v = |x: &str| if x.is_empty() { none.to_string() } else { esc(&num_loc(x)) };
                    format!("<td class=\"n\">{}</td><td class=\"n\">{}</td>", v(&c.before), v(&c.after))
                }
            };
            let first = if champ { format!("<td>{what}</td>") } else { String::new() };
            body.push_str(&format!("<tr data-t=\"{}\">{first}<td>{}</td>{vals}<td>{}</td></tr>", c.ty, esc(&prop_label(c)), chip(&c.ty)));
        }
        body.push_str("</tbody>");
    }
    let head = [t("Sort", "Spell"), t("Changement", "Change"), t("Avant", "Before"), t("Après", "After"), t("Type", "Type")];
    let th: String = head.iter().enumerate().skip(if champ { 0 } else { 1 }).map(|(i, h)| format!("<th scope=\"col\"{}>{h}</th>", if i == 2 || i == 3 { " class=\"n\"" } else { "" })).collect();
    format!("<div class=\"pt-w\"><table class=\"a-tbl pt\"><caption>{caption}</caption><thead><tr>{th}</tr></thead>{body}</table></div>")
}

fn filters() -> String {
    let roles: String = ROLES.iter().map(|(r, n)| format!("<option value=\"{r}\">{n}</option>")).collect();
    format!(
        "<form class=\"pt-f\" data-pf hidden><label>{} <select name=\"t\"><option value=\"\">{}</option><option value=\"buff\">Buffs</option><option value=\"nerf\">Nerfs</option><option value=\"adjust\">{}</option></select></label>\
         <label>{} <select name=\"r\"><option value=\"\">{}</option>{roles}</select></label>\
         <label>{} <input type=\"search\" name=\"q\" placeholder=\"Jinx\" autocomplete=\"off\"></label></form>",
        t("Type", "Type"),
        t("Tous", "All"),
        t("Ajustements", "Adjustments"),
        t("Poste", "Role"),
        t("Tous", "All"),
        t("Nom", "Name")
    )
}

// ---------------------------------------------------------------- notes du patch (r-patch-players.css .pn-)

/// un champion modifie, pris dans la note officielle si elle est lue (crate::notes), sinon dans Data Dragon
struct PChamp {
    id: String,
    name: String,
    ty: &'static str,
    lines: Vec<String>,
}
/// une ligne de la colonne « Systemes » : icone (objet) ou sigle, nom, detail
struct PSys {
    /// up (vert), dn (rouge) ou vide : couleur de la nouvelle valeur
    cls: &'static str,
    icon: String,
    name: String,
    sub: String,
}
struct Poster {
    champs: Vec<PChamp>,
    systems: Vec<PSys>,
    /// (numero du champion, identifiant du skin, nom)
    skins: Vec<(i64, i64, String)>,
    official: bool,
}
fn ty_static(t: &str) -> &'static str {
    match t {
        "buff" => "buff",
        "nerf" => "nerf",
        _ => "adjust",
    }
}
fn sense_cls(ty: &str) -> &'static str {
    match ty {
        "buff" => "up",
        "nerf" => "dn",
        _ => "",
    }
}
/// ligne courte d'un changement de Data Dragon : « Q · Délai de récupération (s) : 8 → 7 »
fn dd_line(c: &Change) -> String {
    let sp = if c.spell.is_empty() { String::new() } else { format!("{} · ", c.spell) };
    match c.prop.as_str() {
        "kit" | "new" | "removed" => format!("{sp}{}", prop_label(c)),
        _ => {
            let none = t("aucun", "none");
            let v = |x: &str| if x.is_empty() { none.to_string() } else { num_loc(x) };
            l!("{sp}{} : {} → {}", "{sp}{}: {} → {}", prop_label(c), v(&c.before), v(&c.after))
        }
    }
}
/// « Dégâts : + 60% → + 60% » : ligne dont l'extrait est le meme avant et apres
fn same_value(l: &str) -> bool {
    l.split_once(" → ").is_some_and(|(a, b)| a.rsplit_once(": ").map_or(a, |x| x.1).trim() == b.trim())
}
fn poster_data(app: &App, d: &PatchDiff) -> Poster {
    let en = crate::i18n::en();
    if let Some(n) = crate::notes::load(app.dd.cache_dir(), &d.patch) {
        let champs = n.champs.iter().map(|c| PChamp { id: c.id.clone(), name: app.dd.champ_by_id(&c.id).name, ty: ty_static(&c.ty), lines: if en { &c.en } else { &c.fr }.iter().filter(|x| !same_value(x)).cloned().collect() }).collect();
        let mut systems: Vec<PSys> = n
            .items
            .iter()
            .map(|i| PSys {
                cls: sense_cls(crate::notes::sense(&i.en)),
                icon: if i.id.is_empty() { String::new() } else { icon("item", &i.id, 40, "") },
                name: esc(if en { &i.name_en } else { &i.name_fr }),
                sub: esc(&if en { &i.en } else { &i.fr }.join(". ")),
            })
            .collect();
        systems.extend(n.systems.iter().map(|x| PSys {
            cls: "",
            icon: String::new(),
            name: esc(if en { &x.name_en } else { &x.name_fr }),
            sub: if x.n == 0 { String::new() } else { cnt(x.n, "changement", "change") },
        }));
        let skins = n.skins.iter().map(|s| (s.champ, s.skin, if en { s.name_en.clone() } else { s.name_fr.clone() })).collect();
        return Poster { champs, systems, skins, official: true };
    }
    let champs = groups(d, "champion").iter().map(|g| PChamp { id: g[0].id.clone(), name: name(g[0]).to_string(), ty: crate::patch::verdict(g.iter().copied()), lines: g.iter().take(3).map(|c| dd_line(c)).collect() }).collect();
    let items = groups(d, "item");
    let mut systems: Vec<PSys> = items.iter().map(|g| PSys { cls: sense_cls(crate::patch::verdict(g.iter().copied())), icon: icon("item", &g[0].id, 40, ""), name: esc(name(g[0])), sub: esc(&g.iter().take(2).map(|c| dd_line(c)).collect::<Vec<_>>().join(". ")) }).collect();
    systems.extend(groups(d, "rune").iter().map(|g| PSys { cls: "", icon: icon("rune", &g[0].id, 40, ""), name: esc(name(g[0])), sub: esc(&dd_line(g[0])) }));
    Poster { champs, systems, skins: vec![], official: false }
}
/// (champions, objets, buffs, nerfs, ajustements) : note officielle si elle est lue, sinon Data Dragon
fn counts_any(app: &App, d: &PatchDiff) -> (usize, usize, usize, usize, usize) {
    match crate::notes::load(app.dd.cache_dir(), &d.patch) {
        Some(n) => {
            let k = |t: &str| n.champs.iter().filter(|c| c.ty == t).count();
            (n.champs.len(), n.items.len(), k("buff"), k("nerf"), k("adjust"))
        }
        None => counts(d),
    }
}
/// (sens, classe de couleur, ancre, titre fr, titre en) ; meme ordre que l'accueil
const KINDS: [(&str, &str, &str, &str, &str); 3] = [("buff", "up", "buffs", "Buffs", "Buffs"), ("nerf", "dn", "nerfs", "Nerfs", "Nerfs"), ("adjust", "ad", "ajustements", "Ajustements", "Adjustments")];
/// ligne d'un changement decoupee : touche Data Dragon (P Q W E R, vide pour une statistique), touche ecrite, libelle, avant, apres
#[derive(Debug, PartialEq)]
struct Line<'a> {
    key: &'static str,
    shown: &'a str,
    label: &'a str,
    before: &'a str,
    after: &'a str,
}
/// « A · Dégâts : 40 / 55 → 35 / 50 » (touches francaises de la note officielle) ; « Projectiles : nouveau » n'a pas d'avant
fn split_line(l: &str) -> Line<'_> {
    let (shown, rest) = l.split_once(" · ").unwrap_or(("", l));
    let key = match shown {
        "Passif" | "Passive" | "P" => "P",
        "A" | "Q" => "Q",
        "Z" | "W" => "W",
        "E" => "E",
        "R" => "R",
        _ => "",
    };
    // « Calibrum · Dégâts » (arme d'Aphelios) : pas une touche, le nom reste dans le libelle
    let (shown, rest) = if key.is_empty() { ("", l) } else { (shown, rest) };
    let (head, after) = rest.split_once(" → ").unwrap_or((rest, ""));
    let (label, v) = head.split_once(": ").unwrap_or((head, ""));
    let (before, after) = if after.is_empty() { ("", v) } else { (v, after) };
    Line { key, shown, label: label.trim_end(), before, after }
}
/// changement resume pour une petite carte : (nom, avant, apres, fin commune). Une serie par rang garde son premier et son
/// dernier nombre (« 8 / 16 / 24 / 32 / 40 » devient « 8-40 ») ; les mots communs aux deux valeurs ne sont ecrits qu'une fois.
pub(crate) fn brief(line: &str) -> (String, String, String, String) {
    let l = split_line(line);
    let label = if l.shown.is_empty() { l.label.to_string() } else { format!("{} · {}", l.shown, l.label) };
    let short = |v: &str| -> (Vec<String>, String) {
        let p: Vec<&str> = v.split(" / ").map(str::trim).collect();
        let v = if p.len() > 2 && p.iter().all(|x| x.trim_start_matches(['+', ' ']).starts_with(|c: char| c.is_ascii_digit())) { format!("{}-{}", p[0], p[p.len() - 1]) } else { v.to_string() };
        let v = v.strip_prefix("+ ").map_or(v.clone(), |x| format!("+{x}"));
        let mut w: Vec<String> = v.split(' ').map(String::from).collect();
        // valeur coupee dans la note (« 20% de la… ») : on s'arrete au dernier nombre entier
        if v.ends_with('…') {
            let k = w[..w.len() - 1].iter().rposition(|x| x.ends_with(|c: char| c.is_ascii_digit() || c == '%'));
            let cut = w.split_off(k.map_or(w.len(), |k| k + 1)).join(" ");
            return (w, cut);
        }
        (w, String::new())
    };
    let ((mut b, bc), (mut a, ac)) = (short(l.before), short(l.after));
    // mots coupes identiques des deux cotes : rien a dire ; sinon « … » garde la trace de ce qui manque
    if bc != ac {
        for (w, c) in [(&mut b, bc), (&mut a, ac)] {
            if !c.is_empty() {
                w.last_mut().unwrap().push('…');
            }
        }
    }
    let mut k = b.iter().rev().zip(a.iter().rev()).take_while(|(x, y)| x == y).count().min(b.len().min(a.len()) - 1);
    // la fin commune commence par un mot, jamais au milieu d'un « / niveau » ou d'un « + 10% »
    while k > 0 && (!b[b.len() - k].starts_with(char::is_alphabetic) || !b[b.len() - k - 1].ends_with(|c: char| c.is_ascii_digit() || c == '%')) {
        k -= 1;
    }
    let tail = if k > 0 { format!(" {}", b[b.len() - k..].join(" ")) } else { String::new() };
    (label, b[..b.len() - k].join(" "), a[..a.len() - k].join(" "), tail)
}
/// champions a mettre dans le bandeau : renforces d'abord (sinon affaiblis), du plus joue au moins joue.
/// ponytail: liste tenue a la main des splash illisibles une fois recadres (Akshan a l'envers, Nocturne noir sur noir)
fn hero_picks(app: &App, p: &Poster) -> Vec<String> {
    const SKIP: [&str; 2] = ["Akshan", "Nocturne"];
    let roles = champ_roles(app);
    let mut v: Vec<(&PChamp, f64)> = p.champs.iter().filter(|c| !SKIP.contains(&c.id.as_str())).map(|c| (c, roles.get(&c.id).map_or(0.0, |x| x.2))).collect();
    let rank = |t: &str| match t { "buff" => 0, "nerf" => 1, _ => 2 };
    v.sort_by(|a, b| rank(a.0.ty).cmp(&rank(b.0.ty)).then(b.1.total_cmp(&a.1)));
    v.into_iter().map(|x| x.0.id.clone()).collect()
}
type Abil = std::collections::HashMap<String, Vec<(String, String, String, String)>>;
/// competences (icone et nom) des champions du patch, lues dans leur fiche Data Dragon gardee sur le disque
async fn abilities(app: &App, p: &Poster) -> Abil {
    futures::future::join_all(p.champs.iter().map(|c| async { (c.id.clone(), app.dd.abilities(&c.id).await) })).await.into_iter().collect()
}
/// valeurs avant (en retrait) et apres (coloree) d'une ligne, deja echappees
fn values(before: &str, after: &str) -> String {
    let b = if before.is_empty() { String::new() } else { format!("<span>{before}</span> → ") };
    if after.is_empty() { String::new() } else { format!("<p>{b}<b>{after}</b></p>") }
}
/// chiffres du patch, en tete de page : un lien vers chaque partie
fn sum_html(p: &Poster, items: usize) -> String {
    let n = |ty: &str| p.champs.iter().filter(|c| c.ty == ty).count();
    let li = |k: usize, cls: &str, to: &str, fr: &str, en: &str| {
        if k == 0 {
            return String::new();
        }
        let l = cnt(k, fr, en).replace("nouveau skins", "nouveaux skins");
        format!("<li class=\"{cls}\"><a href=\"#{to}\"><b class=\"num\">{k}</b> {}</a></li>", l.split_once(' ').map_or("", |x| x.1))
    };
    format!(
        "<ul class=\"fx pn-sum\">{}{}{}{}{}</ul>",
        li(n("buff"), "up", "buffs", "buff", "buff"),
        li(n("nerf"), "dn", "nerfs", "nerf", "nerf"),
        li(n("adjust"), "", "ajustements", "ajustement", "adjustment"),
        li(items, "", "systemes", "objet", "item"),
        li(p.skins.len(), "", "skins", "nouveau skin", "new skin")
    )
}
/// les champions du patch, une bande par sens (vert, rouge, blanc). `inner` : liens vers le detail de la meme page (/patch/26-24),
/// sinon vers la page de chaque champion
fn poster_html(app: &App, d: &PatchDiff, p: &Poster, inner: bool) -> String {
    let roles = champ_roles(app);
    // un champion sans ligne de detail n'a pas de bloc plus bas : son lien va a sa page
    let href = |c: &PChamp| if inner && !c.lines.is_empty() { format!("#c-{}", esc(&c.id.to_lowercase())) } else { format!("/champion/{}", esc(&roles.get(&c.id).map(|x| x.0.clone()).unwrap_or_else(|| c.id.clone()))) };
    let mut o = String::new();
    for (ty, cls, to, fr, en) in KINDS {
        let cs: Vec<&PChamp> = p.champs.iter().filter(|c| c.ty == ty).collect();
        if cs.is_empty() {
            continue;
        }
        let li: String = cs.iter().map(|c| format!("<li><a href=\"{}\">{}<b>{}</b></a></li>", href(c), tile_img(app.dd.champ_by_id(&c.id).key), esc(&c.name))).collect();
        // --n : largeur demandee par la bande (deux bandes courtes se partagent une rangee) ; --per : cases par ligne, neuf au plus
        o.push_str(&format!("<div class=\"pn-r {cls}\" id=\"{to}\" style=\"--n:{};--per:{}\"><h3>{}</h3><ul>{li}</ul></div>", cs.len().min(9), cs.len().div_ceil(cs.len().div_ceil(9)), t(fr, en)));
    }
    format!("<section class=\"pn\" aria-labelledby=\"pn-t\"><h2 id=\"pn-t\"><em class=\"num\">{}</em> {}</h2><div class=\"pn-rs\">{o}</div></section>", patch_label(&d.patch), t("Notes de patch", "Patch notes"))
}
/// objets et systemes, puis nouveaux skins en grand
fn extras_html(p: &Poster) -> String {
    let mut o = String::new();
    if !p.systems.is_empty() {
        let li: String = p
            .systems
            .iter()
            .map(|x| {
                let sub = if x.sub.is_empty() {
                    String::new()
                } else if x.sub.contains(" → ") {
                    let row = |l: &str| {
                        let l = split_line(l);
                        let k = if l.shown.is_empty() { String::new() } else { format!("{} · ", l.shown) };
                        format!("<small>{k}{}</small>{}", l.label, values(l.before, l.after))
                    };
                    x.sub.split(". ").map(row).collect()
                } else {
                    format!("<small>{}</small>", x.sub)
                };
                format!("<li class=\"{}\">{}<div><b>{}</b>{sub}</div></li>", x.cls, x.icon, x.name)
            })
            .collect();
        o.push_str(&format!("<h3 id=\"systemes\">{}</h3><ul class=\"pn-sys\">{li}</ul>", t("Systèmes", "Systems")));
    }
    if !p.skins.is_empty() {
        let n = p.skins.len();
        let li: String = p.skins.iter().map(|(c, s, n)| format!("<li><img src=\"/api/skin/splash/{c}/{s}.jpg\" width=\"1280\" height=\"720\" alt=\"{0}\" loading=\"lazy\" decoding=\"async\"><span>{0}</span></li>", esc(n))).collect();
        o.push_str(&format!("<h3 id=\"skins\">{}</h3><ul class=\"pn-skins\" style=\"--per:{}\">{li}</ul>", t("Nouveaux skins", "New skins"), n.div_ceil(n.div_ceil(3))));
    }
    if o.is_empty() {
        return o;
    }
    format!("<section class=\"band pn-x\" style=\"--h:328\">{o}</section>")
}
/// « Ce qui change pour chaque champion » : comme la note de Riot, un bloc par champion (portrait, poste), une ligne par
/// changement avec l'icone de la competence, la valeur d'avant et celle d'apres
fn details_html(app: &App, p: &Poster, ab: &Abil) -> String {
    // une statistique de base n'a pas d'icone chez Riot : trois barres, comme « Stats du patch » dans le menu
    const STAT: &str = "<svg viewBox=\"0 0 24 24\" aria-hidden=\"true\"><path d=\"M4 20V10h4v10zm6 0V4h4v16zm6 0v-7h4v7z\"/></svg>";
    let roles = champ_roles(app);
    let mut o = String::new();
    for (ty, cls, _, fr, en) in KINDS {
        let cs: Vec<&PChamp> = p.champs.iter().filter(|c| c.ty == ty && !c.lines.is_empty()).collect();
        if cs.is_empty() {
            continue;
        }
        let li: String = cs
            .iter()
            .map(|c| {
                let (key, role) = roles.get(&c.id).map(|x| (x.0.clone(), x.1.clone())).unwrap_or_else(|| (c.id.clone(), String::new()));
                let role = if role.is_empty() { role } else { format!("<small>{}{}</small>", role_svg(&role), if role == "BOTTOM" { "ADC" } else { role_fr(&role) }) };
                let lines: String = c
                    .lines
                    .iter()
                    .map(|l| {
                        let l = split_line(l);
                        let ic = ab.get(&c.id).and_then(|v| v.iter().find(|a| a.0 == l.key)).map(|a| format!("<img src=\"/api/img/{}/{}\" width=\"40\" height=\"40\" alt=\"\" title=\"{}\" loading=\"lazy\">", a.1, esc(&a.2), esc(&a.3))).unwrap_or_default();
                        // « Passif » ne tient pas sur l'icone : il passe devant le libelle
                        let (k, pre) = match l.key {
                            "" => (STAT.to_string(), String::new()),
                            "P" => (ic, format!("{} · ", esc(l.shown))),
                            _ => (format!("{ic}<kbd>{}</kbd>", esc(l.shown)), String::new()),
                        };
                        format!("<li><span class=\"pn-k\">{k}</span><div><b>{pre}{}</b>{}</div></li>", esc(l.label), values(&esc(l.before), &esc(l.after)))
                    })
                    .collect();
                format!(
                    "<li class=\"pn-c\" id=\"c-{}\"><a class=\"pn-p\" href=\"/champion/{}\">{}<span><b>{}</b>{role}</span></a><ul>{lines}</ul></li>",
                    esc(&c.id.to_lowercase()),
                    esc(&key),
                    tile_img(app.dd.champ_by_id(&c.id).key),
                    esc(&c.name)
                )
            })
            .collect();
        o.push_str(&format!("<section class=\"pn-g {cls}\"><h3>{} <small class=\"num\">{}</small></h3><ol>{li}</ol></section>", t(fr, en), cs.len()));
    }
    o
}
/// « Ce qui change pour chaque champion » avec sa source (note officielle si elle est lue, sinon Data Dragon)
fn details_section(app: &App, d: &PatchDiff, p: &Poster, ab: &Abil) -> String {
    let det = details_html(app, p, ab);
    if det.is_empty() {
        return String::new();
    }
    let lp = patch_label(&d.patch);
    let notes = esc(&notes_url(&d.patch));
    let src = if p.official {
        l!(
            "Noms et valeurs repris de la <a href=\"{notes}\" rel=\"noopener\">note officielle du patch {lp}</a>. Le sens de chaque changement est déduit des valeurs. Trois lignes au plus par champion : la note officielle donne le reste.",
            "Names and values from the <a href=\"{notes}\" rel=\"noopener\">official patch {lp} notes</a>. Whether a change is a buff or a nerf is worked out from the values. Up to three lines per champion: the official notes have the rest."
        )
    } else {
        l!(
            "Valeurs lues dans les fichiers du jeu (Data Dragon des patchs {} et {}). Les dégâts des sorts et les refontes sont dans la <a href=\"{notes}\" rel=\"noopener\">note officielle du patch {lp}</a>.",
            "Values read from the game files (Data Dragon for patches {} and {}). Spell damage and reworks are in the <a href=\"{notes}\" rel=\"noopener\">official patch {lp} notes</a>.",
            dd_patch(&d.from),
            dd_patch(&d.to)
        )
    };
    format!("<section class=\"band\" style=\"--h:312\" id=\"detail\"><header class=\"band-h\"><h2>{}</h2><p>{src}</p></header>{det}</section>", t("Ce qui change pour chaque champion", "What changes for each champion"))
}
/// champions modifies dans le plus de patchs : huit lignes, la hauteur des dix patchs de history_html
fn often_html(app: &App, all: &[PatchDiff]) -> String {
    struct Row {
        id: String,
        name: String,
        /// buffs, nerfs, ajustements
        n: [usize; 3],
        last: String,
        /// sens du changement a chaque patch, dans l'ordre de `all` (b, n, a, vide)
        by: Vec<&'static str>,
    }
    let roles = champ_roles(app);
    let mut v: Vec<Row> = vec![];
    for (j, d) in all.iter().enumerate() {
        for c in poster_data(app, d).champs {
            let i = v.iter().position(|r| r.id == c.id).unwrap_or_else(|| {
                v.push(Row { id: c.id.clone(), name: c.name.clone(), n: [0; 3], last: d.patch.clone(), by: vec![""; all.len()] });
                v.len() - 1
            });
            let k = match c.ty { "buff" => 0, "nerf" => 1, _ => 2 };
            v[i].n[k] += 1;
            v[i].by[j] = ["b", "n", "a"][k];
        }
    }
    // tri stable : a egalite, l'ordre de `all` reste (le changement le plus recent d'abord)
    let tot = |r: &Row| r.n.iter().sum::<usize>();
    v.sort_by_key(|r| std::cmp::Reverse(tot(r)));
    let rows: Vec<String> = v
        .iter()
        .take(8)
        .filter(|r| tot(r) >= 2)
        .map(|r| {
            let key = roles.get(&r.id).map(|x| x.0.clone()).unwrap_or_else(|| r.id.clone());
            let kinds: Vec<String> = [("buff", "buff"), ("nerf", "nerf"), ("ajustement", "adjustment")].iter().zip(r.n).filter(|x| x.1 > 0).map(|((fr, en), n)| cnt(n, fr, en)).collect();
            format!(
                "<tr><th scope=\"row\"><a class=\"a-champ\" href=\"/champion/{}\">{}{}</a></th><td class=\"ph-m\"><span aria-hidden=\"true\">{}</span></td><td>{}</td><td><a href=\"/patch/{}\">{}</a></td></tr>",
                esc(&key),
                icon("champion", &r.id, 40, ""),
                esc(&r.name),
                r.by.iter().map(|k| format!("<i class=\"{k}\"></i>")).collect::<String>(),
                kinds.join(", "),
                slug(&r.last),
                patch_label(&r.last)
            )
        })
        .collect();
    if rows.is_empty() {
        return String::new();
    }
    let cap = l!("Champions les plus modifiés sur {} patchs", "Champions changed most often over {} patches", all.len());
    // en-tete de la frise : du patch le plus recent (a gauche) au plus ancien, comme l'histogramme au-dessus
    let span = all.first().zip(all.last()).map(|(a, z)| format!("{} › {}", patch_label(&a.patch), patch_label(&z.patch))).unwrap_or_default();
    let head = [("Champion", ""), (span.as_str(), " class=\"ph-m num\""), (t("Changements", "Changes"), ""), (t("Dernier", "Latest"), "")];
    format!(
        "<section class=\"ph-o\"><header class=\"band-h\"><h2>{cap}</h2><p>{}</p></header><div class=\"a-panel\">{}</div></section>",
        t("Nombre de patchs où le champion a eu un buff, un nerf ou un ajustement ; à égalité, le changement le plus récent passe devant.", "Number of patches where the champion got a buff, a nerf or an adjustment; ties go to the most recent change."),
        tbl_rows(&cap, &head, &rows, "")
    )
}
/// histogramme des derniers patchs, le plus recent a gauche : buffs au-dessus de l'axe, nerfs au-dessous, ajustements a
/// cheval sur l'axe ; sur telephone, une ligne par patch (nerfs a gauche, buffs a droite)
fn history_html(app: &App, all: &[PatchDiff]) -> String {
    let c: Vec<(&PatchDiff, (usize, usize, usize, usize, usize))> = all.iter().map(|d| (d, counts_any(app, d))).collect();
    let mu = c.iter().map(|(_, x)| x.2).max().unwrap_or(1).max(1);
    let md = c.iter().map(|(_, x)| x.3).max().unwrap_or(1).max(1);
    let li: String = c
        .iter()
        .map(|(d, (ch, it, b, n, a))| {
            let lab = [cnt(*b, "buff", "buff"), cnt(*n, "nerf", "nerf"), cnt(*a, "ajustement", "adjustment")].join(", ");
            let bar = |k: &str, v: usize| if v == 0 { String::new() } else { format!("<i class=\"{k}\" style=\"--v:{v}\"><b>{v}</b></i>") };
            format!(
                "<li><a href=\"/patch/{}\">Patch {}</a><span class=\"ph-b num\" role=\"img\" aria-label=\"{lab}\">{}{}{}</span><small class=\"num\">{} · {}</small></li>",
                slug(&d.patch),
                patch_label(&d.patch),
                bar("b", *b),
                bar("n", *n),
                bar("a", *a),
                l!("{ch} champ{}", "{ch} champ{}", t(".", if *ch == 1 { "" } else { "s" })),
                l!("{it} obj{}", "{it} item{}", t(".", if *it == 1 { "" } else { "s" }))
            )
        })
        .collect();
    format!(
        "<section class=\"ph\"><header class=\"band-h\"><h2 id=\"classement\">{}</h2><p>{} <span class=\"ph-lg\"><i class=\"b\"></i>buff <i class=\"n\"></i>nerf <i class=\"a\"></i>{}</span></p></header><ol class=\"ph-h\" style=\"--mu:{mu};--md:{md}\">{li}</ol></section>",
        l!("Les {} derniers patchs", "The last {} patches", all.len()),
        t("Longueur de la barre : nombre de changements.", "Bar length: number of changes."),
        t("ajustement", "adjustment")
    )
}

// ---------------------------------------------------------------- accueil et menu

/// dernier patch, pour l'accueil : (numero officiel, adresse, note officielle, champions par sens (buff, nerf, adjust),
/// chacun (id, cle d'adresse, nom, lignes des changements))
pub(crate) struct Last {
    pub(crate) label: String,
    pub(crate) href: String,
    pub(crate) official: bool,
    pub(crate) by: [Vec<(String, String, String, Vec<String>)>; 3],
}
pub(crate) fn last(app: &App) -> Option<Last> {
    let all = crate::patch::all(app.dd.cache_dir());
    let d = all.first()?;
    let p = poster_data(app, d);
    let roles = champ_roles(app);
    let of = |ty: &str| p.champs.iter().filter(|c| c.ty == ty).map(|c| (c.id.clone(), roles.get(&c.id).map(|x| x.0.clone()).unwrap_or_else(|| c.id.clone()), c.name.clone(), c.lines.clone())).collect();
    Some(Last { label: patch_label(&d.patch), href: format!("/patch/{}", slug(&d.patch)), official: p.official, by: [of("buff"), of("nerf"), of("adjust")] })
}
/// carte du dernier patch au pied du menu (index.html #nav-patch) : image d'un champion renforce, nombre de buffs et nerfs
pub(crate) fn nav_card(app: &App) -> String {
    let Some(l) = last(app) else { return String::new() };
    let Some(c) = l.by.iter().flatten().next() else { return String::new() };
    format!(
        "<a class=\"a-nav-p\" href=\"{}\"><img src=\"/api/img/champion/{}.png\" width=\"48\" height=\"48\" alt=\"\" loading=\"lazy\"><span><b>Patch {}</b><small><span class=\"up\">{} {}</span> <span class=\"dn\">{} {}</span></small></span></a>",
        l.href,
        esc(&c.0),
        l.label,
        l.by[0].len(),
        if l.by[0].len() == 1 { "buff" } else { "buffs" },
        l.by[1].len(),
        if l.by[1].len() == 1 { "nerf" } else { "nerfs" }
    )
}

// ---------------------------------------------------------------- pages

pub async fn patch_hub(State(app): St, h: HeaderMap) -> Response {
    let all = crate::patch::all(app.dd.cache_dir());
    let Some(last) = all.first() else { return not_found(&app, &h) };
    let p = poster_data(&app, last);
    let (c, i, b, nf, a) = counts_any(&app, last);
    let lp = patch_label(&last.patch);
    let mut m = Meta::new("/patch", hub_title(), hub_desc(all.len(), &lp));
    m.h1 = hub_h1().into();
    m.answer = hub_answer(&lp, c, i, b, nf, a, p.skins.len(), all.len());
    m.fresh = page_fresh(&all.last().map(|d| d.from.clone()).unwrap_or_default(), &last.to, p.official);
    m.crumbs = vec![(t("Patchs", "Patches").into(), "/patch".into())];
    m.updated = all.iter().map(|d| d.at).max();
    // le deuxieme choix : le premier est sur la page du patch
    let picks = hero_picks(&app, &p);
    m.amb = rf_splash(picks.get(1).or(picks.first()).map_or("Ahri", |x| x));
    m.hero = true;
    m.hue = Some(312); // la teinte du site : celle du champion du bandeau virait au bleu nuit sur toute la page
    m.aside = format!("{}<p class=\"pn-go\"><a class=\"a-btn primary\" href=\"/patch/{}\">{}</a></p>", sum_html(&p, i), slug(&last.patch), l!("Tout le patch {lp}", "All of patch {lp}"));
    m.body = format!(
        "{}{}{}{}<section class=\"band tone-white pn-how\" style=\"--h:308\"><h2>{}</h2><div>{}</div></section>",
        poster_html(&app, last, &p, false),
        extras_html(&p),
        history_html(&app, &all),
        often_html(&app, &all),
        how_h2(),
        how_text()
    );
    render(&app, &h, m)
}

pub async fn patch_page(State(app): St, h: HeaderMap, Path(n): Path<String>) -> Response {
    let Some(api) = api_of(&n) else { return not_found(&app, &h) };
    let Some(d) = crate::patch::load(app.dd.cache_dir(), &api) else { return not_found(&app, &h) };
    let canon = slug(&d.patch);
    if n != canon {
        return (StatusCode::MOVED_PERMANENTLY, [(header::LOCATION, format!("/patch/{canon}"))]).into_response();
    }
    let (p, prev) = (patch_label(&d.patch), patch_label(&d.prev));
    let (c, i, b, nf, a) = counts_any(&app, &d);
    let pd = poster_data(&app, &d);
    let all = crate::patch::all(app.dd.cache_dir());
    let pos = all.iter().position(|x| x.patch == d.patch);
    let near = |i: Option<usize>, lbl: &str| i.and_then(|i| all.get(i)).map(|x| format!("<a class=\"a-btn\" href=\"/patch/{}\">{lbl} {}</a>", slug(&x.patch), patch_label(&x.patch)));
    let nav: Vec<String> = [near(pos.and_then(|i| i.checked_sub(1)), t("Patch suivant :", "Next patch:")), near(pos.map(|i| i + 1), t("Patch précédent :", "Previous patch:")), Some(format!("<a class=\"a-btn\" href=\"/patch#classement\">{}</a>", t("Tous les patchs", "All patches")))].into_iter().flatten().collect();
    // cartes Nerfs / Buffs / Ajustements du hub /patch ; les valeurs lues dans les fichiers du jeu, en repli dessous
    let mut files = String::new();
    for (kind, h2, cap) in [
        ("champion", l!("Champions modifiés au patch {p}", "Champions changed in patch {p}"), t("Changements des champions", "Champion changes")),
        ("item", l!("Objets modifiés au patch {p}", "Items changed in patch {p}"), t("Changements des objets", "Item changes")),
        ("rune", l!("Runes ajoutées ou retirées au patch {p}", "Runes added or removed in patch {p}"), t("Changements des runes", "Rune changes")),
    ] {
        let tb = changes_table(&app, &d, kind, cap);
        if !tb.is_empty() {
            files.push_str(&format!("<section class=\"pt-s\" id=\"{kind}s\"><h2>{h2}</h2>{tb}</section>"));
        }
    }
    let files = if files.is_empty() {
        String::new()
    } else {
        format!(
            "<details class=\"rf-files\"><summary>{}</summary><p class=\"rf-lead\">{}</p>{}{files}</details>",
            l!("Valeurs lues dans les fichiers du jeu (Data Dragon, patch {} → {})", "Values read from the game files (Data Dragon, patch {} → {})", dd_patch(&d.from), dd_patch(&d.to)),
            notes_line(&notes_url(&d.patch), &p),
            filters()
        )
    };
    let ab = abilities(&app, &pd).await;
    let body = format!("{}{}{}{files}<nav class=\"pn-nav\" aria-label=\"{}\">{}</nav>", poster_html(&app, &d, &pd, true), details_section(&app, &d, &pd, &ab), extras_html(&pd), t("Patchs", "Patches"), nav.join(""));
    let mut m = Meta::new(format!("/patch/{canon}"), page_title(&p), page_desc(&p, c, i));
    let roles = champ_roles(&app);
    let most = |ty: &str| {
        let mut l: Vec<(&str, f64)> = pd.champs.iter().filter(|c| c.ty == ty).map(|c| (c.name.as_str(), roles.get(&c.id).map_or(0.0, |x| x.2))).collect();
        l.sort_by(|a, b| b.1.total_cmp(&a.1));
        l.iter().take(2).map(|x| x.0.to_string()).collect::<Vec<String>>()
    };
    let (up, dn) = (most("buff"), most("nerf"));
    let hue = |v: &[String], cls: &str| v.iter().map(|x| format!("<span class=\"{cls}\">{}</span>", esc(x))).collect::<Vec<_>>();
    m.h1 = page_h1(&p, &hue(&up, "up"), &hue(&dn, "dn"));
    m.amb = rf_splash(hero_picks(&app, &pd).first().map_or("Ahri", |x| x));
    m.hero = true;
    m.hue = Some(312);
    m.aside = sum_html(&pd, i);
    m.answer = page_answer(&p, &prev, c, i, b, nf, a);
    m.fresh = page_fresh(&d.from, &d.to, pd.official);
    m.crumbs = vec![(t("Patchs", "Patches").into(), "/patch".into()), (format!("Patch {p}"), format!("/patch/{canon}"))];
    m.updated = Some(d.at);
    m.body = body;
    render(&app, &h, m)
}

/// Champions modifies au dernier patch (nom dans la langue de la requete) : lu par l'alerte des OTP
pub async fn patch_latest(State(app): St) -> Response {
    let Some(d) = crate::patch::all(app.dd.cache_dir()).into_iter().next() else { return axum::Json(json!({ "patch": null, "champs": [] })).into_response() };
    let champs: Vec<Value> = groups(&d, "champion").iter().map(|g| json!({ "id": g[0].id, "name": name(g[0]) })).collect();
    axum::Json(json!({ "patch": patch_label(&d.patch), "raw": d.patch, "path": format!("/patch/{}", slug(&d.patch)), "champs": champs })).into_response()
}

/// adresses du sitemap : /patch et une page par patch garde, avec la date du calcul
pub(crate) fn sitemap_patches(app: &App) -> Vec<(String, Option<i64>)> {
    let all = crate::patch::all(app.dd.cache_dir());
    let mut v: Vec<(String, Option<i64>)> = all.iter().map(|d| (format!("/patch/{}", slug(&d.patch)), Some(d.at))).collect();
    if let Some(t) = all.iter().map(|d| d.at).max() {
        v.insert(0, ("/patch".into(), Some(t)));
    }
    v
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn changement_resume() {
        let b = |l: &str| { let (n, x, y, z) = brief(l); [n, x, y, z].join("|") };
        assert_eq!(b("E · Dégâts : 8 / 16 / 24 / 32 / 40 → 10 / 20 / 30 / 40 / 50"), "E · Dégâts|8-40|10-50|");
        assert_eq!(b("A · Coût en mana : 46 / 42 / 38 / 34 / 30 → 30"), "A · Coût en mana|46-30|30|");
        assert_eq!(b("A · Dégâts : + 70% des dégâts d'attaque → + 60% des dégâts d'attaque"), "A · Dégâts|+70%|+60%| des dégâts d'attaque");
        assert_eq!(b("A · Dégâts : + 55 / 70 / 85% des dégâts → + 45 / 60 / 75% des dégâts"), "A · Dégâts|+55-85%|+45-75%| des dégâts");
        assert_eq!(b("E · Bouclier : 75 / 115 / 235 + 50% de la… → 75 / 110 / 215 + 60% de la…"), "E · Bouclier|75-235 + 50%|75-215 + 60%|");
        assert_eq!(b("Z · Dégâts : 20 / 35 / 50 + 20% de la… → 20 / 40 / 60 + 30% de la puissance"), "Z · Dégâts|20-50 + 20%…|20-60 + 30% de la puissance|");
        assert_eq!(b("Passif · Poison : 15 - 50 + 10% → 15 - 30 + 10% + 10% des…"), "Passif · Poison|15 - 50 + 10%|15 - 30 + 10% + 10%…|");
        assert_eq!(b("Armure : 43 → 38"), "Armure|43|38|");
        assert_eq!(b("R · Balles : nouveau"), "R · Balles||nouveau|");
    }
    #[test]
    fn adresses_de_patch() {
        assert_eq!(slug("16.24"), "26-24");
        assert_eq!(api_of("26-24").as_deref(), Some("16.24"));
        assert_eq!(api_of("26.4").as_deref(), Some("16.4"));
        assert_eq!(api_of("16.24").as_deref(), Some("16.24"));
        assert_eq!(api_of("x"), None);
        assert!(notes_url("16.24").ends_with("/news/game-updates/league-of-legends-patch-26-24-notes/"));
        assert!(notes_url("16.3").ends_with("/news/game-updates/patch-26-3-notes/"));
        assert_eq!(join_and(&["a".into(), "b".into(), "c".into()]), "a, b et c");
        assert!(same_value("Z · Dégâts à l'impact : + 60% → + 60%") && !same_value("Armure : 43 → 38") && !same_value("R · Balles : nouveau"));
        let v = |x: &[&str]| x.iter().map(|y| y.to_string()).collect::<Vec<_>>();
        let l = |x| { let l = split_line(x); (l.key, l.shown, l.label, l.before, l.after) };
        assert_eq!(l("A · Dégâts : 40 / 55 → 35 / 50"), ("Q", "A", "Dégâts", "40 / 55", "35 / 50"));
        assert_eq!(l("Passive · Bleed: +30% → +25%"), ("P", "Passive", "Bleed", "+30%", "+25%"));
        assert_eq!(l("R · Projectiles : nouveau"), ("R", "R", "Projectiles", "", "nouveau"));
        assert_eq!(l("Calibrum · Dégâts : 1 → 2"), ("", "", "Calibrum · Dégâts", "1", "2"));
        assert_eq!(l("Changement du kit"), ("", "", "Changement du kit", "", ""));
        assert_eq!(page_h1("26.24", &v(&["Vayne", "Ryze"]), &v(&["Kai'Sa"])), "Patch 26.24 : buffs pour Vayne et Ryze, nerfs pour Kai'Sa");
    }
}
