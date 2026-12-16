param(
    [Parameter(Mandatory)]
    [string] $Executable
)

$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName UIAutomationClient, UIAutomationTypes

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

$path = (Resolve-Path -LiteralPath $Executable).ProviderPath
$app = Start-Process -FilePath $path -PassThru -NoNewWindow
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
    $root = [System.Windows.Automation.AutomationElement]::FromHandle($app.MainWindowHandle)
    $null = Wait-Element $root 'Live'

    Activate-Button $root 'PID'
    $null = Wait-Element $root 'PID asc'

    $search = Wait-Element $root 'Search processes' ([System.Windows.Automation.ControlType]::Edit)
    $value = $search.GetCurrentPattern([System.Windows.Automation.ValuePattern]::Pattern)
    $value.SetValue([guid]::NewGuid().ToString())
    $null = Wait-Element $root 'No matching processes.'
    $value.SetValue([string] $app.Id)
    $null = Wait-Element $root ([string] $app.Id) ([System.Windows.Automation.ControlType]::Text)

    Activate-Button $root 'Pause updates'
    $null = Wait-Element $root 'Paused'
    Activate-Button $root 'Resume updates'
    $null = Wait-Element $root 'Live'
    Activate-Button $root 'Performance'
    $null = Wait-Element $root 'Last 60 seconds'

    if (-not $app.CloseMainWindow() -or -not $app.WaitForExit(5000)) {
        throw 'TuskManager did not close cleanly.'
    }
    if ($app.ExitCode -ne 0) { throw "TuskManager exited with code $($app.ExitCode)." }
    Write-Output 'Windows UI smoke passed: launch, live data, PID sort and search, pause, resume, performance view, and close.'
}
finally {
    if (-not $app.HasExited) { $app.Kill() }
    $app.Dispose()
}
