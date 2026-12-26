# The programs of this computer with a decision for each, and the package that takes everything along.
# The package is a folder with move.json, files.sha256, data, files and signin.

$PackageName = 'Universal OS Move'
$Spaces = '~/.local/share/universal-os/windows'  # where Windows programs live on Universal OS
$Spare = 200MB

# Browsers whose sign-ins the extension in migration/extension can save.
$SignInBrowsers = 'edge', 'chrome', 'brave'

# --- Programs -----------------------------------------------------------------

# Why a program is expected to be signed in, or not. The texts are translated in ar.json.
function Get-Expectation($Item, [bool] $HasSignIns) {
    $way = $Item.Way; $signIn = $Item.SignIn
    if (-not $Item.Keep) { return 'no', 'You chose to leave it behind.' }
    if ($way -eq 'none') { return 'no', 'There is no way to run it on Universal OS yet.' }
    if ($way -eq 'alternative') { return 'no', 'It is available for Windows only. Another program replaces it.' }
    if ($way -eq 'unknown') {
        if (-not $Item.Copied) { return 'no', 'This program is not known yet, and its files cannot be copied.' }
        return 'ask', 'This program is not known yet. Its Windows version will be tried and may require its installer or a sign-in.'
    }
    if ($way -eq 'wine' -and -not $Item.Copied) { return 'ask', 'Its Windows version must be installed again.' }
    if ($signIn -eq 'none') {
        if ($way -eq 'wine') { return 'ready', 'It requires no account. Its Windows version is used, which has not been tested on Universal OS yet.' }
        return 'ready', 'It requires no account.'
    }
    if ($SignInBrowsers -contains $Item.Id) {
        if ($HasSignIns) { return 'ready', 'Its sign-ins are transferred. Some websites may still ask you to sign in again.' }
        return 'ask', 'Save the sign-ins of this browser with the extension, or sign in again.'
    }
    if (-not $Item.Data) { return 'ask', 'You chose to leave its data behind, so it starts without data.' }
    if ($Item.SignInNote) { return 'ask', $Item.SignInNote }
    if ($way -eq 'web') { return 'ask', 'It opens in the browser. Sign in there if you are asked to.' }
    if ($signIn -eq 'kept') { return 'ask', 'The files that give access to the account remain on the Windows drive and are not copied.' }
    if ($signIn -eq 'again') { return 'ask', 'Windows stores this sign-in for this computer only.' }
    return 'ask', 'It is not known yet whether you will need to sign in.'
}

# Every program with what comes along. One entry for one id, also when Windows lists it twice.
function Get-MoveProgram($Map) {
    $services = @(Get-ServicePath)
    $items = [ordered]@{}
    foreach ($known in Get-KnownProgram $Map) {
        if ($known.IsPart) { continue }
        $bundle = Get-Bundle $known $services
        $rule = $known.Rule
        $id = $bundle.Id
        if ($id -notmatch '^[a-z0-9][a-z0-9-]*$') { $id = "app-$($items.Count + 1)" }
        if ($items.Contains($id)) {
            # The same program in another version. Its data is already in the list.
            if ($rule -and $rule.way -ne 'wine') {
                $items[$id].Folders += @($bundle.InstallFolder | Where-Object { $_ })
                continue
            }
            $id = "$id-$($items.Count + 1)"
        }
        # The Windows version comes along only when it is what will run there.
        $runs = $bundle.Way -eq 'wine' -or ($bundle.Way -eq 'unknown' -and $bundle.Chance -eq 'try')
        if (-not $runs) {
            $bundle.Folder = $null
            $bundle.Data = @($bundle.Data | Where-Object { -not $_.Guess })
        }
        $note = $(if ($rule -and $rule.PSObject.Properties['signInNote']) { $rule.signInNote } else { '' })
        $items[$id] = [pscustomobject]@{
            Id = $id; Name = $bundle.Name; Version = $bundle.Version; Way = $bundle.Way; Target = $bundle.Target
            SignIn = $bundle.SignIn; SignInNote = $note; Bundle = $bundle; Copied = [bool] $bundle.Folder
            Folders = @($bundle.InstallFolder | Where-Object { $_ })
            Keep = $true; Data = $true; Decided = $false; Sizes = $null
        }
    }
    return @($items.Values)
}

# Where a path lies in the space of a Windows program: C:\Users\a -> drive_c/users/a
function Get-SpacePlace([string] $Path) {
    $rest = $Path.Substring(3).Replace('\', '/') -replace '^users(?=/|$)', 'users'
    return "drive_$($Path.Substring(0, 1).ToLower())/$rest"
}

# The parts of a program with their places in the package and on Universal OS. A part on another
# drive than Windows stays there, because only the drive of Windows is replaced.
function Get-ProgramPart($Item, [string] $System, [bool] $Trial) {
    if (-not $Item.Keep) { return }
    $bundle = $Item.Bundle
    $space = "$Spaces/$($Item.Id)"
    $places = @()
    if ($Item.Data) { $places += @($bundle.Data) }
    if ($bundle.Folder) { $places += [pscustomobject]@{ Path = $bundle.Folder; To = $null; Program = $true } }
    $number = 0
    foreach ($place in $places) {
        $number++
        $path = $place.Path
        $isFile = Test-Path -LiteralPath $path -PathType Leaf
        $to = $place.To
        if (-not $to) {
            if ($bundle.Folder) { $to = "$space/$(Get-SpacePlace $path)" }
            else { $to = "$FromWindows/Programs/$($Item.Id)/$number/$(Split-Path $path -Leaf)" }
        }
        $inside = "data/$($Item.Id)/$number"
        [pscustomobject]@{
            Kind = $(if ($place.PSObject.Properties['Program']) { 'program' } else { 'data' })
            From = $path; To = $to; File = $isFile; Folder = $inside
            In = $(if ($isFile) { "$inside/$(Split-Path $path -Leaf)" } else { $inside })
            Secret = [bool] ($place.PSObject.Properties['Secret'] -and $place.Secret)
            Stays = -not $Trial -and -not (Test-Inside $path "$System\")
        }
    }
    # The registry is useful only together with the program.
    if (-not $bundle.Folder) { return }
    foreach ($key in $bundle.Registry) {
        $number++
        $inside = "data/$($Item.Id)/$number"
        [pscustomobject]@{
            Kind = 'registry'; From = $key; To = "$space/registry/$number.reg"; File = $true
            Folder = $inside; In = "$inside/$number.reg"; Secret = $false; Stays = $false
        }
    }
}

# Counts every part once, so that each choice can show its size at once.
function Measure-Program($Item, [string] $System, [scriptblock] $Stop) {
    $all = $Item.PSObject.Copy()
    $all.Keep = $true; $all.Data = $true
    $sizes = @(foreach ($part in @(Get-ProgramPart $all $System $false)) {
        if (& $Stop) { return }
        if ($part.Secret -or $part.Kind -eq 'registry') { continue }
        $bytes = (Get-FileList $part.From ($part.Kind -eq 'program') $true).Bytes
        [pscustomobject]@{ Kind = $part.Kind; Stays = $part.Stays; Bytes = $bytes }
    })
    $Item.Sizes = $sizes
}

# The space a program needs in the package. -1: not counted yet.
function Get-ProgramBytes($Item, [bool] $Trial) {
    if ($null -eq $Item.Sizes) { return -1L }
    $sum = 0L
    foreach ($size in $Item.Sizes) {
        if ($Item.Keep -and ($Item.Data -or $size.Kind -eq 'program') -and ($Trial -or -not $size.Stays)) { $sum += $size.Bytes }
    }
    return $sum
}

# Programs that still run while a folder of theirs is copied. It may be half written.
function Get-RunningProgram($List) {
    $processes = @(Get-RunningProcess)
    $seen = @{}
    foreach ($one in $List) {
        if (-not $one.Program -or -not $one.Copy -or $one.Part.File -or $seen[$one.Program.Id]) { continue }
        $item = $one.Program
        $seen[$item.Id] = $true
        $names = @(Get-RunningName $item.Bundle $processes)
        if ($names.Count) { [pscustomobject]@{ Name = $item.Name; Processes = $names } }
    }
}

# --- Sign-ins -----------------------------------------------------------------

# Looks only whether it is such a file. What is in it needs the password.
function Test-SignInFile([string] $Path) {
    try { $stream = New-Object IO.FileStream $Path, 'Open', 'Read', 'Read' } catch { return $false }
    try {
        $start = New-Object byte[] 8
        return $stream.Length -gt 52 -and $stream.Read($start, 0, 8) -eq 8 -and
            [Text.Encoding]::ASCII.GetString($start) -ceq 'UOSMOVE1'
    } finally { $stream.Dispose() }
}

# --- The virtual disk of a trial ----------------------------------------------

# Making a virtual disk needs an administrator, so Windows asks here and only here.
function Open-MoveDisk([string] $File, [int] $Megabytes) {
    $answer = [IO.Path]::GetTempFileName()
    # Encoded, so that no letter of a path can become part of the command.
    $words = (Join-Path $PSScriptRoot 'New-MoveDisk.ps1'), $File, $answer | ForEach-Object { "'" + ($_ -replace "'", "''") + "'" }
    $text = "& $($words[0]) -File $($words[1]) -Megabytes $Megabytes -Answer $($words[2]) -Owner $PID"
    $code = [Convert]::ToBase64String([Text.Encoding]::Unicode.GetBytes($text))
    $options = @{
        FilePath = "$env:SystemRoot\System32\WindowsPowerShell\v1.0\powershell.exe"
        ArgumentList = '-NoProfile', '-ExecutionPolicy', 'Bypass', '-EncodedCommand', $code
        Verb = 'RunAs'; WindowStyle = 'Hidden'; PassThru = $true
    }
    try { $helper = Start-Process @options } catch {
        [IO.File]::Delete($answer)
        throw 'Windows did not grant permission to create a virtual disk.'
    }
    $result = Wait-MoveDisk $helper $answer
    if ($result -notmatch '^ok ([A-Z]:)$') { [IO.File]::Delete($answer); throw (New-DiskProblem $result) }
    return [pscustomobject]@{ Drive = $Matches[1]; Helper = $helper; Answer = $answer }
}

function Close-MoveDisk($Disk) {
    try {
        [IO.File]::WriteAllText("$($Disk.Answer).close", '')
        $result = Wait-MoveDisk $Disk.Helper "$($Disk.Answer).closed"
        if ($result -ne 'ok') { throw (New-DiskProblem $result) }
    } finally {
        foreach ($end in '', '.close', '.closed') { [IO.File]::Delete("$($Disk.Answer)$end") }
    }
}

# What the helper wrote, or nothing when it ended without a word.
function Wait-MoveDisk($Helper, [string] $File) {
    while ($true) {
        $ended = $Helper.HasExited
        try { $text = [IO.File]::ReadAllText($File) } catch { $text = '' }
        if ($text -or $ended) { return $text }
        Start-Sleep -Milliseconds 200
    }
}

function New-DiskProblem([string] $Detail) {
    $problem = New-Object InvalidOperationException 'The virtual disk could not be used.'
    $problem.Data['Detail'] = $Detail
    return $problem
}

# --- Writing ------------------------------------------------------------------

function New-PrivateFolder([string] $Path) {
    # Only this user, administrators and Windows may open it.
    $rules = New-Object Security.AccessControl.DirectorySecurity
    $rules.SetAccessRuleProtection($true, $false)
    $people = @([Security.Principal.WindowsIdentity]::GetCurrent().User)
    $people += 'S-1-5-32-544', 'S-1-5-18' | ForEach-Object { New-Object Security.Principal.SecurityIdentifier $_ }
    foreach ($one in $people) {
        $words = $one, 'FullControl', 'ContainerInherit, ObjectInherit', 'None', 'Allow'
        $rules.AddAccessRule((New-Object Security.AccessControl.FileSystemAccessRule $words))
    }
    [void] [IO.Directory]::CreateDirectory($Path, $rules)
}

# What has to be copied: programs always, files only in a trial and only when somebody chose them.
function Get-CopyList($Programs, $Files, [string] $System, [bool] $Trial) {
    foreach ($item in $Programs) {
        foreach ($part in @(Get-ProgramPart $item $System $Trial)) {
            [pscustomobject]@{
                Program = $item; Part = $part; File = $null; Path = $part.From
                Copy = -not $part.Secret -and -not $part.Stays
                All = $part.Kind -eq 'program'  # caches of a program folder may be needed
            }
        }
    }
    foreach ($node in $Files) {
        $copy = $Trial -and $node.Kind -eq 'files' -and (Get-Decision $node) -eq $true
        [pscustomobject]@{ Program = $null; Part = $null; File = $node; Path = $node.Path; Copy = $copy; All = $true }
    }
}

# Counts first, so that a full disk is noticed before anything is written.
function Measure-CopyList($List, [scriptblock] $Each) {
    $total = 0L
    foreach ($one in $List) {
        if (-not $one.Copy -or $one.Path -match '^HK') { continue }
        if ($Each) { & $Each $one.Path 0 }
        $total += (Get-FileList $one.Path $one.All $true).Bytes
    }
    return $total
}

function Write-SignInFile([string] $From, [string] $Name, [string] $Folder, $Sums) {
    [void] [IO.Directory]::CreateDirectory("$LongPath$Folder\signin")
    $target = "$LongPath$Folder\$($Name.Replace('/', '\'))"
    $sum = Get-Hash $From
    [IO.File]::Copy($From, $target, $false)
    if ((Get-Hash $target) -ne $sum) { throw 'The file with the sign-ins could not be copied.' }
    $Sums.Add("$sum  $Name")
}

function Write-ProgramPart($Part, [bool] $WithCaches, [string] $Folder, $Sums, $Left, [scriptblock] $Each) {
    $inside = $Part.Folder.Replace('/', '\')
    $entry = [ordered]@{ kind = $Part.Kind; from = $Part.From; to = $Part.To; in = $Part.In }
    if ($Part.Stays) { $entry.in = $null; return $entry }
    [void] [IO.Directory]::CreateDirectory("$LongPath$Folder\$inside")
    if ($Part.Kind -eq 'registry') {
        $target = "$Folder\$($Part.In.Replace('/', '\'))"
        & "$env:SystemRoot\System32\reg.exe" export $Part.From $target /y | Out-Null
        if ($LASTEXITCODE -ne 0) { $Left.Add((New-LeftOut $Part.From 'could not be read')); return }
        $Sums.Add("$(Get-Hash $target)  $($Part.In)")
        return $entry
    }
    $found = Get-FileList $Part.From $WithCaches $true
    $failed = Copy-Tree $Part.From $found.Files $Folder $inside $Sums $Each
    $Left.AddRange($found.LeftOut)
    $Left.AddRange($failed)
    if ($Part.File -and $failed.Count) { return }
    return $entry
}

function Write-FileEntry($One, $Move, [string] $Folder, $Sums, $Left, [scriptblock] $Each) {
    $node = $One.File
    $decision = Get-Decision $node
    # On another drive than Windows nothing is replaced, so there it has no new place.
    $moves = $Move.Trial -or (Test-Inside $node.Path "$($Move.System)\")
    $entry = [ordered]@{
        from = $node.Path; keep = $decision -ne $false; decided = $null -ne $decision
        bytes = [Math]::Max(0L, $node.Bytes); count = [Math]::Max(0L, $node.Count)
        to = $(if ($moves) { $node.To } else { $null }); place = 'stays'
    }
    if (-not $One.Copy) { return $entry }
    $name = "files/$($node.Path.Substring(0, 1).ToUpper())/$($node.Path.Substring(3).Replace('\', '/'))"
    $inside = $name.Replace('/', '\')
    if ($node.Folder) { [void] [IO.Directory]::CreateDirectory("$LongPath$Folder\$inside") } else { $inside = Split-Path $inside }
    $found = Get-FileList $node.Path $true $true
    $before = $Sums.Count
    $failed = Copy-Tree $node.Path $found.Files $Folder $inside $Sums $Each
    $Left.AddRange($found.LeftOut)
    $Left.AddRange($failed)
    $entry.count = $Sums.Count - $before
    if ($node.Folder -or -not $failed.Count) { $entry.place = 'package'; $entry.in = $name }
    return $entry
}

# What can be wrong before anything is written. $Target is the new folder or the new virtual disk.
function Get-CheckedMove($Move, [string] $Target, [scriptblock] $Each) {
    if (Test-Path -LiteralPath "$Target\move.json") { throw 'This location already contains a package. Choose another location.' }
    if ((Test-Path -LiteralPath $Target) -and (Get-ChildItem -LiteralPath $Target -Force | Select-Object -First 1)) {
        throw 'This folder is not empty. Choose another location.'
    }
    $list = @(Get-CopyList $Move.Programs $Move.Files $Move.System $Move.Trial)
    $running = @(Get-RunningProgram $list)
    if ($running.Count) { throw "Close these programs first: $(($running | ForEach-Object { $_.Name }) -join ', ')" }
    foreach ($one in $list) {
        if ($one.Copy -and $one.Path -notmatch '^HK' -and (Test-Inside $Target $one.Path)) {
            throw 'The package cannot be created inside a folder that is copied. Choose another location.'
        }
    }
    foreach ($file in $Move.SignIns.Values) {
        if (-not (Test-SignInFile $file)) { throw "This file does not contain sign-ins: $file" }
    }
    $need = Measure-CopyList $list $Each
    $free = (New-Object IO.DriveInfo $Target.Substring(0, 2)).AvailableFreeSpace
    if ($free -lt $need + $Spare) {
        throw "There is not enough space. $(Format-Size ($need + $Spare)) is required and $(Format-Size $free) is available."
    }
    return [pscustomobject]@{ List = $list; Need = $need }
}

# Takes back a package that was not finished. Only for a folder that this program made or found empty.
function Remove-HalfPackage([string] $Folder) {
    $all = New-Object IO.DirectoryInfo "$LongPath$Folder"
    if (-not $all.Exists) { return }
    foreach ($file in $all.EnumerateFiles('*', 'AllDirectories')) { $file.Attributes = 'Normal' }
    $all.Delete($true)
}

<# Writes the package into a new folder. $Move holds:
     Programs, Files    what Get-MoveProgram and Get-FileChoice gave, with the decisions
     SignIns            id of a browser -> the file its extension saved
     System, User       the drive of Windows ("C:") and the folder of the user
     Folder, Trial      the new folder, and whether files are copied too
   $Each is called before every file with its path and size. What it throws ends the copy.
   $Checked is what Get-CheckedMove gave, if it was asked before. #>
function Write-MovePackage($Move, [scriptblock] $Each, $Checked) {
    $folder = $Move.Folder.TrimEnd('\')
    if (-not $Checked) { $Checked = Get-CheckedMove $Move $folder $Each }
    try { Write-CheckedPackage $Move $folder $Checked $Each } catch {
        $why = $_
        try { Remove-HalfPackage $folder } catch { }
        throw $why
    }
}

# Writes the package of a trial to a new virtual disk, and closes the disk again.
function Write-MoveDisk($Move, [string] $File, [scriptblock] $Each, $Checked) {
    if (-not $Checked) { $Checked = Get-CheckedMove $Move $File $Each }
    # The file grows only with what is in it, so there is room to spare for many small files.
    $megabytes = [int] [Math]::Ceiling($Checked.Need / 1MB * 1.2) + 2048
    $disk = Open-MoveDisk $File $megabytes
    $done = $null
    try {
        $Move.Folder = "$($disk.Drive)\$PackageName"
        $done = Write-MovePackage $Move $Each $Checked
    } finally {
        try { Close-MoveDisk $disk } finally { if (-not $done) { [IO.File]::Delete($File) } }
    }
    $done.Folder = $File
    return $done
}

function Write-CheckedPackage($Move, [string] $folder, $Checked, [scriptblock] $Each) {
    $list = $Checked.List
    $need = $Checked.Need
    New-PrivateFolder $folder
    $sums = New-Object Collections.Generic.List[string]
    $left = New-Object Collections.Generic.List[object]
    $programs = [ordered]@{}
    foreach ($item in $Move.Programs) {
        $signIn = $(if ($item.Keep -and $Move.SignIns[$item.Id]) { "signin/$($item.Id).uosmove" } else { $null })
        if ($signIn) { Write-SignInFile $Move.SignIns[$item.Id] $signIn $folder $sums }
        $expect, $why = Get-Expectation $item ([bool] $signIn)
        $programs[$item.Id] = [ordered]@{
            id = $item.Id; name = $item.Name; version = $item.Version
            keep = $item.Keep; data = $item.Keep -and $item.Data; decided = $item.Decided
            way = $(if ($item.Way -eq 'none') { 'unknown' } else { $item.Way }); target = $item.Target
            parts = @(); signin = $signIn; expect = $expect; why = $why
        }
    }
    $files = New-Object Collections.Generic.List[object]
    foreach ($one in $list) {
        if ($one.File) { $files.Add((Write-FileEntry $one $Move $folder $sums $left $Each)); continue }
        if ($one.Part.Secret) {
            # It can be put in place from the old drive, where it still is.
            $left.Add([pscustomobject]@{ From = $one.Path; Why = 'gives access to an account'; Program = $one.Program.Id; To = $one.Part.To })
            continue
        }
        $entry = Write-ProgramPart $one.Part $one.All $folder $sums $left $Each
        if ($entry) { $programs[$one.Program.Id].parts += $entry }
    }

    $serial = (Get-CimInstance Win32_LogicalDisk -Filter "DeviceID='$($Move.System.Substring(0, 2))'").VolumeSerialNumber
    $result = [ordered]@{
        version = 1; made = (Get-Date).ToUniversalTime().ToString('yyyy-MM-ddTHH:mm:ssZ'); trial = [bool] $Move.Trial
        from = [ordered]@{ drive = $Move.System.Substring(0, 1).ToUpper(); serial = "$serial"; user = $Move.User }
        files = $files.ToArray(); programs = @($programs.Values)
        left = @(foreach ($one in $left) {
            $lost = [ordered]@{ from = $one.From; why = $one.Why }
            if ($one.PSObject.Properties['To']) { $lost.program = $one.Program; $lost.to = $one.To }
            $lost
        })
    }
    $lines = $sums.ToArray()
    [Array]::Sort($lines, [Comparison[string]] { param($a, $b) [string]::CompareOrdinal($a.Substring(66), $b.Substring(66)) })
    $utf8 = New-Object Text.UTF8Encoding $false
    [IO.File]::WriteAllText("$folder\files.sha256", $(if ($lines.Count) { ($lines -join "`n") + "`n" } else { '' }), $utf8)
    # Written last: a folder without this file is not a finished package.
    [IO.File]::WriteAllText("$folder\move.json", (ConvertTo-Json $result -Depth 8), $utf8)
    return [pscustomobject]@{ Folder = $folder; Files = $lines.Count; Bytes = $need; Left = $left.ToArray() }
}
