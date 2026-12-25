# ATMapp : direction de la refonte (2026-12-24)

Le splash art de League porte les pages, les chiffres se lisent d'un coup d'oeil, un seul style de bloc. Référence de goût :
fablegamedb.com (grande image, menu flottant, mots colorés).

## Base
- Fond bleu nuit du site d'avant la refonte (`--page-bg`), le même sur toutes les pages (Edwin, 2026-12-25). Jamais de fond rouge ou prune. Police : Plus Jakarta Sans partout (choix d'Edwin), titres en 800 serrés.
- Tout est en rem : racine de 16 px à 1440 de large, 18 px à 1800, 19 px au plus.
- Échelle sur ordinateur (Edwin, 2026-12-25) : `--z` dans `tokens.css`, 0,925 puis 0,84 à partir de 1650 px, appliquée au menu, à la barre du
  haut, au pied et à la page (`zoom`). Texte de 13 à 15 px, H1 34 px, H2 25 à 21 px, rien sous 12 px. Une longueur en vw ou vh se divise par `--z`.
  Téléphone et tablette : 1.
- Rayons : 8 px (bloc), 6 px (commande), 4 px (petit élément), 9999px (vraie pastille).

## Fonds
- Un seul jeu de surfaces (`--surface-1` à `--surface-3`, `--line`), dans `site/web/tokens.css`. Les bandes sont transparentes : le
  dégradé de la page passe derrière. Les mots colorés sont dans le violet du logo (`--tone`).
- Duel : bleu à gauche (`--side-a`), violet à droite (`--side-b`), les mêmes pour tous les champions.
- `style="--h:NNN"` (teinte du champion, `data/champ-tones.json`) est encore écrit dans le HTML mais aucune feuille ne le lit.

## Couleurs de sens
- Violet du logo : actions, liens, choix allumé. Or : S+, Challenger, première place, rien d'autre.
- Au-dessus de 50 % : vert ; au-dessous : rouge ; plus fort en s'éloignant de 50 (46 / 48 / 50 / 50,1 / 52 / 54). Seuils dans
  `WR_SCALE` (seo/mod.rs), lus par le script dans `<html data-wr>`. Gains et buffs verts, pertes et nerfs rouges.
- Pickrate, banrate, parties : blanc ou gris, sans barre ni couleur dans la tier list.
- Tiers : une rampe, S+ or plein, S cuivre, A violet, B bleu acier, C et D gris. Un seul composant (`tier_badge` / `tierBadge`).

## Blocs
- Bandeau `.hx` : splash d'un bord à l'autre, contenu en bas à gauche (centré sur l'accueil).
- Bande `.band` : section d'un bord à l'autre, sans fond propre ; tête `.band-h` (titre à gauche, phrase et bouton à droite).
- Bloc `.a-panel` : aplat bleu nuit, filet d'un pixel, pas de verre ni de lueur. Jamais un bloc dans un bloc.
- Changement de patch résumé (`.pb-c`, `patch::brief`) : ancienne valeur, flèche, nouvelle valeur colorée, puis la compétence. Une
  série par rang garde son premier et son dernier nombre.
- Counters (`.ct-r`) : cartes avec le portrait ; `.few` sous quatre cartes (portrait à gauche), une carte seule prend la moitié.
- Podium (`.pod`) : un pseudo long passe sur deux lignes, les LP restent alignés. Chiffres d'Arena dans le bandeau (`.cp-f`).
- Une place trop étroite se règle avec `@container`, pas avec la largeur de l'écran.

## À faire
- Un `<em>` dans le titre pour les mots colorés. Une image officielle quand on parle d'un champion.
- Deux blocs côte à côte finissent à la même hauteur ; une rangée n'a jamais de case vide ni de case seule.
- 390 px sans débordement, cibles de 44 px, ☰ ouvre le menu.

## À ne pas faire
- Pas d'étiquette au-dessus d'un titre, pas de majuscules espacées, pas de texte gris minuscule, pas d'image floutée.
- Pas de couleur en dur dans une feuille de page : un jeton.
- Pas d'or décoratif, pas de bleu pour une victoire ni d'orange pour une défaite.
- Pas de règle sur une balise nue dans `atm.css` : elle est hors couche et gagnerait sur toutes les anciennes pages.
