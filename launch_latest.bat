@echo off
rem ==========================================================================
rem  TokenTally: build the newest UN-PACKAGED build from source and run it.
rem  Always rebuilds native\target\release from the current working tree, so the
rem  launched exe matches the source you just edited. dist\ is not used.
rem
rem  Usage (double click or from a terminal):
rem    launch_latest.bat
rem    launch_latest.bat --compact --port 8899
rem    launch_latest.bat --check        (build + self test, do not open the UI)
rem
rem  Why the old version "hung at 122/123":
rem    It ran `cargo build` BEFORE closing the running instance. On Windows a
rem    running exe cannot be overwritten, so the link step failed with
rem    "failed to remove file ... (os error 5)". When the script is started by
rem    double click, the window closes right after that, which looks exactly
rem    like the build freezing on the last unit. The instance is now stopped
rem    first, so the exe is free before the linker writes it.
rem
rem  Notes:
rem    * The Rust windows-gnu target needs MinGW binutils (dlltool / windres /
rem      ld). This script probes PATH and a few common install locations.
rem    * If the Rust sysroot lives under a path with non-ASCII characters,
rem      GNU ld cannot open it (it decodes the path as ANSI). We pass the 8.3
rem      short path via --sysroot so the linker never sees the wide path.
rem ==========================================================================
setlocal EnableExtensions EnableDelayedExpansion
cd /d "%~dp0"

rem rustc prints UTF-8; without this the sysroot path is captured as ANSI and
rem Chinese/wide characters turn into garbage before we can shorten it.
for /f "tokens=2 delims=:" %%C in ('chcp') do set "OLDCP=%%C"
set "OLDCP=%OLDCP: =%"
chcp 65001>nul

rem ---- 0. arguments ---------------------------------------------------------
rem `--check` is consumed here so it is never forwarded to the exe.
set "CHECK_ONLY="
set "ARGS=%*"
if /i "%~1"=="--check" (
  set "CHECK_ONLY=1"
  for /f "tokens=1,*" %%A in ("%*") do set "ARGS=%%B"
)

rem ---- 1. locate cargo ------------------------------------------------------
set "CARGO="
for /f "delims=" %%I in ('where cargo 2^>nul') do if not defined CARGO set "CARGO=%%~fI"
if not defined CARGO if exist "%USERPROFILE%\.cargo\bin\cargo.exe" set "CARGO=%USERPROFILE%\.cargo\bin\cargo.exe"
if not defined CARGO if exist "%CARGO_HOME%\bin\cargo.exe" set "CARGO=%CARGO_HOME%\bin\cargo.exe"
if not defined CARGO if exist "D:\CODEX\cargo\bin\cargo.exe" set "CARGO=D:\CODEX\cargo\bin\cargo.exe"
if not defined CARGO (
  echo [TokenTally] cargo not found; install the Rust GNU toolchain first.
  goto :bail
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

rem ---- 4. sanity checks ----------------------------------------------------
if not exist "native\Cargo.toml" (
  echo [TokenTally] native\Cargo.toml not found; run this script from the repo root.
  goto :bail
)
if not defined MINGW (
  echo [TokenTally] warning: dlltool not found; the GNU linker may fail to link.
)
if not defined SYSROOT (
  echo [TokenTally] warning: rustc --print sysroot returned nothing.
) else if /I "%SYSROOT_SHORT%"=="%SYSROOT%" (
  echo [TokenTally] warning: no 8.3 short path for the sysroot.
  echo               If the link step fails with "-lmingw32 not found", enable
  echo               8.3 names on this volume or link the toolchain elsewhere.
)

rem ---- 5. free the exe BEFORE building -------------------------------------
rem A running tokentally.exe is locked by Windows: the linker cannot rewrite
rem it. This is the step that used to run after the build, which made every
rem second launch fail at the very last compile unit.
call :stop_instance

rem ---- 6. build -------------------------------------------------------------
echo [TokenTally] building current source (native\target\release)...
echo              first build takes minutes; if the cargo progress bar stops
echo              on the last unit it is linking, not frozen.
set "T0=%TIME%"
pushd native
"%CARGO%" build --release --offline --locked
set "BUILD_RC=%ERRORLEVEL%"
popd

if not "%BUILD_RC%"=="0" (
  rem One retry: a lingering process or antivirus lock can hold the exe for a
  rem moment after taskkill returns.
  echo [TokenTally] build failed ^(rc=%BUILD_RC%^); closing instances and retrying once...
  call :stop_instance
  pushd native
  "%CARGO%" build --release --offline --locked
  set "BUILD_RC=%ERRORLEVEL%"
  popd
)

if not "%BUILD_RC%"=="0" (
  echo.
  echo [TokenTally] build failed; nothing was launched.
  echo   cargo   : %CARGO%
  echo   sysroot : %SYSROOT%
  echo   mingw   : %MINGW%
  echo   hint    : if the error is "failed to remove file ... os error 5",
  echo             another tokentally.exe is still holding the exe.
  goto :bail_rc
)
echo [TokenTally] build ok, started at %T0%

set "EXE=%~dp0native\target\release\tokentally.exe"
if not exist "%EXE%" (
  echo [TokenTally] executable missing: %EXE%
  goto :bail
)

rem ---- 7. self test / launch ------------------------------------------------
if defined CHECK_ONLY (
  echo [TokenTally] --check: running self test, the UI is not started.
  "%EXE%" --version
  "%EXE%" --selftest
  if errorlevel 1 (
    echo [TokenTally] self test FAILED.
    goto :bail_rc
  )
  echo [TokenTally] self test ok.
  if defined OLDCP chcp %OLDCP%>nul 2>&1
  exit /b 0
)

echo [TokenTally] launching: %EXE% %ARGS%
start "" /D "%~dp0native\target\release" "%EXE%" %ARGS%
if defined OLDCP chcp %OLDCP%>nul 2>&1
exit /b 0

rem ---- helpers --------------------------------------------------------------

:stop_instance
%SystemRoot%\System32\tasklist.exe /FI "IMAGENAME eq tokentally.exe" 2>nul | %SystemRoot%\System32\find.exe /i "tokentally.exe" >nul
if errorlevel 1 exit /b 0
echo [TokenTally] closing the running instance so the exe can be replaced...
%SystemRoot%\System32\taskkill.exe /F /IM tokentally.exe >nul 2>&1
set /a "WAIT=0"
:wait_instance
%SystemRoot%\System32\tasklist.exe /FI "IMAGENAME eq tokentally.exe" 2>nul | %SystemRoot%\System32\find.exe /i "tokentally.exe" >nul
if errorlevel 1 exit /b 0
set /a "WAIT+=1"
if !WAIT! GEQ 10 (
  echo [TokenTally] warning: tokentally.exe did not exit after 10s.
  exit /b 1
)
rem `timeout` refuses to run without a console; ping is the portable sleep.
%SystemRoot%\System32\timeout.exe /t 1 >nul 2>&1 || %SystemRoot%\System32\ping.exe -n 2 127.0.0.1 >nul 2>&1
goto :wait_instance

rem Failure path: keep the window open when the script was double clicked,
rem otherwise the error scrolls away and the launch looks like a freeze.
:bail_rc
if not "%TOKENTALLY_NO_PAUSE%"=="1" (
  echo.
  echo Press any key to close this window...
  pause >nul
)
if defined OLDCP chcp %OLDCP%>nul 2>&1
exit /b 1

:bail
if not "%TOKENTALLY_NO_PAUSE%"=="1" (
  echo.
  echo Press any key to close this window...
  pause >nul
)
if defined OLDCP chcp %OLDCP%>nul 2>&1
exit /b 1
