param(
    [Parameter(Mandatory)]
    [string] $Executable
)

$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName UIAutomationClient, UIAutomationTypes
Add-Type -TypeDefinition @'
using System;
using System.Runtime.InteropServices;

public static class TuskManagerSmokeWindow {
    [DllImport("user32.dll")]
    public static extern IntPtr GetForegroundWindow();

    [DllImport("user32.dll")]
    public static extern uint GetWindowThreadProcessId(IntPtr window, out uint processId);

    [DllImport("user32.dll")]
    public static extern uint GetDpiForWindow(IntPtr window);

    [DllImport("user32.dll", ExactSpelling = true)]
    private static extern int GetWindowLongW(IntPtr window, int index);

    public static bool IsTopmost(IntPtr window) {
        return (GetWindowLongW(window, -20) & 0x00000008) != 0;
    }

    [DllImport("user32.dll", ExactSpelling = true)]
    [return: MarshalAs(UnmanagedType.Bool)]
    private static extern bool PostMessageW(IntPtr window, uint message, UIntPtr wParam, IntPtr lParam);

    public static bool PostKey(IntPtr window, uint virtualKey, uint scanCode, bool extended) {
        uint flags = 1u | (scanCode << 16) | (extended ? 0x01000000u : 0u);
        return PostMessageW(window, 0x0100, (UIntPtr)virtualKey, (IntPtr)(long)flags)
            && PostMessageW(window, 0x0101, (UIntPtr)virtualKey, (IntPtr)(long)(flags | 0xC0000000u));
    }
}
'@

function Wait-Element(
    $Root,
    [string] $Name,
    [System.Windows.Automation.ControlType] $Type,
    [switch] $Absent,
    [switch] $Enabled
) {
    $condition = [System.Windows.Automation.PropertyCondition]::new(
        [System.Windows.Automation.AutomationElement]::NameProperty, $Name)
    if ($Type) {
        $typeCondition = [System.Windows.Automation.PropertyCondition]::new(
            [System.Windows.Automation.AutomationElement]::ControlTypeProperty, $Type)
        $condition = [System.Windows.Automation.AndCondition]::new($condition, $typeCondition)
    }

    $timer = [Diagnostics.Stopwatch]::StartNew()
    do {
        $element = $Root.FindFirst([System.Windows.Automation.TreeScope]::Descendants, $condition)
        if ($Absent) {
            if (-not $element) { return }
        } elseif ($element -and (-not $Enabled -or $element.Current.IsEnabled)) {
            return $element
        }
        Start-Sleep -Milliseconds 100
    } while ($timer.ElapsedMilliseconds -lt 10000)

    $expected = if ($Absent) { "'$Name' to disappear" } elseif ($Enabled) { "'$Name' to be enabled" } else { "'$Name'" }
    throw "Timed out waiting for $expected in TuskManager."
}

function Activate-Control($Root, [string] $Name, [System.Windows.Automation.ControlType] $Type = [System.Windows.Automation.ControlType]::Button) {
    $button = Wait-Element $Root $Name $Type -Enabled
    $pattern = $null
    if ($button.TryGetCurrentPattern([System.Windows.Automation.InvokePattern]::Pattern, [ref] $pattern)) {
        $pattern.Invoke()
    } elseif ($button.TryGetCurrentPattern([System.Windows.Automation.TogglePattern]::Pattern, [ref] $pattern)) {
        $pattern.Toggle()
    } else {
        throw "Control '$Name' does not expose an activation pattern."
    }
}

function Assert-Topmost([IntPtr] $Window, [bool] $Expected) {
    $timer = [Diagnostics.Stopwatch]::StartNew()
    do {
        if ([TuskManagerSmokeWindow]::IsTopmost($Window) -eq $Expected) { return }
        Start-Sleep -Milliseconds 100
    } while ($timer.ElapsedMilliseconds -lt 5000)
    throw "The window topmost state did not become $Expected."
}

function Assert-Appearance($Root, [string] $Name, [switch] $Select) {
    $radio = Wait-Element $Root $Name ([System.Windows.Automation.ControlType]::RadioButton)
    $choice = $radio.GetCurrentPattern([System.Windows.Automation.SelectionItemPattern]::Pattern)
    if ($Select) { $choice.Select() }
    $timer = [Diagnostics.Stopwatch]::StartNew()
    do {
        if ($choice.Current.IsSelected) { return }
        Start-Sleep -Milliseconds 100
    } while ($timer.ElapsedMilliseconds -lt 5000)
    throw "The appearance '$Name' was not selected."
}

function Invoke-SmokeSession([string] $Path, [scriptblock] $Scenario) {
    $app = Start-Process -FilePath $Path -PassThru -NoNewWindow
    try {
        # Cache the handle while the process is alive so PowerShell can report its exit code.
        $null = $app.Handle
        $timer = [Diagnostics.Stopwatch]::StartNew()
        do {
            $app.Refresh()
            if ($app.HasExited) { throw "TuskManager exited during launch with code $($app.ExitCode)." }
            if ($app.MainWindowHandle -ne [IntPtr]::Zero -and $app.MainWindowTitle -ceq 'TuskManager') { break }
            Start-Sleep -Milliseconds 100
        } while ($timer.ElapsedMilliseconds -lt 15000)

        if ($app.MainWindowTitle -cne 'TuskManager') { throw 'TuskManager did not open its main window.' }
        $window = $app.MainWindowHandle
        $root = [System.Windows.Automation.AutomationElement]::FromHandle($window)
        if ($root.Current.ProcessId -ne $app.Id) { throw 'The main window belongs to a different process.' }
        $null = Wait-Element $root 'Live'
        & $Scenario $root $app $window

        if (-not $app.CloseMainWindow() -or -not $app.WaitForExit(5000)) {
            throw 'TuskManager did not close cleanly.'
        }
        if ($app.ExitCode -ne 0) { throw "TuskManager exited with code $($app.ExitCode)." }
    }
    finally {
        if (-not $app.HasExited) { $app.Kill() }
        $app.Dispose()
    }
}

function Test-NativeSearch($Root, [int] $ProcessId, [IntPtr] $Window, $Search, $Value) {
    # Post to the test HWND only. Foreground state is checked before requesting input focus.
    if ([TuskManagerSmokeWindow]::GetForegroundWindow() -ne $Window) {
        Write-Warning 'Skipping native keyboard input because the test window is not foreground.'
        return
    }
    $query = "${ProcessId}~"
    $Value.SetValue($query)
    $Search.SetFocus()
    $timer = [Diagnostics.Stopwatch]::StartNew()
    while ((-not $Search.Current.HasKeyboardFocus -or $Value.Current.Value -cne $query) -and
        $timer.ElapsedMilliseconds -lt 2000) {
        Start-Sleep -Milliseconds 50
    }

    [uint32] $windowProcessId = 0
    $null = [TuskManagerSmokeWindow]::GetWindowThreadProcessId($Window, [ref] $windowProcessId)
    if ($windowProcessId -ne $ProcessId -or [TuskManagerSmokeWindow]::GetForegroundWindow() -ne $Window -or
        -not $Search.Current.HasKeyboardFocus) {
        Write-Warning 'Skipping native keyboard input because the test search focus could not be verified.'
        return
    }
    if ($Value.Current.Value -cne $query) { throw 'The process search did not receive the keyboard test query.' }

    # End positions the caret after the suffix, then Backspace reveals the PID match.
    if (-not [TuskManagerSmokeWindow]::PostKey($Window, 0x23, 0x4F, $true) -or
        -not [TuskManagerSmokeWindow]::PostKey($Window, 0x08, 0x0E, $false)) {
        throw 'Unable to post native keyboard input to the test window.'
    }
    $null = Wait-Element $Root ([string] $ProcessId) ([System.Windows.Automation.ControlType]::Text)
    if ($Value.Current.Value -cne [string] $ProcessId) { throw 'Native Backspace did not update the search field.' }
    Write-Output 'Native search keyboard input passed.'
}

function Test-ResizedLayout($Root, [IntPtr] $Window) {
    $transform = $null
    if (-not $Root.TryGetCurrentPattern([System.Windows.Automation.TransformPattern]::Pattern, [ref] $transform) -or
        -not $transform.Current.CanResize) {
        Write-Warning 'Skipping resize because the test window does not expose a resize pattern.'
        return
    }

    $dpi = [TuskManagerSmokeWindow]::GetDpiForWindow($Window)
    if ($dpi -eq 0) { throw 'Unable to read the test window DPI.' }
    $width = [math]::Round(900 * $dpi / 96)
    $height = [math]::Round(620 * $dpi / 96)
    $before = $Root.Current.BoundingRectangle
    $transform.Resize($width, $height)
    $timer = [Diagnostics.Stopwatch]::StartNew()
    do {
        $bounds = $Root.Current.BoundingRectangle
        if ($bounds.Width -ne $before.Width -or $bounds.Height -ne $before.Height) { break }
        Start-Sleep -Milliseconds 100
    } while ($timer.ElapsedMilliseconds -lt 5000)
    if ($bounds.Width -eq $before.Width -and $bounds.Height -eq $before.Height) {
        throw 'The test window did not resize.'
    }

    $search = Wait-Element $Root 'Search processes' ([System.Windows.Automation.ControlType]::Edit)
    if ($search.Current.IsOffscreen -or -not $bounds.Contains($search.Current.BoundingRectangle)) {
        throw 'The process search did not remain visible after resizing.'
    }
    Write-Output "Windows layout passed at $dpi DPI."
}

function Test-RunNewTask($Root, [string] $Profile) {
    $script = Join-Path $Profile 'launch fixture.ps1'
    $marker = Join-Path $Profile 'launch result.txt'
    $sample = 'spaces & %TEMP% stay literal'
    @'
param([string] $Marker, [string] $Sample)
$principal = [Security.Principal.WindowsPrincipal]::new([Security.Principal.WindowsIdentity]::GetCurrent())
$admin = $principal.IsInRole([Security.Principal.WindowsBuiltInRole]::Administrator)
$temporary = "$Marker.tmp"
[IO.File]::WriteAllLines($temporary, @([string] $PID, [string] $admin, $Sample))
[IO.File]::Move($temporary, $Marker)
'@ | Set-Content -LiteralPath $script -Encoding Ascii

    $edit = [System.Windows.Automation.ControlType]::Edit
    $valuePattern = [System.Windows.Automation.ValuePattern]::Pattern
    Activate-Control $Root 'Run new task'
    $executable = Wait-Element $Root 'Executable' $edit
    $executable.GetCurrentPattern($valuePattern).SetValue((Join-Path $Profile 'missing.exe'))
    Activate-Control $Root 'Run'
    $null = Wait-Element $Root 'Windows could not find the executable.'
    Activate-Control $Root 'Cancel'
    Wait-Element $Root 'Executable' $edit -Absent
    Activate-Control $Root 'Run new task'

    $principal = [Security.Principal.WindowsPrincipal]::new([Security.Principal.WindowsIdentity]::GetCurrent())
    $admin = $principal.IsInRole([Security.Principal.WindowsBuiltInRole]::Administrator)
    if ($admin) {
        $null = Wait-Element $Root 'This task will run with administrator privileges.'
    } else {
        $null = Wait-Element $Root 'This task will run with your current Windows user privileges.'
    }

    $executable = Wait-Element $Root 'Executable' $edit
    $program = $executable.GetCurrentPattern($valuePattern)
    if ($program.Current.Value -ne '') { throw 'Cancel did not clear the launch dialog.' }
    $program.SetValue((Join-Path ([Environment]::SystemDirectory) 'WindowsPowerShell\v1.0\powershell.exe'))
    $arguments = Wait-Element $Root 'Arguments (optional)' $edit
    $arguments.GetCurrentPattern($valuePattern).SetValue(
        "-NoProfile -NonInteractive -WindowStyle Hidden -File `"$script`" `"$marker`" `"$sample`"")
    Activate-Control $Root 'Run'
    $timer = [Diagnostics.Stopwatch]::StartNew()
    while (-not (Test-Path -LiteralPath $marker) -and $timer.ElapsedMilliseconds -lt 10000) {
        Start-Sleep -Milliseconds 100
    }
    if (-not (Test-Path -LiteralPath $marker)) { throw 'The launched task did not write its result.' }
    $result = [IO.File]::ReadAllLines($marker)
    if ($result.Count -ne 3 -or $result[0] -notmatch '^[1-9][0-9]*$' -or
        $result[1] -cne [string] $admin -or $result[2] -cne $sample) {
        throw 'The launched task received unexpected privileges or arguments.'
    }
    $null = Wait-Element $Root "Started task with PID $($result[0])."
    Activate-Control $Root 'Dismiss'
    Write-Output 'Run new task passed: missing file, cancel, quoted arguments, matching privilege level, and PID.'
}

$path = (Resolve-Path -LiteralPath $Executable).ProviderPath
$previousConfig = [Environment]::GetEnvironmentVariable('TUSKMANAGER_CONFIG_DIR', 'Process')
$configPath = Join-Path ([IO.Path]::GetTempPath()) "tuskmanager-smoke-$([guid]::NewGuid().ToString('N'))"
$null = New-Item -ItemType Directory -Path $configPath
try {
    $env:TUSKMANAGER_CONFIG_DIR = $configPath
    Invoke-SmokeSession $path {
        param($root, $app, $window)

        Activate-Control $root 'PID'
        $null = Wait-Element $root 'PID asc'

        $search = Wait-Element $root 'Search processes' ([System.Windows.Automation.ControlType]::Edit)
        $value = $search.GetCurrentPattern([System.Windows.Automation.ValuePattern]::Pattern)
        $value.SetValue([guid]::NewGuid().ToString())
        $null = Wait-Element $root 'No matching processes.'
        Test-NativeSearch $root $app.Id $window $search $value
        $value.SetValue([string] $app.Id)
        $null = Wait-Element $root ([string] $app.Id) ([System.Windows.Automation.ControlType]::Text)

        Activate-Control $root 'Pause updates'
        $null = Wait-Element $root 'Paused'
        Activate-Control $root 'Resume updates'
        $null = Wait-Element $root 'Live'
        Test-RunNewTask $root $configPath
        Activate-Control $root 'Performance'
        $null = Wait-Element $root 'Last 60 seconds'
        Activate-Control $root 'Storage'
        $null = Wait-Element $root 'Storage throughput'
        Activate-Control $root 'Network'
        $null = Wait-Element $root 'Network throughput'

        Activate-Control $root 'Low (2 s)'
        $speed = Wait-Element $root 'Low (2 s)' ([System.Windows.Automation.ControlType]::Button)
        $speedToggle = $speed.GetCurrentPattern([System.Windows.Automation.TogglePattern]::Pattern)
        $timer = [Diagnostics.Stopwatch]::StartNew()
        while ($speedToggle.Current.ToggleState -ne [System.Windows.Automation.ToggleState]::On -and
            $timer.ElapsedMilliseconds -lt 5000) {
            Start-Sleep -Milliseconds 100
        }
        if ($speedToggle.Current.ToggleState -ne [System.Windows.Automation.ToggleState]::On) {
            throw 'The update speed did not change.'
        }

        Activate-Control $root 'Details'
        $null = Wait-Element $root 'Parent PID'
        $null = Wait-Element $root 'Started'
        $null = Wait-Element $root ([string] $app.Id) ([System.Windows.Automation.ControlType]::Text)

        Activate-Control $root 'Services'
        $null = Wait-Element $root 'Search services' ([System.Windows.Automation.ControlType]::Edit)
        $null = Wait-Element $root 'Service name'
        $null = Wait-Element $root 'State'

        Activate-Control $root 'Settings'
        Assert-Appearance $root 'Follow system'
        Assert-Appearance $root 'Light' -Select
        Assert-Appearance $root 'Dark' -Select
        Activate-Control $root 'Start in Details'
        Activate-Control $root 'Show Memory column' ([System.Windows.Automation.ControlType]::CheckBox)
        Activate-Control $root 'Always on top' ([System.Windows.Automation.ControlType]::CheckBox)
        Assert-Topmost $window $true
    }

    Invoke-SmokeSession $path {
        param($root, $app, $window)

        $null = Wait-Element $root 'Parent PID'
        $memoryCondition = [System.Windows.Automation.PropertyCondition]::new(
            [System.Windows.Automation.AutomationElement]::NameProperty, 'Memory')
        if ($root.FindFirst([System.Windows.Automation.TreeScope]::Descendants, $memoryCondition)) {
            throw 'Details did not restore the hidden Memory column.'
        }
        $low = Wait-Element $root 'Low (2 s)' ([System.Windows.Automation.ControlType]::Button)
        $lowToggle = $low.GetCurrentPattern([System.Windows.Automation.TogglePattern]::Pattern)
        if ($lowToggle.Current.ToggleState -ne [System.Windows.Automation.ToggleState]::On) {
            throw 'Relaunch did not restore the update speed.'
        }
        Assert-Topmost $window $true
        $search = Wait-Element $root 'Search processes' ([System.Windows.Automation.ControlType]::Edit)
        $value = $search.GetCurrentPattern([System.Windows.Automation.ValuePattern]::Pattern)
        if ([string] $value.Current.Value -ne '') { throw 'Relaunch did not clear the process search.' }
        Test-ResizedLayout $root $window
        $value.SetValue([string] $app.Id)
        $null = Wait-Element $root ([string] $app.Id) ([System.Windows.Automation.ControlType]::Text)
        Activate-Control $root 'Settings'
        Assert-Appearance $root 'Dark'
        Activate-Control $root 'Restore defaults'
        Assert-Appearance $root 'Follow system'
        Assert-Topmost $window $false
    }

    Invoke-SmokeSession $path {
        param($root, $app, $window)
        $null = Wait-Element $root 'Running processes'
        $normal = Wait-Element $root 'Normal (1 s)' ([System.Windows.Automation.ControlType]::Button)
        $normalToggle = $normal.GetCurrentPattern([System.Windows.Automation.TogglePattern]::Pattern)
        if ($normalToggle.Current.ToggleState -ne [System.Windows.Automation.ToggleState]::On) {
            throw 'Relaunch did not restore the default update speed.'
        }
        Assert-Topmost $window $false
        Activate-Control $root 'Details'
        $null = Wait-Element $root 'Memory'
        Activate-Control $root 'Settings'
        Assert-Appearance $root 'Follow system'
    }

    $settingsFile = Join-Path $configPath 'settings.json'
    Set-Content -LiteralPath $settingsFile -Value '{' -Encoding ascii -NoNewline
    Invoke-SmokeSession $path {
        param($root, $app, $window)
        $null = Wait-Element $root 'Running processes'
        Assert-Topmost $window $false
    }
    if ([IO.File]::ReadAllText($settingsFile) -cne '{') {
        throw 'Starting with invalid preferences rewrote the original settings file.'
    }

    Write-Output 'Windows UI smoke passed: live data, PID sort and search, pause, resume, task launch, storage and network, update speed, details, services, appearance, persisted preferences, window level, restored defaults, and invalid settings recovery.'
}
finally {
    [Environment]::SetEnvironmentVariable('TUSKMANAGER_CONFIG_DIR', $previousConfig, 'Process')
    Remove-Item -LiteralPath $configPath -Recurse -Force
}
