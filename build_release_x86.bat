@echo off
if not "%~2"=="" (
    echo Usage: %~nx0 [clean^|build^|rebuild]
    exit /b 1
)
call "%~dp0build_all.bat" "%~1" Release x86
exit /b %errorlevel%
