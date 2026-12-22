# Drives the gallery through UI Automation, as a screen reader would.
$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName UIAutomationClient, UIAutomationTypes
$app = Start-Process ./target/release/aethryon-gallery.exe -PassThru
try {
    function Find([string]$name) {
        $cond = New-Object System.Windows.Automation.PropertyCondition(
            [System.Windows.Automation.AutomationElement]::NameProperty, $name)
        foreach ($i in 1..50) {
            $app.Refresh()
            if ($app.MainWindowHandle -ne [IntPtr]::Zero) {
                $root = [System.Windows.Automation.AutomationElement]::FromHandle($app.MainWindowHandle)
                $hit = $root.FindFirst([System.Windows.Automation.TreeScope]::Descendants, $cond)
                if ($hit) { return $hit }
            }
            Start-Sleep -Milliseconds 200
        }
        throw "UI Automation element not found: $name"
    }
    $apply = Find 'Apply'
    $apply.GetCurrentPattern([System.Windows.Automation.InvokePattern]::Pattern).Invoke()
    Find 'Applied: Aethryon' | Out-Null
    $app.CloseMainWindow() | Out-Null
    if (-not $app.WaitForExit(5000)) { throw 'gallery did not close' }
    if ($app.ExitCode -ne 0) { throw "gallery exit code $($app.ExitCode)" }
    Write-Host 'UI Automation smoke test passed'
}
finally { if (-not $app.HasExited) { $app.Kill() } }
