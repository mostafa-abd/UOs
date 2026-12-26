<#
.SYNOPSIS
"Move to Universal OS": one window to choose what comes along, and to pack it.

.DESCRIPTION
Started by "Move to Universal OS.cmd". It changes nothing in Windows, uses no network and writes only
the package, to the place that was chosen. After a problem it adds a line to a log in the folder for
temporary files. No name of a file is in that log.
#>

#Requires -Version 5.1

# -NoShow only loads the functions, for the tests.
param([switch] $NoShow)

Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName PresentationFramework, PresentationCore, WindowsBase, System.Windows.Forms

$Modules = 'Common', 'Programs', 'Move-Files', 'Move-Package', 'Move-Work'
foreach ($part in $Modules) { . (Join-Path $PSScriptRoot "$part.ps1") }
$MapFile = Join-Path $PSScriptRoot '..\app-map.json'
$Extension = [IO.Path]::GetFullPath((Join-Path $PSScriptRoot '..\extension'))
$Pages = 'Welcome', 'Files', 'Programs', 'Sign-ins', 'Summary'

$Arabic = @{}
$texts = [IO.File]::ReadAllText((Join-Path $PSScriptRoot 'ar.json')) | ConvertFrom-Json
foreach ($one in $texts.PSObject.Properties) { $Arabic[$one.Name] = $one.Value }

# What the person did so far. Everything the pages show comes from here.
$State = @{
    Language = $(if ((Get-UICulture).Name -like 'ar*') { 'ar' } else { 'en' })
    Page = 'Welcome'; Found = $null; Open = @{}; SignIns = @{}
    Trial = $false; Disk = $true; Target = $null; Error = $null; Done = $null; Running = $false; Failed = $false; Shown = ''
}
$Views = @{}     # path of a row -> the parts of it that change
# Other parts that change. Every name is here from the start, because a missing one is an error.
$Live = @{ Need = $null; Free = $null; Bar = $null; Now = $null; HowFar = $null }
$Choice = @()    # the files as the summary showed them
$Timer = $null
$Telling = $false
$LogFile = Join-Path ([IO.Path]::GetTempPath()) 'Move to Universal OS.log'
$Shared = $null  # what the work next to the window and the window tell each other
$Work = $null
$Window = $null

# --- Words ----------------------------------------------------------------------

# A text in the language of the window. {0} in it is replaced by what follows.
function T([string] $Text) {
    $words = $(if ($State.Language -eq 'ar' -and $Arabic[$Text]) { $Arabic[$Text] } else { $Text })
    for ($i = 0; $i -lt $args.Count; $i++) { $words = $words.Replace("{$i}", "$($args[$i])") }
    return $words
}

# Paths and names stay from left to right inside an Arabic sentence, and the sentence goes on after
# them from right to left. A name in Arabic letters needs no help.
function Get-Fixed([string] $Text) {
    if ($State.Language -ne 'ar' -or $Text -match '[\u0600-\u06FF]') { return $Text }
    return -join [char[]] (@(0x200E) + $Text.ToCharArray() + @(0x200E, 0x200F))
}

function Get-SizeText([double] $Bytes) {
    if ($Bytes -lt 0) { return T 'size is being calculated' }
    if ($Bytes -gt 0 -and $Bytes -lt 1MB) { return T 'less than 1 MB' }
    $number, $unit = (Format-Size $Bytes) -split ' '
    return "$number $(T $unit)"
}

# Texts of the other files, some with a name or a size in them. Nothing, when it is not one of them.
function Get-KnownText([string] $Text) {
    if ($Arabic.ContainsKey($Text)) { return T $Text }
    foreach ($known in $Arabic.Keys) {
        if ($known -notlike '*{0}*' -or $known.StartsWith('{')) { continue }
        $found = [regex]::Match($Text, '^' + ([regex]::Escape($known) -replace '\\\{\d}', '(.+)') + '$')
        if (-not $found.Success) { continue }
        $words = T $known
        for ($i = 1; $i -lt $found.Groups.Count; $i++) {
            $value = $found.Groups[$i].Value
            if ($value -match '^([\d.,]+) (GB|MB)$') { $value = "$($Matches[1]) $(T $Matches[2])" } else { $value = Get-Fixed $value }
            $words = $words.Replace("{$($i - 1)}", $value)
        }
        return $words
    }
}

# --- Parts of the window --------------------------------------------------------

$Look = @'
<Window xmlns="http://schemas.microsoft.com/winfx/2006/xaml/presentation" xmlns:x="http://schemas.microsoft.com/winfx/2006/xaml"
        Width="1000" Height="720" MinWidth="720" MinHeight="520" WindowStartupLocation="CenterScreen">
  <Grid x:Name="Root" Background="#F4F5F8" TextElement.Foreground="#1B1D22" TextElement.FontFamily="Segoe UI" TextElement.FontSize="14" UseLayoutRounding="True">
    <Grid.Resources>
      <Style x:Key="Base" TargetType="Button">
        <Setter Property="Background" Value="White"/><Setter Property="Foreground" Value="#1B1D22"/>
        <Setter Property="BorderBrush" Value="#C3C8D2"/><Setter Property="Padding" Value="16,7"/>
        <Setter Property="Cursor" Value="Hand"/><Setter Property="FontSize" Value="14"/>
        <Setter Property="Template"><Setter.Value><ControlTemplate TargetType="Button">
          <Border x:Name="Edge" CornerRadius="7" BorderThickness="1" Background="{TemplateBinding Background}" BorderBrush="{TemplateBinding BorderBrush}" Padding="{TemplateBinding Padding}">
            <ContentPresenter HorizontalAlignment="Center" VerticalAlignment="Center"/>
          </Border>
          <ControlTemplate.Triggers>
            <Trigger Property="IsMouseOver" Value="True"><Setter TargetName="Edge" Property="Opacity" Value="0.85"/></Trigger>
            <Trigger Property="IsKeyboardFocused" Value="True"><Setter TargetName="Edge" Property="BorderBrush" Value="#1B1D22"/><Setter TargetName="Edge" Property="BorderThickness" Value="2"/></Trigger>
            <Trigger Property="IsEnabled" Value="False"><Setter TargetName="Edge" Property="Opacity" Value="0.4"/></Trigger>
          </ControlTemplate.Triggers>
        </ControlTemplate></Setter.Value></Setter>
      </Style>
      <Style x:Key="Main" TargetType="Button" BasedOn="{StaticResource Base}">
        <Setter Property="Background" Value="#2457D6"/><Setter Property="Foreground" Value="White"/>
        <Setter Property="BorderBrush" Value="#2457D6"/><Setter Property="FontWeight" Value="SemiBold"/>
      </Style>
      <Style x:Key="Pill" TargetType="Button" BasedOn="{StaticResource Base}"><Setter Property="Padding" Value="11,3"/><Setter Property="FontSize" Value="13"/></Style>
      <Style x:Key="PillYes" TargetType="Button" BasedOn="{StaticResource Pill}">
        <Setter Property="Background" Value="#1E7B45"/><Setter Property="Foreground" Value="White"/><Setter Property="BorderBrush" Value="#1E7B45"/>
      </Style>
      <Style x:Key="PillNo" TargetType="Button" BasedOn="{StaticResource Pill}">
        <Setter Property="Background" Value="#B3261E"/><Setter Property="Foreground" Value="White"/><Setter Property="BorderBrush" Value="#B3261E"/>
      </Style>
      <Style x:Key="Flat" TargetType="Button" BasedOn="{StaticResource Base}">
        <Setter Property="Background" Value="Transparent"/><Setter Property="BorderBrush" Value="Transparent"/><Setter Property="Padding" Value="6,2"/>
      </Style>
    </Grid.Resources>
    <Grid.RowDefinitions><RowDefinition Height="Auto"/><RowDefinition Height="*"/><RowDefinition Height="Auto"/></Grid.RowDefinitions>
    <Border Background="White" BorderBrush="#DDE1E8" BorderThickness="0,0,0,1" Padding="28,14">
      <DockPanel><Button x:Name="Language" DockPanel.Dock="Right" Style="{StaticResource Base}" Padding="12,4" MinWidth="86"/><StackPanel x:Name="Steps" Orientation="Horizontal" VerticalAlignment="Center"/></DockPanel>
    </Border>
    <ScrollViewer x:Name="Scroll" Grid.Row="1" VerticalScrollBarVisibility="Auto" HorizontalScrollBarVisibility="Disabled" Focusable="False">
      <StackPanel x:Name="Body" Margin="28,22" MaxWidth="1100"/>
    </ScrollViewer>
    <Border Grid.Row="2" Background="White" BorderBrush="#DDE1E8" BorderThickness="0,1,0,0" Padding="28,14">
      <DockPanel LastChildFill="True">
        <Button x:Name="Next" DockPanel.Dock="Right" Style="{StaticResource Main}" MinWidth="120"/>
        <Button x:Name="Back" DockPanel.Dock="Right" Style="{StaticResource Base}" MinWidth="100" Margin="0,0,10,0"/>
        <TextBlock x:Name="Foot" VerticalAlignment="Center" Foreground="#5A606C" TextWrapping="Wrap" Margin="0,0,16,0"/>
      </DockPanel>
    </Border>
  </Grid>
</Window>
'@

$Colors = @{ soft = '#5A606C'; good = '#1E7B45'; ask = '#8A5300'; bad = '#B3261E'; text = '#1B1D22' }

$Brushes = @{}
function Get-Brush([string] $Color) {
    if (-not $Brushes[$Color]) { $Brushes[$Color] = [Windows.Media.BrushConverter]::new().ConvertFromString($Color) }
    return $Brushes[$Color]
}
function Get-Edge([double] $Left, [double] $Top, [double] $Right, [double] $Bottom) { [Windows.Thickness]::new($Left, $Top, $Right, $Bottom) }

function New-Text([string] $Text, [double] $Size = 14, [string] $Color = 'text', [bool] $Bold = $false, $Margin = 0) {
    $block = [Windows.Controls.TextBlock]::new()
    $block.Text = $Text; $block.FontSize = $Size; $block.TextWrapping = 'Wrap'
    $block.Foreground = Get-Brush $Colors[$Color]
    if ($Bold) { $block.FontWeight = 'SemiBold' }
    $block.Margin = $Margin
    return $block
}

# A handler finds what it is about in $this.Tag.
function New-Button([string] $Text, [string] $Style, $Tag, [scriptblock] $Click, [string] $Spoken) {
    $button = [Windows.Controls.Button]::new()
    $button.Content = $Text; $button.Style = $Root.Resources[$Style]; $button.Tag = $Tag
    if ($Spoken) { [Windows.Automation.AutomationProperties]::SetName($button, "$Text. $Spoken") }
    $button.Add_Click($Click)
    return $button
}

function New-Stack([string] $Orientation = 'Vertical', $Children, $Margin = 0) {
    $stack = [Windows.Controls.StackPanel]::new()
    $stack.Orientation = $Orientation; $stack.Margin = $Margin
    foreach ($child in $Children) { [void] $stack.Children.Add($child) }
    return $stack
}

# Two parts in one line. The first one takes the room that is left.
function New-Line($Wide, $Narrow, $Margin = 0) {
    $line = [Windows.Controls.Grid]::new()
    $line.Margin = $Margin
    $first = [Windows.Controls.ColumnDefinition]::new()
    $second = [Windows.Controls.ColumnDefinition]::new()
    $second.Width = [Windows.GridLength]::Auto
    $line.ColumnDefinitions.Add($first); $line.ColumnDefinitions.Add($second)
    [Windows.Controls.Grid]::SetColumn($Narrow, 1)
    $Narrow.VerticalAlignment = 'Center'
    [void] $line.Children.Add($Wide); [void] $line.Children.Add($Narrow)
    return $line
}

function New-Card($Content, [string] $Back = '#FFFFFF', [string] $Border = '#DDE1E8') {
    $card = [Windows.Controls.Border]::new()
    $card.Background = Get-Brush $Back; $card.BorderBrush = Get-Brush $Border
    $card.BorderThickness = 1; $card.CornerRadius = 10
    $card.Padding = Get-Edge 18 14 18 14; $card.Margin = Get-Edge 0 0 0 12
    $card.Child = $Content
    return $card
}

function Add-Body($Element) { [void] $Body.Children.Add($Element) }
function Add-Title([string] $Text, [string] $More) {
    Add-Body (New-Text $Text 24 'text' $true (Get-Edge 0 0 0 4))
    if ($More) { Add-Body (New-Text $More 14 'soft' $false (Get-Edge 0 0 0 16)) }
}

# Two answers next to each other. $Value is $true, $false or nothing yet.
function New-Answer([string] $Yes, [string] $No, $Tag, [scriptblock] $Click, [string] $Spoken) {
    $first = New-Button $Yes 'Pill' @{ Item = $Tag; Value = $true } $Click $Spoken
    $second = New-Button $No 'Pill' @{ Item = $Tag; Value = $false } $Click $Spoken
    $second.Margin = Get-Edge 6 0 0 0
    return New-Stack 'Horizontal' @($first, $second)
}

function Set-Answer($Answer, $Value) {
    $Answer.Children[0].Style = $Root.Resources[$(if ($Value -eq $true) { 'PillYes' } else { 'Pill' })]
    $Answer.Children[1].Style = $Root.Resources[$(if ($null -ne $Value -and -not $Value) { 'PillNo' } else { 'Pill' })]
}

function Open-Place([string] $Path) {
    $words = $(if (Test-Path -LiteralPath $Path -PathType Container) { "`"$Path`"" } else { "/select,`"$Path`"" })
    [void] [Diagnostics.Process]::Start("$env:SystemRoot\explorer.exe", $words)
}

# --- Work next to the window ----------------------------------------------------

function Start-Work([string] $Code, [hashtable] $Values) {
    Stop-Work
    $script:Shared = [hashtable]::Synchronized(@{
        Stop = $false; Finished = $false; Error = $null; Trouble = ''; Result = $null; Now = ''; Done = 0L; Total = 0L
        Counted = $false; Urgent = [Collections.Queue]::Synchronized((New-Object Collections.Queue))
    })
    $space = [runspacefactory]::CreateRunspace()
    $space.ApartmentState = 'STA'
    $space.Open()
    $space.SessionStateProxy.SetVariable('Shared', $Shared)
    $space.SessionStateProxy.SetVariable('Files', @($Modules | ForEach-Object { Join-Path $PSScriptRoot "$_.ps1" }))
    foreach ($name in $Values.Keys) { $space.SessionStateProxy.SetVariable($name, $Values[$name]) }
    $shell = [powershell]::Create()
    $shell.Runspace = $space
    [void] $shell.AddScript(@"
Set-StrictMode -Version Latest
`$ErrorActionPreference = 'Stop'
try {
    foreach (`$file in `$Files) { . `$file }
    `$Shared.Result = $Code
} catch { `$Shared.Trouble = Get-Trouble `$_; `$Shared.Error = "`$(`$_.Exception.GetBaseException().Message)" }
`$Shared.Finished = `$true
"@)
    $script:Work = @{ Shell = $shell; Space = $space; Handle = $shell.BeginInvoke() }
}

function Stop-Work {
    if (-not $Work) { return }
    $Shared.Stop = $true
    # Counting can be cut off at any point. Writing ends by itself, because it cleans up first.
    if (-not $Shared.Finished) { $Work.Shell.Stop() }
    try { [void] $Work.Shell.EndInvoke($Work.Handle) } catch { }
    $Work.Shell.Dispose(); $Work.Space.Dispose()
    $script:Work = $null
}

function Start-Looking { Start-Work 'Find-Thing $MapFile' @{ MapFile = $MapFile } }
function Start-Counting { Start-Work 'Measure-Thing $Found $Shared' @{ Found = $State.Found } }

# --- Page: welcome --------------------------------------------------------------

function Show-Welcome {
    Add-Title (T 'Move to Universal OS') (T 'Choose what you want to transfer. This program prepares everything for the new system, and Windows remains unchanged.')
    $lines = @(
        (T 'You see the files on every drive and your programs, and you decide about each one.'),
        (T 'Everything you do not decide about is kept. It is never erased.'),
        (T 'The sign-ins of your browsers are transferred in a file that only your password can open.'),
        (T 'Nothing is sent anywhere, and nothing is written until you press the button at the end.')
    )
    $number = 0
    Add-Body (New-Card (New-Stack 'Vertical' @(foreach ($line in $lines) {
        $number++
        New-Text "$number.  $line" 15 'text' $false (Get-Edge 0 4 0 4)
    })))
    if ($State.Failed) {
        Add-Body (New-Text (T 'Your programs and files could not be read. Select "Try again".') 14 'bad' $true)
    } elseif (-not $State.Found) {
        $bar = New-Object Windows.Controls.ProgressBar
        $bar.IsIndeterminate = $true; $bar.Height = 6; $bar.Margin = Get-Edge 0 8 0 8
        Add-Body $bar
        Add-Body (New-Text (T 'Your programs and files are being identified. This takes a moment.') 14 'soft')
    } else {
        Add-Body (New-Text (T '{0} programs were found. You can begin now.' @($State.Found.Programs).Count) 14 'good' $true)
    }
}

# --- Page: files ----------------------------------------------------------------

function Get-NodeName($Node) {
    # Folders that everybody has, in the language of the window. The path below stays as it is.
    if (-not $Node.Parent -and $Node.Kind -eq 'files' -and $Arabic[$Node.Name]) { return T $Node.Name }
    return $Node.Name
}

function New-NodeRow($Node, [int] $Depth) {
    $view = @{ Node = $Node; Answer = $null; Counted = $Node.Bytes -ge 0 }
    $name = New-Text (Get-NodeName $Node) 14 'text' ($Depth -eq 0)
    $under = New-Text '' 12 'soft'
    if ($Depth -eq 0) {
        $path = New-Text $Node.Path 12 'soft'
        $path.FlowDirection = 'LeftToRight'
        if ($State.Language -eq 'ar') { $path.TextAlignment = 'Right' }
        $left = New-Stack 'Vertical' @($name, $path, $under)
    } else { $left = New-Stack 'Vertical' @($name, $under) }
    $view.Under = $under

    $arrow = New-Button '' 'Flat' $Node { Switch-Node $this.Tag } (T 'Show the contents of {0}' $Node.Name)
    $arrow.Width = 30; $arrow.VerticalAlignment = 'Top'
    if (-not $Node.Folder) { $arrow.Visibility = 'Hidden' }
    $view.Arrow = $arrow
    $start = [Windows.Controls.DockPanel]::new()
    [void] $start.Children.Add($arrow); [void] $start.Children.Add($left)

    if ($Node.Kind -eq 'program') {
        $right = New-Text (T 'This belongs to {0}. You can choose it on the next page.' (Get-Fixed $Node.Owner)) 13 'soft'
        $right.MaxWidth = 300
    } else {
        $right = New-Answer (T 'Keep') (T 'Leave behind') $Node { Set-NodeAnswer $this.Tag.Item $this.Tag.Value } $Node.Name
        $view.Answer = $right
    }
    $line = New-Line $start $right (Get-Edge (26 * $Depth) 5 0 5)
    $inside = New-Stack
    $view.Inside = $inside; $view.Depth = $Depth
    $Views[$Node.Path] = $view
    Update-NodeView $view
    $all = New-Stack 'Vertical' @($line, $inside)
    if ($State.Open[$Node.Path]) { Show-Inside $view }
    return $all
}

function Update-NodeView($View) {
    $node = $View.Node
    $open = [bool] $State.Open[$node.Path]
    $View.Arrow.Content = [string] [char] $(if ($open) { 0x25BE } elseif ($State.Language -eq 'ar') { 0x25C2 } else { 0x25B8 })
    if ($node.Kind -eq 'program') { $View.Under.Visibility = 'Collapsed'; return }
    $decision = Get-Decision $node
    $mixed = Test-Mixed $node
    Set-Answer $View.Answer $(if ($mixed) { $null } else { $decision })
    $answer = $(if ($mixed) { T 'contains different choices' } elseif ($null -eq $decision) { T 'not decided, therefore kept' }
        elseif ($decision) { T 'kept' } else { T 'stays behind' })
    $words = T '{0}, {1}' (Get-SizeText $node.Bytes) $answer
    if ($node.Online -gt 0) { $words += '. ' + (T '{0} files are stored online only and remain there.' $node.Online) }
    if ($node.Unread -gt 0) { $words += '. ' + (T '{0} folders could not be opened.' $node.Unread) }
    $View.Under.Text = $words
    $View.Under.Foreground = Get-Brush $Colors[$(if ($decision -eq $false -and -not $mixed) { 'bad' } elseif ($null -eq $decision -and -not $mixed) { 'ask' } else { 'soft' })]
}

function Show-Inside($View) {
    $node = $View.Node
    $View.Inside.Children.Clear()
    Open-FileNode $node $State.Found.Owned $State.Found.Personal
    foreach ($child in $node.Children) {
        [void] $View.Inside.Children.Add((New-NodeRow $child ($View.Depth + 1)))
        if ($child.Bytes -lt 0 -and $child.Kind -ne 'program' -and $Shared) { $Shared.Urgent.Enqueue($child) }
    }
    $note = $(if ($node.More) { T 'This folder contains more files. Your choice for the folder applies to them.' } elseif (-not $node.Children.Count) { T 'This folder is empty.' })
    if ($note) { [void] $View.Inside.Children.Add((New-Text $note 13 'soft' $false (Get-Edge (26 * ($View.Depth + 1) + 30) 4 0 4))) }
}

function Switch-Node($Node) {
    $view = $Views[$Node.Path]
    $State.Open[$Node.Path] = -not $State.Open[$Node.Path]
    if ($State.Open[$Node.Path]) { Show-Inside $view } else { $view.Inside.Children.Clear() }
    Update-NodeView $view
}

# Pressing the same answer again takes it back.
function Set-NodeAnswer($Node, $Value) {
    $now = Get-Decision $Node
    if ($now -eq $Value -and $null -ne $Node.Keep -and -not (Test-Mixed $Node)) { $Value = $null }
    Set-Decision $Node $Value
    foreach ($view in $Views.Values) { Update-NodeView $view }
}

function New-Section([string] $Title, [string] $More, $Rows, [bool] $Closed) {
    $id = "section:$Title"
    if (-not $State.Open.ContainsKey($id)) { $State.Open[$id] = -not $Closed }
    $list = New-Stack
    $words = New-Stack 'Vertical' @((New-Text $Title 17 'text' $true), (New-Text $More 13 'soft'))
    $buttons = New-Stack 'Horizontal'
    if (-not $Closed) {
        [void] $buttons.Children.Add((New-Button (T 'Keep all') 'Pill' @($Rows) {
            foreach ($row in $this.Tag) { if ($row.Kind -ne 'program') { Set-Decision $row $true } }
            foreach ($view in $Views.Values) { Update-NodeView $view }
        } $Title))
    } else {
        $label = $(if ($State.Open[$id]) { T 'Hide' } else { T 'Show' })
        [void] $buttons.Children.Add((New-Button $label 'Pill' $id { $State.Open[$this.Tag] = -not $State.Open[$this.Tag]; Show-Page } $Title))
    }
    $buttons.Margin = Get-Edge 12 0 0 0
    if ($State.Open[$id]) { foreach ($row in $Rows) { [void] $list.Children.Add((New-NodeRow $row 0)) } }
    $list.Margin = Get-Edge 0 8 0 0
    return New-Card (New-Stack 'Vertical' @((New-Line $words $buttons), $list))
}

function Show-Files {
    $found = $State.Found
    Add-Title (T 'Your files') (T 'Choose whether each item is kept or left behind. Open a folder to decide about its contents.')
    Add-Body (New-Card (New-Text (T 'Everything you do not decide about is kept.') 14 'good' $true) '#EAF6EF' '#BFE0CC')
    $mine = @($found.Files | Where-Object { $_.Kind -eq 'files' -and $_.To -and $_.To -notlike '~/From Windows/*' })
    $rest = @($found.Files | Where-Object { $_.Kind -eq 'files' -and $_ -notin $mine })
    if ($mine.Count) { Add-Body (New-Section (T 'Your folders') (T 'They are placed in the same folders on Universal OS.') $mine $false) }
    $others = @($rest | Where-Object { Test-Inside $_.Path "$($found.System)\" })
    if ($others.Count) {
        Add-Body (New-Section (T 'Other files on the Windows drive ({0})' (Get-Fixed $found.System)) (T 'These files belong neither to Windows nor to a program. Check here for a video or a folder that is easily forgotten.') $others $false)
    }
    foreach ($group in $rest | Where-Object { $_ -notin $others } | Group-Object { $_.Path.Substring(0, 2) }) {
        $text = T 'This drive remains unchanged. Your choices here apply only to a trial, in which files are copied.'
        Add-Body (New-Section (T 'Drive {0}' (Get-Fixed $group.Name)) $text $group.Group $false)
    }
    $settings = @($found.Files | Where-Object { $_.Kind -ne 'files' })
    if ($settings.Count) {
        Add-Body (New-Section (T 'Folders of programs and their settings') (T 'You do not need to open this section. The data of your programs is transferred with them, and everything else is kept.') $settings $true)
    }
}

# --- Page: programs -------------------------------------------------------------

function Get-WayText($Item) {
    # A program that nobody knows has no target.
    $name = Get-Fixed (T "$($Item.Target)")
    switch ($Item.Way) {
        'linux' { return T 'On Universal OS: {0}, the Linux version' $name }
        'wine' { return T 'On Universal OS: the same Windows version' }
        'web' { return T 'On Universal OS: {0}, in the browser' $name }
        'alternative' { return T 'Replacement on Universal OS: {0}' $name }
        default { return T 'On Universal OS: not known yet' }
    }
}

$States = @{ ready = 'Expected to be ready'; ask = 'Requires one step from you'; no = 'Not transferred' }

function New-ProgramRow($Item) {
    $name = New-Text (Get-Fixed $Item.Name) 15 'text' $true
    $way = New-Text (Get-WayText $Item) 13 'text'
    $why = New-Text '' 13 'soft'
    $left = New-Stack 'Vertical' @($name, $way, $why)
    $keep = New-Answer (T 'Yes') (T 'No') $Item { Set-ProgramAnswer $this.Tag.Item 'Keep' $this.Tag.Value } "$(T 'Transfer the program') $($Item.Name)"
    $data = New-Answer (T 'Yes') (T 'No') $Item { Set-ProgramAnswer $this.Tag.Item 'Data' $this.Tag.Value } "$(T 'Include its data') $($Item.Name)"
    $first = New-Stack 'Vertical' @((New-Text (T 'Transfer the program') 12 'soft'), $keep)
    $second = New-Stack 'Vertical' @((New-Text (T 'Include its data') 12 'soft'), $data) (Get-Edge 18 0 0 0)
    # A program without data of its own has nothing to ask about.
    if (-not @($Item.Bundle.Data).Count) { $second.Visibility = 'Hidden' }
    $view = @{ Item = $Item; Why = $why; Keep = $keep; Data = $data; Counted = $null -ne $Item.Sizes }
    $Views["program:$($Item.Id)"] = $view
    Update-ProgramView $view
    $line = New-Line $left (New-Stack 'Horizontal' @($first, $second) (Get-Edge 16 0 0 0))
    return New-Card $line
}

function Update-ProgramView($View) {
    $item = $View.Item
    Set-Answer $View.Keep $item.Keep
    Set-Answer $View.Data ($item.Keep -and $item.Data)
    $View.Data.IsEnabled = $item.Keep
    $expect, $why = Get-Expectation $item ([bool] $State.SignIns[$item.Id])
    $View.Why.Inlines.Clear()
    $mark = New-Object Windows.Documents.Run "$(T $States[$expect]). "
    $mark.FontWeight = 'SemiBold'
    $mark.Foreground = Get-Brush $Colors[@{ ready = 'good'; ask = 'ask'; no = 'bad' }[$expect]]
    $View.Why.Inlines.Add($mark)
    $words = T $why
    $bytes = Get-ProgramBytes $item $State.Trial
    if ($bytes -ne 0) { $words += " ($(Get-SizeText $bytes))" }
    $View.Why.Inlines.Add((New-Object Windows.Documents.Run $words))
}

function Set-ProgramAnswer($Item, [string] $What, [bool] $Value) {
    $Item.$What = $Value
    $Item.Decided = $true
    Update-ProgramView $Views["program:$($Item.Id)"]
}

function Show-Programs {
    Add-Title (T 'Your programs') (T 'If a program has a Linux version, that version is used. Otherwise, the Windows version is used where possible.')
    foreach ($item in $State.Found.Programs) { Add-Body (New-ProgramRow $item) }
}

# --- Page: sign-ins -------------------------------------------------------------

$BrowserPages = @{ edge = 'edge://extensions'; chrome = 'chrome://extensions'; brave = 'brave://extensions' }

function Get-SignInBrowser { @($State.Found.Programs | Where-Object { $_.Id -in $SignInBrowsers -and $_.Keep }) }

# The newest file that the extension of this browser put into the downloads.
function Find-SignInFile([string] $Id) {
    $folder = $State.Found.Files | Where-Object { $_.To -eq '~/Downloads' } | Select-Object -First 1
    if (-not $folder) { return }
    Get-ChildItem -LiteralPath $folder.Path -Filter "$Id*.uosmove" -File -ErrorAction SilentlyContinue |
        Where-Object { $_.Name -match "^$Id( \(\d+\))?\.uosmove$" -and (Test-SignInFile $_.FullName) } |
        Sort-Object LastWriteTime | Select-Object -Last 1
}

# How many people or profiles use this browser. Only the first one comes along by itself.
function Get-ProfileCount($Item) {
    $folder = @($Item.Bundle.Data | Where-Object { $_.Path -match '\\User Data\\Default\\' } | Select-Object -First 1)
    if (-not $folder.Count) { return 1 }
    $all = $folder[0].Path -replace '\\Default\\.*$', ''
    return 1 + @(Get-ChildItem -LiteralPath $all -Directory -Filter 'Profile *' -ErrorAction SilentlyContinue).Count
}

function Set-SignInFile([string] $Id, [string] $Path) {
    if (-not (Test-SignInFile $Path)) { Show-Message (T 'This file was not created by the extension.'); return }
    $other = $SignInBrowsers | Where-Object { $_ -ne $Id -and (Split-Path $Path -Leaf) -like "$_*" }
    if ($other) { Show-Message (T 'This file belongs to another browser. Select it there.'); return }
    $State.SignIns[$Id] = $Path
    Show-Page
}

function New-CopyLine([string] $Text) {
    $box = New-Object Windows.Controls.TextBox
    $box.Text = $Text; $box.IsReadOnly = $true; $box.FlowDirection = 'LeftToRight'; $box.Padding = 5
    $box.BorderBrush = Get-Brush '#C3C8D2'; $box.VerticalContentAlignment = 'Center'
    $button = New-Button (T 'Copy') 'Pill' $Text { [Windows.Clipboard]::SetText($this.Tag); $this.Content = T 'Copied' } $Text
    $button.Margin = Get-Edge 8 0 0 0
    return New-Line $box $button (Get-Edge 0 4 0 8)
}

function New-BrowserCard($Item) {
    $id = $Item.Id
    $parts = New-Object Collections.Generic.List[object]
    $parts.Add((New-Text (Get-Fixed $Item.Name) 17 'text' $true))
    $profiles = Get-ProfileCount $Item
    if ($profiles -gt 1) {
        $parts.Add((New-Text (T 'This browser has {0} profiles. Only the first one is transferred.' $profiles) 13 'ask' $true (Get-Edge 0 2 0 2)))
    }
    if ($State.SignIns[$id]) {
        $parts.Add((New-Text (T 'Selected file: {0}' (Get-Fixed (Split-Path $State.SignIns[$id] -Leaf))) 14 'good' $true (Get-Edge 0 4 0 8)))
        $parts.Add((New-Stack 'Horizontal' @(New-Button (T 'Remove the selection') 'Pill' $id { $State.SignIns.Remove($this.Tag); Show-Page } $Item.Name)))
        return New-Card (New-Stack 'Vertical' $parts)
    }
    $parts.Add((New-Text (T '1. Open this browser, enter the following in the address bar and press Enter:') 14 'text' $false (Get-Edge 0 8 0 0)))
    $parts.Add((New-CopyLine $BrowserPages[$id]))
    $parts.Add((New-Text (T '2. Turn on "Developer mode" on that page.')))
    $parts.Add((New-Text (T '3. Select "Load unpacked" and choose this folder:') 14 'text' $false (Get-Edge 0 8 0 0)))
    $parts.Add((New-CopyLine $Extension))
    $parts.Add((New-Text (T '4. A page opens automatically. Choose a password there and save the file. Then return to this window.')))
    $buttons = New-Stack 'Horizontal' @() (Get-Edge 0 12 0 0)
    $ready = Find-SignInFile $id
    if ($ready) {
        $time = $ready.LastWriteTime.ToString('HH:mm')
        [void] $buttons.Children.Add((New-Button (T 'Use {0} saved at {1}' (Get-Fixed $ready.Name) $time) 'Main' @{ Id = $id; Path = $ready.FullName } { Set-SignInFile $this.Tag.Id $this.Tag.Path }))
    }
    $choose = New-Button (T 'Choose the file') 'Base' $id {
        $dialog = New-Object Microsoft.Win32.OpenFileDialog
        $dialog.Filter = 'UOSMOVE|*.uosmove'
        if ($dialog.ShowDialog($Window)) { Set-SignInFile $this.Tag $dialog.FileName }
    } $Item.Name
    if ($ready) { $choose.Margin = Get-Edge 8 0 0 0 }
    [void] $buttons.Children.Add($choose)
    $parts.Add($buttons)
    return New-Card (New-Stack 'Vertical' $parts)
}

function Show-SignIns {
    Add-Title (T 'Keep your sign-ins') (T 'A small extension saves the sign-ins of a browser in one file. Only your password can open this file, and you need the password once on Universal OS.')
    $browsers = @(Get-SignInBrowser)
    foreach ($item in $browsers) { Add-Body (New-BrowserCard $item) }
    if (-not $browsers.Count) { Add-Body (New-Card (New-Text (T 'The programs that you transfer do not include Edge, Chrome or Brave.'))) }
    $notes = @(
        (T 'This step is optional. If you skip it, you must sign in to your websites again.'),
        (T 'Complete this step last, and do not sign out of websites afterwards. Signing out also ends the sign-ins in the file.'),
        (T 'The file does not contain saved passwords. Turn on synchronisation in the browser to transfer them.'),
        (T 'Remove the extension when you have finished.')
    )
    Add-Body (New-Card (New-Stack 'Vertical' @(foreach ($note in $notes) { New-Text "-  $note" 13 'soft' $false (Get-Edge 0 2 0 2) })) '#F9FAFC')
}

# --- Page: summary --------------------------------------------------------------

function Get-Choice { @(Get-FileChoice $State.Found.Files $State.Found.Owned $State.Found.Personal) }

# A drive can be pulled out at any moment. Then there is no space on it.
function Get-FreeSpace([string] $Path) {
    try { (New-Object IO.DriveInfo $Path.Substring(0, 2)).AvailableFreeSpace } catch { 0L }
}

function Get-Target {
    foreach ($drive in [IO.DriveInfo]::GetDrives()) {
        try {
            if (-not $drive.IsReady -or $drive.DriveType -notin 'Fixed', 'Removable' -or $drive.DriveFormat -eq 'FAT32') { continue }
            [pscustomobject]@{ Path = $drive.Name; Free = $drive.AvailableFreeSpace; Windows = $drive.Name.StartsWith($State.Found.System) }
        } catch { continue }
    }
}

# $Text makes the line of one item. Only what is shown is asked for, because a list can be very long.
function New-List([string] $Title, [string] $Color, [string] $More, $Items, [scriptblock] $Text) {
    $lines = @($Items)
    if (-not $lines.Count) { return }
    $parts = @((New-Text "$Title ($($lines.Count))" 16 $Color $true), (New-Text $More 13 'soft' $false (Get-Edge 0 0 0 6)))
    $parts += @(foreach ($line in $lines | Select-Object -First 100) { New-Text (& $Text $line) 13 })
    if ($lines.Count -gt 100) { $parts += New-Text (T '{0} more items are not shown.' ($lines.Count - 100)) 13 'soft' }
    Add-Body (New-Card (New-Stack 'Vertical' $parts))
}

function Get-PlaceBytes($Choice, [bool] $Trial) {
    $sum = 0L; $open = $false
    foreach ($item in $State.Found.Programs) {
        $bytes = Get-ProgramBytes $item $Trial
        if ($bytes -lt 0) { $open = $true } else { $sum += $bytes }
    }
    if ($Trial) {
        foreach ($node in $Choice) {
            if ($node.Kind -ne 'files' -or (Get-Decision $node) -ne $true) { continue }
            if ($node.Bytes -lt 0) { $open = $true } else { $sum += $node.Bytes }
        }
    }
    return $sum, $open
}

function Update-Need {
    if ($State.Page -ne 'Summary' -or -not $Live.Need) { return }
    $sum, $open = Get-PlaceBytes $Choice $State.Trial
    $Live.Need.Text = $(if ($open) { T 'Required so far: {0}. The calculation is still in progress.' (Get-SizeText ($sum + $Spare)) } else { T 'Required: {0}' (Get-SizeText ($sum + $Spare)) })
    $free = Get-FreeSpace $State.Target
    $enough = $free -ge $sum + $Spare
    $Live.Free.Text = $(if ($enough) { T 'Available: {0}' (Get-SizeText $free) } else { T 'Available: {0}. This is not sufficient.' (Get-SizeText $free) })
    $Live.Free.Foreground = Get-Brush $Colors[$(if ($enough) { 'good' } else { 'bad' })]
    $Next.IsEnabled = $enough
}

function New-Radio([string] $Text, [string] $More, [bool] $On, [scriptblock] $Click) {
    $radio = New-Object Windows.Controls.RadioButton
    $radio.Content = New-Stack 'Vertical' @((New-Text $Text 14 'text' $true), (New-Text $More 13 'soft'))
    $radio.IsChecked = $On; $radio.GroupName = 'kind'; $radio.Margin = Get-Edge 0 4 0 6
    [Windows.Automation.AutomationProperties]::SetName($radio, $Text)
    $radio.Add_Click($Click)
    return $radio
}

function Show-Summary {
    $found = $State.Found
    $choice = Get-Choice
    $script:Choice = $choice
    Add-Title (T 'Review your choices') (T 'You can go back and change every choice. Nothing has been written yet.')

    # Where it goes, and whether it is a trial.
    $targets = @(Get-Target)
    if (-not $State.Target) {
        $best = $targets | Sort-Object Windows, @{ Expression = 'Free'; Descending = $true } | Select-Object -First 1
        $State.Target = $(if ($best) { $best.Path } else { "$($State.Found.System)\" })
    }
    $box = New-Object Windows.Controls.ComboBox
    $box.Padding = 7; $box.MinWidth = 320
    $entries = @($targets | ForEach-Object { @{ Path = $_.Path; Text = T 'Drive {0}, {1} available' (Get-Fixed $_.Path.Substring(0, 2)) (Get-SizeText $_.Free) } })
    if ($State.Target -notin @($targets | ForEach-Object { $_.Path })) { $entries += @{ Path = $State.Target; Text = Get-Fixed $State.Target } }
    foreach ($entry in $entries) {
        $one = New-Object Windows.Controls.ComboBoxItem
        $one.Content = $entry.Text; $one.Tag = $entry.Path
        [void] $box.Items.Add($one)
        if ($entry.Path -eq $State.Target) { $box.SelectedItem = $one }
    }
    [Windows.Automation.AutomationProperties]::SetName($box, (T 'Location of the package'))
    $box.Add_SelectionChanged({ if ($this.SelectedItem) { $State.Target = $this.SelectedItem.Tag; Update-Need } })
    $folder = New-Button (T 'Choose another folder') 'Base' $null {
        $dialog = New-Object Windows.Forms.FolderBrowserDialog
        if ($dialog.ShowDialog() -eq 'OK' -and $dialog.SelectedPath -match '^[A-Za-z]:\\') { $State.Target = $dialog.SelectedPath; Show-Page }
    }
    $folder.Margin = Get-Edge 10 0 0 0
    $Live.Need = New-Text '' 14 'text' $true (Get-Edge 0 10 0 0)
    $Live.Free = New-Text '' 14 'good'
    $real = New-Radio (T 'The actual move') (T 'Your files remain in place and are transferred from there. The package contains only programs and sign-ins.') (-not $State.Trial) { $State.Trial = $false; Show-Page }
    $trial = New-Radio (T 'A trial') (T 'The files that you chose to keep are also copied, so that you can test everything in a virtual machine.') $State.Trial { $State.Trial = $true; Show-Page }
    $parts = @((New-Text (T 'What is the purpose of this package?') 16 'text' $true), $real, $trial)
    if ($State.Trial) {
        $disk = New-Object Windows.Controls.CheckBox
        $disk.Content = New-Text (T 'Create a virtual disk (.vhdx). Windows will ask for your permission.')
        $disk.IsChecked = $State.Disk; $disk.Margin = Get-Edge 24 0 0 8
        $disk.Add_Click({ $State.Disk = [bool] $this.IsChecked })
        $parts += $disk
    }
    $parts += New-Text (T 'Location of the package') 16 'text' $true (Get-Edge 0 10 0 6)
    $parts += New-Stack 'Horizontal' @($box, $folder)
    $parts += $Live.Need, $Live.Free
    Add-Body (New-Card (New-Stack 'Vertical' $parts))

    $path = { param($Node) "$(Get-Fixed $Node.Path)  ($(Get-SizeText $Node.Bytes))" }
    $gone = @($choice | Where-Object { (Get-Decision $_) -eq $false })
    New-List (T 'Files that are left behind') 'bad' (T 'These files will not be available on Universal OS.') $gone $path
    $open = @($choice | Where-Object { $_.Kind -eq 'files' -and $null -eq (Get-Decision $_) })
    $text = $(if ($State.Trial) { T 'These files remain in place and are not part of the trial.' } else { T 'These files are kept.' })
    New-List (T 'Files without a decision') 'ask' $text $open $path
    $plain = { param($Line) $Line }
    $states = @{ ready = @(); ask = @(); no = @() }
    foreach ($item in $found.Programs) {
        $expect, $why = Get-Expectation $item ([bool] $State.SignIns[$item.Id])
        $states[$expect] += "$(Get-Fixed $item.Name): $(T $why)"
    }
    New-List (T 'Programs that require one step from you') 'ask' (T 'Most of these programs require you to sign in again.') $states.ask $plain
    New-List (T 'Programs that are not transferred') 'bad' (T 'The page "Programs" shows what replaces them.') $states.no $plain
    New-List (T 'Programs that are expected to be ready') 'good' (T 'Universal OS checks these programs again after the move.') $states.ready $plain
    Update-Need
}

# --- Writing and the end --------------------------------------------------------

function Get-DiskFile([string] $Folder) {
    $base = Join-Path $Folder $PackageName
    if (-not (Test-Path -LiteralPath "$base.vhdx")) { return "$base.vhdx" }
    $number = 2
    while (Test-Path -LiteralPath "$base $number.vhdx") { $number++ }
    return "$base $number.vhdx"
}

function Start-Writing {
    $move = @{
        Programs = $State.Found.Programs; Files = $Choice; SignIns = $State.SignIns; System = $State.Found.System
        User = $State.Found.User; Folder = (Join-Path $State.Target $PackageName); Trial = $State.Trial
    }
    $disk = $(if ($State.Trial -and $State.Disk) { Get-DiskFile $State.Target } else { '' })
    $State.Page = 'Writing'
    Start-Work 'Write-Thing $Move $Disk $Personal $Shared' @{ Move = $move; Disk = $disk; Personal = $State.Found.Personal }
    Show-Page
}

function Show-Writing {
    Add-Title (T 'The package is being created') (T 'Every copy is read again and compared with the original. You can continue to use the computer, but keep the programs that you transfer closed.')
    $bar = New-Object Windows.Controls.ProgressBar
    $bar.Height = 14; $bar.IsIndeterminate = $true
    $Live.Bar = $bar
    $Live.Now = New-Text '' 13 'soft'
    $Live.Now.TextWrapping = 'NoWrap'; $Live.Now.TextTrimming = 'CharacterEllipsis'
    $Live.Now.FlowDirection = 'LeftToRight'
    if ($State.Language -eq 'ar') { $Live.Now.TextAlignment = 'Right' }
    $Live.HowFar = New-Text (T 'The required space is being calculated.') 15 'text' $true (Get-Edge 0 12 0 2)
    Add-Body (New-Card (New-Stack 'Vertical' @($bar, $Live.HowFar, $Live.Now)))
    Update-Writing
}

function Update-Writing {
    if ($State.Page -ne 'Writing' -or -not $Live.Bar -or -not $Shared) { return }
    $Live.Now.Text = $Shared.Now
    if ($Shared.Stop) { $Live.HowFar.Text = T 'The process is stopping, and the incomplete package is being removed.' }
    elseif ($Shared.Total -gt 0) {
        $Live.Bar.IsIndeterminate = $false
        $Live.Bar.Value = [Math]::Min(100, 100 * $Shared.Done / $Shared.Total)
        $Live.HowFar.Text = T '{0} of {1}' (Get-SizeText $Shared.Done) (Get-SizeText $Shared.Total)
    }
}

function Show-End {
    if ($State.Error) {
        Add-Title (T 'The package was not created') (T 'Windows and your files remain unchanged.')
        $parts = @(New-Text (Get-KnownText $State.Error) 15 'bad' $true)
        if ($State.Running) {
            $parts += New-Text (T 'Some programs continue to run after their window is closed. Right-click the icon of the program next to the clock and choose to exit it. Then try again.') 14 'text' $false (Get-Edge 0 8 0 0)
            $parts += New-Text (T 'If a program cannot be closed, go back and select "No" for its data or for the program itself.') 14 'text' $false (Get-Edge 0 8 0 0)
        }
        Add-Body (New-Card (New-Stack 'Vertical' $parts))
        return
    }
    $done = $State.Done
    Add-Title (T 'The package is ready') (T 'The package contains {0} files ({1}). Every file was read again and is identical to its original.' $done.Files (Get-SizeText $done.Bytes))
    $open = New-Stack 'Horizontal' @(New-Button (T 'Show in folder') 'Base' $done.Folder { Open-Place $this.Tag }) (Get-Edge 0 8 0 0)
    Add-Body (New-Card (New-Stack 'Vertical' @((New-Text (T 'Location of the package:') 14 'soft'), (New-Text (Get-Fixed $done.Folder) 15 'text' $true), $open)))
    $todo = @($(if ($State.Trial) { T 'Connect this package to the virtual machine in which you test Universal OS.' }
        else { T 'Start this computer from the USB drive that contains Universal OS. The installer finds the package.' }))
    $todo += (T 'Do not sign out of your websites, and do not change the files that you keep, until the move is complete.')
    $todo += (T 'Do not share the package. It contains the data of your programs.')
    Add-Body (New-Card (New-Stack 'Vertical' (@(New-Text (T 'Next steps') 16 'text' $true) + @(foreach ($line in $todo) { New-Text "-  $line" 14 'text' $false (Get-Edge 0 4 0 0) }))))
    $line = { param($One) "$(Get-Fixed $One.From): $(Get-KnownText $One.Why)" }
    New-List (T 'Items that are not in the package') 'ask' (T 'These items are still on the Windows drive.') $done.Left $line
}

# --- The window -----------------------------------------------------------------

function Show-Box([string] $Text) { [void] [Windows.MessageBox]::Show($Window, $Text, (T 'Move to Universal OS')) }

# One box at a time. The timer rests meanwhile, because it would go on behind the box.
function Show-Message([string] $Text) {
    if ($Telling) { return }
    $script:Telling = $true
    if ($Timer) { $Timer.Stop() }
    try { Show-Box $Text }
    finally {
        $script:Telling = $false
        if ($Timer) { $Timer.Start() }
    }
}

# For the makers: where it happened, and nothing about the person or the files.
function Add-Log([string] $Trouble) {
    try { [IO.File]::AppendAllText($LogFile, "$((Get-Date).ToString('yyyy-MM-dd HH:mm:ss'))  $Trouble`r`n") } catch { }
}

function Show-Problem($Exception) {
    Add-Log (Get-Trouble $Exception)
    Show-Message (T 'An unexpected problem occurred. Windows and your files were not changed. If it occurs again, close this window and open it again.')
}

function Show-Page {
    $place = $(if ($State.Shown -eq $State.Page) { $Scroll.VerticalOffset } else { 0 })
    $State.Shown = $State.Page
    $Views.Clear()
    foreach ($name in @($Live.Keys)) { $Live[$name] = $null }
    $Body.Children.Clear()
    $isArabic = $State.Language -eq 'ar'
    $Root.FlowDirection = $(if ($isArabic) { 'RightToLeft' } else { 'LeftToRight' })
    $Window.Title = T 'Move to Universal OS'
    # Each language is named in its own letters.
    $Language.Content = $(if ($isArabic) { 'English' } else { -join [char[]] (0x0627, 0x0644, 0x0639, 0x0631, 0x0628, 0x064A, 0x0629) })

    $Steps.Children.Clear()
    $at = [Array]::IndexOf($Pages, $State.Page)
    if ($at -lt 0) { $at = $Pages.Count }
    for ($i = 0; $i -lt $Pages.Count; $i++) {
        $step = New-Text "$($i + 1)  $(T $Pages[$i])" 14 $(if ($i -eq $at) { 'text' } else { 'soft' }) ($i -eq $at) (Get-Edge 0 0 22 0)
        [void] $Steps.Children.Add($step)
    }
    switch ($State.Page) {
        'Welcome' { Show-Welcome }
        'Files' { Show-Files }
        'Programs' { Show-Programs }
        'Sign-ins' { Show-SignIns }
        'Summary' { Show-Summary }
        'Writing' { Show-Writing }
        'End' { Show-End }
    }
    $Back.Content = T 'Back'
    $Back.Visibility = $(if ($State.Page -in 'Welcome', 'Writing' -or ($State.Page -eq 'End' -and -not $State.Error)) { 'Collapsed' } else { 'Visible' })
    $Next.Content = switch ($State.Page) {
        'Summary' { T 'Create the package' }
        'Writing' { T 'Stop' }
        'End' { if ($State.Error) { T 'Try again' } else { T 'Close' } }
        default { if ($State.Failed) { T 'Try again' } else { T 'Next' } }
    }
    if ($State.Page -ne 'Summary') { $Next.IsEnabled = $State.Failed -or [bool] $State.Found }
    $Foot.Text = $(if ($State.Page -eq 'End' -and -not $State.Error) { '' } else { T 'Nothing in Windows is changed.' })
    $Scroll.ScrollToVerticalOffset($place)
}

function Set-Page([string] $Page) {
    if ($State.Page -eq 'End' -and $Page -eq 'Summary') { Start-Counting }
    $State.Page = $Page
    Show-Page
}

function Step-Next {
    if ($State.Failed) { $State.Failed = $false; Start-Looking; Show-Page; return }
    switch ($State.Page) {
        'Summary' { Start-Writing }
        'Writing' { $Shared.Stop = $true; $Next.IsEnabled = $false }
        'End' { if ($State.Error) { Set-Page 'Summary' } else { $Window.Close() } }
        default { Set-Page $Pages[[Array]::IndexOf($Pages, $State.Page) + 1] }
    }
}

function Step-Back {
    if ($State.Page -eq 'End') { Set-Page 'Summary'; return }
    Set-Page $Pages[[Array]::IndexOf($Pages, $State.Page) - 1]
}

# Looks several times a second at what the work next to the window has done.
function Update-Window {
    if (-not $Work) { return }
    if ($Shared.Finished) {
        $result = $Shared.Result; $problem = $Shared.Error; $trouble = $Shared.Trouble
        Stop-Work
        if ($State.Page -eq 'Writing') {
            if ($problem -eq 'Stopped.') { Start-Counting; $State.Page = 'Summary' }
            else {
                $State.Done = $result; $State.Page = 'End'; $State.Error = $null
                $State.Running = "$problem" -like 'Close these programs first*'
                if ($problem) {
                    $State.Error = $problem
                    if (-not (Get-KnownText $problem)) {
                        Add-Log $trouble
                        $State.Error = 'The package could not be created because of an unexpected problem.'
                    }
                }
            }
            Show-Page
        } elseif (-not $State.Found) {
            $State.Failed = [bool] $problem
            if ($problem) { Add-Log $trouble } else { $State.Found = $result; Start-Counting }
            Show-Page
        }
        return
    }
    if ($State.Page -eq 'Writing') { Update-Writing; return }
    if ($State.Page -eq 'Summary') { Update-Need; return }
    foreach ($view in @($Views.Values)) {
        if ($view.Counted) { continue }
        $known = $(if ($view.ContainsKey('Node')) { $view.Node.Bytes -ge 0 } else { $null -ne $view.Item.Sizes })
        if (-not $known) { continue }
        $view.Counted = $true
        if ($view.ContainsKey('Node')) { Update-NodeView $view } else { Update-ProgramView $view }
    }
}

# The window with everything that it listens to. Open-MoveWindow shows it.
function New-MoveWindow {
    $script:Window = [Windows.Markup.XamlReader]::Parse($Look)
    foreach ($name in 'Root', 'Language', 'Steps', 'Scroll', 'Body', 'Next', 'Back', 'Foot') {
        Set-Variable -Scope Script -Name $name -Value $Window.FindName($name)
    }
    $Language.Add_Click({ $State.Language = $(if ($State.Language -eq 'ar') { 'en' } else { 'ar' }); Show-Page })
    $Next.Add_Click({ Step-Next })
    $Back.Add_Click({ Step-Back })
    $Window.Dispatcher.Add_UnhandledException({
        param($From, $What)
        $What.Handled = $true
        Show-Problem $What.Exception
    })
    $Window.Add_Closing({
        param($From, $What)
        if ($State.Page -ne 'Writing') { return }
        $What.Cancel = $true
        Show-Message (T 'The package is still being created. Select Stop first.')
    })
    $script:Timer = New-Object Windows.Threading.DispatcherTimer
    $Timer.Interval = [TimeSpan]::FromMilliseconds(300)
    $Timer.Add_Tick({ Update-Window })
}

if ($NoShow) { return }

try {
    New-MoveWindow
    Show-Page
    Start-Looking
    $Timer.Start()
    [void] $Window.ShowDialog()
} catch {
    Add-Log (Get-Trouble $_)
    [void] [Windows.MessageBox]::Show((T 'The program could not start. Nothing was changed.'), (T 'Move to Universal OS'))
} finally {
    if ($Timer) { $Timer.Stop() }
    Stop-Work
}
