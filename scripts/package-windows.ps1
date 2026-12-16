param(
    [Parameter(Mandatory)]
    [ValidatePattern('^(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)$')]
    [string] $Version,

    [Parameter(Mandatory)]
    [string] $Executable,

    [Parameter(Mandatory)]
    [string] $OutputDirectory
)

$ErrorActionPreference = 'Stop'

$binary = (Get-Item -LiteralPath $Executable).FullName
$license = Join-Path (Split-Path -Parent $PSScriptRoot) 'LICENSE'
$null = New-Item -ItemType Directory -Force -Path $OutputDirectory
$archiveName = "tuskmanager-$Version-windows-x64.zip"
$archive = Join-Path $OutputDirectory $archiveName

Compress-Archive -LiteralPath @($binary, $license) -DestinationPath $archive -Force
$hash = (Get-FileHash -LiteralPath $archive -Algorithm SHA256).Hash.ToLowerInvariant()
Set-Content -LiteralPath "$archive.sha256" -Value "$hash  $archiveName" -Encoding ascii -NoNewline
