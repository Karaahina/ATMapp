@echo off
cd /d "%~dp0"
rem Colle la cle Riot copiee (Ctrl+C sur developer.riotgames.com) dans tous les fichiers de cle : site en ligne, preprod, app.
rem Les serveurs relisent la cle a chaque appel : aucun redemarrage. Riot met environ 1 minute a activer une nouvelle cle.
powershell -NoProfile -Command "$k = (Get-Clipboard).Trim(); if ($k -notmatch '^RGAPI-[0-9a-fA-F-]{36}$') { Write-Host 'Le presse-papiers ne contient pas une cle Riot (RGAPI-...). Copie-la puis relance.'; exit }; $n = 0; foreach ($f in 'donnees\riotkey.txt','donnees\riotkey-atmapp.txt','_preview\donnees\riotkey.txt','_preview\donnees\riotkey-atmapp.txt') { if ($f -eq 'donnees\riotkey.txt' -or (Test-Path $f)) { [IO.File]::WriteAllText((Join-Path (Get-Location) $f), $k); $n++ } }; Write-Host \"Cle enregistree dans $n fichiers. Active d'ici 1 minute.\""
timeout /t 5 >nul
