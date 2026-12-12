@echo off
cd /d "%~dp0donnees"
rem Colle la cle Riot copiee (Ctrl+C sur developer.riotgames.com) dans donnees\riotkey.txt
powershell -NoProfile -Command "$k = (Get-Clipboard).Trim(); if ($k -match '^RGAPI-[0-9a-fA-F-]{36}$') { [IO.File]::WriteAllText('riotkey.txt', $k); Write-Host 'Cle enregistree. ATM App la prend en compte tout seul.' } else { Write-Host 'Le presse-papiers ne contient pas une cle Riot (RGAPI-...). Copie-la puis relance.' }"
timeout /t 4 >nul
