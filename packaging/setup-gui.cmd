@echo off
setlocal
set "base=%~dp0"
set "prefix=%LOCALAPPDATA%\Tick"
if not "%~1"=="" set "prefix=%~1"
"%base%tick-setup-gui.exe" "%base%payload" "%base%setup.gld" "%prefix%" --worker "%base%tick-setup.exe"
exit /b %ERRORLEVEL%
