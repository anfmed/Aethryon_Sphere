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

# Buttons support Invoke; tabs and list items only support SelectionItem.
function Press($element) {
    $pattern = $null
    if ($element.TryGetCurrentPattern(
            [System.Windows.Automation.InvokePattern]::Pattern, [ref]$pattern)) {
        $pattern.Invoke()
    }
    else {
        $element.GetCurrentPattern(
            [System.Windows.Automation.SelectionItemPattern]::Pattern).Select()
    }
}

# Waits until a tab reports itself selected.
function Wait-Selected($element) {
    $property = [System.Windows.Automation.SelectionItemPattern]::IsSelectedProperty
    foreach ($i in 1..50) {
        if ($element.GetCurrentPropertyValue($property)) { return }
        Start-Sleep -Milliseconds 200
    }
    throw "not selected: $($element.Current.Name)"
}

# Every program is tried, so one run reports every failure.
$failures = @()

function Test-App([string]$exe, [string[]]$arguments, [scriptblock]$steps) {
    $start = @{ FilePath = "./target/release/$exe.exe"; PassThru = $true }
    if ($arguments) { $start.ArgumentList = $arguments }
    $app = $null
    try {
        $app = Start-Process @start
        $null = $app.Handle # Keeps ExitCode readable after the process ends.
        & $steps $app
        Write-Host "$exe $arguments passed"
    }
    catch {
        Write-Host "$exe $arguments FAILED: $_"
        $script:failures += "$exe $arguments"
    }
    finally { if ($app -and -not $app.HasExited) { $app.Kill() } }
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
    $tab = Find $app 'system' 'Services'
    Press $tab
    Wait-Selected $tab
}
Test-App 'aethryon-calc' @() {
    param($app)
    foreach ($key in '7', '-', '3', '=') { Press (Find $app 'calculator' $key) }
    Find $app 'calculator' '7-3 = 4' | Out-Null
}
Test-App 'aethryon-notepad' @() {
    param($app)
    Find $app 'notepad' 'Document' | Out-Null
    Press (Find $app 'notepad' 'Find next')
}
Test-App 'aethryon-settings' @() {
    param($app)
    Press (Find $app 'settings' 'Windows')
    Find $app 'settings' 'Display' | Out-Null
}
Test-App 'aethryon-clipboard' @() {
    param($app)
    Press (Find $app 'clipboard' 'Clear')
    Find $app 'clipboard' 'History cleared' | Out-Null
}
Test-App 'aethryon-emoji' @() { param($app) Find $app 'emoji' 'Search emoji and symbols' | Out-Null }
Test-App 'aethryon-photos' @() { param($app) Find $app 'photos' 'Open' | Out-Null }
Test-App 'aethryon-screenshot' @() { param($app) Find $app 'screenshot' 'Capture screen' | Out-Null }
Test-App 'aethryon-terminal' @() { param($app) Find $app 'terminal' 'Terminal' | Out-Null }
Test-App 'aethryon-shell' @('--panel') {
    param($app)
    Find $app 'panel' 'Mute' | Out-Null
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

if ($failures) { throw "failed: $($failures -join ', ')" }
