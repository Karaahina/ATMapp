# ATMapp

[English version](README.en.md)

Stats, builds et tierlist pour League of Legends, calculés à partir de nos propres données.
Un site pour tout le monde, et une appli Windows (bientôt disponible) qui ajoute les overlays en jeu.

ATMapp collecte en continu des parties classées de tous les rangs sur plusieurs régions, via l'API officielle de Riot,
et en tire ses propres statistiques : builds par rôle, runes, ordre des compétences, matchups, bans, one-tricks.

## Sur le site
- **Profils** : rang, forme du moment, champions, rôles, coéquipiers fréquents, note /100 de chaque partie et conseils du coach.
- **Tierlist & Builds** par rang et par rôle (Classé, ARAM, Arena, Mayhem) : runes complètes, objets de départ, trois premiers objets, ordre des compétences.
- **Matchups** : qui gagne la lane, écart d'or minute par minute, build conseillé contre chaque champion.
- **Partie en direct** de n'importe quel joueur, **Recherche multiple** (coller un salon), **Duel** entre deux joueurs.
- **Classements**, **Statistiques du patch**, **Équipes pros**, vidéos de Challengers.

## Dans l'appli Windows (prochainement)
- Overlays en jeu : objectifs, écart d'or, différence par voie, prochain objet, benchmarking.
- Aide à la sélection des champions (build à importer, suggestions selon ton pool).
- Enregistrement des parties avec les moments forts. Les vidéos restent sur ton PC.

## Collector
Programme à part qui lit les parties en continu et remplit `donnees/stats.json`. Le site et l'appli se mettent à jour tout seuls à partir de ces données.

### Fiabilité (dossier `scripts/`, PowerShell, sans droits admin sauf le tunnel)
- `collector-task.ps1` : crée la tâche planifiée « ATMapp Collector » (ouverture de session, sans fenêtre, relancé 1 min
  après un plantage). `-Start` la lance, `-Unregister` la supprime. Mettre à jour l'exe : `-Update` (arrêt propre, copie
  de `src-tauri\target\release\atm-app.exe` ou de `-From <exe>`, relance). Sans la tâche, `Collector.vbs` marche comme avant.
- `backup-stats.ps1` : copie `donnees\stats.json` en `stats-AAAAMMJJ-HHmm.json.gz` dans `%USERPROFILE%\ATMapp-backups`
  (`-Dest` pour changer), vérifiée par SHA-256 ; garde 7 jours + 4 semaines ; journal `backup.log`. `-Register` : tous les jours à 4 h.
- `restore-test.ps1` : décompresse la dernière sauvegarde dans un dossier temporaire et vérifie qu'elle se lit (Python).
- `stale-alert.ps1` : notification Windows si `stats.json` n'a pas bougé depuis 24 h ou le Collector depuis 30 min. `-Register` : toutes les heures.
- `cloudflared-service.md` : passer le tunnel `atmapp` en service Windows (invite administrateur).
- Les journaux `collector.log` et `atmapp.log` passent en `.1` puis `.2` au-delà de 5 Mo.

## Lancer (Windows)
- `ATMapp.bat` : compile si besoin et lance l'appli (site intégré sur le port 7777). Journal dans `build-log.txt`.
- `Collector.vbs` : lance Collector sans fenêtre (icône près de l'horloge).
- `cle-riot.bat` : enregistre la clé Riot. Sur un serveur, utiliser la variable d'environnement `RIOT_API_KEY`.
- `installer-ffmpeg.bat` (une fois) : pour l'enregistrement des parties.
- Mode démo : `ATMapp.bat --demo` (données fictives).
- Mise en ligne : voir `MISE-EN-LIGNE.txt`.

## Riot Games
ATMapp utilise uniquement l'API officielle de Riot et les API locales du client League publiées par Riot.
Pas de suivi des sorts ou de l'ultime adverses, pas de joueurs masqués en sélection, pas de taux de victoire des augments d'Arena.

ATMapp n'est ni approuvé ni soutenu par Riot Games et ne reflète pas l'avis de Riot Games ni de quiconque participe officiellement à la production ou à la gestion de ses propriétés. Riot Games et toutes les propriétés associées sont des marques commerciales ou déposées de Riot Games, Inc.

## Dossiers
- `site/` : serveur web (Rust, Axum) et pages du site.
- `src-tauri/` : l'appli Windows (Rust, Tauri) et Collector.
- `ui/` : interface des overlays.
- `donnees/` (non publié) : clé Riot, statistiques collectées, réglages.
