# The long work of "Move to Universal OS". It runs next to the window, which looks at $Shared:
#   Stop       the window wants it to end         Error, Result, Finished   how it ended
#   Urgent     folders to count first             Now, Done, Total          how far it is
#   Trouble    where an error happened, for the log

# Kind and place of an error for the log. Its message is left out, because names of files can be in it.
function Get-Trouble($Problem) {
    $record = $(if ($Problem -is [Management.Automation.ErrorRecord]) { $Problem } else { $null })
    $inner = $(if ($record) { $record.Exception } else { $Problem }).GetBaseException()
    if (-not $record -and $inner -is [Management.Automation.IContainsErrorRecord]) { $record = $inner.ErrorRecord }
    $places = $(if ($record -and $record.ScriptStackTrace) { $record.ScriptStackTrace -split "`r?`n" -replace '^at (.+?), .*: line (\d+)$', '$1:$2' | Select-Object -First 5 })
    return "$($inner.GetType().Name) 0x$($inner.HResult.ToString('X8')) $($inner.Data['Detail']) $($places -join ' < ')".Trim()
}

function Find-Thing([string] $MapFile) {
    $system = $env:SystemDrive
    $programs = @(Get-MoveProgram (Read-ProgramMap $MapFile))
    $owned = @{}
    foreach ($item in $programs) { foreach ($folder in $item.Folders) { $owned[$folder] = $item.Name } }
    $personal = @(Get-PersonalFolder)
    $drives = @([IO.DriveInfo]::GetDrives() | Where-Object { $_.IsReady -and $_.DriveType -eq 'Fixed' } | ForEach-Object { $_.Name.Substring(0, 2) })
    return @{
        Programs = @($programs | Sort-Object Name); Owned = $owned; System = $system; User = $env:USERPROFILE
        Personal = @($personal | ForEach-Object { $_.Path })
        Files = @(Get-FileTree $system $env:USERPROFILE $drives $personal $owned)
    }
}

# Counts until the window ends it. What the person looks at comes first.
function Measure-Thing($Found, $Shared) {
    $files = @($Found.Files | Where-Object { $_.Kind -eq 'files' })
    # Other drives stay as they are, so they can wait.
    $here = @($files | Where-Object { Test-Inside $_.Path "$($Found.System)\" })
    $rows = $here + $Found.Programs + @($files | Where-Object { $_ -notin $here }) + @($Found.Files | Where-Object { $_.Kind -eq 'settings' })
    $waiting = New-Object Collections.Generic.Queue[object]
    foreach ($row in $rows) { $waiting.Enqueue($row) }
    while (-not $Shared.Stop) {
        if ($Shared.Urgent.Count) {
            try { Measure-FileNode $Shared.Urgent.Dequeue() $Found.Personal { $Shared.Stop } } catch { }
            continue
        }
        if (-not $waiting.Count) { $Shared.Counted = $true; Start-Sleep -Milliseconds 200; continue }
        $one = $waiting.Peek()
        $stop = { $Shared.Stop -or $Shared.Urgent.Count }
        # Something that cannot be counted stays without a size. The copy names it.
        try {
            if ($one.PSObject.Properties['Bundle']) { Measure-Program $one $Found.System $stop }
            else { Measure-FileNode $one $Found.Personal $stop }
        } catch { }
        if (-not $Shared.Urgent.Count) { [void] $waiting.Dequeue() }
    }
}

# $Disk: the new virtual disk of a trial, or nothing for a folder.
function Write-Thing($Move, [string] $Disk, [string[]] $Personal, $Shared) {
    $each = {
        param($Path, $Size)
        if ($Shared.Stop) { throw 'Stopped.' }
        $Shared.Now = $Path
        $Shared.Done += $Size
    }
    foreach ($node in $Move.Files) {
        & $each $node.Path 0
        try { Measure-FileNode $node $Personal { $Shared.Stop } } catch { }
    }
    $checked = Get-CheckedMove $Move $(if ($Disk) { $Disk } else { $Move.Folder }) $each
    $Shared.Total = $checked.Need
    if ($Disk) { return Write-MoveDisk $Move $Disk $each $checked }
    return Write-MovePackage $Move $each $checked
}
