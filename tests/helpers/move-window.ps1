# Tries "Move to Universal OS" with a made-up computer. No window ever appears on the screen:
#   move-window.ps1 [-Pictures FOLDER]        draws every page and writes its texts
#   move-window.ps1 -Walk FOLDER              goes through all pages while sizes are still counted
#   move-window.ps1 -Pack FOLDER [-Disk]      packs two made-up files as a trial
# The last two use the real window with its timer, but far outside of every screen.
param([string] $Pictures, [string] $Walk, [string] $Pack, [switch] $Disk)

Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'
. (Join-Path $PSScriptRoot '..\..\migration\windows\Move-Window.ps1') -NoShow
[Console]::OutputEncoding = New-Object Text.UTF8Encoding $false

# --- The made-up computer -------------------------------------------------------

function Get-FreeSpace { 212GB }
function Get-Target {
    [pscustomobject]@{ Path = 'C:\'; Free = 21GB; Windows = $true }
    [pscustomobject]@{ Path = 'E:\'; Free = 212GB; Windows = $false }
}
function Get-ProfileCount($Item) { if ($Item.Id -eq 'chrome') { 2 } else { 1 } }
function Find-SignInFile([string] $Id) {
    if ($Id -eq 'chrome') { [pscustomobject]@{ Name = 'chrome.uosmove'; FullName = 'C:\Users\Sam\Downloads\chrome.uosmove'; LastWriteTime = [datetime] '2026-01-01T10:32:00' } }
}
$me = 'C:\Users\Sam'
function New-Made([string] $Path, [string] $Kind, [string] $To, [double] $Bytes, $Parent, [bool] $Folder = $true) {
    $node = New-FileNode $Path $Folder $Kind $To $Parent
    $node.Bytes = [long] $Bytes; $node.Count = 1
    if ($Folder) { $node.Children = @() }
    return $node
}
$documents = New-Made "$me\Documents" 'files' '~/Documents' 3.4GB
$documents.Children = @(
    (New-Made "$me\Documents\School" 'files' '~/Documents/School' 1.1GB $documents),
    (New-Made "$me\Documents\Old invoices" 'files' '~/Documents/Old invoices' 640MB $documents),
    (New-Made "$me\Documents\Recipes.docx" 'files' '~/Documents/Recipes.docx' 2MB $documents $false)
)
$rows = @(
    (New-Made "$me\Desktop" 'files' '~/Desktop' 820MB), $documents, (New-Made "$me\Downloads" 'files' '~/Downloads' 12.6GB),
    (New-Made "$me\Pictures" 'files' '~/Pictures' 41.2GB), (New-Made 'C:\Family trip.mp4' 'files' '~/From Windows/C/Family trip.mp4' 2.3GB $null $false),
    (New-Made 'C:\Old laptop' 'files' '~/From Windows/C/Old laptop' -1), (New-Made 'E:\Series' 'files' '~/From Windows/E/Series' 88GB),
    (New-Made "$me\AppData" 'settings' '~/From Windows/C/Users/Sam/AppData' 9GB)
)
Set-Decision $rows[0] $true; Set-Decision $documents $true; Set-Decision $documents.Children[1] $false
Set-Decision $rows[2] $false; Set-Decision $rows[3] $true
$State.Open[$documents.Path] = $true

$map = Read-ProgramMap $MapFile
$programs = @(foreach ($id in 'edge', 'chrome', 'telegram', 'vscode', 'vlc', 'winrar', 'netmod', 'twinkle-tray', 'office') {
    $rule = $map.programs | Where-Object { $_.id -eq $id }
    $data = @([pscustomobject]@{ Path = "$me\AppData\Roaming\$id"; To = "~/$id" })
    [pscustomobject]@{
        Id = $id; Name = $rule.name; Version = '1'; Way = $rule.way; Target = "$($rule.target)"
        SignIn = $(if ($rule.PSObject.Properties['signIn']) { $rule.signIn } else { 'unknown' })
        SignInNote = $(if ($rule.PSObject.Properties['signInNote']) { $rule.signInNote } else { '' })
        Bundle = [pscustomobject]@{ Data = $data }; Copied = $true; Folders = @(); Keep = $id -ne 'office'; Data = $true; Decided = $true
        Sizes = @([pscustomobject]@{ Kind = 'data'; Stays = $false; Bytes = 180MB })
    }
})
$State.Found = @{ Programs = $programs; Owned = @{}; System = 'C:'; User = $me; Personal = @(); Files = $rows }
$State.SignIns.edge = "$me\Downloads\edge.uosmove"

# --- The pages --------------------------------------------------------------------

function Get-Words($Element) {
    if ($Element -is [Windows.Controls.TextBlock]) {
        if ($Element.Visibility -eq 'Visible') { (New-Object Windows.Documents.TextRange $Element.ContentStart, $Element.ContentEnd).Text }
        return
    }
    if ($Element -is [Windows.Controls.ContentControl] -and $Element.Content -is [string]) { $Element.Content; return }
    foreach ($child in [Windows.LogicalTreeHelper]::GetChildren($Element)) { if ($child -is [Windows.DependencyObject]) { Get-Words $child } }
}

function Save-Picture([string] $Name, [int] $Height) {
    $Root.Measure((New-Object Windows.Size 1000, $Height))
    $Root.Arrange((New-Object Windows.Rect 0, 0, 1000, $Height))
    $Root.UpdateLayout()
    $picture = New-Object Windows.Media.Imaging.RenderTargetBitmap 1000, $Height, 96, 96, ([Windows.Media.PixelFormats]::Pbgra32)
    $picture.Render($Root)
    $file = New-Object Windows.Media.Imaging.PngBitmapEncoder
    $file.Frames.Add([Windows.Media.Imaging.BitmapFrame]::Create($picture))
    $stream = [IO.File]::Create((Join-Path $Pictures "$Name.png"))
    try { $file.Save($stream) } finally { $stream.Dispose() }
}

function Push-Button($Button) {
    if (-not $Button.IsEnabled) { throw "The button cannot be used: $($Button.Content)" }
    $Button.RaiseEvent((New-Object Windows.RoutedEventArgs ([Windows.Controls.Button]::ClickEvent)))
}

# Lets the window do everything that waits, also what its timer wants.
function Invoke-Waiting([int] $Milliseconds = 0) {
    $watch = [Diagnostics.Stopwatch]::StartNew()
    do {
        $Window.Dispatcher.Invoke([Action] { }, [Windows.Threading.DispatcherPriority]::ApplicationIdle)
        if ($Milliseconds) { Start-Sleep -Milliseconds 20 }
    } while ($watch.ElapsedMilliseconds -lt $Milliseconds)
}

function Wait-For([scriptblock] $What) {
    $watch = [Diagnostics.Stopwatch]::StartNew()
    while (-not (& $What)) {
        if ($watch.Elapsed.TotalSeconds -gt 60) { throw "This took too long: $What" }
        Invoke-Waiting 100
    }
}

# A message goes into a list here. Like a real box, it lets the window go on while it is open.
$Boxes = New-Object Collections.Generic.List[string]
function Show-Box([string] $Text) { $Boxes.Add($Text); Invoke-Waiting 700 }

function Open-Hidden {
    $Window.WindowStartupLocation = 'Manual'
    $Window.Left = -32000; $Window.Top = -32000
    $Window.ShowActivated = $false; $Window.ShowInTaskbar = $false
    $Window.Show()
    $Timer.Start()
}

function Close-Hidden {
    $watch = [Diagnostics.Stopwatch]::StartNew()
    $Timer.Stop()
    Stop-Work
    $Window.Close()
    return $watch.ElapsedMilliseconds
}

New-MoveWindow
if ($Walk) {
    $LogFile = "$Walk\log.txt"
    # Programs that nobody knows, and nothing counted yet, as on a real computer.
    foreach ($id in 'app-1', 'app-2') {
        $new = $programs[0].PSObject.Copy()
        $new.Id = $id; $new.Name = $id; $new.Way = 'unknown'; $new.Target = $null; $new.SignIn = $null; $new.SignInNote = ''
        $new.Bundle = [pscustomobject]@{ Data = @() }; $new.Copied = $id -eq 'app-1'
        $State.Found.Programs += $new
    }
    $sizes = @{}
    function Reset-Size {
        foreach ($item in $State.Found.Programs) { $item.Sizes = $null }
        foreach ($node in $State.Found.Files) { $node.Bytes = -1L }
    }
    # Counts slowly, so that every page is looked at while it goes on.
    function Start-Counting {
        Start-Work '$(foreach ($one in $Found.Programs + $Found.Files) {
            if ($Shared.Stop) { return }
            Start-Sleep -Milliseconds 1200
            if ($one.PSObject.Properties["Bundle"]) { $one.Sizes = @() } else { $one.Bytes = 5MB }
        })' @{ Found = $State.Found }
    }
    $been = New-Object Collections.Generic.List[string]
    $still = 0
    try {
        # First while the programs are still looked for: only the language can be changed.
        $found = $State.Found
        $State.Found = $null
        Show-Page
        Open-Hidden
        foreach ($again in 1, 2) { Push-Button $Language; Invoke-Waiting 350 }
        $early = $Next.IsEnabled
        $State.Found = $found

        foreach ($tongue in 'en', 'ar') {
            $State.Language = $tongue
            foreach ($wait in 350, 0) {
                $State.Page = 'Welcome'
                Reset-Size
                Start-Counting
                Show-Page
                foreach ($button in @($Next) * 4 + @($Back) * 4 + @($Next) * 4) {
                    Push-Button $button
                    Invoke-Waiting $wait
                    if (@($State.Found.Programs | Where-Object { $null -eq $_.Sizes }).Count) { $still++ }
                    $been.Add("$tongue $($State.Page)")
                    foreach ($view in @($Views.Values)) {
                        # Every answer of every row, and back again.
                        if ($view.ContainsKey('Item')) { foreach ($answer in $view.Keep, $view.Data) { Push-Button $answer.Children[1]; Push-Button $answer.Children[0] } }
                        elseif ($view.Answer) { Push-Button $view.Answer.Children[1]; Push-Button $view.Answer.Children[1] }
                    }
                    if ($State.Page -eq 'Programs') { $rows = $Views.Count }
                }
                foreach ($again in 1, 2) { Push-Button $Language; Invoke-Waiting $wait }
            }
        }
        $calm = $Boxes.Count
        # Now something goes wrong in the timer and in a button, again and again.
        $real = ${function:Update-Window}
        function Update-Window { throw 'C:\Users\Sam\secret.txt' }
        Invoke-Waiting 700
        function Update-Window { }
        $loud = $Boxes.Count
        function Step-Next { $empty = @{}; $empty.Nothing }
        try { Push-Button $Next } catch { Show-Problem $_.Exception }
        # And in the work next to the window. The start page says so, and offers to try again.
        ${function:Update-Window} = $real
        $State.Page = 'Welcome'; $State.Found = $null
        $before = $Boxes.Count
        Start-Work '$(function Read-Secret { throw "C:\Users\Sam\secret.txt" }; Read-Secret)' @{}
        Wait-For { $Work.Handle.IsCompleted }
        Update-Window
        $failed = @{ Text = @(Get-Words $Root); Next = $Next.Content; Usable = $Next.IsEnabled; Boxes = $Boxes.Count - $before }
        [Console]::Out.Write((ConvertTo-Json @{
            Failed = $failed; Early = $early; Steps = $been; Still = $still; Rows = $rows; Calm = $calm; Loud = $loud; Boxes = $Boxes
            Log = [IO.File]::ReadAllText($LogFile)
        }))
    } finally { $closed = Close-Hidden }
    if ($closed -gt 3000) { throw "Closing took $closed ms." }
    return
}
if ($Pack) {
    foreach ($name in 'one', 'two') {
        [void] [IO.Directory]::CreateDirectory("$Pack\$name")
        [IO.File]::WriteAllText("$Pack\$name\file.txt", "This is $name.")
    }
    $State.Found = @{
        Programs = @(); Owned = @{}; System = $Pack.Substring(0, 2); User = $me; Personal = @()
        Files = @('one', 'two' | ForEach-Object { New-FileNode "$Pack\$_" $true 'files' "~/$_" $null })
    }
    $State.Open.Clear(); $State.SignIns.Clear()
    $State.Language = 'en'; $State.Target = "$Pack\target"; $State.Trial = $true; $State.Disk = [bool] $Disk
    [void] [IO.Directory]::CreateDirectory($State.Target)
    try {
        Start-Counting
        Show-Page
        Open-Hidden
        Push-Button $Next
        Wait-For { $State.Found.Files[1].Bytes -gt 0 }
        $rows = $Views["$Pack\one"], $Views["$Pack\two"]
        Push-Button $rows[0].Answer.Children[0]
        Push-Button $rows[1].Answer.Children[1]
        Push-Button $rows[1].Arrow
        $seen = @($rows[0].Under.Text, $rows[1].Under.Text, $rows[1].Inside.Children.Count)
        foreach ($page in 'Programs', 'Sign-ins', 'Summary') {
            Push-Button $Next
            if ($State.Page -ne $page) { throw "The page is $($State.Page) and not $page." }
        }
        Push-Button $Next
        Wait-For { $State.Page -eq 'End' }
        $first = @{ Seen = $seen; Error = $State.Error; Folder = $State.Done.Folder; Files = $State.Done.Files }
        # A second package in the same place is refused, and Back leads to the choices again.
        if (-not $Disk) {
            $State.Page = 'Summary'; Show-Page
            Push-Button $Next
            Wait-For { $State.Page -eq 'End' }
            $first.Again = $State.Error
            Push-Button $Back
            $first.Page = $State.Page
        }
        $first.Boxes = $Boxes
        [Console]::Out.Write((ConvertTo-Json $first))
    } finally { [void] (Close-Hidden) }
    return
}
$Window.Content = $null  # so that it can be drawn without a window
$left = @((New-LeftOut "$me\Documents\Budget.xlsx" 'stored online only'), (New-LeftOut "$me\AppData\Roaming\Telegram Desktop\tdata" 'gives access to an account'))
$left += @(1..5000 | ForEach-Object { New-LeftOut "$me\Documents\$_.txt" 'in use by another program' })
$done = [pscustomobject]@{ Folder = 'E:\Universal OS Move'; Files = 18204; Bytes = 1.4GB; Left = $left }
$pagesToShow = @(
    @('1-welcome', 'Welcome', 560), @('2-files', 'Files', 1250), @('3-programs', 'Programs', 1180), @('4-sign-ins', 'Sign-ins', 1050),
    @('5-summary', 'Summary', 1350), @('5-trial', 'Summary', 560), @('6-packing', 'Writing', 460), @('7-end', 'End', 760), @('8-problem', 'End', 520)
)
$all = [ordered]@{}
foreach ($words in 'en', 'ar') {
    $State.Language = $words
    foreach ($one in $pagesToShow) {
        $State.Page = $one[1]
        $State.Done = $done
        $State.Trial = $one[0] -eq '5-trial'
        $State.Running = $one[0] -eq '8-problem'
        $State.Error = $(if ($one[0] -eq '8-problem') { 'Close these programs first: Telegram Desktop, Visual Studio Code' } else { $null })
        $script:Shared = @{ Now = "$me\Pictures\2025\beach.jpg"; Done = 0.6GB; Total = 1.4GB; Stop = $false }
        Show-Page
        $all["$($one[0])-$words"] = @(Get-Words $Root)
        if ($Pictures) { Save-Picture "$($one[0])-$words" $one[2] }
    }
}
[Console]::Out.Write((ConvertTo-Json $all -Depth 4))
