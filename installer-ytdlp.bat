@echo off
rem Installe yt-dlp (gratuit) : ATMapp s en sert pour LISTER les videos des chaines YouTube choisies
rem (donnees\chaines-youtube.txt), sans rien telecharger.
winget install --id yt-dlp.yt-dlp -e --accept-source-agreements --accept-package-agreements
echo.
echo Termine. Relance ATMapp (ATMapp.bat) : les videos apparaissent dans Regarder et sur la page de chaque champion.
pause
