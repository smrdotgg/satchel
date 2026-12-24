# Installs Satchel on Windows, or updates it, from its newest release on GitHub:
#
#   irm https://raw.githubusercontent.com/smrdotgg/satchel/main/install.ps1 | iex
#
# Into %LOCALAPPDATA%\Programs\Satchel, with a Start menu shortcut. For this user, without
# administrator rights. Settings and history stay as they are. macOS and Linux have install.sh.
#
# Windows PowerShell 5.1 and PowerShell 7 alike, and under the Restricted execution policy a new
# PC has: `iex` isn't stopped by it, but modules written as scripts are (Expand-Archive).
#
# SATCHEL_GITHUB_TOKEN: sent to GitHub's API with the one question asked there. Only CI needs it,
# where many machines share an address and its hourly limit.

# In a scope of its own: `iex` runs in the caller's session, whose settings stay as they were.
& {
    $ErrorActionPreference = 'Stop'
    $ProgressPreference = 'SilentlyContinue' # 5.1's progress bar slows a download many times over
    [Net.ServicePointManager]::SecurityProtocol = [Net.ServicePointManager]::SecurityProtocol -bor [Net.SecurityProtocolType]::Tls12
    $repo = 'smrdotgg/satchel'

    if (-not [Environment]::Is64BitOperatingSystem) { throw 'Satchel needs 64-bit Windows.' }

    # The highest version, not the first in the list, skipping tags that aren't versions
    # (previews). GitHub's own "latest release" leaves out alphas, so far all of them.
    $headers = @{}
    if ($env:SATCHEL_GITHUB_TOKEN) { $headers.Authorization = "Bearer $env:SATCHEL_GITHUB_TOKEN" }
    $releases = Invoke-RestMethod "https://api.github.com/repos/$repo/releases" -Headers $headers -UseBasicParsing
    $url = $null
    $version = $null
    $best = ''
    foreach ($release in $releases) {
        if ($release.tag_name -notmatch '^v(\d+)\.(\d+)\.(\d+)(?:-([0-9A-Za-z.-]+))?$') { continue }
        $key = '{0:d5}{1:d5}{2:d5}' -f [int]$Matches[1], [int]$Matches[2], [int]$Matches[3]
        $pre = $Matches[4]
        if ($pre) {
            foreach ($part in $pre.Split('.')) {
                $key += '.' + $(if ($part -match '^\d+$') { '{0:d9}' -f [int]$part } else { $part })
            }
        } else {
            $key += '~' # 0.1.0 comes after 0.1.0-alpha.9
        }
        $asset = $release.assets | Where-Object { $_.name -like 'satchel-*-windows-x86_64.zip' } | Select-Object -First 1
        if ($asset -and [string]::CompareOrdinal($key, $best) -gt 0) {
            $best = $key
            $url = $asset.browser_download_url
            $version = $release.tag_name.Substring(1)
        }
    }
    if (-not $url) { throw "Found no package for Windows at https://github.com/$repo/releases" }

    $dir = Join-Path $env:LOCALAPPDATA 'Programs\Satchel'
    $exe = Join-Path $dir 'satchel.exe'
    $old = "$exe.old"
    $tmp = Join-Path ([IO.Path]::GetTempPath()) ('satchel-' + [Guid]::NewGuid())
    New-Item $tmp -ItemType Directory | Out-Null
    try {
        Write-Host "Downloading $url"
        Invoke-WebRequest $url -OutFile "$tmp\satchel.zip" -UseBasicParsing
        Add-Type -AssemblyName System.IO.Compression.FileSystem
        [IO.Compression.ZipFile]::ExtractToDirectory("$tmp\satchel.zip", "$tmp\files")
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
