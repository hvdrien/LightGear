<#
.SYNOPSIS
    Writes the winget manifests for a published LightGear release.

.DESCRIPTION
    Downloads nothing: reads the SHA-256 published next to the release executable and
    fills the three manifest files winget expects (version, installer, default locale)
    under packaging/winget/out/<version>/. Submit them to microsoft/winget-pkgs, see
    docs/releasing.md.

.EXAMPLE
    ./packaging/winget/make-manifests.ps1 -Version 0.1.0
#>
param(
    [Parameter(Mandatory)] [string] $Version,
    [string] $Repo = "hvdrien/LightGear",
    [string] $Publisher = "hvdrien"
)

$ErrorActionPreference = "Stop"
$id = "$Publisher.LightGear"
$base = "https://github.com/$Repo/releases/download/v$Version"
$sha = ((Invoke-RestMethod "$base/lightgear.exe.sha256") -split '\s+')[0].ToUpper()
if ($sha -notmatch '^[0-9A-F]{64}$') { throw "Unexpected checksum file content." }

$out = Join-Path $PSScriptRoot "out/$Version"
New-Item -ItemType Directory -Force $out | Out-Null
$schema = "1.6.0"
$utf8 = New-Object System.Text.UTF8Encoding $false
function Write-Manifest([string] $Name, [string] $Text) { [IO.File]::WriteAllText((Join-Path $out $Name), $Text, $utf8) }

Write-Manifest "$id.yaml" @"
# yaml-language-server: `$schema=https://aka.ms/winget-manifest.version.$schema.schema.json
PackageIdentifier: $id
PackageVersion: $Version
DefaultLocale: en-US
ManifestType: version
ManifestVersion: $schema
"@

Write-Manifest "$id.installer.yaml" @"
# yaml-language-server: `$schema=https://aka.ms/winget-manifest.installer.$schema.schema.json
PackageIdentifier: $id
PackageVersion: $Version
InstallerType: portable
Commands:
  - lightgear
MinimumOSVersion: 10.0.19041.0
Installers:
  - Architecture: x64
    InstallerUrl: $base/lightgear.exe
    InstallerSha256: $sha
ManifestType: installer
ManifestVersion: $schema
"@

Write-Manifest "$id.locale.en-US.yaml" @"
# yaml-language-server: `$schema=https://aka.ms/winget-manifest.defaultLocale.$schema.schema.json
PackageIdentifier: $id
PackageVersion: $Version
PackageLocale: en-US
Publisher: $Publisher
PublisherUrl: https://github.com/$Publisher
PackageName: LightGear
PackageUrl: https://github.com/$Repo
License: GPL-3.0-or-later
LicenseUrl: https://github.com/$Repo/blob/main/LICENSE
ShortDescription: Tiny tray app for Razer mice and Logitech keyboards, without Synapse or G HUB.
Description: Battery, DPI, polling rate, sleep timer, keyboard lighting and per-game lighting profiles in one 350 KB executable, with no services, no account and no network access.
Tags:
  - razer
  - logitech
  - mouse
  - keyboard
  - rgb
  - tray
ReleaseNotesUrl: https://github.com/$Repo/releases/tag/v$Version
ManifestType: defaultLocale
ManifestVersion: $schema
"@

Write-Host "Manifests written to $out"
