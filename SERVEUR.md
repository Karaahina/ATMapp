# Mettre le site ATMapp sur un serveur (Linux)

Pour Edwin. Le site est un seul programme (`atm-site`) qui écoute sur `127.0.0.1:7777`.
Cloudflare se met devant (Tunnel ou reverse proxy) pour le domaine et le HTTPS.

## 1. Récupérer le code et compiler
```bash
sudo apt install -y build-essential pkg-config git
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh -s -- -y && . ~/.cargo/env
git clone https://github.com/Karaahina/ATMapp.git atmapp
cd atmapp/site && cargo build --release
```

## 2. Les statistiques
Les stats collectées ne sont pas sur GitHub. Dézipper `ATMapp-donnees-pour-Edwin.zip` (envoyé à part) à la racine du dossier :
```bash
cd ~/atmapp && unzip ~/ATMapp-donnees-pour-Edwin.zip
```
Il remplit `donnees/` (stats, augments, chaînes YouTube) et `site/cache/` (annuaire des joueurs, vidéos, historique de la tierlist).
Pour l'instant, Collector tourne sur le PC de Tsukithèse. Une version serveur de Collector viendra ensuite.

## 3. Lancer avec la clé Riot (jamais dans un fichier du repo)
```bash
RIOT_API_KEY=RGAPI-xxxx ~/atmapp/site/target/release/atm-site --no-open --port 7777
```
Test : `curl -s localhost:7777/api/status` doit répondre avec `"key":true`.

## 4. Le garder allumé (systemd)
`/etc/systemd/system/atmapp.service` :
```ini
[Unit]
Description=ATMapp (site)
After=network-online.target

[Service]
User=atmapp
WorkingDirectory=/home/atmapp/atmapp/site
Environment=RIOT_API_KEY=RGAPI-xxxx
ExecStart=/home/atmapp/atmapp/site/target/release/atm-site --no-open --port 7777
Restart=always

[Install]
WantedBy=multi-user.target
```
```bash
sudo systemctl daemon-reload && sudo systemctl enable --now atmapp
```
(Adapter `User` et les chemins. La clé peut aussi aller dans un fichier `EnvironmentFile=` lisible seulement par root.)

## 5. Cloudflare
- Le domaine OVH doit utiliser les serveurs DNS de Cloudflare.
- **Tunnel** (le plus simple, pas de port à ouvrir) : Zero Trust > Networks > Tunnels > créer un tunnel,
  installer `cloudflared` avec la commande donnée, route publique `domaine` -> `http://localhost:7777`.
- Ou **reverse proxy** (nginx/Caddy) vers `127.0.0.1:7777`, enregistrement A en proxy orange, SSL « Full (strict) ».

## Mettre à jour
```bash
cd ~/atmapp && git pull && cd site && cargo build --release && sudo systemctl restart atmapp
```
Les fichiers de `site/web/` sont lus à chaque requête : un `git pull` suffit pour eux, sans recompiler.

## Déjà en place côté sécurité
Depuis Internet, les fonctions propres au PC (vidéos enregistrées, réglages, partie lue dans le client) sont bloquées,
et les pages réservées à l'appli Windows affichent « prochainement disponible ».
