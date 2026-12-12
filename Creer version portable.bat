@echo off
rem Cree ATMapp-portable.zip a donner a un ami : l appli seule, sans ta cle Riot ni tes donnees perso.
cd /d "%~dp0"
set "EXE=src-tauri\target\release\atm-app.exe"
if not exist "%EXE%" ( echo Lance d abord ATMapp.bat pour compiler. & pause & exit /b 1 )
set "P=%TEMP%\ATMapp-portable"
if exist "%P%" rmdir /s /q "%P%"
mkdir "%P%\donnees"
copy /y "%EXE%" "%P%\ATMapp.exe" >nul
xcopy /e /i /q /y "site\web" "%P%\web" >nul
rem les donnees deja telechargees (parties, images, equipes pros, tierlist) : sans ta cle ni tes reglages
robocopy "site\cache" "%P%\cache" /E /XD _ancienne-cle /NFL /NDL /NJH /NJS /NP >nul
for %%F in (stats.json augments-base.json augments2.json riot-cache.json) do if exist "donnees\%%F" copy /y "donnees\%%F" "%P%\donnees\" >nul
> "%P%\Lancer ATMapp.bat" echo @start "" "%%~dp0ATMapp.exe"
> "%P%\LISEZ-MOI.txt" echo Double-clique "Lancer ATMapp.bat". Overlays en jeu, minuteurs, ecart d or par voie, builds, tierlist et les donnees deja collectees marchent sans cle Riot.
if exist "ATMapp-portable.zip" del "ATMapp-portable.zip"
powershell -NoProfile -Command "Compress-Archive -Path '%P%\*' -DestinationPath '%~dp0ATMapp-portable.zip'"
echo.
echo ATMapp-portable.zip est pret dans le dossier ATM App : envoie-le a ton ami.
pause
