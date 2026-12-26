$ErrorActionPreference = 'SilentlyContinue'
$homeDir = if ($env:DIGILEGACY_HOME) { $env:DIGILEGACY_HOME } else { Join-Path $env:LOCALAPPDATA 'DigiLegacy' }
$pidFile = Join-Path $homeDir 'run\server.pid'
if (Test-Path $pidFile) {
    $serverPid = (Get-Content $pidFile -Raw).Trim()
    if ($serverPid -match '^\d+$') {
        $proc = Get-Process -Id ([int]$serverPid) -ErrorAction SilentlyContinue
        if ($proc -and $proc.ProcessName -like 'digilegacy-server*') { Stop-Process -Id ([int]$serverPid) -Force }
    }
    Remove-Item $pidFile -Force
}
Write-Host 'DigiLegacy server stopped (data is kept in' $homeDir').'
