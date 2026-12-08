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
rem
rem  Notes:
rem    * The Rust windows-gnu target needs MinGW binutils (dlltool / windres /
rem      ld). This script probes PATH and a few common install locations.
rem    * If the Rust sysroot lives under a path with non-ASCII characters,
rem      GNU ld cannot open it (it decodes the path as ANSI). We pass the 8.3
rem      short path via --sysroot so the linker never sees the wide path.
rem ==========================================================================
setlocal EnableExtensions
cd /d "%~dp0"

rem rustc prints UTF-8; without this the sysroot path is captured as ANSI and
rem Chinese/wide characters turn into garbage before we can shorten it.
for /f "tokens=2 delims=:" %%C in ('chcp') do set "OLDCP=%%C"
set "OLDCP=%OLDCP: =%"
chcp 65001>nul

rem ---- 1. locate cargo ------------------------------------------------------
set "CARGO="
for /f "delims=" %%I in ('where cargo 2^>nul') do if not defined CARGO set "CARGO=%%~fI"
if not defined CARGO if exist "%USERPROFILE%\.cargo\bin\cargo.exe" set "CARGO=%USERPROFILE%\.cargo\bin\cargo.exe"
if not defined CARGO if exist "%CARGO_HOME%\bin\cargo.exe" set "CARGO=%CARGO_HOME%\bin\cargo.exe"
if not defined CARGO if exist "D:\CODEX\cargo\bin\cargo.exe" set "CARGO=D:\CODEX\cargo\bin\cargo.exe"
if not defined CARGO (
  echo [TokenTally] cargo not found; install the Rust GNU toolchain first.
  if defined OLDCP chcp %OLDCP%>nul 2>&1
  exit /b 1
)
for %%I in ("%CARGO%") do set "CARGODIR=%%~dpI"
set "PATH=%CARGODIR%;%PATH%"

rem ---- 2. locate MinGW binutils --------------------------------------------
set "MINGW="
for /f "delims=" %%I in ('where dlltool 2^>nul') do if not defined MINGW set "MINGW=%%~dpI"
if not defined MINGW (
  for %%D in (
    "%LOCALAPPDATA%\Temp\binutils\mingw64\bin"
    "%LOCALAPPDATA%\TokenTally\binutils\bin"
    "C:\msys64\mingw64\bin"
    "%ProgramFiles%\mingw64\bin"
  ) do if not defined MINGW if exist "%%~D\dlltool.exe" set "MINGW=%%~D"
)
if not defined MINGW (
  rem Wildcard keeps this batch file ASCII-only even if the install path is not.
  for /f "delims=" %%D in ('dir /b /ad "D:\AI_Tools\03_*" 2^>nul') do (
    if not defined MINGW if exist "D:\AI_Tools\%%D\C_C++\mingw64\mingw64\bin\dlltool.exe" (
      set "MINGW=D:\AI_Tools\%%D\C_C++\mingw64\mingw64\bin"
    )
  )
)
if defined MINGW set "PATH=%MINGW%;%PATH%"

rem ---- 3. short sysroot for the GNU linker ---------------------------------
set "SYSROOT="
for /f "delims=" %%I in ('rustc --print sysroot 2^>nul') do set "SYSROOT=%%I"
if not defined SYSROOT goto :after_sysroot
rem Keep the shortening on its own lines: inside an IF (...) block the
rem percent-expansion would happen before the value is assigned.
for %%I in ("%SYSROOT%") do set "SYSROOT_SHORT=%%~sI"
if /I not "%SYSROOT_SHORT%"=="%SYSROOT%" set "RUSTFLAGS=--sysroot=%SYSROOT_SHORT% %RUSTFLAGS%"
:after_sysroot

rem ---- 4. build -------------------------------------------------------------
if not exist "native\Cargo.toml" (
  echo [TokenTally] native\Cargo.toml not found; run this script from the repo root.
  if defined OLDCP chcp %OLDCP%>nul 2>&1
  exit /b 1
)
echo [TokenTally] building current source (native\target\release)...
pushd native
"%CARGO%" build --release
set "BUILD_RC=%ERRORLEVEL%"
popd
if not "%BUILD_RC%"=="0" (
  echo [TokenTally] build failed; nothing was launched.
  echo   sysroot : %SYSROOT%
  echo   mingw   : %MINGW%
  if defined OLDCP chcp %OLDCP%>nul 2>&1
  exit /b %BUILD_RC%
)

set "EXE=%~dp0native\target\release\tokentally.exe"
if not exist "%EXE%" (
  echo [TokenTally] executable missing: %EXE%
  if defined OLDCP chcp %OLDCP%>nul 2>&1
  exit /b 1
)

rem ---- 5. replace the running instance and launch --------------------------
echo [TokenTally] stopping any previous instance...
taskkill /F /IM tokentally.exe >nul 2>&1

echo [TokenTally] launching: %EXE% %*
start "" /D "%~dp0native\target\release" "%EXE%" %*
if defined OLDCP chcp %OLDCP%>nul 2>&1
exit /b 0
