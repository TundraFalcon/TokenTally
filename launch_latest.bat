@echo off
rem ==========================================================================
rem  TokenTally: launch the newest UN-PACKAGED build from source.
rem  Always builds native\target\release from the current working tree, so the
rem  launched exe is the latest source state. The packaged dist\ build is not used.
rem
rem  Usage (double click or from a terminal):
rem    launch_latest.bat
rem    launch_latest.bat --compact --port 8899
rem    launch_latest.bat --check
rem ==========================================================================
setlocal EnableExtensions
cd /d "%~dp0"

rem Both the Rust toolchain and the MSYS2 binutils directory (needed by the
rem GNU target for dlltool / windres) must be visible to the build.
set "PATH=%USERPROFILE%\.cargo\bin;%LOCALAPPDATA%\Temp\binutils\mingw64\bin;%PATH%"

where cargo >nul 2>&1
if errorlevel 1 (
  echo [TokenTally] cargo not found; install the Rust GNU toolchain first.
  exit /b 1
)

echo [TokenTally] stopping any previous instance...
taskkill /F /IM tokentally.exe >nul 2>&1

echo [TokenTally] building current source (native\target\release)...
pushd native
cargo build --release
set "BUILD_RC=%ERRORLEVEL%"
popd
if not "%BUILD_RC%"=="0" (
  echo [TokenTally] build failed; nothing was launched.
  exit /b %BUILD_RC%
)

set "EXE=%~dp0native\target\release\tokentally.exe"
if not exist "%EXE%" (
  echo [TokenTally] executable missing: %EXE%
  exit /b 1
)

echo [TokenTally] launching: %EXE% %*
start "" "%EXE%" %*
exit /b 0
