@echo off
rem Collector : collecte de parties pour ATMapp (programme a part, sans fenetre, icone pres de l horloge).
rem Pour le lancer sans aucune fenetre : double-clic sur Collector.vbs
cd /d "%~dp0"
set "SRC=%~dp0src-tauri\target\release\atm-app.exe"
if not exist "%SRC%" (
  echo ATMapp n est pas encore compile : lance d abord ATMapp.bat.
  if /i not "%~1"=="silencieux" pause
  exit /b 1
)
rem ferme proprement le Collector deja lance (il enregistre ses donnees avant de partir)
if exist "donnees\collector.pid" (
  >"donnees\collector.pid" echo stop
  timeout /t 3 /nobreak >nul
)
taskkill /im Collector.exe /f 1>NUL 2>NUL
if not exist "collector" mkdir "collector"
copy /y "%SRC%" "collector\Collector.exe" >nul
start "" "collector\Collector.exe" --collector
if /i "%~1"=="silencieux" exit /b 0
echo Collector lance : son icone est pres de l horloge.
timeout /t 3 >nul
