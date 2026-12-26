@echo off
chcp 65001 >nul
title DigiLegacy
powershell.exe -NoProfile -ExecutionPolicy Bypass -File "%~dp0Start-DigiLegacy.ps1"
if errorlevel 1 (
  echo.
  echo 启动失败。请把上面的提示发给维护者，或查看 %LOCALAPPDATA%\DigiLegacy\logs\server.err.log
  pause
)
