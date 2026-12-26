# Works out the space for the replacement for made-up choices, and writes the results.
Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'
foreach ($name in 'Common', 'Programs', 'Move-Files', 'Move-Package', 'Move-Space') { . (Join-Path $PSScriptRoot "..\..\migration\windows\$name.ps1") }
$gb = 1000000000L
$me = 'C:\Users\Sam'

function New-Row([string] $Path, [double] $Size, $Keep, [string] $Kind = 'files') {
    $node = New-FileNode $Path $true $Kind '' $null
    $node.Bytes = [long] ($Size * $gb); $node.Keep = $Keep
    return $node
}
function New-Part([string] $Path, [double] $Size, [string] $Kind = 'data', [bool] $Stays = $false, [bool] $Locked = $false) {
    [pscustomobject]@{ Kind = $Kind; Stays = $Stays; Path = $Path; Bytes = [long] ($Size * $gb); Locked = $Locked }
}
function New-Choice($Sizes, [bool] $Keep = $true, [bool] $Data = $true, $Out = @()) { [pscustomobject]@{ Keep = $Keep; Data = $Data; Sizes = $Sizes; Out = $Out } }
function Get-Sum($Rows, $Programs, [bool] $Locked = $true, [bool] $WithTemporary = $false, $Internal = @()) {
    $temporary = [pscustomobject]@{ Keep = $WithTemporary; Nodes = @(New-Row "$me\AppData\Local\Temp" 7 $null 'temporary') }
    $sum, $open, $script:later = Get-ComingBytes $Rows $temporary @() $Programs 'C:' $Locked @() $Internal
    return "$($sum / $gb) $open"
}

$data = New-Row "$me\AppData" 10 $null 'settings'
$data.Temporary = @(New-Row "$me\AppData\Roaming\App\Cache" 2 $null 'temporary')
$inside = New-Part "$me\AppData\Roaming\App" 3
$away = New-Part 'D:\Games\Data' 2 'data' $true
$program = New-Part 'C:\Program Files\App' 1 'program'
$locked = New-Part "$me\AppData\Roaming\App\key" 0.5 'data' $false $true
$old = New-Row 'C:\Old' 4 $null
$game = New-Row 'C:\Old\Game' 1 $null 'program'
$hidden = New-Row 'C:\Program Files\App' 1 $null 'program'
$old.Children = @($game)
$result = [ordered]@{
    Files = Get-Sum @((New-Row "$me\Documents" 4 $true), (New-Row "$me\Downloads" 12 $false), (New-Row 'C:\Old' 1 $null), (New-Row 'D:\Films' 90 $true)) @()
    InKept = Get-Sum @($data) @(New-Choice @($inside))
    OutKept = Get-Sum @($data) @(New-Choice @($inside) $true $true @($inside.Path))
    Nearest = Get-Sum @($data, (New-Row "$me\AppData\Roaming\App" 3 $false 'settings')) @(New-Choice @($inside))
    OtherDrive = Get-Sum @(New-Row 'D:\Games' 9 $true) @(New-Choice @($away))
    InLeft = Get-Sum @(New-Row "$me\AppData" 10 $false 'settings') @(New-Choice @($inside))
    Away = Get-Sum @() @(New-Choice @($inside, $away))
    Later = (Get-Sum @() @(New-Choice @($inside, $away, (New-Part 'D:\Key' 1 'data' $true $true), (New-Part 'G:\App' 4 'program' $true))) $true $false @('D:', 'F:')), "$($later / $gb)"
    LaterNoData = (Get-Sum @() @(New-Choice @($program, $away) $true $false) $true $false @('D:')), "$($later / $gb)"
    AwayOut = Get-Sum @() @(New-Choice @($inside, $away) $true $true @($inside.Path, $away.Path))
    NoData = Get-Sum @() @(New-Choice @($program, $inside, $away) $true $false)
    NotKept = Get-Sum @() @(New-Choice @($program, $inside, $away) $false)
    Locked = Get-Sum @() @(New-Choice @($inside, $locked))
    NoPassword = Get-Sum @() @(New-Choice @($inside, $locked)) $false
    Temporary = (Get-Sum @($data) @()), (Get-Sum @($data) @() $true $true), (Get-Sum @(New-Row "$me\AppData" 10 $false 'settings') @() $true $true)
    Rooms = @(@(Get-OtherRoom @{ 'D:' = 3GB; 'E:' = 30GB; 'F:' = 28GB; 'G:' = 0.9GB; 'H:' = 0L } 'E:\Moves' 5GB) + @(Get-OtherRoom @{ 'E:' = 5.5GB } 'e:\' 5GB) | ForEach-Object { "$($_.Letter) $($_.Free / 1GB)" })
    Open = Get-Sum @(New-Row "$me\Documents" -0.000000001 $true) @(New-Choice $null)
    Between = @(Get-ProgramNode @($old, $hidden) @() 'C:' | ForEach-Object { $_.Path })
    Required = @(0, 3.9, 4, 10, 60 | ForEach-Object { (Get-RequiredRoom ([long] ($_ * $gb))) / $gb })
    Available = (Get-AvailableRoom (17 * $gb + 3MB) (8 * $gb) (5 * $gb)) / $gb
    None = Get-AvailableRoom $gb 0 0
    Fits = Get-Fit (16 * $gb) (16 * $gb)
    ByOne = Get-Fit (16 * $gb) (16 * $gb - 1)
    Real = Get-Fit (Get-RequiredRoom (24 * $gb)) (Get-AvailableRoom (17 * $gb) (8 * $gb) 0)
}
[Console]::Out.Write((ConvertTo-Json $result))
