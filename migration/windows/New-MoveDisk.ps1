<#
.SYNOPSIS
Makes or closes the virtual disk (.vhdx) of a trial. "Move to Universal OS" starts it as administrator.

.DESCRIPTION
It uses diskpart, which comes with every Windows. It makes a new file and touches no other disk.
#>

#Requires -Version 5.1

[CmdletBinding()]
param(
    [Parameter(Mandatory = $true)] [ValidateSet('make', 'close')] [string] $Action,
    [Parameter(Mandatory = $true)] [string] $File,
    [Parameter(Mandatory = $true)] [string] $Answer,
    [int] $Megabytes
)

Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'

function Invoke-DiskPart([string[]] $Lines) {
    $script = [IO.Path]::GetTempFileName()
    try {
        [IO.File]::WriteAllText($script, ($Lines -join "`r`n") + "`r`n", [Text.Encoding]::Unicode)
        $text = & "$env:SystemRoot\System32\diskpart.exe" /s $script
        if ($LASTEXITCODE -ne 0) { throw (($text | Where-Object { $_ }) -join ' ') }
    } finally { [IO.File]::Delete($script) }
}

try {
    if ($File -notmatch '^[A-Za-z]:\\[^"\r\n]+\.vhdx$') { throw 'This is not a place for a virtual disk.' }
    if ($Action -eq 'close') {
        Invoke-DiskPart "select vdisk file=`"$File`"", 'detach vdisk'
        [IO.File]::WriteAllText($Answer, 'ok')
        return
    }
    if (Test-Path -LiteralPath $File) { throw 'There is already a file with this name.' }
    # In steps, so that no later step can reach another disk when an earlier one failed.
    Invoke-DiskPart "create vdisk file=`"$File`" maximum=$Megabytes type=expandable"
    Invoke-DiskPart "select vdisk file=`"$File`"", 'attach vdisk'
    $disk = Get-DiskImage -ImagePath $File | Get-Disk
    if ("$($disk.PartitionStyle)" -ne 'RAW') { throw 'The new disk is not empty.' }
    $made = $disk | Initialize-Disk -PartitionStyle MBR -PassThru | New-Partition -UseMaximumSize -AssignDriveLetter
    [void] ($made | Format-Volume -FileSystem NTFS -NewFileSystemLabel 'UOS Move' -Confirm:$false)
    [IO.File]::WriteAllText($Answer, "ok $($made.DriveLetter):")
} catch {
    [IO.File]::WriteAllText($Answer, "$($_.Exception.GetBaseException().Message)")
    exit 1
}
