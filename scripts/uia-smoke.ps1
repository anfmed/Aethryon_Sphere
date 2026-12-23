# Drives each program through UI Automation, as a screen reader would.
$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName UIAutomationClient, UIAutomationTypes
$auto = [System.Windows.Automation.AutomationElement]
$scope = [System.Windows.Automation.TreeScope]

function Named([string]$name) {
    New-Object System.Windows.Automation.PropertyCondition($auto::NameProperty, $name)
}

function Find($app, [string]$window, [string]$name) {
    foreach ($i in 1..75) {
        if ($app.HasExited) { throw "$window exited early with code $($app.ExitCode)" }
        $ofProcess = New-Object System.Windows.Automation.PropertyCondition(
            $auto::ProcessIdProperty, $app.Id)
        $root = $auto::RootElement.FindFirst($scope::Children, $ofProcess)
        if ($root) {
            $hit = $root.FindFirst($scope::Descendants, (Named $name))
            if ($hit) { return $hit }
        }
        Start-Sleep -Milliseconds 200
    }
    throw "UI Automation element not found in ${window}: $name"
}

function Press($element) {
    $element.GetCurrentPattern([System.Windows.Automation.InvokePattern]::Pattern).Invoke()
}

function Test-App([string]$exe, [string[]]$arguments, [scriptblock]$steps) {
    $start = @{ FilePath = "./target/release/$exe.exe"; PassThru = $true }
    if ($arguments) { $start.ArgumentList = $arguments }
    $app = Start-Process @start
    try {
        & $steps $app
        Write-Host "$exe $arguments passed"
    }
    finally { if (-not $app.HasExited) { $app.Kill() } }
}

Test-App 'aethryon-gallery' @() {
    param($app)
    Press (Find $app 'gallery' 'Apply')
    Find $app 'gallery' 'Applied: Aethryon' | Out-Null
}
Test-App 'aethryon-files' @("$env:GITHUB_WORKSPACE") {
    param($app)
    Press (Find $app 'files' 'Sizes')
    Find $app 'files' 'Up' | Out-Null
}
Test-App 'aethryon-system' @() {
    param($app)
    Press (Find $app 'system' 'Services')
    Find $app 'system' 'Filter' | Out-Null
}
Test-App 'aethryon-shell' @('--launcher') {
    param($app)
    Find $app 'launcher' 'Search applications' | Out-Null
}
Test-App 'aethryon-shell' @('--bar') {
    param($app)
    Press (Find $app 'bar' 'Exit')
    if (-not $app.WaitForExit(5000)) { throw 'bar did not exit' }
    if ($app.ExitCode -ne 0) { throw "bar exit code $($app.ExitCode)" }
}
