@echo off
setlocal
set "root=%~dp0"
set "action=%~1"
if not defined action set "action=build"
if /i not "%action%"=="clean" if /i not "%action%"=="build" if /i not "%action%"=="rebuild" (
    echo Usage: %~nx0 [clean^|build^|rebuild]
    exit /b 1
)

set "cmake_exe="
where cmake >nul 2>&1
if not errorlevel 1 set "cmake_exe=cmake"
if not defined cmake_exe if exist "%LOCALAPPDATA%\Microsoft\WinGet\Links\cmake.exe" set "cmake_exe=%LOCALAPPDATA%\Microsoft\WinGet\Links\cmake.exe"
if not defined cmake_exe (
    for /d %%D in ("%LOCALAPPDATA%\Microsoft\WinGet\Packages\Kitware.CMake_*") do (
        for /d %%V in ("%%D\cmake-*-windows-*") do (
            if exist "%%V\bin\cmake.exe" set "cmake_exe=%%V\bin\cmake.exe"
        )
    )
)
if not defined cmake_exe if exist "%ProgramFiles%\CMake\bin\cmake.exe" set "cmake_exe=%ProgramFiles%\CMake\bin\cmake.exe"
if not defined cmake_exe if exist "%LOCALAPPDATA%\Programs\CMake\bin\cmake.exe" set "cmake_exe=%LOCALAPPDATA%\Programs\CMake\bin\cmake.exe"
if not defined cmake_exe if exist "%ProgramFiles(x86)%\Microsoft Visual Studio\Installer\vswhere.exe" (
    for /f "usebackq delims=" %%I in (`call "%ProgramFiles(x86)%\Microsoft Visual Studio\Installer\vswhere.exe" -latest -products * -version "[17.0,18.0)" -property installationPath`) do (
        if exist "%%I\Common7\IDE\CommonExtensions\Microsoft\CMake\CMake\bin\cmake.exe" set "cmake_exe=%%I\Common7\IDE\CommonExtensions\Microsoft\CMake\CMake\bin\cmake.exe"
    )
)
if not defined cmake_exe (
    echo CMake 3.20 or newer was not found. Install it with:
    echo   winget install --id Kitware.CMake --exact --source winget
    exit /b 1
)

if not "%~2"=="" (
    if not "%~4"=="" exit /b 1
    if /i not "%~2"=="Debug" if /i not "%~2"=="Release" exit /b 1
    if /i not "%~3"=="x86" if /i not "%~3"=="x64" exit /b 1
    call :configuration "%~2" "%~3"
    if errorlevel 1 exit /b 1
    exit /b 0
)
if not "%~3"=="" exit /b 1

call :configuration Debug x86
if errorlevel 1 exit /b 1
call :configuration Release x86
if errorlevel 1 exit /b 1
call :configuration Debug x64
if errorlevel 1 exit /b 1
call :configuration Release x64
exit /b %errorlevel%

:configuration
set "config=%~1"
set "arch=%~2"
set "build_dir=%root%out\build\%config%-%arch%"
set "platform=Win32"
if /i "%arch%"=="x64" set "platform=x64"
echo === %action% %config% %arch% ===

if /i "%action%"=="clean" goto clean
if /i "%action%"=="rebuild" (
    call :clean
    if errorlevel 1 exit /b 1
)
"%cmake_exe%" -S "%root%." -B "%build_dir%" -G "Visual Studio 17 2022" -A "%platform%"
if errorlevel 1 exit /b 1
"%cmake_exe%" --build "%build_dir%" --config "%config%"
exit /b %errorlevel%

:clean
if exist "%build_dir%\CMakeCache.txt" (
    "%cmake_exe%" --build "%build_dir%" --config "%config%" --target clean
    if errorlevel 1 exit /b 1
)
if exist "%build_dir%\rust" (
    cargo clean --manifest-path "%root%Cargo.toml" --target-dir "%build_dir%\rust"
    if errorlevel 1 exit /b 1
)
if exist "%build_dir%\%config%\cpprustser_lib.dll" (
    del "%build_dir%\%config%\cpprustser_lib.dll"
    if errorlevel 1 exit /b 1
)
exit /b 0
