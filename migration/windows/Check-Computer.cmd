@echo off
rem Does this computer fit for Universal OS? Double-click this file in Windows 8.1, 10 or 11.
rem It only reads. It installs nothing, changes nothing, sends nothing, and needs no administrator.
rem The second half of this file is a script for the PowerShell that comes with Windows.
title Does this computer fit?
set "UNIVERSAL_OS_CHECK=%~f0"
"%SystemRoot%\System32\WindowsPowerShell\v1.0\powershell.exe" -NoLogo -NoProfile -ExecutionPolicy Bypass -Command "$text = [IO.File]::ReadAllText($env:UNIVERSAL_OS_CHECK); Invoke-Expression $text.Substring($text.IndexOf('#PS' + '#'))"
echo.
pause
exit /b
#PS#

# The rules of Universal OS, copied by "node scripts/fit-check.mjs" from system/data/fit.json.
$Rules = @'
{"answers": {
"works": ["This computer is compatible","Everything that was checked is suitable for Universal OS."],
"limits": ["This computer is compatible, with limitations","Universal OS runs on it. The marked components show what to expect."],
"no": ["This computer is not compatible","The marked components must be changed first."]
}, "parts": [
{"id":"processor","name":"Processor","rules":[{"fact":"bits","not":64,"state":"no","text":"Universal OS requires a 64-bit processor for PCs (x86-64)."},{"fact":"cpu","in":[["AuthenticAMD",15,0,31]],"state":"no","text":"It is one of the first 64-bit processors and lacks instructions that the desktop requires (SSE3)."},{"fact":"cpu","in":[["GenuineIntel",15,0,255],["GenuineIntel",6,0,25],["GenuineIntel",6,28,29],["GenuineIntel",6,38,39],["GenuineIntel",6,53,54],["AuthenticAMD",15,32,255],["AuthenticAMD",16,0,255],["AuthenticAMD",17,0,255],["AuthenticAMD",18,0,255],["AuthenticAMD",20,0,255]],"state":"limits","text":"It is an older processor and lacks newer instructions (SSE4.2). The desktop runs, but slowly, and some apps may not start."},{"state":"works","text":"64-bit, and recent enough for all apps."}]},
{"id":"start","name":"Startup","rules":[{"fact":"firmware","is":32,"state":"no","text":"It starts with a 32-bit UEFI, and the startup programs of Universal OS are 64-bit."},{"fact":"secureBoot","is":true,"state":"works","text":"Secure Boot is on and can stay on."},{"fact":"secureBoot","is":false,"state":"works","text":"Secure Boot is off or not available. Universal OS starts with and without it."}]},
{"id":"memory","name":"Memory","rules":[{"fact":"memory","below":1400,"state":"no","text":"At least 2 GB are required."},{"fact":"memory","below":3500,"state":"limits","text":"Sufficient for the desktop, the web and office work. Keep only a few apps open. Android will be slow."},{"fact":"memory","below":1000000000,"state":"works","text":"Sufficient, including for Android and Windows apps."}]},
{"id":"disk","name":"Disk","rules":[{"fact":"disk","is":null,"state":"no","text":"No internal disk was found in this computer."},{"fact":"disk","below":16000000000,"state":"no","text":"At least 16 GB are required."},{"fact":"health","is":"bad","state":"no","text":"The disk reports that it is failing. Save your files and replace the disk first."},{"fact":"health","is":"worn","state":"limits","text":"Some areas of the disk are already damaged. Keep a backup and consider replacing the disk."},{"fact":"kind","is":"disk","state":"limits","text":"It is a hard disk. Everything works, but starting and opening apps take longer than with an SSD."},{"fact":"disk","below":32000000000,"state":"limits","text":"There is little space for apps and files."},{"state":"works","text":"Large enough."}]},
{"id":"graphics","name":"Graphics","rules":[{"fact":"graphics","is":"free","state":"works","text":"Its free driver is included."},{"fact":"graphics","is":"closed","state":"works","text":"The driver of its manufacturer is used."},{"fact":"graphics","is":"nvidia","state":"limits","text":"The free driver shows the desktop, but often slowly. For many of these cards, Settings can install the driver of NVIDIA."},{"state":"limits","text":"No driver for it is known here, so the processor draws the desktop. This is suitable for work, but not for games."}]},
{"id":"wifi","name":"Wi-Fi","rules":[{"fact":"wifi","is":"works","state":"works","text":"Its driver is included."},{"fact":"wifi","is":"missing","state":"works","text":"This computer has no Wi-Fi. A network cable works, and so do most USB adapters for Wi-Fi."},{"fact":"wifi","is":"file","state":"limits","text":"A file for it is missing. It is installed automatically as soon as another network is available, such as a cable."},{"fact":"wifi","is":"closed","state":"limits","text":"Its driver or a file for it is not free software. Settings downloads it after you agree, over a network cable or the USB cable of a phone."},{"fact":"wifi","is":"newer","state":"limits","text":"It is newer than the system. A newer kernel is installed automatically as soon as another network is available, such as a cable."},{"fact":"wifi","is":"none","state":"limits","text":"No driver for it is known. Use a network cable or a USB adapter for Wi-Fi."},{"state":"limits","text":"It is not in the list, so its compatibility is unknown. Start Universal OS from the USB stick to test it."}]},
{"id":"battery","name":"Battery","rules":[{"fact":"battery","is":null,"state":null},{"fact":"battery","below":50,"state":"limits","text":"It holds less than half of its original capacity. The installation requires the charger."},{"state":"works","text":"It is in good condition."}]}
], "pci": {
"free": ["8086","1002","1022","1AF4","15AD","80EE","1234","1B36"],
"wifi": ["8086","168C","17CB","10EC","14C3","1814","14E4","1AE9","11AB","1B4B"],
"closed": ["14E4:4306","14E4:4307","14E4:4311","14E4:4312","14E4:4313","14E4:4315","14E4:4318","14E4:4319","14E4:4320","14E4:4321","14E4:4322","14E4:4324","14E4:4328","14E4:4329","14E4:432A","14E4:432B","14E4:432C","14E4:432D","14E4:4331","14E4:4350","14E4:4358","14E4:4359","14E4:4365","14E4:43A0","14E4:43B1"],
"newer": ["10EC:8813","10EC:892B","14C3:0738","14C3:6639","14C3:7902","14C3:7927","14C3:7928","14C3:7935","14C3:7993","14C3:799B","17CB:0116","17CB:011A","17CB:1112","14E4:4417","14E4:449D"]
}}
'@

function Test-Rule($Rule, $Facts) {
    if (-not $Rule.fact) { return $true }
    $fact = $Facts.($Rule.fact)
    if ($Rule.PSObject.Properties['is']) {
        if ($null -eq $fact -or $null -eq $Rule.is) { return ($null -eq $fact -and $null -eq $Rule.is) }
        return $fact -eq $Rule.is
    }
    if ($null -eq $fact) { return $false }
    if ($Rule.PSObject.Properties['not']) { return $fact -ne $Rule.not }
    if ($Rule.PSObject.Properties['below']) { return [double] $fact -lt [double] $Rule.below }
    # Maker and family of a processor, and the first and the last model.
    foreach ($range in $Rule.in) {
        if ($fact[0] -eq $range[0] -and $fact[1] -eq $range[1] -and
            $fact[2] -ge $range[2] -and $fact[2] -le $range[3]) { return $true }
    }
    return $false
}

# The first rule that is true counts. The worst part decides for the computer.
function Get-Answer($Table, $Facts) {
    $parts = @(foreach ($part in $Table.parts) {
        foreach ($rule in $part.rules) {
            if (-not (Test-Rule $rule $Facts)) { continue }
            if ($rule.state) {
                New-Object PSObject -Property @{ id = $part.id; name = $part.name; state = $rule.state; text = $rule.text }
            }
            break
        }
    })
    $states = @($parts | ForEach-Object { $_.state })
    $answer = 'works'
    if ($states -contains 'limits') { $answer = 'limits' }
    if ($states -contains 'no') { $answer = 'no' }
    New-Object PSObject -Property @{ answer = $answer; title = $Table.answers.$answer[0]; text = $Table.answers.$answer[1]; parts = $parts }
}

# "PCI\VEN_8086&DEV_24FD&SUBSYS..." becomes "8086:24FD".
function Get-PciNumber([string] $Id) {
    if ($Id -match '^PCI\\VEN_([0-9A-F]{4})&DEV_([0-9A-F]{4})') { return ('{0}:{1}' -f $Matches[1], $Matches[2]).ToUpper() }
}

# One word for all adapters: the best of them counts.
function Get-WifiWord($Table, [string[]] $Pci, [bool] $HasOther) {
    $found = @(foreach ($number in $Pci) {
        if ($Table.pci.closed -contains $number) { 'closed' }
        elseif ($Table.pci.newer -contains $number) { 'newer' }
        elseif ($Table.pci.wifi -contains $number.Split(':')[0]) { 'works' }
        else { 'unknown' }
    })
    if ($HasOther) { $found += 'unknown' }
    foreach ($word in 'works', 'closed', 'newer', 'unknown') { if ($found -contains $word) { return $word } }
    return 'missing'
}

function Get-GraphicsWord($Table, [string[]] $Pci) {
    $makers = @($Pci | Where-Object { $_ } | ForEach-Object { $_.Split(':')[0] })
    foreach ($maker in $makers) { if ($Table.pci.free -contains $maker) { return 'free' } }
    if ($makers -contains '10DE') { return 'nvidia' }
    return $null
}

# Processor, family and model, from "Intel64 Family 6 Model 142 Stepping 10".
function Get-ProcessorNumber([string] $Maker, [string] $Text) {
    if ($Text -match 'Family (\d+) Model (\d+)') { return @($Maker, [int] $Matches[1], [int] $Matches[2]) }
}

# An SSD with enough room, or else the largest disk.
function Select-Disk($Disks) {
    $Disks | Sort-Object -Descending @{ Expression = { $_.kind -eq 'ssd' -and $_.size -ge 32e9 } }, @{ Expression = { [double] $_.size } } | Select-Object -First 1
}

# Every question can fail on some computer. Then its part is not judged.
function Get-Wmi([string] $Class, [string] $Space = 'root\cimv2', [string] $Filter) {
    $more = @{}
    if ($Filter) { $more.Filter = $Filter }
    try { @(Get-CimInstance -ClassName $Class -Namespace $Space -ErrorAction Stop @more) } catch { @() }
}

function Get-RegistryNumber([string] $Path, [string] $Name) {
    $item = Get-ItemProperty -LiteralPath "HKLM:\SYSTEM\CurrentControlSet\Control$Path" -ErrorAction SilentlyContinue
    if ($null -ne $item -and $item.PSObject.Properties[$Name]) { return [int] $item.$Name }
}

function Get-InsideDisk {
    $modern = @(Get-Wmi 'MSFT_PhysicalDisk' 'root\Microsoft\Windows\Storage' | Where-Object { $_.BusType -notin 7, 12, 14, 15 -and $_.Size -gt 0 })
    if ($modern.Count) {
        foreach ($disk in $modern) {
            $kind = switch ([int] $disk.MediaType) { 3 { 'disk' } 4 { 'ssd' } default { if ($disk.BusType -in 13, 17) { 'ssd' } } }
            $health = switch ([int] $disk.HealthStatus) { 0 { 'good' } 1 { 'worn' } 2 { 'bad' } }
            New-Object PSObject -Property @{ name = "$($disk.FriendlyName)"; size = [double] $disk.Size; kind = $kind; health = $health }
        }
        return
    }
    foreach ($disk in Get-Wmi 'Win32_DiskDrive' | Where-Object { $_.InterfaceType -ne 'USB' -and $_.Size -gt 0 }) {
        $health = if ($disk.Status -eq 'Pred Fail') { 'bad' }
        New-Object PSObject -Property @{ name = "$($disk.Model)"; size = [double] $disk.Size; kind = $null; health = $health }
    }
}

# How much the battery holds of what it held when it was new, in percent.
function Get-BatteryHealth {
    if (-not (Get-Wmi 'Win32_Battery').Count) { return $null }
    $new = @(Get-Wmi 'BatteryStaticData' 'root\wmi')
    $now = @(Get-Wmi 'BatteryFullChargedCapacity' 'root\wmi')
    if ($new.Count -and $now.Count -and $new[0].DesignedCapacity -gt 0) {
        return [Math]::Min(100, 100 * $now[0].FullChargedCapacity / $new[0].DesignedCapacity)
    }
    # Some drivers only answer the report of Windows. The file is deleted at once.
    $file = Join-Path $env:TEMP "universal-os-battery-$PID.xml"
    try {
        $null = powercfg.exe /batteryreport /xml /output $file 2>&1
        $battery = @(([xml](Get-Content -LiteralPath $file -Raw)).BatteryReport.Batteries.Battery)[0]
        if ([double] $battery.DesignCapacity -gt 0) {
            return [Math]::Min(100, 100 * [double] $battery.FullChargeCapacity / [double] $battery.DesignCapacity)
        }
    } catch { } finally { Remove-Item -LiteralPath $file -ErrorAction SilentlyContinue }
    return $null
}

function Get-Facts($Table) {
    $processor = Get-Wmi 'Win32_Processor' | Select-Object -First 1
    $is64 = [Environment]::Is64BitOperatingSystem
    # 5 and 12 are processors by ARM, as in some tablets.
    $bits = if ($processor.Architecture -in 5, 12) { 'arm' } elseif ($is64) { 64 } else { [int] $processor.DataWidth }

    $memory = (Get-Wmi 'Win32_ComputerSystem' | Select-Object -First 1).TotalPhysicalMemory
    # Windows with 32 bit does not see all of it.
    if (-not $is64) {
        $sum = (Get-Wmi 'Win32_PhysicalMemory' | Measure-Object Capacity -Sum).Sum
        if ($sum -gt $memory) { $memory = $sum }
    }

    # Windows and the UEFI that starts it always have the same number of bits.
    $isUefi = (Get-RegistryNumber '' 'PEFirmwareType') -eq 2
    $firmware = if ($isUefi) { if ($is64) { 64 } else { 32 } }
    $secure = Get-RegistryNumber '\SecureBoot\State' 'UEFISecureBootEnabled'

    $disk = Select-Disk @(Get-InsideDisk)
    $cards = @(Get-Wmi 'Win32_VideoController' | Where-Object { $_.PNPDeviceID -like 'PCI\*' })
    # 0280 is the class of Wi-Fi. It is also there when Windows has no driver for it.
    $radios = @(Get-Wmi 'Win32_PnPEntity' -Filter "DeviceID LIKE 'PCI%'" | Where-Object { "$($_.HardwareID)" -match '&CC_0280' })
    $others = @(Get-Wmi 'Win32_NetworkAdapter' | Where-Object {
        $_.PNPDeviceID -match '^(USB|SD)\\' -and $_.Name -match 'wireless|wi-?fi|802\.11|wlan' })

    @{
        facts = @{
            bits = $bits
            cpu = Get-ProcessorNumber $processor.Manufacturer $processor.Description
            memory = $(if ($memory) { [Math]::Floor($memory / 1MB) })
            firmware = $firmware
            secureBoot = $(if ($null -ne $secure) { $secure -eq 1 } else { $false })
            disk = $disk.size
            kind = $disk.kind
            health = $disk.health
            graphics = Get-GraphicsWord $Table @($cards | ForEach-Object { Get-PciNumber $_.PNPDeviceID })
            wifi = Get-WifiWord $Table @($radios | ForEach-Object { Get-PciNumber $_.DeviceID }) ($others.Count -gt 0)
            battery = Get-BatteryHealth
        }
        names = @{
            processor = "$($processor.Name)".Trim()
            start = $(if ($isUefi) { 'UEFI' } else { 'BIOS' })
            memory = $(if ($memory) { '{0} GB' -f [Math]::Max(1, [Math]::Round($memory / 1GB)) })
            disk = $(if ($disk) { '{0}, {1} GB' -f $disk.name, [Math]::Round($disk.size / 1e9) })
            graphics = ($cards | ForEach-Object { $_.Name }) -join ', '
            wifi = (@($radios) + $others | ForEach-Object { $_.Name }) -join ', '
        }
    }
}

function Show-Answer {
    if ($PSVersionTable.PSVersion.Major -lt 3) {
        Write-Host 'This check needs Windows 8.1 or newer.'
        Write-Host 'On an older one, start Universal OS from the USB stick. The same check is in it.'
        return
    }
    Write-Host 'Looking at this computer. This takes some seconds...'
    $table = $Rules | ConvertFrom-Json
    $computer = Get-Facts $table
    $found = Get-Answer $table $computer.facts
    $words = @{ works = 'works'; limits = 'with limits'; no = 'does not fit' }
    $colors = @{ works = 'Green'; limits = 'Yellow'; no = 'Red' }

    Write-Host ''
    Write-Host $found.title -ForegroundColor $colors[$found.answer]
    Write-Host $found.text
    foreach ($part in $found.parts) {
        Write-Host ''
        Write-Host ('{0,-11}' -f $part.name) -NoNewline
        Write-Host ('{0,-14}' -f $words[$part.state]) -NoNewline -ForegroundColor $colors[$part.state]
        Write-Host $computer.names[$part.id]
        Write-Host (' ' * 11 + $part.text)
    }
    Write-Host ''
    Write-Host 'Nothing was changed on this computer, and nothing was sent.'
    Write-Host 'The surest check: start Universal OS from a USB stick and try it. That changes nothing either.'
}

# The tests load the functions and ask on their own.
if (-not $env:UNIVERSAL_OS_CHECK_TEST) { Show-Answer }
