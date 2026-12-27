@echo off
title Smooth
set "APP=%LOCALAPPDATA%\Programs\Smooth\smooth.exe"
if not exist "%APP%" set "APP=%~dp0smooth.exe"
echo Closing Smooth and bringing the Windows taskbar back.
start /wait "" "%APP%" --quit
start /wait "" "%APP%" --restore
