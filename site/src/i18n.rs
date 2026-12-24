//! Langue de la requete : anglais a la racine (/tierlist), francais sous /fr (/fr/tierlist).
//! Le middleware `lang` (lib.rs) retire le prefixe /fr et execute la requete dans `LANG` ; tout le rendu lit
//! ensuite `en()`. Les appels de l'interface (/api/...) envoient l'en-tete `x-lang` (fr ou en) ; un appel /api
//! sans en-tete (overlay en jeu) et le code hors requete (taches de fond, tests) restent en francais.
//!
//! Textes : `t("fr", "en")` pour une chaine fixe, `l!("fr {x}", "en {x}")` pour une chaine formatee.

tokio::task_local! {
    static LANG: bool;
}

/// la requete en cours est-elle en anglais ?
pub fn en() -> bool {
    LANG.try_with(|l| *l).unwrap_or(false)
}

/// execute `f` dans la langue donnee (true = anglais)
pub async fn scope<F: std::future::Future>(en: bool, f: F) -> F::Output {
    LANG.scope(en, f).await
}

/// meme chose pour du code synchrone (tests)
#[allow(dead_code)]
pub fn sync_scope<R>(en: bool, f: impl FnOnce() -> R) -> R {
    LANG.sync_scope(en, f)
}

/// texte fixe dans la langue de la requete
pub fn t<'a>(fr: &'a str, en_: &'a str) -> &'a str {
    if en() {
        en_
    } else {
        fr
    }
}

/// texte formate dans la langue de la requete : `l!("{n} parties", "{n} games")`
#[macro_export]
macro_rules! l {
    ($fr:literal, $en:literal $(, $a:expr)* $(,)?) => {
        if $crate::i18n::en() { format!($en $(, $a)*) } else { format!($fr $(, $a)*) }
    };
}

/// marque de langue des cles de cache ("" en francais, "/en" en anglais) ; sans rapport avec les adresses
pub fn prefix() -> &'static str {
    t("", "/en")
}

/// pages fixes : (route interne et adresse francaise, adresse anglaise). Les autres pages ont la meme adresse
/// dans les deux langues. Le middleware `lang` sert l'adresse anglaise et renvoie l'autre en 301.
pub const SLUGS: [(&str, &str); 4] = [("/a-propos", "/about"), ("/conditions", "/terms"), ("/confidentialite", "/privacy"), ("/mentions-legales", "/legal")];

/// adresse anglaise d'une page : "/a-propos" -> "/about", "/tierlist" -> "/tierlist"
pub fn en_path(path: &str) -> String {
    SLUGS.iter().find(|(f, _)| *f == path).map_or(path, |(_, e)| e).to_string()
}

/// route interne d'une adresse anglaise de page fixe : "/about" -> Some("/a-propos")
pub fn from_en_slug(path: &str) -> Option<&'static str> {
    SLUGS.iter().find(|(_, e)| *e == path).map(|(f, _)| *f)
}

/// adresse interne dans la langue de la requete : "/tierlist" -> "/fr/tierlist" en francais, "/a-propos" -> "/about" en anglais
pub fn href(path: &str) -> String {
    if en() {
        en_path(path)
    } else {
        fr_path(path)
    }
}

/// liens d'une page anglaise vers les pages fixes : href="/a-propos" -> href="/about" (ancre comprise)
pub fn en_links(html: &str) -> String {
    let mut out = html.to_string();
    for (f, e) in SLUGS {
        for end in ['"', '#'] {
            out = out.replace(&format!("href=\"{f}{end}"), &format!("href=\"{e}{end}"));
        }
    }
    out
}

/// adresse francaise d'une page : "/" -> "/fr", "/tierlist" -> "/fr/tierlist"
pub fn fr_path(path: &str) -> String {
    if path == "/" {
        "/fr".into()
    } else {
        format!("/fr{path}")
    }
}

/// chemins qui ne sont pas des pages (fichiers, API) : jamais prefixes par /fr
fn is_asset(rest: &str) -> bool {
    const A: [&str; 12] = ["api/", "site.css", "app.js", "client.js", "favicon", "logo", "fonts/", "ranks/", "fr/", "fr\"", "rec/", "sitemap"];
    A.iter().any(|p| rest.starts_with(p))
}

/// liens internes d'une page francaise : href="/x" -> href="/fr/x", action="/search" -> action="/fr/search"
pub fn fr_links(html: &str) -> String {
    let mut out = String::with_capacity(html.len() + 2048);
    let mut rest = html;
    loop {
        let a = rest.find("href=\"/");
        let b = rest.find("action=\"/");
        let (i, n) = match (a, b) {
            (Some(a), Some(b)) if b < a => (b, 9),
            (Some(a), _) => (a, 7),
            (None, Some(b)) => (b, 9),
            (None, None) => break,
        };
        out.push_str(&rest[..i + n]);
        rest = &rest[i + n..];
        // href="//cdn..." : adresse externe sans protocole
        if rest.starts_with('/') || is_asset(rest) {
            continue;
        }
        if rest.starts_with('"') {
            // href="/" : accueil
            out.push_str("fr");
        } else {
            out.push_str("fr/");
        }
    }
    out.push_str(rest);
    out
}

/// separateur de milliers : espace fine insecable en francais, virgule en anglais
pub fn thousands() -> &'static str {
    t("\u{202f}", ",")
}

/// signe decimal
pub fn dec() -> char {
    if en() {
        '.'
    } else {
        ','
    }
}

/// gabarit index.html en anglais : chaque texte francais du gabarit et sa traduction (remplacement exact)
pub const TPL_EN: &[(&str, &str)] = &[
    ("<html lang=\"fr\">", "<html lang=\"en\">"),
    ("<title>ATMapp : stats, builds et tier list League of Legends</title>", "<title>ATMapp: League of Legends stats, builds and tier list</title>"),
    ("Aller au contenu", "Skip to content"),
    ("aria-label=\"ATMapp, accueil\"", "aria-label=\"ATMapp, home\""),
    ("aria-label=\"Page précédente\"", "aria-label=\"Previous page\""),
    ("aria-label=\"Page suivante\"", "aria-label=\"Next page\""),
    ("aria-label=\"Recharger la page\"", "aria-label=\"Reload page\""),
    ("content=\"ATMapp : profils de joueurs, tierlist, builds, runes et matchups pour League of Legends. Données des parties classées, mises à jour chaque jour. Appli Windows bientôt disponible.\"", "content=\"ATMapp: player profiles, tier list, builds, runes and matchups for League of Legends. Ranked game data, updated daily. Windows app coming soon.\""),
    ("<small>Les champions de chaque poste, notés sur les parties classées</small>", "<small>Every champion by role, rated on ranked games</small>"),
    ("<small>La file Abîme hurlant, au taux de victoire</small>", "<small>The Howling Abyss queue, by win rate</small>"),
    ("<small>Les duos, à la place moyenne</small>", "<small>Duos, by average placement</small>"),
    (">Chercher un joueur<", ">Find a player<"),
    (">Application<", ">App<"),
    ("<p>ATMapp n'est ni approuvé ni soutenu par Riot Games et ne reflète pas l'avis de Riot Games ni de quiconque participe officiellement à la production ou à la gestion de ses propriétés. Riot Games et toutes les propriétés associées sont des marques commerciales ou déposées de Riot Games, Inc. Les statistiques sont calculées à partir des parties publiques.</p>", "<p>ATMapp isn't endorsed by Riot Games and doesn't reflect the views or opinions of Riot Games or anyone officially involved in producing or managing Riot Games properties. Riot Games, and all associated properties are trademarks or registered trademarks of Riot Games, Inc. Stats are computed from public games.</p>"),
    ("aria-label=\"Rechercher\"", "aria-label=\"Search\""),
    ("placeholder=\"Joueur#TAG, champion, équipe pro\"", "placeholder=\"Player#TAG, champion, pro team\""),
    ("aria-label=\"Rechercher un joueur, un champion ou une équipe\"", "aria-label=\"Search for a player, a champion or a team\""),
    ("aria-label=\"Serveur\"", "aria-label=\"Server\""),
    ("<span class=\"a-grp\">Toi</span>", "<span class=\"a-grp\">You</span>"),
    ("</svg>Accueil</a>", "</svg>Home</a>"),
    ("</svg>Sélection</a>", "</svg>Champ select</a>"),
    ("</svg>Enregistrements</a>", "</svg>Recordings</a>"),
    ("<span class=\"a-grp\">Méta</span>", "<span class=\"a-grp\">Meta</span>"),
    ("</svg>Classement</a>", "</svg>Ladder</a>"),
    ("</svg>Stats du patch</a>", "</svg>Patch stats</a>"),
    ("</svg>Équipes pros</a>", "</svg>Pro teams</a>"),
    ("</svg>Patchs</a>", "</svg>Patches</a>"),
    ("<summary>Outils</summary>", "<summary>Tools</summary>"),
    ("<span class=\"a-grp\">Outils</span>", "<span class=\"a-grp\">Tools</span>"),
    ("</svg>Partie en direct</a>", "</svg>Live game</a>"),
    ("</svg>Recherche multiple</a>", "</svg>Multi-search</a>"),
    ("</svg>Regarder</a>", "</svg>Watch</a>"),
    ("<span class=\"a-grp\">Réglages</span>", "<span class=\"a-grp\">Settings</span>"),
    ("</svg>À propos</a>", "</svg>About</a>"),
    (">À propos</a>", ">About</a>"),
    (">Conditions d'utilisation</a>", ">Terms of use</a>"),
    (">Confidentialité</a>", ">Privacy</a>"),
    (">Mentions légales</a>", ">Legal notice</a>"),
];

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn liens_anglais() {
        let h = r#"<a href="/">a</a><a href="/tierlist">b</a><link href="/site.css"><img src="/logo.png"><a href="/api/x">c</a><form action="/search"><a href="//x.com">d</a><a href="/fr/x">e</a>"#;
        assert_eq!(
            fr_links(h),
            r#"<a href="/fr">a</a><a href="/fr/tierlist">b</a><link href="/site.css"><img src="/logo.png"><a href="/api/x">c</a><form action="/fr/search"><a href="//x.com">d</a><a href="/fr/x">e</a>"#
        );
        assert_eq!(sync_scope(false, || href("/")), "/fr");
        assert_eq!(sync_scope(true, || href("/tierlist")), "/tierlist");
        // pages fixes : slug anglais a la racine, francais sous /fr
        assert_eq!(sync_scope(true, || href("/a-propos")), "/about");
        assert_eq!(sync_scope(false, || href("/mentions-legales")), "/fr/mentions-legales");
        assert_eq!(from_en_slug("/privacy"), Some("/confidentialite"));
        assert_eq!(en_links(r#"<a href="/conditions">x</a><a href="/confidentialite#cookies">y</a><a href="/contact">z</a>"#), r#"<a href="/terms">x</a><a href="/privacy#cookies">y</a><a href="/contact">z</a>"#);
        assert_eq!(sync_scope(true, || l!("{} parties", "{} games", 3)), "3 games");
        let tpl = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/web/index.html")).unwrap();
        for (fr, _) in TPL_EN {
            assert!(tpl.contains(fr), "absent du gabarit : {fr}");
        }
    }
}
