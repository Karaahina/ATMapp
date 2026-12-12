' Collector : lance la collecte sans aucune fenetre (seulement l icone pres de l horloge).
Option Explicit
Dim sh, fs, dir, src
Set sh = CreateObject("WScript.Shell")
Set fs = CreateObject("Scripting.FileSystemObject")
dir = fs.GetParentFolderName(WScript.ScriptFullName)
src = dir & "\src-tauri\target\release\atm-app.exe"
If Not fs.FileExists(src) Then
  MsgBox "ATMapp n'est pas encore compile : lance d'abord ATMapp.bat.", vbExclamation, "Collector"
  WScript.Quit 1
End If
sh.CurrentDirectory = dir
sh.Run "cmd /c """ & dir & "\Collector.bat"" silencieux", 0, False
