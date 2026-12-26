# What belongs to a program, and how it is copied. Copy-Programs.ps1 and Move-Package.ps1 share it.

$LongPath = '\\?\'  # allows long paths
$OnlineOnly = 0x441000  # offline, recall on open, recall on data access
$Link = 0x400

# Programs make these again by themselves.
$Caches = 'Cache', 'Code Cache', 'GPUCache', 'CachedData', 'CachedExtensionVSIXs', 'ShaderCache',
    'GrShaderCache', 'DawnCache', 'DawnGraphiteCache', 'DawnWebGPUCache', 'Crashpad', 'Crash Reports',
    'cache2', 'startupCache'

# Files that open an account. "Move to Universal OS" never copies them.
$SignInFiles = 'Cookies', 'Cookies-journal', 'Login Data', 'Login Data-journal', 'Login Data For Account',
    'Login Data For Account-journal', 'Web Data', 'Web Data-journal', 'Local State', 'Session Storage',
    'cookies.sqlite', 'cookies.sqlite-wal', 'cookies.sqlite-shm', 'key3.db', 'key4.db', 'logins.json',
    'logins-backup.json', 'signons.sqlite', 'signedInUser.json', 'sessionstore.jsonlz4', 'sessionstore-backups',
    '.credentials.json', 'credentials.json', 'oauth_creds.json', 'auth.json', 'plugin-secrets.json',
    '.git-credentials', '.netrc', '_netrc', '.npmrc', '.pypirc', 'sitemanager.xml', 'recentservers.xml',
    'id_rsa', 'id_ecdsa', 'id_ed25519', 'id_dsa', '.ssh', '.gnupg', 'tdata'

# --- What belongs to a program ------------------------------------------------

function Get-PlainName([string] $Name) {
    # "VLC media player 3.0 (x64)" and "vlc-media-player" are the same name.
    $plain = $Name -replace '\(.*?\)', '' -replace '\b(version|x64|x86|64-bit|32-bit)\b', ''
    $plain = $plain -replace '\sv?\d+(\.\d+)*\b', ''
    return ($plain -replace '[^\p{L}\p{N}+]', '').ToLowerInvariant()
}

function Get-ProgramNames($Item) {
    $names = @(Get-PlainName $Item.Name)
    if ($Item.Folder) {
        $names += Get-PlainName (Split-Path $Item.Folder -Leaf)
        foreach ($exe in Get-ChildItem -LiteralPath $Item.Folder -Filter '*.exe' -File -ErrorAction SilentlyContinue) {
            $names += Get-PlainName $exe.BaseName
        }
    }
    # Names that many programs use would find the folders of others.
    $common = 'app', 'bin', 'setup', 'update', 'updater', 'launcher', 'uninstall', 'uninst', 'unins000',
        'helper', 'microsoft', 'windows', 'google', 'common', 'temp', 'programs', 'packages', 'python', 'java', 'node'
    return $names | Where-Object { $_.Length -gt 2 -and $common -notcontains $_ } | Sort-Object -Unique
}

function Test-Inside([string] $Path, [string] $Folder) {
    return "$Path\".StartsWith("$($Folder.TrimEnd('\'))\", 'OrdinalIgnoreCase')
}

# For programs that are not in the list: folders with the name of the program, in the places
# where Windows programs keep data. Marked as a guess.
function Find-DataFolder($Item) {
    # Windows gives each program from its store one folder for all its data.
    if ($Item.Kind -eq 'store') {
        $path = "$env:LOCALAPPDATA\Packages\$($Item.Family)"
        if (Test-Path -LiteralPath $path) {
            [pscustomobject]@{
                Path = $path; From = "%LOCALAPPDATA%\Packages\$($Item.Family)"; To = $null; What = 'Data'; Guess = $false
            }
        }
        return
    }
    $names = @(Get-ProgramNames $Item)
    $publisher = Get-PlainName $Item.Publisher
    $roots = [ordered]@{
        '%APPDATA%' = $env:APPDATA
        '%LOCALAPPDATA%' = $env:LOCALAPPDATA
        '%USERPROFILE%\AppData\LocalLow' = "$env:USERPROFILE\AppData\LocalLow"
        '%PROGRAMDATA%' = $env:ProgramData
    }
    foreach ($root in $roots.Keys) {
        foreach ($folder in Get-ChildItem -LiteralPath $roots[$root] -Directory -ErrorAction SilentlyContinue) {
            $plain = Get-PlainName $folder.Name
            $found = @()
            if ($names -contains $plain) { $found = @($folder) }
            elseif ($publisher -and $publisher.StartsWith($plain) -and $plain.Length -gt 2) {
                $found = @(Get-ChildItem -LiteralPath $folder.FullName -Directory -ErrorAction SilentlyContinue |
                    Where-Object { $names -contains (Get-PlainName $_.Name) })
            }
            foreach ($match in $found) {
                [pscustomobject]@{
                    Path = $match.FullName; From = $root + $match.FullName.Substring($roots[$root].Length)
                    To = $null; What = 'Data'; Guess = $true
                }
            }
        }
    }
}

function Find-RegistryKey($Item) {
    $names = @(Get-ProgramNames $Item)
    $publisher = Get-PlainName $Item.Publisher
    foreach ($root in 'HKCU\Software', 'HKLM\Software', 'HKLM\Software\WOW6432Node') {
        $keys = Get-ChildItem -LiteralPath "Registry::$root" -ErrorAction SilentlyContinue
        foreach ($key in $keys) {
            $plain = Get-PlainName $key.PSChildName
            if ($names -contains $plain) { "$root\$($key.PSChildName)"; continue }
            if ($publisher -and $publisher.StartsWith($plain) -and $plain.Length -gt 2) {
                Get-ChildItem -LiteralPath "Registry::$root\$($key.PSChildName)" -ErrorAction SilentlyContinue |
                    Where-Object { $names -contains (Get-PlainName $_.PSChildName) } |
                    ForEach-Object { "$root\$($key.PSChildName)\$($_.PSChildName)" }
            }
        }
    }
}

function Get-Bundle($Known, [string[]] $Services) {
    $item = $Known.Program
    $rule = $Known.Rule
    $way = $(if ($rule) { $rule.way } else { 'unknown' })
    $data = @(Get-KnownData $rule)
    # A Linux version only understands the data the list knows about.
    if ($way -ne 'linux') {
        foreach ($guess in Find-DataFolder $item) {
            $known = $data | Where-Object { (Test-Inside $guess.Path $_.Path) -or (Test-Inside $_.Path $guess.Path) }
            if (-not $known) { $data += $guess }
        }
    }
    $advice, $why = Get-CopyAdvice $item $Services
    $takeProgram = $way -ne 'linux' -and $advice -in 'try', 'unlikely'
    if ($takeProgram) {
        # Data inside the folder of the program comes along with it, and the other way around.
        $data = @($data | Where-Object { -not (Test-Inside $_.Path $item.Folder) })
        if ($data | Where-Object { Test-Inside $item.Folder $_.Path }) { $takeProgram = $false }
    }
    [pscustomobject]@{
        Id = $(if ($rule) { $rule.id } else { ($item.Name -replace '[^A-Za-z0-9]+', '-').Trim('-').ToLowerInvariant() })
        Name = $item.Name; Version = $item.Version; Way = $way
        Target = $(if ($rule) { $rule.target } else { $null })
        SignIn = $(if ($rule -and $rule.PSObject.Properties['signIn']) { $rule.signIn } else { 'unknown' })
        Folder = $(if ($takeProgram) { $item.Folder } else { $null })
        InstallFolder = $(if ($item.Kind -eq 'store') { $item.Runs } else { $item.Folder })
        Chance = $advice; Advice = $why
        Data = $data
        Registry = @(if ($way -ne 'linux') { Find-RegistryKey $item | Sort-Object -Unique })
    }
}

# --- Copying ------------------------------------------------------------------

# OneDrive marks its files like links too. A file with a size is never one.
function Test-Link($Entry) {
    if (-not ([int] $Entry.Attributes -band $Link)) { return $false }
    if ($Entry -isnot [IO.DirectoryInfo] -and $Entry.Length -gt 0) { return $false }
    $item = Get-Item -LiteralPath $Entry.FullName -Force -ErrorAction SilentlyContinue
    return $null -eq $item -or [bool] $item.LinkType
}

function New-LeftOut([string] $From, [string] $Why) { [pscustomobject]@{ From = $From; Why = $Why } }

# Every file under a path, without opening any. Says what it leaves out.
function Get-FileList([string] $Path, [bool] $WithCaches, [bool] $WithoutSignIns) {
    $result = [pscustomobject]@{
        Files = New-Object Collections.Generic.List[object]; Bytes = 0L
        LeftOut = New-Object Collections.Generic.List[object]; Caches = 0
    }
    if (Test-Path -LiteralPath $Path -PathType Leaf) {
        $file = New-Object IO.FileInfo ($LongPath + $Path)
        $result.Files.Add($file)
        $result.Bytes = $file.Length
        return $result
    }
    $queue = New-Object 'Collections.Generic.Stack[string]'
    $queue.Push($LongPath + $Path)
    while ($queue.Count -gt 0) {
        $current = $queue.Pop()
        try {
            foreach ($entry in (New-Object IO.DirectoryInfo $current).EnumerateFileSystemInfos()) {
                $bits = [int] $entry.Attributes
                $name = $entry.FullName.Substring($LongPath.Length)
                if ($bits -band $OnlineOnly) { $result.LeftOut.Add((New-LeftOut $name 'stored online only')) }
                elseif (Test-Link $entry) { $result.LeftOut.Add((New-LeftOut $name 'a link to another place')) }
                elseif ($WithoutSignIns -and $SignInFiles -contains $entry.Name) {
                    $result.LeftOut.Add((New-LeftOut $name 'gives access to an account'))
                }
                elseif ($entry -is [IO.DirectoryInfo]) {
                    if (-not $WithCaches -and $Caches -contains $entry.Name) { $result.Caches++ } else { $queue.Push($entry.FullName) }
                } else {
                    $result.Files.Add($entry)
                    $result.Bytes += $entry.Length
                }
            }
        } catch { $result.LeftOut.Add((New-LeftOut $current.Substring($LongPath.Length) 'could not be read')) }
    }
    return $result
}

function Get-StreamHash([IO.Stream] $Stream) {
    $sha = [Security.Cryptography.SHA256]::Create()
    try { return ([BitConverter]::ToString($sha.ComputeHash($Stream)) -replace '-', '').ToLowerInvariant() }
    finally { $sha.Dispose() }
}

function Get-Hash([string] $Path) {
    # Programs may keep a file open, but one that is being written is not safe to copy.
    $stream = New-Object IO.FileStream $Path, 'Open', 'Read', 'Read'
    try { return Get-StreamHash $stream } finally { $stream.Dispose() }
}

# $Each is called before every file. What it throws ends the copy.
# Why a file could not be copied, in words that everybody understands.
function Get-CopyProblem($Exception) {
    if ($Exception.Message -eq 'The copy is not identical to the original.') { return $Exception.Message }
    switch ($Exception.HResult -band 0xFFFF) {
        5 { return 'access was denied' }
        { $_ -in 32, 33 } { return 'in use by another program' }
        112 { return 'the target drive is full' }
        default { return 'could not be copied' }
    }
}

function Copy-Tree([string] $From, $Files, [string] $Folder, [string] $Inside, $Sums, [scriptblock] $Each) {
    $failed = New-Object Collections.Generic.List[object]
    $isFile = Test-Path -LiteralPath $From -PathType Leaf
    foreach ($file in $Files) {
        $plain = $file.FullName.Substring($LongPath.Length)
        $relative = $(if ($isFile) { $file.Name } else { $plain.Substring($From.TrimEnd('\').Length + 1) })
        $target = "$LongPath$Folder\$Inside\$relative"
        if ($Each) { & $Each $plain $file.Length }
        try {
            [void] [IO.Directory]::CreateDirectory([IO.Path]::GetDirectoryName($target))
            $before = Get-Hash $file.FullName
            [IO.File]::Copy($file.FullName, $target, $false)
            if ((Get-Hash $target) -ne $before) { throw 'The copy is not identical to the original.' }
            $name = "$Inside\$relative".Replace('\', '/')
            $Sums.Add("$before  $name")
        } catch {
            if ([IO.File]::Exists($target)) { [IO.File]::Delete($target) }
            $failed.Add((New-LeftOut $plain (Get-CopyProblem $_.Exception.GetBaseException())))
        }
    }
    return , $failed
}

function Get-RunningProcess {
    Get-Process | ForEach-Object { [pscustomobject]@{ Name = $_.ProcessName; Path = $_.Path } } | Where-Object { $_.Path }
}

# $Processes comes from Get-RunningProcess, which is slow.
function Get-RunningName($Bundle, $Processes) {
    if (-not $Bundle.InstallFolder) { return }
    # A single settings file is safe to copy while the program runs.
    $folders = @($Bundle.Data | Where-Object { Test-Path -LiteralPath $_.Path -PathType Container })
    if (-not $Bundle.Folder -and -not $folders.Count) { return }
    $Processes | Where-Object { Test-Inside $_.Path $Bundle.InstallFolder } | ForEach-Object { $_.Name } | Sort-Object -Unique
}
