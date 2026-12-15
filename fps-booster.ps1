<#
.SYNOPSIS
    FPS Booster: scans your Windows PC for settings that cost fps, gives it a
    score out of 100, and applies only safe, reversible fixes that you approve.

.DESCRIPTION
    Phase 1 (scan) is read-only. It never changes anything.
    Phase 2 (fixes) lists each fix and asks y/n for every one. Before any
    change, the original value is saved to a backup file, so -Undo can put
    everything back.

    Each fix applied and each -Undo is also added to a change history
    (%LOCALAPPDATA%\FpsBooster\history.json), the same one TweakHawk shows
    in Settings > History. It holds no PC name or user name, and it's only a
    record: nothing is ever put back from it.

    Calm Windows fixes (Widgets and web results in Start search, Windows tips
    and ads) change only your own settings, the same ones TweakHawk's app
    changes. Game overlays are checked read only (Steam's own settings file
    and the apps running now), with where to turn each one off; overlay
    files are never blocked, renamed or changed. Overlays and RGB apps are
    listed, never closed, and so are other optimizers and game boosters
    (named only, never changed or removed).

    The page file, graphics driver resets, hardware errors, Secure Boot and
    the RAM in each slot are read only, with steps where they help. None has
    a fix: they live in Windows' own settings or the PC's firmware, and this
    script never touches the BIOS, overclocking, XMP or EXPO.

    Fast Startup and uptime are read only. Turning Fast Startup off is an
    optional fix that needs admin: it changes one value (HiberbootEnabled,
    1 to 0), saved first like every other fix, and -Undo puts it back.
    The script never turns hibernation off. The app's desktop-only
    Turn off Hibernation fix can, and -Undo (as administrator) turns it
    back on through Windows' own powercfg tool. The app's desktop-only
    Ultimate Performance fix adds a copy of that hidden plan; -Undo switches
    back to the plan from before and deletes only that copy. The app's
    per-game Compatibility flags (fullscreen optimizations off, high DPI
    override) go back flag by flag: -Undo takes off only those two.

    USB hub power saving is read for each hub your USB mouse, keyboard or
    wireless receiver is on (Device Manager's "Allow the computer to turn
    off this device to save power" box, through WMI's MSPower_DeviceEnable).
    On a known desktop only, an optional fix (needs admin) unticks it on
    exactly those hubs and nothing else, saved first and read back; -Undo
    (as administrator) ticks it again, only for a device Windows lists as a
    USB hub now. On a laptop it is only reported, for battery and sleep.

    Three more optional fixes, each saved first and put back by -Undo: the
    Sticky, Filter and Toggle Keys shortcuts (only the shortcut bit, never a
    feature you have on), the older Copilot sidebar's policy, and Recall
    snapshots (Windows deletes saved snapshots then, and -Undo can't bring
    those back). The PC's own policies are only ever read.

    RAM bloat: the scan lists preinstalled Store apps many people never use,
    with the RAM each uses now. It never removes an app: remove one yourself
    in Settings > Apps > Installed apps. Three optional fixes, each saved
    first and put back by -Undo: keeping noisy preinstalled Store apps from
    running in the background (as administrator, adds them to the PC's
    blocked list; Windows Security, the Store, Gaming Services, the Xbox app
    and driver panels are never listed), stopping Edge and Chrome running
    after you close them (as administrator, only policy values that aren't
    set yet), and not reopening apps after you sign in. Xbox mode is only
    read from the Windows version: hidden Windows features are never
    turned on or off.

    Other companies' scheduled tasks can be turned off one by one, as
    administrator, only the ones you say y to. Windows' own tasks, security,
    driver, backup and anti-cheat tasks are never offered. Nothing is
    deleted, and -Undo turns them back on.

    Cleanup fixes free space, never fps, and can't be undone: old temp files,
    old crash dumps in your own CrashDumps folder, and the Recycle Bin, which
    asks a second time with its size and is left alone if it grew since.

    Each setting reads as On, Off or Couldn't verify, by the same rules as
    TweakHawk's app. A setting that isn't set means Windows' own default,
    never Off. One Windows wouldn't let the script read shows as [ ?? ],
    costs no points and gets no fix. Under each row, "how:" says how it was
    checked.

    What this script will NEVER do:
      - overclock anything or touch the BIOS
      - run "debloat" registry scripts
      - turn off Defender, Windows Update, services or any security feature
        (its one Windows Update setting is the optional, reversible "stop
        sharing updates with other PCs"; updates keep coming from Microsoft)
      - uninstall apps, or close an app you have open
      - download anything from the internet

    NOTE: written on Linux and syntax-checked only. It has not been run on a
    real Windows machine yet, so run -ScanOnly first.

.PARAMETER ScanOnly
    Only scan and show the report. No questions, no changes.

.PARAMETER LowEnd
    Low-end PC mode: also offers visual effects, transparency and background
    app fixes, and prints in-game tips for weaker hardware.

.PARAMETER Undo
    Restores every setting saved in the backup file.

.PARAMETER Ignore
    Checks to leave out of the score, by name, like "Game Mode" or
    "Visual effects". They're listed apart, and no fix is offered for them.
    The same idea as Ignore in TweakHawk's app, for this run only.

.PARAMETER BackupPath
    Where the backup JSON lives. Default: %LOCALAPPDATA%\FpsBooster\backup.json
    TweakHawk's recovery kit (Settings > Safety) passes its own copy here
    when the live backup is gone.

.EXAMPLE
    Set-ExecutionPolicy -Scope Process Bypass
    .\fps-booster.ps1 -ScanOnly
    .\fps-booster.ps1
    .\fps-booster.ps1 -LowEnd
    .\fps-booster.ps1 -Undo
    .\fps-booster.ps1 -ScanOnly -Ignore 'Visual effects','Startup apps'
#>

[CmdletBinding()]
param(
    [switch]$ScanOnly,
    [switch]$LowEnd,
    [switch]$Undo,
    [string[]]$Ignore = @(),
    [string]$BackupPath = ''
)

# Stop on real errors inside try blocks, but let us decide what to do with them.
$ErrorActionPreference = 'Stop'

# ---------------------------------------------------------------------------
# 0. Sanity checks: Windows only, PowerShell 5.1 or newer.
# ---------------------------------------------------------------------------
if ($env:OS -ne 'Windows_NT') {
    Write-Host 'This script only works on Windows.' -ForegroundColor Red
    return
}
if ($PSVersionTable.PSVersion.Major -lt 5) {
    Write-Host 'Please use Windows PowerShell 5.1 or newer.' -ForegroundColor Red
    return
}
# The 32-bit PowerShell on 64-bit Windows sees a different, 32-bit copy of
# the machine-wide registry, so it would read and change the wrong startup
# app settings.
if ([Environment]::Is64BitOperatingSystem -and -not [Environment]::Is64BitProcess) {
    Write-Host 'This is the 32-bit PowerShell, which this script can''t use on 64-bit Windows.' -ForegroundColor Red
    Write-Host 'Open the normal Windows PowerShell (in the Start menu, "Windows PowerShell", not the one marked x86) and run it again.' -ForegroundColor Red
    return
}
# -ScanOnly promises no changes, and -Undo is nothing but changes.
if ($Undo -and $ScanOnly) {
    Write-Host '-Undo and -ScanOnly can''t be used together: -ScanOnly changes nothing, and -Undo puts settings back.' -ForegroundColor Red
    Write-Host 'Run .\fps-booster.ps1 -Undo to put settings back, or -ScanOnly to only look.' -ForegroundColor Red
    return
}
# PowerShell 7 can't take the lock the app and this script share (it needs
# Windows PowerShell's .NET), so only a scan runs there.
if ($PSVersionTable.PSEdition -eq 'Core' -and -not $ScanOnly) {
    Write-Host 'This is PowerShell 7 (pwsh). To change settings or Undo, this script needs Windows PowerShell.' -ForegroundColor Red
    Write-Host 'Open "Windows PowerShell" from the Start menu (powershell.exe) and run it again. -ScanOnly works in either.' -ForegroundColor Red
    return
}
# Your app data folder, asked of Windows itself like the app does, not read
# from the LOCALAPPDATA setting, which any program you run can change.
$script:LocalAppData = [Environment]::GetFolderPath('LocalApplicationData')
if ([string]::IsNullOrEmpty($script:LocalAppData)) { $script:LocalAppData = $env:LOCALAPPDATA }
# A backup file given with -BackupPath (like the recovery kit's copy) may be
# kept or shared, so the PC's name is never written into it.
$script:OwnBackup = [string]::IsNullOrEmpty($BackupPath)
if ($script:OwnBackup) {
    $BackupPath = Join-Path $script:LocalAppData 'FpsBooster\backup.json'
}
# A full path, so the .NET file calls below (which don't know PowerShell's
# current folder) use the same file as everything else.
$BackupPath = $ExecutionContext.SessionState.Path.GetUnresolvedProviderPathFromPSPath($BackupPath)

# ===========================================================================
# 1. SMALL HELPERS
# ===========================================================================

# Are we running as Administrator? Needed only for machine-wide startup apps.
# Tip: run it from your own account. If you type a DIFFERENT admin account's
# password to elevate, HKCU settings would change for that account instead.
function Test-IsAdmin {
    $id = [Security.Principal.WindowsIdentity]::GetCurrent()
    $principal = New-Object Security.Principal.WindowsPrincipal($id)
    return $principal.IsInRole([Security.Principal.WindowsBuiltInRole]::Administrator)
}

# Read one registry value. Returns $null if the key or value does not exist.
# The leading comma stops PowerShell from "unrolling" byte arrays into
# separate bytes when they leave the function.
# Opens a key to read, through .NET like the writes, so HKU paths work too
# (PowerShell has no HKU: drive). $null when it isn't there or can't be read.
function Open-RegKeyRead([string]$Path) {
    $parts = Split-RegPath $Path
    if ($null -eq $parts) { return $null }
    try { return $parts[0].OpenSubKey($parts[1]) } catch { return $null }
}

function Get-RegValue([string]$Path, [string]$Name) {
    $key = Open-RegKeyRead $Path
    if ($null -eq $key) { return $null }
    try { return , $key.GetValue($Name, $null) } finally { $key.Close() }
}

# Ask a yes/no question. Pressing Enter counts as "no", so nothing happens
# by accident.
function Read-YesNo([string]$Question) {
    while ($true) {
        $answer = Read-Host "$Question [y/N]"
        if ($answer -match '^\s*(y|yes)\s*$') { return $true }
        if ($answer -match '^\s*(n|no)?\s*$') { return $false }
        Write-Host '  Please type y or n.' -ForegroundColor DarkGray
    }
}

# One line of the report. Status is Good, Warn, Bad, Info or Unknown
# ("Couldn't verify": no points off, no tip, no fix). $Setting, when given,
# is the setting's state from one of the Get-*State functions below: On,
# Off or Unknown, and how it was checked.
function New-Check([string]$Area, [string]$Status, [string]$Detail, [int]$Penalty, [string]$Tip, $Setting = $null) {
    return [pscustomobject]@{
        Area    = $Area
        Status  = $Status
        Detail  = $Detail
        Penalty = $Penalty   # points taken off the score of 100
        Tip     = $Tip
        State   = if ($Setting) { $Setting.State } else { $null }
        Source  = if ($Setting) { $Setting.Source } else { $null }
        Ignored = $false
    }
}

# A setting that couldn't be verified: a neutral row, no points off, no fix.
function New-UnknownCheck([string]$Area, $Setting) {
    return New-Check $Area 'Unknown' $Setting.Reason 0 '' $Setting
}

# ===========================================================================
# 2. BACKUP AND UNDO
#    Every change goes through Set-RegValue or Set-PowerPlan, which save the
#    ORIGINAL value first. If you run the script twice, the first original
#    is kept, so -Undo always goes back to how the PC was before.
#    Every change is read back afterwards, so "done" means Windows kept it.
# ===========================================================================

$script:BackupEntries = New-Object System.Collections.ArrayList
$script:BackupIds = @{}
$script:GuidRx = '[0-9a-fA-F]{8}-[0-9a-fA-F]{4}-[0-9a-fA-F]{4}-[0-9a-fA-F]{4}-[0-9a-fA-F]{12}'

# powercfg by its full path in the real System32 (asked of Windows), so a
# powercfg.exe or .bat in the current folder or on PATH never runs instead.
$script:PowerCfg = Join-Path ([Environment]::GetFolderPath('System')) 'powercfg.exe'

# The TweakHawk app keeps its Game mode file next to the backup.
$script:GameModePath = Join-Path $script:LocalAppData 'FpsBooster\gamemode.json'

# The app reads and writes these files as UTF-8 without the invisible "BOM"
# mark. Windows PowerShell 5.1 reads a file without that mark as the old
# ANSI code page unless told it's UTF-8, which garbles any name with an
# accent or a non-English letter, and saving it again spreads the damage.
$script:Utf8NoBom = New-Object System.Text.UTF8Encoding($false)

function Read-JsonFile([string]$Path) {
    $text = Get-Content -LiteralPath $Path -Raw -Encoding UTF8
    if ([string]::IsNullOrWhiteSpace($text)) { throw "$Path is empty" }
    return ($text | ConvertFrom-Json)
}

# Writes the whole file next to the real one, makes sure it's on the disk,
# then swaps it in. A crash halfway can't leave a half-written backup.
# Run as administrator, the script must never follow a link or junction
# that another program put in your own app data folder, or it could write
# over or move a file somewhere only administrators may change.
function Assert-NoLink([string]$Path) {
    if ([string]::IsNullOrEmpty($Path)) { return }
    $item = Get-Item -LiteralPath $Path -Force -ErrorAction SilentlyContinue
    if ($item -and ($item.Attributes -band [System.IO.FileAttributes]::ReparsePoint)) {
        throw "$(Split-Path -Leaf $Path) is a link to somewhere else, so nothing was written. Delete the link and try again."
    }
}

function Write-FileSafely([string]$Path, [string]$Text) {
    $folder = Split-Path -Parent $Path
    # The folder and the one it's in, the same two the app checks.
    Assert-NoLink (Split-Path -Parent $folder)
    Assert-NoLink $folder
    [void][System.IO.Directory]::CreateDirectory($folder)
    $tmp = "$Path.script.tmp"
    Assert-NoLink $Path
    # A left-over temp file (or a link in its place) is removed, not opened.
    if (Test-Path -LiteralPath $tmp) { Assert-NoLink $tmp; Remove-Item -LiteralPath $tmp -Force }
    $bytes = $script:Utf8NoBom.GetBytes($Text)
    $stream = [System.IO.File]::Open($tmp, [System.IO.FileMode]::CreateNew, [System.IO.FileAccess]::Write, [System.IO.FileShare]::None)
    try {
        $stream.Write($bytes, 0, $bytes.Length)
        $stream.Flush($true)
    }
    finally { $stream.Dispose() }
    if ([System.IO.File]::Exists($Path)) {
        # One step: the old file is swapped for the new one, never deleted
        # first. (Move-Item -Force deletes the old file, then moves the new
        # one in, so a crash or a failed move in between left no file.)
        # NullString passes a real null: PowerShell turns $null into an empty
        # name for .NET, and an empty name isn't "no backup copy".
        [System.IO.File]::Replace($tmp, $Path, [System.Management.Automation.Language.NullString]::Value)
    }
    else {
        [System.IO.File]::Move($tmp, $Path)
    }
}

# --- Taking turns with the TweakHawk app -----------------------------------
# The app holds a lock named Local\FrameForgeBackup (its name from before
# the rename to TweakHawk, kept so both share one lock) while it changes
# backup.json or the Game mode files. This script takes the same lock from
# loading the backup until the last save, so the two never write over each
# other's originals.

$script:FilesLock = $null
# Set when the lock couldn't be opened or made at all (not the app holding it).
$script:FilesLockOpenFailed = $false

function Enter-FilesLock {
    $script:FilesLockOpenFailed = $false
    $name = 'Local\FrameForgeBackup'
    # Only enough to wait for it and let it go, the same as the app.
    $rights = [System.Security.AccessControl.MutexRights]'Synchronize, Modify'
    $mutex = $null
    try {
        if (-not [System.Threading.Mutex]::TryOpenExisting($name, $rights, [ref]$mutex)) {
            # Nobody has made it yet. Made with the same permissions the app
            # uses, so a copy running as administrator and one that isn't can
            # both open it.
            $security = New-Object System.Security.AccessControl.MutexSecurity
            foreach ($who in @('AuthenticatedUserSid', 'LocalSystemSid', 'BuiltinAdministratorsSid')) {
                $sid = New-Object System.Security.Principal.SecurityIdentifier([System.Security.Principal.WellKnownSidType]$who, $null)
                $security.AddAccessRule((New-Object System.Security.AccessControl.MutexAccessRule($sid, $rights, 'Allow')))
            }
            $created = $false
            try { $mutex = [System.Threading.Mutex]::new($false, $name, [ref]$created, $security) }
            catch {
                # The app made it in between: open that one.
                $mutex = $null
                [void][System.Threading.Mutex]::TryOpenExisting($name, $rights, [ref]$mutex)
            }
        }
    }
    catch { $mutex = $null }
    if ($null -eq $mutex) { $script:FilesLockOpenFailed = $true; return $false }
    $got = $false
    try { $got = $mutex.WaitOne(15000) }
    catch {
        # One left behind by a closed program counts as free: the files it
        # guards are only ever swapped in whole.
        $err = $_.Exception
        if ($null -ne $err.InnerException) { $err = $err.InnerException }
        $got = ($err -is [System.Threading.AbandonedMutexException])
    }
    if (-not $got) {
        $mutex.Dispose()
        return $false
    }
    $script:FilesLock = $mutex
    return $true
}

function Exit-FilesLock {
    if ($null -eq $script:FilesLock) { return }
    try { $script:FilesLock.ReleaseMutex() } catch { }
    $script:FilesLock.Dispose()
    $script:FilesLock = $null
}

function Write-LockBusy {
    if ($script:FilesLockOpenFailed) {
        Write-Host '  Windows wouldn''t open the lock this script shares with the TweakHawk app, so this script stopped before changing anything.' -ForegroundColor Yellow
        Write-Host '  Run it again in Windows PowerShell (powershell.exe). If this keeps happening, restart the PC and try again.' -ForegroundColor Yellow
        return
    }
    Write-Host '  The TweakHawk app is changing settings right now, so this script stopped before changing anything.' -ForegroundColor Yellow
    Write-Host '  Let it finish (or close it), then run this again.' -ForegroundColor Yellow
}

function Import-Backup {
    if (-not (Test-Path -LiteralPath $BackupPath)) { return }
    $data = Read-JsonFile $BackupPath
    foreach ($entry in @($data.Entries)) {
        if ($null -eq $entry) { continue }
        [void]$script:BackupEntries.Add($entry)
        $script:BackupIds[$entry.Id] = $true
    }
}

function Save-Backup {
    $data = [pscustomobject]@{
        Tool     = 'FpsBooster'
        Computer = $(if ($script:OwnBackup) { $env:COMPUTERNAME } else { '' })
        Saved    = (Get-Date).ToString('s')
        Entries  = $script:BackupEntries.ToArray()
    }
    Write-FileSafely -Path $BackupPath -Text ($data | ConvertTo-Json -Depth 6)
}

# --- Change history (Settings > History in the TweakHawk app) --------------
# Each fix this script applies, and each -Undo, is added to the end of
# history.json next to the app's backup, under the same lock. Only the newest
# 500 are kept. No PC name and no user name go in: a folder in your profile
# is written as %USERPROFILE%. The history is only a record: the app never
# decides what to put back from it, and a problem saving it never stops a fix.

$script:HistoryPath = Join-Path $script:LocalAppData 'FpsBooster\history.json'
$script:NewHistory = New-Object System.Collections.ArrayList

function ConvertTo-HistoryText([string]$Text) {
    if ($null -eq $Text) { return '' }
    $t = [regex]::Replace($Text, '(?i)([a-z]:)?\\users\\[^\\";,]*', '%USERPROFILE%')
    $pc = [string]$env:COMPUTERNAME
    if ($pc.Length -ge 3) { $t = [regex]::Replace($t, [regex]::Escape($pc), 'this PC', 'IgnoreCase') }
    $t = ([regex]::Replace($t, '\p{Cc}', ' ')).Trim()
    if ($t.Length -gt 160) { $t = $t.Substring(0, 157).TrimEnd() + '...' }
    return $t
}

# A saved or current registry value in words, the same way the app shows it.
function Format-HistoryValue($Value, [string]$Kind) {
    if ($null -eq $Value) { return 'Not set (Windows default)' }
    if ($Kind -eq 'Binary' -or $Value -is [byte[]]) { return "$(@($Value).Count) bytes" }
    if ($Kind -eq 'MultiString' -or $Value -is [string[]]) { return (@($Value) -join ', ') }
    if ($Kind -in @('String', 'ExpandString') -or $Value -is [string]) { return "`"$Value`"" }
    return [string]$Value
}

# Before and after for the backup entries saved from $From on (one fix's).
function Get-HistoryTexts([int]$From) {
    $b = @(); $a = @()
    for ($n = $From; $n -lt $script:BackupEntries.Count; $n++) {
        $e = $script:BackupEntries[$n]
        switch ([string]$e.Type) {
            'Registry' {
                if ($e.Existed) { $b += (Format-HistoryValue $e.Value ([string]$e.Kind)) } else { $b += 'Not set (Windows default)' }
                $a += (Format-HistoryValue (Get-RegValue ([string]$e.Path) ([string]$e.Name)) '')
            }
            'PowerPlan' { $b += [string]$e.Label; $a += 'Changed' }
            'PowerSetting' { $b += "$([string]$e.Label): $([string]$e.Value)"; $a += 'Changed' }
            'PowerSettingDc' { $b += "$([string]$e.Label) (on battery): $([string]$e.Value)"; $a += 'Changed' }
            'UsbHubPower' { $b += 'Ticked (Windows may turn it off)'; $a += 'Unticked' }
            default { $b += 'On'; $a += 'Off' }
        }
    }
    if ($b.Count -eq 0) { return $null }
    return , @(($b -join '; '), ($a -join '; '))
}

function Add-HistoryEntry([string]$Key, [string]$Name, [string]$Before, [string]$After, [string]$Status) {
    if ($Key -cnotmatch '^[a-z0-9-]{1,40}$') { return }
    if ($Status -cnotin @('applied', 'put-back', 'failed')) { return }
    [void]$script:NewHistory.Add([pscustomobject][ordered]@{
        At     = (Get-Date).ToUniversalTime().ToString("yyyy-MM-dd'T'HH:mm:ss'Z'", [System.Globalization.CultureInfo]::InvariantCulture)
        Kind   = 'fix'
        Key    = $Key
        Name   = (ConvertTo-HistoryText $Name)
        Before = (ConvertTo-HistoryText $Before)
        After  = (ConvertTo-HistoryText $After)
        Status = $Status
        Source = 'script'
    })
}

# Call while holding the files lock, like Save-Backup.
function Save-History {
    if ($script:NewHistory.Count -eq 0) { return }
    try {
        $old = @()
        if (Test-Path -LiteralPath $script:HistoryPath) {
            Assert-NoLink $script:HistoryPath
            try { $old = @(@((Read-JsonFile $script:HistoryPath).Entries) | Where-Object { $null -ne $_ }) }
            catch {
                # Damaged: set aside, the same as the app does, and a new one starts.
                $stamp = Get-Date -Format 'yyyyMMdd-HHmmss'
                Move-Item -LiteralPath $script:HistoryPath -Destination "$($script:HistoryPath).damaged-$stamp" -Force
                $old = @()
            }
        }
        $all = @($old) + @($script:NewHistory.ToArray())
        if ($all.Count -gt 500) { $all = @($all[($all.Count - 500)..($all.Count - 1)]) }
        $data = [pscustomobject][ordered]@{ Tool = 'TweakHawk'; Version = 1; Entries = $all }
        Write-FileSafely -Path $script:HistoryPath -Text ($data | ConvertTo-Json -Depth 4)
        $script:NewHistory.Clear()
    }
    catch {
        Write-Host "  The changes worked, but the history in TweakHawk's Settings couldn't be saved: $($_.Exception.Message)" -ForegroundColor DarkGray
    }
}

# --- Registry, through .NET ------------------------------------------------
# .NET takes a value's name exactly as written. (PowerShell's *-ItemProperty
# commands treat [ and ] in a name as wildcards.)

# The kinds of value this script can save and put back.
$script:RegKinds = @('String', 'ExpandString', 'Binary', 'DWord', 'MultiString', 'QWord')

# The only machine-wide (HKLM) keys TweakHawk or this script ever change:
# the on/off switches for startup apps. The app's Undo uses the same list.
$script:UndoMachineKeys = @(
    'SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run',
    'SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run32',
    'SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\StartupFolder'
)

# Calm Windows: your own switches only, the same ones TweakHawk's app sets
# (core/src/preview.rs). Never a service, Defender, DiagTrack or Windows Update itself.
$script:ExplorerAdvancedKey = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced'
$script:SearchKey = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Search'
# Fast Startup's switch (HiberbootEnabled: 1 = on, 0 = off), and
# hibernation's own switches, which are only read, never written.
$script:SessionPowerKey = 'HKLM:\SYSTEM\CurrentControlSet\Control\Session Manager\Power'
$script:PowerControlKey = 'HKLM:\SYSTEM\CurrentControlSet\Control\Power'
# Group Policy's "Require use of fast startup" (HiberbootEnabled: 1 = required).
# When it's 1 it wins over the local switch. Read only, never written.
$script:SystemPolicyKey = 'HKLM:\SOFTWARE\Policies\Microsoft\Windows\System'
# Delivery Optimization's download mode, checked in this order: the policy
# (only ever read), Settings' copy, then the machine-wide value the optional
# fix sets. 0, 99, 100 share nothing; 1, 2, 3 share with other PCs. Never a
# service, and Windows Update keeps working. Same as core/src/state.rs.
$script:DoPolicyKey = 'HKLM:\SOFTWARE\Policies\Microsoft\Windows\DeliveryOptimization'
# Settings' copy is in the Network Service account (HKEY_USERS\S-1-5-20),
# the account Delivery Optimization runs as; it needs administrator to read.
$script:DoSettingsKey = 'HKU:\S-1-5-20\Software\Microsoft\Windows\CurrentVersion\DeliveryOptimization\Settings'
$script:DoConfigKey = 'HKLM:\SOFTWARE\Microsoft\Windows\CurrentVersion\DeliveryOptimization\Config'
$script:DoFromPolicy = 'Set by a policy on this PC (Delivery Optimization download mode)'
$script:FastStartupRequired = 'Required by a policy on this PC (Require use of fast startup)'
# Accessibility shortcuts (Sticky Keys: Shift five times; Filter Keys: hold
# right Shift; Toggle Keys: hold Num Lock). Each keeps its switches as a
# decimal number in Flags. Only bit 0x4 (the shortcut) is ever cleared, and a
# feature you have running (bit 0x1) is left alone. Get/Set are Windows'
# SystemParametersInfo calls for each, Size its struct in bytes. Same as
# core/src/preview.rs and the app's apply_now.rs.
$script:AccessShortcuts = @(
    @{ Name = 'Sticky Keys'; Setting = 'Sticky Keys shortcut (press Shift five times)'; Path = 'HKCU:\Control Panel\Accessibility\StickyKeys'; Get = 0x003A; Set = 0x003B; Size = 8 },
    @{ Name = 'Filter Keys'; Setting = 'Filter Keys shortcut (hold right Shift)'; Path = 'HKCU:\Control Panel\Accessibility\Keyboard Response'; Get = 0x0032; Set = 0x0033; Size = 24 },
    @{ Name = 'Toggle Keys'; Setting = 'Toggle Keys shortcut (hold Num Lock)'; Path = 'HKCU:\Control Panel\Accessibility\ToggleKeys'; Get = 0x0034; Set = 0x0035; Size = 8 }
)
$script:AccessOn = 0x1
$script:AccessHotkey = 0x4
$script:AccessLive = 'Read live from Windows (SystemParametersInfo)'
$script:AccessSaved = "Read from Windows' saved Accessibility settings"
# Copilot and Recall policies. The PC's (HKLM) ones win and are only ever
# read; the optional fixes set your own (HKCU) ones, as administrator.
$script:CopilotPolicyMachine = 'HKLM:\SOFTWARE\Policies\Microsoft\Windows\WindowsCopilot'
$script:CopilotPolicyUser = 'HKCU:\Software\Policies\Microsoft\Windows\WindowsCopilot'
$script:CopilotFromPolicy = 'Set by a policy on this PC (Turn off Windows Copilot)'
$script:WindowsAiPolicyMachine = 'HKLM:\SOFTWARE\Policies\Microsoft\Windows\WindowsAI'
$script:WindowsAiPolicyUser = 'HKCU:\Software\Policies\Microsoft\Windows\WindowsAI'
$script:RecallFromPolicy = 'Set by a policy on this PC (Recall)'
$script:WindowsVersionKey = 'HKLM:\SOFTWARE\Microsoft\Windows NT\CurrentVersion'
$script:SearchPolicyKey = 'HKCU:\Software\Policies\Microsoft\Windows\Explorer'
$script:TipsValues = @(
    @{ Path = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\ContentDeliveryManager'; Name = 'SystemPaneSuggestionsEnabled' },
    @{ Path = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\ContentDeliveryManager'; Name = 'SubscribedContent-338388Enabled' },
    @{ Path = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\ContentDeliveryManager'; Name = 'SubscribedContent-338389Enabled' },
    @{ Path = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\ContentDeliveryManager'; Name = 'SoftLandingEnabled' },
    @{ Path = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\ContentDeliveryManager'; Name = 'SubscribedContent-353694Enabled' },
    @{ Path = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\ContentDeliveryManager'; Name = 'SubscribedContent-353696Enabled' },
    @{ Path = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\AdvertisingInfo'; Name = 'Enabled' },
    @{ Path = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Privacy'; Name = 'TailoredExperiencesWithDiagnosticDataEnabled' }
)
# Listed only, never closed: overlays draw inside the game, RGB apps run lights.
# Other optimizers and game boosters, the same short list as the app's
# core/src/optimizers.rs. Only named in the report, never changed, closed or
# removed. Installed names match as whole words (a version may follow).
$script:OtherOptimizers = @(
    @{ Name = 'Razer Cortex'; Installed = @('razer cortex'); Exes = @('razercortex.exe') },
    @{ Name = 'Advanced SystemCare'; Installed = @('advanced systemcare', 'iobit advanced systemcare'); Exes = @() },
    @{ Name = 'Wise Game Booster'; Installed = @('wise game booster'); Exes = @('wisegamebooster.exe') },
    @{ Name = 'Wise Care 365'; Installed = @('wise care 365'); Exes = @() },
    @{ Name = 'Smart Game Booster'; Installed = @('smart game booster'); Exes = @() },
    @{ Name = 'Game Fire'; Installed = @('game fire'); Exes = @() },
    @{ Name = 'Process Lasso'; Installed = @('process lasso'); Exes = @('processlasso.exe', 'processgovernor.exe') },
    @{ Name = 'Hone'; Installed = @('hone'); Exes = @() },
    @{ Name = 'optimizerDuck'; Installed = @('optimizerduck'); Exes = @('optimizerduck.exe') },
    @{ Name = 'CCleaner'; Installed = @('ccleaner'); Exes = @() },
    @{ Name = 'Ashampoo WinOptimizer'; Installed = @('ashampoo winoptimizer'); Exes = @() },
    @{ Name = 'AVG TuneUp'; Installed = @('avg tuneup', 'avg pc tuneup'); Exes = @() },
    @{ Name = 'Avast Cleanup'; Installed = @('avast cleanup', 'avast cleanup premium'); Exes = @() },
    @{ Name = 'Glary Utilities'; Installed = @('glary utilities'); Exes = @() },
    @{ Name = 'Auslogics BoostSpeed'; Installed = @('auslogics boostspeed'); Exes = @() },
    @{ Name = 'Norton Utilities'; Installed = @('norton utilities', 'norton utilities premium', 'norton utilities ultimate'); Exes = @() }
)
$script:OtherOptimizersTip = "This script never changes, closes or removes these. Two tools that change the same settings can undo each other's changes. If you keep one, turn off its game tweaks while you test this script's"

# FACEIT and PawnIO, the same as the app's core/src/anticheat.rs: FACEIT's
# anti-cheat has blocked the PawnIO driver that these monitor apps use. Read
# only: the script never changes, closes or removes any of them.
$script:FaceitNames = @('faceit', 'faceit anti-cheat', 'faceit ac')
$script:PawnIoApps = @(
    @{ Name = 'LibreHardwareMonitor'; Installed = @('librehardwaremonitor', 'libre hardware monitor'); Exes = @('librehardwaremonitor.exe') },
    @{ Name = 'FanControl'; Installed = @('fancontrol', 'fan control'); Exes = @('fancontrol.exe') }
)
$script:FaceitTip = "FACEIT has blocked the PawnIO driver these apps use. If FACEIT won't start, that's the likely reason. This script never changes or removes them."

function Test-NameStarts([string]$Name, [string]$Start) {
    $n = $Name.Trim().ToLowerInvariant()
    if (-not $n.StartsWith($Start)) { return $false }
    $rest = $n.Substring($Start.Length).TrimStart()
    return ($rest -eq '' -or $rest -match '^(\d|\x28|v\d)')
}

# Events from one provider in the System log in the last 7 days (read only).
# $null when the log can't be read; 0 when there are none.
function Get-SystemEventCount([string]$Provider, [int[]]$Ids) {
    try {
        $filter = @{ LogName = 'System'; ProviderName = $Provider; Id = $Ids; StartTime = (Get-Date).AddDays(-7) }
        return @(Get-WinEvent -FilterHashtable $filter -MaxEvents 10000 -ErrorAction Stop).Count
    }
    catch {
        if ($_.FullyQualifiedErrorId -like 'NoMatchingEventsFound*') { return 0 }
        return $null
    }
}

# The names in Windows' installed apps lists (read only).
function Get-InstalledAppNames {
    $names = New-Object System.Collections.ArrayList
    foreach ($list in @('HKLM:\SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall', 'HKLM:\SOFTWARE\WOW6432Node\Microsoft\Windows\CurrentVersion\Uninstall', 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall')) {
        foreach ($key in @(Get-ChildItem -LiteralPath $list -ErrorAction SilentlyContinue | Select-Object -First 2000)) {
            $n = $null
            try { $n = [string]$key.GetValue('DisplayName') } catch { }
            if ($n -and $n.Trim().Length -le 256) { [void]$names.Add($n.Trim()) }
        }
    }
    return , $names.ToArray()
}

$script:OverlayApps = @('discord', 'overwolf', 'gameoverlayui', 'nvidia overlay', 'rtss', 'msiafterburner', 'gamebar', 'medal')

# Game overlays, the same list and words as the app's core/src/overlays.rs.
# Read only: Steam's own settings file and the apps running now. This script
# never blocks, renames or changes overlay files, never touches game or
# launcher program files, and never closes apps.
$script:OverlayKnown = @(
    @{ Id = 'steam'; Name = 'Steam overlay'; Exes = @('gameoverlayui', 'gameoverlayui64'); Path = 'Steam > Settings > In game > Enable the Steam Overlay while in-game' },
    @{ Id = 'discord'; Name = 'Discord overlay'; Exes = @('discord'); Path = 'Discord > User Settings > Game Overlay > Enable in-game overlay' },
    @{ Id = 'nvidia'; Name = 'NVIDIA overlay'; Exes = @('nvidia overlay'); Path = 'NVIDIA App > Settings > Features > NVIDIA Overlay (GeForce Experience: Settings > General > In-Game Overlay)' },
    @{ Id = 'amd'; Name = 'AMD overlay'; Exes = @('amdow'); Path = 'AMD Software > Settings > Preferences > In-Game Overlay' },
    @{ Id = 'overwolf'; Name = 'Overwolf'; Exes = @('overwolf'); Path = "Overwolf > Settings > Overlay & Hotkeys, then turn off each game's overlay" },
    @{ Id = 'rtss'; Name = 'RivaTuner (RTSS)'; Exes = @('rtss'); Path = 'RivaTuner Statistics Server (tray icon) > Show On-Screen Display: Off' },
    @{ Id = 'medal'; Name = 'Medal overlay'; Exes = @('medal', 'medalencoder'); Path = 'Medal > Settings > Overlay, then turn off the in-game overlay' },
    @{ Id = 'gamebar'; Name = 'Xbox Game Bar'; Exes = @('gamebar'); Path = 'Windows Settings > Gaming > Xbox Game Bar, and Gaming > Captures' }
)
$script:OverlaySafeNote = 'This script never blocks, renames or changes overlay files and never closes apps, so online anti-cheat stays safe.'
$script:OverlayMaxBytes = 8MB
$script:OverlayMaxAccounts = 32

# A graphics card, not graphics built into the CPU. Intel Arc counts only as
# a card (A380, A770, B580, Arc Pro); Core Ultra's built-in "Arc Graphics" and
# Arc B370/B390 don't. Windows writes "Intel(R) Arc(TM) A770 Graphics". Same
# rule as the app's gpu.rs intel_arc_card.
function Test-DedicatedGpuName([string]$Name) {
    if (-not $Name) { return $false }
    if ($Name -match '(?i)NVIDIA|GeForce') { return $true }
    if ($Name -match '(?i)AMD|Radeon') {
        # Same as the app's gpu.rs: "Vega 8" is inside a Ryzen chip, "RX 6600",
        # "RX Vega 56", "Radeon Pro" and older "R9 390" or "HD 7970" are cards.
        $u = $Name.ToUpperInvariant()
        if ($u -match 'VEGA\s*(\d+)' -and [int]$Matches[1] -lt 20) { return $false }
        if ($u -match 'RX\s*\d' -or $u.Contains('RX VEGA') -or $u.Contains('PRO')) { return $true }
        return (($u -match ' (R9|R7|R5|HD) ') -and -not $u.Contains('GRAPHICS'))
    }
    return ($Name -match '(?i)\bArc(\(TM\))?\s*(Pro|A\d|B[5-9])')
}

# True for a link or junction, which this script never follows.
function Test-OverlayLink([string]$Path) {
    try { return [bool]((Get-Item -LiteralPath $Path -Force -ErrorAction Stop).Attributes -band [IO.FileAttributes]::ReparsePoint) }
    catch { return $false }
}

# Steam's overlay switch from each account's localconfig.vdf: On, Off or
# Unknown (with a reason). $null when Steam isn't installed.
function Get-SteamOverlayState {
    $root = $null
    try { $root = (Get-ItemProperty -LiteralPath 'HKCU:\Software\Valve\Steam' -Name SteamPath -ErrorAction Stop).SteamPath } catch { return $null }
    if (-not $root) { return $null }
    $root = ([string]$root).Trim().Replace('/', '\')
    if ($root -notmatch '^[A-Za-z]:\\' -or $root.Length -gt 260) { return $null }
    $source = "Read from Steam's own settings file"
    $userdata = Join-Path $root 'userdata'
    # An uninstalled Steam can leave SteamPath behind.
    if (-not (Test-Path -LiteralPath (Join-Path $root 'steam.exe')) -and -not (Test-Path -LiteralPath $userdata)) { return $null }
    if (Test-OverlayLink $userdata) { return New-State 'Unknown' $source "Couldn't verify: Steam's userdata folder is a link, so this script didn't follow it" }
    $all = @(Get-ChildItem -LiteralPath $userdata -Directory -Force -ErrorAction SilentlyContinue | Where-Object { $_.Name -match '^\d{1,20}$' })
    $accounts = @($all | Select-Object -First $script:OverlayMaxAccounts)
    $more = $all.Count -gt $script:OverlayMaxAccounts
    $off = $false; $notSaved = $false; $err = $null
    foreach ($a in $accounts) {
        $file = Join-Path (Join-Path $a.FullName 'config') 'localconfig.vdf'
        if (-not (Test-Path -LiteralPath $file -PathType Leaf)) { continue }
        if ((Test-OverlayLink $a.FullName) -or (Test-OverlayLink (Split-Path $file)) -or (Test-OverlayLink $file)) { if (-not $err) { $err = "it's a link, so this script didn't follow it" }; continue }
        try { $len = (Get-Item -LiteralPath $file -Force -ErrorAction Stop).Length } catch { if (-not $err) { $err = "it couldn't be opened" }; continue }
        if ($len -gt $script:OverlayMaxBytes) { if (-not $err) { $err = "Steam's settings file is too big to read" }; continue }
        try { $text = [IO.File]::ReadAllText($file) } catch { if (-not $err) { $err = "it couldn't be read" }; continue }
        $m = [regex]::Match($text, '"EnableGameOverlay"\s+"([^"]*)"', 'IgnoreCase')
        if ($m.Success -and $m.Groups[1].Value.Trim() -eq '1') { return New-State 'On' $source }
        if ($m.Success -and $m.Groups[1].Value.Trim() -eq '0') { $off = $true } else { $notSaved = $true }
    }
    if ($more) { if (-not $err) { $err = "this PC has more than $($script:OverlayMaxAccounts) Steam accounts, so not all were read" } }
    # Off only when every account read says off (same as the app).
    if ($err) { return New-State 'Unknown' $source "Couldn't verify: $err" }
    if ($off -and $notSaved) { return New-State 'Unknown' $source "Couldn't verify: some Steam accounts on this PC haven't saved this switch" }
    if ($off) { return New-State 'Off' $source }
    return New-State 'Unknown' $source "Couldn't verify: Steam hasn't saved this switch"
}

# Every overlay found, in the same order as the app.
function Get-OverlayFindings($ProcessNames) {
    $names = @($ProcessNames)
    $found = New-Object System.Collections.Generic.List[object]
    foreach ($o in $script:OverlayKnown) {
        $up = @($o.Exes | Where-Object { $names -contains $_ }).Count -gt 0
        $state = $null
        if ($o.Id -eq 'steam') {
            if ($up) { $state = New-State 'On' 'Seen running now' }
            else {
                $state = Get-SteamOverlayState
                if (-not $state -and ($names -contains 'steam')) { $state = New-State 'Unknown' "Read from Steam's own settings file" "Couldn't verify: Steam hasn't saved this switch" }
            }
        }
        elseif ($up -and $o.Id -eq 'discord') { $state = New-State 'Unknown' 'Seen running now' "Couldn't verify: Discord keeps this switch inside its own app, which this script doesn't read" }
        elseif ($up) { $state = New-State 'On' 'Seen running now' }
        if ($state) { $found.Add([pscustomobject]@{ Id = $o.Id; Name = $o.Name; Path = $o.Path; State = $state.State }) | Out-Null }
    }
    return , $found.ToArray()
}
# RGB and device suites: program name -> the suite it belongs to. Same list
# as the app's core/src/noise.rs RGB_SUITE.
$script:RgbApps = [ordered]@{
    'icue' = 'Corsair iCUE'; 'armourycrate' = 'ASUS Armoury Crate'; 'armourycrate.service' = 'ASUS Armoury Crate'
    'asus_framework' = 'ASUS Armoury Crate'; 'lightingservice' = 'ASUS Armoury Crate'; 'lghub' = 'Logitech G HUB'
    'lghub_agent' = 'Logitech G HUB'; 'razer synapse' = 'Razer Synapse'; 'razer synapse 3' = 'Razer Synapse'
    'razer central' = 'Razer Synapse'; 'steelseriesgg' = 'SteelSeries GG'; 'steelseriesengine' = 'SteelSeries GG'
    'nzxt cam' = 'NZXT CAM'; 'signalrgb' = 'SignalRGB'; 'openrgb' = 'OpenRGB'
}

# 'HKCU:\Software\X' -> the hive and 'Software\X'. Only the parts of the
# registry this script uses (HKU only for Delivery Optimization's Settings
# copy, see UndoUsersValues); anything else gives $null.
function Split-RegPath([string]$Path) {
    if ($Path -match '^HKCU:\\(.*)$') { return @([Microsoft.Win32.Registry]::CurrentUser, $Matches[1].TrimEnd('\')) }
    if ($Path -match '^HKLM:\\(.*)$') { return @([Microsoft.Win32.Registry]::LocalMachine, $Matches[1].TrimEnd('\')) }
    if ($Path -match '^HKU:\\(.*)$') { return @([Microsoft.Win32.Registry]::Users, $Matches[1].TrimEnd('\')) }
    return $null
}

# --- On, Off or Couldn't verify ----------------------------------------------
# The same rules as TweakHawk's app (core/src/state.rs). A missing value
# isn't Off: it means Windows' own default for this build. A value Windows
# wouldn't let us read is "Couldn't verify", never a guess.

$script:FromSettings = "Read from Windows' settings"
$script:Win10_1903 = 18362

# Why reading failed, in plain words. .NET errors reach PowerShell wrapped.
function Get-ReadError($ErrorRecord) {
    $e = $ErrorRecord.Exception
    while ($e -is [System.Management.Automation.MethodInvocationException] -and $e.InnerException) { $e = $e.InnerException }
    if ($e -is [System.Security.SecurityException] -or $e -is [System.UnauthorizedAccessException]) { return 'Windows said access denied' }
    return $e.Message
}

# Read one value for the scan. Value is $null when the key or value isn't
# there (Windows' default); Error says why Windows wouldn't give it.
# $Kind 'Number' wants a DWORD or QWORD, 'Text' a string.
function Read-RegSetting([string]$Path, [string]$Name, [string]$Kind = 'Number') {
    $none = [pscustomobject]@{ Value = $null; Error = $null }
    $parts = Split-RegPath $Path
    if ($null -eq $parts) { return [pscustomobject]@{ Value = $null; Error = 'not a registry place this script reads' } }
    try { $key = $parts[0].OpenSubKey($parts[1]) }
    catch { return [pscustomobject]@{ Value = $null; Error = (Get-ReadError $_) } }
    if ($null -eq $key) { return $none }
    try {
        $v = $key.GetValue($Name, $null)
        if ($null -eq $v) { return $none }
        $isNumber = ($v -is [int] -or $v -is [long])
        if ($Kind -eq 'Number' -and $isNumber) { return [pscustomobject]@{ Value = [long]$v; Error = $null } }
        if ($Kind -eq 'Text' -and $v -is [string]) { return [pscustomobject]@{ Value = $v; Error = $null } }
        return [pscustomobject]@{ Value = $null; Error = "$Name holds an unexpected kind of value" }
    }
    catch { return [pscustomobject]@{ Value = $null; Error = (Get-ReadError $_) } }
    finally { $key.Close() }
}

function New-State([string]$State, [string]$Source, [string]$Reason = '') {
    return [pscustomobject]@{ State = $State; Source = $Source; Reason = $Reason }
}
function Get-BlockedState([string]$Why) {
    return New-State 'Unknown' "Windows wouldn't let this script read this" "Couldn't verify: $Why"
}
# The first read that failed, if any.
function Get-FirstError($Reads) {
    foreach ($x in $Reads) { if ($x.Error) { return $x.Error } }
    return $null
}

# Game Mode. Missing = on from Windows 10 1903; before that the default
# changed between builds, so no guess.
function Get-GameModeState($Read, [int]$Build) {
    if ($Read.Error) { return Get-BlockedState $Read.Error }
    if ($null -ne $Read.Value) { return New-State $(if ($Read.Value -ne 0) { 'On' } else { 'Off' }) $script:FromSettings }
    if ($Build -ge $script:Win10_1903) { return New-State 'On' 'Windows default, on (not set)' }
    return New-State 'Unknown' 'Not set' "Couldn't verify: not set, and this Windows 10 version's default isn't certain"
}

# Game Bar capture. A policy that turns it off wins. Missing = allowed.
function Get-CaptureState($App, $Store, $Policy) {
    if ($Policy.Value -eq 0 -and $null -ne $Policy.Value) { return New-State 'Off' 'Turned off by a Windows policy' }
    $why = Get-FirstError @($App, $Store)
    if ($why) { return Get-BlockedState $why }
    if (($null -ne $App.Value -and $App.Value -eq 0) -or ($null -ne $Store.Value -and $Store.Value -eq 0)) { return New-State 'Off' $script:FromSettings }
    if ($null -eq $App.Value -and $null -eq $Store.Value) { return New-State 'On' 'Windows default, on (not set)' }
    return New-State 'On' $script:FromSettings
}

# Background recording: off unless set, and off whenever capture is off.
function Get-RecordingState($Hist, $Capture) {
    if ($Capture.State -ne 'On') { return $Capture }
    if ($Hist.Error) { return Get-BlockedState $Hist.Error }
    if ($null -ne $Hist.Value) { return New-State $(if ($Hist.Value -eq 1) { 'On' } else { 'Off' }) $script:FromSettings }
    return New-State 'Off' 'Windows default, off (not set)'
}

# Hardware-accelerated GPU scheduling: 2 on, 1 off. Missing means Windows
# decides by graphics card and driver, which we can't see from here.
function Get-GpuSchedulingState($Read) {
    if ($Read.Error) { return Get-BlockedState $Read.Error }
    if ($null -eq $Read.Value) { return New-State 'Unknown' 'Not set' "Couldn't verify: not set, so Windows decides by graphics card and driver" }
    if ($Read.Value -eq 2) { return New-State 'On' $script:FromSettings }
    if ($Read.Value -eq 1) { return New-State 'Off' $script:FromSettings }
    return New-State 'Unknown' $script:FromSettings "Couldn't verify: Windows reports an unexpected value ($($Read.Value))"
}

# Fast Startup. It needs hibernation, so with hibernation off (its own
# switch, Windows' default for it, or no hibernation file) it is Off whatever
# HiberbootEnabled says. Then the "Require use of fast startup" policy: 1
# means it's on whatever the local switch says (Microsoft: when the policy is
# disabled or not set, the local setting is used). Otherwise the local
# HiberbootEnabled decides: 1 on, 0 off. Not set, an odd value or a blocked
# read is Unknown, never Off.
function Get-FastStartupState($Hiberboot, $Policy, $Hibernate, $HibernateDefault, $HiberFile) {
    $why = Get-FirstError @($Hiberboot, $Policy, $Hibernate, $HibernateDefault)
    if ($why) { return Get-BlockedState $why }
    $hibOff = ($null -ne $Hibernate.Value -and $Hibernate.Value -eq 0)
    $defaultOff = ($null -eq $Hibernate.Value -and $null -ne $HibernateDefault.Value -and $HibernateDefault.Value -eq 0)
    if ($hibOff -or $defaultOff) { return New-State 'Off' "Hibernation is off in Windows' settings, so Fast Startup can't run" }
    if ($HiberFile -eq $false) { return New-State 'Off' "Windows' power settings show no hibernation file, so Fast Startup can't run" }
    if ($null -ne $Policy.Value) {
        if ($Policy.Value -eq 1) { return New-State 'On' $script:FastStartupRequired }
        if ($Policy.Value -ne 0) { return New-State 'Unknown' $script:FromSettings "Couldn't verify: the Fast Startup policy has an unexpected value ($($Policy.Value))" }
    }
    if ($null -eq $Hiberboot.Value) { return New-State 'Unknown' 'Not set' "Couldn't verify: Fast Startup's switch isn't set" }
    if ($Hiberboot.Value -eq 1) { return New-State 'On' $script:FromSettings }
    if ($Hiberboot.Value -eq 0) { return New-State 'Off' $script:FromSettings }
    return New-State 'Unknown' $script:FromSettings "Couldn't verify: Windows reports an unexpected value ($($Hiberboot.Value))"
}

# Delivery Optimization's sharing (On = sharing with other PCs). The first
# place that has a mode decides: policy, Settings' copy, machine-wide. Not
# set anywhere is Windows' default, local network sharing. An odd value or a
# blocked read is Unknown, never Off.
function Get-DeliveryState($Policy, $Settings, $Config) {
    # A set policy wins, so the other two (and their errors) only count
    # when there's none. Same as the app.
    $why = Get-FirstError @($Policy)
    if (-not $why -and $null -eq $Policy.Value) { $why = Get-FirstError @($Settings, $Config) }
    if ($why) { return Get-BlockedState $why }
    $source = if ($null -ne $Policy.Value) { $script:DoFromPolicy } else { $script:FromSettings }
    $mode = $null
    foreach ($r in @($Policy, $Settings, $Config)) { if ($null -ne $r.Value) { $mode = $r.Value; break } }
    if ($null -eq $mode) { return New-State 'On' 'Windows default: sharing with PCs on your local network (not set)' }
    if (@(0, 99, 100) -contains [long]$mode) { return New-State 'Off' $source }
    if (@(1, 2, 3) -contains [long]$mode) { return (New-State 'On' $source | Add-Member -NotePropertyName Mode -NotePropertyValue ([long]$mode) -PassThru) }
    return New-State 'Unknown' $source "Couldn't verify: Windows reports an unexpected download mode ($mode)"
}

function Get-DeliveryNow {
    return Get-DeliveryState (Read-RegSetting $script:DoPolicyKey 'DODownloadMode') (Read-RegSetting $script:DoSettingsKey 'DownloadMode') (Read-RegSetting $script:DoConfigKey 'DODownloadMode')
}

# --- Accessibility shortcuts, Copilot and Recall ----------------------------
# Same rules as core/src/state.rs. Read only, apart from the optional fixes.

# SystemParametersInfo for the Accessibility structs: six uints, the size
# first, then the switches, then (Filter Keys only) four timings that are
# read and written back as they were.
function Initialize-NativeAccess {
    if ('TweakHawk.NativeAccess' -as [type]) { return }
    $sig = @'
[DllImport("user32.dll", EntryPoint = "SystemParametersInfoW")] public static extern int SystemParametersInfo(uint action, uint param, [In, Out] uint[] data, uint flags);
'@
    Add-Type -Namespace TweakHawk -Name NativeAccess -MemberDefinition $sig -ErrorAction Stop
}

# The whole struct for shortcut $i, or $null if Windows wouldn't say.
function Get-AccessStruct([int]$I) {
    try {
        Initialize-NativeAccess
        $a = $script:AccessShortcuts[$I]
        $buf = New-Object 'uint32[]' 6
        $buf[0] = [uint32]$a.Size
        if ([TweakHawk.NativeAccess]::SystemParametersInfo([uint32]$a.Get, [uint32]$a.Size, $buf, 0) -eq 0) { return $null }
        return , $buf
    }
    catch { return $null }
}

# The switches Windows runs now for each shortcut ($null where it won't say).
function Get-AccessLive {
    $out = @($null, $null, $null)
    for ($i = 0; $i -lt 3; $i++) {
        $buf = Get-AccessStruct $i
        if ($null -ne $buf) { $out[$i] = [long]$buf[1] }
    }
    return , $out
}

# Sets one shortcut's switches now, keeping the rest of its struct, and tells
# open apps (SPIF_SENDCHANGE). The registry is written by the caller.
function Set-AccessLive([int]$I, [long]$Flags) {
    $buf = Get-AccessStruct $I
    if ($null -eq $buf) { return $false }
    $a = $script:AccessShortcuts[$I]
    $buf[0] = [uint32]$a.Size
    $buf[1] = [uint32]$Flags
    try { return ([TweakHawk.NativeAccess]::SystemParametersInfo([uint32]$a.Set, [uint32]$a.Size, $buf, 2) -ne 0) }
    catch { return $false }
}

# The saved Flags text as a number: plain decimal only, else $null.
function ConvertFrom-AccessFlags($Text) {
    if ($null -eq $Text) { return $null }
    $t = ([string]$Text).Trim()
    if ($t.Length -eq 0 -or $t.Length -gt 10 -or $t -notmatch '^[0-9]+$') { return $null }
    $n = [long]$t
    if ($n -gt 4294967295) { return $null }
    return $n
}

function Test-HotkeyArmed($Flags) {
    if ($null -eq $Flags) { return $false }
    return ((([long]$Flags) -band $script:AccessHotkey) -ne 0 -and (([long]$Flags) -band $script:AccessOn) -eq 0)
}

# Each shortcut's switches: the live answer, or the saved text where Windows
# won't say. AllLive is true when all three came live.
function Get-AccessNow {
    $live = Get-AccessLive
    $flags = @($null, $null, $null)
    $saved = @($null, $null, $null)
    $errors = @()
    $allLive = $true
    for ($i = 0; $i -lt 3; $i++) {
        $read = Read-RegSetting $script:AccessShortcuts[$i].Path 'Flags' 'Text'
        $saved[$i] = $read.Value
        if ($null -ne $live[$i]) { $flags[$i] = $live[$i] }
        else {
            $allLive = $false
            $flags[$i] = ConvertFrom-AccessFlags $read.Value
            if ($read.Error) { $errors += $read.Error }
        }
    }
    $source = if ($allLive) { $script:AccessLive } else { $script:AccessSaved }
    $state = $null
    $armed = @($flags | Where-Object { Test-HotkeyArmed $_ })
    if ($armed.Count -gt 0) { $state = New-State 'On' $source }
    elseif (@($flags | Where-Object { $null -eq $_ }).Count -gt 0) {
        if ($errors.Count -gt 0) { $state = Get-BlockedState $errors[0] }
        else { $state = New-State 'Unknown' $source "Couldn't verify: Windows wouldn't say how its Accessibility shortcuts are set" }
    }
    else { $state = New-State 'Off' $source }
    return [pscustomobject]@{ State = $state; Flags = $flags; Live = $live; Saved = $saved }
}

# The older Copilot sidebar's policy (On = allowed). The PC's policy wins.
function Get-CopilotState($Machine, $User) {
    $why = Get-FirstError @($Machine, $User)
    if ($why) { return Get-BlockedState $why }
    $pick = $null; $source = $script:FromSettings
    if ($null -ne $Machine.Value) { $pick = $Machine.Value; $source = $script:CopilotFromPolicy }
    elseif ($null -ne $User.Value) { $pick = $User.Value }
    else { return New-State 'On' 'Windows default: allowed (no policy set)' }
    if ($pick -eq 1) { return New-State 'Off' $source }
    if ($pick -eq 0) { return New-State 'On' $source }
    return New-State 'Unknown' $source "Couldn't verify: the Copilot policy has an unexpected value ($pick)"
}

function Get-CopilotNow {
    return Get-CopilotState (Read-RegSetting $script:CopilotPolicyMachine 'TurnOffWindowsCopilot') (Read-RegSetting $script:CopilotPolicyUser 'TurnOffWindowsCopilot')
}

# Recall's optional feature, InstallState (1 = enabled). Value $null = not on
# this PC; Error says why WMI wouldn't answer. Only asked on 24H2 and later.
function Get-RecallFeature([int]$Build) {
    if ($Build -lt 26100) { return [pscustomobject]@{ Value = $null; Error = $null } }
    try {
        $f = Get-CimInstance -ClassName Win32_OptionalFeature -Filter "Name='Recall'" -ErrorAction Stop | Select-Object -First 1
        if ($null -eq $f) { return [pscustomobject]@{ Value = $null; Error = $null } }
        return [pscustomobject]@{ Value = [long]$f.InstallState; Error = $null }
    }
    catch { return [pscustomobject]@{ Value = $null; Error = $_.Exception.Message } }
}

# Whether Recall may save snapshots (On = allowed; it still only saves them
# if you turned it on in Settings). $null = Recall isn't switched on as a
# feature here, so no row. The PC's policies win.
function Get-RecallState($Feature, $AllowMachine, $Machine, $User) {
    $why = Get-FirstError @($Feature, $AllowMachine, $Machine, $User)
    if ($why) { return Get-BlockedState $why }
    if ($Feature.Value -ne 1) { return $null }
    $a = $AllowMachine.Value
    if ($null -ne $a -and $a -eq 0) { return New-State 'Off' $script:RecallFromPolicy }
    if ($null -ne $a -and $a -ne 1) { return New-State 'Unknown' $script:RecallFromPolicy "Couldn't verify: a Recall policy has an unexpected value ($a)" }
    $pick = $null; $source = $script:FromSettings
    if ($null -ne $Machine.Value) { $pick = $Machine.Value; $source = $script:RecallFromPolicy }
    elseif ($null -ne $User.Value) { $pick = $User.Value }
    else { return New-State 'On' 'Windows default: allowed (no policy set)' }
    if ($pick -eq 1) { return New-State 'Off' $source }
    if ($pick -eq 0) { return New-State 'On' $source }
    return New-State 'Unknown' $source "Couldn't verify: a Recall policy has an unexpected value ($pick)"
}

function Get-RecallNow([int]$Build) {
    return Get-RecallState (Get-RecallFeature $Build) (Read-RegSetting $script:WindowsAiPolicyMachine 'AllowRecallEnablement') (Read-RegSetting $script:WindowsAiPolicyMachine 'DisableAIDataAnalysis') (Read-RegSetting $script:WindowsAiPolicyUser 'DisableAIDataAnalysis')
}

# The Recall policy works from 24H2 26100.3915 on, and not on Home
# (EditionID "Core..."). An unread revision or edition is a no.
function Test-RecallPolicySupported([int]$Build) {
    $ubr = (Read-RegSetting $script:WindowsVersionKey 'UBR').Value
    $edition = (Read-RegSetting $script:WindowsVersionKey 'EditionID' 'Text').Value
    $newEnough = ($Build -gt 26100 -or ($Build -eq 26100 -and $null -ne $ubr -and $ubr -ge 3915))
    $notHome = ($null -ne $edition -and $edition.Trim().Length -gt 0 -and $edition.Trim() -notmatch '^(?i)core')
    return ($newEnough -and $notHome)
}

# ===========================================================================
# RAM bloat: preinstalled Store apps, browsers and apps that come back.
# Same lists and rules as the app (core/src/bloat.rs). The radar only
# reads: this script never removes an app. The Store and browser fixes only
# add policy values, and a value someone else set is left alone.
$script:AppPrivacyKey = 'HKLM:\SOFTWARE\Policies\Microsoft\Windows\AppPrivacy'
$script:EdgePolicyKey = 'HKLM:\SOFTWARE\Policies\Microsoft\Edge'
$script:ChromePolicyKey = 'HKLM:\SOFTWARE\Policies\Google\Chrome'
$script:WinlogonUser = 'HKCU:\Software\Microsoft\Windows NT\CurrentVersion\Winlogon'
$script:AppPackagesKey = 'HKCU:\Software\Classes\Local Settings\Software\Microsoft\Windows\CurrentVersion\AppModel\Repository\Packages'
$script:DenyValue = 'LetAppsRunInBackground_ForceDenyTheseApps'
$script:StoreFromPolicy = 'Set by a policy on this PC (Let Windows apps run in the background)'
$script:StoreSource = "Read from your Store app list and the PC's background apps policy"
$script:BrowserFromPolicy = 'Set by a policy on this PC (Edge or Chrome)'
$script:XboxModeSource = 'Read from your Windows version. Windows keeps no switch TweakHawk can read for Xbox mode'
$script:MaxDeny = 256

# Preinstalled apps many people never open. Bg = the Store fix may keep it
# from running in the background (not music and video apps, or Copilot).
$script:BloatCatalog = @(
    @{ Name = 'Microsoft.YourPhone'; Label = 'Phone Link'; What = "Shows your phone's texts, calls and photos on the PC. It keeps running to stay in sync."; Bg = $true },
    @{ Name = 'MicrosoftTeams'; Label = 'Microsoft Teams (free)'; What = 'The free, personal Teams chat app. Not Teams for work or school.'; Bg = $true },
    @{ Name = 'Clipchamp.Clipchamp'; Label = 'Microsoft Clipchamp'; What = 'A video editor that came with Windows.'; Bg = $true },
    @{ Name = 'Microsoft.BingNews'; Label = 'Microsoft News'; What = 'A news reader. It can fetch stories in the background.'; Bg = $true },
    @{ Name = 'Microsoft.BingWeather'; Label = 'MSN Weather'; What = 'A weather app. It can check the forecast in the background.'; Bg = $true },
    @{ Name = 'Microsoft.MicrosoftSolitaireCollection'; Label = 'Microsoft Solitaire Collection'; What = 'Card games, with ads unless you pay.'; Bg = $true },
    @{ Name = 'Microsoft.WindowsFeedbackHub'; Label = 'Feedback Hub'; What = 'Sends feedback and problem reports to Microsoft.'; Bg = $true },
    @{ Name = 'Microsoft.GetHelp'; Label = 'Get Help'; What = "Microsoft's support chat app."; Bg = $true },
    @{ Name = 'Microsoft.Getstarted'; Label = 'Tips'; What = 'Tours and tips for Windows.'; Bg = $true },
    @{ Name = 'Microsoft.WindowsMaps'; Label = 'Maps'; What = "Microsoft's map app. It can update maps in the background."; Bg = $true },
    @{ Name = 'Microsoft.MicrosoftOfficeHub'; Label = 'Microsoft 365 (Office)'; What = 'A launcher that points you to Office apps and offers.'; Bg = $true },
    @{ Name = 'Microsoft.549981C3F5F10'; Label = 'Cortana'; What = "Microsoft's older voice assistant, which Microsoft has retired."; Bg = $true },
    @{ Name = 'Microsoft.PowerAutomateDesktop'; Label = 'Power Automate'; What = 'Records and runs office automations.'; Bg = $true },
    @{ Name = 'Microsoft.ZuneVideo'; Label = 'Films & TV'; What = "Microsoft's older video player and store."; Bg = $true },
    @{ Name = 'Microsoft.People'; Label = 'People'; What = 'An older contacts app.'; Bg = $true },
    @{ Name = 'Microsoft.SkypeApp'; Label = 'Skype'; What = "Microsoft's video call app, which Microsoft closed in May 2025."; Bg = $true },
    @{ Name = 'Microsoft.MixedReality.Portal'; Label = 'Mixed Reality Portal'; What = 'Sets up Windows Mixed Reality headsets.'; Bg = $true },
    @{ Name = 'Microsoft.Microsoft3DViewer'; Label = '3D Viewer'; What = 'Opens 3D model files.'; Bg = $true },
    @{ Name = 'Microsoft.Copilot'; Label = 'Microsoft Copilot'; What = "Microsoft's AI chat app."; Bg = $false },
    @{ Name = 'BytedancePte.Ltd.TikTok'; Label = 'TikTok'; What = "TikTok's video app, often preinstalled as a promotion."; Bg = $true },
    @{ Name = 'Facebook.Instagram'; Label = 'Instagram'; What = "Instagram's app, often preinstalled as a promotion."; Bg = $true },
    @{ Name = '7EE7776C.LinkedInforWindows'; Label = 'LinkedIn'; What = "LinkedIn's app, often preinstalled as a promotion."; Bg = $true },
    @{ Name = 'king.com.CandyCrushSaga'; Label = 'Candy Crush Saga'; What = 'A game preinstalled as a promotion.'; Bg = $true },
    @{ Name = 'king.com.CandyCrushSodaSaga'; Label = 'Candy Crush Soda Saga'; What = 'A game preinstalled as a promotion.'; Bg = $true },
    @{ Name = 'SpotifyAB.SpotifyMusic'; Label = 'Spotify'; What = "Spotify's music app, often preinstalled as a promotion."; Bg = $false },
    @{ Name = 'Disney.37853FC22B2CE'; Label = 'Disney+'; What = "Disney's streaming app, often preinstalled as a promotion."; Bg = $false },
    @{ Name = '4DF9E0F8.Netflix'; Label = 'Netflix'; What = "Netflix's app, often preinstalled as a promotion."; Bg = $false },
    @{ Name = 'AmazonVideo.PrimeVideo'; Label = 'Prime Video'; What = "Amazon's streaming app, often preinstalled as a promotion."; Bg = $false },
    @{ Name = 'AD2F1837.HPJumpStarts'; Label = 'HP JumpStart'; What = "HP's welcome and offers app."; Bg = $true }
)

# Never listed, flagged or blocked: Windows Security, the Store, Gaming
# Services, the Xbox app and its parts, the App Installer, Edge, graphics
# and audio driver panels, and Windows' own parts.
$script:BloatNever = @(
    'Microsoft.SecHealthUI', 'Microsoft.WindowsStore', 'Microsoft.StorePurchaseApp', 'Microsoft.GamingServices',
    'Microsoft.GamingApp', 'Microsoft.XboxApp', 'Microsoft.XboxGamingOverlay', 'Microsoft.XboxGameOverlay',
    'Microsoft.XboxIdentityProvider', 'Microsoft.XboxSpeechToTextOverlay', 'Microsoft.Xbox.TCUI',
    'Microsoft.DesktopAppInstaller', 'Microsoft.MicrosoftEdge', 'Microsoft.MicrosoftEdge.Stable', 'Microsoft.WebExperience',
    'Microsoft.AAD.BrokerPlugin', 'Microsoft.AccountsControl', 'Microsoft.LockApp', 'NVIDIACorp.NVIDIAControlPanel',
    'AdvancedMicroDevicesInc-2.AMDRadeonSoftware', 'AppUp.IntelGraphicsExperience', 'AppUp.IntelArcSoftware',
    'RealtekSemiconductorCorp.RealtekAudioControl'
)
$script:BloatNeverPrefixes = @(
    'Microsoft.Windows.', 'MicrosoftWindows.', 'Windows.', 'Microsoft.VCLibs', 'Microsoft.UI.Xaml', 'Microsoft.NET.',
    'Microsoft.WindowsAppRuntime', 'Microsoft.Services.Store'
)

function Test-BloatNever([string]$Name) {
    $n = $Name.Trim()
    foreach ($x in $script:BloatNever) { if ($n -ieq $x) { return $true } }
    foreach ($p in $script:BloatNeverPrefixes) { if ($n.StartsWith($p, [StringComparison]::OrdinalIgnoreCase)) { return $true } }
    return $false
}

# Name, version, architecture, resource id and publisher id, or $null.
function Split-PackageFullName([string]$Full) {
    $parts = $Full.Trim().Split('_')
    if ($parts.Count -ne 5 -or -not $parts[0] -or -not $parts[1] -or -not $parts[2] -or -not $parts[4]) { return $null }
    return , $parts
}

# A package family name as Windows makes them: Name_PublisherId.
function Test-PackageFamily([string]$Text) {
    return ($Text -cmatch '^[A-Za-z0-9.\-]{3,50}_[A-Za-z0-9]{13}$')
}

function Get-PackageFamily([string]$Full) {
    $p = Split-PackageFullName $Full
    if ($null -eq $p) { return $null }
    $f = "$($p[0])_$($p[4])"
    if (Test-PackageFamily $f) { return $f }
    return $null
}

# The Store app packages installed for you (full names). Value $null when
# Windows wouldn't list them.
function Get-InstalledPackages {
    $parts = Split-RegPath $script:AppPackagesKey
    try {
        $key = $parts[0].OpenSubKey($parts[1])
        if ($null -eq $key) { return [pscustomobject]@{ Value = @(); Error = $null } }
        try { return [pscustomobject]@{ Value = @($key.GetSubKeyNames() | Select-Object -First 4000); Error = $null } }
        finally { $key.Close() }
    }
    catch { return [pscustomobject]@{ Value = $null; Error = (Get-ReadError $_) } }
}

# Store app processes running now: package full name and RAM (MB).
function Get-PackageProcesses {
    $out = New-Object System.Collections.ArrayList
    foreach ($p in @(Get-Process -ErrorAction SilentlyContinue)) {
        $path = $null
        try { $path = $p.Path } catch { $path = $null }
        if (-not $path) { continue }
        $m = [regex]::Match($path, '(?i)\\WindowsApps\\([^\\]+)\\')
        if (-not $m.Success) { continue }
        if ($null -eq (Split-PackageFullName $m.Groups[1].Value)) { continue }
        [void]$out.Add([pscustomobject]@{ Package = $m.Groups[1].Value; RamMb = [double]$p.WorkingSet64 / 1MB })
    }
    return , $out.ToArray()
}

# What the radar shows: each catalog app installed for you, once, with
# what it does and the RAM it uses now. Running ones first, biggest first.
function Get-BloatRadar($Installed, $Running) {
    $out = New-Object System.Collections.ArrayList
    foreach ($full in $Installed) {
        $p = Split-PackageFullName $full
        if ($null -eq $p -or (Test-BloatNever $p[0])) { continue }
        $entry = $script:BloatCatalog | Where-Object { $_.Name -ieq $p[0] } | Select-Object -First 1
        if (-not $entry) { continue }
        if ($out | Where-Object { $_.Id -ieq $entry.Name }) { continue }
        $procs = @($Running | Where-Object { $q = Split-PackageFullName $_.Package; $q -and $q[0] -ieq $entry.Name })
        $ram = 0.0
        foreach ($x in $procs) { if ($x.RamMb -gt 0) { $ram += $x.RamMb } }
        [void]$out.Add([pscustomobject]@{ Id = $entry.Name; Name = $entry.Label; What = $entry.What; Running = ($procs.Count -gt 0); RamMb = if ($procs.Count -gt 0) { [int][math]::Round($ram) } else { $null } })
    }
    return , @($out | Sort-Object @{ Expression = { $_.Running }; Descending = $true }, @{ Expression = { if ($null -eq $_.RamMb) { -1 } else { $_.RamMb } }; Descending = $true }, Name)
}

# The blocked apps list. Value: its entries (empty when not set); Kind:
# MultiString, String or ExpandString, $null when not set. Value is $null
# for any other kind, so it's left alone. Error says why Windows wouldn't
# give it.
function Read-DenyList {
    $parts = Split-RegPath $script:AppPrivacyKey
    try { $key = $parts[0].OpenSubKey($parts[1]) }
    catch { return [pscustomobject]@{ Value = $null; Kind = $null; Error = (Get-ReadError $_) } }
    if ($null -eq $key) { return [pscustomobject]@{ Value = @(); Kind = $null; Error = $null } }
    try {
        if (-not ($key.GetValueNames() -contains $script:DenyValue)) { return [pscustomobject]@{ Value = @(); Kind = $null; Error = $null } }
        $kind = $key.GetValueKind($script:DenyValue).ToString()
        $raw = $key.GetValue($script:DenyValue, $null, [Microsoft.Win32.RegistryValueOptions]::DoNotExpandEnvironmentNames)
        if ($kind -eq 'MultiString') { $items = @($raw) }
        elseif ($kind -eq 'String' -or $kind -eq 'ExpandString') { $items = @(([string]$raw).Split(';')) }
        else { return [pscustomobject]@{ Value = $null; Kind = $kind; Error = $null } }
        $clean = @($items | ForEach-Object { ([string]$_).Trim() } | Where-Object { $_ })
        return [pscustomobject]@{ Value = $clean; Kind = $kind; Error = $null }
    }
    catch { return [pscustomobject]@{ Value = $null; Kind = $null; Error = (Get-ReadError $_) } }
    finally { $key.Close() }
}

# Every entry looks like a package family name and none is a package this
# script never touches. Only then may the fix add to the list.
function Test-DenyListOk($Entries) {
    $all = @($Entries)
    if ($all.Count -gt $script:MaxDeny) { return $false }
    foreach ($e in $all) {
        $t = ([string]$e).Trim()
        if (-not (Test-PackageFamily $t)) { return $false }
        if (Test-BloatNever ($t.Split('_')[0])) { return $false }
    }
    return $true
}

# The noisy catalog apps installed for you and not on the list yet, as
# Family and Label, in catalog order.
function Get-PendingDeny($Installed, $Entries) {
    $out = New-Object System.Collections.ArrayList
    foreach ($entry in ($script:BloatCatalog | Where-Object { $_.Bg })) {
        if (Test-BloatNever $entry.Name) { continue }
        foreach ($full in $Installed) {
            $p = Split-PackageFullName $full
            if ($null -eq $p -or $p[0] -ine $entry.Name) { continue }
            $f = Get-PackageFamily $full
            if (-not $f) { continue }
            if ($out | Where-Object { $_.Family -ieq $f }) { continue }
            if (@($Entries) | Where-Object { ([string]$_).Trim() -ieq $f }) { continue }
            [void]$out.Add([pscustomobject]@{ Family = $f; Label = $entry.Label })
        }
    }
    return , $out.ToArray()
}

# Whether noisy preinstalled Store apps may run in the background (On =
# some may). $null when the app list wasn't read or none is installed.
function Get-StoreBackgroundState($Mode, $Deny, $Installed) {
    $why = Get-FirstError @($Mode, $Deny)
    if ($why) { return Get-BlockedState $why }
    if ($null -eq $Installed) { return $null }
    $all = @(Get-PendingDeny $Installed @())
    if ($all.Count -eq 0) { return $null }
    $m = $Mode.Value
    if ($m -eq 2) { return New-State 'Off' $script:StoreFromPolicy }
    if ($m -eq 1) { return New-State 'On' $script:StoreFromPolicy }
    if ($null -ne $m -and $m -ne 0) { return New-State 'Unknown' $script:StoreFromPolicy "Couldn't verify: the background apps policy has an unexpected value ($m)" }
    if ($null -eq $Deny.Value) { return New-State 'Unknown' $script:StoreFromPolicy "Couldn't verify: the blocked apps list is an unexpected kind of value" }
    if (@(Get-PendingDeny $Installed $Deny.Value).Count -eq 0) { return New-State 'Off' $script:StoreSource }
    return New-State 'On' $script:StoreSource
}

# The Store fix's plan from the policy as it reads now: Write = the new list
# (in the list's own kind) and SetMode = LetAppsRunInBackground 0 where it
# isn't set. Error = left alone, and why. Nothing to do = no Write.
function Get-StorePlan($Mode, $Deny, $Installed) {
    $m = $Mode.Value
    if ($m -eq 2) { return [pscustomobject]@{ Write = $null; Error = $null } }
    if ($m -eq 1) { return [pscustomobject]@{ Write = $null; Error = 'A policy on this PC lets every app run in the background, so this script leaves it alone.' } }
    if ($null -ne $m -and $m -ne 0) { return [pscustomobject]@{ Write = $null; Error = "The background apps policy has a value this script doesn't know ($m), so it leaves it alone." } }
    if ($null -eq $Deny.Value) { return [pscustomobject]@{ Write = $null; Error = "The blocked apps list is a kind of value this script doesn't know, so it leaves it alone." } }
    if (-not (Test-DenyListOk $Deny.Value)) { return [pscustomobject]@{ Write = $null; Error = "The blocked apps list holds entries this script can't check, so it leaves it alone." } }
    $add = @(Get-PendingDeny $Installed $Deny.Value)
    if ($add.Count -eq 0) { return [pscustomobject]@{ Write = $null; Error = $null } }
    $merged = @($Deny.Value) + @($add | ForEach-Object { $_.Family })
    $kind = if ($Deny.Kind) { $Deny.Kind } else { 'MultiString' }
    # The comma keeps a string[] whole: without it PowerShell unrolls the
    # array and SetValue refuses it as a MultiString.
    $value = if ($kind -eq 'MultiString') { , ([string[]]$merged) } else { $merged -join ';' }
    return [pscustomobject]@{ Write = [pscustomobject]@{ Value = $value; Kind = $kind }; SetMode = ($null -eq $m); Labels = @($add | ForEach-Object { $_.Label }); Error = $null }
}

# Windows follows the background apps policy on every edition but Home
# (EditionID "Core..."). An unread edition is a no.
function Test-PolicyEdition {
    $edition = (Read-RegSetting $script:WindowsVersionKey 'EditionID' 'Text').Value
    return ($null -ne $edition -and $edition.Trim().Length -gt 0 -and $edition.Trim() -notmatch '^(?i)core')
}

# Edge or Chrome installed: listed under App Paths for the PC or for you.
function Test-AppPath([string]$Exe) {
    foreach ($root in @('HKLM:\SOFTWARE\Microsoft\Windows\CurrentVersion\App Paths', 'HKCU:\Software\Microsoft\Windows\CurrentVersion\App Paths')) {
        $parts = Split-RegPath "$root\$Exe"
        try { $key = $parts[0].OpenSubKey($parts[1]) } catch { continue }
        if ($null -ne $key) { $key.Close(); return $true }
    }
    return $false
}

# The browser values the fix may set: Name, Key, Value, Chrome, Read.
function Get-BrowserReads {
    $edge = Test-AppPath 'msedge.exe'
    $chrome = Test-AppPath 'chrome.exe'
    $list = @(
        [pscustomobject]@{ Label = 'Edge startup boost'; Key = $script:EdgePolicyKey; Name = 'StartupBoostEnabled'; Found = $edge; Read = (Read-RegSetting $script:EdgePolicyKey 'StartupBoostEnabled') },
        [pscustomobject]@{ Label = 'Edge background'; Key = $script:EdgePolicyKey; Name = 'BackgroundModeEnabled'; Found = $edge; Read = (Read-RegSetting $script:EdgePolicyKey 'BackgroundModeEnabled') },
        [pscustomobject]@{ Label = 'Chrome background'; Key = $script:ChromePolicyKey; Name = 'BackgroundModeEnabled'; Found = $chrome; Read = (Read-RegSetting $script:ChromePolicyKey 'BackgroundModeEnabled') }
    )
    $names = @()
    if ($edge) { $names += 'Edge' }
    if ($chrome) { $names += 'Chrome' }
    return [pscustomobject]@{ Names = $names; Values = $list }
}

# Whether an installed browser may keep running in the background (On = a
# value isn't set, so the browser's default applies). $null = none found.
function Get-BrowserBackgroundState($Reads) {
    $found = @($Reads.Values | Where-Object { $_.Found })
    if ($found.Count -eq 0) { return $null }
    $why = Get-FirstError @($found | ForEach-Object { $_.Read })
    if ($why) { return Get-BlockedState $why }
    if ($found | Where-Object { $null -eq $_.Read.Value }) { return New-State 'On' 'Browser default: on (no policy set)' }
    if ($found | Where-Object { $_.Read.Value -ne 0 }) { return New-State 'On' $script:BrowserFromPolicy }
    return New-State 'Off' $script:BrowserFromPolicy
}

# "Restart apps after signing in" (RestartApps: 1 = on). Not set is off.
function Get-RestartAppsState($Read) {
    if ($Read.Error) { return Get-BlockedState $Read.Error }
    if ($null -eq $Read.Value) { return New-State 'Off' 'Windows default, off (not set)' }
    if ($Read.Value -eq 0) { return New-State 'Off' $script:FromSettings }
    if ($Read.Value -eq 1) { return New-State 'On' $script:FromSettings }
    return New-State 'Unknown' $script:FromSettings "Couldn't verify: the setting has an unexpected value ($($Read.Value))"
}

# Xbox mode, only from the Windows version: this script never reads or
# changes Windows' hidden feature switches. $null before Windows 11.
function Get-XboxModeState([int]$Build) {
    if ($Build -lt 22000) { return $null }
    if ($Build -eq 26100 -or $Build -eq 26200) {
        $ubr = (Read-RegSetting $script:WindowsVersionKey 'UBR').Value
        if ($null -eq $ubr) { return New-State 'Unknown' $script:XboxModeSource "Couldn't verify: Windows' update number wasn't read" }
        $can = ($ubr -ge 8328)
    }
    else { $can = ($Build -gt 26200) }
    if ($can) { return New-State 'Unknown' $script:XboxModeSource "Windows doesn't say whether it's on here" }
    return New-State 'Off' $script:XboxModeSource
}

function Join-Names($Names) {
    $n = @($Names)
    if ($n.Count -le 1) { return ($n -join '') }
    return ((($n[0..($n.Count - 2)]) -join ', ') + ' and ' + $n[-1])
}

# After Undo puts a shortcut's saved Flags back, makes the live shortcut bit
# match it. Only that bit changes live. A missing value is Windows' default,
# shortcut on.
function Sync-AccessShortcuts($RestoredPaths) {
    $touched = @($script:AccessShortcuts | Where-Object { $p = $_.Path; $RestoredPaths | Where-Object { $_ -ieq $p } })
    if ($touched.Count -eq 0) { return }
    $live = Get-AccessLive
    for ($i = 0; $i -lt 3; $i++) {
        $a = $script:AccessShortcuts[$i]
        if (-not ($RestoredPaths | Where-Object { $_ -ieq $a.Path })) { continue }
        if ($null -eq $live[$i]) { continue }
        $text = Get-RegValue $a.Path 'Flags'
        $wantOn = $true
        if ($null -ne $text) {
            $saved = ConvertFrom-AccessFlags $text
            if ($null -eq $saved) { continue }
            $wantOn = (($saved -band $script:AccessHotkey) -ne 0)
        }
        $want = if ($wantOn) { $live[$i] -bor $script:AccessHotkey } else { $live[$i] -band (-bnot [long]$script:AccessHotkey) -band 0xFFFFFFFFL }
        if ($want -eq $live[$i]) { continue }
        [void](Set-AccessLive $i $want)
        $after = (Get-AccessLive)[$i]
        if ($after -ne $want) { Write-Host "  [NOTE] $($a.Name): the setting is back, but Windows still runs the old switch. It's back after you sign out." -ForegroundColor Yellow }
    }
}

# Fast Startup as Windows has it now: the local switch, the policy and
# hibernation, all read fresh.
function Get-FastStartupNow {
    return Get-FastStartupState (Read-RegSetting $script:SessionPowerKey 'HiberbootEnabled') (Read-RegSetting $script:SystemPolicyKey 'HiberbootEnabled') (Read-RegSetting $script:PowerControlKey 'HibernateEnabled') (Read-RegSetting $script:PowerControlKey 'HibernateEnabledDefault') (Test-HiberFile)
}

# Windows' own uptime counter and power capabilities, read only. Add-Type
# compiles two plain Windows calls; if that isn't allowed here, both answer
# $null and the rows say so instead of guessing.
function Initialize-NativePower {
    if ('TweakHawk.NativePower' -as [type]) { return }
    $sig = @'
[DllImport("kernel32.dll")] public static extern ulong GetTickCount64();
[DllImport("powrprof.dll")] public static extern byte GetPwrCapabilities([Out] byte[] caps);
[DllImport("kernel32.dll")] public static extern bool GetFirmwareType(out uint firmwareType);
'@
    Add-Type -Namespace TweakHawk -Name NativePower -MemberDefinition $sig -ErrorAction Stop
}

# Milliseconds since Windows last started (GetTickCount64). Shut down with
# Fast Startup on doesn't reset it.
function Get-UptimeMs {
    try {
        Initialize-NativePower
        return [long][TweakHawk.NativePower]::GetTickCount64()
    }
    catch { return $null }
}

# Whether Windows can hibernate and has a hibernation file (SystemS4, byte 6,
# and HiberFilePresent, byte 8, of SYSTEM_POWER_CAPABILITIES, 76 bytes).
function Test-HiberFile {
    try {
        Initialize-NativePower
        $caps = New-Object byte[] 128
        if ([TweakHawk.NativePower]::GetPwrCapabilities($caps) -eq 0) { return $null }
        return ($caps[6] -ne 0 -and $caps[8] -ne 0)
    }
    catch { return $null }
}

# Uptime in words: "3 days, 4 hours", "5 hours, 12 minutes", "8 minutes".
function Format-Uptime([long]$Ms) {
    $mins = [long][math]::Floor($Ms / 60000)
    $d = [long][math]::Floor($mins / 1440)
    $h = [long][math]::Floor($mins / 60) % 24
    $m = $mins % 60
    $unit = { param([long]$n, [string]$one) if ($n -eq 1) { "1 $one" } else { "$n $($one)s" } }
    if ($d -gt 0) { return ('{0}, {1}' -f (& $unit $d 'day'), (& $unit $h 'hour')) }
    if ($h -gt 0) { return ('{0}, {1}' -f (& $unit $h 'hour'), (& $unit $m 'minute')) }
    return (& $unit $m 'minute')
}

# Animations and shadows. "Let Windows choose" (not set) means on.
function Get-AnimationsState($Vfx, $MinAnimate, $Taskbar) {
    $why = Get-FirstError @($Vfx, $MinAnimate, $Taskbar)
    if ($why) { return Get-BlockedState $why }
    if ($Vfx.Value -eq 2 -or ($MinAnimate.Value -eq '0' -and $null -ne $Taskbar.Value -and $Taskbar.Value -eq 0)) { return New-State 'Off' $script:FromSettings }
    if ($null -eq $Vfx.Value -and $null -eq $MinAnimate.Value -and $null -eq $Taskbar.Value) { return New-State 'On' 'Windows default, on (not set)' }
    return New-State 'On' $script:FromSettings
}

# A plain switch whose default (not set) is on: transparency, Store apps in
# the background. $Off is the value that means off.
function Get-SwitchState($Read, [long]$Off) {
    if ($Read.Error) { return Get-BlockedState $Read.Error }
    if ($null -eq $Read.Value) { return New-State 'On' 'Windows default, on (not set)' }
    return New-State $(if ($Read.Value -ne $Off) { 'On' } else { 'Off' }) $script:FromSettings
}

# How we checked, for rows that aren't about one switch. The same notes as
# the app's state::source_for.
function Get-CheckSource([string]$Area) {
    switch -Regex ($Area) {
        '^(Power plan|Laptop power mode|Battery saver)$' { return "Read from Windows' power settings" }
        '^(PC type|Charger)$' { return "Read from Windows' system info" }
        '^(GPU driver|Other GPU|RAM size|RAM speed|RAM|RAM channels|CPU)$' { return "Read from Windows' hardware list" }
        '^Startup apps$' { return 'Read from your startup list' }
        '^(Background CPU|Top RAM users|Background|RGB and device apps)$' { return 'Measured over 2 seconds' }
        '^Game overlays$' { return "Read from Steam's settings file and the apps running now" }
        '^(Disk space|Drive type|Temp files|Shader caches)$' { return 'Read from your drives' }
        '^(Widgets|Tips and ads)$' { return $script:FromSettings }
        '^Uptime$' { return "Read live from Windows' uptime counter" }
        '^Other optimizers$' { return 'Read from your installed apps and the apps running now' }
        '^FACEIT and PawnIO$' { return 'Read from your installed apps and the apps running now' }
        '^Page file$' { return "Read from Windows' memory settings" }
        '^(Graphics driver resets|Hardware errors)$' { return "Read from Windows' event log" }
        '^Secure Boot$' { return "Read from Windows' boot settings" }
        '^USB hub power saving$' { return $script:HubPowerSource }
        '^RAM sticks$' { return "Read from Windows' hardware list" }
    }
    return $null
}

# Whether Undo may write this key. The backup file sits in a folder any
# program you run can edit, and -Undo may run as administrator, so a planted
# machine-wide entry must never be written. Your own (HKCU) keys are fine,
# since any program you run can already change those, except your policy
# keys: only administrators may write there (see Test-UndoMayWriteEntry).
# The app's Undo uses the same rules (core/src/parse.rs).
$script:UserPolicyRoots = @('Software\Policies', 'Software\Microsoft\Windows\CurrentVersion\Policies')

# No empty part (a doubled or leading backslash), so a path can't be spelled
# two ways to slip past the lists here.
function Test-PlainKey([string]$Rest) {
    $rest = $Rest.TrimEnd('\')
    if ($rest -eq '') { return $false }
    foreach ($part in $rest.Split('\')) { if ($part.Trim() -eq '') { return $false } }
    return $true
}

function Test-UserPolicyKey([string]$Rest) {
    $rest = $Rest.TrimEnd('\')
    foreach ($root in $script:UserPolicyRoots) {
        if ($rest -ieq $root -or $rest.StartsWith("$root\", [System.StringComparison]::OrdinalIgnoreCase)) { return $true }
    }
    return $false
}

function Test-StartupSwitchKey([string]$Rest) {
    $rest = $Rest.TrimEnd('\')
    foreach ($k in $script:UndoMachineKeys) { if ($rest -ieq $k) { return $true } }
    return $false
}

function Test-UndoMayWrite([string]$Path) {
    if ($Path -match '^HKCU:\\(.*)$') {
        $rest = $Matches[1]
        return ((Test-PlainKey $rest) -and -not (Test-UserPolicyKey $rest))
    }
    if ($Path -match '^HKLM:\\(.*)$') {
        $rest = $Matches[1]
        return ((Test-PlainKey $rest) -and (Test-StartupSwitchKey $rest))
    }
    return $false
}

# Single machine-wide values the app changes, with the values each may hold:
# hardware-accelerated GPU scheduling (HwSchMode: 1 = off, 2 = on), from its
# opt-in trial, Fast Startup (HiberbootEnabled: 0 = off, 1 = on), and
# Delivery Optimization's download mode (only Microsoft's modes 0, 1, 2, 3,
# 99, 100, never its policy), from their optional fixes. Only those values in
# those keys, never the keys as a whole. The app's Undo uses the same list.
$script:UndoMachineValues = @(
    @{ Key = 'SYSTEM\CurrentControlSet\Control\GraphicsDrivers'; Name = 'HwSchMode'; Allowed = @(1, 2) },
    @{ Key = 'SYSTEM\CurrentControlSet\Control\Session Manager\Power'; Name = 'HiberbootEnabled'; Allowed = @(0, 1) },
    @{ Key = 'SYSTEM\CurrentControlSet\Control\FileSystem'; Name = 'NtfsDisableDeleteNotify'; Allowed = @(0, 1) },
    @{ Key = 'SOFTWARE\Microsoft\Windows\CurrentVersion\DeliveryOptimization\Config'; Name = 'DODownloadMode'; Allowed = @(0, 1, 2, 3, 99, 100) },
    # Older backups only: Settings' copy was looked for here before Dec 5.
    @{ Key = 'SOFTWARE\Microsoft\Windows\CurrentVersion\DeliveryOptimization\Settings'; Name = 'DownloadMode'; Allowed = @(0, 1, 2, 3, 99, 100) },
    # The background apps policy (0 = you decide, 1 = all may, 2 = none
    # may), and Edge's and Chrome's background policies (0 = off, 1 = on),
    # from their optional fixes.
    @{ Key = 'SOFTWARE\Policies\Microsoft\Windows\AppPrivacy'; Name = 'LetAppsRunInBackground'; Allowed = @(0, 1, 2) },
    @{ Key = 'SOFTWARE\Policies\Microsoft\Edge'; Name = 'StartupBoostEnabled'; Allowed = @(0, 1) },
    @{ Key = 'SOFTWARE\Policies\Microsoft\Edge'; Name = 'BackgroundModeEnabled'; Allowed = @(0, 1) },
    @{ Key = 'SOFTWARE\Policies\Google\Chrome'; Name = 'BackgroundModeEnabled'; Allowed = @(0, 1) },
    # The app's Background apps tab: Chrome's Memory Saver (on 0/1, savings
    # 0-2) and graphics acceleration (0/1), Edge's sleeping tabs (on 0/1, and
    # the timeouts Edge lists) and graphics acceleration (0/1). The script
    # never sets these itself; its Undo can put back what the app set.
    @{ Key = 'SOFTWARE\Policies\Google\Chrome'; Name = 'HighEfficiencyModeEnabled'; Allowed = @(0, 1) },
    @{ Key = 'SOFTWARE\Policies\Google\Chrome'; Name = 'MemorySaverModeSavings'; Allowed = @(0, 1, 2) },
    @{ Key = 'SOFTWARE\Policies\Google\Chrome'; Name = 'HardwareAccelerationModeEnabled'; Allowed = @(0, 1) },
    @{ Key = 'SOFTWARE\Policies\Microsoft\Edge'; Name = 'HardwareAccelerationModeEnabled'; Allowed = @(0, 1) },
    @{ Key = 'SOFTWARE\Policies\Microsoft\Edge'; Name = 'SleepingTabsEnabled'; Allowed = @(0, 1) },
    @{ Key = 'SOFTWARE\Policies\Microsoft\Edge'; Name = 'SleepingTabsTimeout'; Allowed = @(30, 300, 900, 1800, 3600, 7200, 10800, 21600, 43200) }
)

# The blocked apps list Undo may put back: deleted, or a list (or text split
# by ";") of package family names, none of them a package this script never
# touches. The app's Undo uses the same rule.
function Test-DenyListEntry([string]$Rest, $Entry) {
    if ($Rest.TrimEnd('\') -ine 'SOFTWARE\Policies\Microsoft\Windows\AppPrivacy' -or ([string]$Entry.Name) -ine 'LetAppsRunInBackground_ForceDenyTheseApps') { return $false }
    if ($Entry.Existed -eq $false) { return $true }
    $kind = [string]$Entry.Kind
    if ($kind -cne 'MultiString' -and $kind -cne 'String' -and $kind -cne 'ExpandString') { return $false }
    try { $v = ConvertFrom-BackupValue -Kind $kind -Value $Entry.Value } catch { return $false }
    $items = if ($kind -ceq 'MultiString') { @($v) } else { @(([string]$v).Split(';')) }
    return (Test-DenyListOk @($items | ForEach-Object { ([string]$_).Trim() } | Where-Object { $_ }))
}

# Values under HKEY_USERS Undo may write: only Delivery Optimization's
# download mode in the Network Service account, where Windows Settings
# keeps it. The app's Undo uses the same list.
$script:UndoUsersValues = @(
    @{ Key = 'S-1-5-20\Software\Microsoft\Windows\CurrentVersion\DeliveryOptimization\Settings'; Name = 'DownloadMode'; Allowed = @(0, 1, 2, 3, 99, 100) }
)

# The policy values in your own account that TweakHawk sets (as
# administrator only): web suggestions in Start search, 0 = shown, 1 = hidden;
# the older Copilot sidebar, 0 = on, 1 = off; Recall snapshots, 0 = allowed,
# 1 = not saved.
$script:UndoUserPolicyValues = @(
    @{ Key = 'Software\Policies\Microsoft\Windows\Explorer'; Name = 'DisableSearchBoxSuggestions'; Allowed = @(0, 1) },
    @{ Key = 'Software\Policies\Microsoft\Windows\WindowsCopilot'; Name = 'TurnOffWindowsCopilot'; Allowed = @(0, 1) },
    @{ Key = 'Software\Policies\Microsoft\Windows\WindowsAI'; Name = 'DisableAIDataAnalysis'; Allowed = @(0, 1) }
)

function Test-ListedValue($List, [string]$Rest, $Entry) {
    $rest = $Rest.TrimEnd('\')
    foreach ($v in $List) {
        if ($rest -ine $v.Key -or ([string]$Entry.Name) -ine $v.Name) { continue }
        if ($Entry.Existed -eq $false) { return $true }
        if ([string]$Entry.Kind -cne 'DWord') { return $false }
        try { $n = ConvertFrom-BackupValue -Kind 'DWord' -Value $Entry.Value } catch { return $false }
        return ($v.Allowed -contains [int]$n)
    }
    return $false
}

# Whether Undo may put this one backup entry back. Your own keys: yes, but in
# your policy keys only the values TweakHawk sets. Machine-wide: a startup
# switch only back to "on" (TweakHawk only ever turns apps off, so Undo never
# needs to turn one off), and single values from UndoMachineValues with a
# value they normally hold (or deleted, when it wasn't there before).
function Test-UndoMayWriteEntry($Entry) {
    $path = [string]$Entry.Path
    if ($path -match '^HKCU:\\(.*)$') {
        $rest = $Matches[1]
        if (-not (Test-PlainKey $rest)) { return $false }
        if (-not (Test-UserPolicyKey $rest)) { return $true }
        return (Test-ListedValue $script:UndoUserPolicyValues $rest $Entry)
    }
    if ($path -match '^HKU:\\(.*)$') {
        $rest = $Matches[1]
        if (-not (Test-PlainKey $rest)) { return $false }
        return (Test-ListedValue $script:UndoUsersValues $rest $Entry)
    }
    if ($path -notmatch '^HKLM:\\(.*)$') { return $false }
    $rest = $Matches[1]
    if (-not (Test-PlainKey $rest)) { return $false }
    if (Test-StartupSwitchKey $rest) {
        if ($Entry.Existed -eq $false) { return $true }
        if ([string]$Entry.Kind -cne 'Binary') { return $false }
        try { $bytes = ConvertFrom-BackupValue -Kind 'Binary' -Value $Entry.Value } catch { return $false }
        return ($bytes.Length -gt 0 -and ($bytes[0] -band 1) -eq 0)
    }
    return ((Test-ListedValue $script:UndoMachineValues $rest $Entry) -or (Test-DenyListEntry $rest $Entry))
}

# Power plan settings Undo may put back, with the values each may hold:
# USB selective suspend (0 = off, 1 = on) and Wi-Fi Power Saving Mode
# (0 = Maximum Performance up to 3 = Maximum Power Saving). The app uses
# the same list.
$script:UsbSubgroup = '2a737441-1930-4402-8d77-b2bebba308a3'
$script:WifiSubgroup = '19cbb8fa-5279-450e-9fac-8a3d5fedd0c1'
$script:UndoPowerSettings = @(
    @{ Subgroup = $script:UsbSubgroup; Setting = '48e6b7a6-50f5-4782-a5d4-53bb8f07e226'; Max = 1 },
    @{ Subgroup = $script:WifiSubgroup; Setting = '12bbebe6-58d6-4636-95bb-3217ef867c1a'; Max = 3 },
    @{ Subgroup = '501a4d13-42af-4429-9fd1-a8218c268e20'; Setting = 'ee12f906-d277-404b-b6da-e5fa1a576df5'; Max = 2 }
)
# On-battery values ("PowerSettingDc" entries): only "Turn off display after"
# (VIDEOIDLE, in seconds, 0 = never). Plugged-in display and sleep are never
# written from this list. The app uses the same list.
# https://learn.microsoft.com/en-us/windows-hardware/customize/power-settings/display-settings-display-idle-timeout
$script:UndoDcPowerSettings = @(
    @{ Subgroup = '7516b95f-f776-4464-8c53-06167f40cc99'; Setting = '3c0bc021-c8a8-4e07-a973-6b14cbcb2b7e'; Max = 2147483647 }
)

function Test-RegValuePresent([string]$Path, [string]$Name) {
    $parts = Split-RegPath $Path
    if ($null -eq $parts) { return $false }
    $key = $parts[0].OpenSubKey($parts[1])
    if ($null -eq $key) { return $false }
    $present = $false
    try { $present = ($key.GetValueNames() -contains $Name) } finally { $key.Close() }
    return $present
}

# True only if the value is there, with this kind and exactly this data.
function Test-RegValueIs([string]$Path, [string]$Name, $Expected, [string]$Kind) {
    $parts = Split-RegPath $Path
    if ($null -eq $parts) { return $false }
    $key = $parts[0].OpenSubKey($parts[1])
    if ($null -eq $key) { return $false }
    $found = $false; $nowKind = ''; $now = $null
    try {
        if ($key.GetValueNames() -contains $Name) {
            $found = $true
            $nowKind = $key.GetValueKind($Name).ToString()
            $now = $key.GetValue($Name, $null, [Microsoft.Win32.RegistryValueOptions]::DoNotExpandEnvironmentNames)
        }
    }
    finally { $key.Close() }
    if (-not $found -or $nowKind -ne $Kind) { return $false }
    $a = @($now); $b = @($Expected)
    if ($a.Count -ne $b.Count) { return $false }
    for ($i = 0; $i -lt $a.Count; $i++) {
        if (-not ($a[$i] -ceq $b[$i])) { return $false }
    }
    return $true
}

# Writes one value, then reads it back. Throws unless Windows kept it.
function Write-RegValueChecked([string]$Path, [string]$Name, $Value, [string]$Kind) {
    $parts = Split-RegPath $Path
    if ($null -eq $parts) { throw "$Path is not a registry path this script uses" }
    if ($script:RegKinds -cnotcontains $Kind) { throw "$Kind is not a kind of value this script writes" }
    # CreateSubKey opens the key if it's there (it never wipes it) and only
    # makes it if it's missing.
    $key = $parts[0].CreateSubKey($parts[1])
    if ($null -eq $key) { throw "could not open $Path" }
    try { $key.SetValue($Name, $Value, [Microsoft.Win32.RegistryValueKind]$Kind) } finally { $key.Close() }
    if (-not (Test-RegValueIs -Path $Path -Name $Name -Expected $Value -Kind $Kind)) {
        throw "Windows didn't keep the new value for $Path\$Name"
    }
}

# Removes one value, then checks it's really gone. Already gone is fine.
# Access denied is shown, not hidden.
function Remove-RegValueChecked([string]$Path, [string]$Name) {
    $parts = Split-RegPath $Path
    if ($null -eq $parts) { throw "$Path is not a registry path this script uses" }
    $key = $parts[0].OpenSubKey($parts[1], $true)
    if ($null -ne $key) {
        try { $key.DeleteValue($Name, $false) } finally { $key.Close() }
    }
    if (Test-RegValuePresent -Path $Path -Name $Name) { throw "Windows didn't remove $Path\$Name" }
}

# DirectX keeps several graphics settings in one text, like
# "SwapEffectUpgradeEnable=1;AutoHDREnable=1;". Undo puts back only the
# entries TweakHawk sets, read against the text as it is now, so a setting
# changed since (Auto HDR, say) isn't undone with it. Same as the app.
# Returns the text to write, or $null to delete the value.
$script:DirectXUser = 'HKCU:\Software\Microsoft\DirectX\UserGpuPreferences'
$script:DirectXKeysTweakHawkSets = @('SwapEffectUpgradeEnable', 'GpuPreference')
function Merge-DirectXUndo([AllowNull()][string]$Now, [AllowNull()][string]$Saved, [bool]$Existed) {
    $parts = New-Object System.Collections.ArrayList
    foreach ($p in ("$Now" -split ';')) { if ($p.Trim()) { [void]$parts.Add($p) } }
    $savedParts = @("$Saved" -split ';' | Where-Object { $_.Trim() })
    foreach ($key in $script:DirectXKeysTweakHawkSets) {
        $old = $savedParts | Where-Object { ($_ -split '=', 2)[0].Trim() -eq $key } | Select-Object -First 1
        $at = -1
        for ($i = $parts.Count - 1; $i -ge 0; $i--) {
            if (($parts[$i] -split '=', 2)[0].Trim() -eq $key) { $parts.RemoveAt($i); $at = $i }
        }
        if ($old) {
            $entry = "$key=$((($old -split '=', 2)[1]).Trim())"
            if ($at -ge 0) { $parts.Insert($at, $entry) } else { [void]$parts.Add($entry) }
        }
    }
    $text = ($parts | ForEach-Object { "$_;" }) -join ''
    if (-not $text -and -not $Existed) { return $null }
    return $text
}

# A game's Compatibility tab flags, like "~ RUNASADMIN HIGHDPIAWARE". The
# app only ever adds fullscreen optimizations off and the high DPI override,
# so Undo takes off only those two that weren't on the saved line, read
# against the line as it is now. The saved text is never written back.
# Returns the line to write, or $null to delete the value. Same as the app.
$script:AppCompatLayers = 'HKCU:\Software\Microsoft\Windows NT\CurrentVersion\AppCompatFlags\Layers'
$script:LayerFlagsTweakHawkSets = @('DISABLEDXMAXIMIZEDWINDOWEDMODE', 'HIGHDPIAWARE')
function Merge-LayersUndo([AllowNull()][string]$Now, [AllowNull()][string]$Saved) {
    $before = @("$Saved" -split '\s+' | Where-Object { $_ })
    $left = New-Object System.Collections.ArrayList
    foreach ($w in @("$Now" -split '\s+' | Where-Object { $_ })) {
        $ours = $script:LayerFlagsTweakHawkSets -contains $w
        $wasThere = $before -contains $w
        if ($ours -and -not $wasThere) { continue }
        [void]$left.Add($w)
    }
    $flags = @($left | Where-Object { $_ -ne '~' -and $_ -ne '$' })
    if ($flags.Count -eq 0) { return $null }
    return ($left -join ' ')
}

function Test-WholeNumber($n) { return ($n -is [int] -or $n -is [long]) }

# Turns a value saved in the backup file back into what the registry needs,
# or throws if it doesn't look right. The app checks the same way, so both
# refuse a damaged entry instead of guessing.
function ConvertFrom-BackupValue([string]$Kind, $Value) {
    if ($null -eq $Value) { throw 'the saved value is missing' }
    $bad = "a $Kind value in the backup file doesn't look right"
    switch -CaseSensitive ($Kind) {
        'DWord' {
            if (-not (Test-WholeNumber $Value)) { throw $bad }
            $n = [int64]$Value
            # Saved signed (-1) by both tools; the unsigned form is read too.
            if ($n -ge 2147483648 -and $n -le 4294967295) { $n -= 4294967296 }
            if ($n -lt -2147483648 -or $n -gt 2147483647) { throw $bad }
            return [int32]$n
        }
        'QWord' {
            if (-not (Test-WholeNumber $Value)) { throw $bad }
            return [int64]$Value
        }
        'String' { if ($Value -isnot [string]) { throw $bad }; return $Value }
        'ExpandString' { if ($Value -isnot [string]) { throw $bad }; return $Value }
        'MultiString' {
            $list = @($Value)
            foreach ($t in $list) { if ($t -isnot [string]) { throw $bad } }
            return , ([string[]]$list)
        }
        'Binary' {
            $list = @($Value)
            $bytes = New-Object byte[] $list.Count
            for ($i = 0; $i -lt $list.Count; $i++) {
                $n = $list[$i]
                if (-not ((Test-WholeNumber $n) -and $n -ge 0 -and $n -le 255)) { throw $bad }
                $bytes[$i] = [byte]$n
            }
            return , $bytes
        }
    }
    throw "unknown kind of value in the backup file: $Kind"
}

# Remember the current value of a registry setting before we change it.
function Backup-RegValue([string]$Path, [string]$Name) {
    $id = "reg|$Path|$Name"
    if ($script:BackupIds.ContainsKey($id)) { return }   # keep the very first original

    $entry = [ordered]@{ Id = $id; Type = 'Registry'; Path = $Path; Name = $Name; Existed = $false; Kind = $null; Value = $null }
    if ($null -eq (Split-RegPath $Path)) { throw "$Path isn't a registry place this script changes, so it was left alone." }
    # Through .NET, so HKU paths read too. A key that's there but can't be
    # read would look like "no value" and Undo would delete it later, so
    # that stops the change instead.
    $parts = Split-RegPath $Path
    try { $key = $parts[0].OpenSubKey($parts[1]) }
    catch { throw "Windows wouldn't let this script read $Path\$Name first, so it was left alone." }
    if ($key) {
        try {
            if ($key.GetValueNames() -contains $Name) {
                $kind = $key.GetValueKind($Name).ToString()     # DWord, String, Binary...
                # A kind we can't put back would make -Undo fail later. Leave it alone.
                if ($script:RegKinds -cnotcontains $kind) { throw "$Path\$Name holds a kind of value this script can't back up, so it was left alone." }
                $entry.Existed = $true
                $entry.Kind = $kind
                $value = $key.GetValue($Name, $null, [Microsoft.Win32.RegistryValueOptions]::DoNotExpandEnvironmentNames)
                if ($value -is [byte[]]) { $value = [int[]]$value }     # JSON-friendly
                $entry.Value = $value
            }
        }
        finally { $key.Close() }
    }
    [void]$script:BackupEntries.Add([pscustomobject]$entry)
    $script:BackupIds[$id] = $true
    Save-Backup   # write the backup to disk BEFORE the change happens
}

# Change a registry value, with a backup first and a read-back after.
function Set-RegValue([string]$Path, [string]$Name, $Value, [string]$Kind) {
    Backup-RegValue -Path $Path -Name $Name
    Write-RegValueChecked -Path $Path -Name $Name -Value $Value -Kind $Kind
}

# --- Power plan ------------------------------------------------------------

function Get-ActivePowerGuid {
    $out = & $script:PowerCfg /getactivescheme | Out-String
    return [regex]::Match($out, $script:GuidRx).Value.ToLower()
}

# Switches plan, then asks Windows which plan is active. Throws unless it took.
function Switch-PowerPlanChecked([string]$Guid) {
    if ($Guid -notmatch "^$($script:GuidRx)$") { throw "'$Guid' is not a power plan id" }
    & $script:PowerCfg /setactive $Guid | Out-Null
    if ($LASTEXITCODE -ne 0) { throw "powercfg could not switch to $Guid" }
    if ((Get-ActivePowerGuid) -ne $Guid.ToLower()) { throw "Windows didn't switch the power plan to $Guid" }
}

# Switch power plan, remembering the old one first.
function Set-PowerPlan([string]$Guid, [string]$OldGuid, [string]$OldName) {
    # Without the plan running now, Undo would have nothing to go back to.
    if ($OldGuid -notmatch "^$($script:GuidRx)$") { throw "Windows didn't say which power plan is active, so the plan wasn't switched." }
    if (-not $script:BackupIds.ContainsKey('powerplan')) {
        [void]$script:BackupEntries.Add([pscustomobject]@{ Id = 'powerplan'; Type = 'PowerPlan'; Guid = $OldGuid; Label = $OldName })
        $script:BackupIds['powerplan'] = $true
        Save-Backup
    }
    Switch-PowerPlanChecked $Guid
}

# Windows' own Balanced plan, the same id on every PC.
$script:BalancedGuid = '381b4222-f694-41f0-9685-ff5bb260df2e'

# The power plans Windows lists, or $null when powercfg can't list them.
function Get-PowerPlanList {
    try { $out = @(& $script:PowerCfg /list) } catch { return $null }
    if ($LASTEXITCODE -ne 0) { return $null }
    $plans = New-Object System.Collections.ArrayList
    foreach ($line in $out) {
        $m = [regex]::Match([string]$line, $script:GuidRx)
        if ($m.Success) {
            $nameMatch = [regex]::Match([string]$line, '\(([^)]*)\)')
            [void]$plans.Add([pscustomobject]@{ Guid = $m.Value.ToLower(); Name = $nameMatch.Groups[1].Value })
        }
    }
    if ($plans.Count -eq 0) { return $null }
    return , $plans.ToArray()
}

# While the TweakHawk app's Game mode is on, gamemode.json holds the plan to
# go back to when it turns off. Undo changes that too (the app's own Undo
# does the same), or turning Game mode off later would switch away from the
# plan Undo just put back.
function Update-GameModePlan([string]$Guid, [string]$Name) {
    if (-not (Test-Path -LiteralPath $script:GameModePath)) { return }
    $json = [pscustomobject]@{ guid = $Guid.ToLower(); name = $Name } | ConvertTo-Json -Compress
    Write-FileSafely -Path $script:GameModePath -Text $json
}

# What only the TweakHawk app can put back: GPU driver settings and the
# refresh rate (gpu-backup.json), and the background apps Game mode calmed
# (calm.json). -Undo says so instead of leaving them unmentioned.
function Show-AppOnlyUndo {
    $dir = Split-Path -Parent $script:GameModePath
    if (Test-Path -LiteralPath (Join-Path $dir 'gpu-backup.json')) {
        Write-Host '  [NOTE] GPU preset and driver panel changes are still saved. Open TweakHawk and use Undo all to put them back.' -ForegroundColor Yellow
    }
    if (Test-Path -LiteralPath (Join-Path $dir 'calm.json')) {
        Write-Host "  [NOTE] Game mode is still on in TweakHawk. Turn it off there to put your background apps back." -ForegroundColor Yellow
    }
}

# undone.json, next to your own backup: when everything in it was last put
# back (written by a full Undo, here or in the app). A recovery kit copy
# saved before then was already put back, so using it again would put older
# values over what you changed since. Same rule as the app's
# core/src/recovery.rs kit_used_up.
$script:UndoneFile = Join-Path $script:LocalAppData 'FpsBooster\undone.json'

# A saved time as UTC. The app writes UTC with a Z; this script's own Saved
# is local time without one. $null when it isn't a time.
function ConvertTo-UtcTime($Text) {
    if ($Text -is [datetime]) { return $Text.ToUniversalTime() }
    if ([string]::IsNullOrWhiteSpace([string]$Text)) { return $null }
    $styles = [System.Globalization.DateTimeStyles]::AssumeLocal -bor [System.Globalization.DateTimeStyles]::AdjustToUniversal
    $t = [datetime]::MinValue
    if ([datetime]::TryParse([string]$Text, [System.Globalization.CultureInfo]::InvariantCulture, $styles, [ref]$t)) { return $t }
    return $null
}

function Test-KitUsedUp($Data) {
    if (-not (Test-Path -LiteralPath $script:UndoneFile)) { return $false }
    try { $undone = ConvertTo-UtcTime (Read-JsonFile $script:UndoneFile).Undone } catch { return $false }
    $saved = ConvertTo-UtcTime $Data.Saved
    return ($null -ne $undone -and $null -ne $saved -and $saved -le $undone)
}

function Save-UndoneNote {
    try {
        $text = "{`n  `"Undone`": `"$([datetime]::UtcNow.ToString('yyyy-MM-ddTHH:mm:ssZ', [System.Globalization.CultureInfo]::InvariantCulture))`"`n}`n"
        Write-FileSafely -Path $script:UndoneFile -Text $text
    }
    catch { Write-Host "  (Couldn't note the time of this Undo: $($_.Exception.Message))" -ForegroundColor DarkGray }
}

function Invoke-Undo {
    Show-AppOnlyUndo
    if (-not (Test-Path -LiteralPath $BackupPath)) {
        Write-Host "  No backup found at $BackupPath, so there is nothing to undo." -ForegroundColor Yellow
        return
    }
    # A copy given with -BackupPath (the recovery kit's): not if a full Undo
    # already put it back.
    if (-not $script:OwnBackup) {
        $used = $false
        try { $used = Test-KitUsedUp (Read-JsonFile $BackupPath) } catch { $used = $false }
        if ($used) {
            Write-Host '  This copy was already put back by Undo all, so nothing was changed.' -ForegroundColor Yellow
            Write-Host '  Using it again would put old values over settings you changed since.' -ForegroundColor Yellow
            return
        }
    }
    try { Import-Backup }
    catch {
        Write-Host "  The backup file at $BackupPath can't be read, so nothing was changed." -ForegroundColor Red
        Write-Host '  Keep that file: it holds your original settings.' -ForegroundColor Red
        return
    }
    $isAdmin = Test-IsAdmin
    $notRestored = New-Object System.Collections.ArrayList
    $restoredPaths = New-Object System.Collections.ArrayList
    $total = $script:BackupEntries.Count

    Write-Host "  Restoring settings from $BackupPath" -ForegroundColor Cyan
    foreach ($e in $script:BackupEntries) {
        try {
            if ($e.Type -eq 'PowerPlan') {
                $label = [string]$e.Label
                if ([string]::IsNullOrEmpty($label)) { $label = [string]$e.Guid }
                if ([string]::IsNullOrEmpty($label)) { $label = 'saved' }
                # The saved plan may have been deleted since (an OEM or custom
                # plan, or a reset). Switching to it would then fail on every
                # Undo, so, like the app, go to Balanced instead, or leave the
                # plan as it is when Balanced is gone too. If Windows can't
                # list the plans, try the saved one as before.
                $plans = Get-PowerPlanList
                $gone = $false
                if ($null -ne $plans) {
                    $gone = $true
                    foreach ($p in $plans) { if ($p.Guid -eq ([string]$e.Guid).ToLower()) { $gone = $false } }
                }
                if (-not $gone) {
                    Switch-PowerPlanChecked ([string]$e.Guid)
                    Update-GameModePlan -Guid ([string]$e.Guid) -Name $label
                    Write-Host "  [ OK ] Power plan back to $label" -ForegroundColor Green
                }
                else {
                    $balanced = $null
                    foreach ($p in $plans) { if ($p.Guid -eq $script:BalancedGuid) { $balanced = $p } }
                    if ($null -ne $balanced) {
                        Switch-PowerPlanChecked $balanced.Guid
                        Update-GameModePlan -Guid $balanced.Guid -Name $balanced.Name
                        Write-Host "  [NOTE] Your $label power plan isn't on this PC any more, so it's back to $($balanced.Name) instead." -ForegroundColor Yellow
                    }
                    else {
                        Write-Host "  [NOTE] Your $label power plan isn't on this PC any more, and neither is Balanced, so the power plan was left as it is. Pick one in Windows' power settings." -ForegroundColor Yellow
                    }
                }
            }
            elseif ($e.Type -eq 'Registry') {
                $path = [string]$e.Path
                $where = "$path\$($e.Name)"
                if ($null -eq $e.Name -or $null -eq (Split-RegPath $path)) {
                    throw "the saved registry path isn't one this script uses"
                }
                if (-not (Test-UndoMayWriteEntry $e)) {
                    # Not a key this script changes. It may be one a newer
                    # TweakHawk changes (this copy can be older than the app),
                    # so it's kept in the backup, never thrown away.
                    Write-Host "  [SKIP] $where is not a setting TweakHawk changes, so Undo left it alone. It stays in the backup for the app to check." -ForegroundColor Yellow
                    [void]$notRestored.Add($e)
                    continue
                }
                # Machine-wide values, other accounts' values (Delivery
                # Optimization's, under HKU), and your own policies (the
                # Copilot and Recall switches) can only be put back as
                # administrator.
                if (($path -like 'HKLM:*' -or $path -like 'HKU:*' -or $path -like 'HKCU:\Software\Policies\*') -and -not $isAdmin) {
                    Write-Host "  [SKIP] $where needs admin. Run -Undo as administrator." -ForegroundColor Yellow
                    [void]$notRestored.Add($e)
                    continue
                }
                # Only a clear "it wasn't there" may delete a value. A missing
                # answer is a damaged entry: it's kept, never guessed at.
                if ($e.Existed -isnot [bool]) {
                    throw "the backup doesn't say whether the value was there before"
                }
                if ($path -eq $script:DirectXUser -and (-not $e.Existed -or [string]$e.Kind -eq 'String')) {
                    $saved = $null
                    if ($e.Existed) { $saved = ConvertFrom-BackupValue -Kind 'String' -Value $e.Value }
                    $now = Get-RegValue -Path $path -Name ([string]$e.Name)
                    $merged = Merge-DirectXUndo -Now ([string]$now) -Saved $saved -Existed ([bool]$e.Existed)
                    if ($null -eq $merged) { Remove-RegValueChecked -Path $path -Name ([string]$e.Name) }
                    else { Write-RegValueChecked -Path $path -Name ([string]$e.Name) -Value $merged -Kind 'String' }
                }
                elseif ($path -eq $script:AppCompatLayers) {
                    if ($e.Existed -and [string]$e.Kind -ne 'String') { throw "the saved compatibility flags aren't text" }
                    $saved = $null
                    if ($e.Existed) { $saved = ConvertFrom-BackupValue -Kind 'String' -Value $e.Value }
                    $now = Get-RegValue -Path $path -Name ([string]$e.Name)
                    $merged = Merge-LayersUndo -Now ([string]$now) -Saved $saved
                    if ($null -eq $merged) { Remove-RegValueChecked -Path $path -Name ([string]$e.Name) }
                    else { Write-RegValueChecked -Path $path -Name ([string]$e.Name) -Value $merged -Kind 'String' }
                }
                elseif ($e.Existed) {
                    $value = ConvertFrom-BackupValue -Kind ([string]$e.Kind) -Value $e.Value
                    Write-RegValueChecked -Path $path -Name ([string]$e.Name) -Value $value -Kind ([string]$e.Kind)
                }
                else {
                    # The value did not exist before we started, so remove it.
                    Remove-RegValueChecked -Path $path -Name ([string]$e.Name)
                }
                [void]$restoredPaths.Add($path)
                Write-Host "  [ OK ] $where" -ForegroundColor Green
            }
            elseif ($e.Type -eq 'PowerSetting' -or $e.Type -eq 'PowerSettingDc') {
                # PowerSettingDc is the on-battery value; PowerSetting plugged in.
                $dc = ($e.Type -eq 'PowerSettingDc')
                $label = [string]$e.Label
                if ([string]::IsNullOrEmpty($label)) { $label = 'Power plan setting' }
                $scheme = ([string]$e.Guid).ToLower()
                $sub = ([string]$e.Subgroup).ToLower()
                $set = ([string]$e.Setting).ToLower()
                $exact = "^$($script:GuidRx)$"
                if ($scheme -notmatch $exact -or $sub -notmatch $exact -or $set -notmatch $exact) {
                    throw "the saved power setting ids aren't valid"
                }
                $value = ConvertFrom-BackupValue -Kind 'DWord' -Value $e.Value
                $allowed = $false
                $list = if ($dc) { $script:UndoDcPowerSettings } else { $script:UndoPowerSettings }
                foreach ($p in $list) {
                    if ($p.Subgroup -eq $sub -and $p.Setting -eq $set -and $value -ge 0 -and $value -le $p.Max) { $allowed = $true }
                }
                # The on-battery id is made from the plan and setting, the
                # same as the app. One that doesn't match was edited by
                # something else.
                if ($dc -and [string]$e.Id -ne "powerdc|$scheme|$set") { $allowed = $false }
                if (-not $allowed) {
                    Write-Host "  [SKIP] $label is not a setting TweakHawk changes, so Undo left it alone. It stays in the backup for the app to check." -ForegroundColor Yellow
                    [void]$notRestored.Add($e)
                    continue
                }
                # A plan that's gone can't be put back, and trying on every
                # Undo would never finish the backup, the same as the app.
                $plans = Get-PowerPlanList
                if ($null -ne $plans -and -not ($plans | Where-Object { $_.Guid -eq $scheme })) {
                    Write-Host "  [NOTE] ${label}: that power plan isn't on this PC any more, so there was nothing to put back." -ForegroundColor Yellow
                    continue
                }
                # https://learn.microsoft.com/en-us/windows-hardware/design/device-experiences/powercfg-command-line-options
                $verb = if ($dc) { '/setdcvalueindex' } else { '/setacvalueindex' }
                & $script:PowerCfg $verb $scheme $sub $set $value | Out-Null
                if ($LASTEXITCODE -ne 0) { throw "powercfg could not change $label" }
                # A plan's new values are used once it's switched on again.
                if ((Get-ActivePowerGuid) -eq $scheme) { Switch-PowerPlanChecked $scheme }
                # Windows keeps a changed setting here, so read it back.
                $index = if ($dc) { 'DCSettingIndex' } else { 'ACSettingIndex' }
                $now = Get-RegValue "HKLM:\SYSTEM\CurrentControlSet\Control\Power\User\PowerSchemes\$scheme\$sub\$set" $index
                if ($null -eq $now) {
                    # Not in the registry: ask powercfg. A value that can't be
                    # read at all isn't "back", so the entry is kept. The
                    # line is found by its hex value, so only the AC/DC word
                    # is English; other languages fall to the throw below.
                    $q = (& $script:PowerCfg /query $scheme $sub $set | Out-String)
                    $acdc = if ($dc) { 'DC' } else { 'AC' }
                    $m = [regex]::Match($q, "(?im)^\s*Current $acdc Power Setting Index:\s*0x([0-9a-f]+)")
                    if ($m.Success) { $now = [Convert]::ToInt64($m.Groups[1].Value, 16) }
                }
                if ($null -eq $now) { throw "Windows didn't say what $label is now, so it stays in the backup" }
                if ($now -ne $value) { throw "Windows still shows $now for $label" }
                Write-Host "  [ OK ] $label back to $value" -ForegroundColor Green
            }
            elseif ($e.Type -eq 'ScheduledTask') {
                $path = [string]$e.Path
                $name = [string]$e.Name
                # Only a task TweakHawk or this script turns off, saved as on.
                if (-not (Test-TaskIdOk $path $name) -or [string]$e.Id -ne "task|$path$name" -or [string]$e.Kind -ne 'Enabled' -or $e.Value -ne 1) {
                    Write-Host "  [SKIP] $($e.Id) is not a scheduled task TweakHawk turns off, so Undo left it alone. It stays in the backup for the app to check." -ForegroundColor Yellow
                    [void]$notRestored.Add($e)
                    continue
                }
                if (-not $isAdmin) {
                    Write-Host "  [SKIP] Scheduled task $path$name needs admin. Run -Undo as administrator." -ForegroundColor Yellow
                    [void]$notRestored.Add($e)
                    continue
                }
                $found = Find-OneTask $path $name
                if ($found.Count -eq 0) {
                    Write-Host "  [NOTE] Scheduled task $path$name isn't on this PC any more, so there was nothing to turn back on." -ForegroundColor Yellow
                    continue
                }
                if ($found.Count -ne 1) { throw 'Task Scheduler has more than one task by that name' }
                $null = $found[0] | Enable-ScheduledTask -ErrorAction Stop
                $now = Find-OneTask $path $name
                if ($now.Count -ne 1 -or [string]$now[0].State -eq 'Disabled') { throw 'Task Scheduler still shows it as off' }
                Write-Host "  [ OK ] Scheduled task $path$name is back on" -ForegroundColor Green
            }
            elseif ($e.Type -eq 'Hibernation') {
                # Saved by the app's desktop-only "Turn off Hibernation" fix.
                # Only ever "it was on": Undo turns hibernation on and nothing
                # else, through powercfg by its full path, then reads it back.
                if ([string]$e.Id -cne 'hibernate' -or [string]$e.Kind -cne 'On' -or $e.Value -ne 1) {
                    Write-Host "  [SKIP] $($e.Id) is not a hibernation entry TweakHawk saved, so Undo left it alone. It stays in the backup for the app to check." -ForegroundColor Yellow
                    [void]$notRestored.Add($e)
                    continue
                }
                if (-not $isAdmin) {
                    Write-Host '  [SKIP] Hibernation needs admin. Run -Undo as administrator.' -ForegroundColor Yellow
                    [void]$notRestored.Add($e)
                    continue
                }
                & $script:PowerCfg /hibernate on | Out-Null
                if ($LASTEXITCODE -ne 0) { throw 'powercfg could not turn hibernation on' }
                $now = Get-RegValue 'HKLM:\SYSTEM\CurrentControlSet\Control\Power' 'HibernateEnabled'
                if ($now -ne 1) { throw 'Windows still shows hibernation off' }
                Write-Host '  [ OK ] Hibernation is back on (Windows makes hiberfil.sys again)' -ForegroundColor Green
            }
            elseif ($e.Type -eq 'UsbHubPower') {
                # Saved by the desktop-only USB hub fix (app or script). Only
                # ever "the box was ticked": Undo ticks it again, only on a
                # device Windows lists as a USB hub now, and reads it back.
                $inst = [string]$e.Path
                if (-not (Test-HubInstanceOk $inst) -or [string]$e.Id -cne "usbhub|$inst" -or [string]$e.Kind -cne 'Enable' -or $e.Value -ne 1) {
                    Write-Host "  [SKIP] $($e.Id) is not a USB hub TweakHawk changes, so Undo left it alone. It stays in the backup for the app to check." -ForegroundColor Yellow
                    [void]$notRestored.Add($e)
                    continue
                }
                if (-not $isAdmin) {
                    Write-Host "  [SKIP] USB hub power saving ($($e.Label)) needs admin. Run -Undo as administrator." -ForegroundColor Yellow
                    [void]$notRestored.Add($e)
                    continue
                }
                Assert-LiveHub $inst
                Set-HubEnable ([string[]]@($inst)) $true
                if ((Get-HubEnable $inst) -ne $true) { throw 'Windows still shows the box unticked' }
                Write-Host "  [ OK ] Windows may turn off $($e.Label) to save power again, as before" -ForegroundColor Green
            }
            elseif ($e.Type -eq 'PowerPlanCopy') {
                # Saved by the app's desktop-only Ultimate Performance fix: the
                # copy it added and the plan from before. Undo switches back
                # if the copy is in use, then deletes only that copy.
                $copy = ([string]$e.Guid).ToLower()
                $back = ([string]$e.Value).ToLower()
                $exact = "^$($script:GuidRx)$"
                $builtIn = @('a1841308-3541-4fab-bc81-f71556f20b4a', $script:BalancedGuid, '8c5e7fda-e8bf-4a96-9a85-a6e23a8c635c', 'e9a42b02-d5df-448d-aa00-03f14749eb61')
                if ([string]$e.Id -cne 'ultimate-copy' -or $copy -notmatch $exact -or $back -notmatch $exact -or $copy -eq $back -or $builtIn -contains $copy) {
                    Write-Host "  [SKIP] $($e.Id) is not a power plan TweakHawk added, so Undo left it alone. It stays in the backup for the app to check." -ForegroundColor Yellow
                    [void]$notRestored.Add($e)
                    continue
                }
                $plans = Get-PowerPlanList
                if ($null -eq $plans) { throw "Windows didn't list the power plans" }
                if (-not ($plans | Where-Object { $_.Guid -eq $copy })) {
                    Write-Host "  [NOTE] The Ultimate Performance plan TweakHawk added isn't on this PC any more, so there was nothing to remove." -ForegroundColor Yellow
                    continue
                }
                $to = $plans | Where-Object { $_.Guid -eq $back } | Select-Object -First 1
                if ($null -eq $to) { $to = $plans | Where-Object { $_.Guid -eq $script:BalancedGuid } | Select-Object -First 1 }
                if ((Get-ActivePowerGuid) -eq $copy) {
                    if ($null -eq $to) { throw 'neither your plan from before nor Balanced is on this PC, so the added plan was kept' }
                    Switch-PowerPlanChecked $to.Guid
                }
                if ($null -ne $to -and (Test-Path -LiteralPath $script:GameModePath)) {
                    $gm = $null
                    try { $gm = Read-JsonFile $script:GameModePath } catch { $gm = $null }
                    if ($null -ne $gm -and ([string]$gm.guid).ToLower() -eq $copy) { Update-GameModePlan -Guid $to.Guid -Name $to.Name }
                }
                & $script:PowerCfg /delete $copy | Out-Null
                if ($LASTEXITCODE -ne 0) { throw 'powercfg could not delete the added plan' }
                $after = Get-PowerPlanList
                if ($null -ne $after -and ($after | Where-Object { $_.Guid -eq $copy })) { throw 'Windows still lists the added plan' }
                Write-Host '  [ OK ] The added Ultimate Performance plan is removed' -ForegroundColor Green
            }
            else { throw 'unknown kind of entry' }
        }
        catch {
            Write-Host "  [FAIL] $($e.Id): $($_.Exception.Message)" -ForegroundColor Red
            [void]$notRestored.Add($e)
        }
    }

    # The Accessibility shortcuts change now too, for each one put back.
    Sync-AccessShortcuts $restoredPaths

    if ($notRestored.Count -eq 0) {
        # Keep the old file with a timestamp instead of deleting it.
        $stamp = Get-Date -Format 'yyyyMMdd-HHmmss'
        # Everything is already back, so a backup file that can't be renamed
        # (open in another program, say) doesn't stop the note and History.
        try {
            Assert-NoLink (Split-Path -Parent $BackupPath)
            Assert-NoLink $BackupPath
            Move-Item -LiteralPath $BackupPath -Destination "$BackupPath.restored-$stamp" -Force
        }
        catch {
            Write-Host "  [NOTE] Everything was put back, but the backup file couldn't be renamed, so it stays at ${BackupPath}: $($_.Exception.Message)" -ForegroundColor Yellow
        }
        Save-UndoneNote
        Add-HistoryEntry 'all' 'Undo all' "$total setting(s) changed by TweakHawk" 'Everything TweakHawk changed is back to how it was' 'put-back'
        Save-History
        Write-Host ''
        Write-Host '  Everything is back to how it was. Sign out and back in so visual changes show.' -ForegroundColor Green
    }
    else {
        $script:BackupEntries = $notRestored
        Save-Backup
        Add-HistoryEntry 'all' 'Undo all' "$total setting(s) changed by TweakHawk" "$($notRestored.Count) setting(s) still need putting back" 'failed'
        Save-History
        Write-Host ''
        Write-Host "  $($notRestored.Count) setting(s) still need restoring. They are kept in the backup file." -ForegroundColor Yellow
    }
}

# ===========================================================================
# 3. STARTUP APPS
#    Task Manager's Startup tab turns apps on/off with "StartupApproved"
#    registry values. First byte even (02) = enabled, odd (03) = disabled.
#    We use the same switch, so Task Manager shows exactly what we did and
#    you can turn any app back on there too.
# ===========================================================================

# Things we never offer to disable: security, audio, graphics and touchpad drivers.
$ProtectedStartup = '\b(SecurityHealth|Defender|MsMpEng|Realtek|RtkAud|RTHDVCPL|Nahimic|Waves|MaxxAudio|' +
                    'igfx|Intel|NVIDIA|NvBackend|AMD|Radeon|Synaptics|SynTP|ETD|Elan|ctfmon|' +
                    'Avast|AVG|Norton|McAfee|Bitdefender|Kaspersky|ESET|Malwarebytes|Sophos|Webroot|Avira|' +
                    'Trend Micro|TrendMicro|F-Secure|FSecure|WithSecure|G DATA|GDATA|Emsisoft|Comodo|Xcitium|ZoneAlarm|CrowdStrike|CSFalcon|SentinelOne|SentinelAgent)'

# Apps that are usually fine to start yourself when you need them.
# Matched as a whole word, so "Patriot" isn't Riot, "Ledger" isn't Edge,
# "ZoomIt" isn't Zoom and "Teamspeak" isn't Teams.
$UsuallySafeStartup = '\b(Discord|Steam|Epic|Spotify|OneDrive|Teams|Skype|Adobe|CCleaner|EADesktop|Origin|' +
                      'Battle\.net|Ubisoft|Opera|Chrome|Edge|Zoom|Slack|Dropbox|iCloud|iCloudServices|iCloudDrive|GoogleDrive|GoogleDriveFS|Riot|' +
                      'Overwolf|Wallpaper|uTorrent|qBittorrent|Cortana|Medal|Outplayed)\b'
# Look like the usually-safe names but may need to keep running: Steam Deck
# Tools drives the Deck's controls and fan. At the start of a word.
$NotUsuallySafeStartup = '\b(Steam Deck Tools|SteamDeckTools)'

# Startup apps that keep running in the background (sync, launchers, chat,
# RGB). Only a tag in the prompt: it never picks an app for you. Same list
# as the app's core/src/noise.rs.
$script:NoisyStartup = @('OneDrive', 'Teams', 'Dropbox', 'GoogleDrive', 'iCloud', 'Steam', 'Epic', 'EADesktop', 'Battle.net', 'Ubisoft', 'Riot', 'Overwolf', 'Discord', 'Spotify', 'Skype', 'Adobe', 'Creative Cloud', 'MicrosoftEdgeAutoLaunch', 'iCUE', 'Armoury', 'LGHUB', 'Razer', 'SteelSeries', 'NZXT', 'SignalRGB', 'Wallpaper')
function Test-NoisyStartup($Item) {
    $text = "$($Item.Name) $($Item.Command)"
    foreach ($w in $script:NoisyStartup) {
        if ($text.IndexOf($w, [StringComparison]::OrdinalIgnoreCase) -ge 0) { return $true }
    }
    return $false
}

function Get-StartupItems {
    $items = New-Object System.Collections.ArrayList
    $approvedBase = 'Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved'

    # Registry "Run" keys
    $runSources = @(
        @{ Scope = 'User';    Run = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Run';             Approved = "HKCU:\$approvedBase\Run" },
        @{ Scope = 'Machine'; Run = 'HKLM:\SOFTWARE\Microsoft\Windows\CurrentVersion\Run';             Approved = "HKLM:\$approvedBase\Run" },
        @{ Scope = 'Machine'; Run = 'HKLM:\SOFTWARE\WOW6432Node\Microsoft\Windows\CurrentVersion\Run'; Approved = "HKLM:\$approvedBase\Run32" }
    )
    foreach ($src in $runSources) {
        $key = Get-Item -LiteralPath $src.Run -ErrorAction SilentlyContinue
        if (-not $key) { continue }
        foreach ($name in $key.GetValueNames()) {
            if ([string]::IsNullOrEmpty($name)) { continue }
            [void]$items.Add([pscustomobject]@{ Name = $name; Command = [string]$key.GetValue($name); Scope = $src.Scope; Approved = $src.Approved })
        }
    }

    # Startup folders (shortcuts dropped into shell:startup)
    $folderSources = @(
        @{ Scope = 'User';    Folder = [Environment]::GetFolderPath('Startup');       Approved = "HKCU:\$approvedBase\StartupFolder" },
        @{ Scope = 'Machine'; Folder = [Environment]::GetFolderPath('CommonStartup'); Approved = "HKLM:\$approvedBase\StartupFolder" }
    )
    foreach ($src in $folderSources) {
        if ([string]::IsNullOrEmpty($src.Folder) -or -not (Test-Path -LiteralPath $src.Folder)) { continue }
        foreach ($file in Get-ChildItem -LiteralPath $src.Folder -File -ErrorAction SilentlyContinue) {
            if ($file.Name -eq 'desktop.ini') { continue }
            [void]$items.Add([pscustomobject]@{ Name = $file.Name; Command = $file.FullName; Scope = $src.Scope; Approved = $src.Approved })
        }
    }

    # Work out which are enabled, protected or usually safe.
    foreach ($item in $items) {
        $state = Get-RegValue -Path $item.Approved -Name $item.Name
        $enabled = $true
        if ($state -is [byte[]] -and $state.Length -ge 1) { $enabled = (($state[0] -band 1) -eq 0) }
        $text = "$($item.Name) $($item.Command)"
        $item | Add-Member -NotePropertyName Enabled     -NotePropertyValue $enabled
        # TweakHawk's own "Start with Windows" line is switched in the app, never offered here.
        $isTweakHawk = ($item.Scope -eq 'User') -and ($item.Name -eq 'FrameForge') -and ($item.Command -match '(?i)\\(tweakhawk|frameforge)\.exe"?(\s|$)')
        $item | Add-Member -NotePropertyName Protected   -NotePropertyValue (($text -match $ProtectedStartup) -or $isTweakHawk)
        $item | Add-Member -NotePropertyName UsuallySafe -NotePropertyValue (($text -match $UsuallySafeStartup) -and -not ($text -match $NotUsuallySafeStartup))
    }
    return , $items.ToArray()
}

function Disable-StartupItem($Item) {
    # 03 00 00 00 + the time it was disabled (8 bytes), same as Task Manager.
    $time = [BitConverter]::GetBytes((Get-Date).ToFileTime())
    $bytes = [byte[]](@(3, 0, 0, 0) + $time)
    Set-RegValue -Path $Item.Approved -Name $Item.Name -Value $bytes -Kind 'Binary'
}

# ===========================================================================
# 3b. SCHEDULED TASKS (other companies' only, the same rules as TweakHawk)
#    Only tasks you say y to are turned off, and -Undo only turns them back
#    on. Nothing is ever deleted, created, run or stopped.
# ===========================================================================

# Never offered, on top of $ProtectedStartup: anywhere in the task's folder,
# name or program, or (the short ones) at the start of a word.
# Security suites too, anywhere ("AutoUpdateMalwarebytes"); ESET and AVG are
# too short for that, so they stay word-start only in $ProtectedStartup.
$script:ProtectedTask = '(Antivirus|Security|Firewall|Backup|Driver|Firmware|Recovery|Restore|BitLocker|AntiCheat|BattlEye|BEService|Vanguard|FACEIT|PunkBuster|EdgeUpdate|TrendMicro|Trend Micro|F-Secure|WithSecure|GDATA|G DATA|Emsisoft|Comodo|Xcitium|ZoneAlarm|CrowdStrike|SentinelOne|Sophos|Malwarebytes|Webroot|Avast|Avira)'
$script:ProtectedTaskWord = '\b(BIOS|TPM|VPN|EAC|vgc|AV)'
$script:MaxTaskOffer = 40
# Characters a task's folder or name may not have: control characters,
# wildcards, quotes and the like.
$script:BadTaskChar = '[\x00-\x1f\x7f-\x9f*?\[\]"`$]'

# A folder and name this script may turn off and back on: a folder that
# starts and ends with \, not Windows' own, and a plain name.
function Test-TaskIdOk([string]$Path, [string]$Name) {
    $full = "$Path$Name"
    if ($full.Length -eq 0 -or $full.Length -gt 512) { return $false }
    if (-not $Path.StartsWith('\') -or -not $Path.EndsWith('\') -or $Path.Contains('\\')) { return $false }
    if ($Path -match $script:BadTaskChar -or $Name -match $script:BadTaskChar) { return $false }
    if ([string]::IsNullOrWhiteSpace($Name) -or $Name -ne $Name.Trim() -or $Name.Contains('\')) { return $false }
    if ($Path.StartsWith('\Microsoft\', [StringComparison]::OrdinalIgnoreCase)) { return $false }
    return $true
}

# One of Windows' own programs (cmd, rundll32, PowerShell...), or one with
# no folder, so the script can't tell what the task does.
function Test-WindowsProgram([string]$Exe) {
    # Invariant and ordinal, so a Turkish Windows (where I lowers to a dotless
    # i) still sees C:\WINDOWS as Windows' folder.
    $lower = $Exe.Trim().ToLowerInvariant().Replace('/', '\')
    if (-not $lower.Contains('\')) { return $true }
    foreach ($start in @('%windir%\', '%systemroot%\', '%systemdrive%\windows\')) {
        if ($lower.StartsWith($start, [StringComparison]::OrdinalIgnoreCase)) { return $true }
    }
    return ($lower.Length -ge 11 -and $lower[1] -eq ':' -and $lower.Substring(2, 9).Equals('\windows\', [StringComparison]::OrdinalIgnoreCase))
}

# The tasks the fix offers: on now, not Windows' own, not protected, running
# a program outside Windows' folder. At most $script:MaxTaskOffer.
function Get-TaskOffer {
    $offer = New-Object System.Collections.ArrayList
    foreach ($t in @(Get-ScheduledTask -ErrorAction Stop | Where-Object { -not ([string]$_.TaskPath).StartsWith('\Microsoft\', [StringComparison]::OrdinalIgnoreCase) })) {
        if ($offer.Count -ge $script:MaxTaskOffer) { break }
        $state = [string]$t.State
        if ($state -ne 'Ready' -and $state -ne 'Running') { continue }
        $a = @($t.Actions | Where-Object { $_.Execute }) | Select-Object -First 1
        $exe = if ($a) { ([string]$a.Execute).Trim().Trim('"') } else { '' }
        if ([string]::IsNullOrWhiteSpace($exe) -or (Test-WindowsProgram $exe)) { continue }
        $path = [string]$t.TaskPath
        $name = [string]$t.TaskName
        $text = "$name $path $exe"
        if ($text -match $ProtectedStartup -or $text -match $script:ProtectedTask -or $text -match $script:ProtectedTaskWord) { continue }
        if (-not (Test-TaskIdOk $path $name)) { continue }
        [void]$offer.Add([pscustomobject]@{ Path = $path; Name = $name; Exe = $exe })
    }
    return , $offer.ToArray()
}

# The one task with exactly this folder and name (an empty list when it's gone).
function Find-OneTask([string]$Path, [string]$Name) {
    return , @(Get-ScheduledTask -TaskPath $Path -ErrorAction SilentlyContinue | Where-Object { $_.TaskPath -eq $Path -and $_.TaskName -eq $Name })
}

# Saves the task as on to the backup, then turns it off and reads it back.
function Disable-ThirdPartyTask([string]$Path, [string]$Name) {
    if (-not (Test-TaskIdOk $Path $Name)) { throw 'that is not a task this script turns off' }
    $found = Find-OneTask $Path $Name
    if ($found.Count -ne 1) { throw 'Task Scheduler has no single task by that name' }
    if ([string]$found[0].State -eq 'Disabled') { throw 'it is already off' }
    $id = "task|$Path$Name"
    if (-not $script:BackupIds.ContainsKey($id)) {
        [void]$script:BackupEntries.Add([pscustomobject]@{ Id = $id; Type = 'ScheduledTask'; Path = $Path; Name = $Name; Existed = $true; Kind = 'Enabled'; Value = 1 })
        $script:BackupIds[$id] = $true
        Save-Backup   # write the backup to disk BEFORE the change happens
    }
    $null = $found[0] | Disable-ScheduledTask -ErrorAction Stop
    $now = Find-OneTask $Path $Name
    if ($now.Count -ne 1 -or [string]$now[0].State -ne 'Disabled') { throw 'Task Scheduler still shows it as on' }
}

# ===========================================================================
# 4. TEMP FILES (your own user temp folder only)
#    We walk the folder ourselves and skip links/junctions, so the cleanup can
#    never wander outside the temp folder.
# ===========================================================================

function Get-SafeTempRoot { return Get-SafeLocalRoot 'Temp' }

# One folder right under your app data folder (Temp, CrashDumps), after the
# same checks as the app's temp::safe_local_root.
function Get-SafeLocalRoot([string]$Sub) {
    # We use your app data folder's Temp (your normal user temp folder)
    # instead of %TEMP%, because %TEMP% is sometimes a short "NAME~1" path
    # that is hard to check safely. Both folders are asked of Windows itself,
    # not read from the LOCALAPPDATA and USERPROFILE settings, which any
    # program you run can change.
    if ($Sub -notmatch '^[A-Za-z]+$') { return $null }
    $localDir = [Environment]::GetFolderPath('LocalApplicationData')
    $profileDir = [Environment]::GetFolderPath('UserProfile')
    if ([string]::IsNullOrEmpty($localDir) -or [string]::IsNullOrEmpty($profileDir)) { return $null }
    $localDir = $localDir.TrimEnd('\')
    $temp = Join-Path $localDir $Sub
    if (-not (Test-Path -LiteralPath $temp -PathType Container)) { return $null }
    $localItem = Get-Item -LiteralPath $localDir -Force
    $item = Get-Item -LiteralPath $temp -Force
    # A junction or link here would point the cleanup at another folder.
    if ($item.Attributes -band [IO.FileAttributes]::ReparsePoint) { return $null }
    if ($localItem.Attributes -band [IO.FileAttributes]::ReparsePoint) { return $null }
    $full = $item.FullName.TrimEnd('\')
    $profileDir = $profileDir.TrimEnd('\')
    # Must be inside your user profile...
    if (-not $full.StartsWith($profileDir + '\', [StringComparison]::OrdinalIgnoreCase)) { return $null }
    # ...and be exactly %LOCALAPPDATA%\<Sub>, not any folder by that name.
    if (-not [string]::Equals($full, $localItem.FullName.TrimEnd('\') + '\' + $Sub, [StringComparison]::OrdinalIgnoreCase)) { return $null }
    return $full
}

# Right before a delete: every folder from the temp folder down to the file
# must still be a real folder, not a link or junction, and the file itself a
# plain file. A program can swap a folder for a junction after the walk, and
# a delete through it would land somewhere else. (GetAttributes looks at a
# link itself, never where it points.) The app goes further and deletes
# through the open file; this narrows the gap as far as plain PowerShell can.
function Test-TempPathStillPlain([string]$Root, [string]$Path) {
    $rootDir = $Root.TrimEnd('\')
    if (-not $Path.StartsWith($rootDir + '\', [StringComparison]::OrdinalIgnoreCase)) { return $false }
    $parts = $Path.Substring($rootDir.Length + 1).Split('\')
    foreach ($part in $parts) {
        if ($part -eq '' -or $part -eq '.' -or $part -eq '..') { return $false }
    }
    $dirs = New-Object System.Collections.ArrayList
    [void]$dirs.Add($rootDir)
    $at = $rootDir
    for ($i = 0; $i -lt $parts.Count - 1; $i++) {
        $at = $at + '\' + $parts[$i]
        [void]$dirs.Add($at)
    }
    $link = [IO.FileAttributes]::ReparsePoint
    $folder = [IO.FileAttributes]::Directory
    foreach ($dir in $dirs) {
        try { $attr = [System.IO.File]::GetAttributes($dir) } catch { return $false }
        if (($attr -band $link) -or -not ($attr -band $folder)) { return $false }
    }
    try { $attr = [System.IO.File]::GetAttributes($Path) } catch { return $false }
    if (($attr -band $link) -or ($attr -band $folder)) { return $false }
    return $true
}

# Deletes one file Get-OldTempFiles found, after Test-TempPathStillPlain and
# a fresh look at its age. The read-only mark is only cleared after those
# checks. True if it's gone.
function Remove-OldTempFile([string]$Root, [string]$Path, [datetime]$Cutoff) {
    if (-not (Test-TempPathStillPlain -Root $Root -Path $Path)) { return $false }
    $info = New-Object System.IO.FileInfo($Path)
    if (-not $info.Exists -or $info.LastWriteTime -ge $Cutoff -or $info.CreationTime -ge $Cutoff) { return $false }
    $attr = $info.Attributes
    $readOnly = [bool]($attr -band [IO.FileAttributes]::ReadOnly)
    if ($readOnly) {
        [System.IO.File]::SetAttributes($Path, [IO.FileAttributes]([int]$attr -band (-bnot [int][IO.FileAttributes]::ReadOnly)))
    }
    try { [System.IO.File]::Delete($Path) }
    catch {
        # Still there (often an open app is using it): put the mark back.
        if ($readOnly) { try { [System.IO.File]::SetAttributes($Path, $attr) } catch { } }
        return $false
    }
    return (-not [System.IO.File]::Exists($Path))
}

function Get-OldTempFiles([string]$Root) {
    # Only files made AND last changed more than 1 day ago (not in use). A
    # file unpacked or copied today can carry an old "changed" time.
    $cutoff = (Get-Date).AddDays(-1)
    $found = New-Object System.Collections.ArrayList
    $stack = New-Object System.Collections.Stack
    $stack.Push($Root)
    while ($stack.Count -gt 0) {
        $dir = $stack.Pop()
        foreach ($entry in Get-ChildItem -LiteralPath $dir -Force -ErrorAction SilentlyContinue) {
            if ($entry.Attributes -band [IO.FileAttributes]::ReparsePoint) { continue }   # skip links
            if ($entry.PSIsContainer) { $stack.Push($entry.FullName) }
            elseif ($entry.LastWriteTime -lt $cutoff -and $entry.CreationTime -lt $cutoff) { [void]$found.Add($entry) }
        }
    }
    return , $found.ToArray()
}

# Deletes the old files under a checked folder, each checked again right
# before it goes. Returns @(deleted, freed bytes, left).
function Remove-OldFilesUnder([string]$Root) {
    $deleted = 0; $freed = 0; $left = 0
    $cutoff = (Get-Date).AddDays(-1)
    foreach ($f in Get-OldTempFiles $Root) {
        $gone = $false
        try { $gone = Remove-OldTempFile -Root $Root -Path $f.FullName -Cutoff $cutoff } catch { $gone = $false }
        if ($gone) { $deleted++; $freed += $f.Length }
        else { $left++ }   # in use, locked, or no longer safe: leave it alone
    }
    return @($deleted, $freed, $left)
}

# 840 MB, 2.4 GB: the same words as the app's cleanup::size_words.
function Format-Size([double]$Bytes) {
    if ($Bytes -ge 1GB) {
        $gb = [math]::Round($Bytes / 1GB, 1, [MidpointRounding]::AwayFromZero)
        if ($gb -eq [math]::Floor($gb)) { return ('{0:0} GB' -f $gb) }
        return ('{0:0.0} GB' -f $gb).Replace(',', '.')
    }
    return ('{0:N0} MB' -f [math]::Max(1, [math]::Round($Bytes / 1MB, [MidpointRounding]::AwayFromZero)))
}

# What's in the Recycle Bin on every drive (Windows' SHQueryRecycleBin), or
# $null if Windows wouldn't say. Read only.
function Get-RecycleBin {
    try {
        if (-not ('TweakHawk.NativeRecycle' -as [type])) {
            $sig = @'
[StructLayout(LayoutKind.Sequential, Pack = 8)] public struct Info { public uint Size; public long Bytes; public long Items; }
[DllImport("shell32.dll", CharSet = CharSet.Unicode)] public static extern int SHQueryRecycleBinW(string root, ref Info info);
'@
            Add-Type -Namespace TweakHawk -Name NativeRecycle -MemberDefinition $sig -ErrorAction Stop
        }
        $info = New-Object 'TweakHawk.NativeRecycle+Info'
        $info.Size = [uint32][Runtime.InteropServices.Marshal]::SizeOf($info)
        if ([TweakHawk.NativeRecycle]::SHQueryRecycleBinW($null, [ref]$info) -lt 0) { return $null }
        if ($info.Bytes -lt 0 -or $info.Items -lt 0) { return $null }
        return [pscustomobject]@{ Bytes = [long]$info.Bytes; Items = [long]$info.Items }
    }
    catch { return $null }
}

# ===========================================================================
# 5. THE SCAN (read-only)
#    Each section adds one or more checks. Every section has its own
#    try/catch, so one thing failing never stops the whole scan.
# ===========================================================================

# --- USB hub power saving ----------------------------------------------------
# Device Manager's "Allow the computer to turn off this device to save power"
# box on the USB hubs a mouse, keyboard or receiver is on. Read through WMI's
# MSPower_DeviceEnable, never the Enum registry keys. Same rules as the app's
# core/src/usb.rs.
$script:HubServices = @('usbhub', 'usbhub3', 'iusb3hub', 'amdhub3', 'nusb3hub', 'asmthub3')
$script:HubPowerSource = "Read from Device Manager's Power Management setting for each hub (root\wmi MSPower_DeviceEnable)"
$script:HubBox = 'Allow the computer to turn off this device to save power'
# Case types, as in the app's core/src/device.rs.
$script:PortableChassis = @(8, 9, 10, 11, 14, 30, 31, 32)
$script:DesktopChassis = @(3, 4, 5, 6, 7, 13, 15, 16, 17, 23, 24, 35, 36)

# Windows says this is a desktop: a desktop case type, no laptop one, no battery.
function Test-KnownDesktop {
    $types = @()
    try { $types = @(Get-CimInstance Win32_SystemEnclosure -ErrorAction Stop | ForEach-Object { $_.ChassisTypes } | ForEach-Object { [int]$_ }) } catch { return $false }
    $battery = $null
    try { $battery = Get-CimInstance Win32_Battery -ErrorAction Stop } catch { return $false }
    if ($null -ne $battery) { return $false }
    if (@($types | Where-Object { $script:PortableChassis -contains $_ }).Count -gt 0) { return $false }
    return (@($types | Where-Object { $script:DesktopChassis -contains $_ }).Count -gt 0)
}

# The device id inside an InstanceName: without its _0 ending.
function Get-HubDeviceId([string]$Instance) {
    if ($Instance -match '^(.+)_[0-9]{1,3}$') { return $Matches[1] }
    return $null
}

# The only InstanceName shape the fix and -Undo may touch: USB\ROOT_HUB... or
# USB\VID_xxxx&PID_xxxx..., plain characters, and the _0 ending. The backup
# file can be edited by any program, so -Undo checks this before writing.
function Test-HubInstanceOk([string]$Instance) {
    if ([string]::IsNullOrEmpty($Instance) -or $Instance.Length -gt 200) { return $false }
    if ($Instance -cnotmatch '^[A-Za-z0-9\\&_.\-]+$') { return $false }
    $id = Get-HubDeviceId $Instance
    if ([string]::IsNullOrEmpty($id)) { return $false }
    $parts = $id.ToUpperInvariant().Split('\')
    if ($parts.Count -ne 3 -or $parts[0] -cne 'USB' -or $parts[2].Length -eq 0) { return $false }
    return ($parts[1].StartsWith('ROOT_HUB') -or ($parts[1].StartsWith('VID_') -and $parts[1].Contains('&PID_')))
}

# A USB hub, a controller's root hub included.
function Test-UsbHubNode($Dev) {
    if ($null -eq $Dev) { return $false }
    $id = ([string]$Dev.InstanceId).ToLowerInvariant()
    if (-not $id.StartsWith('usb\')) { return $false }
    if ($id.StartsWith('usb\root_hub')) { return $true }
    if ($script:HubServices -contains ([string]$Dev.Service).ToLowerInvariant()) { return $true }
    $name = ([string]$Dev.FriendlyName).ToLowerInvariant()
    return (([string]$Dev.Class) -eq 'USB' -and $name.Contains('hub') -and -not $name.Contains('controller'))
}

# Asked once per device: input devices share most of their hubs.
$script:PnpParents = @{}
function Get-PnpParentId([string]$Id) {
    $key = $Id.ToUpperInvariant()
    if ($script:PnpParents.ContainsKey($key)) { return $script:PnpParents[$key] }
    $parent = ''
    try { $parent = [string](Get-PnpDeviceProperty -InstanceId $Id -KeyName 'DEVPKEY_Device_Parent' -ErrorAction Stop).Data } catch { $parent = '' }
    $script:PnpParents[$key] = $parent
    return $parent
}

# Every hub between each USB mouse, keyboard or receiver and its root hub,
# once each. Bluetooth and PS/2 devices have none. Read only.
function Get-InputHubs {
    $script:PnpParents = @{}
    $all = @{}
    foreach ($d in @(Get-PnpDevice -PresentOnly -ErrorAction Stop)) { $all[([string]$d.InstanceId).ToUpperInvariant()] = $d }
    $hubs = New-Object System.Collections.ArrayList
    foreach ($d in @($all.Values)) {
        if (@('Mouse', 'Keyboard') -notcontains [string]$d.Class) { continue }
        $chain = New-Object System.Collections.ArrayList
        $id = [string]$d.InstanceId
        $viaBluetooth = $false
        for ($n = 0; $n -lt 16; $n++) {
            $parent = Get-PnpParentId $id
            if ([string]::IsNullOrEmpty($parent)) { break }
            $node = $all[$parent.ToUpperInvariant()]
            if ($null -eq $node) { break }
            if ($parent -match '^(?i)BTH' -or ([string]$node.Class) -eq 'Bluetooth') { $viaBluetooth = $true; break }
            [void]$chain.Add($node)
            if (([string]$node.InstanceId) -match '^(?i)USB\\ROOT_HUB') { break }
            $id = $parent
        }
        if ($viaBluetooth) { continue }
        $holder = [string]$d.FriendlyName
        if ([string]::IsNullOrEmpty($holder)) { $holder = [string]$d.Class }
        foreach ($node in $chain) {
            if (-not (Test-UsbHubNode $node)) { continue }
            $hid = [string]$node.InstanceId
            $hub = $hubs | Where-Object { $_.Id -eq $hid } | Select-Object -First 1
            if ($null -eq $hub) {
                $name = [string]$node.FriendlyName
                if ([string]::IsNullOrEmpty($name)) { $name = 'USB hub' }
                $hub = [pscustomobject]@{ Id = $hid; Name = $name; Holds = (New-Object System.Collections.ArrayList); Instance = $null; State = 'Unknown'; Reason = 'Not read yet' }
                [void]$hubs.Add($hub)
            }
            if ($hub.Holds -notcontains $holder) { [void]$hub.Holds.Add($holder) }
        }
    }
    return , $hubs
}

# Fills in each hub's box from MSPower_DeviceEnable. A hub with no row, or
# no clear answer, is Unknown: never guessed Off.
function Read-HubPower($Hubs) {
    $rows = $null
    $why = ''
    try { $rows = @(Get-CimInstance -Namespace 'root\wmi' -ClassName 'MSPower_DeviceEnable' -ErrorAction Stop) } catch { $why = $_.Exception.Message }
    foreach ($h in $Hubs) {
        $h.Instance = $null
        if ($null -eq $rows) { $h.State = 'Unknown'; $h.Reason = "Couldn't verify: $why"; continue }
        $found = @($rows | Where-Object { (Get-HubDeviceId ([string]$_.InstanceName)) -eq $h.Id })
        if ($found.Count -eq 0) { $h.State = 'Unknown'; $h.Reason = "Couldn't verify: Windows lists no power setting for this hub"; continue }
        if ($found.Count -gt 1) { $h.State = 'Unknown'; $h.Reason = "Couldn't verify: Windows lists this hub's power setting more than once"; continue }
        $h.Instance = [string]$found[0].InstanceName
        if ($found[0].Enable -eq $true) { $h.State = 'On' }
        elseif ($found[0].Enable -eq $false) { $h.State = 'Off' }
        else { $h.State = 'Unknown'; $h.Reason = "Couldn't verify: Windows gave no answer for this hub" }
    }
}

# What WMI shows now for one InstanceName: $true is ticked, $null unknown.
function Get-HubEnable([string]$Instance) {
    $rows = @()
    try { $rows = @(Get-CimInstance -Namespace 'root\wmi' -ClassName 'MSPower_DeviceEnable' -ErrorAction Stop | Where-Object { $_.InstanceName -eq $Instance }) } catch { return $null }
    if ($rows.Count -ne 1) { return $null }
    if ($rows[0].Enable -eq $true) { return $true }
    if ($rows[0].Enable -eq $false) { return $false }
    return $null
}

# Ticks or unticks the box on each InstanceName. A name Windows doesn't list
# exactly once stops it before anything is written.
function Set-HubEnable([string[]]$Instances, [bool]$Enable) {
    foreach ($i in $Instances) { if (-not (Test-HubInstanceOk $i)) { throw "$i isn't a USB hub this script changes, so it was left alone" } }
    $all = @(Get-CimInstance -Namespace 'root\wmi' -ClassName 'MSPower_DeviceEnable' -ErrorAction Stop)
    $rows = New-Object System.Collections.ArrayList
    foreach ($i in $Instances) {
        $m = @($all | Where-Object { $_.InstanceName -eq $i })
        if ($m.Count -ne 1) { throw "Windows lists no power setting for $i" }
        [void]$rows.Add($m[0])
    }
    foreach ($r in $rows) { Set-CimInstance -InputObject $r -Property @{ Enable = $Enable } -ErrorAction Stop }
}

# The hub an Undo entry points at must be plugged in and listed as a USB hub now.
function Assert-LiveHub([string]$Instance) {
    $id = Get-HubDeviceId $Instance
    $dev = $null
    try { $dev = Get-PnpDevice -InstanceId $id -PresentOnly -ErrorAction Stop | Select-Object -First 1 } catch { $dev = $null }
    if ($null -eq $dev) { throw "that hub isn't plugged in right now. Plug it back in and run -Undo again" }
    if (-not (Test-UsbHubNode $dev)) { throw "Windows doesn't list that device as a USB hub, so it was left alone" }
}

function Invoke-Scan {
    $checks = New-Object System.Collections.ArrayList
    $scan = [ordered]@{}
    $build = [Environment]::OSVersion.Version.Build
    $scan.IsWin11 = ($build -ge 22000)

    $battery = $null
    try { $battery = Get-CimInstance Win32_Battery -ErrorAction Stop } catch { }
    $scan.IsLaptop = ($null -ne $battery)

    # --- CPU name (the power plan and Game Bar checks need it) ------------
    try { $scan.CpuName = (Get-CimInstance Win32_Processor -ErrorAction Stop | Select-Object -First 1).Name.Trim() } catch { $scan.CpuName = 'Unknown CPU' }
    # Ryzen chips with 3D V-Cache on one of two core groups. AMD's driver
    # parks the other group in games, but only on Balanced with Game Bar on.
    $scan.DualX3D = $scan.CpuName -match '(?i)(?<![A-Za-z0-9])(7900X3D|7950X3D|9900X3D|9950X3D|7945HX3D|9955HX3D)(?![A-Za-z0-9])'

    # --- Power plan -------------------------------------------------------
    $guidRx = '[0-9a-fA-F]{8}-[0-9a-fA-F]{4}-[0-9a-fA-F]{4}-[0-9a-fA-F]{4}-[0-9a-fA-F]{12}'
    $highPerfGuid = '8c5e7fda-e8bf-4a96-9a85-a6e23a8c635c'
    $ultimateGuid = 'e9a42b02-d5df-448d-aa00-03f14749eb61'
    $scan.PowerTarget = $null
    try {
        $plans = @()
        foreach ($line in (& $script:PowerCfg /list)) {
            $m = [regex]::Match($line, $guidRx)
            if ($m.Success) {
                $nameMatch = [regex]::Match($line, '\(([^)]*)\)')
                $plans += [pscustomobject]@{ Guid = $m.Value.ToLower(); Name = $nameMatch.Groups[1].Value }
            }
        }
        $activeGuid = [regex]::Match((& $script:PowerCfg /getactivescheme | Out-String), $guidRx).Value.ToLower()
        # No plan id means nothing to go back to, so no power fix is offered.
        if ($activeGuid -notmatch "^$guidRx$") { throw "Windows didn't say which power plan is active" }
        $active = $plans | Where-Object { $_.Guid -eq $activeGuid } | Select-Object -First 1
        $scan.ActivePowerGuid = $activeGuid
        $scan.ActivePowerName = if ($active) { $active.Name } else { $activeGuid }

        # Ultimate Performance copies get a new GUID, so we also match by name.
        $ultimate = $plans | Where-Object { $_.Guid -eq $ultimateGuid -or $_.Name -match 'Ultimate' } | Select-Object -First 1
        $highPerf = $plans | Where-Object { $_.Guid -eq $highPerfGuid -or $_.Name -match '^High performance$' } | Select-Object -First 1
        # Same as the app: on a laptop or a PC with a battery, High performance
        # only, never Ultimate (it keeps everything awake).
        if ($ultimate -and -not $scan.IsLaptop) { $scan.PowerTarget = $ultimate } elseif ($highPerf) { $scan.PowerTarget = $highPerf }

        $balancedGuid = '381b4222-f694-41f0-9685-ff5bb260df2e'
        if ($scan.DualX3D) {
            # Never pushed to High performance: it stops AMD's core parking.
            $scan.PowerTarget = $null
            if ($activeGuid -eq $balancedGuid) {
                $checks.Add((New-Check 'Power plan' 'Good' "$($scan.ActivePowerName) is active, which AMD's X3D driver needs" 0 '')) | Out-Null
            }
            else {
                $checks.Add((New-Check 'Power plan' 'Warn' "$($scan.ActivePowerName) is active" 4 "On your Ryzen X3D chip, AMD's driver only steers games to the cores with 3D V-Cache on Balanced. Pick Balanced in Windows' power settings yourself.")) | Out-Null
            }
        }
        else {
            # Only Balanced and Power saver (by id, so any language) count as
            # slow. Any other plan (High performance, Ultimate, a PC maker's or
            # a custom one) is left as it is, with no fix offered.
            $saverGuid = 'a1841308-3bcb-4da5-9e48-79c6bbc64b3c'
            $isSlow = ($activeGuid -eq $balancedGuid) -or ($activeGuid -eq $saverGuid)
            if (-not $isSlow) {
                $checks.Add((New-Check 'Power plan' 'Good' "$($scan.ActivePowerName) is active" 0 '')) | Out-Null
                $scan.PowerTarget = $null
            }
            elseif ($scan.PowerTarget) {
                $checks.Add((New-Check 'Power plan' 'Bad' "$($scan.ActivePowerName) is active, CPU may clock down mid-game" 15 "Switch to $($scan.PowerTarget.Name) (fix available)")) | Out-Null
            }
            else {
                $tip = 'No High Performance plan here. Use Settings > System > Power > Power mode > Best performance.'
                # Speed comes from the Power mode slider here, which the
                # script doesn't read, so no points off.
                $checks.Add((New-Check 'Power plan' 'Info' "$($scan.ActivePowerName) is active, the only plan here" 0 $tip)) | Out-Null
            }
        }
    }
    catch { $checks.Add((New-Check 'Power plan' 'Info' "Could not read: $($_.Exception.Message)" 0 '')) | Out-Null }

    # --- Game Mode --------------------------------------------------------
    # Missing value means Windows' default: on from Windows 10 1903.
    $gm = Get-GameModeState (Read-RegSetting 'HKCU:\Software\Microsoft\GameBar' 'AutoGameModeEnabled') $build
    $scan.GameModeOff = ($gm.State -eq 'Off')
    if ($gm.State -eq 'Unknown') {
        $checks.Add((New-UnknownCheck 'Game Mode' $gm)) | Out-Null
    }
    elseif ($scan.GameModeOff) {
        $gmTip = if ($scan.DualX3D) { "Turn it on so Windows puts your game first. AMD's X3D driver also needs it to spot games (fix available)" } else { 'Turn it on so Windows puts your game first (fix available)' }
        $checks.Add((New-Check 'Game Mode' 'Bad' 'Off' 10 $gmTip $gm)) | Out-Null
    }
    else {
        $checks.Add((New-Check 'Game Mode' 'Good' 'On' 0 '' $gm)) | Out-Null
    }

    # --- Xbox Game Bar capture (Game DVR) ----------------------------------
    # A policy that turns capture off wins; the machine's before your own.
    $dvrPath = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\GameDVR'
    $policy = Read-RegSetting 'HKLM:\SOFTWARE\Policies\Microsoft\Windows\GameDVR' 'AllowGameDVR'
    if ($null -eq $policy.Value) { $policy = Read-RegSetting 'HKCU:\Software\Policies\Microsoft\Windows\GameDVR' 'AllowGameDVR' }
    $cap = Get-CaptureState (Read-RegSetting $dvrPath 'AppCaptureEnabled') (Read-RegSetting 'HKCU:\System\GameConfigStore' 'GameDVR_Enabled') $policy
    $recording = Get-RecordingState (Read-RegSetting $dvrPath 'HistoricalCaptureEnabled') $cap
    $scan.DvrOn = ($cap.State -eq 'On')
    if ($cap.State -eq 'Unknown') {
        $checks.Add((New-UnknownCheck 'Game Bar capture' $cap)) | Out-Null
    }
    elseif ($scan.DvrOn -and $recording.State -eq 'On') {
        $checks.Add((New-Check 'Game Bar capture' 'Bad' 'Background recording is ON (records your games all the time)' 10 'Turn off Game Bar capture (fix available)' $recording)) | Out-Null
    }
    elseif ($scan.DvrOn) {
        $checks.Add((New-Check 'Game Bar capture' 'Warn' 'Capture is enabled' 4 'Turn off Game Bar capture if you record with something else (fix available)' $cap)) | Out-Null
    }
    else {
        $checks.Add((New-Check 'Game Bar capture' 'Good' 'Off' 0 '' $cap)) | Out-Null
    }

    # --- Hardware-accelerated GPU scheduling (read only, we never change it)
    $hags = Get-GpuSchedulingState (Read-RegSetting 'HKLM:\SYSTEM\CurrentControlSet\Control\GraphicsDrivers' 'HwSchMode')
    if ($hags.State -eq 'On') {
        $checks.Add((New-Check 'GPU scheduling' 'Good' 'Hardware-accelerated GPU scheduling is on' 0 '' $hags)) | Out-Null
    }
    elseif ($hags.State -eq 'Off') {
        $checks.Add((New-Check 'GPU scheduling' 'Warn' 'Supported but off' 3 'Settings > System > Display > Graphics > Change default graphics settings. Test fps both ways.' $hags)) | Out-Null
    }
    else {
        $checks.Add((New-UnknownCheck 'GPU scheduling' $hags)) | Out-Null
    }

    # --- Fast Startup and uptime (read only; turning it off is optional) ---
    $fast = Get-FastStartupNow
    # A policy that requires Fast Startup wins over the local switch, so the
    # fix isn't offered then: turning off the local switch would change nothing.
    $fastRequired = ($fast.State -eq 'On' -and $fast.Source -eq $script:FastStartupRequired)
    $scan.FastStartupOn = ($fast.State -eq 'On' -and -not $fastRequired)
    if ($fastRequired) {
        $checks.Add((New-Check 'Fast Startup' 'Info' 'On, required by a policy on this PC' 0 'A policy on this PC (Require use of fast startup) keeps Fast Startup on, so this script leaves it alone. Whoever manages this PC can change it. Restart always does a full, clean start.' $fast)) | Out-Null
    }
    elseif ($scan.FastStartupOn) {
        $checks.Add((New-Check 'Fast Startup' 'Info' 'Fast Startup is on' 0 "Shut down saves Windows' core and drivers to disk so your PC starts faster. Restart always does a full, clean start. This script can turn it off (optional fix, needs admin)." $fast)) | Out-Null
    }
    elseif ($fast.State -eq 'Off') {
        $fastDetail = if ($fast.Source -match 'hibernation') { 'Off, because hibernation is off' } else { 'Fast Startup is off' }
        $checks.Add((New-Check 'Fast Startup' 'Info' $fastDetail 0 '' $fast)) | Out-Null
    }
    else {
        $checks.Add((New-UnknownCheck 'Fast Startup' $fast)) | Out-Null
    }
    $uptimeMs = Get-UptimeMs
    if ($null -ne $uptimeMs) {
        $uptimeTip = ''
        if ([long][math]::Floor($uptimeMs / 86400000) -ge 7) {
            $uptimeTip = if ($fastRequired) {
                "With Fast Startup on, Shut down doesn't fully restart Windows: it saves Windows' core and drivers and loads them back, so this keeps counting. Restart gives a clean start."
            } elseif ($scan.FastStartupOn) {
                "With Fast Startup on, Shut down doesn't fully restart Windows: it saves Windows' core and drivers and loads them back, so this keeps counting. Restart gives a clean start, or turn off Fast Startup below."
            } else { 'A Restart now and then gives Windows and your drivers a clean start.' }
        }
        $checks.Add((New-Check 'Uptime' 'Info' "Running for $(Format-Uptime $uptimeMs), as Windows counts it" 0 $uptimeTip)) | Out-Null
    }

    # --- Delivery Optimization: sharing updates with other PCs (read only) -
    # Turning sharing off never stops Windows Update. A policy is left alone.
    $dlv = Get-DeliveryNow
    $dlvManaged = ($dlv.Source -eq $script:DoFromPolicy)
    $scan.DeliverySharingOn = ($dlv.State -eq 'On' -and -not $dlvManaged)
    if ($dlv.State -eq 'Unknown') {
        $checks.Add((New-UnknownCheck 'Delivery Optimization' $dlv)) | Out-Null
    }
    elseif ($dlvManaged) {
        $dlvDetail = if ($dlv.State -eq 'On') { 'Sharing updates with other PCs, set by a policy' } else { 'Not sharing updates with other PCs, set by a policy' }
        $checks.Add((New-Check 'Delivery Optimization' 'Info' $dlvDetail 0 'A policy on this PC decides how Windows shares updates, so this script leaves it alone. Whoever manages this PC can change it.' $dlv)) | Out-Null
    }
    elseif ($dlv.State -eq 'On') {
        $dlvDetail = switch ($dlv.Mode) {
            2 { 'Sharing updates with a group of PCs' }
            3 { 'Sharing updates with PCs on your network and the internet' }
            1 { 'Sharing updates with PCs on your local network' }
            default { "Sharing updates with PCs on your local network (Windows' default)" }
        }
        $checks.Add((New-Check 'Delivery Optimization' 'Info' $dlvDetail 0 'Windows can upload parts of updates and Store apps it downloaded to other PCs. Turning sharing off stops those uploads, and Windows Update keeps working, downloading straight from Microsoft. This script can turn it off (optional fix, needs admin).' $dlv)) | Out-Null
    }
    else {
        $checks.Add((New-Check 'Delivery Optimization' 'Info' 'Not sharing updates with other PCs' 0 '' $dlv)) | Out-Null
    }

    # --- USB hub power saving (read only) ---------------------------------
    # Only the hubs a USB mouse, keyboard or receiver is on. The fix is
    # offered on a known desktop only; a laptop keeps it, for battery and sleep.
    $scan.HubDesktop = (-not $scan.IsLaptop) -and (Test-KnownDesktop)
    $scan.HubTargets = @()
    $hubs = $null
    try { $hubs = Get-InputHubs } catch { $hubs = $null }
    if ($null -ne $hubs -and $hubs.Count -gt 0) {
        Read-HubPower $hubs
        $hubSetting = [pscustomobject]@{ State = 'Unknown'; Source = $script:HubPowerSource; Reason = '' }
        $on = @($hubs | Where-Object { $_.State -eq 'On' })
        $off = @($hubs | Where-Object { $_.State -eq 'Off' })
        if ($on.Count -gt 0) {
            $hubSetting.State = 'On'
            $targets = @($on | Where-Object { Test-HubInstanceOk ([string]$_.Instance) })
            $names = @($on | ForEach-Object { $_.Name })
            $hubDetail = if ($on.Count -eq 1) { "Windows may turn off the hub your mouse or keyboard is on: $($names[0])" } else { "Windows may turn off $($on.Count) hubs your mouse or keyboard is on: $(($names[0..($names.Count - 2)] -join ', ') + ' and ' + $names[-1])" }
            $box = "Device Manager's `"$($script:HubBox)`" box is ticked on it."
            if ($scan.HubDesktop -and $targets.Count -gt 0) {
                $scan.HubTargets = $targets
                $checks.Add((New-Check 'USB hub power saving' 'Warn' $hubDetail 0 "$box If your mouse or keyboard cuts out or is slow to wake, unticking it can help (optional fix, needs admin)." $hubSetting)) | Out-Null
            }
            elseif ($scan.HubDesktop) {
                $checks.Add((New-Check 'USB hub power saving' 'Info' $hubDetail 0 "$box This script couldn't match this hub to the setting it changes, so it leaves it as it is. You can untick it in Device Manager > the hub > Power Management." $hubSetting)) | Out-Null
            }
            elseif ($scan.IsLaptop) {
                $checks.Add((New-Check 'USB hub power saving' 'Info' $hubDetail 0 "$box On a laptop this script leaves it as it is, so sleep (Modern Standby) and battery life aren't affected." $hubSetting)) | Out-Null
            }
            else {
                $checks.Add((New-Check 'USB hub power saving' 'Info' $hubDetail 0 "$box This script only offers to change it when Windows says this PC is a desktop." $hubSetting)) | Out-Null
            }
        }
        elseif ($off.Count -eq $hubs.Count) {
            $hubSetting.State = 'Off'
            $checks.Add((New-Check 'USB hub power saving' 'Good' 'Windows keeps the hubs your mouse and keyboard use awake' 0 '' $hubSetting)) | Out-Null
        }
        else {
            $first = $hubs | Where-Object { $_.State -eq 'Unknown' } | Select-Object -First 1
            $hubSetting.Reason = [string]$first.Reason
            $checks.Add((New-UnknownCheck 'USB hub power saving' $hubSetting)) | Out-Null
        }
    }

    # --- Accessibility shortcuts (read only) -------------------------------
    # Only the shortcut can be turned off; a feature you have running is left alone.
    $acc = Get-AccessNow
    $scan.AccessArmed = ($acc.State.State -eq 'On')
    if ($acc.State.State -eq 'Unknown') {
        $checks.Add((New-UnknownCheck 'Accessibility shortcuts' $acc.State)) | Out-Null
    }
    elseif ($acc.State.State -eq 'On') {
        $names = @()
        for ($i = 0; $i -lt 3; $i++) { if (Test-HotkeyArmed $acc.Flags[$i]) { $names += $script:AccessShortcuts[$i].Name } }
        $joined = if ($names.Count -le 1) { $names -join '' } else { (($names[0..($names.Count - 2)]) -join ', ') + ' and ' + $names[-1] }
        $checks.Add((New-Check 'Accessibility shortcuts' 'Info' "$joined can switch on from the keyboard mid-game" 0 'Pressing Shift five times, or holding right Shift or Num Lock, can open an Accessibility box mid-game. This script can turn off just the shortcuts (optional fix). The features stay in Settings > Accessibility > Keyboard.' $acc.State)) | Out-Null
    }
    else {
        $checks.Add((New-Check 'Accessibility shortcuts' 'Info' 'No Accessibility shortcut can pop up mid-game' 0 '' $acc.State)) | Out-Null
    }

    # --- Copilot: the older sidebar's policy (Windows 11, read only) ------
    $scan.CopilotOn = $false
    if ($scan.IsWin11) {
        $cop = Get-CopilotNow
        $newApp = "The new Copilot app doesn't follow this setting. To remove it, go to Settings > Apps > Installed apps."
        if ($cop.State -eq 'Unknown') {
            $checks.Add((New-UnknownCheck 'Copilot' $cop)) | Out-Null
        }
        elseif ($cop.Source -eq $script:CopilotFromPolicy) {
            $copDetail = if ($cop.State -eq 'On') { 'The older Copilot sidebar is allowed by a policy' } else { 'The older Copilot sidebar is turned off by a policy' }
            $checks.Add((New-Check 'Copilot' 'Info' $copDetail 0 "A policy on this PC decides this, so this script leaves it alone. $newApp" $cop)) | Out-Null
        }
        elseif ($cop.State -eq 'On') {
            $scan.CopilotOn = $true
            $checks.Add((New-Check 'Copilot' 'Info' 'The older Copilot sidebar is allowed' 0 "This script can turn the older sidebar off (optional fix, needs admin). $newApp" $cop)) | Out-Null
        }
        else {
            $checks.Add((New-Check 'Copilot' 'Info' 'The older Copilot sidebar is turned off' 0 $newApp $cop)) | Out-Null
        }
    }

    # --- Recall: snapshots (only where Recall is switched on, read only) --
    $scan.RecallFix = $false
    $rec = Get-RecallNow $build
    if ($null -ne $rec) {
        $recSettings = 'Settings > Privacy & security > Recall & snapshots'
        if ($rec.State -eq 'Unknown') {
            $checks.Add((New-UnknownCheck 'Recall' $rec)) | Out-Null
        }
        elseif ($rec.Source -eq $script:RecallFromPolicy) {
            $recDetail = if ($rec.State -eq 'On') { 'Recall is allowed to save snapshots, set by a policy' } else { "Recall can't save snapshots, set by a policy" }
            $checks.Add((New-Check 'Recall' 'Info' $recDetail 0 'A policy on this PC decides this, so this script leaves it alone. Whoever manages this PC can change it.' $rec)) | Out-Null
        }
        elseif ($rec.State -eq 'On') {
            $scan.RecallFix = (Test-RecallPolicySupported $build)
            $recTip = if ($scan.RecallFix) { "Recall only saves snapshots if you turned it on in $recSettings. This script can stop it saving them (optional fix, needs admin). Windows then deletes the snapshots it has, and Undo can't bring those back." } else { "Recall only saves snapshots if you turned it on. To stop it, use $recSettings. The policy this script would use needs Windows 11 24H2 (26100.3915 or later) on Pro, Enterprise or Education." }
            $checks.Add((New-Check 'Recall' 'Info' 'Recall is installed and allowed to save snapshots' 0 $recTip $rec)) | Out-Null
        }
        else {
            $checks.Add((New-Check 'Recall' 'Info' 'Recall is set not to save snapshots' 0 '' $rec)) | Out-Null
        }
    }

    # --- RAM bloat: Store apps, browsers and apps that come back ---------
    # The Store and browser fixes only add policy values; a policy someone
    # else set is left alone. The radar only reads: nothing is removed.
    $pk = Get-InstalledPackages
    $installed = $pk.Value
    $scan.Bloat = @()
    $scan.StorePlan = $null
    $scan.BrowserFix = $null
    $denyRead = Read-DenyList
    if ($null -ne $installed) {
        $scan.Bloat = @(Get-BloatRadar $installed (Get-PackageProcesses))
        $bNames = @($scan.Bloat | ForEach-Object { $_.Name })
        if ($bNames.Count -eq 0) {
            $checks.Add((New-Check 'Preinstalled apps' 'Info' 'None of the usual preinstalled apps found' 0 '')) | Out-Null
        }
        else {
            $shown = if ($bNames.Count -gt 4) { "$(($bNames[0..3]) -join ', ') and $($bNames.Count - 4) more" } else { Join-Names $bNames }
            $live = @($scan.Bloat | Where-Object { $_.Running } | ForEach-Object { "$($_.Name) ($($_.RamMb) MB)" })
            $liveText = if ($live.Count -gt 0) { " Running now: $($live -join ', ')." } else { '' }
            $checks.Add((New-Check 'Preinstalled apps' 'Info' "Found: $shown" 0 "If you don't use one, remove it yourself in Settings > Apps > Installed apps. This script never removes apps.$liveText")) | Out-Null
        }
    }
    if ($scan.IsWin11) {
        $modeRead = Read-RegSetting $script:AppPrivacyKey 'LetAppsRunInBackground'
        $store = Get-StoreBackgroundState $modeRead $denyRead $installed
        if ($null -ne $store) {
            $perApp = 'Settings > Apps > Installed apps > the app > Advanced options > Background apps permissions'
            $denyNow = if ($null -ne $denyRead.Value) { $denyRead.Value } else { @() }
            $pendingNow = @(Get-PendingDeny $installed $denyNow)
            $adds = @($pendingNow | ForEach-Object { $_.Label })
            if ($store.State -eq 'Unknown') {
                $checks.Add((New-UnknownCheck 'Store apps in background' $store)) | Out-Null
            }
            elseif ($store.Source -eq $script:StoreFromPolicy) {
                $sd = if ($store.State -eq 'On') { 'A policy lets every app run in the background' } else { 'A policy keeps every app from running in the background' }
                $checks.Add((New-Check 'Store apps in background' 'Info' $sd 0 'A policy on this PC decides this, so this script leaves it alone.' $store)) | Out-Null
            }
            elseif ($store.State -eq 'On') {
                $sd = "$(Join-Names $adds) can run in the background"
                if (-not (Test-PolicyEdition)) {
                    $checks.Add((New-Check 'Store apps in background' 'Info' $sd 0 "Windows Home doesn't follow the background apps policy, so turn each one off yourself in ${perApp}: Never." $store)) | Out-Null
                }
                else {
                    $plan = Get-StorePlan $modeRead $denyRead $installed
                    if ($plan.Error) {
                        $checks.Add((New-Check 'Store apps in background' 'Info' $sd 0 "$($plan.Error) You can still turn each one off in $perApp." $store)) | Out-Null
                    }
                    elseif ($plan.Write) {
                        $scan.StorePlan = $plan
                        $checks.Add((New-Check 'Store apps in background' 'Info' $sd 0 'They use RAM even when you never open them. This script can keep them from running in the background (optional fix, needs admin).' $store)) | Out-Null
                    }
                    else {
                        $checks.Add((New-Check 'Store apps in background' 'Info' $sd 0 '' $store)) | Out-Null
                    }
                }
            }
            else {
                $checks.Add((New-Check 'Store apps in background' 'Info' "Noisy preinstalled apps can't run in the background" 0 '' $store)) | Out-Null
            }
        }
    }

    $br = Get-BrowserReads
    $brState = Get-BrowserBackgroundState $br
    if ($null -ne $brState) {
        $brNames = Join-Names $br.Names
        $brTargets = @($br.Values | Where-Object { $_.Found -and $null -eq $_.Read.Value })
        if ($brState.State -eq 'Unknown') {
            $checks.Add((New-UnknownCheck 'Browsers in background' $brState)) | Out-Null
        }
        elseif ($brTargets.Count -gt 0) {
            # Only the browsers the fix would change: one a policy already
            # set is left alone, so it isn't named.
            $brOpen = @(@('Edge', 'Chrome') | Where-Object { $n = $_; $brTargets | Where-Object { $_.Label -like "$n *" } })
            $scan.BrowserFix = $brOpen
            $checks.Add((New-Check 'Browsers in background' 'Info' "$(Join-Names $brOpen) can keep running after you close $(if ($brOpen.Count -gt 1) { 'them' } else { 'it' })" 0 'It stays in memory to open faster. This script can turn that off (optional fix, needs admin).' $brState)) | Out-Null
        }
        elseif ($brState.State -eq 'On') {
            $checks.Add((New-Check 'Browsers in background' 'Info' "A policy lets $brNames keep running after you close $(if (@($br.Names).Count -gt 1) { 'them' } else { 'it' })" 0 'A policy on this PC decides this, so this script leaves it alone.' $brState)) | Out-Null
        }
        else {
            $checks.Add((New-Check 'Browsers in background' 'Info' "$brNames $(if (@($br.Names).Count -gt 1) { 'close' } else { 'closes' }) when you close it" 0 '' $brState)) | Out-Null
        }
    }

    $restart = Get-RestartAppsState (Read-RegSetting $script:WinlogonUser 'RestartApps')
    $scan.RestartAppsOn = ($restart.State -eq 'On')
    if ($restart.State -eq 'Unknown') {
        $checks.Add((New-UnknownCheck 'Restart apps' $restart)) | Out-Null
    }
    elseif ($scan.RestartAppsOn) {
        $checks.Add((New-Check 'Restart apps' 'Info' 'Apps you left open come back after you sign in' 0 'They start before your game and use RAM. This script can turn this off (optional fix), or use Settings > Accounts > Sign-in options.' $restart)) | Out-Null
    }
    else {
        $checks.Add((New-Check 'Restart apps' 'Info' "Apps you left open don't come back after you sign in" 0 '' $restart)) | Out-Null
    }

    # --- Xbox mode: read only, from the Windows version -------------------
    # Windows keeps no switch this script can read, and it never turns
    # hidden Windows features on or off.
    $xbox = Get-XboxModeState $build
    if ($null -ne $xbox) {
        $noXboxApp = ($null -ne $installed -and -not ($installed | Where-Object { $q = Split-PackageFullName $_; $q -and $q[0] -ieq 'Microsoft.GamingApp' }))
        $appNote = if ($noXboxApp) { " It opens the Xbox app, which isn't installed." } else { '' }
        if ($xbox.State -eq 'Off') {
            $checks.Add((New-Check 'Xbox mode' 'Info' 'Not on this Windows version yet' 0 "Xbox mode, a full screen view for playing with a controller, comes with Windows 11 24H2 and 25H2 updates from April 2026. Microsoft turns it on a few PCs at a time.$appNote" $xbox)) | Out-Null
        }
        else {
            $checks.Add((New-Check 'Xbox mode' 'Info' "Windows doesn't say whether Xbox mode is on" 0 "To check it yourself, go to Settings > Gaming > Xbox mode. Microsoft turns it on a few PCs at a time, so it may not show yet. This script never turns hidden Windows features on or off.$appNote" $xbox)) | Out-Null
        }
    }

    # --- GPU and driver age -----------------------------------------------
    $scan.HasDedicatedGpu = $false
    try {
        $gpus = @(Get-CimInstance Win32_VideoController -ErrorAction Stop)
        # Same order as the app (rules.rs main_gpu): the graphics card first,
        # then any real chip, then whatever Windows lists.
        $main = $gpus | Where-Object { Test-DedicatedGpuName $_.Name } | Select-Object -First 1
        if (-not $main) { $main = $gpus | Where-Object { $_.Name -notmatch '(?i)hyper-v|virtual|vmware|vbox|parallels|qxl|red hat|remote display|citrix|spacedesk' } | Select-Object -First 1 }
        if (-not $main) { $main = $gpus | Select-Object -First 1 }
        $scan.GpuName = $main.Name
        $scan.HasDedicatedGpu = Test-DedicatedGpuName $main.Name

        if ($main.Name -match 'Basic Display|Basic Render') {
            $checks.Add((New-Check 'GPU driver' 'Bad' 'No real graphics driver installed!' 25 'Install the driver from your GPU maker''s website')) | Out-Null
        }
        elseif ($null -eq $main.DriverDate) {
            $checks.Add((New-Check 'GPU driver' 'Info' "$($main.Name), driver $($main.DriverVersion) (date unknown)" 0 '')) | Out-Null
        }
        else {
            $ageDays = [int]((Get-Date) - $main.DriverDate).TotalDays
            $version = $main.DriverVersion
            # NVIDIA trick: 32.0.15.6094 -> driver 560.94 (last 5 digits)
            if ($main.Name -match 'NVIDIA') {
                $p = $main.DriverVersion.Split('.')
                if ($p.Count -ge 4) {
                    $digits = $p[2] + $p[3]
                    if ($digits.Length -ge 5) {
                        $last5 = $digits.Substring($digits.Length - 5)
                        $version = $last5.Substring(0, 3) + '.' + $last5.Substring(3)
                    }
                }
                $where = 'nvidia.com/drivers or the NVIDIA app'
            }
            elseif ($main.Name -match 'AMD|Radeon') { $where = 'amd.com/en/support or AMD Software' }
            elseif ($main.Name -match 'Intel') { $where = 'intel.com driver support or Windows Update' }
            else { $where = 'your GPU maker''s website' }

            $detail = "$($main.Name), driver $version ($ageDays days old)"
            if ($ageDays -gt 365) { $checks.Add((New-Check 'GPU driver' 'Bad' $detail 15 "Update from $where (the script does not download anything)")) | Out-Null }
            elseif ($ageDays -gt 180) { $checks.Add((New-Check 'GPU driver' 'Warn' $detail 8 "A newer driver is likely out. Get it from $where")) | Out-Null }
            else { $checks.Add((New-Check 'GPU driver' 'Good' $detail 0 '')) | Out-Null }
        }
        foreach ($other in $gpus | Where-Object { $_.Name -ne $main.Name }) {
            $checks.Add((New-Check 'Other GPU' 'Info' $other.Name 0 '')) | Out-Null
        }
    }
    catch { $checks.Add((New-Check 'GPU driver' 'Info' "Could not read: $($_.Exception.Message)" 0 '')) | Out-Null }

    # --- RAM: size, speed (XMP/EXPO) and number of sticks ------------------
    $scan.RamGB = 0
    try {
        $sticks = @(Get-CimInstance Win32_PhysicalMemory -ErrorAction Stop)
        $totalGB = [math]::Round((($sticks | Measure-Object -Property Capacity -Sum).Sum) / 1GB)
        if ($totalGB -eq 0) {
            # Some PCs (and virtual machines) don't list sticks; ask Windows for the total instead.
            $totalGB = [math]::Round((Get-CimInstance Win32_ComputerSystem -ErrorAction Stop).TotalPhysicalMemory / 1GB)
        }
        $scan.RamGB = $totalGB
        # How many sticks Windows really listed, before any stand-in below.
        $stickCount = $sticks.Count
        if ($sticks.Count -eq 0) { $sticks = @([pscustomobject]@{ Speed = $null; ConfiguredClockSpeed = $null; SMBIOSMemoryType = 0 }) }
        $rated = ($sticks | Measure-Object -Property Speed -Maximum).Maximum
        $withConf = @($sticks | Where-Object { $_.ConfiguredClockSpeed })
        $actual = if ($withConf.Count -gt 0) { ($withConf | Measure-Object -Property ConfiguredClockSpeed -Minimum).Minimum } else { $null }
        $type = $sticks[0].SMBIOSMemoryType        # 26 = DDR4, 34 = DDR5
        $typeName = switch ($type) { 26 { 'DDR4' } 34 { 'DDR5' } default { 'RAM' } }

        if ($totalGB -lt 8) { $checks.Add((New-Check 'RAM size' 'Bad' "$totalGB GB installed" 10 'Close other apps before gaming. 16 GB is the sweet spot.')) | Out-Null }
        elseif ($totalGB -lt 16) { $checks.Add((New-Check 'RAM size' 'Warn' "$totalGB GB installed" 4 'Close browsers and launchers while gaming.')) | Out-Null }
        else { $checks.Add((New-Check 'RAM size' 'Good' "$totalGB GB installed" 0 '')) | Out-Null }

        $xmpTip = 'Turn on XMP (Intel) or EXPO (AMD) in your BIOS yourself. This script never touches the BIOS.'
        if ($actual -and $rated -and $actual -lt ($rated * 0.9) -and $scan.IsLaptop) {
            # Same as the app: a laptop sets its own RAM speed, so no BIOS steps and no points off.
            $checks.Add((New-Check 'RAM speed' 'Info' "$typeName at $actual MT/s, rated $rated MT/s (laptops usually can't change this)" 0 '')) | Out-Null
        }
        elseif ($actual -and $rated -and $actual -lt ($rated * 0.9)) {
            $checks.Add((New-Check 'RAM speed' 'Bad' "$typeName running at $actual MT/s, rated $rated MT/s" 10 $xmpTip)) | Out-Null
        }
        elseif ($actual -and (($type -eq 26 -and $actual -le 2400) -or ($type -eq 34 -and $actual -le 4800))) {
            # DDR4 2133/2400 and DDR5 4800 are the JEDEC speeds RAM starts at without XMP or EXPO.
            if ($scan.IsLaptop) {
                $checks.Add((New-Check 'RAM speed' 'Info' "$typeName at $actual MT/s (laptops usually can't change this)" 0 '')) | Out-Null
            }
            else {
                # Same as the app: nothing says the sticks are rated faster (many
                # 2133, 2400 and 4800 kits have no XMP), so a note with no points off.
                $checks.Add((New-Check 'RAM speed' 'Info' "$typeName at $actual MT/s, the default speed, so XMP or EXPO may be off" 0 "If your RAM box says a higher speed: $xmpTip")) | Out-Null
            }
        }
        elseif ($actual -and $type -eq 26 -and $actual -le 2666 -and -not $scan.IsLaptop) {
            $checks.Add((New-Check 'RAM speed' 'Info' "$typeName at $actual MT/s, which may be the default speed" 0 "If your RAM box says a higher speed: $xmpTip")) | Out-Null
        }
        elseif ($actual) {
            $checks.Add((New-Check 'RAM speed' 'Good' "$typeName at $actual MT/s" 0 '')) | Out-Null
        }

        if ($stickCount -eq 1 -and -not $scan.IsLaptop) {
            $checks.Add((New-Check 'RAM channels' 'Warn' 'One stick = single channel' 5 'Two matching sticks (dual channel) can add a lot of fps in CPU-heavy games.')) | Out-Null
        }

        # RAM sticks: each slot's size and speed when there are two or more.
        $real = @($sticks | Where-Object { $_.Capacity })
        if ($real.Count -ge 2) {
            $list = @($real | Select-Object -First 8 | ForEach-Object {
                    $slot = if ([string]::IsNullOrWhiteSpace([string]$_.DeviceLocator)) { 'A slot' } else { ([string]$_.DeviceLocator).Trim() }
                    $gb = [math]::Round($_.Capacity / 1GB)
                    if ($_.ConfiguredClockSpeed) { "${slot}: $gb GB at $($_.ConfiguredClockSpeed) MT/s" } else { "${slot}: $gb GB" }
                }) -join ', '
            $sizes = @($real | ForEach-Object { $_.Capacity } | Sort-Object -Unique)
            $speeds = @($real | Where-Object { $_.ConfiguredClockSpeed } | ForEach-Object { $_.ConfiguredClockSpeed } | Sort-Object -Unique)
            if ($sizes.Count -gt 1 -or $speeds.Count -gt 1) {
                $checks.Add((New-Check 'RAM sticks' 'Info' "They don't match: $list" 0 'Sticks of different sizes can run partly in single channel, and the fastest ones slow to the slowest. Two (or four) matching sticks run best.')) | Out-Null
            }
            else {
                $checks.Add((New-Check 'RAM sticks' 'Good' "$($real.Count) matching sticks: $list" 0 '')) | Out-Null
            }
        }
    }
    catch { $checks.Add((New-Check 'RAM' 'Info' "Could not read: $($_.Exception.Message)" 0 '')) | Out-Null }

    # --- Stability and This PC (read only, no fixes, no points) -------------
    $pfSteps = "Big games can crash or freeze when Windows runs out of memory to hand out. This script doesn't change this setting. To let Windows manage it: Settings > System > About > Advanced system settings > Performance Settings > Advanced > Virtual memory > Change, then tick Automatically manage paging file size for all drives and restart."
    try {
        $mm = Get-ItemProperty -LiteralPath 'HKLM:\SYSTEM\CurrentControlSet\Control\Session Manager\Memory Management' -Name PagingFiles -ErrorAction Stop
        $lines = @($mm.PagingFiles | Where-Object { -not [string]::IsNullOrWhiteSpace([string]$_) } | ForEach-Object { ([string]$_).Trim() })
        $managed = $false
        $fixedMb = 0
        foreach ($line in $lines) {
            if ($line.StartsWith('?:')) { $managed = $true; break }
            $sizes = @(@($line -split '\s+') | Select-Object -Skip 1 | Where-Object { $_ -match '^\d+$' } | ForEach-Object { [int64]$_ })
            if ($sizes.Count -eq 0 -or $sizes.Count -gt 2 -or ($sizes.Count -eq 2 -and $sizes[0] -eq 0 -and $sizes[1] -eq 0)) { $managed = $true; break }
            $fixedMb += $sizes[-1]
        }
        if ($lines.Count -eq 0) {
            $checks.Add((New-Check 'Page file' 'Warn' 'Turned off on every drive' 0 $pfSteps)) | Out-Null
        }
        elseif ($managed) {
            $checks.Add((New-Check 'Page file' 'Good' 'Windows manages its size' 0 '')) | Out-Null
        }
        else {
            $size = ([math]::Round($fixedMb / 1024, 1)).ToString([cultureinfo]::InvariantCulture) + ' GB'
            $commit = [double](Get-CimInstance Win32_OperatingSystem -ErrorAction Stop).TotalVirtualMemorySize * 1KB
            $ramBytes = [double]$scan.RamGB * 1GB
            if ($ramBytes -gt 0 -and $commit -lt $ramBytes * 1.5) {
                $checks.Add((New-Check 'Page file' 'Warn' "A fixed size of up to $size, so Windows can hand out $([math]::Round($commit / 1GB)) GB in all" 0 $pfSteps)) | Out-Null
            }
            else {
                $checks.Add((New-Check 'Page file' 'Good' "A fixed size of up to $size" 0 '')) | Out-Null
            }
        }
    }
    catch { $checks.Add((New-Check 'Page file' 'Unknown' "Windows didn't say how the page file is set up" 0 '')) | Out-Null }

    $resets = Get-SystemEventCount 'Display' @(4101)
    if ($null -eq $resets) { $checks.Add((New-Check 'Graphics driver resets' 'Unknown' "Windows' event log couldn't be read" 0 '')) | Out-Null }
    elseif ($resets -eq 0) { $checks.Add((New-Check 'Graphics driver resets' 'Good' 'None in the last 7 days' 0 '')) | Out-Null }
    else {
        $times = if ($resets -eq 1) { 'once' } else { "$resets times" }
        $checks.Add((New-Check 'Graphics driver resets' 'Warn' "Windows restarted the graphics driver $times in the last 7 days" 0 'It does this when the graphics card stops answering, and the game may freeze or crash. Common causes: a GPU overclock or undervolt, heat, or an old driver. Try the card at its stock settings and update the driver. This script never changes overclock settings.')) | Out-Null
    }

    $wheaTip = 'Windows logged errors from the CPU, RAM or a PCIe device. They often come from an unstable overclock or memory profile (XMP or EXPO). To test, set those back to their defaults in your BIOS for a while. This script never touches the BIOS, overclocking, XMP or EXPO.'
    $serious = Get-SystemEventCount 'Microsoft-Windows-WHEA-Logger' @(18)
    $corrected = Get-SystemEventCount 'Microsoft-Windows-WHEA-Logger' @(17, 19)
    if ($null -eq $serious -or $null -eq $corrected) { $checks.Add((New-Check 'Hardware errors' 'Unknown' "Windows' event log couldn't be read" 0 '')) | Out-Null }
    elseif ($serious -eq 0 -and $corrected -eq 0) { $checks.Add((New-Check 'Hardware errors' 'Good' 'None in the last 7 days' 0 '')) | Out-Null }
    elseif ($serious -eq 0) { $checks.Add((New-Check 'Hardware errors' 'Info' "$corrected corrected in the last 7 days" 0 $wheaTip)) | Out-Null }
    else {
        $what = if ($corrected -gt 0) { "$serious serious and $corrected corrected in the last 7 days" } else { "$serious serious in the last 7 days" }
        $checks.Add((New-Check 'Hardware errors' 'Warn' $what 0 $wheaTip)) | Out-Null
    }

    # Secure Boot, with the firmware type Windows started in.
    # %firmware_type% only exists in cmd.exe, so ask Windows (GetFirmwareType,
    # like the app): 1 = legacy BIOS, 2 = UEFI. Read only.
    $uefi = $null
    try {
        Initialize-NativePower
        $fw = [uint32]0
        if ([TweakHawk.NativePower]::GetFirmwareType([ref]$fw)) { $uefi = switch ($fw) { 2 { $true } 1 { $false } default { $null } } }
    }
    catch { }
    $secureBoot = $null
    try { $secureBoot = (Get-ItemProperty -LiteralPath 'HKLM:\SYSTEM\CurrentControlSet\Control\SecureBoot\State' -Name UEFISecureBootEnabled -ErrorAction Stop).UEFISecureBootEnabled } catch { }
    $sbOff = "Some games' anti-cheat needs Secure Boot (Battlefield 6 does). It's turned on in your PC's UEFI settings, so this script doesn't change it. If a game asks for it, follow your PC or motherboard maker's guide."
    if ($uefi -eq $false) {
        $checks.Add((New-Check 'Secure Boot' 'Info' 'Off: this PC starts in legacy BIOS mode' 0 "Some games' anti-cheat needs Secure Boot (Battlefield 6 does), and it needs UEFI mode. Moving a PC from legacy mode to UEFI can stop Windows starting unless its disk is converted first, so only do it with your PC or motherboard maker's guide. This script never changes this.")) | Out-Null
    }
    elseif ($secureBoot -eq 1) { $checks.Add((New-Check 'Secure Boot' 'Good' 'On (UEFI)' 0 '')) | Out-Null }
    elseif ($null -ne $secureBoot -and $secureBoot -eq 0) {
        $offText = if ($uefi -eq $true) { 'Off (UEFI)' } else { 'Off' }
        $checks.Add((New-Check 'Secure Boot' 'Info' $offText 0 $sbOff)) | Out-Null
    }
    else { $checks.Add((New-Check 'Secure Boot' 'Unknown' "Windows didn't say whether Secure Boot is on" 0 '')) | Out-Null }

    # --- CPU cores (used for the low-end hint) ----------------------------
    $scan.Cores = [Environment]::ProcessorCount

    # --- Startup apps -----------------------------------------------------
    $scan.StartupOffer = @()
    try {
        $all = Get-StartupItems
        $enabled = @($all | Where-Object { $_.Enabled })
        $scan.StartupOffer = @($enabled | Where-Object { -not $_.Protected })
        $n = $scan.StartupOffer.Count
        $names = ($scan.StartupOffer | Select-Object -First 6 | ForEach-Object { $_.Name }) -join ', '
        if ($n -gt 6) { $names += '...' }
        if ($n -gt 8) { $checks.Add((New-Check 'Startup apps' 'Bad' "$n apps start with Windows: $names" 8 'Disable the ones you can open yourself (fix available)')) | Out-Null }
        elseif ($n -ge 4) { $checks.Add((New-Check 'Startup apps' 'Warn' "$n apps start with Windows: $names" 4 'Disable the ones you can open yourself (fix available)')) | Out-Null }
        else { $checks.Add((New-Check 'Startup apps' 'Good' "$n non-essential apps start with Windows" 0 '')) | Out-Null }
    }
    catch { $checks.Add((New-Check 'Startup apps' 'Info' "Could not read: $($_.Exception.Message)" 0 '')) | Out-Null }

    # --- Other companies' scheduled tasks (offered as a fix, read only here)
    $scan.TaskOffer = @()
    try { $scan.TaskOffer = @(Get-TaskOffer) } catch { $scan.TaskOffer = @() }

    # --- Background programs (CPU over 2 seconds, RAM right now) ----------
    try {
        Write-Host '  Measuring background CPU for 2 seconds...' -ForegroundColor DarkGray
        $first = @{}
        foreach ($p in Get-Process) { if ($null -ne $p.CPU) { $first[$p.Id] = $p.CPU } }
        Start-Sleep -Seconds 2
        $rows = foreach ($p in Get-Process) {
            if ($p.Id -eq 0 -or $p.Id -eq $PID) { continue }
            $cpu = 0
            if ($null -ne $p.CPU -and $first.ContainsKey($p.Id)) { $cpu = (($p.CPU - $first[$p.Id]) / 2 / $scan.Cores) * 100 }
            [pscustomobject]@{ Name = $p.ProcessName; Cpu = $cpu; RamMB = $p.WorkingSet64 / 1MB }
        }
        # Add up apps with many processes (Chrome, Discord...).
        $grouped = $rows | Group-Object Name | ForEach-Object {
            [pscustomobject]@{
                Name  = $_.Name
                Cpu   = [math]::Round(($_.Group | Measure-Object Cpu -Sum).Sum, 1)
                RamMB = [math]::Round(($_.Group | Measure-Object RamMB -Sum).Sum)
            }
        }
        $scan.ProcessNames = @($grouped | ForEach-Object { ([string]$_.Name).ToLowerInvariant() })
        $topCpu = @($grouped | Where-Object { $_.Name -notmatch '^(Idle|System|Registry|Memory Compression)$' } | Sort-Object Cpu -Descending | Select-Object -First 3)
        $topRam = @($grouped | Where-Object { $_.Name -notmatch '^(Idle|System|Registry|Memory Compression)$' } | Sort-Object RamMB -Descending | Select-Object -First 3)
        $cpuText = ($topCpu | ForEach-Object { "$($_.Name) $($_.Cpu)%" }) -join ', '
        $ramText = ($topRam | ForEach-Object { "$($_.Name) $($_.RamMB) MB" }) -join ', '

        # Only ever suggest closing an app. Windows' own parts (Defender, the
        # update installer, svchost...) and TweakHawk are never named to close.
        # Same list as noise.rs WINDOWS_OWN.
        $windowsOwn = @('idle', 'system', 'system idle process', 'registry', 'memory compression', 'secure system', 'smss', 'csrss', 'wininit', 'winlogon', 'services', 'lsass', 'lsaiso', 'svchost', 'fontdrvhost', 'dwm', 'explorer', 'sihost', 'taskhostw', 'ctfmon', 'runtimebroker', 'searchhost', 'searchindexer', 'searchapp', 'searchprotocolhost', 'searchfilterhost', 'startmenuexperiencehost', 'shellexperiencehost', 'shellhost', 'textinputhost', 'lockapp', 'applicationframehost', 'systemsettings', 'systemsettingsbroker', 'useroobebroker', 'dllhost', 'conhost', 'spoolsv', 'wudfhost', 'audiodg', 'wmiprvse', 'dashost', 'sgrmbroker', 'smartscreen', 'msmpeng', 'nissrv', 'mpdefendercoreservice', 'securityhealthservice', 'securityhealthsystray', 'wlanext', 'unsecapp', 'backgroundtaskhost', 'crossdeviceresume', 'dataexchangehost', 'compattelrunner', 'musnotification', 'trustedinstaller', 'tiworker', 'mousocoreworker', 'usoclient', 'wuauclt', 'waasmedicagent', 'sihclient', 'mpcmdrun', 'mssense', 'msiexec', 'dismhost', 'tweakhawk', 'frameforge')
        $busyApp = @($grouped | Where-Object { $_.Cpu -ge 15 -and $windowsOwn -notcontains ([string]$_.Name).ToLowerInvariant() } | Sort-Object Cpu -Descending | Select-Object -First 1)
        if ($busyApp.Count -gt 0) {
            $checks.Add((New-Check 'Background CPU' 'Warn' $cpuText 5 "Close $($busyApp[0].Name) before gaming if you don't need it")) | Out-Null
        }
        elseif ($topCpu.Count -gt 0 -and $topCpu[0].Cpu -ge 15) {
            $checks.Add((New-Check 'Background CPU' 'Info' "Windows is busy: $cpuText" 0 "$($topCpu[0].Name) is part of Windows. Let it finish before you play. TweakHawk never closes it")) | Out-Null
        }
        else { $checks.Add((New-Check 'Background CPU' 'Good' "Quiet. Top: $cpuText" 0 '')) | Out-Null }
        $checks.Add((New-Check 'Top RAM users' 'Info' $ramText 0 '')) | Out-Null
    }
    catch { $checks.Add((New-Check 'Background' 'Info' "Could not read: $($_.Exception.Message)" 0 '')) | Out-Null }

    # --- Free disk space and drive type ------------------------------------
    try {
        $sys = $env:SystemDrive
        $disk = Get-CimInstance Win32_LogicalDisk -Filter "DeviceID='$sys'" -ErrorAction Stop
        $freeGB = [math]::Round($disk.FreeSpace / 1GB)
        $pct = [math]::Round(($disk.FreeSpace / $disk.Size) * 100)
        $detail = "$sys has $freeGB GB free ($pct%)"
        if ($pct -lt 10 -or $freeGB -lt 15) { $checks.Add((New-Check 'Disk space' 'Bad' $detail 10 'Uninstall games you finished, empty Recycle Bin, run Disk Cleanup')) | Out-Null }
        elseif ($pct -lt 20) { $checks.Add((New-Check 'Disk space' 'Warn' $detail 4 'Windows and games like some free room for updates and shader caches')) | Out-Null }
        else { $checks.Add((New-Check 'Disk space' 'Good' $detail 0 '')) | Out-Null }

        try {
            $partition = Get-Partition -DriveLetter $sys.TrimEnd(':') -ErrorAction Stop
            $physical = Get-PhysicalDisk -ErrorAction Stop | Where-Object { $_.DeviceId -eq [string]$partition.DiskNumber } | Select-Object -First 1
            if ($physical -and $physical.MediaType -eq 'HDD') {
                $checks.Add((New-Check 'Drive type' 'Warn' 'Windows is on a hard drive (HDD)' 5 'An SSD is the best cheap upgrade for load times and stutter')) | Out-Null
            }
            elseif ($physical -and $physical.MediaType -eq 'SSD') {
                $checks.Add((New-Check 'Drive type' 'Good' 'Windows is on an SSD' 0 '')) | Out-Null
            }
        }
        catch { }   # drive type is a bonus; skip quietly if Windows won't tell us
    }
    catch { $checks.Add((New-Check 'Disk space' 'Info' "Could not read: $($_.Exception.Message)" 0 '')) | Out-Null }

    # --- Temp files -------------------------------------------------------
    $scan.TempBytes = 0
    try {
        $scan.TempRoot = Get-SafeTempRoot
        if ($scan.TempRoot) {
            $files = Get-OldTempFiles $scan.TempRoot
            $sum = ($files | Measure-Object -Property Length -Sum).Sum
            if ($null -ne $sum) { $scan.TempBytes = $sum }
            $mb = [math]::Round($scan.TempBytes / 1MB)
            $checks.Add((New-Check 'Temp files' 'Info' "$mb MB of old temp files" 0 'Cleanup frees disk space. It does not raise fps by itself.')) | Out-Null
        }
    }
    catch { $checks.Add((New-Check 'Temp files' 'Info' "Could not read: $($_.Exception.Message)" 0 '')) | Out-Null }

    # --- Crash dumps and the Recycle Bin (for the cleanup fixes only) ----
    $scan.CrashBytes = 0
    try {
        $crashRoot = Get-SafeLocalRoot 'CrashDumps'
        if ($crashRoot) {
            $sum = (Get-OldTempFiles $crashRoot | Measure-Object -Property Length -Sum).Sum
            if ($null -ne $sum) { $scan.CrashBytes = $sum }
        }
    }
    catch { $scan.CrashBytes = 0 }
    $scan.RecycleBin = Get-RecycleBin

    # --- Visual effects, transparency, background apps --------------------
    $anim = Get-AnimationsState (Read-RegSetting 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Explorer\VisualEffects' 'VisualFXSetting') (Read-RegSetting 'HKCU:\Control Panel\Desktop\WindowMetrics' 'MinAnimate' 'Text') (Read-RegSetting 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced' 'TaskbarAnimations')
    $scan.AnimOn = ($anim.State -eq 'On')
    $vfxPenalty = if ($LowEnd) { 6 } else { 2 }
    if ($anim.State -eq 'Unknown') {
        $checks.Add((New-UnknownCheck 'Visual effects' $anim)) | Out-Null
    }
    elseif ($scan.AnimOn) {
        $tip = if ($LowEnd) { 'Switch to best performance (fix available)' } else { 'Matters on weaker PCs. Run with -LowEnd to change it.' }
        $checks.Add((New-Check 'Visual effects' 'Warn' 'Animations and shadows are on' $vfxPenalty $tip $anim)) | Out-Null
    }
    else { $checks.Add((New-Check 'Visual effects' 'Good' 'Set for performance' 0 '' $anim)) | Out-Null }

    # Not set means on, Windows' default. Judged only with -LowEnd, where a
    # value we couldn't read still gets its row, as Couldn't verify.
    $transparency = Get-SwitchState (Read-RegSetting 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Themes\Personalize' 'EnableTransparency') 0
    $scan.TransparencyOn = ($transparency.State -eq 'On')
    $bgRead = Read-RegSetting 'HKCU:\Software\Microsoft\Windows\CurrentVersion\BackgroundAccessApplications' 'GlobalUserDisabled'
    # GlobalUserDisabled is 1 when background apps are off.
    if ($null -ne $bgRead.Value) { $bgRead = [pscustomobject]@{ Value = [long]$(if ($bgRead.Value -eq 1) { 0 } else { 1 }); Error = $null } }
    $bgApps = Get-SwitchState $bgRead 0
    $scan.BgAppsOn = ($bgApps.State -eq 'On')
    if ($LowEnd) {
        if ($transparency.State -eq 'Unknown') { $checks.Add((New-UnknownCheck 'Transparency' $transparency)) | Out-Null }
        elseif ($scan.TransparencyOn) { $checks.Add((New-Check 'Transparency' 'Warn' 'See-through taskbar and menus are on' 2 'Turn off (fix available)' $transparency)) | Out-Null }
        if (-not $scan.IsWin11) {
            if ($bgApps.State -eq 'Unknown') { $checks.Add((New-UnknownCheck 'Background apps' $bgApps)) | Out-Null }
            elseif ($scan.BgAppsOn) { $checks.Add((New-Check 'Background apps' 'Warn' 'Store apps can run in the background' 2 'Turn off (fix available)' $bgApps)) | Out-Null }
        }
    }

    # --- Calm Windows: Widgets, tips and ads, overlays (read only) ----------
    # The same switches TweakHawk's app reads. A missing value means Windows'
    # default, which is on.
    # A value Windows wouldn't give is Couldn't verify, never "on".
    $calmRead = { param($list)
        $reads = @($list | ForEach-Object { Read-RegSetting $_.Path $_.Name })
        $on = [bool](@($reads | Where-Object { -not $_.Error -and ($null -eq $_.Value -or $_.Value -ne 0) }).Count)
        return [pscustomobject]@{ On = $on; Error = (Get-FirstError $reads) }
    }
    $scan.WidgetsOn = $false
    if ($scan.IsWin11) {
        $w = & $calmRead @(@{ Path = $script:ExplorerAdvancedKey; Name = 'TaskbarDa' }, @{ Path = $script:SearchKey; Name = 'BingSearchEnabled' })
        $scan.WidgetsOn = $w.On
        if ($w.On) { $checks.Add((New-Check 'Widgets' 'Warn' 'Widgets and web results in Start search are on' 2 'Turn off (fix available)')) | Out-Null }
        elseif ($w.Error) { $checks.Add((New-UnknownCheck 'Widgets' (Get-BlockedState $w.Error))) | Out-Null }
        else { $checks.Add((New-Check 'Widgets' 'Good' 'Off' 0 '')) | Out-Null }
    }
    $tips = & $calmRead $script:TipsValues
    $scan.TipsOn = $tips.On
    if ($tips.On) { $checks.Add((New-Check 'Tips and ads' 'Warn' 'Windows tips, suggested apps or the advertising ID are on' 1 'Turn off (fix available)')) | Out-Null }
    elseif ($tips.Error) { $checks.Add((New-UnknownCheck 'Tips and ads' (Get-BlockedState $tips.Error))) | Out-Null }
    else { $checks.Add((New-Check 'Tips and ads' 'Good' 'Off' 0 '')) | Out-Null }
    try {
        $installed = Get-InstalledAppNames
        $running = @($scan.ProcessNames | ForEach-Object { ([string]$_) -replace '\.exe$', '' })
        $others = @($script:OtherOptimizers | Where-Object {
                $k = $_
                (@($installed | Where-Object { $app = $_; @($k.Installed | Where-Object { Test-NameStarts $app $_ }).Count -gt 0 }).Count -gt 0) -or
                (@($k.Exes | Where-Object { $running -contains ($_ -replace '\.exe$', '') }).Count -gt 0)
            } | ForEach-Object { $_.Name })
        if ($others.Count -gt 0) {
            $checks.Add((New-Check 'Other optimizers' 'Info' ("Found: " + ($others -join ', ')) 0 $script:OtherOptimizersTip)) | Out-Null
        }
        $faceit = @($installed | Where-Object { $app = $_; @($script:FaceitNames | Where-Object { Test-NameStarts $app $_ }).Count -gt 0 }).Count -gt 0
        if ($faceit) {
            $pawn = @($script:PawnIoApps | Where-Object {
                    $k = $_
                    (@($installed | Where-Object { $app = $_; @($k.Installed | Where-Object { Test-NameStarts $app $_ }).Count -gt 0 }).Count -gt 0) -or
                    (@($k.Exes | Where-Object { $running -contains ($_ -replace '\.exe$', '') }).Count -gt 0)
                } | ForEach-Object { $_.Name })
            if ($pawn.Count -gt 0) {
                $checks.Add((New-Check 'FACEIT and PawnIO' 'Info' ("FACEIT with " + ($pawn -join ', ')) 0 $script:FaceitTip)) | Out-Null
            }
        }
    }
    catch { }   # a bonus row; skip quietly if Windows won't say
    # --- Game overlays and RGB apps (read only, never closed) --------------
    try {
        $overlays = @(Get-OverlayFindings $scan.ProcessNames)
        $on = @($overlays | Where-Object { $_.State -eq 'On' })
        $unclear = @($overlays | Where-Object { $_.State -eq 'Unknown' })
        $paths = { param($list) ($list | ForEach-Object { "$($_.Name): $($_.Path)." }) -join ' ' }
        $unclearNote = if ($unclear.Count -gt 0) { ". Couldn't tell for: " + (($unclear | ForEach-Object { $_.Name }) -join ', ') } else { '' }
        if (-not $scan.ProcessNames) { $unclearNote += ". The running apps couldn't be read, so the others weren't checked" }
        $ovSource = New-State '' "Read from Steam's settings file and the apps running now"
        # Without the running apps the other overlays weren't checked, so
        # "None on" can't be said (same as the app).
        if ($on.Count -eq 0 -and -not $scan.ProcessNames) {
            $checks.Add((New-UnknownCheck 'Game overlays' (New-State 'Unknown' $ovSource.Source "Couldn't verify: the list of running apps couldn't be read"))) | Out-Null
        }
        elseif ($on.Count -ge 2) {
            $tip = "Each overlay hooks into the game to draw on top of it, and stacking them can hurt your 1% lows. Turn off the ones you don't use in their own settings. " + (& $paths $on)
            if ($unclear.Count -gt 0) { $tip += ' Check this one too: ' + (& $paths $unclear) }
            $tip += ' ' + $script:OverlaySafeNote
            $checks.Add((New-Check 'Game overlays' 'Warn' ("$($on.Count) stacked: " + (($on | ForEach-Object { $_.Name }) -join ', ') + $unclearNote) 0 $tip $ovSource)) | Out-Null
        }
        else {
            $detail = if ($on.Count -eq 1) { "One on: $($on[0].Name)$unclearNote" } else { "None on$unclearNote" }
            $shown = @($on) + @($unclear)
            $tip = if ($shown.Count -gt 0) { "Not stacked. If you don't use it, turn it off in its own settings. " + (& $paths $shown) + ' ' + $script:OverlaySafeNote } else { '' }
            $checks.Add((New-Check 'Game overlays' 'Good' $detail 0 $tip $ovSource)) | Out-Null
        }
    }
    catch { }   # a bonus row; skip quietly if Windows won't say
    if ($scan.ProcessNames) {
        # Counted by suite: G HUB runs lghub and lghub_agent, but it's one app.
        $rgb = @($script:RgbApps.Keys | Where-Object { $scan.ProcessNames -contains $_ } | ForEach-Object { $script:RgbApps[$_] } | Select-Object -Unique)
        if ($rgb.Count -ge 2) {
            $checks.Add((New-Check 'RGB and device apps' 'Info' ("$($rgb.Count) running at once: " + ($rgb -join ', ')) 0 'This script never closes these. TweakHawk''s Game mode lowers the priority of the common ones while you play, and your lighting and fans keep working.')) | Out-Null
        }
    }

    # --- Does this look like a low-end PC? --------------------------------
    # A GPU list Windows didn't give says nothing about the card.
    $scan.LooksLowEnd = ($scan.RamGB -gt 0 -and $scan.RamGB -lt 12) -or ($scan.Cores -le 4) -or ($scan.GpuName -and -not $scan.HasDedicatedGpu)

    # Every row says how it was checked, and -Ignore leaves rows out of the
    # score (100 minus the penalties of the rows that still count).
    $scan.Checks = $checks.ToArray()
    $total = 0
    foreach ($c in $scan.Checks) {
        if (-not $c.Source) { $c.Source = Get-CheckSource $c.Area }
        $c.Ignored = [bool]($Ignore | Where-Object { $_ -ieq $c.Area })
        if (-not $c.Ignored) { $total += $c.Penalty }
    }
    $scan.Score = [math]::Max(0, 100 - $total)
    return [pscustomobject]$scan
}

# ===========================================================================
# 6. THE REPORT
# ===========================================================================

function Show-Banner {
    $art = @'
  _____ ____  ____    ____                  _
 |  ___|  _ \/ ___|  | __ )  ___   ___  ___| |_ ___ _ __
 | |_  | |_) \___ \  |  _ \ / _ \ / _ \/ __| __/ _ \ '__|
 |  _| |  __/ ___) | | |_) | (_) | (_) \__ \ ||  __/ |
 |_|   |_|   |____/  |____/ \___/ \___/|___/\__\___|_|
'@
    Write-Host $art -ForegroundColor Magenta
    Write-Host '        scan -> score -> safe fixes -> undo anytime' -ForegroundColor DarkMagenta
    Write-Host ''
}

function Write-Check($c) {
    switch ($c.Status) {
        'Good' { $tag = '[ OK ]'; $color = 'Green' }
        'Warn' { $tag = '[WARN]'; $color = 'Yellow' }
        'Bad'  { $tag = '[FIX!]'; $color = 'Red' }
        'Unknown' { $tag = '[ ?? ]'; $color = 'Gray' }
        default { $tag = '[INFO]'; $color = 'Cyan' }
    }
    Write-Host ('  {0} ' -f $tag) -ForegroundColor $color -NoNewline
    Write-Host ('{0,-17}' -f $c.Area) -ForegroundColor White -NoNewline
    Write-Host $c.Detail
    # The Game overlays row says where each overlay's switch is even when it's Good.
    if ($c.Tip -and (($c.Status -ne 'Good' -and $c.Status -ne 'Unknown') -or ($c.Status -eq 'Good' -and $c.Area -eq 'Game overlays'))) { Write-Host ('                         -> ' + $c.Tip) -ForegroundColor DarkGray }
    if ($c.Source) { Write-Host ('                         how: ' + $c.Source) -ForegroundColor DarkGray }
}

function Write-Score([int]$Score, [string]$Label) {
    $filled = [int][math]::Round($Score / 5)
    $bar = ('#' * $filled) + ('-' * (20 - $filled))
    if ($Score -ge 90) { $color = 'Green'; $rank = 'ESPORTS READY' }
    elseif ($Score -ge 75) { $color = 'Green'; $rank = 'SOLID SETUP' }
    elseif ($Score -ge 60) { $color = 'Yellow'; $rank = 'NEEDS A TUNE-UP' }
    else { $color = 'Red'; $rank = 'LET''S FIX THIS' }
    Write-Host ''
    Write-Host ("  $Label  [$bar]  $Score/100  $rank") -ForegroundColor $color
    Write-Host ''
}

function Show-Report($Scan) {
    Write-Host '  ================ YOUR PC ================' -ForegroundColor Cyan
    Write-Host "  CPU : $($Scan.CpuName) ($($Scan.Cores) threads)"
    Write-Host "  GPU : $($Scan.GpuName)"
    Write-Host "  RAM : $($Scan.RamGB) GB"
    if ($Scan.IsLaptop) { Write-Host '  Type: Laptop (plug in the charger when gaming!)' -ForegroundColor Yellow }
    Write-Host '  =========================================' -ForegroundColor Cyan
    Write-Host ''
    foreach ($c in $Scan.Checks) { if (-not $c.Ignored) { Write-Check $c } }
    $ignored = @($Scan.Checks | Where-Object { $_.Ignored })
    if ($ignored.Count -gt 0) {
        Write-Host ''
        Write-Host "  Ignored ($($ignored.Count), not in the score):" -ForegroundColor DarkGray
        foreach ($c in $ignored) { Write-Check $c }
    }
    $unknown = @($Scan.Checks | Where-Object { $_.Status -eq 'Unknown' -and -not $_.Ignored }).Count
    if ($unknown -gt 0) {
        Write-Host ''
        Write-Host "  [ ?? ] means Couldn't verify ($unknown here). Those cost no points and get no fix." -ForegroundColor DarkGray
    }
    Write-Score $Scan.Score 'FPS SCORE'
}

function Show-LowEndTips {
    Write-Host '  ============ LOW-END GAME TIPS ============' -ForegroundColor Cyan
    $tips = @(
        'Lower the resolution scale / render scale to 75-85% before lowering resolution.',
        'Use DLSS, FSR or XeSS on Performance if the game has it.',
        'Cap fps a little under what you average (for example 60) for smoother frame times.',
        'Shadows, volumetric fog, reflections and motion blur cost the most. Lower those first.',
        'Use fullscreen instead of borderless windowed when the game offers it.',
        'Close the browser, Discord overlay and launchers you are not using.',
        'Roblox: Settings > Graphics Mode Manual, then lower the Graphics Quality bars.',
        'Laptop: plug in, and in Settings > System > Display > Graphics set the game to High performance.'
    )
    foreach ($t in $tips) { Write-Host "  * $t" }
    Write-Host ''
}

# ===========================================================================
# 7. THE FIXES
#    Build the list from what the scan found, then ask about each one.
# ===========================================================================

function Get-FixList($Scan) {
    $fixes = New-Object System.Collections.ArrayList
    if ($Scan.PowerTarget -and ([string]$Scan.ActivePowerGuid -match "^$($script:GuidRx)$")) {
        $why = 'Keeps your CPU at full speed instead of saving power.'
        if ($Scan.IsLaptop) { $why += ' On a laptop this drains the battery faster.' }
        [void]$fixes.Add([pscustomobject]@{ Id = 'power'; Title = "Switch power plan to $($Scan.PowerTarget.Name)"; Why = $why; Admin = $false; Undoable = $true })
    }
    if ($Scan.GameModeOff) {
        [void]$fixes.Add([pscustomobject]@{ Id = 'gamemode'; Title = 'Turn on Game Mode'; Why = 'Windows gives your game priority and pauses update installs while you play.'; Admin = $false; Undoable = $true })
    }
    if ($Scan.DvrOn) {
        $dvrWhy = if ($Scan.DualX3D) { "Stops background recording. Game Bar itself stays on, because AMD's X3D driver uses it to spot games." } else { 'Stops background recording. Win+Alt+R recording stops working until you undo.' }
        [void]$fixes.Add([pscustomobject]@{ Id = 'dvr'; Title = 'Turn off Xbox Game Bar capture'; Why = $dvrWhy; Admin = $false; Undoable = $true })
    }
    if ($Scan.StartupOffer.Count -gt 0) {
        [void]$fixes.Add([pscustomobject]@{ Id = 'startup'; Title = "Choose startup apps to disable ($($Scan.StartupOffer.Count) found)"; Why = 'Fewer apps running in the background = more CPU and RAM for games. You pick each one.'; Admin = $false; Undoable = $true })
    }
    if ($Scan.TaskOffer.Count -gt 0) {
        [void]$fixes.Add([pscustomobject]@{ Id = 'sched-tasks'; Title = "Choose scheduled tasks to turn off ($($Scan.TaskOffer.Count) found, optional, needs admin)"; Why = "Other apps' tasks that start on their own (when you sign in, every day, every hour) can begin in the middle of a game. You pick each one. An updater keeps its app safe, so only turn one off if you'll update that app yourself. -Undo turns them back on."; Admin = $true; Undoable = $true })
    }
    if ($LowEnd -and $Scan.AnimOn) {
        [void]$fixes.Add([pscustomobject]@{ Id = 'vfx'; Title = 'Visual effects: best performance'; Why = 'Turns off window animations, taskbar animations and shadows. Sign out and back in to see it.'; Admin = $false; Undoable = $true })
    }
    if ($LowEnd -and $Scan.TransparencyOn) {
        [void]$fixes.Add([pscustomobject]@{ Id = 'transparency'; Title = 'Turn off transparency effects'; Why = 'Makes the taskbar and menus solid. Saves a little GPU work.'; Admin = $false; Undoable = $true })
    }
    if ($LowEnd -and $Scan.BgAppsOn -and -not $Scan.IsWin11) {
        [void]$fixes.Add([pscustomobject]@{ Id = 'bgapps'; Title = 'Stop Store apps running in the background'; Why = 'Saves RAM and CPU. Some Store apps (Mail, Phone Link) may stop sending notifications.'; Admin = $false; Undoable = $true })
    }
    if ($Scan.WidgetsOn) {
        [void]$fixes.Add([pscustomobject]@{ Id = 'widgets'; Title = 'Turn off Widgets and web results in Start search'; Why = 'Widgets and its web views can wake up while you play. Start search stays, only web results go. Sign out and back in to see it.'; Admin = $false; Undoable = $true })
    }
    if ($Scan.TipsOn) {
        [void]$fixes.Add([pscustomobject]@{ Id = 'tips'; Title = 'Turn off Windows tips, suggestions and ads'; Why = 'Stops suggested apps in Start, tips pop-ups and the advertising ID. Your own settings only.'; Admin = $false; Undoable = $true })
    }
    if ($Scan.FastStartupOn) {
        [void]$fixes.Add([pscustomobject]@{ Id = 'fast-startup'; Title = 'Turn off Fast Startup (optional, needs admin)'; Why = 'Shut down will then fully restart Windows and your drivers, the same as Restart does. Your PC may take a few seconds longer to start. Hibernation itself stays as it is. Takes effect the next time you shut down.'; Admin = $true; Undoable = $true })
    }
    if ($Scan.DeliverySharingOn) {
        [void]$fixes.Add([pscustomobject]@{ Id = 'delivery-opt'; Title = 'Stop sharing Windows updates with other PCs (optional, needs admin)'; Why = 'Windows stops uploading parts of updates and Store apps to other PCs. Windows Update keeps working and downloads straight from Microsoft. No Windows service is changed. Takes effect after a restart.'; Admin = $true; Undoable = $true })
    }
    if ($Scan.HubDesktop -and @($Scan.HubTargets).Count -gt 0) {
        $hubList = (@($Scan.HubTargets) | ForEach-Object { "$($_.Name) ($($_.Id))" }) -join '; '
        [void]$fixes.Add([pscustomobject]@{ Id = 'usb-hub-power'; Title = 'Stop Windows turning off your mouse/keyboard USB hub (optional, needs admin)'; Why = "Unticks Device Manager's `"$($script:HubBox)`" only on the hubs your mouse, keyboard or receiver is on: $hubList. Uses a little more power. It's a separate switch from USB selective suspend, and -Undo ticks it again."; Admin = $true; Undoable = $true })
    }
    if ($Scan.AccessArmed) {
        [void]$fixes.Add([pscustomobject]@{ Id = 'access-hotkeys'; Title = 'Turn off the Sticky, Filter and Toggle Keys shortcuts (optional)'; Why = 'Stops Shift five times, or holding right Shift or Num Lock, from opening an Accessibility box mid-game. Only the shortcuts change: the features stay in Settings > Accessibility > Keyboard, and any you have on are left alone.'; Admin = $false; Undoable = $true })
    }
    if ($Scan.CopilotOn) {
        [void]$fixes.Add([pscustomobject]@{ Id = 'copilot-off'; Title = 'Turn off the older Copilot sidebar (optional, needs admin)'; Why = 'Sets your own Turn off Windows Copilot policy. The new Copilot app ignores it: to remove that app, go to Settings > Apps > Installed apps. Undo needs administrator too. Sign out and back in to see it.'; Admin = $true; Undoable = $true })
    }
    if ($Scan.RecallFix) {
        [void]$fixes.Add([pscustomobject]@{ Id = 'recall-off'; Title = 'Stop Recall saving snapshots (optional, needs admin)'; Why = "Sets your own policy so Recall stops saving snapshots. Windows also deletes the snapshots it already saved, and Undo can't bring those back. Recall itself stays installed. Undo needs administrator too. Sign out and back in to see it."; Admin = $true; Undoable = $true })
    }
    if ($Scan.StorePlan -and $Scan.StorePlan.Write) {
        [void]$fixes.Add([pscustomobject]@{ Id = 'store-bg-deny'; Title = 'Keep preinstalled Store apps from running in the background (optional, needs admin)'; Why = "Adds $(Join-Names $Scan.StorePlan.Labels) to the PC's list of apps that may never run in the background. Apps already on the list stay, and the apps stay installed and open as normal. Windows Settings will say some settings are managed by your organization. Phone Link stops showing phone notifications until you open it. Undo needs administrator too. Sign out and back in to see it."; Admin = $true; Undoable = $true })
    }
    if ($Scan.BrowserFix) {
        [void]$fixes.Add([pscustomobject]@{ Id = 'browser-bg'; Title = "Stop $(Join-Names $Scan.BrowserFix) running after you close $(if (@($Scan.BrowserFix).Count -gt 1) { 'them' } else { 'it' }) (optional, needs admin)"; Why = "Sets the browser's own policies so it closes fully and doesn't start early with Windows. It may open a moment slower. The browser will say it's managed by your organization. A value a policy already set is left alone. Undo needs administrator too. Close the browser to see it."; Admin = $true; Undoable = $true })
    }
    if ($Scan.RestartAppsOn) {
        [void]$fixes.Add([pscustomobject]@{ Id = 'restart-apps'; Title = "Don't reopen apps after you sign in (optional)"; Why = "Apps you left open won't start again by themselves after a restart, so they don't take RAM before your game. Same as Settings > Accounts > Sign-in options. Takes effect the next time you sign out."; Admin = $false; Undoable = $true })
    }
    if ($Scan.TempBytes -gt 50MB) {
        $mb = [math]::Round($Scan.TempBytes / 1MB)
        [void]$fixes.Add([pscustomobject]@{ Id = 'temp'; Title = "Clean $mb MB of old files in your temp folder"; Why = 'Only files older than 1 day in your own temp folder. This one CAN''T be undone, but apps don''t need these files.'; Admin = $false; Undoable = $false })
    }
    if ($Scan.CrashBytes -gt 32MB) {
        [void]$fixes.Add([pscustomobject]@{ Id = 'crash-dumps'; Title = "Delete $(Format-Size $Scan.CrashBytes) of old crash dumps (optional)"; Why = "Copies of an app's memory that Windows saved when one of your apps crashed, for its makers to debug. Only files older than 1 day in your own CrashDumps folder. Frees space, not fps, and this one CAN'T be undone."; Admin = $false; Undoable = $false })
    }
    if ($Scan.RecycleBin -and $Scan.RecycleBin.Bytes -gt 100MB) {
        [void]$fixes.Add([pscustomobject]@{ Id = 'recycle-bin'; Title = "Empty the Recycle Bin ($(Format-Size $Scan.RecycleBin.Bytes), optional)"; Why = "Deletes everything in the Recycle Bin on every drive, for good. Look inside it first: you can't get these files back afterwards. You're asked again with the size. Frees space, not fps."; Admin = $false; Undoable = $false })
    }
    # No fix for a check you chose to ignore.
    $kept = @($fixes | Where-Object { $area = $script:FixArea[$_.Id]; -not ($area -and ($Ignore | Where-Object { $_ -ieq $area })) })
    return , $kept
}

# Which report row each fix belongs to, so -Ignore can skip its fix.
$script:FixArea = @{
    power = 'Power plan'; gamemode = 'Game Mode'; dvr = 'Game Bar capture'; startup = 'Startup apps'
    vfx = 'Visual effects'; transparency = 'Transparency'; bgapps = 'Background apps'
    widgets = 'Widgets'; tips = 'Tips and ads'; temp = 'Temp files'; 'fast-startup' = 'Fast Startup'
    'delivery-opt' = 'Delivery Optimization'; 'access-hotkeys' = 'Accessibility shortcuts'
    'copilot-off' = 'Copilot'; 'recall-off' = 'Recall'; 'usb-hub-power' = 'USB hub power saving'; 'store-bg-deny' = 'Store apps in background'
    'browser-bg' = 'Browsers in background'; 'restart-apps' = 'Restart apps'
}

# Every name -Ignore understands (the report's row names).
$script:CheckAreas = @(
    'Power plan', 'Laptop power mode', 'Battery saver', 'PC type', 'Charger', 'GPU driver', 'Other GPU',
    'RAM size', 'RAM speed', 'RAM', 'RAM channels', 'CPU', 'Startup apps', 'Background CPU', 'Top RAM users',
    'Background', 'Game overlays', 'RGB and device apps', 'Disk space', 'Drive type', 'Temp files', 'Shader caches',
    'Game Mode', 'Game Bar capture', 'GPU scheduling', 'Visual effects', 'Transparency', 'Background apps',
    'Widgets', 'Tips and ads', 'Fast Startup', 'Uptime', 'Delivery Optimization', 'Accessibility shortcuts',
    'Copilot', 'Recall', 'Other optimizers', 'FACEIT and PawnIO', 'RAM sticks', 'Page file', 'Graphics driver resets', 'Hardware errors',
    'Secure Boot', 'USB hub power saving', 'Preinstalled apps', 'Store apps in background', 'Browsers in background', 'Restart apps', 'Xbox mode'
)

function Invoke-Fix($Fix, $Scan, [bool]$IsAdmin) {
    switch ($Fix.Id) {
        'power' {
            Set-PowerPlan -Guid $Scan.PowerTarget.Guid -OldGuid $Scan.ActivePowerGuid -OldName $Scan.ActivePowerName
        }
        'gamemode' {
            Set-RegValue 'HKCU:\Software\Microsoft\GameBar' 'AutoGameModeEnabled' 1 'DWord'
            Set-RegValue 'HKCU:\Software\Microsoft\GameBar' 'AllowAutoGameMode' 1 'DWord'
        }
        'dvr' {
            Set-RegValue 'HKCU:\Software\Microsoft\Windows\CurrentVersion\GameDVR' 'AppCaptureEnabled' 0 'DWord'
            Set-RegValue 'HKCU:\Software\Microsoft\Windows\CurrentVersion\GameDVR' 'HistoricalCaptureEnabled' 0 'DWord'
            # On Ryzen X3D chips AMD's driver needs Game Bar to spot games.
            if (-not $Scan.DualX3D) { Set-RegValue 'HKCU:\System\GameConfigStore' 'GameDVR_Enabled' 0 'DWord' }
        }
        'startup' {
            $changed = 0
            Write-Host '    Pick each app. Enter = keep it. Anything you disable can be turned back on in Task Manager > Startup, or with -Undo.' -ForegroundColor DarkGray
            foreach ($item in $Scan.StartupOffer) {
                $hint = if ($item.UsuallySafe) { ' (usually safe to disable)' } else { '' }
                if (Test-NoisyStartup $item) { $hint += ' (runs in the background)' }
                Write-Host ''
                Write-Host "    $($item.Name)$hint" -ForegroundColor White
                Write-Host "      $($item.Command)" -ForegroundColor DarkGray
                if ($item.Scope -eq 'Machine' -and -not $IsAdmin) {
                    Write-Host '      Installed for all users, needs admin. Skipped.' -ForegroundColor Yellow
                    continue
                }
                if (Read-YesNo '      Disable at startup?') {
                    # One app Windows refuses doesn't stop the others.
                    try {
                        Disable-StartupItem $item
                        Write-Host '      Disabled.' -ForegroundColor Green
                        $changed++
                    }
                    catch { Write-Host "      Could not disable: $($_.Exception.Message)" -ForegroundColor Red }
                }
            }
            if ($changed -eq 0) { $script:FixNoChange = $true }
        }
        'sched-tasks' {
            if (-not $IsAdmin) { throw 'needs this script running as administrator' }
            $changed = 0
            Write-Host '    Pick each task. Enter = keep it on. Nothing is deleted, and -Undo turns them back on.' -ForegroundColor DarkGray
            foreach ($task in $Scan.TaskOffer) {
                Write-Host ''
                Write-Host "    $($task.Path)$($task.Name)" -ForegroundColor White
                Write-Host "      $($task.Exe)" -ForegroundColor DarkGray
                if (Read-YesNo '      Turn this task off?') {
                    # One task Windows refuses doesn't stop the others.
                    try {
                        Disable-ThirdPartyTask $task.Path $task.Name
                        Write-Host '      Turned off.' -ForegroundColor Green
                        $changed++
                    }
                    catch { Write-Host "      Could not turn it off: $($_.Exception.Message)" -ForegroundColor Red }
                }
            }
            if ($changed -eq 0) { $script:FixNoChange = $true }
        }
        'vfx' {
            Set-RegValue 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Explorer\VisualEffects' 'VisualFXSetting' 3 'DWord'   # 3 = custom
            Set-RegValue 'HKCU:\Control Panel\Desktop\WindowMetrics' 'MinAnimate' '0' 'String'
            Set-RegValue 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced' 'TaskbarAnimations' 0 'DWord'
            Set-RegValue 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced' 'ListviewAlphaSelect' 0 'DWord'
            Set-RegValue 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced' 'ListviewShadow' 0 'DWord'
            Set-RegValue 'HKCU:\Software\Microsoft\Windows\DWM' 'EnableAeroPeek' 0 'DWord'
        }
        'transparency' {
            Set-RegValue 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Themes\Personalize' 'EnableTransparency' 0 'DWord'
        }
        'bgapps' {
            Set-RegValue 'HKCU:\Software\Microsoft\Windows\CurrentVersion\BackgroundAccessApplications' 'GlobalUserDisabled' 1 'DWord'
            # Settings' own copy of the switch, so Settings shows it off too (same as the app).
            Set-RegValue $script:SearchKey 'BackgroundAppGlobalToggle' 0 'DWord'
        }
        'widgets' {
            # Some Windows 11 builds won't let any app change the Widgets
            # button. Then its backup entry goes, the rest still applies.
            $id = "reg|$($script:ExplorerAdvancedKey)|TaskbarDa"
            $isNew = -not $script:BackupIds.ContainsKey($id)
            try { Set-RegValue $script:ExplorerAdvancedKey 'TaskbarDa' 0 'DWord' }
            catch {
                if ($isNew -and $script:BackupIds.ContainsKey($id)) {
                    $was = @($script:BackupEntries | Where-Object { $_.Id -eq $id })[0]
                    $unchanged = if ($was.Existed) { Test-RegValueIs -Path $was.Path -Name $was.Name -Expected $was.Value -Kind $was.Kind } else { -not (Test-RegValuePresent -Path $was.Path -Name $was.Name) }
                    if ($unchanged) {
                        $script:BackupEntries.Remove($was)
                        $script:BackupIds.Remove($id)
                        Save-Backup
                    }
                }
                Write-Host '    Windows wouldn''t let this script change the Widgets button on this PC. Turn it off in Settings > Personalization > Taskbar.' -ForegroundColor Yellow
            }
            Set-RegValue $script:SearchKey 'BingSearchEnabled' 0 'DWord'
            if ($IsAdmin) { Set-RegValue $script:SearchPolicyKey 'DisableSearchBoxSuggestions' 1 'DWord' }
        }
        'tips' {
            foreach ($t in $script:TipsValues) { Set-RegValue $t.Path $t.Name 0 'DWord' }
        }
        'fast-startup' {
            # One machine-wide value, so admin only. Read again right before,
            # with the same rule as the scan, so nothing is written blind.
            if (-not $IsAdmin) { throw 'needs this script running as administrator' }
            $now = Get-FastStartupNow
            if ($now.State -eq 'On' -and $now.Source -eq $script:FastStartupRequired) { throw 'a policy on this PC requires Fast Startup, so this script left it alone' }
            if ($now.State -eq 'Off') { Write-Host '    Fast Startup was already off.' -ForegroundColor DarkGray; $script:FixNoChange = $true; return }
            if ($now.State -ne 'On') { throw "Windows wouldn't say whether Fast Startup is on, so nothing changed" }
            # Backed up first, then written and read back.
            Set-RegValue $script:SessionPowerKey 'HiberbootEnabled' 0 'DWord'
            Write-Host '    Fast Startup is off. Your next Shut down fully restarts Windows and your drivers.' -ForegroundColor DarkGray
        }
        'usb-hub-power' {
            # Desktops only, admin only. Read again right before, with the same
            # rules as the scan, and only hubs Windows lists as USB hubs now.
            if (-not $IsAdmin) { throw 'needs this script running as administrator' }
            if ($Scan.IsLaptop -or -not (Test-KnownDesktop)) { throw "Windows doesn't say this PC is a desktop, so the USB hubs were left as they are" }
            $hubs = Get-InputHubs
            if ($hubs.Count -eq 0) { throw "Windows doesn't show a USB mouse, keyboard or receiver on a hub now, so nothing changed" }
            Read-HubPower $hubs
            $targets = @($hubs | Where-Object { $_.State -eq 'On' -and (Test-HubInstanceOk ([string]$_.Instance)) })
            if ($targets.Count -eq 0) {
                if (@($hubs | Where-Object { $_.State -ne 'Off' }).Count -eq 0) { Write-Host '    Windows already keeps those hubs awake.' -ForegroundColor DarkGray; $script:FixNoChange = $true; return }
                throw "Windows wouldn't say whether it may turn off those hubs, so nothing changed"
            }
            foreach ($t in $targets) { Assert-LiveHub ([string]$t.Instance) }
            # Backed up first (only the first original is kept), then written and read back.
            $added = $false
            foreach ($t in $targets) {
                $id = "usbhub|$($t.Instance)"
                if ($script:BackupIds.ContainsKey($id)) { continue }
                [void]$script:BackupEntries.Add([pscustomobject][ordered]@{ Id = $id; Type = 'UsbHubPower'; Path = [string]$t.Instance; Existed = $true; Kind = 'Enable'; Value = 1; Label = [string]$t.Name })
                $script:BackupIds[$id] = $true
                $added = $true
            }
            if ($added) { Save-Backup }
            Set-HubEnable ([string[]]@($targets | ForEach-Object { [string]$_.Instance })) $false
            foreach ($t in $targets) {
                if ((Get-HubEnable ([string]$t.Instance)) -ne $false) { throw "Windows still shows power saving on for $($t.Name). -Undo can put it back as it was" }
                Write-Host "    Windows won't turn off $($t.Name) any more." -ForegroundColor DarkGray
            }
        }
        'delivery-opt' {
            # Machine-wide, so admin only. Read again right before with the
            # scan's rule. Never the policy, never a service.
            if (-not $IsAdmin) { throw 'needs this script running as administrator' }
            $now = Get-DeliveryNow
            if ($now.Source -eq $script:DoFromPolicy) { throw 'a policy on this PC decides update sharing, so this script left it alone' }
            if ($now.State -eq 'Off') { Write-Host '    Update sharing was already off.' -ForegroundColor DarkGray; $script:FixNoChange = $true; return }
            if ($now.State -ne 'On') { throw "Windows wouldn't say whether update sharing is on, so nothing changed" }
            # Backed up first, then written and read back. Settings' copy is
            # kept in step only where Windows already keeps one.
            Set-RegValue $script:DoConfigKey 'DODownloadMode' 0 'DWord'
            if ($null -ne (Read-RegSetting $script:DoSettingsKey 'DownloadMode').Value) {
                Set-RegValue $script:DoSettingsKey 'DownloadMode' 0 'DWord'
            }
            Write-Host '    Update sharing is off after you restart your PC. Windows Update keeps working and downloads straight from Microsoft.' -ForegroundColor DarkGray
        }
        'access-hotkeys' {
            # Your own account, no admin. Read again right before. Only bit
            # 0x4 of each shortcut that can pop up; every other bit stays.
            $now = Get-AccessNow
            if ($now.State.State -eq 'Off') { Write-Host '    The Accessibility shortcuts were already off.' -ForegroundColor DarkGray; $script:FixNoChange = $true; return }
            if ($now.State.State -ne 'On') { throw "Windows wouldn't say how its Accessibility shortcuts are set, so nothing changed" }
            $later = $false
            for ($i = 0; $i -lt 3; $i++) {
                $f = $now.Flags[$i]
                if (-not (Test-HotkeyArmed $f)) { continue }
                $new = ([long]$f) -band (-bnot [long]$script:AccessHotkey) -band 0xFFFFFFFFL
                $a = $script:AccessShortcuts[$i]
                # Backed up first, then written and read back.
                Set-RegValue $a.Path 'Flags' ([string]$new) 'String'
                if ($null -eq $now.Live[$i]) { $later = $true; continue }
                [void](Set-AccessLive $i $new)
                if ((Get-AccessLive)[$i] -ne $new) { throw "$($a.Setting) is saved, but Windows still runs the old switch" }
            }
            Write-Host '    The Sticky, Filter and Toggle Keys shortcuts are off. The features stay in Settings > Accessibility > Keyboard.' -ForegroundColor DarkGray
            if ($later) { Write-Host '    Part of it shows after you sign out and back in.' -ForegroundColor DarkGray }
        }
        'copilot-off' {
            # Your own policy key, so admin only. The PC's policy is never written.
            if ([Environment]::OSVersion.Version.Build -lt 22000) { throw 'this setting is only on Windows 11' }
            $now = Get-CopilotNow
            if ($now.Source -eq $script:CopilotFromPolicy) { throw 'a policy on this PC decides Copilot, so this script left it alone' }
            if ($now.State -eq 'Off') { Write-Host '    The older Copilot sidebar was already off.' -ForegroundColor DarkGray; $script:FixNoChange = $true; return }
            if ($now.State -ne 'On') { throw "Windows wouldn't say how the Copilot policy is set, so nothing changed" }
            if (-not $IsAdmin) { throw 'needs this script running as administrator' }
            Set-RegValue $script:CopilotPolicyUser 'TurnOffWindowsCopilot' 1 'DWord'
            Write-Host '    The older Copilot sidebar is off after you sign out and back in. The new Copilot app ignores this setting; you can remove it in Settings > Apps > Installed apps.' -ForegroundColor DarkGray
        }
        'recall-off' {
            # Your own policy key, so admin only. The PC's policies are never written.
            $b = [Environment]::OSVersion.Version.Build
            if (-not (Test-RecallPolicySupported $b)) { throw 'this needs Windows 11 24H2 (26100.3915 or later) on Pro, Enterprise or Education' }
            $now = Get-RecallNow $b
            if ($null -eq $now) { Write-Host "    Recall isn't switched on in Windows here, so there was nothing to change." -ForegroundColor DarkGray; $script:FixNoChange = $true; return }
            if ($now.Source -eq $script:RecallFromPolicy) { throw 'a policy on this PC decides Recall, so this script left it alone' }
            if ($now.State -eq 'Off') { Write-Host '    Recall was already set not to save snapshots.' -ForegroundColor DarkGray; $script:FixNoChange = $true; return }
            if ($now.State -ne 'On') { throw "Windows wouldn't say how Recall is set, so nothing changed" }
            if (-not $IsAdmin) { throw 'needs this script running as administrator' }
            Set-RegValue $script:WindowsAiPolicyUser 'DisableAIDataAnalysis' 1 'DWord'
            Write-Host "    Recall stops saving snapshots after you sign out and back in, and Windows deletes the ones it saved. Undo puts the setting back, not the deleted snapshots." -ForegroundColor DarkGray
        }
        'store-bg-deny' {
            # The PC's policy, as administrator. Only adds to the list; what's
            # there stays. A policy that decides for every app is left alone.
            $b = [Environment]::OSVersion.Version.Build
            if ($b -lt 22000) { throw 'this setting is only on Windows 11' }
            if (-not (Test-PolicyEdition)) { throw "Windows Home doesn't follow the background apps policy, so nothing changed" }
            $pk = Get-InstalledPackages
            if ($pk.Error) { throw "Windows wouldn't list your Store apps, so nothing changed" }
            $mode = Read-RegSetting $script:AppPrivacyKey 'LetAppsRunInBackground'
            $deny = Read-DenyList
            $why = Get-FirstError @($mode, $deny)
            if ($why) { throw "Windows wouldn't let this script read the background apps policy, so nothing changed" }
            $plan = Get-StorePlan $mode $deny $pk.Value
            if ($plan.Error) { throw $plan.Error }
            if (-not $plan.Write) { Write-Host '    Those apps were already kept from running in the background.' -ForegroundColor DarkGray; $script:FixNoChange = $true; return }
            if (-not $IsAdmin) { throw 'needs this script running as administrator' }
            Set-RegValue $script:AppPrivacyKey $script:DenyValue $plan.Write.Value $plan.Write.Kind
            if ($plan.SetMode) { Set-RegValue $script:AppPrivacyKey 'LetAppsRunInBackground' 0 'DWord' }
            Write-Host "    $(Join-Names $plan.Labels) can't run in the background after you sign out and back in. They stay installed." -ForegroundColor DarkGray
        }
        'browser-bg' {
            # The browsers' own policies, as administrator. Only values that
            # aren't set yet; a value a policy set is left alone.
            $br = Get-BrowserReads
            $found = @($br.Values | Where-Object { $_.Found })
            if ($found.Count -eq 0) { throw "neither Edge nor Chrome is installed, so nothing changed" }
            if (Get-FirstError @($found | ForEach-Object { $_.Read })) { throw "Windows wouldn't let this script read the browser policies, so nothing changed" }
            $todo = @($found | Where-Object { $null -eq $_.Read.Value })
            if ($todo.Count -eq 0) { Write-Host '    The browser policies were already set, so nothing changed.' -ForegroundColor DarkGray; $script:FixNoChange = $true; return }
            if (-not $IsAdmin) { throw 'needs this script running as administrator' }
            foreach ($t in $todo) { Set-RegValue $t.Key $t.Name 0 'DWord' }
            # Only the browsers this changed: one a policy already set stays as it was.
            $changed = @(@('Edge', 'Chrome') | Where-Object { $n = $_; $todo | Where-Object { ($_.Label -like "$n *") } })
            $verb = if ($changed.Count -gt 1) { 'close' } else { 'closes' }
            Write-Host "    $(Join-Names $changed) $verb fully the next time you close $(if ($changed.Count -gt 1) { 'them' } else { 'it' })." -ForegroundColor DarkGray
        }
        'restart-apps' {
            $now = Get-RestartAppsState (Read-RegSetting $script:WinlogonUser 'RestartApps')
            if ($now.State -eq 'Off') { Write-Host '    Apps already stay closed after you sign in.' -ForegroundColor DarkGray; $script:FixNoChange = $true; return }
            if ($now.State -ne 'On') { throw "Windows wouldn't say how this is set, so nothing changed" }
            Set-RegValue $script:WinlogonUser 'RestartApps' 0 'DWord'
            Write-Host "    Apps you left open won't come back the next time you sign in." -ForegroundColor DarkGray
        }
        'crash-dumps' {
            $root = Get-SafeLocalRoot 'CrashDumps'   # checked again right before deleting
            if (-not $root) { throw 'the crash dumps folder did not pass the safety check, so nothing was deleted' }
            $r = Remove-OldFilesUnder $root
            # Nothing deleted means nothing changed: no "Deleted" in History.
            if ($r[0] -eq 0) { Write-Host '    No crash dumps were deleted.' -ForegroundColor DarkGray; $script:FixNoChange = $true }
            else { Write-Host ("    Deleted {0} crash dump(s), freed {1}." -f $r[0], (Format-Size $r[1])) -ForegroundColor Green }
            if ($r[2] -gt 0) { Write-Host ("    {0} file(s) couldn't be deleted, so they stayed." -f $r[2]) -ForegroundColor DarkGray }
        }
        'recycle-bin' {
            $before = Get-RecycleBin
            if (-not $before) { throw "Windows didn't say what's in the Recycle Bin, so it was left as it is" }
            if ($before.Bytes -le 0) { Write-Host '    The Recycle Bin is already empty.' -ForegroundColor DarkGray; $script:FixNoChange = $true; return }
            # The second yes, with the size, like the app's second box.
            if (-not (Read-YesNo ("    Delete {0} in {1} item(s) in the Recycle Bin for good?" -f (Format-Size $before.Bytes), $before.Items))) {
                Write-Host '    Left as it is.' -ForegroundColor DarkGray; $script:FixNoChange = $true; return
            }
            # Something put in it while you answered wasn't part of your yes,
            # and a smaller bin can still hold a new file if another was restored.
            $now = Get-RecycleBin
            if (-not $now -or $now.Bytes -ne $before.Bytes -or $now.Items -ne $before.Items) { throw 'the Recycle Bin changed since you said yes, so it was left as it is' }
            Clear-RecycleBin -Force -ErrorAction Stop
            $after = Get-RecycleBin
            $left = if ($after) { $after.Bytes } else { 0 }
            Write-Host ("    Emptied the Recycle Bin and freed {0}." -f (Format-Size ([math]::Max(0, $before.Bytes - $left)))) -ForegroundColor Green
            if ($after -and $after.Bytes -gt 0) { Write-Host ("    {0} stayed (often a file an open app is still using)." -f (Format-Size $after.Bytes)) -ForegroundColor DarkGray }
        }
        'temp' {
            $root = Get-SafeTempRoot       # check the folder again right before deleting
            if (-not $root) { throw 'Temp folder did not pass the safety check, so nothing was deleted.' }
            $deleted = 0; $freed = 0; $left = 0
            $cutoff = (Get-Date).AddDays(-1)
            foreach ($f in Get-OldTempFiles $root) {
                # Each file is checked again right before it goes.
                $gone = $false
                try { $gone = Remove-OldTempFile -Root $root -Path $f.FullName -Cutoff $cutoff } catch { $gone = $false }
                if ($gone) { $deleted++; $freed += $f.Length }
                else { $left++ }   # in use, locked, or no longer safe: leave it alone
            }
            # Nothing deleted means nothing changed: no "Deleted" in History.
            if ($deleted -eq 0) { Write-Host '    No temp files were deleted.' -ForegroundColor DarkGray; $script:FixNoChange = $true }
            else { Write-Host ("    Deleted {0} files, freed {1} MB." -f $deleted, [math]::Round($freed / 1MB)) -ForegroundColor Green }
            if ($left -gt 0) {
                Write-Host ("    {0} file(s) couldn't be deleted (often because an open app is using them), so they stayed." -f $left) -ForegroundColor DarkGray
            }
        }
    }
}

# ===========================================================================
# 8. MAIN
# ===========================================================================

Show-Banner

if ($Undo) {
    if (-not (Enter-FilesLock)) {
        Write-LockBusy
        return
    }
    try { Invoke-Undo }
    finally { Exit-FilesLock }
    return
}

$isAdmin = Test-IsAdmin
foreach ($name in $Ignore) {
    if (-not ($script:CheckAreas | Where-Object { $_ -ieq $name })) {
        Write-Host "  -Ignore: no check is called '$name', so nothing was ignored for it. Names look like 'Game Mode' or 'Visual effects'." -ForegroundColor Yellow
    }
}
Write-Host '  Scanning your PC (read-only, nothing changes yet)...' -ForegroundColor Cyan
$before = Invoke-Scan
Show-Report $before

if ($before.LooksLowEnd -and -not $LowEnd) {
    Write-Host '  Your PC looks like it could use low-end mode. Try: .\fps-booster.ps1 -LowEnd' -ForegroundColor Yellow
    Write-Host ''
}
if ($LowEnd) { Show-LowEndTips }

if ($ScanOnly) {
    Write-Host '  Scan only: nothing was changed. Run without -ScanOnly to see the fixes.' -ForegroundColor Cyan
    return
}

$fixes = Get-FixList $before
if ($fixes.Count -eq 0) {
    Write-Host '  Nothing for this script to fix. The remaining tips above are up to you.' -ForegroundColor Green
    return
}

Write-Host '  ================ SAFE FIXES ================' -ForegroundColor Cyan
if ($isAdmin) {
    Write-Host '  Running as admin: every fix is available.' -ForegroundColor DarkGray
}
else {
    Write-Host '  Not running as admin. That is fine for most fixes. Fixes marked' -ForegroundColor DarkGray
    Write-Host '  "(needs admin)" and startup apps installed "for all users" will be skipped.' -ForegroundColor DarkGray
}
Write-Host "  Backup file: $BackupPath" -ForegroundColor DarkGray
Write-Host '  While the questions below are open, the TweakHawk app can''t change settings.' -ForegroundColor DarkGray
Write-Host ''

# Held from loading the backup until the last fix, so the app can't change
# the backup file in between.
if (-not (Enter-FilesLock)) {
    Write-LockBusy
    return
}
$applied = New-Object System.Collections.ArrayList
try {
    # Load any earlier backup so a second run never overwrites your true originals.
    # If the file is damaged we stop, instead of writing over it.
    try { Import-Backup }
    catch {
        Write-Host "  The backup file at $BackupPath can't be read, so no fixes will run." -ForegroundColor Red
        Write-Host '  Rename or move that file if you want to start fresh.' -ForegroundColor Red
        return
    }
    $i = 0
    foreach ($fix in $fixes) {
        $i++
        Write-Host ("  [{0}/{1}] {2}" -f $i, $fixes.Count, $fix.Title) -ForegroundColor White
        Write-Host "        $($fix.Why)" -ForegroundColor DarkGray
        # Asked only when it can work: without admin it would just fail and
        # leave a "Didn't work" line in History.
        if ($fix.Admin -and -not $isAdmin) { Write-Host '        Needs this script running as administrator. Skipped.' -ForegroundColor Yellow; Write-Host ''; continue }
        if (-not (Read-YesNo '        Apply this fix?')) { Write-Host '        Skipped.' -ForegroundColor DarkGray; Write-Host ''; continue }
        $mark = $script:BackupEntries.Count
        try {
            # Set by Invoke-Fix when it changed nothing (already set, every
            # app kept, or "no" to deleting for good), so History and the
            # Applied list only show what really changed.
            $script:FixNoChange = $false
            Invoke-Fix -Fix $fix -Scan $before -IsAdmin $isAdmin
            if ($script:FixNoChange) { Write-Host '        Nothing changed.' -ForegroundColor DarkGray; Write-Host ''; continue }
            [void]$applied.Add($fix.Title)
            $texts = if ($fix.Id -eq 'startup') { @('Starting with Windows', 'Turned off') } else { Get-HistoryTexts $mark }
            if ($null -eq $texts) {
                $texts = if (-not $fix.Undoable) { @('Files were there', "Deleted (can't be undone)") } else { @('Saved by an earlier change', 'Applied') }
            }
            Add-HistoryEntry $fix.Id $fix.Title $texts[0] $texts[1] 'applied'
            Write-Host '        Done.' -ForegroundColor Green
        }
        catch {
            Add-HistoryEntry $fix.Id $fix.Title 'As it was' "Didn't work" 'failed'
            Write-Host "        Could not apply: $($_.Exception.Message)" -ForegroundColor Red
        }
        Write-Host ''
    }
}
finally {
    Save-History
    Exit-FilesLock
}

if ($applied.Count -eq 0) {
    Write-Host '  No changes made.' -ForegroundColor Cyan
    return
}

Write-Host '  Re-scanning to see your new score...' -ForegroundColor Cyan
$after = Invoke-Scan
Write-Score $before.Score 'BEFORE'
Write-Score $after.Score 'AFTER '
Write-Host '  Applied:' -ForegroundColor Green
foreach ($a in $applied) { Write-Host "   + $a" -ForegroundColor Green }
Write-Host ''
Write-Host '  Test it: check fps in the same spot of the same game before and after' -ForegroundColor White
Write-Host '  (Steam overlay, NVIDIA overlay or the game''s own fps counter).' -ForegroundColor White
Write-Host '  Restart or sign out so every change kicks in.' -ForegroundColor White
Write-Host '  Changed your mind? Run: .\fps-booster.ps1 -Undo' -ForegroundColor Yellow
