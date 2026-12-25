#Requires -Version 7
# A newcomer's first minutes with Keyleap, written from the README alone.
# Real key presses and mouse only. Windows is asked (UI Automation, pictures)
# just to see what a person would see. Always ends within 6 minutes.
#   pwsh newcomer.ps1 -Installer <setup.exe> -Evidence <folder>
param(
    [Parameter(Mandatory)][string]$Installer,
    [Parameter(Mandatory)][string]$Evidence,
    [switch]$Inner
)
$ErrorActionPreference = 'Stop'
$ProgressPreference = 'SilentlyContinue'
$Installer = (Resolve-Path -LiteralPath $Installer).ProviderPath
$Evidence = (New-Item -ItemType Directory -Force $Evidence).FullName

# --- The outer copy only watches the clock -----------------------------------
if (-not $Inner) {
    $info = [Diagnostics.ProcessStartInfo]::new([Environment]::ProcessPath)
    $info.UseShellExecute = $false
    foreach ($a in '-NoProfile', '-NonInteractive', '-ExecutionPolicy', 'Bypass', '-File', $PSCommandPath,
        '-Installer', $Installer, '-Evidence', $Evidence, '-Inner') { $info.ArgumentList.Add($a) }
    $child = [Diagnostics.Process]::Start($info)
    if ($child.WaitForExit(340000)) { exit $child.ExitCode }
    $line = 'FAIL  the audit itself  340000 ms  did not end in time and was stopped'
    Write-Host $line
    $line | Add-Content (Join-Path $Evidence 'report.txt')
    try { $child.Kill($true) } catch { }
    exit 1
}

. (Join-Path $PSScriptRoot 'newcomer-hands.ps1')

$null = [Windows.Automation.AutomationElement]::RootElement.FindFirst([Windows.Automation.TreeScope]::Children, $any)
Note "screen $($screen.Width)x$($screen.Height), Windows $([Environment]::OSVersion.Version)"
Note 'not tried, nothing is published: winget, the Releases link, "Try it in your browser", the warning of Windows'

# --- 1. Install ----------------------------------------------------------------
$script:start = $null
Section 'installer' {
    $script:start = $clock.ElapsedMilliseconds
    $null = Start-Process $Installer -PassThru
    $w = Until { Get-Mine | Select-Object -First 1 } 25000
    Step 'the installer shows a window' $w ($clock.ElapsedMilliseconds - $script:start) $w.Title
    if (-not $w) { Save-Shot 'no-installer'; return }
    $first = Until { Get-Text (Get-Mine | Select-Object -First 1) } 4000
    Save-Shot 'installer'
    Note "it says: $(Short $first)"
    $buttons = Get-Parts $w.Handle | Where-Object { $_.Type -eq 'Button' -and $_.On -and -not $_.Off } | ForEach-Object Name
    Note "buttons: $($buttons -join ', '). README says K or Enter"
    $null = Set-Front $w

    $key = $clock.ElapsedMilliseconds
    Press 'Enter'
    $presses = 1
    $last = $first; $since = $clock.ElapsedMilliseconds; $silent = 0; $ready = $null
    while (($clock.ElapsedMilliseconds - $key) -lt 60000) {
        $mine = @(Get-Mine)
        $text = (@($mine | ForEach-Object { Get-Text $_ }) -ne '') -join ' || '
        $app = Get-App
        if ($app -and $text -and $text -ne $first -and
            $text -match '(?i)\bready\b(?!\s+to\s+(install|begin|be))|all set|is running|is installed|has finished|Alt[\s+|]*(\.|period)') { $ready = $text; break }
        if ($text -ne $last) { $last = $text; $since = $clock.ElapsedMilliseconds; if ($text) { Note "it says: $(Short $text)" } }
        if (-not $text) {
            if (-not $silent) { $silent = $clock.ElapsedMilliseconds }
            elseif ($clock.ElapsedMilliseconds - $silent -gt 10000) { break }
        } else { $silent = 0 }
        # Still waiting for the person: another Enter, and it counts.
        if ($text -and $clock.ElapsedMilliseconds - $since -gt 2500 -and $presses -lt 6 -and $mine.Count) {
            Save-Shot "installer-waits-$presses"
            $null = Set-Front $mine[0]
            Press 'Enter'; $presses++; $since = $clock.ElapsedMilliseconds
        }
        Start-Sleep -Milliseconds 100
    }
    $ms = $clock.ElapsedMilliseconds - $key
    Save-Shot 'ready'
    Step 'from the key until it says it is ready' $ready $ms "Enter pressed $presses times. $(Short ($ready ? $ready : "never said it; app running: $([bool](Get-App)); last: $last"))"
    Step 'one key is enough to install' ($ready -and $presses -eq 1) $ms "$presses presses"
}

# --- 2. The first-run lesson -----------------------------------------------------
Section 'lesson' {
    $t = $clock.ElapsedMilliseconds
    $talk = Until { Get-Talk } 8000
    if (-not $talk) { Save-Shot 'no-lesson'; Step 'a first-run lesson appears' $false 8000 'no window of the app says anything'; return }
    Step 'a first-run lesson appears' $true ($clock.ElapsedMilliseconds - $t) ''
    $sig = $null; $queue = [Collections.Generic.Queue[string]]::new()
    $page = 0; $usedLabels = $false; $said = $null; $closedBy = ''
    while ($clock.ElapsedMilliseconds - $t -lt 70000) {
        $talk = Until { Get-Talk } 2000
        if (-not $talk) { break }
        if ($talk.Text -ne $sig) {
            $sig = $talk.Text; $page++
            Note "lesson page ${page}: $(Short $sig)"
            Save-Shot "lesson-$page"
            if ($usedLabels -and $sig -match "(?i)\bdone\b|that.s it|that.s all|all set|finish|ready|well done|you know|you did|got it|great|nice") { $said = $sig }
            $queue.Clear()
            $tries = @()
            if ($sig -match 'Alt[\s+|]*(\.|period)') {
                # Does it name the letters? Otherwise the ones of the README picture.
                if ($sig -cmatch '(?:[Tt]ype|[Pp]ress|letters?)\s+["“'']?([A-Z]{1,2})\b(?!\s*\+)') { $tries += "labels:$($Matches[1])" }
                # The ones the picture shows beside its three buttons.
                $tries += 'D', 'F', 'J', 'S', 'A', 'K', 'L' | ForEach-Object { "labels:$_" }
            }
            if ($said -or -not $tries) { $tries = @('Enter') + $tries } else { $tries += 'Enter' }
            foreach ($x in $tries) { $queue.Enqueue($x) }
        }
        if (-not $queue.Count) { Note 'nothing a newcomer would try moves the lesson on'; break }
        $do = $queue.Dequeue(); $closedBy = $do
        $null = Set-Front $talk.Window
        if ($do -eq 'Enter') { Press 'Enter' }
        else {
            $before = Get-Shot
            Press 'Alt', '.'
            $up = Until { (Get-Change $before $talk.Window) -gt $seen } 2000
            Start-Sleep -Milliseconds 250
            if (-not $usedLabels) { Save-Shot 'lesson-labels' }
            # The shortcut alone may turn the page: read it again first.
            $now = Get-Talk
            if (-not $up) { Note 'Alt+. changed nothing on screen' }
            $letters = $do.Substring(7)
            if ($now -and $now.Text -ne $sig -and $now.Text -cmatch '(?:[Tt]ype|[Pp]ress|letters?)\s+["“'']?([A-Z]{1,2})\b(?!\s*\+)') { $letters = $Matches[1] }
            Note "types $letters"
            Type-Word $letters
            $usedLabels = $true
        }
        $moved = Until { $n = Get-Talk; -not $n -or $n.Text -ne $sig } 1200
        if (-not $moved -and $do -ne 'Enter') { Press 'Esc'; Start-Sleep -Milliseconds 200 }
    }
    Save-Shot 'lesson-end'
    $left = Get-Talk
    Step 'the lesson can be done to the end' ($usedLabels -and $said -and -not $left) ($clock.ElapsedMilliseconds - $t) `
        "pages: $page; labels used: $usedLabels; said it was over: $([bool]$said); closed: $(-not $left); last action: $closedBy"
    if ($left) { $null = Set-Front $left.Window; Press 'Alt', 'F4'; Start-Sleep -Milliseconds 500 }
    Step 'the app is still running after it' (Get-App) 0 "$((Get-App).ProcessName -join ', ')"
}

# --- 3. Notepad ------------------------------------------------------------------
$long = Join-Path ([IO.Path]::GetTempPath()) 'shopping-list.txt'
1..400 | ForEach-Object { "Line $_ of a long list" } | Set-Content $long
function Get-Notepad {
    [Audit.Os]::All() | Where-Object { $_.Class -eq 'Notepad' -and -not $known[[string]$_.Handle] } | Select-Object -First 1
}
function Open-Notepad {
    $n = Get-Notepad
    if (-not $n) { $null = Start-Process notepad.exe $long; $n = Until { Get-Notepad } 15000; Start-Sleep -Milliseconds 700 }
    if (-not $n) { throw 'Notepad did not open' }
    if ([Audit.Os]::IsIconic($n.Handle)) { $null = [Audit.Os]::ShowWindow($n.Handle, 9); Start-Sleep -Milliseconds 400 }
    if (-not (Set-Front $n)) { throw 'Notepad could not be put in front' }
    Start-Sleep -Milliseconds 150
    [Audit.Os]::Look($n.Handle)
}
function Get-MenuNames {
    # The names in the menu that is open now, if one is.
    $pop = [Audit.Os]::All() | Where-Object { $_.Class -in '#32768', 'Microsoft.UI.Content.PopupWindowSiteBridge', 'Xaml_WindowedPopupClass' } | Select-Object -First 1
    if ($pop.Class -eq '#32768') { return '(menu) ' + ([Audit.Os]::MenuNames($pop.Handle) -join ', ') }
    if ($pop) { "(menu) " + (@(Get-Parts $pop.Handle | Where-Object Name | ForEach-Object Name) -join ', ') }
}
function Close-Menus { foreach ($i in 1..3) { Press 'Esc'; Start-Sleep -Milliseconds 90; if ($i -gt 1 -and -not (Get-MenuNames)) { break } } }
# Presses a shortcut and waits for something to be drawn over Notepad.
function Show-Over($Window, [string[]]$Keys, [int]$Ms = 3000) {
    $script:before = Get-Shot
    $sw = [Diagnostics.Stopwatch]::StartNew()
    Press $Keys
    $ok = Until { (Get-Change $script:before $Window) -gt $seen } $Ms
    $script:took = $sw.ElapsedMilliseconds
    [bool]$ok
}
function Test-Gone($Window) { [bool](Until { (Get-Change $script:before $Window) -lt $calm } 2000) }
$letters = 'S', 'A', 'D', 'F', 'J', 'K', 'L', 'E', 'W', 'C', 'M', 'P', 'G', 'H'

Section 'labels' {
    $n = Open-Notepad
    Save-Shot 'notepad'
    $up = Show-Over $n 'Alt', '.'
    $ms = $script:took
    Start-Sleep -Milliseconds 300
    Save-Shot 'labels'
    Step 'Alt+. shows labels in Notepad' $up $ms "$(Get-Change $script:before $n) pixels changed (the time includes taking pictures)"
    $sw = [Diagnostics.Stopwatch]::StartNew()
    Press 'Esc'
    $gone = Test-Gone $n
    $ms = $sw.ElapsedMilliseconds
    Save-Shot 'labels-esc'
    Step 'Esc closes the labels' ($up -and $gone) $ms "$(Get-Change $script:before $n) pixels still different"
}

Section 'first click' {
    $sw = [Diagnostics.Stopwatch]::StartNew(); $hit = $null; $log = @()
    foreach ($l in $letters) {
        $n = Open-Notepad
        $big = [Audit.Os]::IsZoomed($n.Handle)
        if (-not (Show-Over $n 'Alt', '.')) { $log += "${l}: no labels"; Press 'Esc'; if ($log.Count -ge 3) { break }; continue }
        Press $l
        $hit = Until {
            $m = Get-MenuNames
            if ($m) { "opened $m" }
            elseif (-not [Audit.Os]::IsWindow($n.Handle)) { 'closed the window' }
            elseif ([Audit.Os]::IsIconic($n.Handle)) { 'minimized the window' }
            elseif ([Audit.Os]::IsZoomed($n.Handle) -ne $big) { 'maximized or restored the window' }
        } 900
        if ($hit) { $log += "${l}: $hit"; break }
        $log += "${l}: nothing to see"
        Press 'Esc'; Start-Sleep -Milliseconds 100
    }
    Save-Shot 'first-click'
    Step 'typing a letter clicks something in Notepad' $hit $sw.ElapsedMilliseconds (Short ($log -join '; '))
    $total = $clock.ElapsedMilliseconds - $script:start
    Step 'installed, learned and first click in under a minute' ($hit -and $total -lt 60000) $total 'from opening the installer; includes the pauses of this script'
    Close-Menus
}

Section 'search' {
    $n = Open-Notepad
    $sw = [Diagnostics.Stopwatch]::StartNew()
    $up = Show-Over $n 'Alt', '.'
    Press 'Space'; Start-Sleep -Milliseconds 250
    Type-Word 'file'; Start-Sleep -Milliseconds 350
    Save-Shot 'search'
    Press 'Enter'
    $menu = Until { Get-MenuNames } 2000
    Start-Sleep -Milliseconds 200
    if ($menu) { $menu = Get-MenuNames }
    Save-Shot 'search-enter'
    Step 'Space, "file", Enter opens the File menu' ($up -and $menu -match 'Save') $sw.ElapsedMilliseconds "$menu"
    Close-Menus
}

Section 'right click' {
    $sw = [Diagnostics.Stopwatch]::StartNew(); $hit = $null; $log = @()
    foreach ($l in $letters) {
        $n = Open-Notepad
        if (-not (Show-Over $n 'Alt', '.')) { $log += "${l}: no labels"; Press 'Esc'; if ($log.Count -ge 3) { break }; continue }
        Press 'Shift', $l
        $menu = Until { Get-MenuNames } 700
        if ($menu) { Start-Sleep -Milliseconds 150; $menu = Get-MenuNames }
        # The menu of the text has Paste; the Edit menu of the bar has Find too.
        if ($menu -match 'Paste' -and $menu -notmatch 'Find') { $hit = $menu; $log += "${l}: $menu"; break }
        $log += "${l}: $($menu ? $menu : 'nothing')"
        Close-Menus
    }
    Save-Shot 'right-click'
    Step 'Shift + a letter right clicks the text' $hit $sw.ElapsedMilliseconds (Short ($log -join '; '))
    Close-Menus
}

Section 'pointer only' {
    $sw = [Diagnostics.Stopwatch]::StartNew(); $n = Open-Notepad
    $null = [Audit.Os]::SetCursorPos($n.X + [int]($n.W / 2), $n.Y + [int]($n.H / 2) + 40)
    $a = [Audit.Os+Pt]::new(); $b = [Audit.Os+Pt]::new()
    $null = [Audit.Os]::GetCursorPos([ref]$a)
    $up = Show-Over $n 'Alt', '.'
    Press 'Ctrl', 'Shift', 'S'
    Start-Sleep -Milliseconds 600
    $null = [Audit.Os]::GetCursorPos([ref]$b)
    $menu = Get-MenuNames
    Save-Shot 'pointer-only'
    Step 'Ctrl+Shift + letter moves the pointer and clicks nothing' ($up -and -not $menu -and ($a.X -ne $b.X -or $a.Y -ne $b.Y)) $sw.ElapsedMilliseconds "from $($a.X),$($a.Y) to $($b.X),$($b.Y) $menu"
    Close-Menus
}

Section 'everything' {
    $n = Open-Notepad
    $before = Get-Shot
    $sw = [Diagnostics.Stopwatch]::StartNew()
    Press 'Alt', 'Shift', '.'
    # Outside Notepad: the taskbar and the other windows.
    $up = Until { (Get-Change $before $n $false) -gt $seen } 4000
    $ms = $sw.ElapsedMilliseconds
    Start-Sleep -Milliseconds 300
    Save-Shot 'every-window'
    Press 'Esc'
    $gone = Until { (Get-Change $before $n $false) -lt $calm } 2000
    Step 'Alt+Shift+. shows labels outside the window too' $up $ms ''
    Step 'Esc closes them' ($up -and $gone) 0 ''
}

Section 'grid' {
    $n = Open-Notepad
    $up = Show-Over $n 'Alt', ','
    $ms = $script:took
    Start-Sleep -Milliseconds 300
    Save-Shot 'grid'
    Step 'Alt+, shows the grid' $up $ms ''
    # As README says, by typing what it shows.
    Press 'S'; Start-Sleep -Milliseconds 400
    Save-Shot 'grid-after-a-letter'
    $sw = [Diagnostics.Stopwatch]::StartNew()
    Press 'Esc'
    $gone = Test-Gone $n
    $ms = $sw.ElapsedMilliseconds
    if (-not $gone) { Save-Shot 'grid-esc'; Press 'Esc'; Note "a second Esc closes it: $(Test-Gone $n)" }
    Step 'one Esc closes the grid' ($up -and $gone) $ms ''
}

function Get-Scroll($Window) {
    foreach ($p in Get-Parts $Window.Handle) {
        if ($p.Type -notin 'Document', 'Edit') { continue }
        $s = $null
        if ($p.Element.TryGetCurrentPattern([Windows.Automation.ScrollPattern]::Pattern, [ref]$s)) { return [double]$s.Current.VerticalScrollPercent }
    }
    $line = [Audit.Os]::FirstLine($Window.Handle)
    if ($line -ge 0) { return [double]$line }
    throw 'Windows does not say how far Notepad is scrolled'
}
Section 'scroll' {
    $n = Open-Notepad
    $at = Get-Scroll $n
    $sw = [Diagnostics.Stopwatch]::StartNew()
    $up = Show-Over $n 'Alt', '-'
    $ms = $script:took
    Start-Sleep -Milliseconds 300
    Save-Shot 'scroll-choose'
    Note "Alt+- drew something: $up ($ms ms)"
    # "Choose a panel": it may choose the only one by itself. Otherwise, a letter.
    $down = $at; $chose = 'nothing to choose'
    foreach ($pick in '', 'S', 'A') {
        if ($pick) {
            Press 'Esc'; Start-Sleep -Milliseconds 200; $n = Open-Notepad
            $null = Show-Over $n 'Alt', '-'; Start-Sleep -Milliseconds 200
            Press $pick; Start-Sleep -Milliseconds 300; $chose = "chose with $pick"
        }
        foreach ($i in 1..5) { Press 'J'; Start-Sleep -Milliseconds 80 }
        Start-Sleep -Milliseconds 400
        $down = Get-Scroll $n
        if ($down -ne $at) { break }
    }
    Save-Shot 'scroll-j'
    foreach ($i in 1..5) { Press 'K'; Start-Sleep -Milliseconds 80 }
    Start-Sleep -Milliseconds 400
    $back = Get-Scroll $n
    Save-Shot 'scroll-k'
    Step 'Alt+-, then J scrolls down and K up' ($down -gt $at -and $back -lt $down) $sw.ElapsedMilliseconds "$chose; position $at, after J $down, after K $back"
    $mid = Get-Shot
    Press 'Esc'; Start-Sleep -Milliseconds 400
    Save-Shot 'scroll-esc'
    Note "Esc then changed $(Get-Change $mid $n) pixels"
}

Section 'text untouched' {
    $n = Get-Notepad
    Step 'no key typed for the app ended up in the text' ($n -and $n.Title -notmatch '^\*') 0 "title: $($n.Title)"
    if ($n) {
        $null = Set-Front $n
        Press 'Alt', 'F4'
        if (-not (Until { -not (Get-Notepad) } 1500)) { Get-Process -Id $n.Pid -ErrorAction Ignore | Stop-Process -Force }
    }
}
Remove-Item $long -ErrorAction Ignore

# --- 4. Uninstall ------------------------------------------------------------------
# As README says, a person opens "Installed apps" and presses Uninstall:
# that runs, visibly, the command Windows has stored, which is what this does.
function Get-Entry {
    Get-ItemProperty 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\*', 'HKLM:\Software\Microsoft\Windows\CurrentVersion\Uninstall\*',
        'HKLM:\Software\WOW6432Node\Microsoft\Windows\CurrentVersion\Uninstall\*' -ErrorAction Ignore |
        Where-Object { $_.PSObject.Properties['DisplayName'] -and $_.DisplayName -match 'Keyleap' } | Select-Object -First 1
}
Section 'uninstall' -NotAfter 310 {
    $t = $clock.ElapsedMilliseconds
    foreach ($w in @(Get-Mine)) { $known[[string]$w.Handle] = $true }
    $entry = Get-Entry
    Step 'Windows lists it among the installed apps' $entry 0 "$($entry.DisplayName) $($entry.DisplayVersion)"
    $folders = @(Get-App | Where-Object Path | ForEach-Object { Split-Path $_.Path })
    if ($entry -and $entry.PSObject.Properties['InstallLocation'] -and $entry.InstallLocation) { $folders += $entry.InstallLocation.TrimEnd('\') }
    $folders = @($folders | Sort-Object -Unique)
    if (-not $entry) { return }
    if ("$($entry.UninstallString)" -notmatch '^\s*(?:"([^"]+)"|(.+?\.exe))\s*(.*)$') { Step 'the uninstaller can be run' $false 0 'its command makes no sense'; return }
    $exe = $Matches[1] ? $Matches[1] : $Matches[2]; $rest = $Matches[3]
    $null = $rest ? (Start-Process $exe $rest -PassThru) : (Start-Process $exe -PassThru)

    $sig = ''; $since = 0; $dialogs = 0
    while ($clock.ElapsedMilliseconds - $t -lt 30000) {
        $w = Get-Mine | Where-Object { Get-Text $_ } | Select-Object -First 1
        if (-not $w) {
            if (-not (Get-Entry)) { if (-not (Until { Get-Mine } 1500)) { break } }
            Start-Sleep -Milliseconds 150; continue
        }
        $text = Get-Text $w
        if ($text -ne $sig) { $sig = $text; $since = $clock.ElapsedMilliseconds; $dialogs++; Note "uninstaller: $(Short $text)"; Save-Shot "uninstall-$dialogs" }
        $over = $text -match '(?i)removed|uninstalled|\bgone\b|complete'
        $buttons = @(Get-Parts $w.Handle | Where-Object { $_.On -and -not $_.Off -and $_.Box.Width -gt 0 })
        $button = $null
        foreach ($word in 'Yes', 'Uninstall', 'Remove', 'OK', 'Finish', 'Done', 'Next', ($over ? 'Close' : 'Yes')) {
            $button = $buttons | Where-Object { ($_.Name -replace '&') -match "^$word$" } | Select-Object -Last 1
            if ($button) { break }
        }
        if ($button) {
            Note "clicks '$($button.Name)' with the mouse"
            $null = Set-Front $w
            [Audit.Os]::Click([int]($button.Box.X + $button.Box.Width / 2), [int]($button.Box.Y + $button.Box.Height / 2))
            $null = Until { -not [Audit.Os]::IsWindow($w.Handle) -or (Get-Text $w) -ne $sig } 2500
        } elseif ($clock.ElapsedMilliseconds - $since -gt 4000) { $null = Set-Front $w; Press 'Enter'; $since = $clock.ElapsedMilliseconds }
        Start-Sleep -Milliseconds 150
    }
    Save-Shot 'uninstalled'
    $ms = $clock.ElapsedMilliseconds - $t
    function Get-Left {
        Get-App | ForEach-Object { "process $($_.ProcessName)" }
        if (Get-Entry) { 'entry in installed apps' }
        $folders | Where-Object { Test-Path $_ } | ForEach-Object { "folder $_" }
        foreach ($base in $env:APPDATA, $env:LOCALAPPDATA, "$env:LOCALAPPDATA\Programs", $env:ProgramData, $env:ProgramFiles, ${env:ProgramFiles(x86)}) {
            if ($base) { Get-ChildItem $base -Filter '*keyleap*' -Force -ErrorAction Ignore | ForEach-Object { "left $($_.FullName)" } }
        }
        foreach ($base in 'Programs', 'CommonPrograms', 'DesktopDirectory', 'CommonDesktopDirectory', 'Startup') {
            $dir = [Environment]::GetFolderPath($base)
            if ($dir) { Get-ChildItem $dir -Filter '*keyleap*' -Recurse -Force -ErrorAction Ignore | ForEach-Object { "shortcut $($_.FullName)" } }
        }
        foreach ($hive in 'HKCU:', 'HKLM:') {
            $run = Get-Item "$hive\Software\Microsoft\Windows\CurrentVersion\Run" -ErrorAction Ignore
            if ($run) { $run.Property | Where-Object { "$_ $($run.GetValue($_))" -match 'keyleap' } | ForEach-Object { "starts with Windows: $_" } }
            Get-ChildItem "$hive\Software" -ErrorAction Ignore | Where-Object PSChildName -Match 'keyleap' | ForEach-Object { "registry $($_.Name)" }
        }
    }
    $null = Until { -not (Get-Left) } 8000
    $left = @(Get-Left | Sort-Object -Unique)
    Step 'uninstalling works' (-not (Get-Entry)) $ms "$dialogs different screens"
    Step 'nothing is left behind' (-not $left) 0 ($left -join '; ')
}

foreach ($k in 0x12, 0x10, 0x11) { [Audit.Os]::Key([byte]$k, $true) }
Say ('{0}  {1} failed, {2:n0} s in all' -f ($script:fails ? 'FAIL' : 'pass'), $script:fails, $clock.Elapsed.TotalSeconds)
exit ($script:fails ? 1 : 0)
