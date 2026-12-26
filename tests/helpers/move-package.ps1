# Makes a small made-up computer in the folder $Root and packs it once for each word in $Case, for tests/move-package.test.js.
param([string] $Root, [string] $Case)

Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'
$tools = Join-Path $PSScriptRoot '..\..\migration\windows'
foreach ($part in 'Common', 'Programs', 'Move-Files', 'Move-Package') { . (Join-Path $tools "$part.ps1") }

$c = "$Root\c"; $e = "$Root\e"; $me = "$c\Users\Name"
$env:USERPROFILE = $me; $env:APPDATA = "$me\AppData\Roaming"; $env:LOCALAPPDATA = "$me\AppData\Local"; $env:ProgramData = "$c\ProgramData"
$edge = "$me\AppData\Local\Microsoft\Edge\User Data\Default"
$made = [ordered]@{
    "$me\Documents\letter.txt" = 'dear'; "$me\Documents\old\note.txt" = 'old'; "$me\Documents\old\.npmrc" = 'secret-npm'
    "$me\Downloads\film.txt" = 'film'; "$me\Work\plan.txt" = 'plan'; "$me\.tool\settings" = 'x'; "$me\NTUSER.DAT" = 'x'
    "$c\holiday.mp4" = 'video'; "$c\Old stuff\a.txt" = 'a'; "$c\Old stuff\b.txt" = 'bb'; "$c\pagefile.sys" = 'x'; "$c\Windows\w.dll" = 'x'
    "$c\Games\Castle\castle.exe" = 'game'; "$c\Games\notes.txt" = 'mine'; "$c\Program Files\Lost\lost.exe" = 'x'
    "$c\Program Files\Notes\notes.exe" = 'program'; "$c\Program Files\Common Files\x" = 'x'
    "$e\Series\one.txt" = 'one'; "$edge\Bookmarks" = 'marks'; "$edge\Local Storage\leveldb\1.log" = 'local'
    "$edge\IndexedDB\site\2.log" = 'db'; "$edge\Network\Cookies" = 'secret-cookie'
    "$me\AppData\Roaming\Telegram Desktop\tdata\key" = 'secret-telegram'; "$me\AppData\Roaming\Notes\open.xml" = 'open'
    "$me\AppData\Roaming\Notes\Network\Cookies" = 'secret-notes'; "$me\AppData\Roaming\Notes\Cache\big" = 'cache'
}
foreach ($path in $made.Keys) {
    [void] [IO.Directory]::CreateDirectory((Split-Path $path))
    [IO.File]::WriteAllText($path, $made[$path])
}
[void] (New-Item -ItemType Junction -Path "$c\Old stuff\link" -Target "$c\Windows")

$map = Read-ProgramMap (Join-Path $tools '..\app-map.json')
$rule = { param($Id) $map.programs | Where-Object { $_.id -eq $Id } }
function Get-ServicePath { }
function Find-RegistryKey { }
function Get-KnownProgram {
    $list = @(
        @('Castle', 'desktop', "$c\Games\Castle", $null), @('Microsoft Edge', 'desktop', "$c\Program Files\Edge", 'edge'),
        @('Notes', 'desktop', "$c\Program Files\Notes", $null), @('Telegram Desktop', 'desktop', $null, 'telegram'),
        @(([string] [char] 0x633 + [char] 0x646), 'desktop', $null, $null), @('Big Game', 'desktop', "$e\Big", $null),
        @('VLC media player', 'desktop', $null, 'vlc'), @('ShareX', 'desktop', $null, 'sharex')
    )
    foreach ($one in $list) {
        [pscustomobject]@{
            Program = [pscustomobject]@{ Name = $one[0]; Version = '1'; Kind = $one[1]; Folder = $one[2]; Publisher = '' }
            IsPart = $false; Rule = $(if ($one[3]) { & $rule $one[3] } else { $null })
        }
    }
}
[void] [IO.Directory]::CreateDirectory("$c\Program Files\Edge"); [void] [IO.Directory]::CreateDirectory("$e\Big")
[IO.File]::WriteAllText("$e\Big\big.exe", 'big')

$programs = @(Get-MoveProgram $map)
$owned = @{}
foreach ($item in $programs) { foreach ($folder in $item.Folders) { $owned[$folder] = $item.Name } }
$personal = @(
    [pscustomobject]@{ Name = 'Documents'; Path = "$me\Documents" }, [pscustomobject]@{ Name = 'Downloads'; Path = "$me\Downloads" }
)
$paths = @($personal | ForEach-Object { $_.Path })
$rows = @(Get-FileTree $c $me @($c, $e) $personal $owned)
$row = { param($Path) $rows | Where-Object { $_.Path -eq $Path } }

# The decisions: documents yes, the old ones twice, downloads no, one of two files in a folder.
$documents = & $row "$me\Documents"
Open-FileNode $documents $owned $paths
Set-Decision $documents $true
Set-Decision ($documents.Children | Where-Object { $_.Name -eq 'old' }) $true
Set-Decision (& $row "$me\Downloads") $false
$stuff = & $row "$c\Old stuff"
Open-FileNode $stuff $owned $paths
Set-Decision ($stuff.Children | Where-Object { $_.Name -eq 'a.txt' }) $false
Set-Decision ($stuff.Children | Where-Object { $_.Name -eq 'b.txt' }) $true
Set-Decision (& $row "$c\holiday.mp4") $true
$files = @(Get-FileChoice $rows $owned $paths)
foreach ($node in $files) { Measure-FileNode $node $paths { $false } }
$programs | Where-Object { $_.Id -eq 'vlc' } | ForEach-Object { $_.Keep = $false; $_.Decided = $true }

$plain = ${function:Get-RunningName}
$least = $Spare
$results = foreach ($kind in $Case -split ',') {
    $signIn = "$Root\$kind.uosmove"
    [IO.File]::WriteAllText($signIn, $(if ($kind -eq 'badfile') { 'x' * 80 } else { 'UOSMOVE1' + ('x' * 80) }))
    $move = @{
        Programs = $programs; Files = $files; SignIns = @{ edge = $signIn }; System = $c; User = $me
        Folder = "$Root\$kind\Universal OS Move"; Trial = $kind -eq 'trial'
    }
    ${function:Get-RunningName} = $(if ($kind -eq 'running') { { param($Bundle) if ($Bundle.Name -eq 'Notes') { 'notes' } } } else { $plain })
    $Spare = $(if ($kind -eq 'full') { 1PB } else { $least })
    if ($kind -eq 'inside') { $move.Trial = $true; $move.Folder = "$me\Documents\out" }
    if ($kind -eq 'used') { [void] [IO.Directory]::CreateDirectory($move.Folder); [IO.File]::WriteAllText("$($move.Folder)\mine", 'x') }
    $script:count = 0
    $script:busy = $null
    $each = {
        param($Path, $Size)
        if ($kind -eq 'stop' -and $Size -and ++$script:count -gt 2) { throw 'Stopped.' }
        # Somebody writes to a file while it is copied.
        if ($kind -eq 'open' -and $Size -and $Path -like '*open.xml') { $script:busy = New-Object IO.FileStream $Path, 'Open', 'ReadWrite', 'ReadWrite' }
    }
    try {
        $done = Write-MovePackage $move $each
        @{ files = $done.Files; left = @($done.Left).Count }
    } catch { @{ error = "$($_.Exception.Message)" } }
    if ($script:busy) { $script:busy.Dispose() }
}
[Console]::Out.Write((ConvertTo-Json @($results)))
