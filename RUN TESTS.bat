@echo off
REM Double-click to run OpenStage Access's automated tests.

setlocal
cd /d "%~dp0"
if not exist "%~dp0app\node_modules" ( pushd app & call npm ci & popd )

pushd app
call npm run build
call npm test
set APP=%errorlevel%
call npx tsc --noEmit
set TYPES=%errorlevel%
popd
call node --test tools\build-installer.test.mjs
set TOOLS=%errorlevel%
set CORE=0
where cargo >nul 2>nul
if not errorlevel 1 (
  pushd core
  cargo test --locked
  if errorlevel 1 set CORE=1
  popd
) else (
  echo Rust is not installed, so the tests of the checks, repairs and reports were not run.
  set CORE=1
)

echo.
if "%APP%%TYPES%%CORE%%TOOLS%"=="0000" (echo All tests passed.) else (echo Some tests failed. Scroll up to see which.)
pause
