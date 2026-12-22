<#
.SYNOPSIS
Shows what can move from this Windows computer to Universal OS.

.DESCRIPTION
Looks at this computer and writes a plan: what will move, what needs a step
from you, and what cannot move. It changes nothing. The only file it writes is
the one you name with -OutFile. It needs no administrator rights and does not
use the network.

What the plan contains:
  - your personal folders: the number of files and their total size
  - fixed drives: size, free space, file system, layout and BitLocker state
  - firmware type and memory
  - which browsers have profiles, and how many
  - the number of saved Wi-Fi networks
  - the names and versions of installed programs, whether their settings folder
    is there, and whether it is worth trying to copy them as they are
  - the number and total size of installed Steam games

What is never read or saved:
  - passwords, Wi-Fi keys, cookies and browser databases
  - product keys and licences
  - the names or contents of your files

The list of programs is private. Keep the plan to yourself.

.PARAMETER OutFile
Where to write the plan, as a JSON file. The folder must exist.

.PARAMETER SkipSizes
Do not count files. The scan then takes a few seconds.

.PARAMETER MaxSeconds
Stop counting files after this time. Folders that were not finished are marked.

.PARAMETER Force
Replace the file if it is already there.

.PARAMETER MapFile
The list that says how each known program can move.

.EXAMPLE
powershell -ExecutionPolicy RemoteSigned -File .\Get-MigrationPlan.ps1 -OutFile "$HOME\plan.json"
#>

#Requires -Version 5.1

[CmdletBinding()]
param(
    [Parameter(Mandatory = $true)] [string] $OutFile,
    [switch] $SkipSizes,
    [ValidateRange(1, 3600)] [int] $MaxSeconds = 45,
    [switch] $Force,
    [string] $MapFile
)

Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'

# A first estimate for the system itself, until there is an image to measure.
$SystemGB = 40

function Format-Size([double] $Bytes) {
    $culture = [Globalization.CultureInfo]::InvariantCulture
    if ($Bytes -ge 1GB) { return [string]::Format($culture, '{0:N1} GB', $Bytes / 1GB) }
    return [string]::Format($culture, '{0:N0} MB', $Bytes / 1MB)
}

function Get-RegistryValue([string] $Path, [string] $Name) {
    $item = Get-ItemProperty -LiteralPath $Path -ErrorAction SilentlyContinue
    if ($null -ne $item -and $item.PSObject.Properties[$Name]) { return $item.$Name }
    return $null
}

# --- Computer and drives ------------------------------------------------------

function Get-Firmware {
    switch (Get-RegistryValue 'HKLM:\SYSTEM\CurrentControlSet\Control' 'PEFirmwareType') {
        1 { return 'BIOS' }
        2 { return 'UEFI' }
    }
    if ($env:firmware_type -eq 'UEFI') { return 'UEFI' }
    if ($env:firmware_type -eq 'Legacy') { return 'BIOS' }
    return 'unknown'
}

# The Windows shell knows this state without administrator rights.
function Get-BitLockerState([string] $Letter) {
    try {
        $drive = (New-Object -ComObject Shell.Application).NameSpace("$Letter\")
        switch ($drive.Self.ExtendedProperty('System.Volume.BitLockerProtection')) {
            1 { return 'on' }
            2 { return 'off' }
            3 { return 'encrypting' }
            4 { return 'decrypting' }
            5 { return 'suspended' }
            6 { return 'locked' }
        }
    } catch { Write-Verbose "BitLocker state of ${Letter}: $_" }
    return 'unknown'
}

function Get-DiskLayout([string] $Letter) {
    try {
        $query = "ASSOCIATORS OF {Win32_LogicalDisk.DeviceID='$Letter'} WHERE AssocClass=Win32_LogicalDiskToPartition"
        $types = @(Get-CimInstance -Query $query | ForEach-Object { $_.Type })
        if ($types.Count -eq 0 -or $types -match '^Logical Disk Manager') { return 'unknown' }
        if ($types -match '^GPT') { return 'GPT' }
        return 'MBR'
    } catch { return 'unknown' }
}

function Get-FixedDrive {
    foreach ($disk in Get-CimInstance Win32_LogicalDisk -Filter 'DriveType=3') {
        $readable = $null -ne $disk.Size
        [ordered]@{
            letter     = $disk.DeviceID
            system     = $disk.DeviceID -eq $env:SystemDrive
            fileSystem = $(if ($disk.FileSystem) { $disk.FileSystem } else { 'unknown' })
            layout     = Get-DiskLayout $disk.DeviceID
            totalBytes = $(if ($readable) { [long] $disk.Size } else { $null })
            usedBytes  = $(if ($readable) { [long] ($disk.Size - $disk.FreeSpace) } else { $null })
            freeBytes  = $(if ($readable) { [long] $disk.FreeSpace } else { $null })
            bitLocker  = Get-BitLockerState $disk.DeviceID
        }
    }
}

# --- Folders ------------------------------------------------------------------

function Get-PersonalFolder {
    $key = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Explorer\User Shell Folders'
    $known = @(
        @('Desktop', 'Desktop', 'Desktop'),
        @('Documents', 'Personal', 'Documents'),
        @('Downloads', '{374DE290-123F-4565-9164-39C4925E467B}', 'Downloads'),
        @('Pictures', 'My Pictures', 'Pictures'),
        @('Music', 'My Music', 'Music'),
        @('Videos', 'My Video', 'Videos'),
        @('Saved Games', '{4C5C32FF-BB9D-43B0-B5B4-2D72E54EAAA4}', 'Saved Games')
    )
    foreach ($entry in $known) {
        $default = Join-Path $env:USERPROFILE $entry[2]
        $path = Get-RegistryValue $key $entry[1]
        if (-not $path) { $path = $default }
        $path = $path.TrimEnd('\')
        [pscustomobject]@{ Name = $entry[0]; Path = $path; Moved = $path -ne $default }
    }
    foreach ($path in Get-OneDriveRoot) {
        [pscustomobject]@{ Name = 'OneDrive'; Path = $path; Moved = $false }
    }
}

function Get-OneDriveRoot {
    @($env:OneDriveConsumer, $env:OneDriveCommercial, $env:OneDrive) |
        Where-Object { $_ } | ForEach-Object { $_.TrimEnd('\') } | Sort-Object -Unique
}

# Counts files from the folder listing only, so no file is opened or downloaded.
function Measure-Folder([string] $Root, [string[]] $Others, [Diagnostics.Stopwatch] $Clock) {
    $hiddenSystem = 0x6
    $directory = 0x10
    $reparse = 0x400
    $online = 0x441000  # offline, recall on open, recall on data access
    $recallOnOpen = 0x40000
    $result = [ordered]@{
        files = 0L; bytes = 0L; onlineOnlyFiles = 0L; onlineOnlyBytes = 0L
        skippedFolders = 0; complete = $true
    }
    $prefix = '\\?\'  # allows long paths
    $skip = New-Object 'Collections.Generic.HashSet[string]' ([StringComparer]::OrdinalIgnoreCase)
    foreach ($other in $Others) { [void] $skip.Add($prefix + $other) }
    foreach ($name in '$RECYCLE.BIN', 'System Volume Information') {
        [void] $skip.Add("$prefix$Root\$name")
    }

    $queue = New-Object 'Collections.Generic.Stack[string]'
    # A drive letter alone means the current folder of that drive.
    $queue.Push($prefix + $(if ($Root.EndsWith(':')) { "$Root\" } else { $Root }))
    while ($queue.Count -gt 0) {
        if ($Clock.Elapsed.TotalSeconds -ge $MaxSeconds) {
            $result.complete = $false
            break
        }
        try {
            $folder = New-Object IO.DirectoryInfo $queue.Pop()
            foreach ($item in $folder.EnumerateFileSystemInfos()) {
                $bits = [int] $item.Attributes
                if ($bits -band $reparse) {
                    # Windows keeps hidden links with old folder names. They lead to the same files.
                    if (($bits -band $hiddenSystem) -eq $hiddenSystem) { continue }
                    # OneDrive marks its files this way too, so only real links are left out.
                    # A file with a size is never a link.
                    if (($bits -band $directory) -or $item.Length -eq 0) {
                        $link = Get-Item -LiteralPath $item.FullName -Force -ErrorAction SilentlyContinue
                        if ($null -eq $link) { $result.skippedFolders++; continue }
                        if ($link.LinkType) { continue }
                    }
                }
                if ($bits -band $directory) {
                    if ($skip.Contains($item.FullName)) { continue }
                    if ($bits -band $recallOnOpen) { $result.skippedFolders++; continue }
                    $queue.Push($item.FullName)
                } elseif ($bits -band $online) {
                    $result.onlineOnlyFiles++
                    $result.onlineOnlyBytes += $item.Length
                } else {
                    $result.files++
                    $result.bytes += $item.Length
                }
            }
        } catch { $result.skippedFolders++ }
    }
    return $result
}

function Get-DriveName([string] $Path) {
    if ($Path -notmatch '^[A-Za-z]:') { return 'network' }
    $letter = $Path.Substring(0, 2).ToUpper()
    if ((New-Object IO.DriveInfo $letter).DriveType -eq 'Network') { return 'network' }
    return $letter
}

function Get-FolderReport {
    $clock = [Diagnostics.Stopwatch]::StartNew()
    $folders = @(Get-PersonalFolder)
    $cloud = @(Get-OneDriveRoot)
    $seen = @{}
    foreach ($folder in $folders) {
        $path = $folder.Path
        $drive = Get-DriveName $path
        # A network folder is left alone, even to see if it is there.
        $exists = $(if ($drive -eq 'network') { $null } else { Test-Path -LiteralPath $path -PathType Container })
        $report = [ordered]@{
            name       = $folder.Name
            drive      = $drive
            moved      = $folder.Moved
            inOneDrive = [bool] ($cloud | Where-Object { "$path\".StartsWith("$_\", 'OrdinalIgnoreCase') })
            exists     = $exists
            sameAs     = $seen[$path]
        }
        if ($exists -and -not $SkipSizes -and -not $report.sameAs) {
            Write-Progress -Activity 'Counting files' -Status $folder.Name
            $others = @($folders | ForEach-Object { $_.Path } | Where-Object { $_ -ne $path })
            $sizes = Measure-Folder $path $others $clock
            foreach ($field in $sizes.Keys) { $report[$field] = $sizes[$field] }
        }
        if (-not $seen.ContainsKey($path)) { $seen[$path] = $folder.Name }
        $report
    }
    Write-Progress -Activity 'Counting files' -Completed
}

# --- Browsers and Wi-Fi -------------------------------------------------------

function Get-BrowserProfile {
    $places = [ordered]@{
        'Google Chrome'  = "$env:LOCALAPPDATA\Google\Chrome\User Data"
        'Microsoft Edge' = "$env:LOCALAPPDATA\Microsoft\Edge\User Data"
        'Brave'          = "$env:LOCALAPPDATA\BraveSoftware\Brave-Browser\User Data"
        'Vivaldi'        = "$env:LOCALAPPDATA\Vivaldi\User Data"
        'Chromium'       = "$env:LOCALAPPDATA\Chromium\User Data"
        'Opera'          = "$env:APPDATA\Opera Software\Opera Stable"
        'Opera GX'       = "$env:APPDATA\Opera Software\Opera GX Stable"
        'Firefox'        = "$env:APPDATA\Mozilla\Firefox\Profiles"
    }
    foreach ($name in $places.Keys) {
        $path = $places[$name]
        if (-not (Test-Path -LiteralPath $path)) { continue }
        $folders = @(Get-ChildItem -LiteralPath $path -Directory -ErrorAction SilentlyContinue)
        if ($name -like 'Opera*') { $count = 1 }
        elseif ($name -eq 'Firefox') { $count = $folders.Count }
        else { $count = @($folders | Where-Object { $_.Name -match '^(Default|Profile \d+)$' }).Count }
        if ($count -gt 0) { [ordered]@{ name = $name; profiles = $count } }
    }
}

# Asks Windows for the list of networks and keeps only how many there are.
function Get-WifiCount {
    $service = Get-Service wlansvc -ErrorAction SilentlyContinue
    if ($null -eq $service -or $service.Status -ne 'Running') { return $null }
    $names = & "$env:SystemRoot\System32\netsh.exe" wlan show profiles |
        Where-Object { $_ -match '^\s+\S.*\s:\s(.+)$' } | ForEach-Object { $Matches[1] }
    return @($names | Sort-Object -Unique).Count
}

# --- Programs -----------------------------------------------------------------

# The folder is only used to judge a copy. It is not saved in the plan.
function Get-ProgramFolder($Key) {
    $folder = "$($Key.GetValue('InstallLocation'))".Trim().Trim('"').TrimEnd('\')
    if (-not $folder) {
        $icon = "$($Key.GetValue('DisplayIcon'))".Trim() -replace ',-?\d+$', ''
        $icon = $icon.Trim('"')
        if ($icon -match '^[A-Za-z]:\\.+\.exe$') { $folder = Split-Path $icon }
    }
    # Shared places say nothing about one program.
    $shared = @($env:SystemRoot, "$env:SystemRoot\System32", $env:ProgramFiles, ${env:ProgramFiles(x86)})
    if ($folder -notmatch '^[A-Za-z]:\\.+' -or $shared -contains $folder -or
        $folder -like "$env:SystemRoot\*") { return $null }
    return $folder
}

# Programs of services and drivers, with their full paths.
function Get-ServicePath {
    $root = 'SYSTEM\CurrentControlSet\Services'
    $list = [Microsoft.Win32.Registry]::LocalMachine.OpenSubKey($root)
    foreach ($id in $list.GetSubKeyNames()) {
        try { $key = $list.OpenSubKey($id) } catch { continue }
        if ($null -eq $key) { continue }
        $path = "$($key.GetValue('ImagePath'))" -replace '^\\\?\?\\', ''
        if ($path) { $path.TrimStart('"') }
        $key.Close()
    }
}

# A first guess from the outside. Only a real try shows whether a copy works.
function Get-CopyAdvice($Program, [string[]] $Services) {
    if ($Program.Kind -eq 'store') { return 'no', 'Store packages do not run in Wine.' }
    if (-not $Program.Folder -or -not (Test-Path -LiteralPath $Program.Folder -PathType Container)) {
        return 'unknown', 'Its folder was not found.'
    }
    $start = "$($Program.Folder)\"
    if ($Services | Where-Object { $_.StartsWith($start, 'OrdinalIgnoreCase') }) {
        return 'unlikely', 'It has a service or driver, which a copy does not bring along.'
    }
    return 'try', 'It has a folder of its own and no service or driver was found.'
}

# Steam writes one small text file for each game. Only the size in it is read.
function Get-SteamReport {
    $steam = Get-RegistryValue 'HKCU:\Software\Valve\Steam' 'SteamPath'
    if (-not $steam) { return $null }
    $libraries = @($steam -replace '/', '\')
    $list = Join-Path $libraries[0] 'steamapps\libraryfolders.vdf'
    if (Test-Path -LiteralPath $list) {
        $libraries += [regex]::Matches([IO.File]::ReadAllText($list), '"path"\s+"([^"]+)"') |
            ForEach-Object { $_.Groups[1].Value -replace '\\\\', '\' }
    }
    $games = 0; $bytes = 0L
    foreach ($library in $libraries | Sort-Object -Unique) {
        foreach ($file in Get-ChildItem -LiteralPath "$library\steamapps" -Filter 'appmanifest_*.acf' -ErrorAction SilentlyContinue) {
            $size = [regex]::Match([IO.File]::ReadAllText($file.FullName), '"SizeOnDisk"\s+"(\d+)"')
            $games++
            if ($size.Success) { $bytes += [long] $size.Groups[1].Value }
        }
    }
    return [ordered]@{ games = $games; bytes = $bytes }
}

function Get-DesktopProgram {
    $places = @(
        @('LocalMachine', 'Registry64'), @('LocalMachine', 'Registry32'), @('CurrentUser', 'Default')
    )
    foreach ($place in $places) {
        $base = [Microsoft.Win32.RegistryKey]::OpenBaseKey($place[0], $place[1])
        $list = $base.OpenSubKey('SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall')
        if ($null -eq $list) { continue }
        foreach ($id in $list.GetSubKeyNames()) {
            try { $key = $list.OpenSubKey($id) } catch { continue }
            if ($null -eq $key) { continue }
            $name = "$($key.GetValue('DisplayName'))".Trim()
            $hidden = $key.GetValue('SystemComponent') -eq 1 -or
                $key.GetValue('ParentKeyName') -or
                $key.GetValue('ReleaseType') -or
                -not $key.GetValue('UninstallString')
            if ($name -and -not $hidden -and $name -notmatch '\bKB\d{6,}\b') {
                [pscustomobject]@{
                    Name = $name; Version = "$($key.GetValue('DisplayVersion'))"; Kind = 'desktop'
                    Folder = Get-ProgramFolder $key
                }
            }
            $key.Close()
        }
        $base.Close()
    }
}

function Get-StoreProgram {
    try {
        $titles = @{}
        foreach ($app in Get-StartApps) {
            $family = ($app.AppID -split '!')[0]
            if (-not $titles.ContainsKey($family)) { $titles[$family] = $app.Name }
        }
        # Apps that come with Windows are part of Windows.
        $builtIn = '^(windows\.|Microsoft\.(Windows|Xbox|Bing|Zune|Gaming|MSPaint|Paint|Office\.OneNote|' +
            'MicrosoftEdge|MicrosoftOfficeHub|MicrosoftSolitaire|MicrosoftStickyNotes|Microsoft3DViewer|' +
            'MixedReality|People|Getstarted|GetHelp|ScreenSketch|SkypeApp|StorePurchase|Wallet|YourPhone|' +
            'PowerAutomate|Todos|OutlookForWindows|Copilot|549981C3F5F10)|' +
            'microsoft\.windowscommunicationsapps|MicrosoftWindows\.|Clipchamp|MicrosoftCorporationII\.)'
        foreach ($package in Get-AppxPackage) {
            if ($package.IsFramework -or $package.IsResourcePackage) { continue }
            if ("$($package.SignatureKind)" -eq 'System' -or $package.Name -match $builtIn) { continue }
            $title = $titles[$package.PackageFamilyName]
            if ($title) {
                [pscustomobject]@{ Name = $title; Version = "$($package.Version)"; Kind = 'store'; Folder = $null }
            }
        }
    } catch { Write-Warning 'The list of Store apps could not be read.' }
}

function Get-ProgramReport($Map) {
    $options = [Text.RegularExpressions.RegexOptions] 'IgnoreCase, CultureInvariant'
    $rules = @($Map.programs | ForEach-Object { @{ Test = New-Object regex $_.match, $options; Entry = $_ } })
    $parts = @($Map.parts | ForEach-Object { New-Object regex $_.match, $options })

    $all = @(Get-DesktopProgram) + @(Get-StoreProgram) | Sort-Object Name, Kind -Unique
    $services = @(Get-ServicePath)
    $left = 0
    $programs = @(foreach ($program in $all) {
        if ($parts | Where-Object { $_.IsMatch($program.Name) }) { $left++; continue }
        $rule = $rules | Where-Object { $_.Test.IsMatch($program.Name) } | Select-Object -First 1
        $entry = [ordered]@{
            name = $program.Name; version = $program.Version; kind = $program.Kind
            way = 'unknown'; target = $null; note = 'Not known yet.'; tested = $false
            settingsFound = $false
        }
        if ($rule) {
            foreach ($field in 'way', 'target', 'note', 'tested') { $entry[$field] = $rule.Entry.$field }
            if ($rule.Entry.PSObject.Properties['settings']) {
                $place = [Environment]::ExpandEnvironmentVariables($rule.Entry.settings.from)
                $entry.settingsFound = Test-Path -LiteralPath $place
            }
        }
        # A Linux version is always better than a copy.
        if ($entry.way -notin 'linux', 'none') {
            $entry.copy, $entry.copyNote = Get-CopyAdvice $program $services
        }
        $entry
    })
    return @{ Programs = $programs; PartsLeftOut = $left }
}

# --- Summary ------------------------------------------------------------------

function Get-Summary($Plan) {
    $move = New-Object Collections.Generic.List[string]
    $steps = New-Object Collections.Generic.List[string]
    $never = New-Object Collections.Generic.List[string]
    $folders = $Plan.folders
    $counted = @($folders | Where-Object { $_.Contains('files') })
    $sum = { param($Field) ($counted | ForEach-Object { $_[$Field] } | Measure-Object -Sum).Sum }

    if ($counted.Count -gt 0) {
        $more = $(if ($counted | Where-Object { -not $_.complete }) { 'at least ' } else { '' })
        $move.Add("Your files: $more$(& $sum 'files') files, $(Format-Size (& $sum 'bytes')).")
        $online = & $sum 'onlineOnlyFiles'
        if ($online -gt 0) {
            $steps.Add("$online files are only in OneDrive, not on this computer. Download them first, or sign in to OneDrive in the browser later.")
        }
        $skipped = & $sum 'skippedFolders'
        if ($skipped -gt 0) { $steps.Add("$skipped folders could not be read. Check them yourself.") }
        if ($more) { $steps.Add('Counting stopped early. Run the scan again with a larger -MaxSeconds for the full size.') }
    } else {
        $move.Add('Your files. Their size was not measured.')
    }
    if ($folders | Where-Object { $_.drive -eq 'network' }) {
        $steps.Add('Some of your folders are on a network drive. They stay there and must be connected again.')
    }

    foreach ($drive in $Plan.drives) {
        if ($drive.bitLocker -eq 'unknown') {
            $steps.Add("The BitLocker state of drive $($drive.letter) could not be read. Check it in Windows Settings.")
        } elseif ($drive.bitLocker -ne 'off') {
            $steps.Add("Drive $($drive.letter) uses BitLocker ($($drive.bitLocker)). Save the recovery key somewhere else before anything changes.")
        }
        if (-not $drive.system) { continue }
        if ($drive.layout -eq 'MBR') {
            $steps.Add("The Windows disk uses the old MBR layout, which allows four main partitions. There may be no room for another.")
        }
        $files = ($counted | Where-Object { $_.drive -eq $drive.letter } |
            ForEach-Object { $_.bytes } | Measure-Object -Sum).Sum
        $needed = $SystemGB * 1GB + [double] $files
        if ($drive.freeBytes -lt $needed) {
            $steps.Add("Drive $($drive.letter) has $(Format-Size $drive.freeBytes) free. About $(Format-Size $needed) is needed for the system and a copy of your files. Free some space or use another drive.")
        }
    }

    $browsers = @($Plan.browsers | ForEach-Object { $_.name })
    if ($browsers.Count -gt 0) { $move.Add("Bookmarks from $($browsers -join ', ').") }
    if ($Plan.wifi.savedNetworks -gt 0) {
        $steps.Add("Wi-Fi: $($Plan.wifi.savedNetworks) saved networks. Their passwords are not read here.")
    }

    $count = @{}
    foreach ($program in $Plan.programs) { $count[$program.way] = 1 + $count[$program.way] }
    if ($count['linux']) { $move.Add("Programs with a Linux version: $($count['linux']). They are installed again.") }
    $ready = @($Plan.programs | Where-Object { $_.settingsFound }).Count
    if ($ready) { $move.Add("Settings of $ready of these programs, so they open the way you left them.") }
    if ($Plan.steam -and $Plan.steam.games -gt 0) {
        $move.Add("Steam games: $($Plan.steam.games), $(Format-Size $Plan.steam.bytes). Their files are copied, so most of it is not downloaded again.")
    }
    if ($count['web']) { $move.Add("Programs that open in the browser: $($count['web']).") }
    if ($count['wine']) { $steps.Add("Programs to try through Wine: $($count['wine']). None has been tested yet.") }
    if ($count['alternative']) { $steps.Add("Programs that need a replacement: $($count['alternative']). The plan suggests one for each.") }
    if ($count['unknown']) { $steps.Add("Programs not known yet: $($count['unknown']). Check that you have another way to do that work.") }
    $try = @($Plan.programs | Where-Object { $_.Contains('copy') -and $_.copy -eq 'try' }).Count
    if ($try) { $steps.Add("Programs worth trying as they are: $try. You choose which. Some will still need their installer.") }
    $steps.Add('Sign in again to your programs and websites. Passwords and licences are not copied.')
    foreach ($program in $Plan.programs | Where-Object { $_.way -eq 'none' }) {
        $never.Add("$($program.name). $($program.note)")
    }
    $never.Add('Windows itself, its drivers, and the settings of Windows programs.')
    return [ordered]@{ willMove = @($move); needsYou = @($steps); cannotMove = @($never) }
}

# --- Main ---------------------------------------------------------------------

# Windows PowerShell does not know the script's folder yet while it reads the parameters.
if (-not $MapFile) { $MapFile = Join-Path $PSScriptRoot '..\app-map.json' }

$target = $ExecutionContext.SessionState.Path.GetUnresolvedProviderPathFromPSPath($OutFile)
if (-not (Test-Path -LiteralPath (Split-Path $target) -PathType Container)) {
    throw "The folder for the plan does not exist: $(Split-Path $target)"
}
if (Test-Path -LiteralPath $target -PathType Container) { throw "This is a folder, not a file: $target" }
if ((Test-Path -LiteralPath $target) -and -not $Force) {
    throw "The file already exists. Choose another name or add -Force: $target"
}

$map = [pscustomobject]@{ programs = @(); parts = @() }
if (Test-Path -LiteralPath $MapFile) {
    $map = [IO.File]::ReadAllText((Resolve-Path -LiteralPath $MapFile).ProviderPath) | ConvertFrom-Json
} else {
    Write-Warning 'app-map.json was not found, so every program is reported as not known yet.'
}

# Stay out of the way of whatever else is running.
try { (Get-Process -Id $PID).PriorityClass = 'BelowNormal' } catch { Write-Verbose "$_" }

$memory = (Get-CimInstance Win32_ComputerSystem).TotalPhysicalMemory
$found = Get-ProgramReport $map
$plan = [ordered]@{
    format        = 1
    createdAt     = (Get-Date).ToUniversalTime().ToString('yyyy-MM-ddTHH:mm:ssZ')
    status        = 'A plan only. Nothing was changed, and nothing has been tested on Universal OS yet.'
    computer      = [ordered]@{ firmware = Get-Firmware; memoryBytes = [long] $memory }
    drives        = @(Get-FixedDrive)
    foldersNote   = 'Only the personal folders of the signed-in user are counted. Files in other places are not.'
    foldersSized  = -not $SkipSizes
    folders       = @(Get-FolderReport)
    browsers      = @(Get-BrowserProfile)
    wifi          = [ordered]@{ savedNetworks = Get-WifiCount }
    programs      = $found.Programs
    steam         = Get-SteamReport
    partsLeftOut  = $found.PartsLeftOut
}
$plan.summary = Get-Summary $plan

$json = ConvertTo-Json $plan -Depth 6
[IO.File]::WriteAllText($target, $json, (New-Object Text.UTF8Encoding $false))

$titles = [ordered]@{ willMove = 'Will move'; needsYou = 'Needs a step from you'; cannotMove = 'Cannot move' }
foreach ($section in $titles.Keys) {
    Write-Host "`n$($titles[$section])" -ForegroundColor Cyan
    foreach ($line in $plan.summary[$section]) { Write-Host "  - $line" }
}
Write-Host "`nThis is a plan only. Nothing was changed. Files outside your personal folders are not counted."
Write-Host "The full plan is in $target"
