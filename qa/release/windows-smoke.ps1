$ErrorActionPreference = 'Stop'
$bundle = Resolve-Path 'dist/windows-x64/LiteGrepPlus.msi'
$install = Join-Path $env:RUNNER_TEMP 'LiteGrepPlus smoke'
$log = Join-Path $env:RUNNER_TEMP 'litegrep-msi.log'
$process = Start-Process msiexec -ArgumentList "/i `"$bundle`" /qn /norestart INSTALLDIR=`"$install`" /l*v `"$log`"" -Wait -PassThru
if ($process.ExitCode -notin @(0,3010)) {
    Get-Content $log -Tail 80
    throw "MSI installation failed: $($process.ExitCode)"
}
try {
    $app = Get-ChildItem -LiteralPath $install -Filter '*.exe' | Select-Object -First 1
    if (!$app) { throw "Missing installed desktop executable" }
    $demo = Join-Path $install 'resources/demo'
    $rows = @(& ./dist/windows-x64/litegrep.exe -e ERROR -e WARN -e timeout -- $demo)
    if ($LASTEXITCODE -ne 0 -or $rows.Count -ne 10) { throw "Unexpected demo search: $($rows.Count) rows" }
    $desktop = Start-Process $app.FullName -PassThru
    try {
        for ($i=0; $i -lt 40; $i++) {
            $desktop.Refresh()
            if ($desktop.HasExited) { throw "Desktop exited unexpectedly" }
            if ($desktop.MainWindowHandle -ne 0) { break }
            Start-Sleep -Milliseconds 500
        }
        if ($desktop.MainWindowHandle -eq 0) { throw "Desktop window did not open" }
        Write-Output "MSI installed; desktop window opened; standalone CLI returned 10 demo rows."
    } finally {
        if (!$desktop.HasExited) { Stop-Process -Id $desktop.Id -Force }
    }
} finally {
    $uninstall = Start-Process msiexec -ArgumentList "/x `"$bundle`" /qn /norestart" -Wait -PassThru
    if ($uninstall.ExitCode -notin @(0,3010)) { throw "MSI uninstall failed: $($uninstall.ExitCode)" }
}
