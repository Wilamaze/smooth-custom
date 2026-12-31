@echo off
title Gumdrop
set "APP=%LOCALAPPDATA%\Programs\Smooth\smooth.exe"
if not exist "%APP%" set "APP=%~dp0smooth.exe"
echo Closing Gumdrop and bringing the Windows taskbar back.
start /wait "" "%APP%" --quit
start /wait "" "%APP%" --restore
