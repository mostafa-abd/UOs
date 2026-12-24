<#
Tries the image in a virtual computer of Windows (Hyper-V, in Windows 10 and 11 Pro). It has no
access to the disks and files of this computer. Run it as administrator:

  .\try-in-windows.ps1 -Folder D:\UniversalOS -Image .\out\universal-os-amd64.hybrid.iso
  .\try-in-windows.ps1 -Folder D:\UniversalOS -Remove

The first command makes the virtual computer, puts an icon on the desktop and opens it. The second
one deletes the virtual computer with everything in it.
#>
[CmdletBinding()]
param(
  # Holds the image and the virtual disk, about 8 GB after installing.
  [Parameter(Mandatory)] [string] $Folder,
  [string] $Image,
  [ValidateRange(1024, 16384)] [int] $MemoryMB = 2048,
  [ValidateRange(16, 1024)] [int] $DiskGB = 24,
  [ValidateRange(1, 16)] [int] $Processors = 4,
  [string] $Name = 'Universal OS',
  [switch] $Remove
)
$ErrorActionPreference = 'Stop'

$user = [Security.Principal.WindowsPrincipal][Security.Principal.WindowsIdentity]::GetCurrent()
if (-not $user.IsInRole([Security.Principal.WindowsBuiltInRole]::Administrator)) {
  throw 'Start PowerShell as administrator first.'
}
if (-not (Get-Command New-VM -ErrorAction SilentlyContinue)) {
  throw 'Hyper-V is off. Turn it on with this command and restart Windows: Enable-WindowsOptionalFeature -Online -All -FeatureName Microsoft-Hyper-V'
}

$disk = Join-Path $Folder 'disk.vhdx'
$copy = Join-Path $Folder 'universal-os.iso'
$icon = Join-Path ([Environment]::GetFolderPath('Desktop')) "$Name.lnk"
$old = Get-VM -Name $Name -ErrorAction SilentlyContinue

if ($Remove) {
  # Only what this script has made.
  if ($old) {
    if ($old.State -ne 'Off') { Stop-VM -VM $old -TurnOff -Force }
    Remove-VM -VM $old -Force
  }
  foreach ($file in $disk, $copy, $icon) { if (Test-Path $file) { Remove-Item $file } }
  "The virtual computer `"$Name`" is gone."
  return
}

if ($old) { throw "There is a virtual computer `"$Name`" already. Open it, or delete it with -Remove." }
if (-not $Image -or -not (Test-Path $Image)) { throw 'Say with -Image where the image (.iso) is.' }
if (Test-Path $disk) { throw "There is a virtual disk already: $disk" }

$free = [int]((Get-CimInstance Win32_OperatingSystem).FreePhysicalMemory / 1KB)
if ($free -lt $MemoryMB) {
  throw "Only $free MB of memory are free, and the virtual computer needs $MemoryMB MB. Close some programs, such as a browser with many tabs, and try again."
}

New-Item -ItemType Directory -Force $Folder | Out-Null
if ((Resolve-Path $Image).Path -ne $copy) { Copy-Item $Image $copy }

$vm = New-VM -Name $Name -Generation 2 -MemoryStartupBytes ($MemoryMB * 1MB) -Path $Folder -NewVHDPath $disk -NewVHDSizeBytes ($DiskGB * 1GB)
$count = [math]::Min($Processors, [Environment]::ProcessorCount)
Set-VM -VM $vm -ProcessorCount $count -StaticMemory -AutomaticStartAction Nothing -AutomaticStopAction ShutDown -CheckpointType Disabled
Set-VMVideo -VM $vm -ResolutionType Single -HorizontalResolution 1366 -VerticalResolution 768

# The network that Windows makes by itself. Without it there is no Store and no weather.
$network = Get-VMSwitch -Id 'c08cb7b8-9b3c-408e-8e30-5e16a3aeb444' -ErrorAction SilentlyContinue
if ($network) { Connect-VMNetworkAdapter -VMName $Name -SwitchName $network.Name }
else { Write-Warning 'The "Default Switch" of Hyper-V is missing, so the virtual computer has no network.' }

$medium = Add-VMDvdDrive -VM $vm -Path $copy -Passthru
# Debian is signed with the key that Microsoft has for others than Windows.
Set-VMFirmware -VM $vm -EnableSecureBoot On -SecureBootTemplate MicrosoftUEFICertificateAuthority -BootOrder (Get-VMHardDiskDrive -VM $vm), $medium

$shortcut = (New-Object -ComObject WScript.Shell).CreateShortcut($icon)
$shortcut.TargetPath = "$env:SystemRoot\System32\vmconnect.exe"
$shortcut.Arguments = "localhost `"$Name`""
$shortcut.Save()

Start-VM -VM $vm
& "$env:SystemRoot\System32\vmconnect.exe" localhost $Name
"The virtual computer `"$Name`" is ready. Its icon is on the desktop."
