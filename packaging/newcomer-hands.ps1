# What newcomer.ps1 sees and presses with. It is loaded inside it and uses its
# $Evidence and $Installer.
Add-Type -AssemblyName UIAutomationClient, UIAutomationTypes, System.Windows.Forms, System.Drawing
Add-Type -TypeDefinition @'
using System;
using System.Collections.Generic;
using System.Runtime.InteropServices;
using System.Text;
namespace Audit {
    public class Win {
        public IntPtr Handle; public int Pid; public string Title; public string Class;
        public int X, Y, W, H;
    }
    public static class Os {
        [StructLayout(LayoutKind.Sequential)] struct Rect { public int L, T, R, B; }
        [StructLayout(LayoutKind.Sequential)] public struct Pt { public int X, Y; }
        delegate bool Each(IntPtr h, IntPtr p);
        [DllImport("user32.dll")] static extern bool EnumWindows(Each e, IntPtr p);
        [DllImport("user32.dll")] static extern bool GetWindowRect(IntPtr h, out Rect r);
        [DllImport("user32.dll")] static extern uint GetWindowThreadProcessId(IntPtr h, out int pid);
        [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern int GetWindowTextW(IntPtr h, StringBuilder s, int n);
        [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern int GetClassNameW(IntPtr h, StringBuilder s, int n);
        [DllImport("user32.dll")] public static extern bool IsWindowVisible(IntPtr h);
        [DllImport("user32.dll")] public static extern bool IsWindow(IntPtr h);
        [DllImport("user32.dll")] public static extern bool IsIconic(IntPtr h);
        [DllImport("user32.dll")] public static extern bool IsZoomed(IntPtr h);
        [DllImport("user32.dll")] public static extern bool ShowWindow(IntPtr h, int c);
        [DllImport("user32.dll")] public static extern IntPtr GetForegroundWindow();
        [DllImport("user32.dll")] public static extern bool SetForegroundWindow(IntPtr h);
        [DllImport("user32.dll")] public static extern bool SetCursorPos(int x, int y);
        [DllImport("user32.dll")] public static extern bool GetCursorPos(out Pt p);
        [DllImport("user32.dll")] static extern void mouse_event(uint f, int x, int y, int d, UIntPtr e);
        [DllImport("user32.dll")] static extern void keybd_event(byte vk, byte scan, uint f, UIntPtr e);
        [DllImport("user32.dll")] static extern uint MapVirtualKeyW(uint c, uint t);

        public static void Key(byte vk, bool up) {
            keybd_event(vk, (byte)MapVirtualKeyW(vk, 0), up ? 2u : 0u, UIntPtr.Zero);
        }
        public static void Click(int x, int y) {
            SetCursorPos(x, y); System.Threading.Thread.Sleep(60);
            mouse_event(2, 0, 0, 0, UIntPtr.Zero); System.Threading.Thread.Sleep(40);
            mouse_event(4, 0, 0, 0, UIntPtr.Zero);
        }
        // The screen reader interface of .NET is blind to old menus and fields.
        [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern IntPtr SendMessageW(IntPtr h, uint m, IntPtr w, IntPtr l);
        [DllImport("user32.dll")] static extern int GetMenuItemCount(IntPtr m);
        [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern int GetMenuStringW(IntPtr m, uint i, StringBuilder s, int n, uint f);
        [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern IntPtr FindWindowExW(IntPtr p, IntPtr after, string c, string t);
        public static string[] MenuNames(IntPtr h) {
            var menu = SendMessageW(h, 0x01E1, IntPtr.Zero, IntPtr.Zero);
            var names = new List<string>();
            for (int i = 0; i < GetMenuItemCount(menu); i++) {
                var s = new StringBuilder(256);
                if (GetMenuStringW(menu, (uint)i, s, 256, 0x400) > 0) names.Add(s.ToString().Replace("&", "").Split('\t')[0]);
            }
            return names.ToArray();
        }
        // The first line in sight of a text field, or -1.
        public static int FirstLine(IntPtr h) {
            var edit = FindWindowExW(h, IntPtr.Zero, "Edit", null);
            return edit == IntPtr.Zero ? -1 : (int)SendMessageW(edit, 0xCE, IntPtr.Zero, IntPtr.Zero);
        }
        public static Win Look(IntPtr h) {
            Rect r; if (!GetWindowRect(h, out r)) return null;
            int pid; GetWindowThreadProcessId(h, out pid);
            var t = new StringBuilder(512); GetWindowTextW(h, t, 512);
            var c = new StringBuilder(256); GetClassNameW(h, c, 256);
            return new Win { Handle = h, Pid = pid, Title = t.ToString(), Class = c.ToString(),
                X = r.L, Y = r.T, W = r.R - r.L, H = r.B - r.T };
        }
        public static Win[] All() {
            var list = new List<Win>();
            EnumWindows((h, p) => {
                if (IsWindowVisible(h)) { var w = Look(h); if (w != null) list.Add(w); }
                return true;
            }, IntPtr.Zero);
            return list.ToArray();
        }
        // Pixels that clearly differ, inside (or outside) a rectangle.
        public static int Diff(byte[] a, byte[] b, int width, int x, int y, int w, int h, bool inside) {
            int n = 0, len = Math.Min(a.Length, b.Length);
            for (int i = 0; i + 3 < len; i += 4) {
                int p = i / 4, px = p % width, py = p / width;
                if ((px >= x && px < x + w && py >= y && py < y + h) != inside) continue;
                if (Math.Abs(a[i] - b[i]) + Math.Abs(a[i + 1] - b[i + 1]) + Math.Abs(a[i + 2] - b[i + 2]) > 60) n++;
            }
            return n;
        }
    }
}
'@

$clock = [Diagnostics.Stopwatch]::StartNew()
$script:fails = 0
$script:shot = 0
$report = Join-Path $Evidence 'report.txt'
Set-Content $report ''

function Say([string]$Line) { Write-Host $Line; Add-Content $report $Line }
function Note([string]$Text) { Say ('note  [{0,6:n1} s] {1}' -f $clock.Elapsed.TotalSeconds, $Text) }
function Step([string]$Name, $Ok, [long]$Ms, [string]$Detail = '') {
    if (-not $Ok) { $script:fails++ }
    Say ('{0}  {1}  {2} ms  {3}' -f ($Ok ? 'pass' : 'FAIL'), $Name, $Ms, $Detail)
}
function Section([string]$Name, [scriptblock]$What, [int]$NotAfter = 265) {
    if ($clock.Elapsed.TotalSeconds -gt $NotAfter) { Step $Name $false 0 'no time left to try it'; return }
    $t = $clock.ElapsedMilliseconds
    try { & $What }
    catch {
        Step $Name $false ($clock.ElapsedMilliseconds - $t) "the audit stumbled: $($_.Exception.Message) (line $($_.InvocationInfo.ScriptLineNumber))"
        try { Save-Shot "$Name-error" } catch { }
    }
}
function Until([scriptblock]$What, [int]$Ms = 3000) {
    $sw = [Diagnostics.Stopwatch]::StartNew()
    while ($true) {
        $r = & $What
        if ($r) { return $r }
        if ($sw.ElapsedMilliseconds -gt $Ms) { return $null }
        Start-Sleep -Milliseconds 40
    }
}

# Pictures of the whole screen.
$screen = [Windows.Forms.Screen]::PrimaryScreen.Bounds
function Get-Shot([string]$Path) {
    $bmp = [Drawing.Bitmap]::new($screen.Width, $screen.Height, [Drawing.Imaging.PixelFormat]::Format32bppRgb)
    $g = [Drawing.Graphics]::FromImage($bmp)
    try {
        $g.CopyFromScreen(0, 0, 0, 0, $bmp.Size)
        if ($Path) { $bmp.Save($Path, [Drawing.Imaging.ImageFormat]::Png) }
        $all = [Drawing.Rectangle]::new(0, 0, $bmp.Width, $bmp.Height)
        $data = $bmp.LockBits($all, [Drawing.Imaging.ImageLockMode]::ReadOnly, $bmp.PixelFormat)
        $bytes = [byte[]]::new($data.Stride * $data.Height)
        [Runtime.InteropServices.Marshal]::Copy($data.Scan0, $bytes, 0, $bytes.Length)
        $bmp.UnlockBits($data)
        return , $bytes
    } finally { $g.Dispose(); $bmp.Dispose() }
}
function Save-Shot([string]$Name) {
    $script:shot++
    $file = '{0:00}-{1}.png' -f $script:shot, ($Name -replace '[^\w-]+', '-')
    $null = Get-Shot (Join-Path $Evidence $file)
    Note "picture $file"
}

# Keys.
$vk = @{ Alt = 0x12; Shift = 0x10; Ctrl = 0x11; Enter = 0x0D; Esc = 0x1B; Space = 0x20; '.' = 0xBE; ',' = 0xBC; '-' = 0xBD; F4 = 0x73 }
function Press([string[]]$Keys) {
    $codes = foreach ($k in $Keys) { if ($vk.ContainsKey($k)) { $vk[$k] } else { [int][char]$k.ToUpperInvariant() } }
    $codes = @($codes)
    foreach ($c in $codes) { [Audit.Os]::Key([byte]$c, $false); Start-Sleep -Milliseconds 25 }
    [array]::Reverse($codes)
    foreach ($c in $codes) { [Audit.Os]::Key([byte]$c, $true); Start-Sleep -Milliseconds 15 }
}
function Type-Word([string]$Word) { foreach ($c in $Word.ToCharArray()) { Press "$c"; Start-Sleep -Milliseconds 60 } }

# Windows.
$installerName = [IO.Path]::GetFileNameWithoutExtension($Installer)
$known = @{}
foreach ($w in [Audit.Os]::All()) { $known[[string]$w.Handle] = $true }
function Get-Mine {
    # The windows of the installer, the app or its uninstaller.
    foreach ($w in [Audit.Os]::All()) {
        if ($known[[string]$w.Handle] -or $w.W -lt 100 -or $w.H -lt 40) { continue }
        $p = Get-Process -Id $w.Pid -ErrorAction Ignore
        if ($p -and ($p.ProcessName -eq $installerName -or $p.ProcessName -match '(?i)tagleap|setup|unins|\.tmp$')) { $w }
    }
}
function Get-App {
    Get-Process -ErrorAction Ignore | Where-Object {
        $_.ProcessName -match '(?i)^tagleap' -and $_.ProcessName -notmatch '(?i)setup|install|\.tmp$' -and $_.ProcessName -ne $installerName
    }
}
$any = [Windows.Automation.Condition]::TrueCondition
$subtree = [Windows.Automation.TreeScope]::Descendants
function Get-Parts([IntPtr]$Handle) {
    try {
        foreach ($e in [Windows.Automation.AutomationElement]::FromHandle($Handle).FindAll($subtree, $any)) {
            try {
                $c = $e.Current
                [pscustomobject]@{ Name = $c.Name; Type = $c.ControlType.ProgrammaticName -replace '^ControlType\.'
                    On = $c.IsEnabled; Off = $c.IsOffscreen; Box = $c.BoundingRectangle; Element = $e }
            } catch { }
        }
    } catch { }
}
function Get-Text($Window) {
    # What the window says, without the names of its title bar.
    if (-not $Window) { return '' }
    $names = Get-Parts $Window.Handle | Where-Object { $_.Name -and -not $_.Off -and $_.Type -notin 'TitleBar', 'MenuBar', 'MenuItem' -and
        $_.Name -notin 'Minimize', 'Maximize', 'Restore', 'Close', 'System' } | ForEach-Object Name
    (@($names) -join ' | ') -replace '\s+', ' '
}
function Get-Talk {
    # Of the app's windows, the one that says most: labels say nothing here.
    Get-Mine | ForEach-Object { [pscustomobject]@{ Window = $_; Text = (Get-Text $_) } } |
        Where-Object Text | Sort-Object { $_.Text.Length } -Descending | Select-Object -First 1
}
function Set-Front($Window) {
    foreach ($try in 1..4) {
        if ([Audit.Os]::GetForegroundWindow() -eq $Window.Handle) { return $true }
        $null = [Audit.Os]::SetForegroundWindow($Window.Handle)
        Start-Sleep -Milliseconds 150
        if ([Audit.Os]::GetForegroundWindow() -eq $Window.Handle) { return $true }
        if ($try -eq 2) { Press 'Esc' }   # the Start menu of a new account
        if ($try -eq 3) { $n = [Audit.Os]::Look($Window.Handle); if ($n) { [Audit.Os]::Click($n.X + [int]($n.W / 2), $n.Y + 10) } }
        Start-Sleep -Milliseconds 150
    }
    [Audit.Os]::GetForegroundWindow() -eq $Window.Handle
}
function Short([string]$Text, [int]$Max = 600) { $Text.Length -gt $Max ? $Text.Substring(0, $Max) + '...' : $Text }
# Labels, seen by a person as "something appeared".
$seen = 1200
$calm = 700
function Get-Change($Before, $Window, [bool]$Inside = $true) {
    $now = Get-Shot
    [Audit.Os]::Diff($Before, $now, $screen.Width, $Window.X - 25, $Window.Y - 25, $Window.W + 50, $Window.H + 50, $Inside)
}
