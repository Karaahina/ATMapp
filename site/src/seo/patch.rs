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

// ---------------------------------------------------------------- affiche du patch (refonte-pages.css .rf-pb)

/// un champion modifie, pris dans la note officielle si elle est lue (crate::notes), sinon dans Data Dragon
struct PChamp {
    id: String,
    name: String,
    ty: &'static str,
    lines: Vec<String>,
}
/// une ligne de la colonne « Systemes » : icone (objet) ou sigle, nom, detail
struct PSys {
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
                icon: if i.id.is_empty() { String::new() } else { icon("item", &i.id, 40, "") },
                name: esc(if en { &i.name_en } else { &i.name_fr }),
                sub: esc(&if en { &i.en } else { &i.fr }.join(". ")),
            })
            .collect();
        systems.extend(n.systems.iter().map(|x| PSys {
            icon: String::new(),
            name: esc(if en { &x.name_en } else { &x.name_fr }),
            sub: if x.n == 0 { String::new() } else { cnt(x.n, "changement", "change") },
        }));
        let skins = n.skins.iter().map(|s| (s.champ, s.skin, if en { s.name_en.clone() } else { s.name_fr.clone() })).collect();
        return Poster { champs, systems, skins, official: true };
    }
    let champs = groups(d, "champion").iter().map(|g| PChamp { id: g[0].id.clone(), name: name(g[0]).to_string(), ty: crate::patch::verdict(g.iter().copied()), lines: g.iter().take(3).map(|c| dd_line(c)).collect() }).collect();
    let items = groups(d, "item");
    let mut systems: Vec<PSys> = items.iter().map(|g| PSys { icon: icon("item", &g[0].id, 40, ""), name: esc(name(g[0])), sub: esc(&g.iter().take(2).map(|c| dd_line(c)).collect::<Vec<_>>().join(". ")) }).collect();
    systems.extend(groups(d, "rune").iter().map(|g| PSys { icon: icon("rune", &g[0].id, 40, ""), name: esc(name(g[0])), sub: esc(&dd_line(g[0])) }));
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
const KINDS: [(&str, &str, &str, &str, &str); 3] = [("nerf", "dn", "▼", "Nerfs", "Nerfs"), ("buff", "up", "▲", "Buffs", "Buffs"), ("adjust", "", "◆", "Ajustements", "Adjustments")];
/// l'affiche : numero du patch et icones des champions par sens a gauche, objets, systemes et skins a droite
fn poster_html(app: &App, d: &PatchDiff, p: &Poster) -> String {
    let roles = champ_roles(app);
    let href = |id: &str| format!("/champion/{}", esc(&roles.get(id).map(|x| x.0.clone()).unwrap_or_else(|| id.to_string())));
    let mut left = format!("<h2 class=\"rf-pb-n\"><b class=\"num\">{}</b><span>{}</span></h2>", patch_label(&d.patch), t("Notes de patch", "Patch notes"));
    for (ty, cls, mk, fr, en) in KINDS {
        let li: String = p
            .champs
            .iter()
            .filter(|c| c.ty == ty)
            .map(|c| format!("<li class=\"{cls}\"><a href=\"{}\">{}<span>{}</span></a></li>", href(&c.id), rf_ci(&c.id, 48), esc(&c.name)))
            .collect();
        if !li.is_empty() {
            left.push_str(&format!("<h3 class=\"{cls}\"><span class=\"rf-mk\" aria-hidden=\"true\">{mk}</span> {}</h3><ul class=\"rf-ico\">{li}</ul>", t(fr, en)));
        }
    }
    let mut right = String::new();
    if !p.systems.is_empty() {
        let li: String = p
            .systems
            .iter()
            .map(|x| {
                let ic = if x.icon.is_empty() { format!("<span class=\"rf-g\">{}</span>", esc(&x.name.chars().filter(|c| c.is_alphanumeric()).take(2).collect::<String>().to_uppercase())) } else { x.icon.clone() };
                let sub = if x.sub.is_empty() { String::new() } else { format!("<small>{}</small>", x.sub) };
                format!("<li>{ic}<div><b>{}</b>{sub}</div></li>", x.name)
            })
            .collect();
        right.push_str(&format!("<h3><span class=\"rf-mk\" aria-hidden=\"true\">⚙</span> {}</h3><ul class=\"rf-sys\">{li}</ul>", t("Systèmes", "Systems")));
    }
    if !p.skins.is_empty() {
        let li: String = p.skins.iter().map(|(c, s, n)| format!("<li><img src=\"/api/skin/splash/{c}/{s}.jpg\" width=\"640\" height=\"360\" alt=\"{0}\" loading=\"lazy\" decoding=\"async\"><span>{0}</span></li>", esc(n))).collect();
        right.push_str(&format!("<h3><span class=\"rf-mk\" aria-hidden=\"true\">✦</span> {}</h3><ul class=\"rf-skins\">{li}</ul>", t("Nouveaux skins", "New skins")));
    }
    let right = if right.is_empty() { String::new() } else { format!("<div class=\"rf-pb-r\">{right}</div>") };
    format!("<section class=\"rf-pb{}\"><div class=\"rf-pb-l\">{left}</div>{right}</section>", if right.is_empty() { " one" } else { "" })
}
/// « Ce qui change pour chaque champion » : un bloc par sens, une ligne par champion
fn details_html(app: &App, p: &Poster) -> String {
    let roles = champ_roles(app);
    let mut o = String::new();
    for (ty, cls, mk, fr, en) in KINDS {
        let cs: Vec<&PChamp> = p.champs.iter().filter(|c| c.ty == ty && !c.lines.is_empty()).collect();
        if cs.is_empty() {
            continue;
        }
        let li: String = cs
            .iter()
            .map(|c| {
                let key = roles.get(&c.id).map(|x| x.0.clone()).unwrap_or_else(|| c.id.clone());
                format!("<li>{}<a href=\"/champion/{}\"><b>{}</b></a><p>{}</p></li>", rf_ci(&c.id, 32), esc(&key), esc(&c.name), c.lines.iter().map(|x| esc(x)).collect::<Vec<_>>().join("<br>"))
            })
            .collect();
        o.push_str(&format!("<section class=\"rf-pd {cls}\"><h3><span class=\"rf-mk\" aria-hidden=\"true\">{mk}</span> {} <small class=\"num\">{}</small></h3><ol>{li}</ol></section>", t(fr, en), cs.len()));
    }
    o
}
/// « Ce qui change pour chaque champion » avec sa source (note officielle si elle est lue, sinon Data Dragon)
fn details_section(app: &App, d: &PatchDiff, p: &Poster) -> String {
    let det = details_html(app, p);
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
    format!("<section><h2>{}</h2><p class=\"rf-lead\">{src}</p><div class=\"rf-pds\">{det}</div></section>", t("Ce qui change pour chaque champion", "What changes for each champion"))
}
/// champions modifies dans le plus de patchs : huit lignes, la hauteur des dix patchs de history_html
fn often_html(app: &App, all: &[PatchDiff]) -> String {
    struct Row {
        id: String,
        name: String,
        /// buffs, nerfs, ajustements
        n: [usize; 3],
        last: String,
    }
    let roles = champ_roles(app);
    let mut v: Vec<Row> = vec![];
    for d in all {
        for c in poster_data(app, d).champs {
            let i = v.iter().position(|r| r.id == c.id).unwrap_or_else(|| {
                v.push(Row { id: c.id.clone(), name: c.name.clone(), n: [0; 3], last: d.patch.clone() });
                v.len() - 1
            });
            v[i].n[match c.ty { "buff" => 0, "nerf" => 1, _ => 2 }] += 1;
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
                "<tr><th scope=\"row\"><a class=\"a-champ\" href=\"/champion/{}\">{}{}</a></th><td>{}</td><td><a href=\"/patch/{}\">{}</a></td></tr>",
                esc(&key),
                icon("champion", &r.id, 24, ""),
                esc(&r.name),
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
    let head = [("Champion", ""), (t("Changements", "Changes"), ""), (t("Dernier", "Latest"), "")];
    format!(
        "<section><h2>{cap}</h2><p class=\"rf-lead\">{}</p>{}</section>",
        t("Nombre de patchs où le champion a eu un buff, un nerf ou un ajustement ; à égalité, le changement le plus récent passe devant.", "Number of patches where the champion got a buff, a nerf or an adjustment; ties go to the most recent change."),
        tbl_rows(&cap, &head, &rows, "")
    )
}
/// colonne des derniers patchs : barre buff / nerf / ajustement, longueur = nombre de changements
fn history_html(app: &App, all: &[PatchDiff]) -> String {
    let c: Vec<(&PatchDiff, (usize, usize, usize, usize, usize))> = all.iter().map(|d| (d, counts_any(app, d))).collect();
    let mx = c.iter().map(|(_, x)| x.2 + x.3 + x.4).max().unwrap_or(1).max(1);
    let li: String = c
        .iter()
        .map(|(d, (ch, it, b, n, a))| {
            let lab = l!("{b} buffs, {n} nerfs, {a} ajustements", "{b} buffs, {n} nerfs, {a} adjustments");
            format!(
                "<li><a href=\"/patch/{}\">Patch {}</a><span class=\"rf-hb\" style=\"width:{:.0}%\" role=\"img\" aria-label=\"{lab}\"><i class=\"b\" style=\"flex:{b}\"></i><i class=\"n\" style=\"flex:{n}\"></i><i class=\"a\" style=\"flex:{a}\"></i></span><span class=\"num\">{} · {}</span></li>",
                slug(&d.patch),
                patch_label(&d.patch),
                (b + n + a) as f64 * 100.0 / mx as f64,
                l!("{ch} champ.", "{ch} champs"),
                l!("{it} obj.", "{it} items")
            )
        })
        .collect();
    format!(
        "<aside class=\"rf-side\"><h2>{}</h2><p class=\"rf-lead\">{} <span class=\"rf-lg\"><i class=\"b\"></i>buff <i class=\"n\"></i>nerf <i class=\"a\"></i>{}</span></p><ol class=\"rf-hist\">{li}</ol></aside>",
        l!("Les {} derniers patchs", "The last {} patches", all.len()),
        t("Longueur de la barre : nombre de changements.", "Bar length: number of changes."),
        t("ajustement", "adjustment")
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
    let art = p.champs.iter().find(|c| c.ty == "buff").or(p.champs.first()).map(|c| c.id.clone()).unwrap_or_else(|| "Ahri".into());
    m.amb = rf_splash(&art);
    m.body = format!("{}<div class=\"rf-split\">{}{}</div><h2 id=\"classement\">{}</h2>{}", poster_html(&app, last, &p), often_html(&app, &all), history_html(&app, &all), how_h2(), how_text());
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
    let near = |i: Option<usize>, lbl: &str| i.and_then(|i| all.get(i)).map(|x| format!("<a href=\"/patch/{}\">{lbl} {}</a>", slug(&x.patch), patch_label(&x.patch)));
    let nav: Vec<String> = [near(pos.and_then(|i| i.checked_sub(1)), t("Patch suivant :", "Next patch:")), near(pos.map(|i| i + 1), t("Patch précédent :", "Previous patch:")), Some(format!("<a href=\"/patch#classement\">{}</a>", t("Tous les patchs", "All patches")))].into_iter().flatten().collect();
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
    let body = format!("{}{}{files}<p class=\"rf-ctl\">{}</p>", poster_html(&app, &d, &pd), details_section(&app, &d, &pd), nav.join(""));
    let mut m = Meta::new(format!("/patch/{canon}"), page_title(&p), page_desc(&p, c, i));
    let roles = champ_roles(&app);
    let most = |ty: &str| {
        let mut l: Vec<(&str, f64)> = pd.champs.iter().filter(|c| c.ty == ty).map(|c| (c.name.as_str(), roles.get(&c.id).map_or(0.0, |x| x.2))).collect();
        l.sort_by(|a, b| b.1.total_cmp(&a.1));
        l.iter().take(2).map(|x| esc(x.0)).collect::<Vec<String>>()
    };
    m.h1 = page_h1(&p, &most("buff"), &most("nerf"));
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
        assert_eq!(page_h1("26.24", &v(&["Vayne", "Ryze"]), &v(&["Kai'Sa"])), "Patch 26.24 : buffs pour Vayne et Ryze, nerfs pour Kai'Sa");
    }
}
