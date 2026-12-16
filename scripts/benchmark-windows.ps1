[CmdletBinding()]
param(
    [Parameter(Mandatory)]
    [string] $Executable,

    [ValidateRange(1, 20)]
    [int] $Iterations = 5,

    [ValidateRange(3, 120)]
    [int] $IdleSeconds = 15
)

$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName UIAutomationClient, UIAutomationTypes
if (-not ('TuskManagerBenchmarkWindow' -as [type])) {
    Add-Type -TypeDefinition @'
using System;
using System.Runtime.InteropServices;

public static class TuskManagerBenchmarkWindow {
    [DllImport("user32.dll")]
    public static extern IntPtr GetForegroundWindow();

    [DllImport("user32.dll")]
    public static extern uint GetDpiForWindow(IntPtr window);
}
'@
}

$pollMilliseconds = 25
$settleSeconds = 2
$descendants = [Windows.Automation.TreeScope]::Descendants
$logicalProcessors = [Environment]::ProcessorCount

function New-NameCondition([string] $Name, [Windows.Automation.ControlType] $Type) {
    return [Windows.Automation.AndCondition]::new(
        [Windows.Automation.PropertyCondition]::new([Windows.Automation.AutomationElement]::NameProperty, $Name),
        [Windows.Automation.PropertyCondition]::new([Windows.Automation.AutomationElement]::ControlTypeProperty, $Type))
}

function Wait-Element($Root, $Condition, [string] $Description) {
    $timeout = [Diagnostics.Stopwatch]::StartNew()
    do {
        $element = $Root.FindFirst($descendants, $Condition)
        if ($element -and -not $element.Current.IsOffscreen) { return $element }
        Start-Sleep -Milliseconds $pollMilliseconds
    } while ($timeout.ElapsedMilliseconds -lt 10000)
    throw "Timed out waiting for $Description."
}

function New-BenchmarkProcessStartInfo([string] $Path, [string] $Profile) {
    $info = [Diagnostics.ProcessStartInfo]::new($Path)
    $info.UseShellExecute = $false
    $info.WorkingDirectory = Split-Path -LiteralPath $Path
    if ($Profile) {
        $info.EnvironmentVariables['TUSKMANAGER_CONFIG_DIR'] = $Profile
    }
    return $info
}

function Wait-MainWindow($Process, $Timer) {
    do {
        $Process.Refresh()
        if ($Process.HasExited) { throw 'TuskManager exited before opening a window.' }
        if ($Process.MainWindowHandle -ne [IntPtr]::Zero -and $Process.MainWindowTitle -ceq 'TuskManager') {
            return $Process.MainWindowHandle
        }
        Start-Sleep -Milliseconds $pollMilliseconds
    } while ($Timer.ElapsedMilliseconds -lt 15000)
    throw 'TuskManager did not open a window.'
}

function Measure-Idle($Process, [IntPtr] $Window) {
    Start-Sleep -Seconds $settleSeconds
    $Process.Refresh()
    $cpuBefore = $Process.TotalProcessorTime.TotalSeconds
    $timer = [Diagnostics.Stopwatch]::StartNew()
    $workingSets = [Collections.Generic.List[double]]::new()
    $privateMemory = [Collections.Generic.List[double]]::new()
    $foreground = 0
    for ($index = 0; $index -lt $IdleSeconds; $index++) {
        Start-Sleep -Seconds 1
        $Process.Refresh()
        $workingSets.Add($Process.WorkingSet64 / 1MB)
        $privateMemory.Add($Process.PrivateMemorySize64 / 1MB)
        if ([TuskManagerBenchmarkWindow]::GetForegroundWindow() -eq $Window) { $foreground++ }
    }
    $cpuSeconds = $Process.TotalProcessorTime.TotalSeconds - $cpuBefore
    $elapsed = $timer.Elapsed.TotalSeconds
    [pscustomobject]@{
        elapsed_seconds = [math]::Round($elapsed, 3)
        cpu_percent = [math]::Round(100 * $cpuSeconds / ($elapsed * $logicalProcessors), 3)
        mean_working_set_mib = [math]::Round(($workingSets | Measure-Object -Average).Average, 2)
        mean_private_mib = [math]::Round(($privateMemory | Measure-Object -Average).Average, 2)
        samples = $IdleSeconds
        foreground_samples = $foreground
    }
}

function Measure-ProcessVisibility($Root, [string] $ProbeExecutable, [int] $DelayMilliseconds) {
    $probeName = [IO.Path]::GetFileName($ProbeExecutable)
    $search = Wait-Element $Root (New-NameCondition 'Search processes' ([Windows.Automation.ControlType]::Edit)) 'process search'
    $value = $search.GetCurrentPattern([Windows.Automation.ValuePattern]::Pattern)
    $value.SetValue($probeName)
    $text = [Windows.Automation.ControlType]::Text
    $null = Wait-Element $Root (New-NameCondition 'No matching processes.' $text) 'empty probe results'
    $probeStart = New-BenchmarkProcessStartInfo $ProbeExecutable
    Start-Sleep -Milliseconds $DelayMilliseconds
    $timer = [Diagnostics.Stopwatch]::StartNew()
    $probe = [Diagnostics.Process]::Start($probeStart)
    try {
        $probeCondition = New-NameCondition ([string] $probe.Id) $text
        $null = Wait-Element $Root $probeCondition 'the temporary process PID'
        [math]::Round($timer.Elapsed.TotalMilliseconds, 1)
    } catch {
        if ($probe.HasExited) { throw 'The benchmark fixture exited before its PID was visible.' }
        throw
    } finally {
        try {
            if (-not $probe.HasExited) {
                $probe.Kill()
                if (-not $probe.WaitForExit(5000)) { throw 'The benchmark fixture did not exit.' }
            }
        } finally {
            $probe.Dispose()
        }
    }
}

function Measure-Run([int] $Iteration, [string] $Path, [string] $Profile, [string] $ProbeExecutable) {
    $live = New-NameCondition 'Live' ([Windows.Automation.ControlType]::Text)
    $pidHeader = New-NameCondition 'PID' ([Windows.Automation.ControlType]::Button)
    $appStart = New-BenchmarkProcessStartInfo $Path $Profile
    $timer = [Diagnostics.Stopwatch]::StartNew()
    $app = [Diagnostics.Process]::Start($appStart)
    try {
        $window = Wait-MainWindow $app $timer
        $windowMs = $timer.Elapsed.TotalMilliseconds
        $root = [Windows.Automation.AutomationElement]::FromHandle($window)
        if ($root.Current.ProcessId -ne $app.Id) { throw 'The window belongs to a different process.' }
        $null = Wait-Element $root $pidHeader 'the populated process table'
        $null = Wait-Element $root $live 'live sampling status'
        $readyMs = $timer.Elapsed.TotalMilliseconds
        $bounds = $root.Current.BoundingRectangle
        $dpi = [TuskManagerBenchmarkWindow]::GetDpiForWindow($window)
        if ($dpi -eq 0) { throw 'Unable to read the benchmark window DPI.' }
        $idle = Measure-Idle $app $window
        # Stagger the probe starts across the nominal one-second sampling interval.
        $probeDelayMs = (($Iteration - 1) * 211) % 1000
        $visibilityMs = Measure-ProcessVisibility $root $ProbeExecutable $probeDelayMs
        if (-not $app.CloseMainWindow() -or -not $app.WaitForExit(5000) -or $app.ExitCode -ne 0) {
            throw 'The benchmark instance did not close cleanly.'
        }
        [pscustomobject]@{
            iteration = $Iteration
            window_ms = [math]::Round($windowMs, 1)
            useful_view_ms = [math]::Round($readyMs, 1)
            window_width_px = $bounds.Width
            window_height_px = $bounds.Height
            dpi = $dpi
            idle = $idle
            probe_delay_ms = $probeDelayMs
            process_visibility_ms = $visibilityMs
        }
    } finally {
        try {
            if (-not $app.HasExited) {
                $app.Kill()
                if (-not $app.WaitForExit(5000)) { throw 'The benchmark instance did not exit.' }
            }
        } finally {
            $app.Dispose()
        }
    }
}

$path = (Resolve-Path -LiteralPath $Executable).ProviderPath
$hash = (Get-FileHash -LiteralPath $path -Algorithm SHA256).Hash
$processor = Get-CimInstance Win32_Processor
$os = Get-CimInstance Win32_OperatingSystem
$revision = (Get-ItemProperty -LiteralPath 'HKLM:\SOFTWARE\Microsoft\Windows NT\CurrentVersion' -Name UBR).UBR
$principal = [Security.Principal.WindowsPrincipal]::new([Security.Principal.WindowsIdentity]::GetCurrent())
$admin = $principal.IsInRole([Security.Principal.WindowsBuiltInRole]::Administrator)
$work = Join-Path ([IO.Path]::GetTempPath()) "tusk-benchmark-$([guid]::NewGuid().ToString('N'))"
$null = New-Item -ItemType Directory -Path $work
try {
    $probeSuffix = [guid]::NewGuid().ToString('N').Substring(0, 12)
    $probe = Join-Path $work "TuskProbe-$probeSuffix.exe"
    Add-Type -TypeDefinition @"
internal static class TuskManagerBenchmarkProbe_$probeSuffix {
    public static void Main() {
        System.Threading.Thread.Sleep(30000);
    }
}
"@ -OutputAssembly $probe -OutputType WindowsApplication

    $startedAt = [datetime]::UtcNow.ToString('o')
    $runs = @(
        for ($iteration = 1; $iteration -le $Iterations; $iteration++) {
            Write-Verbose "Measuring trial $iteration of $Iterations."
            Measure-Run $iteration $path (Join-Path $work "profile-$iteration") $probe
        }
    )
    [ordered]@{
        schema_version = 1
        started_utc = $startedAt
        executable_sha256 = $hash
        windows_build = "$($os.BuildNumber).$revision"
        cpu_models = @($processor | ForEach-Object { $_.Name.Trim() } | Sort-Object -Unique)
        logical_processors = $logicalProcessors
        physical_memory_mib = [math]::Round($os.TotalVisibleMemorySize / 1KB)
        elevated = $admin
        polling_interval_ms = $pollMilliseconds
        settle_seconds = $settleSeconds
        idle_seconds_target = $IdleSeconds
        update_speed = 'Normal'
        runs = $runs
    } | ConvertTo-Json -Depth 5
} finally {
    Remove-Item -LiteralPath $work -Recurse -Force
}
