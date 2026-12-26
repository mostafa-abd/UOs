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

foreach ($part in 'Common.ps1', 'Programs.ps1') { . (Join-Path $PSScriptRoot $part) }

# --- Copying ------------------------------------------------------------------

function Format-LeftOut($List) { foreach ($one in $List) { "$($one.From) ($($one.Why))" } }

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
            cachesLeftOut = $found.Caches; leftOut = @(Format-LeftOut $found.LeftOut); failed = @(Format-LeftOut $failed)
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
            Write-Host "  $($place.What)$(if ($place.Guess) { ' (assumed)' }): $($place.From)"
        }
        if ($bundle.Folder) { Write-Host "  Program: $($bundle.Folder)" }
        elseif ($bundle.Way -eq 'linux') { Write-Host "  Program: the Linux version, $($bundle.Target)" }
        else { Write-Host "  Program: not copied. $($bundle.Advice)" }
        if ($bundle.Registry.Count) { Write-Host "  Registry: $($bundle.Registry.Count) keys" }
        if (-not $bundle.Data.Count) { Write-Host '  No data was found.' -ForegroundColor Yellow }
        if ($bundle.SignIn -eq 'again') { Write-Host '  You must sign in again, because Windows encrypts this sign-in for this computer only.' }
    }
    Write-Host "`nNothing was copied. Files in Documents and Saved Games, such as saved games, are transferred with your own files."
    return
}

$folder = $ExecutionContext.SessionState.Path.GetUnresolvedProviderPathFromPSPath($To).TrimEnd('\')
if ((Test-Path -LiteralPath $folder) -and (Get-ChildItem -LiteralPath $folder -Force | Select-Object -First 1)) {
    throw "The folder is not empty. Choose a new one: $folder"
}
$processes = @(Get-RunningProcess)
$running = @(foreach ($bundle in $bundles) {
    $names = @(Get-RunningName $bundle $processes)
    if ($names.Count) { "$($bundle.Name) ($($names -join ', '))" }
})
if ($running.Count) { throw "Close these programs first, because their data may be incomplete while they run: $($running -join '; ')" }

$need = 0L
foreach ($bundle in $bundles) {
    foreach ($path in @($bundle.Data | ForEach-Object { $_.Path }) + @($bundle.Folder | Where-Object { $_ })) {
        if (Test-Inside $folder $path) { throw "The copy cannot be created inside a folder that is copied: $path" }
        $need += (Get-FileList $path).Bytes
    }
}
$free = (New-Object IO.DriveInfo $folder.Substring(0, 2)).AvailableFreeSpace
if ($free -lt $need + 200MB) {
    throw "There is not enough space on $($folder.Substring(0, 2)): $(Format-Size $need) is required and $(Format-Size $free) is available."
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
    warning = 'This folder gives access to your accounts. Keep it private and delete it after the move.'
    windowsUser = Split-Path $env:USERPROFILE -Leaf; programs = $done
}
[IO.File]::WriteAllText("$folder\files.sha256", (($sums -join "`n") + "`n"), $utf8)
[IO.File]::WriteAllText("$folder\bundle.json", (ConvertTo-Json $result -Depth 8), $utf8)

$problems = @($done | ForEach-Object { $_.parts } | ForEach-Object {
    $_.failed
    if ($_.Contains('leftOut')) { $_.leftOut }
} | Where-Object { $_ })
Write-Host "`nCopied and verified: $($sums.Count) files, $(Format-Size $need)."
$cacheCount = ($done | ForEach-Object { $_.parts } | Where-Object { $_.Contains('cachesLeftOut') } |
    ForEach-Object { $_.cachesLeftOut } | Measure-Object -Sum).Sum
if ($cacheCount) { Write-Host "Cache folders that were omitted, because programs create them again: $cacheCount" }
if ($problems.Count) {
    Write-Host "Not copied: $($problems.Count)" -ForegroundColor Yellow
    foreach ($line in $problems) { Write-Host "  - $line" }
}
Write-Host 'This folder gives access to your accounts. Keep it private and delete it after the move.' -ForegroundColor Yellow
if ($done | ForEach-Object { $_.parts } | Where-Object { @($_.failed | Where-Object { $_ }).Count }) { exit 1 }
