@echo off
setlocal
cd /d "%~dp0"
set "PF86=%ProgramFiles(x86)%"
set "VSWHERE=%PF86%\Microsoft Visual Studio\Installer\vswhere.exe"
set "VCVARS="
if defined VCVARS_ENV if exist "%VCVARS_ENV%" set "VCVARS=%VCVARS_ENV%"
if defined VCVARS goto :have_vcvars
if exist "%VSWHERE%" (
  for /f "usebackq tokens=*" %%i in (`"%VSWHERE%" -latest -products * -requires Microsoft.VisualStudio.Component.VC.Tools.x86.x64 -property installationPath`) do (
    if exist "%%i\VC\Auxiliary\Build\vcvars64.bat" set "VCVARS=%%i\VC\Auxiliary\Build\vcvars64.bat"
  )
)
if not defined VCVARS if defined VCINSTALLDIR if exist "%VCINSTALLDIR%Auxiliary\Build\vcvars64.bat" set "VCVARS=%VCINSTALLDIR%Auxiliary\Build\vcvars64.bat"
if defined VCVARS goto :have_vcvars
for %%p in (
  "%ProgramFiles%\Microsoft Visual Studio\2022\Enterprise\VC\Auxiliary\Build\vcvars64.bat"
  "%ProgramFiles%\Microsoft Visual Studio\2022\Professional\VC\Auxiliary\Build\vcvars64.bat"
  "%ProgramFiles%\Microsoft Visual Studio\2022\Community\VC\Auxiliary\Build\vcvars64.bat"
  "%ProgramFiles%\Microsoft Visual Studio\2022\BuildTools\VC\Auxiliary\Build\vcvars64.bat"
  "%PF86%\Microsoft Visual Studio\2022\BuildTools\VC\Auxiliary\Build\vcvars64.bat"
  "%PF86%\Microsoft Visual Studio\2022\Community\VC\Auxiliary\Build\vcvars64.bat"
  "%PF86%\Microsoft Visual Studio\2019\BuildTools\VC\Auxiliary\Build\vcvars64.bat"
  "%PF86%\Microsoft Visual Studio\2019\Community\VC\Auxiliary\Build\vcvars64.bat"
  "%PF86%\Microsoft Visual Studio\2019\Professional\VC\Auxiliary\Build\vcvars64.bat"
) do if not defined VCVARS if exist "%%~p" set "VCVARS=%%~p"
:have_vcvars
if not defined VCVARS (
  echo [ft_taskbar] vcvars64.bat not found. Install Visual Studio Build Tools with the C++ workload or set VCVARS_ENV.
  exit /b 1
)
call "%VCVARS%" >/dev/null
if not defined WindowsSdkDir if exist "%PF86%\Windows Kits\10" set "WindowsSdkDir=%PF86%\Windows Kits\10"
set "SDKINC="
if defined WindowsSdkDir (
  for /f "delims=" %%d in ('dir /b /ad /o-n "%WindowsSdkDir%\Include" 2^>nul') do (
    if not defined SDKINC if exist "%WindowsSdkDir%\Include\%%d\cppwinrt\winrt\base.h" set "SDKINC=%WindowsSdkDir%\Include\%%d\winrt;%WindowsSdkDir%\Include\%%d\cppwinrt"
  )
)
if defined SDKINC set "INCLUDE=%INCLUDE%;%SDKINC%"
cl /nologo /std:c++20 /EHsc /O2 /MT /LD /DUNICODE /D_UNICODE /utf-8 ft_taskbar.cpp /Fe:"%~dp0..\ft_taskbar.dll" /link /NOLOGO /DEF:"%~dp0ft_taskbar.def" /OUT:"%~dp0..\ft_taskbar.dll"
