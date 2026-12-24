@echo off
rem Cree ATMapp-portable.zip pour les joueurs : l appli seule (un exe), sans cle Riot, sans donnees, sans chemin de ce PC.
rem Stats, profils et classements viennent du serveur ATMapp (https://atmapp.lol). Reglages et cache du joueur :
rem %APPDATA%\ATM App (cree au premier lancement ; rien n est ecrit a cote de l exe).
rem Usage : "Creer version portable.bat" [dossier de sortie] [auto]
setlocal
cd /d "%~dp0"
set "OUTDIR=%~1"
if "%OUTDIR%"=="" set "OUTDIR=%~dp0"
set "CARGO_TARGET_DIR=%~dp0src-tauri\target-dist"
rem sans Collector ni lecture de cle (--no-default-features) ; chemins du PC retires de l exe (messages internes de Rust) ; le fichier PDB n est cite que par son nom
set "RUSTFLAGS=--remap-path-prefix=%USERPROFILE%=~ --remap-path-prefix=%~dp0=atm\ -C link-arg=/PDBALTPATH:%%_PDB%%"
pushd src-tauri
cargo build --release --no-default-features
set "ERR=%errorlevel%"
popd
if not "%ERR%"=="0" ( echo ECHEC de la compilation. & goto fin )
set "EXE=%CARGO_TARGET_DIR%\release\atm-app.exe"
set "P=%TEMP%\ATMapp-portable"
if exist "%P%" rmdir /s /q "%P%"
mkdir "%P%"
copy /y "%EXE%" "%P%\ATMapp.exe" >nul
> "%P%\LISEZ-MOI.txt" (
  echo ATMapp - overlay League of Legends
  echo.
  echo Double-clique ATMapp.exe. L overlay s affiche en partie ; Ctrl+X le masque, Ctrl+P le deplace.
  echo Tes reglages sont dans %%APPDATA%%\ATM App. Les stats viennent du serveur ATMapp ^(atmapp.lol^).
  echo Windows 10/11 avec WebView2 ^(deja installe sur Windows 11^).
  echo.
  echo Double-click ATMapp.exe. The overlay shows in game; Ctrl+X hides it, Ctrl+P moves it.
  echo Your settings live in %%APPDATA%%\ATM App. Stats come from the ATMapp server ^(atmapp.lol^).
  echo Windows 10/11 with WebView2 ^(already installed on Windows 11^).
)
rem controle : aucune cle, aucun chemin de ce PC dans ce qui part
powershell -NoProfile -Command "$bad=0; foreach($f in Get-ChildItem '%P%' -File){ $b=[IO.File]::ReadAllBytes($f.FullName); $a=[Text.Encoding]::GetEncoding(28591).GetString($b); $u=[Text.Encoding]::Unicode.GetString($b); foreach($s in 'RGAPI','riotkey',$env:USERPROFILE,'Desktop\PROJECTS'){ if($a.IndexOf($s,[StringComparison]::OrdinalIgnoreCase) -ge 0 -or $u.IndexOf($s,[StringComparison]::OrdinalIgnoreCase) -ge 0){ Write-Host ('INTERDIT : ' + $s + ' dans ' + $f.Name); $bad=1 } } }; exit $bad"
if errorlevel 1 ( echo Zip NON cree : retire d abord ces chaines. & set "ERR=1" & goto fin )
if exist "%OUTDIR%\ATMapp-portable.zip" del "%OUTDIR%\ATMapp-portable.zip"
powershell -NoProfile -Command "Compress-Archive -Path '%P%\*' -DestinationPath '%OUTDIR%\ATMapp-portable.zip'"
echo.
echo ATMapp-portable.zip est pret dans %OUTDIR%
:fin
if /i not "%~2"=="auto" pause
exit /b %ERR%
