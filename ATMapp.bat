@echo off
rem ATM App : ferme la version ouverte, la met a jour si le code a change, puis la lance.
cd /d "%~dp0"
set "EXE=%~dp0src-tauri\target\release\atm-app.exe"
taskkill /im atm-app.exe /f 1>NUL 2>NUL
where cargo >nul 2>nul
if errorlevel 1 goto run
echo Mise a jour d ATM App... ne ferme pas cette fenetre.
echo debut %date% %time% > build-log.txt
pushd src-tauri
cargo build --release >> ..\build-log.txt 2>&1
set "ERR=%errorlevel%"
popd
echo code %ERR% >> build-log.txt
echo fin %date% %time% >> build-log.txt
if "%ERR%"=="0" goto ok
copy /y build-log.txt donnees\erreur-compilation.txt >nul
echo ECHEC de la mise a jour : details dans build-log.txt. La version precedente se lance.
timeout /t 6 >nul
goto run
:ok
type nul > donnees\erreur-compilation.txt
:run
if exist "%EXE%" goto start
echo ATM App n est pas encore compile : installe Rust (winget install Rustlang.Rustup) puis relance ATMapp.bat.
pause
exit /b 1
:start
start "" "%EXE%" %*
