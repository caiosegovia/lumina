@echo off
powershell.exe -NoProfile -ExecutionPolicy Bypass -WindowStyle Hidden -File "%~dp0Iniciar-teste.ps1"
if errorlevel 1 pause
