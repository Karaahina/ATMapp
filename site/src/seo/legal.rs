//! /conditions, /confidentialite, /mentions-legales, /a-propos, /contact. Seule source du texte : l'interface le relit depuis ces pages.

use super::*;

// ---------------------------------------------------------------- textes

const LEGAL_DATE: &str = "12 décembre 2026";
const LEGAL_DATE_EN: &str = "December 12, 2026";
// à compléter : nom ou raison sociale de l'éditeur (LCEN art. 6)
const EDITEUR: &str = "Équipe ATMapp (particulier)";
const EDITEUR_EN: &str = "ATMapp Team (private individual)";
fn editeur() -> &'static str {
    t(EDITEUR, EDITEUR_EN)
}
const MAIL: &str = "<a href=\"mailto:atmapplol@gmail.com\">atmapplol@gmail.com</a>";
fn host() -> &'static str {
    t(
        "Site auto-hébergé, servi via Cloudflare, Inc., 101 Townsend St, San Francisco, CA 94107, USA",
        "Self-hosted site, served through Cloudflare, Inc., 101 Townsend St, San Francisco, CA 94107, USA",
    )
}
fn riot_notice() -> &'static str {
    t(
        "ATMapp n'est ni approuvé ni soutenu par Riot Games et ne reflète pas l'avis de Riot Games ni de quiconque participe officiellement à la production ou à la gestion de ses propriétés. Riot Games et toutes les propriétés associées sont des marques commerciales ou déposées de Riot Games, Inc.",
        "ATMapp isn't endorsed by Riot Games and doesn't reflect the views or opinions of Riot Games or anyone officially involved in producing or managing Riot Games properties. Riot Games, and all associated properties are trademarks or registered trademarks of Riot Games, Inc.",
    )
}
/// publicite : rien d'affirme au present, ni dans un sens ni dans l'autre
fn ads() -> &'static str {
    t(
        "Le site peut afficher de la publicité. Si des annonces sont activées, un bandeau de consentement apparaîtra avant tout cookie publicitaire, et cette page nommera la régie et les cookies qu'elle dépose.",
        "The site may show ads. If ads are enabled, a consent banner will appear before any advertising cookie, and this page will name the ad network and the cookies it sets.",
    )
}
fn last_update() -> String {
    l!("Dernière mise à jour : {LEGAL_DATE}.", "Last updated: {LEGAL_DATE_EN}.")
}

fn tos_sections() -> Vec<(&'static str, Vec<String>)> {
    if crate::i18n::en() {
        return vec![
            ("The service", vec!["ATMapp is a free League of Legends stats website: player profiles, match history, tier list, builds and matchups. A Windows app with an in-game overlay is coming soon.".into(), "Access is free. No feature is paid and the site offers no betting or gambling.".into()]),
            ("Game data", vec!["Stats come from the official Riot Games API and the Data Dragon files. They are calculated automatically and may contain errors or delays.".into(), "Players whose profile is hidden by the game (streamer mode, hidden names in champion select) are neither identified nor analyzed.".into()]),
            ("Game rules", vec!["The in-game overlay of the upcoming app will only show information already available to the player: it won't track enemy cooldowns, won't send alerts that dictate an action and won't modify the game.".into(), "ATMapp only reads interfaces published by Riot (Riot API, client API and Live Client Data API).".into()]),
            ("Use", vec!["You agree not to overload the service (mass automated requests), not to try to bypass its protections and not to use it to harass a player.".into(), "The service may change, be interrupted or remove features at any time, in particular to remain compliant with Riot Games' rules.".into()]),
            ("Liability", vec!["ATMapp is provided as is. We don't guarantee the accuracy of the stats or the availability of the service, and we are not responsible for decisions made based on this information.".into()]),
            ("Riot Games", vec![riot_notice().into()]),
            ("Contact", vec![format!("A question, a bug or a request: {MAIL}, or the <a href=\"/contact\">contact</a> page. The publisher and the host are listed in the <a href=\"/mentions-legales\">legal notice</a>.")]),
        ];
    }
    vec![
        ("Le service", vec!["ATMapp est un site gratuit de statistiques pour League of Legends : profils de joueurs, historique des parties, tier list, builds et matchups. Une application pour Windows avec overlay en jeu sera bientôt disponible.".into(), "L'accès est gratuit. Aucune fonction n'est payante et le site ne propose ni pari ni jeu d'argent.".into()]),
        ("Données de jeu", vec!["Les statistiques viennent de l'API officielle de Riot Games et des fichiers Data Dragon. Elles sont calculées automatiquement et peuvent contenir des erreurs ou des retards.".into(), "Les joueurs dont le profil est masqué par le jeu (mode streamer, pseudos cachés en sélection des champions) ne sont ni identifiés ni analysés.".into()]),
        ("Règles de jeu", vec!["L'overlay en jeu de l'application à venir n'affichera que des informations déjà disponibles pour le joueur : il ne suivra pas les temps de recharge adverses, n'enverra pas d'alertes qui dictent une action et ne modifiera pas le jeu.".into(), "ATMapp ne lit que les interfaces publiées par Riot (API Riot, API du client et API Live Client Data).".into()]),
        ("Utilisation", vec!["Vous vous engagez à ne pas surcharger le service (requêtes automatisées en masse), à ne pas tenter de contourner ses protections et à ne pas l'utiliser pour harceler un joueur.".into(), "Le service peut évoluer, être interrompu ou supprimer des fonctions à tout moment, notamment pour rester conforme aux règles de Riot Games.".into()]),
        ("Responsabilité", vec!["ATMapp est fourni tel quel. Nous ne garantissons pas l'exactitude des statistiques ni la disponibilité du service, et ne sommes pas responsables des décisions prises à partir de ces informations.".into()]),
        ("Riot Games", vec![riot_notice().into()]),
        ("Contact", vec![format!("Une question, un bug ou une demande : {MAIL}, ou la page <a href=\"/contact\">contact</a>. L'éditeur et l'hébergeur sont indiqués dans les <a href=\"/mentions-legales\">mentions légales</a>.")]),
    ]
}
fn privacy_sections() -> Vec<(&'static str, Vec<String>)> {
    if crate::i18n::en() {
        return vec![
            ("Game data processed", vec![
                "Public League of Legends match data provided by the Riot Games API: Riot ID, rank, ranked games, champions played and in-game stats.".into(),
                "The Riot IDs you search for: the profile is cached so it loads faster, and the player is added to the directory used for search suggestions and the profile view counter. This directory also contains players encountered in the analyzed games.".into(),
            ]),
            ("Hosting and IP address", vec![
                "The site runs through Cloudflare, which receives the IP address of each visit to route and protect the traffic.".into(),
                "ATMapp's server keeps no visit log: it stores neither your IP address nor the list of pages you view.".into(),
            ]),
            ("Advertising", vec![ads().into()]),
            ("What we don't do", vec![
                "No account to create, no password, no resale of data.".into(),
                "Players hidden by the game are neither identified nor analyzed.".into(),
            ]),
        ];
    }
    vec![
        ("Données de jeu traitées", vec![
            "Les données publiques de parties League of Legends fournies par l'API de Riot Games : Riot ID, rang, parties classées, champions joués et statistiques de jeu.".into(),
            "Les Riot ID que vous recherchez : le profil est mis en cache pour s'afficher plus vite, et le joueur entre dans l'annuaire qui sert aux suggestions de recherche et au compteur de vues des profils. Cet annuaire contient aussi les joueurs croisés dans les parties analysées.".into(),
        ]),
        ("Hébergement et adresse IP", vec![
            "Le site passe par Cloudflare, qui reçoit l'adresse IP de chaque visite pour acheminer et protéger le trafic.".into(),
            "Le serveur d'ATMapp ne tient pas de journal des visites : il ne garde ni votre adresse IP ni la liste des pages que vous consultez.".into(),
        ]),
        ("Publicité", vec![ads().into()]),
        ("Ce que nous ne faisons pas", vec![
            "Pas de compte à créer, pas de mot de passe, pas de revente de données.".into(),
            "Les joueurs masqués par le jeu ne sont ni identifiés ni analysés.".into(),
        ]),
    ]
}
/// cles du stockage local du navigateur, lues dans web/app.js et web/client.js
const STORAGE: [(&str, &str); 8] = [
    ("atm-region", "Serveur choisi (EUW, KR, NA...)"),
    ("atm-region-fix", "Indique que le serveur a déjà été réglé sur celui de votre compte relié"),
    ("atm-tlrank", "Filtre de rang choisi dans la tier list et les builds"),
    ("atm-patch", "Patch choisi dans la tier list et les builds"),
    ("atm-recent", "Profils consultés récemment, pour y revenir en un clic"),
    ("atm-fresh|serveur|joueur", "Heure de la dernière actualisation d'un profil"),
    ("atm-me", "Compte relié (Riot ID et serveur)"),
    ("atm-goal", "Objectif de la semaine, dans l'application"),
];
const STORAGE_EN: [(&str, &str); 8] = [
    ("atm-region", "Selected server (EUW, KR, NA...)"),
    ("atm-region-fix", "Records that the server has already been set to the one of your linked account"),
    ("atm-tlrank", "Rank filter selected in the tier list and builds"),
    ("atm-patch", "Patch selected in the tier list and builds"),
    ("atm-recent", "Recently viewed profiles, to get back to them in one click"),
    ("atm-fresh|server|player", "Time a profile was last refreshed"),
    ("atm-me", "Linked account (Riot ID and server)"),
    ("atm-goal", "Weekly goal, in the app"),
];
fn privacy_after() -> Vec<(&'static str, Vec<String>)> {
    if crate::i18n::en() {
        return vec![
            ("Windows app (coming soon)", vec!["Once available, the app will read the League client and the game in progress on your PC (APIs published by Riot) to show champion select and the overlay. This data will stay on your computer.".into(), "Video recordings of your games, if enabled, will be kept only on your PC.".into()]),
            ("Your rights", vec![
                format!("You can request access to, or deletion of, the data linked to your Riot ID (cached profile, directory entry) by writing to {MAIL}. The data becomes visible again if someone searches for your profile again, since it is public at Riot Games."),
                "Local storage can be cleared from your browser settings. You can also file a complaint with the CNIL.".into(),
            ]),
            ("Contact", vec![format!("For any question about your data: {MAIL}.")]),
        ];
    }
    vec![
        ("Application pour Windows (bientôt disponible)", vec!["Une fois disponible, l'application lira le client League et la partie en cours sur votre PC (API publiées par Riot) pour afficher la sélection des champions et l'overlay. Ces données resteront sur votre ordinateur.".into(), "Les enregistrements vidéo de vos parties, s'ils sont activés, seront gardés uniquement sur votre PC.".into()]),
        ("Vos droits", vec![
            format!("Vous pouvez demander l'accès aux données liées à votre Riot ID ou leur suppression (profil mis en cache, entrée de l'annuaire) en écrivant à {MAIL}. Les données redeviennent visibles si quelqu'un recherche à nouveau votre profil, puisqu'elles sont publiques chez Riot Games."),
            "Le stockage local s'efface depuis les réglages de votre navigateur. Vous pouvez aussi adresser une réclamation à la CNIL.".into(),
        ]),
        ("Contact", vec![format!("Pour toute question sur vos données : {MAIL}.")]),
    ]
}
fn tos_answer() -> &'static str {
    t(
        "ATMapp est gratuit, sans pari ni fonction payante. Les statistiques viennent de l'API officielle de Riot Games et l'overlay de l'appli Windows, bientôt disponible, n'affichera que ce que le joueur peut déjà voir.",
        "ATMapp is free, with no betting and no paid features. Stats come from the official Riot Games API, and the overlay of the Windows app, coming soon, will only show what the player can already see.",
    )
}
fn tos_desc() -> &'static str {
    t(
        "Règles d'utilisation d'ATMapp, site gratuit de statistiques League of Legends : service, données Riot, overlay en jeu, usage et responsabilité.",
        "Terms of use for ATMapp, the free League of Legends stats site (Windows app coming soon): service, Riot data, in-game overlay, use and liability.",
    )
}
fn privacy_answer() -> &'static str {
    t(
        "Aucun compte à créer. ATMapp traite les données publiques de parties fournies par Riot Games et les Riot ID recherchés ; vos réglages restent dans le stockage local de votre navigateur. Le site peut afficher de la publicité : si des annonces sont activées, un bandeau de consentement apparaîtra avant tout cookie publicitaire.",
        "No account to create. ATMapp processes public match data provided by Riot Games and the Riot IDs that are searched; your settings stay in your browser's local storage. The site may show ads: if ads are enabled, a consent banner will appear before any advertising cookie.",
    )
}
fn privacy_desc() -> &'static str {
    t("Données traitées par ATMapp (Riot ID recherchés, stockage local, Cloudflare), publicité, consentement et vos droits.", "Data processed by ATMapp (searched Riot IDs, local storage, Cloudflare), advertising, consent and your rights.")
}
fn h_storage() -> &'static str {
    t("Stockage local du navigateur", "Browser local storage")
}
fn t_storage() -> &'static str {
    t(
        "<p>Vos réglages sont gardés dans le stockage local de votre navigateur, sur votre appareil, et ne sont pas envoyés au serveur :</p>",
        "<p>Your settings are kept in your browser's local storage, on your device, and are not sent to the server:</p>",
    )
}

// ---------------------------------------------------------------- textes : mentions légales

fn mentions_title() -> &'static str {
    t("Mentions légales | ATMapp", "Legal notice | ATMapp")
}
fn mentions_desc() -> &'static str {
    t(
        "Éditeur, directeur de la publication, contact et hébergement d'ATMapp, site de statistiques League of Legends, avec la mention légale Riot Games.",
        "Publisher, publication director, contact and hosting of ATMapp, a League of Legends stats site, with the Riot Games legal notice.",
    )
}
fn mentions_h1() -> &'static str {
    t("Mentions légales", "Legal notice")
}
fn mentions_answer() -> String {
    let (ed, host) = (editeur(), host());
    l!(
        "ATMapp, site de statistiques League of Legends en français et en anglais, est édité par {ed}. Contact : {MAIL}. {host}.",
        "ATMapp, a League of Legends stats site in French and English, is published by {ed}. Contact: {MAIL}. {host}."
    )
}
fn mentions_sections() -> Vec<(&'static str, Vec<String>)> {
    let (ed, host) = (editeur(), host());
    if crate::i18n::en() {
        return vec![
            ("Publisher", vec![format!("{ed}. Contact address: {MAIL}.")]),
            ("Publication director", vec![ed.into()]),
            ("Contact", vec![format!("{MAIL}, or the <a href=\"/contact\">contact</a> page, which explains what to include depending on the request.")]),
            ("Hosting", vec![format!("{host}.")]),
            ("Intellectual property", vec![
                "The site's texts, tables and calculations belong to the publisher of ATMapp. You may quote a figure with a link to the page it comes from; reproducing entire pages or tables requires written permission.".into(),
                "The names, images and icons of champions, items and runes come from Riot Games' Data Dragon and remain the property of Riot Games, Inc.".into(),
            ]),
            ("Personal data", vec![format!("The site processes searched Riot IDs and public match data provided by Riot Games. The details, the retention period and your rights of access and deletion are in the <a href=\"/confidentialite\">privacy policy</a>; requests go to {MAIL}.")]),
            ("Reporting content", vec![format!("A wrong figure, a profile that shouldn't appear or content you believe is unlawful: write to {MAIL} with the page address and the reason for your report. The publisher removes or corrects the content as soon as it is established that it is a problem.")]),
            ("Riot Games", vec![riot_notice().into()]),
        ];
    }
    vec![
        ("Éditeur", vec![format!("{ed}. Adresse de contact : {MAIL}.")]),
        ("Directeur de la publication", vec![ed.into()]),
        ("Contact", vec![format!("{MAIL}, ou la page <a href=\"/contact\">contact</a> qui précise quoi indiquer selon la demande.")]),
        ("Hébergement", vec![format!("{host}.")]),
        ("Propriété intellectuelle", vec![
            "Les textes, tableaux et calculs du site appartiennent à l'éditeur d'ATMapp. Vous pouvez citer un chiffre avec un lien vers la page d'où il vient ; la reprise complète de pages ou de tableaux demande un accord écrit.".into(),
            "Les noms, images et icônes des champions, objets et runes viennent du Data Dragon de Riot Games et restent la propriété de Riot Games, Inc.".into(),
        ]),
        ("Données personnelles", vec![format!("Le site traite les Riot ID recherchés et les données publiques de parties fournies par Riot Games. Le détail, la durée de conservation et vos droits d'accès et de suppression sont dans la <a href=\"/confidentialite\">politique de confidentialité</a> ; les demandes se font à {MAIL}.")]),
        ("Signaler un contenu", vec![format!("Un chiffre faux, un profil qui ne devrait pas apparaître ou un contenu qui vous semble illicite : écrivez à {MAIL} avec l'adresse de la page et la raison du signalement. L'éditeur retire ou corrige le contenu dès qu'il est établi qu'il pose problème.")]),
        ("Riot Games", vec![riot_notice().into()]),
    ]
}

// ---------------------------------------------------------------- textes : à propos

fn about_title() -> &'static str {
    t("À propos d'ATMapp : d'où viennent nos stats LoL | ATMapp", "About ATMapp: where our LoL stats come from | ATMapp")
}
fn about_desc(games: f64) -> String {
    l!(
        "{} parties classées collectées via l'API Riot : qui publie ATMapp, comment les tiers, builds et matchups sont calculés, et quand.",
        "{} ranked games collected through the Riot API: who publishes ATMapp, how tiers, builds and matchups are calculated, and when.",
        int(games)
    )
}
fn about_h1() -> &'static str {
    t("À propos d'ATMapp : qui publie le site et d'où viennent les chiffres", "About ATMapp: who publishes the site and where the numbers come from")
}
fn about_answer(games: f64) -> String {
    l!(
        "ATMapp est un site de statistiques League of Legends en français et en anglais. Tous les chiffres sont calculés sur nos propres parties : {} parties classées collectées via l'API officielle de Riot Games sur quatre serveurs principaux.",
        "ATMapp is a League of Legends stats site in French and English. Every number is calculated from our own games: {} ranked games collected through the official Riot Games API on four main servers.",
        int(games)
    )
}
fn about_h_who() -> &'static str {
    t("Qui publie ATMapp", "Who publishes ATMapp")
}
fn about_who(first: &str) -> String {
    let since = if first.is_empty() { String::new() } else { l!(" La collecte des parties a commencé au patch {}.",  " Game collection started in patch {}.", esc(&crate::tier::patch_label(first))) };
    let ed = editeur();
    l!(
        "<p>Le site est édité par {ed}, qui écrit et maintient trois choses : le collecteur qui lit les parties dans l'API de Riot Games, les calculs de ce site, et une application pour Windows, bientôt disponible, qui affichera les mêmes chiffres pendant la partie.{since} L'éditeur, l'hébergeur et le contact sont détaillés dans les <a href=\"/mentions-legales\">mentions légales</a>.</p>",
        "<p>The site is published by {ed}, who writes and maintains three things: the collector that reads games from the Riot Games API, this site's calculations, and a Windows app, coming soon, that will show the same numbers during the game.{since} The publisher, the host and the contact are detailed in the <a href=\"/mentions-legales\">legal notice</a>.</p>"
    )
}
fn about_h_collect() -> &'static str {
    t("Comment les parties sont collectées", "How games are collected")
}
fn about_collect() -> &'static str {
    t(
        "<p>Un collecteur interroge en continu l'<a href=\"https://developer.riotgames.com/\">API officielle de Riot Games</a> : il lit les ligues de joueurs de chaque rang, puis le détail et la chronologie de leurs parties classées. Chaque partie garde son numéro de patch, et la ligne de mise à jour de chaque page indique les patchs couverts.</p>",
        "<p>A collector continuously queries the <a href=\"https://developer.riotgames.com/\">official Riot Games API</a>: it reads the player leagues of each rank, then the details and timeline of their ranked games. Each game keeps its patch number, and the update line on each page shows which patches are covered.</p>",
    )
}
fn about_h_servers() -> &'static str {
    t("Serveurs et rangs couverts", "Servers and ranks covered")
}
fn about_servers() -> &'static str {
    t(
        "<p>La quasi-totalité des parties vient de quatre serveurs : Amérique du Nord (NA), Viêt Nam (VN), Corée (KR) et Europe de l'Ouest (EUW). Les rangs vont de Fer à Challenger, et la tier list peut être filtrée par rang dans l'interface.</p>",
        "<p>Nearly all games come from four servers: North America (NA), Vietnam (VN), Korea (KR) and Europe West (EUW). Ranks go from Iron to Challenger, and the tier list can be filtered by rank in the interface.</p>",
    )
}
fn about_h_calc() -> &'static str {
    t("Comment sont calculés tiers, builds et matchups", "How tiers, builds and matchups are calculated")
}
fn about_calc(min_g: f64, sc: &Value) -> String {
    let limit = if sc["legacy"] == true {
        l!(
            "<p>Limite à connaître : les chiffres cumulent les patchs {} à {}, une période où des objets et des runes ont changé. Un build ancien pèse donc encore dans les moyennes.</p>",
            "<p>One limit to keep in mind: the numbers combine patches {} to {}, a period in which items and runes changed. An old build still weighs on the averages.</p>",
            pn(&sc["from"]),
            pn(&sc["patch"])
        )
    } else {
        String::new()
    };
    l!(
        "<p>Le tier d'un champion vient d'un score par poste : taux de victoire lissé par 150 parties fictives à 50 %, plus un bonus de popularité proportionnel au logarithme du pickrate. Un champion entre dans un poste à partir de {} parties à ce poste, et n'est cité en tête du poste qu'à partir de {} % de pickrate. Les 6 % premiers sont S+, jusqu'à 18 % S, puis A, B, C et D. Le détail est sur la <a href=\"/tierlist\">tier list</a>.</p>\
         <p>Le build d'un champion vient des parties jouées à son poste dès qu'il y en a 80, sinon de toutes ses parties. Les matchups comparent deux champions face à face dans la même voie, avec l'écart d'or et de niveau à 5, 10, 15, 20 et 25 minutes. Un duel n'est listé qu'à partir de {} parties sur les deux derniers patchs, avec sa marge d'erreur.</p>{limit}",
        "<p>A champion's tier comes from a score per role: win rate smoothed by 150 virtual games at 50%, plus a popularity bonus proportional to the log of pick rate. A champion enters a role from {} games in that role, and is only listed at the top of the role from {}% pick rate. The top 6% are S+, up to 18% S, then A, B, C and D. The details are on the <a href=\"/tierlist\">tier list</a>.</p>\
         <p>A champion's build comes from games played in its role once there are 80 of them, otherwise from all of its games. Matchups compare two champions head to head in the same lane, with the gold and level difference at 5, 10, 15, 20 and 25 minutes. A matchup is only listed from {} games over the last two patches, with its margin of error.</p>{limit}",
        int(min_g),
        super::tierlist::HEAD_PR,
        int(super::matchup::MU_MIN)
    )
}
fn about_h_fresh() -> &'static str {
    t("Fréquence de mise à jour", "Update frequency")
}
const ABOUT_SOURCES: [(&str, &str, &str); 5] = [
    ("Tier list, builds, matchups", "Parties classées collectées via l'API Riot", "Recalculés à chaque ajout de parties"),
    ("Classement Challenger et Grand Maître", "API Riot (league-v4)", "Relu toutes les 30 minutes, la page donne la date de la dernière lecture"),
    ("Profil d'un joueur", "API Riot", "À l'ouverture du profil"),
    ("Effectifs des équipes pros", "Effectifs publics des ligues", "Toutes les 24 heures"),
    ("Noms et images des champions, objets, runes", "Data Dragon de Riot Games", "À chaque patch"),
];
const ABOUT_SOURCES_EN: [(&str, &str, &str); 5] = [
    ("Tier list, builds, matchups", "Ranked games collected through the Riot API", "Recalculated whenever games are added"),
    ("Challenger and Grandmaster ladder", "Riot API (league-v4)", "Read again every 30 minutes; the page gives the date of the last read"),
    ("Player profile", "Riot API", "When the profile is opened"),
    ("Pro team rosters", "Public league rosters", "Every 24 hours"),
    ("Champion, item and rune names and images", "Riot Games Data Dragon", "Every patch"),
];
fn about_h_riot() -> &'static str {
    t("Mention légale Riot Games", "Riot Games legal notice")
}
fn about_h_contact() -> &'static str {
    t("Contacter l'équipe", "Contact the team")
}
fn about_contact() -> String {
    l!(
        "<p>Une erreur dans un chiffre, une question ou une demande sur vos données : écrivez à {MAIL}. Voir aussi la page <a href=\"/contact\">contact</a>, les <a href=\"/conditions\">conditions d'utilisation</a>, la <a href=\"/confidentialite\">politique de confidentialité</a> et les <a href=\"/mentions-legales\">mentions légales</a>.</p>",
        "<p>A wrong number, a question or a request about your data: write to {MAIL}. See also the <a href=\"/contact\">contact</a> page, the <a href=\"/conditions\">terms of use</a>, the <a href=\"/confidentialite\">privacy policy</a> and the <a href=\"/mentions-legales\">legal notice</a>.</p>"
    )
}

// ---------------------------------------------------------------- textes : contact

fn contact_title() -> &'static str {
    t("Contacter ATMapp : bug, erreur de stats, données | ATMapp", "Contact ATMapp: bugs, stat errors, data | ATMapp")
}
fn contact_desc() -> &'static str {
    t(
        "Joindre l'Équipe ATMapp à atmapplol@gmail.com : bug, chiffre faux, retrait d'un profil, presse ou partenariat, et ce qu'il faut indiquer pour chaque demande.",
        "Reach the ATMapp Team at atmapplol@gmail.com: bugs, wrong numbers, profile removal, press or partnerships, and what to include for each request.",
    )
}
fn contact_h1() -> &'static str {
    t("Contacter l'Équipe ATMapp", "Contact the ATMapp Team")
}
fn contact_answer() -> String {
    l!(
        "Écrivez à {MAIL} pour un bug, un chiffre qui vous semble faux, le retrait d'un profil, une demande de presse ou de partenariat. C'est la seule adresse de l'équipe, pour le site ATMapp comme pour l'application Windows ; le tableau ci-dessous dit quoi mettre dans le message pour qu'il soit traité sans aller-retour.",
        "Write to {MAIL} for a bug, a number that looks wrong to you, a profile removal, or a press or partnership request. It's the team's only address, for the ATMapp site and the Windows app alike; the table below says what to put in your message so it can be handled without back-and-forth."
    )
}
fn contact_h_what() -> &'static str {
    t("Ce qu'il faut mettre dans votre message", "What to include in your message")
}
const CONTACT_WHAT: [(&str, &str); 6] = [
    ("Bug sur le site ou l'appli", "L'adresse de la page, ce que vous avez fait, ce qui s'est affiché et votre navigateur ou votre version de Windows. Une capture d'écran aide."),
    ("Chiffre qui semble faux", "L'adresse de la page, le chiffre, le poste ou le mode, et ce que vous attendiez à la place, avec sa source (votre historique de parties, une autre page du site)."),
    ("Retrait ou accès aux données d'un profil", "Votre Riot ID complet avec le #tag et votre serveur, depuis une adresse que vous pourrez confirmer."),
    ("Joueur masqué par le jeu", "Votre Riot ID : un profil masqué par le jeu ne doit pas être analysé."),
    ("Presse", "Le média, le sujet et les chiffres qui vous intéressent. Nous pouvons expliquer la méthode et la taille d'échantillon d'un chiffre."),
    ("Partenariat", "Qui vous êtes, ce que vous proposez et pour quelle durée. Nous ne vendons pas de données de joueurs."),
];
const CONTACT_WHAT_EN: [(&str, &str); 6] = [
    ("Bug on the site or the app", "The page address, what you did, what was displayed and your browser or your Windows version. A screenshot helps."),
    ("Number that looks wrong", "The page address, the number, the role or the mode, and what you expected instead, with its source (your match history, another page of the site)."),
    ("Removal of or access to a profile's data", "Your full Riot ID with the #tag and your server, from an address you will be able to confirm."),
    ("Player hidden by the game", "Your Riot ID: a profile hidden by the game must not be analyzed."),
    ("Press", "The outlet, the topic and the numbers you're interested in. We can explain the method and the sample size behind a number."),
    ("Partnership", "Who you are, what you're offering and for how long. We don't sell player data."),
];
fn contact_h_data() -> &'static str {
    t("Erreur de données : comment nous vérifions", "Data errors: how we check")
}
fn contact_data() -> &'static str {
    t(
        "<p>Chaque chiffre du site affiche le nombre de parties sur lequel il repose. Un écart entre ATMapp et un autre site vient souvent d'une base différente : autres patchs, autres rangs, autres serveurs. Nous comparons le chiffre signalé à nos parties brutes ; si l'erreur est la nôtre, le calcul est corrigé pour toutes les pages qui l'utilisent, pas seulement celle que vous avez signalée.</p>",
        "<p>Every number on the site shows how many games it's based on. A gap between ATMapp and another site often comes from a different base: other patches, other ranks, other servers. We compare the reported number with our raw games; if the error is ours, the calculation is fixed for every page that uses it, not just the one you reported.</p>",
    )
}
fn contact_h_profile() -> &'static str {
    t("Retrait d'un profil", "Removing a profile")
}
fn contact_profile() -> &'static str {
    t(
        "<p>Le retrait efface le profil mis en cache et l'entrée de l'annuaire qui sert aux suggestions de recherche. Les parties restent publiques chez Riot Games : le profil réapparaît si quelqu'un le recherche à nouveau, sauf si le jeu le masque. Le détail des données traitées est dans la <a href=\"/confidentialite\">politique de confidentialité</a>.</p>",
        "<p>Removal deletes the cached profile and the directory entry used for search suggestions. The games remain public at Riot Games: the profile reappears if someone searches for it again, unless the game hides it. The details of the data processed are in the <a href=\"/confidentialite\">privacy policy</a>.</p>",
    )
}
fn contact_h_delay() -> &'static str {
    t("Délai de réponse", "Response time")
}
fn contact_delay() -> &'static str {
    t(
        "<p>Les messages sont lus par l'équipe et traités dans l'ordre d'arrivée. Nous ne promettons pas de délai pour un bug ou une question. Une demande d'accès ou de suppression de données personnelles reçoit une réponse dans le délai d'un mois prévu par le RGPD.</p>",
        "<p>Messages are read by the team and handled in the order they arrive. We don't promise a response time for a bug or a question. A request for access to or deletion of personal data gets a reply within the one-month period set by the GDPR.</p>",
    )
}
fn contact_more() -> &'static str {
    t(
        "<p>La méthode de calcul des chiffres est expliquée sur la page <a href=\"/a-propos\">à propos</a>. L'éditeur et l'hébergeur sont dans les <a href=\"/mentions-legales\">mentions légales</a>.</p>",
        "<p>How the numbers are calculated is explained on the <a href=\"/a-propos\">about</a> page. The publisher and the host are in the <a href=\"/mentions-legales\">legal notice</a>.</p>",
    )
}

// ---------------------------------------------------------------- pages

fn sections(b: &mut String, secs: Vec<(&str, Vec<String>)>) {
    for (t, ps) in secs {
        b.push_str(&format!("<h2>{t}</h2>"));
        for p in ps {
            b.push_str(&format!("<p>{p}</p>"));
        }
    }
}
fn legal_links() -> &'static str {
    t(
        "<p><a href=\"/conditions\">Conditions d'utilisation</a> · <a href=\"/confidentialite\">Politique de confidentialité</a> · <a href=\"/mentions-legales\">Mentions légales</a> · <a href=\"/a-propos\">À propos</a> · <a href=\"/contact\">Contact</a></p>",
        "<p><a href=\"/conditions\">Terms of use</a> · <a href=\"/confidentialite\">Privacy policy</a> · <a href=\"/mentions-legales\">Legal notice</a> · <a href=\"/a-propos\">About</a> · <a href=\"/contact\">Contact</a></p>",
    )
}

/// pages fixes : chaque H2 ouvre une section (titre a gauche, texte a droite, r-patch-players.css .tx-s) et recoit une
/// ancre ; le sommaire va dans le bandeau sous la reponse courte ; meme gabarit pour les cinq pages
fn hero(m: &mut Meta) {
    let (mut out, mut toc, mut rest, mut i) = (String::new(), String::new(), m.body.as_str(), 0);
    while let Some(a) = rest.find("<h2>") {
        let Some(b) = rest[a..].find("</h2>").map(|x| a + x) else { break };
        i += 1;
        let title = &rest[a + 4..b];
        // texte de la section precedente (ou d'avant le premier titre), puis l'ouverture de celle-ci
        out.push_str(&rest[..a]);
        if i > 1 {
            out.push_str("</div></section>");
        }
        out.push_str(&format!("<section class=\"tx-s\"><h2 id=\"s{i}\">{title}</h2><div>"));
        toc.push_str(&format!("<li><a href=\"#s{i}\">{title}</a></li>"));
        rest = &rest[b + 5..];
    }
    out.push_str(rest);
    if i > 0 {
        out.push_str("</div></section>");
    }
    m.body = out;
    if !toc.is_empty() {
        m.aside = format!("<ul class=\"rf-toc\" aria-label=\"{}\">{toc}</ul>", t("Sommaire", "Contents"));
    }
    m.hero = true;
    // une image par page : le savant, la gardienne des vents, le juge, le bouclier, l'archiviste
    m.amb = rf_splash(match m.path.as_str() {
        "/a-propos" => "Heimerdinger",
        "/contact" => "Janna",
        "/conditions" => "Nasus",
        "/confidentialite" => "Braum",
        _ => "Ryze",
    });
}

pub async fn legal(State(app): St, h: HeaderMap, uri: axum::http::Uri) -> Response {
    let tos = uri.path().starts_with("/conditions");
    let mut b = String::new();
    let (h1, path, answer, desc) = if tos {
        sections(&mut b, tos_sections());
        (t("Conditions d'utilisation", "Terms of use"), "/conditions", tos_answer(), tos_desc())
    } else {
        sections(&mut b, privacy_sections());
        b.push_str(&format!("<h2>{}</h2>{}", h_storage(), t_storage()));
        let storage = if crate::i18n::en() { &STORAGE_EN } else { &STORAGE };
        b.push_str(&table(&[t("Clé", "Key"), t("Ce qu'elle garde", "What it stores")], storage.iter().map(|(k, v)| vec![format!("<code>{}</code>", esc(k)), v.to_string()]).collect()));
        sections(&mut b, privacy_after());
        (t("Politique de confidentialité", "Privacy policy"), "/confidentialite", privacy_answer(), privacy_desc())
    };
    b.push_str(legal_links());
    let mut m = Meta::new(path, format!("{h1} | ATMapp"), desc);
    m.h1 = h1.into();
    m.answer = answer.into();
    m.fresh = last_update();
    m.crumbs = vec![(h1.into(), path.into())];
    m.body = b;
    hero(&mut m);
    render(&app, &h, m)
}

/// /mentions-legales
pub async fn mentions(State(app): St, h: HeaderMap) -> Response {
    let mut b = String::new();
    sections(&mut b, mentions_sections());
    b.push_str(legal_links());
    let mut m = Meta::new("/mentions-legales", mentions_title(), mentions_desc());
    m.h1 = mentions_h1().into();
    m.answer = mentions_answer();
    m.fresh = last_update();
    m.crumbs = vec![(mentions_h1().into(), "/mentions-legales".into())];
    m.body = b;
    hero(&mut m);
    render(&app, &h, m)
}

pub async fn about(State(app): St, h: HeaderMap) -> Response {
    let t = app.tier.tierlist("ranked", None, &app.dd);
    let games = f(&t["matches"]);
    let mut b = format!(
        "<h2>{}</h2>{}<h2>{}</h2>{}<h2>{}</h2>{}",
        about_h_who(),
        about_who(s(&t["scope"]["first"])),
        about_h_collect(),
        about_collect(),
        about_h_servers(),
        about_servers()
    );
    b.push_str(&format!("<h2>{}</h2>{}", about_h_calc(), about_calc((games * 0.002).max(30.0), &t["scope"])));
    b.push_str(&format!("<h2>{}</h2>", about_h_fresh()));
    let (src, head) = if crate::i18n::en() { (&ABOUT_SOURCES_EN, ["Data", "Source", "Updated"]) } else { (&ABOUT_SOURCES, ["Donnée", "Source", "Mise à jour"]) };
    b.push_str(&table(&head, src.iter().map(|(a, z, c)| vec![a.to_string(), z.to_string(), c.to_string()]).collect()));
    b.push_str(&format!("<h2>{}</h2><p>{}</p><h2>{}</h2>{}", about_h_riot(), riot_notice(), about_h_contact(), about_contact()));
    let mut m = Meta::new("/a-propos", about_title(), about_desc(games));
    m.h1 = about_h1().into();
    m.answer = about_answer(games);
    m.fresh = fresh_ranked(&t["scope"], games);
    m.crumbs = vec![(crate::i18n::t("À propos", "About").into(), "/a-propos".into())];
    m.updated = stamp(&app);
    m.body = b;
    m.page_type = "AboutPage";
    hero(&mut m);
    // tuiles : chiffres reels de la page (parties, patchs couverts, serveurs, seuil des matchups)
    let sc = &t["scope"];
    let from = if sc["from"].is_string() { pn(&sc["from"]) } else { pn(&sc["first"]) };
    let mut kp = vec![(String::new(), crate::i18n::t("Parties analysées", "Games analysed").to_string(), int(games))];
    if !from.is_empty() {
        kp.push((String::new(), crate::i18n::t("Patchs couverts", "Patches covered").into(), l!("{from} à {}", "{from} to {}", pn(&sc["patch"]))));
    }
    kp.push((String::new(), crate::i18n::t("Serveurs principaux", "Main servers").into(), "NA, VN, KR, EUW".into()));
    kp.push((String::new(), crate::i18n::t("Page de matchup", "Matchup page").into(), l!("dès {} parties", "from {} games", int(super::matchup::MU_MIN))));
    m.tiles = super::hubs::facts(&kp);
    render(&app, &h, m)
}

pub async fn contact(State(app): St, h: HeaderMap) -> Response {
    let mut b = format!("<h2>{}</h2>", contact_h_what());
    let (what, head) = if crate::i18n::en() { (&CONTACT_WHAT_EN, ["Request", "What to include"]) } else { (&CONTACT_WHAT, ["Demande", "À indiquer"]) };
    b.push_str(&table(&head, what.iter().map(|(a, z)| vec![a.to_string(), z.to_string()]).collect()));
    b.push_str(&format!(
        "<h2>{}</h2>{}<h2>{}</h2>{}<h2>{}</h2>{}{}",
        contact_h_data(),
        contact_data(),
        contact_h_profile(),
        contact_profile(),
        contact_h_delay(),
        contact_delay(),
        contact_more()
    ));
    let mut m = Meta::new("/contact", contact_title(), contact_desc());
    m.h1 = contact_h1().into();
    m.answer = contact_answer();
    m.fresh = last_update();
    m.crumbs = vec![("Contact".into(), "/contact".into())];
    m.body = b;
    m.page_type = "ContactPage";
    hero(&mut m);
    render(&app, &h, m)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn sommaire_du_bandeau() {
        let mut m = Meta::new("/contact", "T", "D");
        m.body = "<h2>Un</h2><p>a</p><h2>Deux</h2><p>b</p>".into();
        hero(&mut m);
        assert_eq!(m.body, "<section class=\"tx-s\"><h2 id=\"s1\">Un</h2><div><p>a</p></div></section><section class=\"tx-s\"><h2 id=\"s2\">Deux</h2><div><p>b</p></div></section>");
        assert!(m.hero && m.aside.contains("<a href=\"#s1\">Un</a>") && m.aside.contains("<a href=\"#s2\">Deux</a>"));
    }
    #[test]
    fn legal_en() {
        assert_eq!(mentions_h1(), "Mentions légales");
        assert!(about_contact().starts_with("<p>Une erreur dans un chiffre"));
        crate::i18n::sync_scope(true, || {
            assert_eq!(mentions_title(), "Legal notice | ATMapp");
            assert_eq!(last_update(), "Last updated: December 12, 2026.");
            assert!(mentions_answer().contains("published by ATMapp Team (private individual)"));
            assert!(tos_sections().iter().all(|(h, _)| !h.contains('é')));
            assert_eq!(contact_h1(), "Contact the ATMapp Team");
        });
    }
}
