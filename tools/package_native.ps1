$ErrorActionPreference = 'Stop'

$repo = (Resolve-Path (Join-Path $PSScriptRoot '..')).Path
$manifest = Join-Path $repo 'native\Cargo.toml'
$cargoToml = Get-Content -LiteralPath $manifest -Raw
if ($cargoToml -notmatch '(?m)^version\s*=\s*"([0-9]+\.[0-9]+\.[0-9]+)"') {
    throw 'Could not read package version from native/Cargo.toml'
}
$version = $Matches[1]
$releaseDir = Join-Path $repo ("dist\releases\v{0}" -f $version)
$zipPath = Join-Path $repo ("dist\TokenTally-v{0}.zip" -f $version)
if ((Test-Path -LiteralPath $releaseDir) -or (Test-Path -LiteralPath $zipPath)) {
    throw "Release output already exists; refusing to overwrite: $releaseDir or $zipPath"
}

$env:PATH = "$env:USERPROFILE\.cargo\bin;$env:LOCALAPPDATA\Temp\binutils\mingw64\bin;$env:PATH"
Push-Location (Join-Path $repo 'native')
try {
    & cargo build --release --offline --locked
    if ($LASTEXITCODE -ne 0) { throw "Cargo release build failed ($LASTEXITCODE)" }
} finally {
    Pop-Location
}

$builtExe = Join-Path $repo 'native\target\release\tokentally.exe'
if (-not (Test-Path -LiteralPath $builtExe -PathType Leaf)) { throw "Missing release exe: $builtExe" }
$versionOutput = (& $builtExe --version 2>&1 | Out-String).Trim()
if ($LASTEXITCODE -ne 0 -or $versionOutput -ne "TokenTally v$version") {
    throw "Version self-check failed: $versionOutput"
}
& $builtExe --selftest
if ($LASTEXITCODE -ne 0) { throw "Exe self-test failed ($LASTEXITCODE)" }

$null = New-Item -ItemType Directory -Path $releaseDir
$packageExe = Join-Path $releaseDir 'TokenTally.exe'
Copy-Item -LiteralPath $builtExe -Destination $packageExe
Compress-Archive -LiteralPath $packageExe -DestinationPath $zipPath -CompressionLevel Optimal

$dirFiles = @(Get-ChildItem -LiteralPath $releaseDir -File -Force)
if ($dirFiles.Count -ne 1 -or $dirFiles[0].Name -ne 'TokenTally.exe') {
    throw 'Release directory must contain only TokenTally.exe'
}
Add-Type -AssemblyName System.IO.Compression.FileSystem
$archive = [System.IO.Compression.ZipFile]::OpenRead($zipPath)
try {
    $entries = @($archive.Entries)
    if ($entries.Count -ne 1 -or $entries[0].FullName -ne 'TokenTally.exe') {
        throw 'Release ZIP must contain only TokenTally.exe at its root'
    }
} finally {
    $archive.Dispose()
}

$exeHash = (Get-FileHash -LiteralPath $packageExe -Algorithm SHA256).Hash
$zipHash = (Get-FileHash -LiteralPath $zipPath -Algorithm SHA256).Hash
Write-Output "Version: v$version"
Write-Output "EXE: $packageExe ($((Get-Item -LiteralPath $packageExe).Length) bytes) SHA256 $exeHash"
Write-Output "ZIP: $zipPath ($((Get-Item -LiteralPath $zipPath).Length) bytes) SHA256 $zipHash"
Write-Output 'Release directory files: 1; ZIP entries: 1'
