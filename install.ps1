# Installs Satchel on Windows, or updates it, from release.smr.gg:
#
#   irm https://satchel.smr.gg/install.ps1 | iex
#
# Into %LOCALAPPDATA%\Programs\Satchel, with a Start menu shortcut. For this user, without
# administrator rights. Settings and history stay as they are. macOS and Linux have install.sh.
#
# Windows PowerShell 5.1 and PowerShell 7 alike, and under the Restricted execution policy a new
# PC has: `iex` isn't stopped by it, but modules written as scripts are (Expand-Archive).
#
# SATCHEL_CHANNEL: release channel to install from (default: stable; e.g. preview-<slug>).

# In a scope of its own: `iex` runs in the caller's session, whose settings stay as they were.
& {
    $ErrorActionPreference = 'Stop'
    $ProgressPreference = 'SilentlyContinue' # 5.1's progress bar slows a download many times over
    [Net.ServicePointManager]::SecurityProtocol = [Net.ServicePointManager]::SecurityProtocol -bor [Net.SecurityProtocolType]::Tls12
    $origin = 'https://satchel.smr.gg/release'

    if (-not [Environment]::Is64BitOperatingSystem) { throw 'Satchel needs 64-bit Windows.' }

    $channel = if ($env:SATCHEL_CHANNEL) { $env:SATCHEL_CHANNEL } else { 'stable' }
    if ($channel -notmatch '^[A-Za-z0-9._-]+$') { throw "Invalid SATCHEL_CHANNEL: $channel" }

    $manifestUrl = "$origin/desktop/$channel.json"
    $manifest = Invoke-RestMethod $manifestUrl -UseBasicParsing
    $version = [string]$manifest.version
    $target = $manifest.targets.'windows-x64'
    if (-not $version -or -not $target -or -not $target.url) {
        throw "Found no package for Windows at $manifestUrl"
    }
    $url = [string]$target.url
    if ($url -notlike "$origin/*") {
        throw "Refused download URL outside $origin/: $url"
    }
    $expectedSize = [int64]$target.size
    $expectedSha = ([string]$target.sha256).ToLowerInvariant()
    if ($expectedSize -le 0) { throw 'Invalid package size in manifest.' }
    if ($expectedSha -notmatch '^[0-9a-f]{64}$') { throw 'Invalid SHA-256 in manifest.' }

    $dir = Join-Path $env:LOCALAPPDATA 'Programs\Satchel'
    $exe = Join-Path $dir 'satchel.exe'
    $old = "$exe.old"
    $tmp = Join-Path ([IO.Path]::GetTempPath()) ('satchel-' + [Guid]::NewGuid())
    New-Item $tmp -ItemType Directory | Out-Null
    try {
        $zip = "$tmp\satchel.zip"
        Write-Host "Downloading Satchel $version ($url)"
        Invoke-WebRequest $url -OutFile $zip -UseBasicParsing

        # Verify exact size and SHA-256 using .NET BCL (works under Restricted policy on PS 5.1 & 7)
        # before extracting or modifying the installed app.
        $actualSize = (Get-Item -LiteralPath $zip).Length
        if ($actualSize -ne $expectedSize) {
            throw "Downloaded package size mismatch (got $actualSize bytes, expected $expectedSize)."
        }
        $sha256 = [System.Security.Cryptography.SHA256]::Create()
        try {
            $stream = [IO.File]::OpenRead($zip)
            try {
                $actualSha = ([BitConverter]::ToString($sha256.ComputeHash($stream)) -replace '-', '').ToLowerInvariant()
            } finally {
                $stream.Dispose()
            }
        } finally {
            $sha256.Dispose()
        }
        if ($actualSha -ne $expectedSha) {
            throw 'Downloaded package checksum mismatch.'
        }

        Add-Type -AssemblyName System.IO.Compression.FileSystem
        [IO.Compression.ZipFile]::ExtractToDirectory($zip, "$tmp\files")
        $files = (Get-ChildItem "$tmp\files" -Filter satchel.exe -Recurse | Select-Object -First 1).DirectoryName

        # A running program can be renamed but not overwritten. Satchel deletes satchel.exe.old
        # when it next starts, as after its own updates.
        New-Item $dir -ItemType Directory -Force | Out-Null
        if (Test-Path -LiteralPath $exe) {
            Remove-Item -LiteralPath $old -Force -ErrorAction SilentlyContinue
            if (Test-Path -LiteralPath $old) { throw 'Close every Satchel window, then run this again.' }
            Move-Item -LiteralPath $exe $old
        }
        try {
            Copy-Item "$files\*" $dir -Recurse -Force
        } catch {
            if (Test-Path -LiteralPath $old) { Move-Item -LiteralPath $old $exe -Force }
            throw
        }
        Remove-Item -LiteralPath $old -Force -ErrorAction SilentlyContinue
    } finally {
        Remove-Item -LiteralPath $tmp -Recurse -Force -ErrorAction SilentlyContinue
    }

    $shortcut = (New-Object -ComObject WScript.Shell).CreateShortcut((Join-Path ([Environment]::GetFolderPath('Programs')) 'Satchel.lnk'))
    $shortcut.TargetPath = $exe
    $shortcut.WorkingDirectory = $dir
    $shortcut.Save()

    Write-Host "Installed satchel $version`: $exe"
    if (Test-Path -LiteralPath $old) {
        Write-Host 'Satchel is open: close it and open it again to use this version.'
    } else {
        Write-Host 'Open it from the Start menu.'
    }
}
