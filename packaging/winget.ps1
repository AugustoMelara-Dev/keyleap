# Writes the three manifests that winget asks for, into target/package/winget,
# from what build.ps1 left in target/package/out. Sends nothing.
$ErrorActionPreference = 'Stop'
Set-Location (Split-Path $PSScriptRoot)

$facts = Get-Content 'target\package\look\facts.iss' -Raw
$name = [regex]::Match($facts, 'AppName "(.+?)"').Groups[1].Value
$version = [regex]::Match($facts, 'AppVersion "(.+?)"').Groups[1].Value
$setup = "$name-$version-setup.exe"
$hash = (Get-FileHash "target\package\out\$setup" -Algorithm SHA256).Hash
$repo = 'https://github.com/AugustoMelara-Dev/keyleap'
$id = "AugustoMelara.$name"
# Old enough for the winget that people have, and still accepted.
$schema = '1.10.0'

$files = @{
    "$id.yaml" = @"
# yaml-language-server: `$schema=https://aka.ms/winget-manifest.version.$schema.schema.json
PackageIdentifier: $id
PackageVersion: $version
DefaultLocale: en-US
ManifestType: version
ManifestVersion: $schema
"@
    "$id.installer.yaml" = @"
# yaml-language-server: `$schema=https://aka.ms/winget-manifest.installer.$schema.schema.json
PackageIdentifier: $id
PackageVersion: $version
MinimumOSVersion: 10.0.17763.0
InstallerType: inno
Scope: user
UpgradeBehavior: install
Installers:
- Architecture: x64
  InstallerUrl: $repo/releases/download/v$version/$setup
  InstallerSha256: $hash
- Architecture: arm64
  InstallerUrl: $repo/releases/download/v$version/$setup
  InstallerSha256: $hash
ManifestType: installer
ManifestVersion: $schema
"@
    "$id.locale.en-US.yaml" = @"
# yaml-language-server: `$schema=https://aka.ms/winget-manifest.defaultLocale.$schema.schema.json
PackageIdentifier: $id
PackageVersion: $version
PackageLocale: en-US
Publisher: Augusto Melara
PublisherUrl: https://github.com/AugustoMelara-Dev
PublisherSupportUrl: $repo/issues
PackageName: $name
PackageUrl: https://augustomelara-dev.github.io/keyleap/
License: MIT
LicenseUrl: $repo/blob/main/LICENSE
ShortDescription: Every button gets a letter. Type it and it's clicked.
Tags:
- accessibility
- keyboard
- mouse
- productivity
ReleaseNotesUrl: $repo/releases/tag/v$version
ManifestType: defaultLocale
ManifestVersion: $schema
"@
}

$out = 'target\package\winget'
New-Item -ItemType Directory -Force $out | Out-Null
foreach ($file in $files.Keys) {
    [IO.File]::WriteAllText("$PWD\$out\$file", ($files[$file] -replace "`r", '') + "`n")
    "wrote $file"
}
