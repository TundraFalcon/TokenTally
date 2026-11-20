@echo off
chcp 65001 >nul
cd /d "%~dp0"
echo 正在扫描 Codex 与 WorkBuddy 日志...
python generate.py
if errorlevel 1 (
  echo.
  echo 生成失败，请检查上面报错信息。
  pause
  exit /b 1
)
echo.
echo 正在打开面板...
start "" "usage-by-model.html"
timeout /t 2 >nul
