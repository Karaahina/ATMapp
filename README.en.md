# ATMapp

[Version française](README.md)

League of Legends stats, builds and tier list, built from our own data.
A website for everyone, and a Windows app (coming soon) that adds in-game overlays.

ATMapp continuously collects ranked games from every tier across several regions through the official Riot Games API,
and computes its own statistics from them: builds per role, runes, skill order, matchups, bans and one-tricks.

## On the website
- **Profiles**: rank, current form, champions, roles, frequent teammates, a score out of 100 for every game and coaching tips.
- **Tier list & builds** by rank and role (Ranked, ARAM, Arena, Mayhem): full rune page, starting items, first three items, skill order.
- **Matchups**: who wins the lane, gold difference minute by minute, recommended build against each champion.
- **Live game** of any player, **Multi-search** (paste a lobby), **Duel** between two players.
- **Leaderboards**, **patch statistics**, **pro teams** and Challenger videos.

## In the Windows app (coming soon)
- In-game overlays: objectives, gold difference, lane gold differences, next item, benchmarking.
- Champion select helper (importable build, suggestions from your champion pool).
- Game recording with highlights. Videos stay on your PC.

## Collector
A separate program that reads games continuously and fills `donnees/stats.json`. The website and the app update themselves from this data.

## Running it (Windows)
- `ATMapp.bat`: builds if needed and starts the app (the website runs inside it on port 7777). Build log in `build-log.txt`.
- `Collector.vbs`: starts Collector with no window (tray icon).
- `cle-riot.bat`: saves the Riot API key. On a server, use the `RIOT_API_KEY` environment variable instead.
- `installer-ffmpeg.bat` (once): needed for game recording.
- Demo mode: `ATMapp.bat --demo` (fake data).
- Going online: see `MISE-EN-LIGNE.txt`.

## Riot Games
ATMapp only uses the official Riot Games API and the local League client APIs published by Riot.
No enemy summoner spell or ultimate tracking, no hidden players in champion select, no win rates for Arena augments.

ATMapp isn't endorsed by Riot Games and doesn't reflect the views or opinions of Riot Games or anyone officially involved in producing or managing Riot Games properties. Riot Games, and all associated properties are trademarks or registered trademarks of Riot Games, Inc.

## Folders
- `site/`: web server (Rust, Axum) and website pages.
- `src-tauri/`: the Windows app (Rust, Tauri) and Collector.
- `ui/`: overlay interface.
- `donnees/` (not published): Riot key, collected statistics, settings.
