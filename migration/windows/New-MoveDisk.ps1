<#
.SYNOPSIS
Makes the virtual disk (.vhdx) of a trial, waits, and closes it. "Move to Universal OS" starts it as administrator.

.DESCRIPTION
It uses what comes with every Windows 10 and 11. It makes a new file and touches no other disk. It
stays until the disk is closed, so that Windows asks for permission only once. When the program that
started it is gone, it closes the disk too.
#>

#Requires -Version 5.1

[CmdletBinding()]
param(
    [Parameter(Mandatory = $true)] [string] $File,
    [Parameter(Mandatory = $true)] [int] $Megabytes,
    # Gets the letter of the disk. $Answer.close asks to close it, and $Answer.closed says that it is.
    [Parameter(Mandatory = $true)] [string] $Answer,
    [Parameter(Mandatory = $true)] [int] $Owner
)

Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'

# New-VHD comes only with Hyper-V, and diskpart does not take a path with Arabic letters.
function New-DiskFile([string] $Path, [int] $Megabytes) {
    Add-Type -Namespace UniversalOS -Name Disk -MemberDefinition @'
[StructLayout(LayoutKind.Sequential)]
public struct Kind { public int Device; public Guid Vendor; }
[StructLayout(LayoutKind.Explicit)]
public struct Settings {
    [FieldOffset(0)] public int Version;
    [FieldOffset(8)] public Guid Id;
    [FieldOffset(24)] public ulong Size;
    [FieldOffset(32)] public uint Block;
    [FieldOffset(36)] public uint Sector;
    [FieldOffset(40)] public IntPtr Parent;
    [FieldOffset(48)] public IntPtr Source;
}
[DllImport("virtdisk.dll", CharSet = CharSet.Unicode)]
public static extern int CreateVirtualDisk(ref Kind kind, string path, int access, IntPtr security,
    int flags, int provider, ref Settings settings, IntPtr overlapped, out IntPtr handle);
[DllImport("kernel32.dll")]
public static extern bool CloseHandle(IntPtr handle);
'@
    $kind = New-Object UniversalOS.Disk+Kind
    $kind.Device = 3  # vhdx
    $kind.Vendor = [Guid] 'ec984aec-a0f9-47e9-901f-71415a66345b'  # Microsoft
    $settings = New-Object UniversalOS.Disk+Settings
    $settings.Version = 1
    $settings.Size = [uint64] $Megabytes * 1MB
    $settings.Sector = 512
    $handle = [IntPtr]::Zero
    $code = [UniversalOS.Disk]::CreateVirtualDisk([ref] $kind, $Path, 0x100000, [IntPtr]::Zero, 0, 0, [ref] $settings, [IntPtr]::Zero, [ref] $handle)
    if ($code) { throw (New-Object ComponentModel.Win32Exception $code) }
    [void] [UniversalOS.Disk]::CloseHandle($handle)
}

# The letter goes first, so that it never stands for a disk that is gone.
function Close-DiskFile([string] $Path) {
    $disk = Get-DiskImage -ImagePath $Path | Get-Disk
    foreach ($part in @($disk | Get-Partition | Where-Object { $_.DriveLetter })) {
        $part | Remove-PartitionAccessPath -AccessPath "$($part.DriveLetter):\"
    }
    # Another program may still look at the new disk for a moment.
    for ($try = 1; ; $try++) {
        try { [void] (Dismount-DiskImage -ImagePath $Path); return } catch { if ($try -ge 10) { throw } }
        Start-Sleep -Seconds 1
    }
}

$new = $false
try {
    if ($File -notmatch '^[A-Za-z]:\\[^"\r\n]+\.vhdx$') { throw 'This is not a place for a virtual disk.' }
    if (Test-Path -LiteralPath $File) { throw 'There is already a file with this name.' }
    New-DiskFile $File $Megabytes
    $new = $true
    # The disk comes from its own file here, so that no step can reach another one.
    $disk = Mount-DiskImage -ImagePath $File -StorageType VHDX -NoDriveLetter -PassThru | Get-DiskImage | Get-Disk
    if ("$($disk.PartitionStyle)" -ne 'RAW') { throw 'The new disk is not empty.' }
    # Windows asks the person to format every new letter it cannot read. So the letter comes last.
    $made = $disk | Initialize-Disk -PartitionStyle MBR -PassThru | New-Partition -UseMaximumSize
    if ($made.DriveLetter) { throw 'The new disk got a letter too early.' }
    [void] ($made | Format-Volume -FileSystem NTFS -NewFileSystemLabel 'UOS Move' -Confirm:$false)
    $made | Add-PartitionAccessPath -AssignDriveLetter
    $letter = ($made | Get-Partition).DriveLetter
    if (-not $letter) { throw 'There is no free drive letter.' }
    [IO.File]::WriteAllText($Answer, "ok ${letter}:")
    while (-not [IO.File]::Exists("$Answer.close") -and (Get-Process -Id $Owner -ErrorAction SilentlyContinue)) { Start-Sleep -Milliseconds 300 }
    # Without a word from the program the package is not complete, so its file goes too.
    if (-not [IO.File]::Exists("$Answer.close")) { throw 'The program that uses the disk is gone.' }
    $new = $false
    Close-DiskFile $File
    [IO.File]::WriteAllText("$Answer.closed", 'ok')
} catch {
    $why = $_
    if ($new) {
        try { Close-DiskFile $File } catch { try { [void] (Dismount-DiskImage -ImagePath $File) } catch { } }
        [IO.File]::Delete($File)
    }
    # Goes to a log, so there is no name of a file in it.
    $inner = $why.Exception.GetBaseException()
    [IO.File]::WriteAllText($Answer, "disk:$($why.InvocationInfo.ScriptLineNumber) $($inner.GetType().Name) 0x$($inner.HResult.ToString('X8'))")
    exit 1
}
