# ATM App

Copie de DPM (dpm.lol) en **Rust (Tauri)** : une seule appli légère qui regroupe la fenêtre principale
(tableau de bord, détail des parties, tierlist, classements…) et les overlays en jeu.

## Lancer
- **`ATMapp.bat`** : l'appli (fenêtre + overlays), sans collecte. Ferme ATMapp s'il est ouvert, le met à jour si le code a changé (journal dans `build-log.txt`), puis le lance.
  En cas d'échec de la mise à jour, la version précédente se lance quand même.
- `cle-riot.bat` : colle ta clé Riot du jour (copiée avec Ctrl+C).
- `installer-ffmpeg.bat` (une fois) : pour enregistrer tes parties.
- Fermer la fenêtre ATM ferme aussi les overlays (option « continuer en arrière-plan » dans Réglages).
- **`Collector.bat`** : lance **Collector**, le programme à part qui collecte des parties (tous les rangs, 4 régions) dans `donnees/stats.json`. Sans fenêtre : icône près de l'horloge (nombre de parties, journal `donnees/collector.log`, Quitter). ATMapp lit ces statistiques et se met à jour tout seul.
- Mode démo : `ATMapp.bat --demo` (données fictives).

## Fenêtre principale (comme DPM)
- **Tableau de bord** : ton compte (relié au client League), 8 stats avec tendance, rang, 20 dernières parties.
- **Détail d'une partie** (clic sur une partie) : tableau des scores (note /100, MVP/ACE, place, rangs),
  Loadout (phase de lane à 15 min, vision, sorts lancés, pings, ordre d'achat, compétences), Détails, Runes.
- **Tierlist & Builds** (Classé, ARAM, Arena, Mayhem), **Classements**, **Matchups**, **Data Studio**, **Équipes pros**.
- **Sélection** : build complet à importer, proba de la draft, suggestions (selon ton pool), bans proposés.
- **Partie en direct**, **Enregistrements** (vidéos + moments forts), **Regarder** (parties du top), **Collections**.
- **Overlays** et **Réglages** : tout s'active/désactive là (pool de champions, liste de bans, Saut éclair D/F,
  démarrage avec Windows, objectifs suivis, benchmarking…).

## En jeu
Objectifs, buffs Nashor/Ancien, écart d'or + proba de victoire, différence d'or par voie (Tab), benchmarking,
montée de compétence, rappels d'objectifs, prochain objet (Alt+I), trinket / support / full clear, écran de chargement.

Raccourcis : Tab écart d'or par voie · Alt+I prochain objet · Ctrl+X afficher/masquer · Ctrl+P déplacer ·
Ctrl+Maj+Q quitter · F6/F7 sorts · F9 vue · F10 classement.

## Dossiers
- `ui/` : interface de l'overlay. `site/` : serveur + pages de la fenêtre principale (intégrés dans l'exe).
- `src-tauri/src/` : le moteur en Rust (overlay, client League, API Riot, collecte, enregistrement).
- `donnees/` : clé Riot, stats collectées, réglages, historique, journal (`atmapp.log`).
- Vidéos : `Vidéos\ATM`.
