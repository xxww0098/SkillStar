# Builds the Windows installer of SkillStar from the built skillstar.exe.
#
# Usage: scripts/release/windows-installer.ps1 -Binary <skillstar.exe> -Version <version> -OutDir <dir>
# Writes <OutDir>\SkillStar-<version>-windows-x64-setup.exe and prints its path.
#
# Needs Inno Setup 6 (ISCC.exe); installs it with Chocolatey when it is not
# found. The installer is not code signed (this repo has no certificate), so
# SmartScreen warns about an unknown publisher when it is run.
#
# The asset's name is what the About page's upgrade card looks for: ss-core's
# infra/release_check.rs names the same template, and a test there keeps the
# two in step. Change the name here and there together.

[CmdletBinding()]
param(
  [Parameter(Mandatory = $true)][string]$Binary,
  [Parameter(Mandatory = $true)][string]$Version,
  [Parameter(Mandatory = $true)][string]$OutDir
)

$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest

# The release asset's name; `{version}` is the product version.
$AssetTemplate = "SkillStar-{version}-windows-x64-setup.exe"

$ScriptDir = $PSScriptRoot
$RepoRoot = (Resolve-Path -LiteralPath (Join-Path $ScriptDir '..\..')).Path
$Icon = Join-Path $RepoRoot 'gui\nsh\assets\brand\skillstar.ico'
$License = Join-Path $RepoRoot 'LICENSE'
$Script = Join-Path $ScriptDir 'windows-installer.iss'

if ($Version -notmatch '^\d+\.\d+\.\d+$') {
  throw "windows-installer.ps1: version must be MAJOR.MINOR.PATCH, got '$Version'"
}
if (-not (Test-Path -LiteralPath $Binary -PathType Leaf)) {
  throw "windows-installer.ps1: $Binary is missing"
}
$Binary = (Resolve-Path -LiteralPath $Binary).Path
foreach ($required in @($Icon, $License, $Script)) {
  if (-not (Test-Path -LiteralPath $required -PathType Leaf)) {
    throw "windows-installer.ps1: $required is missing"
  }
}
if (-not (Test-Path -LiteralPath $OutDir)) {
  New-Item -ItemType Directory -Path $OutDir -Force | Out-Null
}
$OutDir = (Resolve-Path -LiteralPath $OutDir).Path

# skillstar.exe must carry what the root build.rs embeds: the icon (Explorer,
# the Start menu, Installed apps read it from the file) and the version
# properties. build.rs only warns when it cannot embed them, so a build
# without a resource compiler still succeeds. That is caught here, before an
# installer is made of such an executable.
function Assert-EmbeddedResources([string]$Path) {
  $bytes = [System.IO.File]::ReadAllBytes($Path)
  $pe = [BitConverter]::ToInt32($bytes, 0x3C)
  $sections = [BitConverter]::ToUInt16($bytes, $pe + 6)
  $optionalSize = [BitConverter]::ToUInt16($bytes, $pe + 20)
  $table = $pe + 24 + $optionalSize
  $resourceSize = 0
  for ($i = 0; $i -lt $sections; $i++) {
    $entry = $table + 40 * $i
    $name = [System.Text.Encoding]::ASCII.GetString($bytes, $entry, 8).TrimEnd([char]0)
    if ($name -eq '.rsrc') {
      $resourceSize = [BitConverter]::ToUInt32($bytes, $entry + 16)
    }
  }
  # The icon alone (gui/nsh/assets/brand/skillstar.ico, ten sizes up to 256 px) is some
  # 75 KB; the version properties alone are under 1 KB.
  if ($resourceSize -lt 32768) {
    throw "windows-installer.ps1: $Path has no icon embedded (its resource section is $resourceSize bytes); see the 'cargo:warning' lines of the ss-bin build script"
  }
  # Inno Setup pads the version strings of an installer it builds, so the
  # values are compared without the padding.
  $info = [System.Diagnostics.FileVersionInfo]::GetVersionInfo($Path)
  if ($info.ProductName.Trim() -ne 'SkillStar' -or $info.ProductVersion.Trim() -ne $Version) {
    throw "windows-installer.ps1: $Path says it is '$($info.ProductName.Trim()) $($info.ProductVersion.Trim())', not 'SkillStar $Version'"
  }
}

function Find-Compiler {
  $candidates = @((Join-Path $env:LOCALAPPDATA 'Programs\Inno Setup 6\ISCC.exe'))
  foreach ($programFiles in @($env:ProgramFiles, ${env:ProgramFiles(x86)})) {
    if ($programFiles) {
      $candidates += (Join-Path $programFiles 'Inno Setup 6\ISCC.exe')
    }
  }
  foreach ($candidate in $candidates) {
    if (Test-Path -LiteralPath $candidate -PathType Leaf) {
      return $candidate
    }
  }
  $onPath = Get-Command 'ISCC.exe' -ErrorAction SilentlyContinue
  if ($onPath) {
    return $onPath.Source
  }
  # GitHub's Windows runners have Chocolatey.
  $choco = Get-Command 'choco.exe' -ErrorAction SilentlyContinue
  if ($choco) {
    & $choco.Source install innosetup --yes --no-progress | Out-Host
    foreach ($candidate in $candidates) {
      if (Test-Path -LiteralPath $candidate -PathType Leaf) {
        return $candidate
      }
    }
  }
  throw 'windows-installer.ps1: Inno Setup 6 (ISCC.exe) was not found; install it from https://jrsoftware.org/isdl.php'
}

Assert-EmbeddedResources $Binary
$compiler = Find-Compiler

$staging = New-Item -ItemType Directory -Path (Join-Path ([System.IO.Path]::GetTempPath()) ('skillstar-installer-' + [guid]::NewGuid().ToString('N')))
try {
  # The licence the wizard shows, as the .txt Inno Setup reads.
  $licenseText = Join-Path $staging.FullName 'license.txt'
  Copy-Item -LiteralPath $License -Destination $licenseText

  $asset = $AssetTemplate.Replace('{version}', $Version)
  $outputBase = $asset -replace '\.exe$', ''
  # /Qp: errors and warnings only. /O: the output directory, whatever the
  # script's OutputDir says.
  & $compiler '/Qp' "/DAppVersion=$Version" "/DBinary=$Binary" "/DIcon=$Icon" `
    "/DLicenseFile=$licenseText" "/DOutputBase=$outputBase" "/O$OutDir" $Script | Out-Host
  if ($LASTEXITCODE -ne 0) {
    throw "windows-installer.ps1: ISCC.exe failed with exit code $LASTEXITCODE"
  }
}
finally {
  Remove-Item -LiteralPath $staging.FullName -Recurse -Force -ErrorAction SilentlyContinue
}

$installer = Join-Path $OutDir $asset
if (-not (Test-Path -LiteralPath $installer -PathType Leaf)) {
  throw "windows-installer.ps1: ISCC.exe reported success but $installer is missing"
}
$info = [System.Diagnostics.FileVersionInfo]::GetVersionInfo($installer)
if ($info.ProductName.Trim() -ne 'SkillStar' -or $info.ProductVersion.Trim() -ne $Version) {
  throw "windows-installer.ps1: the installer says it is '$($info.ProductName.Trim()) $($info.ProductVersion.Trim())', not 'SkillStar $Version'"
}
Write-Host "windows-installer.ps1: $asset is $([math]::Round((Get-Item -LiteralPath $installer).Length / 1MB, 1)) MB"

Write-Output $installer
