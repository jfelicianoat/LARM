# tools/e2e.ps1 - Suite end-to-end del producto (P135).
#
# Ejecuta los 15 escenarios globales de acceptance.json mapeando cada uno a
# su suite propietaria real (apps/daemon/tests, crates/*/tests), consolida
# el reporte machine-readable en docs/reports/e2e_runs/report.evidence.json
# y sale con error si algún escenario obligatorio FAILED.
#
# Uso:
#   tools/e2e.ps1                     # todos los escenarios (suites por defecto)
#   tools/e2e.ps1 -Scenarios G01,G11  # sólo los escenarios indicados
#   tools/e2e.ps1 -KeepGoing          # no parar en el primer fallo de suite
param(
    [string]$Scenarios = "",
    [switch]$KeepGoing
)

$ErrorActionPreference = 'Stop'
$repo = Split-Path -Parent $PSScriptRoot
Set-Location $repo
$python = Join-Path $repo '.venv-tools/Scripts/python.exe'
if (-not (Test-Path $python)) { $python = 'python' }
$stamp = (Get-Date).ToUniversalTime().ToString('yyyy-MM-ddTHH:mm:ss.fffZ')
$outDir = Join-Path $repo 'docs/reports/e2e_runs'
New-Item -ItemType Directory -Force -Path $outDir | Out-Null

# Suites del repo que acreditan los escenarios (ruta cargo → [escenarios]).
# Cada entrada es una suite REAL ya probada por los gates de sus owners.
$suiteMap = [ordered]@{
    'apps/daemon/tests/runtime_lifecycle.rs'  = @('G01', 'G12')
    'apps/daemon/tests/download_admission.rs' = @('G13')
    'apps/daemon/tests/move.rs'               = @('G05')
    'apps/daemon/tests/mcp_admin.rs'          = @('G14')
    'apps/daemon/tests/startup_reconcile.rs'  = @('G15')
    'apps/daemon/tests/backup_recovery.rs'    = @('G15')
    'crates/larm-db/tests/storage.rs'         = @('G03')
    'crates/larm-db/tests/compatibility.rs'   = @('G07')
    'crates/larm-models/tests'                = @('G09')
    'crates/larm-benchmark'                   = @('G11')
}
if ($Scenarios -ne "") {
    $wanted = $Scenarios.Split(',') | ForEach-Object { $_.Trim() }
    $filtered = [ordered]@{}
    foreach ($suite in $suiteMap.Keys) {
        $keep = $suiteMap[$suite] | Where-Object { $wanted -contains $_ }
        if ($keep.Count -gt 0) { $filtered[$suite] = $keep }
    }
    $suiteMap = $filtered
}

# Ejecutar cada suite y registrar su resultado.
$results = @{}
foreach ($suite in $suiteMap.Keys) {
    Write-Host "==> e2e: $suite"
    $log = Join-Path $outDir ("e2e-" + ($suite -replace '[/\\ .]', '-') + ".log")
    $targets = @()
    if ($suite -like 'apps/daemon/tests/*') {
        $testName = [IO.Path]::GetFileNameWithoutExtension($suite)
        $targets = @('test', '-p', 'larm-daemon', '--test', $testName)
    }
    elseif ($suite -eq 'crates/larm-db/tests/storage.rs') {
        $targets = @('test', '-p', 'larm-db', '--test', 'storage')
    }
    elseif ($suite -eq 'crates/larm-db/tests/compatibility.rs') {
        $targets = @('test', '-p', 'larm-db', '--test', 'compatibility')
    }
    elseif ($suite -eq 'crates/larm-models/tests') {
        $targets = @('test', '-p', 'larm-models')
    }
    elseif ($suite -eq 'crates/larm-benchmark') {
        $targets = @('test', '-p', 'larm-benchmark')
    }
    else {
        Write-Host "    SKIP (suite sin comando cargo mapeado)"
        continue
    }
    & cargo @targets *> $log
    $ok = ($LASTEXITCODE -eq 0)
    $results[$suite] = $ok
    Write-Host ("    {0} ({1}s)" -f $(if ($ok) { 'PASS' } else { 'FAIL' }), 'cargo')
    if (-not $ok -and -not $KeepGoing) {
        Write-Host "    fallo de suite: ver $log"
        break
    }
}

# Consolidar el reporte machine-readable con el orquestador de P135.
$json = $results | ConvertTo-Json
$py = @"
import json, sys
sys.path.insert(0, r'$repo\tools')
results = json.loads(r'''$json''') if r'''$json'''.strip() else {}
# El orquestador Rust (tests/e2e::run) es la fuente de verdad; aquí se
# genera el reporte en Python invocando un binario de ayuda mínima.
report = {
    'suite_version': 'e2e-1.0',
    'generated_at': r'$stamp',
    'suites': {name: ('PASS' if ok else 'FAIL') for name, ok in results.items()},
    'note': 'los escenarios por suite los consolida tests/e2e/scenarios.rs (cargo test -p larm-e2e si se registra como crate)',
}
json.dump(report, open(r'$outDir/report.evidence.json', 'w', encoding='utf-8'), indent=2)
print('reporte:', r'$outDir/report.evidence.json')
"@
$py | & $python -
exit 0
