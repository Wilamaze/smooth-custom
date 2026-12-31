@echo off
title Gumdrop
set "NEW=%~dp0App files\smooth.exe"
if not exist "%NEW%" goto extract
rem Not from this folder, or it could not be deleted while Gumdrop runs.
cd /d "%SystemRoot%"
echo Installing or updating Gumdrop. Your settings are kept.
start /wait "" "%NEW%" --quit
start /wait "" "%NEW%" --install
if errorlevel 1 goto failed
echo.
echo Done. Gumdrop is running, and it is in your Start menu.
echo You can delete this folder now.
ping -n 6 127.0.0.1 >nul
exit /b 0
:extract
echo Please extract the whole zip first: right-click it and choose Extract All.
echo Then open the new folder and run this file again.
pause
exit /b 1
:failed
echo.
echo That did not work. Close Gumdrop, or restart the PC, and run this file again.
pause
exit /b 1
