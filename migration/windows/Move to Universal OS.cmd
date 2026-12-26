@echo off
rem Opens the window "Move to Universal OS". Double-click this file in Windows 10 or 11.
rem Nothing is installed. Nothing is written before you press the button at the end.
title Move to Universal OS
if not exist "%~dp0Move-Window.ps1" (
    echo This file needs the files next to it. Unpack the whole folder first, then open it again.
    pause
    exit /b 1
)
start "" "%SystemRoot%\System32\WindowsPowerShell\v1.0\powershell.exe" -NoLogo -NoProfile -STA -WindowStyle Hidden -ExecutionPolicy Bypass -File "%~dp0Move-Window.ps1"
