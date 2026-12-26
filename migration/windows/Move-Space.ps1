# Whether the drive of Windows has room for Universal OS. The installer makes the partition of Windows
# smaller and puts the new system behind it, so everything has to fit next to Windows for a while.
# The installer counts with the same rules and the same numbers. This only reads.

$Giga = 1000000000L          # the installer counts in these, and not in 1GB of Windows
$SystemRoom = 12 * $Giga     # the new system with room for updates
$LeastRoom = 16 * $Giga
# It stays free, so that Windows still starts. The new partitions begin and end at full megabytes.
$WindowsRoom = 2 * $Giga + 3MB
$PageFiles = 'pagefile.sys', 'swapfile.sys', 'hiberfil.sys'

# Folders of programs on the drive of Windows that are not in the list of files, but stand between
# files. The installer finds them and keeps them, so they count like kept files.
function Get-ProgramNode($Rows, $Choice, [string] $System) {
    foreach ($row in $Rows) {
        if (-not $row -or $Choice -contains $row -or -not (Test-Inside $row.Path "$System\")) { continue }
        if ($row.Kind -ne 'program') { Get-ProgramNode $row.Children $Choice $System; continue }
        if ($row.Path -notmatch '^[A-Za-z]:\\Program Files( \(x86\))?(\\|$)') { $row }
    }
}

# Whether a path on the drive of Windows is in a kept folder. $Kept: path -> decision. The nearest counts.
function Test-InKept([string] $Path, $Kept, [string] $System) {
    if (-not (Test-Inside $Path "$System\")) { return $false }
    for ($one = $Path.TrimEnd('\'); $one; $one = Split-Path $one) { if ($Kept.ContainsKey($one)) { return $Kept[$one] } }
    return $false
}

# What the new system takes over: every kept file on the drive of Windows once, and every part of a
# kept program. A part inside a kept folder does not count again, because the new system shares the
# space of both copies. Every other part counts in full, also one on another drive. $WithLocked: there is a password, so locked files come along.
# $Extra: files with sign-ins and passwords, by path.
# Gives the bytes, and whether something is not counted yet.
function Get-ComingBytes($Choice, $Temporary, $Nodes, $Programs, [string] $System, [bool] $WithLocked, [string[]] $Extra) {
    $sum = 0L; $open = $false
    $kept = @{}
    foreach ($node in $Choice) {
        $isKept = (Get-Decision $node) -ne $false
        $kept[$node.Path.TrimEnd('\')] = $isKept
        # The window works this out often, and there are hundreds of rows.
        if (-not $isKept -or -not $node.Path.StartsWith("$System\", [StringComparison]::OrdinalIgnoreCase)) { continue }
        if ($node.Bytes -lt 0) { $open = $true } else { $sum += $node.Bytes }
    }
    foreach ($node in $Nodes) { $kept[$node.Path.TrimEnd('\')] = $true }
    if ($Temporary.Keep) {
        foreach ($node in Get-TemporaryNode $Choice $Temporary) {
            if (-not (Test-Inside $node.Path "$System\")) { continue }
            if ($node.Bytes -lt 0) { $open = $true } else { $sum += $node.Bytes }
        }
    }
    foreach ($node in $Nodes) { if ($node.Bytes -lt 0) { $open = $true } else { $sum += $node.Bytes } }
    foreach ($item in $Programs) {
        if (-not $item.Keep) { continue }
        if ($null -eq $item.Sizes) { $open = $true; continue }
        foreach ($size in $item.Sizes) {
            if ($size.Kind -eq 'data' -and -not $item.Data) { continue }
            if ($size.Locked) { if ($WithLocked) { $sum += $size.Bytes }; continue }
            if (Test-InKept $size.Path $kept $System) { continue }
            # A piece can be left out of the package. What stays on its drive is taken from there as a whole.
            if ($size.Stays -or $item.Out -notcontains $size.Path) { $sum += $size.Bytes }
        }
    }
    foreach ($path in $Extra) {
        $file = New-Object IO.FileInfo $path
        if ($file.Exists) { $sum += $file.Length }
    }
    return $sum, $open
}

function Get-RequiredRoom([long] $Coming) {
    $all = $SystemRoom + $Coming + [long] [Math]::Floor([decimal] $Coming / 50)
    return [Math]::Max([long] $LeastRoom, [long] $all)
}

# The installer deletes these files, and Windows makes them again.
function Get-PageFileBytes([string] $System) {
    $sum = 0L
    foreach ($name in $PageFiles) {
        try { foreach ($file in (New-Object IO.DirectoryInfo "$System\").GetFiles($name)) { $sum += $file.Length } } catch { }
    }
    return $sum
}

# $Package: what is still going to be written to this drive.
function Get-AvailableRoom([long] $Free, [long] $PageFiles, [long] $Package) {
    return [Math]::Max([long] 0, [long] ($Free + $PageFiles - $WindowsRoom - $Package))
}

# The numbers as the installer says them: what is required and missing is rounded up, the rest down.
function Get-Fit([long] $Required, [long] $Available) {
    $missing = $Required - $Available
    [pscustomobject]@{
        Required = [long] [Math]::Ceiling([decimal] $Required / $Giga); Available = [long] [Math]::Floor([decimal] $Available / $Giga)
        Missing = $(if ($missing -gt 0) { [long] [Math]::Ceiling([decimal] $missing / $Giga) } else { 0L })
    }
}

# Counts something again that was counted before. The old size stays until the new one is known.
function Measure-Again($Node, [string[]] $Personal, [scriptblock] $Stop) {
    $new = $Node.PSObject.Copy()
    $new.Bytes = -1L
    if (Test-Path -LiteralPath $Node.Path) { Measure-FileNode $new $Personal $Stop } else { $new.Bytes = 0L; $new.Count = 0L }
    if ($new.Bytes -lt 0) { return }
    foreach ($name in 'Skipped', 'Temporary', 'Count', 'Online', 'Unread', 'Bytes') { $Node.$name = $new.$name }
}
