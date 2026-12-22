<#
.SYNOPSIS
Copies programs from this Windows computer together with their data.

.DESCRIPTION
For each program you name, it copies into one folder:
  - its data: chats, projects, profiles, saves and settings
  - the program itself and its registry keys, when it has no Linux version

Nothing on this computer is changed or deleted. Every copy is read again and
compared with the original. A file that could not be copied is named at the
end, never skipped in silence.

migration/restore.mjs puts the folder in place on Universal OS.

The folder can open your accounts. Whoever has it can read your chats and
files, so keep it on an encrypted drive and delete it after the move.

.PARAMETER To
A new or empty folder for the copy, best on another drive.

.PARAMETER Program
Names as Windows shows them. Wildcards work: -Program 'Telegram*', 'VLC*'

.PARAMETER List
Shows what would be copied for every program, and copies nothing.

.PARAMETER MapFile
The list that says where each known program keeps its data.

.EXAMPLE
powershell -ExecutionPolicy RemoteSigned -File .\Copy-Programs.ps1 -List

.EXAMPLE
powershell -ExecutionPolicy RemoteSigned -Command ".\Copy-Programs.ps1 -Program 'Telegram*','VLC*' -To E:\move"
#>

#Requires -Version 5.1

[CmdletBinding(DefaultParameterSetName = 'Copy')]
param(
    [Parameter(Mandatory = $true, ParameterSetName = 'Copy')] [string] $To,
    [Parameter(Mandatory = $true, ParameterSetName = 'Copy')]
    [Parameter(ParameterSetName = 'List')] [string[]] $Program,
    [Parameter(Mandatory = $true, ParameterSetName = 'List')] [switch] $List,
    [string] $MapFile
)

Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'

. (Join-Path $PSScriptRoot 'Common.ps1')

$LongPath = '\\?\'  # allows long paths
$OnlineOnly = 0x441000  # offline, recall on open, recall on data access
$Link = 0x400

# Programs make these again by themselves.
$Caches = 'Cache', 'Code Cache', 'GPUCache', 'CachedData', 'CachedExtensionVSIXs', 'ShaderCache',
    'GrShaderCache', 'DawnCache', 'DawnGraphiteCache', 'DawnWebGPUCache', 'Crashpad', 'Crash Reports',
    'cache2', 'startupCache'

# --- What belongs to a program ------------------------------------------------

function Get-PlainName([string] $Name) {
    # "VLC media player 3.0 (x64)" and "vlc-media-player" are the same name.
    $plain = $Name -replace '\(.*?\)', '' -replace '\b(version|x64|x86|64-bit|32-bit)\b', ''
    $plain = $plain -replace '\sv?\d+(\.\d+)*\b', ''
    return ($plain -replace '[^\p{L}\p{N}+]', '').ToLowerInvariant()
}

function Get-ProgramNames($Item) {
    $names = @(Get-PlainName $Item.Name)
    if ($Item.Folder) {
        $names += Get-PlainName (Split-Path $Item.Folder -Leaf)
        foreach ($exe in Get-ChildItem -LiteralPath $Item.Folder -Filter '*.exe' -File -ErrorAction SilentlyContinue) {
            $names += Get-PlainName $exe.BaseName
        }
    }
    # Names that many programs use would find the folders of others.
    $common = 'app', 'bin', 'setup', 'update', 'updater', 'launcher', 'uninstall', 'uninst', 'unins000',
        'helper', 'microsoft', 'windows', 'google', 'common', 'temp', 'programs', 'packages', 'python', 'java', 'node'
    return $names | Where-Object { $_.Length -gt 2 -and $common -notcontains $_ } | Sort-Object -Unique
}

function Test-Inside([string] $Path, [string] $Folder) {
    return "$Path\".StartsWith("$($Folder.TrimEnd('\'))\", 'OrdinalIgnoreCase')
}

# For programs that are not in the list: folders with the name of the program, in the places
# where Windows programs keep data. Marked as a guess.
function Find-DataFolder($Item) {
    # Windows gives each program from its store one folder for all its data.
    if ($Item.Kind -eq 'store') {
        $path = "$env:LOCALAPPDATA\Packages\$($Item.Family)"
        if (Test-Path -LiteralPath $path) {
            [pscustomobject]@{
                Path = $path; From = "%LOCALAPPDATA%\Packages\$($Item.Family)"; To = $null; What = 'Data'; Guess = $false
            }
        }
        return
    }
    $names = @(Get-ProgramNames $Item)
    $publisher = Get-PlainName $Item.Publisher
    $roots = [ordered]@{
        '%APPDATA%' = $env:APPDATA
        '%LOCALAPPDATA%' = $env:LOCALAPPDATA
        '%USERPROFILE%\AppData\LocalLow' = "$env:USERPROFILE\AppData\LocalLow"
        '%PROGRAMDATA%' = $env:ProgramData
    }
    foreach ($root in $roots.Keys) {
        foreach ($folder in Get-ChildItem -LiteralPath $roots[$root] -Directory -ErrorAction SilentlyContinue) {
            $plain = Get-PlainName $folder.Name
            $found = @()
            if ($names -contains $plain) { $found = @($folder) }
            elseif ($publisher -and $publisher.StartsWith($plain) -and $plain.Length -gt 2) {
                $found = @(Get-ChildItem -LiteralPath $folder.FullName -Directory -ErrorAction SilentlyContinue |
                    Where-Object { $names -contains (Get-PlainName $_.Name) })
            }
            foreach ($match in $found) {
                [pscustomobject]@{
                    Path = $match.FullName; From = $root + $match.FullName.Substring($roots[$root].Length)
                    To = $null; What = 'Data'; Guess = $true
                }
            }
        }
    }
}

function Find-RegistryKey($Item) {
    $names = @(Get-ProgramNames $Item)
    $publisher = Get-PlainName $Item.Publisher
    foreach ($root in 'HKCU\Software', 'HKLM\Software', 'HKLM\Software\WOW6432Node') {
        $keys = Get-ChildItem -LiteralPath "Registry::$root" -ErrorAction SilentlyContinue
        foreach ($key in $keys) {
            $plain = Get-PlainName $key.PSChildName
            if ($names -contains $plain) { "$root\$($key.PSChildName)"; continue }
            if ($publisher -and $publisher.StartsWith($plain) -and $plain.Length -gt 2) {
                Get-ChildItem -LiteralPath "Registry::$root\$($key.PSChildName)" -ErrorAction SilentlyContinue |
                    Where-Object { $names -contains (Get-PlainName $_.PSChildName) } |
                    ForEach-Object { "$root\$($key.PSChildName)\$($_.PSChildName)" }
            }
        }
    }
}

function Get-Bundle($Known, [string[]] $Services) {
    $item = $Known.Program
    $rule = $Known.Rule
    $way = $(if ($rule) { $rule.way } else { 'unknown' })
    $data = @(Get-KnownData $rule)
    # A Linux version only understands the data the list knows about.
    if ($way -ne 'linux') {
        foreach ($guess in Find-DataFolder $item) {
            $known = $data | Where-Object { (Test-Inside $guess.Path $_.Path) -or (Test-Inside $_.Path $guess.Path) }
            if (-not $known) { $data += $guess }
        }
    }
    $advice, $why = Get-CopyAdvice $item $Services
    $takeProgram = $way -ne 'linux' -and $advice -in 'try', 'unlikely'
    if ($takeProgram) {
        # Data inside the folder of the program comes along with it, and the other way around.
        $data = @($data | Where-Object { -not (Test-Inside $_.Path $item.Folder) })
        if ($data | Where-Object { Test-Inside $item.Folder $_.Path }) { $takeProgram = $false }
    }
    [pscustomobject]@{
        Id = $(if ($rule) { $rule.id } else { ($item.Name -replace '[^A-Za-z0-9]+', '-').Trim('-').ToLowerInvariant() })
        Name = $item.Name; Version = $item.Version; Way = $way
        Target = $(if ($rule) { $rule.target } else { $null })
        SignIn = $(if ($rule -and $rule.PSObject.Properties['signIn']) { $rule.signIn } else { 'unknown' })
        Folder = $(if ($takeProgram) { $item.Folder } else { $null })
        InstallFolder = $item.Folder
        Advice = $why
        Data = $data
        Registry = @(if ($way -ne 'linux') { Find-RegistryKey $item | Sort-Object -Unique })
    }
}

# --- Copying ------------------------------------------------------------------

# Every file under a path, without opening any. Says what it leaves out.
function Get-FileList([string] $Path, [bool] $WithCaches) {
    $result = [pscustomobject]@{
        Files = New-Object Collections.Generic.List[object]; Bytes = 0L
        LeftOut = New-Object Collections.Generic.List[string]; Caches = 0
    }
    if (Test-Path -LiteralPath $Path -PathType Leaf) {
        $file = New-Object IO.FileInfo ($LongPath + $Path)
        $result.Files.Add($file)
        $result.Bytes = $file.Length
        return $result
    }
    $queue = New-Object 'Collections.Generic.Stack[string]'
    $queue.Push($LongPath + $Path)
    while ($queue.Count -gt 0) {
        $current = $queue.Pop()
        try {
            foreach ($entry in (New-Object IO.DirectoryInfo $current).EnumerateFileSystemInfos()) {
                $bits = [int] $entry.Attributes
                $name = $entry.FullName.Substring($LongPath.Length)
                if ($bits -band $OnlineOnly) { $result.LeftOut.Add("$name (only online)") }
                elseif ($bits -band $Link) { $result.LeftOut.Add("$name (a link)") }
                elseif ($entry -is [IO.DirectoryInfo]) {
                    if (-not $WithCaches -and $Caches -contains $entry.Name) { $result.Caches++ } else { $queue.Push($entry.FullName) }
                } else {
                    $result.Files.Add($entry)
                    $result.Bytes += $entry.Length
                }
            }
        } catch { $result.LeftOut.Add("$($current.Substring($LongPath.Length)) (could not be read)") }
    }
    return $result
}

function Get-StreamHash([IO.Stream] $Stream) {
    $sha = [Security.Cryptography.SHA256]::Create()
    try { return ([BitConverter]::ToString($sha.ComputeHash($Stream)) -replace '-', '').ToLowerInvariant() }
    finally { $sha.Dispose() }
}

function Get-Hash([string] $Path) {
    # Programs may keep a file open, but one that is being written is not safe to copy.
    $stream = New-Object IO.FileStream $Path, 'Open', 'Read', 'Read'
    try { return Get-StreamHash $stream } finally { $stream.Dispose() }
}

function Copy-Tree([string] $From, $Files, [string] $Folder, [string] $Inside, $Sums) {
    $failed = New-Object Collections.Generic.List[string]
    $isFile = Test-Path -LiteralPath $From -PathType Leaf
    foreach ($file in $Files) {
        $plain = $file.FullName.Substring($LongPath.Length)
        $relative = $(if ($isFile) { $file.Name } else { $plain.Substring($From.TrimEnd('\').Length + 1) })
        $target = "$LongPath$Folder\$Inside\$relative"
        try {
            [void] [IO.Directory]::CreateDirectory([IO.Path]::GetDirectoryName($target))
            $before = Get-Hash $file.FullName
            [IO.File]::Copy($file.FullName, $target, $false)
            if ((Get-Hash $target) -ne $before) { throw 'The copy is not the same as the original.' }
            $name = "$Inside\$relative".Replace('\', '/')
            $Sums.Add("$before  $name")
        } catch {
            if ([IO.File]::Exists($target)) { [IO.File]::Delete($target) }
            $failed.Add("$plain ($($_.Exception.GetBaseException().Message))")
        }
    }
    return , $failed
}

function Copy-Bundle($Bundle, [string] $Folder, $Sums) {
    $parts = New-Object Collections.Generic.List[object]
    $places = @($Bundle.Data)
    if ($Bundle.Folder) {
        $places += [pscustomobject]@{ Path = $Bundle.Folder; From = $Bundle.Folder; To = $null; What = 'Program'; Guess = $false }
    }
    $number = 0
    foreach ($place in $places) {
        $number++
        $inside = "$($Bundle.Id)\$number"
        $isProgram = $place.What -eq 'Program'
        $found = Get-FileList $place.Path $isProgram
        $isFile = Test-Path -LiteralPath $place.Path -PathType Leaf
        [void] [IO.Directory]::CreateDirectory("$LongPath$Folder\$inside")
        $failed = Copy-Tree $place.Path $found.Files $Folder $inside $Sums
        $parts.Add([ordered]@{
            kind = $(if ($isProgram) { 'program' } else { 'data' })
            what = $place.What; guess = $place.Guess
            path = $inside.Replace('\', '/')
            from = $place.From; windowsPath = $place.Path; to = $place.To; file = $isFile
            files = $found.Files.Count - $failed.Count; bytes = $found.Bytes
            cachesLeftOut = $found.Caches; leftOut = @($found.LeftOut); failed = @($failed)
        })
    }
    $number = 0
    foreach ($key in $Bundle.Registry) {
        $number++
        $inside = "$($Bundle.Id)\registry-$number.reg"
        [void] [IO.Directory]::CreateDirectory("$LongPath$Folder\$($Bundle.Id)")
        & "$env:SystemRoot\System32\reg.exe" export $key "$Folder\$inside" /y | Out-Null
        $ok = $LASTEXITCODE -eq 0
        if ($ok) { $Sums.Add("$(Get-Hash "$Folder\$inside")  $($inside.Replace('\', '/'))") }
        $parts.Add([ordered]@{
            kind = 'registry'; what = 'Registry'; guess = $true; path = $inside.Replace('\', '/')
            from = $key; to = $null; failed = @($(if (-not $ok) { "$key (could not be exported)" }))
        })
    }
    [ordered]@{
        id = $Bundle.Id; name = $Bundle.Name; version = $Bundle.Version; way = $Bundle.Way
        target = $Bundle.Target; signIn = $Bundle.SignIn; parts = $parts.ToArray()
    }
}

function Get-RunningName($Bundle) {
    if (-not $Bundle.InstallFolder) { return }
    # A single settings file is safe to copy while the program runs.
    $folders = @($Bundle.Data | Where-Object { Test-Path -LiteralPath $_.Path -PathType Container })
    if (-not $Bundle.Folder -and -not $folders.Count) { return }
    Get-Process | Where-Object { $_.Path -and (Test-Inside $_.Path $Bundle.InstallFolder) } |
        ForEach-Object { $_.ProcessName } | Sort-Object -Unique
}

# --- Main ---------------------------------------------------------------------

if (-not $MapFile) { $MapFile = Join-Path $PSScriptRoot '..\app-map.json' }
$map = Read-ProgramMap $MapFile
$services = @(Get-ServicePath)
$chosen = @(Get-KnownProgram $map | Where-Object {
    $name = $_.Program.Name
    -not $_.IsPart -and (-not $Program -or ($Program | Where-Object { $name -like $_ }))
})
if ($chosen.Count -eq 0) { throw "No installed program has this name: $($Program -join ', ')" }

# Stay out of the way of whatever else is running.
try { (Get-Process -Id $PID).PriorityClass = 'BelowNormal' } catch { Write-Verbose "$_" }

$bundles = @($chosen | ForEach-Object { Get-Bundle $_ $services })

if ($List) {
    foreach ($bundle in $bundles) {
        Write-Host "`n$($bundle.Name)" -ForegroundColor Cyan
        foreach ($place in $bundle.Data) {
            Write-Host "  $($place.What)$(if ($place.Guess) { ' (a guess)' }): $($place.From)"
        }
        if ($bundle.Folder) { Write-Host "  Program: $($bundle.Folder)" }
        elseif ($bundle.Way -eq 'linux') { Write-Host "  Program: the Linux version, $($bundle.Target)" }
        else { Write-Host "  Program: not copied. $($bundle.Advice)" }
        if ($bundle.Registry.Count) { Write-Host "  Registry: $($bundle.Registry.Count) keys" }
        if (-not $bundle.Data.Count) { Write-Host '  No data was found.' -ForegroundColor Yellow }
        if ($bundle.SignIn -eq 'again') { Write-Host '  You sign in again: Windows encrypts this login for this computer only.' }
    }
    Write-Host "`nNothing was copied. Files in Documents and Saved Games, such as saved games, move with your own files."
    return
}

$folder = $ExecutionContext.SessionState.Path.GetUnresolvedProviderPathFromPSPath($To).TrimEnd('\')
if ((Test-Path -LiteralPath $folder) -and (Get-ChildItem -LiteralPath $folder -Force | Select-Object -First 1)) {
    throw "The folder is not empty. Choose a new one: $folder"
}
$running = @(foreach ($bundle in $bundles) {
    $names = @(Get-RunningName $bundle)
    if ($names.Count) { "$($bundle.Name) ($($names -join ', '))" }
})
if ($running.Count) { throw "Close these programs first, or their data may be copied half written: $($running -join '; ')" }

$need = 0L
foreach ($bundle in $bundles) {
    foreach ($path in @($bundle.Data | ForEach-Object { $_.Path }) + @($bundle.Folder | Where-Object { $_ })) {
        if (Test-Inside $folder $path) { throw "The copy cannot go inside a folder that is being copied: $path" }
        $need += (Get-FileList $path).Bytes
    }
}
$free = (New-Object IO.DriveInfo $folder.Substring(0, 2)).AvailableFreeSpace
if ($free -lt $need + 200MB) {
    throw "There is not enough space on $($folder.Substring(0, 2)): $(Format-Size $need) is needed and $(Format-Size $free) is free."
}

[void] [IO.Directory]::CreateDirectory($folder)
$sums = New-Object Collections.Generic.List[string]
$utf8 = New-Object Text.UTF8Encoding $false
$done = @(foreach ($bundle in $bundles) {
    Write-Host "Copying $($bundle.Name)"
    Copy-Bundle $bundle $folder $sums
})
$result = [ordered]@{
    format = 1; createdAt = (Get-Date).ToUniversalTime().ToString('yyyy-MM-ddTHH:mm:ssZ')
    warning = 'This folder can open your accounts. Keep it private and delete it after the move.'
    windowsUser = Split-Path $env:USERPROFILE -Leaf; programs = $done
}
[IO.File]::WriteAllText("$folder\files.sha256", (($sums -join "`n") + "`n"), $utf8)
[IO.File]::WriteAllText("$folder\bundle.json", (ConvertTo-Json $result -Depth 8), $utf8)

$problems = @($done | ForEach-Object { $_.parts } | ForEach-Object {
    $_.failed
    if ($_.Contains('leftOut')) { $_.leftOut }
} | Where-Object { $_ })
Write-Host "`nCopied and compared: $($sums.Count) files, $(Format-Size $need)."
$cacheCount = ($done | ForEach-Object { $_.parts } | Where-Object { $_.Contains('cachesLeftOut') } |
    ForEach-Object { $_.cachesLeftOut } | Measure-Object -Sum).Sum
if ($cacheCount) { Write-Host "Cache folders left out, because programs make them again: $cacheCount" }
if ($problems.Count) {
    Write-Host "Not copied: $($problems.Count)" -ForegroundColor Yellow
    foreach ($line in $problems) { Write-Host "  - $line" }
}
Write-Host 'This folder can open your accounts. Keep it private and delete it after the move.' -ForegroundColor Yellow
if ($done | ForEach-Object { $_.parts } | Where-Object { @($_.failed | Where-Object { $_ }).Count }) { exit 1 }
