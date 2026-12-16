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
    [return: MarshalAs(UnmanagedType.Bool)]
    private static extern bool PostMessageW(IntPtr window, uint message, UIntPtr wParam, IntPtr lParam);

    public static bool PostKey(IntPtr window, uint virtualKey, uint scanCode, bool extended) {
        uint flags = 1u | (scanCode << 16) | (extended ? 0x01000000u : 0u);
        return PostMessageW(window, 0x0100, (UIntPtr)virtualKey, (IntPtr)(long)flags)
            && PostMessageW(window, 0x0101, (UIntPtr)virtualKey, (IntPtr)(long)(flags | 0xC0000000u));
    }
}
'@

function Wait-Element($Root, [string] $Name, [System.Windows.Automation.ControlType] $Type) {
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
        if ($element) { return $element }
        Start-Sleep -Milliseconds 100
    } while ($timer.ElapsedMilliseconds -lt 10000)

    throw "Timed out waiting for '$Name' in TuskManager."
}

function Activate-Button($Root, [string] $Name) {
    $button = Wait-Element $Root $Name ([System.Windows.Automation.ControlType]::Button)
    $pattern = $null
    if ($button.TryGetCurrentPattern([System.Windows.Automation.InvokePattern]::Pattern, [ref] $pattern)) {
        $pattern.Invoke()
    } elseif ($button.TryGetCurrentPattern([System.Windows.Automation.TogglePattern]::Pattern, [ref] $pattern)) {
        $pattern.Toggle()
    } else {
        throw "Button '$Name' does not expose an activation pattern."
    }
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

$path = (Resolve-Path -LiteralPath $Executable).ProviderPath
Invoke-SmokeSession $path {
    param($root, $app, $window)

    Activate-Button $root 'PID'
    $null = Wait-Element $root 'PID asc'

    $search = Wait-Element $root 'Search processes' ([System.Windows.Automation.ControlType]::Edit)
    $value = $search.GetCurrentPattern([System.Windows.Automation.ValuePattern]::Pattern)
    $value.SetValue([guid]::NewGuid().ToString())
    $null = Wait-Element $root 'No matching processes.'
    Test-NativeSearch $root $app.Id $window $search $value
    $value.SetValue([string] $app.Id)
    $null = Wait-Element $root ([string] $app.Id) ([System.Windows.Automation.ControlType]::Text)

    Activate-Button $root 'Pause updates'
    $null = Wait-Element $root 'Paused'
    Activate-Button $root 'Resume updates'
    $null = Wait-Element $root 'Live'
    Activate-Button $root 'Performance'
    $null = Wait-Element $root 'Last 60 seconds'
    Activate-Button $root 'Storage'
    $null = Wait-Element $root 'Storage throughput'
    Activate-Button $root 'Network'
    $null = Wait-Element $root 'Network throughput'

    Activate-Button $root 'Low (2 s)'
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

    Activate-Button $root 'Details'
    $null = Wait-Element $root 'Parent PID'
    $null = Wait-Element $root 'Started'
    $null = Wait-Element $root ([string] $app.Id) ([System.Windows.Automation.ControlType]::Text)

    Activate-Button $root 'Services'
    $null = Wait-Element $root 'Search services' ([System.Windows.Automation.ControlType]::Edit)
    $null = Wait-Element $root 'Service name'
    $null = Wait-Element $root 'State'
}

Invoke-SmokeSession $path {
    param($root, $app, $window)

    $search = Wait-Element $root 'Search processes' ([System.Windows.Automation.ControlType]::Edit)
    $value = $search.GetCurrentPattern([System.Windows.Automation.ValuePattern]::Pattern)
    if ([string] $value.Current.Value -ne '') { throw 'Relaunch did not clear the process search.' }
    Test-ResizedLayout $root $window
    $value.SetValue([string] $app.Id)
    $null = Wait-Element $root ([string] $app.Id) ([System.Windows.Automation.ControlType]::Text)
}

Write-Output 'Windows UI smoke passed: live data, PID sort and search, pause, resume, storage and network, update speed, details, services, close, and relaunch.'
