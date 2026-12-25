# Hands and eyes for check.ps1: finds windows by what a screen reader would
# read, presses keys and takes pictures. Needs PowerShell 7 on a real desktop.

Add-Type -AssemblyName UIAutomationClient, UIAutomationTypes, System.Windows.Forms, System.Drawing
Add-Type -Namespace Native -Name User -MemberDefinition @'
[StructLayout(LayoutKind.Sequential, CharSet = CharSet.Unicode)]
public struct HighContrast { public int Size; public int Flags; public string Scheme; }
[DllImport("user32.dll", EntryPoint = "SystemParametersInfoW", CharSet = CharSet.Unicode, SetLastError = true)]
public static extern bool Contrast(int action, int size, ref HighContrast value, int update);
[DllImport("user32.dll")]
public static extern bool SetForegroundWindow(IntPtr window);
[DllImport("user32.dll")]
public static extern IntPtr GetForegroundWindow();
[DllImport("user32.dll", CharSet = CharSet.Unicode)]
public static extern IntPtr FindWindowW(string className, string title);
'@

function Wait-Until([scriptblock]$What, [int]$Seconds = 15) {
    $end = [DateTime]::UtcNow.AddSeconds($Seconds)
    while ($true) {
        $found = & $What
        if ($found) { return $found }
        if ([DateTime]::UtcNow -gt $end) { return $null }
        Start-Sleep -Milliseconds 50
    }
}

function Find-In($Parent, [string]$Name, [string]$Scope = 'Descendants') {
    $byName = [Windows.Automation.PropertyCondition]::new([Windows.Automation.AutomationElement]::NameProperty, $Name)
    $Parent.FindFirst([Windows.Automation.TreeScope]::$Scope, $byName)
}

# The window with this title that has something with this name inside.
function Find-Window([string]$Title, [string]$Inside, [int]$Seconds = 15) {
    Wait-Until -Seconds $Seconds {
        $byName = [Windows.Automation.PropertyCondition]::new([Windows.Automation.AutomationElement]::NameProperty, $Title)
        $all = [Windows.Automation.AutomationElement]::RootElement.FindAll([Windows.Automation.TreeScope]::Children, $byName)
        $all | Where-Object { Find-In $_ $Inside } | Select-Object -First 1
    }
}

# Another program may hold the front, or take it right after. A new account
# opens the Start menu by itself, and only Esc takes it away.
function Set-Front($Window) {
    $handle = [IntPtr]$Window.Current.NativeWindowHandle
    foreach ($try in 1..4) {
        $front = Wait-Until -Seconds 2 {
            [Native.User]::SetForegroundWindow($handle) | Out-Null
            Start-Sleep -Milliseconds 200
            [Native.User]::GetForegroundWindow() -eq $handle
        }
        if ($front) { return }
        [Windows.Forms.SendKeys]::SendWait('{ESC}')
    }
}

function Send-Key($Window, [string]$Keys) {
    Set-Front $Window
    [Windows.Forms.SendKeys]::SendWait($Keys)
}

function Save-Picture($Window, [string]$Path) {
    $r = $Window.Current.BoundingRectangle
    if ($r.IsEmpty) { return }
    $picture = [Drawing.Bitmap]::new([int]$r.Width, [int]$r.Height)
    $canvas = [Drawing.Graphics]::FromImage($picture)
    $canvas.CopyFromScreen([int]$r.X, [int]$r.Y, 0, 0, $picture.Size)
    $picture.Save($Path, [Drawing.Imaging.ImageFormat]::Png)
    $canvas.Dispose()
    $picture.Dispose()
}

# 'light', 'dark' or 'contrast', only for this session of the runner.
function Set-Look([string]$Look) {
    # Windows applies its theme again after this, light mode included: only when
    # the contrast really changes.
    if (($Look -eq 'contrast') -ne ($script:shown -eq 'contrast')) {
        $value = [Native.User+HighContrast]::new()
        $value.Size = [Runtime.InteropServices.Marshal]::SizeOf($value)
        $value.Flags = [int]($Look -eq 'contrast')
        $value.Scheme = 'High Contrast Black'
        [Native.User]::Contrast(0x43, $value.Size, [ref]$value, 2) | Out-Null
        Start-Sleep 3
    }
    $key = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Themes\Personalize'
    New-Item $key -Force -ErrorAction SilentlyContinue | Out-Null
    Set-ItemProperty $key AppsUseLightTheme ([int]($Look -ne 'dark')) -Type DWord
    $script:shown = $Look
}
