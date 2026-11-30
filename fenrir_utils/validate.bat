@echo off
setlocal
cd /d "%~dp0"

for /f %%t in ('powershell -NoProfile -Command "Get-Date -Format yyyyMMdd_HHmmss"') do set RUN_ID=%%t
for %%d in ("%~dp0.") do set PROJECT=%%~nxd
set REPORTS=%TEMP%\fenrir_validate\%PROJECT%
set RESULTS=%REPORTS%\validate_%RUN_ID%
set SCRIPT=%~f0
set PACKAGES=-p fenrir_utils
set FEATURES=--all-features
set "DEPENDENCIES_IN_DEBUG=--config profile.dev.package.'*'.opt-level=0"
set STEPS=12
set STEP_NUMBER=0
set FAILED=0

mkdir "%RESULTS%" || exit /b 1

set STEP=format
set "COMMAND=cargo fmt %PACKAGES% --check"
call :run_step

set STEP=markdown lint
set "COMMAND=rumdl check .."
call :run_step

set STEP=spelling of the README
set "COMMAND=typos --locale en-us ..\README.md"
call :run_step

set STEP=spelling of the code
set "COMMAND=typos --locale en-us ."
call :run_step

set STEP=secrets in git history
set "COMMAND=gitleaks git .. --no-banner --redact"
call :run_step

set STEP=secrets in the files
set "COMMAND=gitleaks dir . --no-banner --redact"
call :run_step

set STEP=unused dependencies
set "COMMAND=cargo machete"
call :run_step

set STEP=semver of the API
set "COMMAND=cargo semver-checks %PACKAGES% --baseline-rev fenrir_utils-v0.1.0"
call :run_step

set STEP=clippy
set "COMMAND=cargo clippy %PACKAGES% %DEPENDENCIES_IN_DEBUG% --all-targets %FEATURES% -- -D warnings"
call :run_step

set STEP=unit and scene tests
set "COMMAND=cargo test %PACKAGES% %DEPENDENCIES_IN_DEBUG% --lib %FEATURES% -- --skip render_"
call :run_step

set STEP=integration tests
set "COMMAND=cargo test %PACKAGES% %DEPENDENCIES_IN_DEBUG% --lib %FEATURES% -- render_ --test-threads=1"
call :run_step

set STEP=doc tests
set "COMMAND=cargo test %PACKAGES% %DEPENDENCIES_IN_DEBUG% --doc %FEATURES%"
call :run_step

:finish
set ACTION=summary
call :run_the_powershell_part

for /f "skip=4 delims=" %%d in ('dir /b /ad /o-n "%REPORTS%\validate_*"') do rmdir /s /q "%REPORTS%\%%d"

echo.
echo ==========================================
if %FAILED%==0 (echo  100%% done, all steps passed) else (echo  100%% done, a step FAILED)
echo  logs: %RESULTS%
echo ==========================================
if %FAILED%==0 goto :end_of_run
echo(%cmdcmdline%| findstr /i /c:"/c \"\"" >nul && pause
:end_of_run
exit /b %FAILED%

:run_step
set /a STEP_NUMBER+=1
set /a PERCENT=(STEP_NUMBER-1)*100/STEPS
echo.
echo ==========================================
echo  [%STEP_NUMBER%/%STEPS%, %PERCENT%%% done] BEGIN %STEP%
echo ==========================================
set ACTION=step
set STEP_FAILED=0
call :run_the_powershell_part
if errorlevel 1 set STEP_FAILED=1
if %STEP_FAILED%==1 set FAILED=1
echo ==========================================
if %STEP_FAILED%==1 (echo  END %STEP% - FAILED) else (echo  END %STEP% - passed)
echo ==========================================
exit /b 0

:run_the_powershell_part
powershell -NoProfile -ExecutionPolicy Bypass -Command "$ErrorActionPreference = 'Stop'; $text = [IO.File]::ReadAllText($env:SCRIPT); $marker = [char]10 + '#' + 'POWERSHELL' + '#'; $start = $text.IndexOf($marker); if ($start -lt 0) { throw 'the script holds no PowerShell part' }; & ([scriptblock]::Create($text.Substring($start + $marker.Length)))"
exit /b %errorlevel%

#POWERSHELL#
$ErrorActionPreference = 'Stop'
$invariant = [Globalization.CultureInfo]::InvariantCulture
$utf8 = New-Object Text.UTF8Encoding $false
$results = $env:RESULTS
$stepsFile = Join-Path $results 'steps.txt'

function Invoke-Step {
    $log = Join-Path $results "step_$($env:STEP_NUMBER).log"
    $watch = [Diagnostics.Stopwatch]::StartNew()
    & cmd.exe /d /c "$env:COMMAND 2>&1" | Tee-Object -FilePath $log
    $exitCode = $LASTEXITCODE
    $seconds = $watch.Elapsed.TotalSeconds.ToString('N1', $invariant)
    $status = if ($exitCode -eq 0) { 'ok' } else { 'not ok' }
    $line = @($env:STEP_NUMBER, $env:STEP, $status, $seconds, $env:COMMAND) -join "`t"
    [IO.File]::AppendAllText($stepsFile, $line + "`n", $utf8)
    exit $exitCode
}

function Write-Summary {
    if (-not (Test-Path -LiteralPath $stepsFile)) { return }
    Write-Host ''
    Write-Host ('{0,-4} {1,-24} {2,-8} {3,8}' -f '#', 'step', 'result', 'seconds')
    foreach ($line in [IO.File]::ReadAllLines($stepsFile, $utf8)) {
        $fields = $line -split "`t"
        $color = if ($fields[2] -eq 'ok') { 'Green' } else { 'Red' }
        Write-Host ('{0,-4} {1,-24} {2,-8} {3,8}' -f $fields[0], $fields[1], $fields[2], $fields[3]) -ForegroundColor $color
    }
}

switch ($env:ACTION) {
    'step' { Invoke-Step }
    'summary' { Write-Summary }
    default { throw "no action named $($env:ACTION)" }
}
