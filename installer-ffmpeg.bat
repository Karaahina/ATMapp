@echo off
rem Installe FFmpeg (gratuit) avec winget : ATM App s'en sert pour enregistrer tes parties.
winget install --id Gyan.FFmpeg -e --accept-source-agreements --accept-package-agreements
echo.
echo Termine. Relance ATM App (ATMapp.bat) pour activer l'enregistrement.
pause
