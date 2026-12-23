# Makes everything a person can download, into target/package/out: the installer,
# one portable zip for each processor and their SHA-256. Publishes nothing.
#
#   packaging/build.ps1                 both processors
#   packaging/build.ps1 -Arch x64       only one, faster
#
# Needs Inno Setup 6.7 (the Windows runners of GitHub bring it).
param([ValidateSet('x64', 'arm64')][string[]]$Arch = @('x64', 'arm64'))

$ErrorActionPreference = 'Stop'
$PSNativeCommandUseErrorActionPreference = $true
Set-Location (Split-Path $PSScriptRoot)

$targets = @{ x64 = 'x86_64-pc-windows-msvc'; arm64 = 'aarch64-pc-windows-msvc' }
$work = Join-Path (Get-Location) 'target\package'
$out = Join-Path $work 'out'
if (Test-Path $out) { Remove-Item $out -Recurse }
New-Item -ItemType Directory -Force $out | Out-Null

$iscc = Get-Command ISCC.exe -ErrorAction SilentlyContinue | ForEach-Object Source
if (-not $iscc) { $iscc = "${env:ProgramFiles(x86)}\Inno Setup 6\ISCC.exe" }
if (-not (Test-Path $iscc)) { throw 'Inno Setup 6.7 is missing: https://jrsoftware.org/isdl.php' }

# The settings window is another program; until it exists, go on without it.
$known = (cargo metadata --no-deps --format-version 1 | ConvertFrom-Json).packages.name
$programs = @('keyleap', 'keyleap-settings') | Where-Object { $_ -in $known }
if ('keyleap-settings' -notin $programs) { Write-Warning 'There is no keyleap-settings yet: packing the resident alone.' }
$packages = $programs | ForEach-Object { '-p', $_ }

cargo run --release -p packaging -- "$work\look"
$facts = Get-Content "$work\look\facts.iss" -Raw
$name = [regex]::Match($facts, 'AppName "(.+?)"').Groups[1].Value
$version = [regex]::Match($facts, 'AppVersion "(.+?)"').Groups[1].Value

$folders = @()
foreach ($processor in $Arch) {
    $target = $targets[$processor]
    rustup target add $target
    cargo build --release --target $target @packages
    # A folder with exactly what goes out, for the installer and for the zip.
    $folder = Join-Path $work $processor
    if (Test-Path $folder) { Remove-Item $folder -Recurse }
    New-Item -ItemType Directory "$folder\licenses" | Out-Null
    foreach ($program in $programs) { Copy-Item "target\$target\release\$program.exe" $folder }
    Copy-Item LICENSE "$folder\licenses\$name.txt"
    Copy-Item assets\fonts\OFL-*.txt, assets\licenses\*.txt "$folder\licenses"
    Compress-Archive "$folder\*" "$out\$name-$version-portable-$processor.zip"
    $folders += "/D$processor=$folder"
}

& $iscc /Qp "/DLook=$work\look" @folders "/O$out" packaging\setup.iss

$sums = Get-ChildItem $out -File | Sort-Object Name | ForEach-Object {
    '{0}  {1}' -f (Get-FileHash $_.FullName -Algorithm SHA256).Hash.ToLower(), $_.Name
}
# With plain line ends, so that `sha256sum -c` reads it too.
[IO.File]::WriteAllText("$out\SHA256SUMS.txt", ($sums -join "`n") + "`n")
Get-ChildItem $out | ForEach-Object { '{0,10:N0}  {1}' -f $_.Length, $_.Name }
