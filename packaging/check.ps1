# Installs, uses, updates and removes the app on a real Windows desktop, takes a
# picture of every step and looks for anything left behind.
#
#   packaging/check.ps1 -Setup <installer> -Evidence <folder>
#
# It works on the account that runs it, so run it on a machine you can throw
# away. Exits with the number of checks that failed.
param(
    [Parameter(Mandatory)][string]$Setup,
    [string]$Evidence = 'evidence'
)

$ErrorActionPreference = 'Stop'
. "$PSScriptRoot\desktop.ps1"

$Setup = (Resolve-Path $Setup).Path
New-Item -ItemType Directory -Force $Evidence | Out-Null
$Evidence = (Resolve-Path $Evidence).Path
$source = Get-Content "$PSScriptRoot\..\crates\core\src\name.rs" -Raw
$name = [regex]::Match($source, 'APP_NAME: &str = "(.+?)"').Groups[1].Value
$lower = $name.ToLower()

$app = "$env:LOCALAPPDATA\Programs\$name"
$resident = "$app\$lower.exe"
$settings = "$env:APPDATA\$name"
$link = "$env:APPDATA\Microsoft\Windows\Start Menu\Programs\$name.lnk"
$run = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Run'

$script:failed = 0
function Test-That([string]$What, $Ok, [string]$Detail = '') {
    if (-not $Ok) { $script:failed++ }
    '{0}  {1}{2}' -f ($Ok ? 'pass' : 'FAIL'), $What, ($Detail ? ": $Detail" : '')
}

function Get-Ours { Get-Process | Where-Object { $_.ProcessName -in $lower, "$lower-settings" } }
function Get-Resident { Get-Process $lower -ErrorAction SilentlyContinue | Select-Object -First 1 }

# Files that are ours, and the copies that Inno Setup makes of itself.
function Get-Traces {
    $places = $env:LOCALAPPDATA, $env:APPDATA, "$env:USERPROFILE\Desktop", $env:ProgramData, $env:TEMP
    Get-ChildItem $places -Recurse -Force -ErrorAction SilentlyContinue |
        Where-Object { $_.Name -match [regex]::Escape($name) -or $_.Name -match '^(is-.+|_unins.*)\.tmp$' } |
        ForEach-Object FullName | Sort-Object -Unique
}

# Every key, value or text in the registry of this person that names us.
function Get-RegistryTraces {
    $key = ''
    reg.exe query HKCU /f $name /s 2>$null | ForEach-Object {
        if ($_ -match '^HKEY') { $key = $_; $_ } elseif ($_ -match '^\s+\S') { "$key  $($_.Trim())" }
    } | Sort-Object -Unique
}

function Start-Setup([string[]]$With) { Start-Process $Setup $With -PassThru }
function Install-Silently {
    $process = Start-Setup '/VERYSILENT', '/SUPPRESSMSGBOXES', "/LOG=$Evidence\silent.log"
    $process.WaitForExit(60000) | Out-Null
    $process.ExitCode
}

Test-That 'the machine starts clean' (-not (Get-Ours) -and -not (Test-Path $app))
$filesBefore = @(Get-Traces)
$registryBefore = @(Get-RegistryTraces)

'--- The page, in every look'
$words = @{ en = @{ Install = 'Install'; Update = 'Update' }; es = @{ Install = 'Instalar'; Update = 'Actualizar' } }
foreach ($look in 'light', 'dark', 'contrast') {
    Set-Look $look
    foreach ($language in 'en', 'es') {
        $process = Start-Setup "/LANG=$language"
        $window = Find-Window $name $words[$language].Install
        Test-That "the page opens, $look, $language" $window
        if (-not $window) { $process | Stop-Process -ErrorAction SilentlyContinue; continue }
        Set-Front $window
        Start-Sleep -Milliseconds 500
        Save-Picture $window "$Evidence\setup-$look-$language.png"
        Send-Key $window '{ESC}'
        Test-That 'Esc leaves without a question' ($process.WaitForExit(10000))
    }
}
Test-That 'leaving installs nothing' (-not (Test-Path $app))

'--- One key installs and opens the app'
Set-Look 'light'
$process = Start-Setup '/LANG=en', "/LOG=$Evidence\install.log"
$window = Find-Window $name 'Install'
$clock = [Diagnostics.Stopwatch]::StartNew()
Send-Key $window ($name.Substring(0, 1).ToLower())
$running = Wait-Until { [Native.User]::FindWindowW("${name}Host", $null) -ne [IntPtr]::Zero }
Test-That 'the app runs after one key' $running "$($clock.ElapsedMilliseconds) ms from the key"
Test-That 'the installer closes by itself' ($process.WaitForExit(15000))
Start-Sleep 2
$screen = [Windows.Automation.AutomationElement]::RootElement
Save-Picture $screen "$Evidence\after-install.png"

'--- In place'
Test-That 'the program' (Test-Path $resident)
if (-not (Test-Path "$app\$lower-settings.exe")) { "note  there is no $lower-settings.exe in this build" }
Test-That 'the Start menu entry' (Test-Path $link)
$licences = @(Get-ChildItem "$app\licenses\*.txt").Name
Test-That 'the licences' (-not (Compare-Object $licences @("$name.txt", 'OFL-next.txt', 'OFL-mono.txt', 'rust.txt', 'windows-rs.txt'))) ($licences -join ', ')
$details = (Get-Item $resident).VersionInfo
Test-That 'its details' ($details.ProductName -eq $name -and $details.ProductVersion) "$($details.FileDescription) $($details.ProductVersion)"

'--- At rest'
Start-Sleep 5
$process = Get-Resident
$before = $process.TotalProcessorTime
Start-Sleep 10
$process.Refresh()
$used = ($process.TotalProcessorTime - $before).TotalMilliseconds
# Windows counts in steps of 15.6 ms; one step in ten seconds is 0.16 %.
Test-That 'no processor over ten seconds' ($used -lt 16) "$used ms"
'      private memory: {0:N1} MB' -f ($process.PrivateMemorySize64 / 1MB)
$used = Get-CimInstance Win32_PerfFormattedData_PerfProc_Process -Filter "IDProcess=$($process.Id)"
if ($used) { '      of it in RAM: {0:N1} MB' -f ($used.WorkingSetPrivate / 1MB) }

'--- Updating while it runs'
New-Item -ItemType Directory -Force $settings | Out-Null
Set-Content "$settings\settings.txt" 'welcomed = true'
if (-not (Test-Path $run)) { New-Item -Force $run | Out-Null }
Set-ItemProperty $run $name "`"$resident`""
$old = (Get-Resident).Id
$code = Install-Silently
Test-That 'a silent update succeeds' ($code -eq 0) "exit code $code"
$new = Wait-Until { Get-Resident }
Test-That 'the app closed and came back' ($new -and $new.Id -ne $old)
Test-That 'the settings are still there' (Test-Path "$settings\settings.txt")
$old = $new.Id
$process = Start-Setup '/LANG=en'
$window = Find-Window $name 'Update'
Test-That 'the page says Update' $window
if ($window) {
    Start-Sleep -Milliseconds 500
    Save-Picture $window "$Evidence\update.png"
    Send-Key $window ($name.Substring(0, 1).ToLower())
    Test-That 'one key updates' ($process.WaitForExit(20000))
    $new = Wait-Until { Get-Resident }
    Test-That 'the app closed and came back' ($new -and $new.Id -ne $old)
}

function Test-NothingLeft {
    # The uninstaller hands over to its copy, and a last command removes that.
    Wait-Until -Seconds 40 { -not (Compare-Object $filesBefore @(Get-Traces)) } | Out-Null
    Test-That 'no process of ours' (-not (Get-Ours))
    $files = @(Get-Traces | Where-Object { $_ -notin $filesBefore })
    Test-That 'no file of ours' ($files.Count -eq 0) ($files -join "`n        ")
    # Notes that Windows takes about any program that ever ran.
    $windows = 'MuiCache|AppCompatFlags|FeatureUsage|UserAssist|\\Search\\|RecentDocs|SessionInfo|UFH\\SHC|Start\\TileProperties'
    $left = @(Get-RegistryTraces | Where-Object { $_ -notin $registryBefore })
    $ours = @($left | Where-Object { $_ -notmatch $windows })
    Test-That 'nothing of ours in the registry' ($ours.Count -eq 0) ($ours -join "`n        ")
    $left | Where-Object { $_ -match $windows } | ForEach-Object { "note  Windows keeps: $_" }
}

'--- Removing it by hand'
Start-Process "$app\unins000.exe"
$question = Find-Window $name 'Remove'
Test-That 'it asks once' $question
if (-not $question) { Save-Picture ([Windows.Automation.AutomationElement]::RootElement) "$Evidence\uninstall-0.png" }
if ($question) {
    Save-Picture $question "$Evidence\uninstall-1.png"
    Send-Key $question '{ENTER}'
    Start-Sleep 3
    Test-That 'Enter keeps it' ((Test-Path $resident) -and (Get-Ours))
    Set-Look 'dark'
    # Another window, which would come to the front between one of ours and the next.
    $other = Start-Process notepad -PassThru
    Start-Sleep 2
    Start-Process "$app\unins000.exe"
    $question = Find-Window $name 'Remove'
    Test-That 'it asks again, in dark' $question
    Save-Picture $question "$Evidence\uninstall-1-dark.png"
    Send-Key $question '{TAB}{ENTER}'
}
$window = Find-Window $name "Removing $name" 5
if ($window) { Save-Picture $window "$Evidence\uninstall-2.png" }
$window = Find-Window $name 'Nothing was left behind.' 30
Test-That 'it says that it is done' $window
if ($window) {
    $handle = [IntPtr]$window.Current.NativeWindowHandle
    Test-That 'in front of the rest' (Wait-Until -Seconds 2 { [Native.User]::GetForegroundWindow() -eq $handle })
    Save-Picture $window "$Evidence\uninstall-3.png"
    Send-Key $window '{ENTER}'
}
if ($other) { $other | Stop-Process -ErrorAction SilentlyContinue }
Test-NothingLeft

'--- Silently, from start to end'
$code = Install-Silently
Test-That 'a silent install succeeds' ($code -eq 0) "exit code $code"
Test-That 'and opens nothing' (-not (Get-Ours))
Start-Process "$app\unins000.exe" '/VERYSILENT', '/SUPPRESSMSGBOXES' -Wait
Test-NothingLeft

"$script:failed failed"
exit $script:failed
