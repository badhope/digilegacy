# DigiLegacy for Windows: one-click start.
# - keeps data in %LOCALAPPDATA%\DigiLegacy (or DIGILEGACY_HOME)
# - starts bin\digilegacy-server.exe on 127.0.0.1, waits for /api/v1/health
# - opens the real Web console with the local write token in the URL fragment
$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $MyInvocation.MyCommand.Path
$version = (Get-Content (Join-Path $root 'VERSION') -Raw).Trim()
$homeDir = if ($env:DIGILEGACY_HOME) { $env:DIGILEGACY_HOME } else { Join-Path $env:LOCALAPPDATA 'DigiLegacy' }
$dataDir = Join-Path $homeDir 'data'
$etcDir = Join-Path $homeDir 'etc'
$logDir = Join-Path $homeDir 'logs'
$runDir = Join-Path $homeDir 'run'
foreach ($dir in @($homeDir, $dataDir, $etcDir, $logDir, $runDir)) {
    if (-not (Test-Path $dir)) { New-Item -ItemType Directory -Path $dir -Force | Out-Null }
}
$configPath = Join-Path $etcDir 'config.json'
$config = $null
if (Test-Path $configPath) {
    try { $config = Get-Content $configPath -Raw -Encoding UTF8 | ConvertFrom-Json } catch { $config = $null }
}
function New-Token {
    $bytes = New-Object byte[] 32
    $rng = [System.Security.Cryptography.RandomNumberGenerator]::Create()
    $rng.GetBytes($bytes)
    $rng.Dispose()
    return (($bytes | ForEach-Object { $_.ToString('x2') }) -join '')
}
if (-not $config -or -not $config.token) {
    $config = [pscustomobject]@{ bind = '127.0.0.1:8787'; token = (New-Token); publicUrl = '' }
} else {
    if (-not $config.token) { $config | Add-Member -NotePropertyName token -NotePropertyValue (New-Token) -Force }
    if (-not $config.bind) { $config | Add-Member -NotePropertyName bind -NotePropertyValue '127.0.0.1:8787' -Force }
}
$config | ConvertTo-Json | Set-Content -Path $configPath -Encoding UTF8
$token = [string]$config.token
$serverExe = Join-Path $root 'bin\digilegacy-server.exe'
$webDir = Join-Path $root 'web'
if (-not (Test-Path $serverExe)) { Write-Host 'Missing bin\digilegacy-server.exe'; exit 1 }
if (-not (Test-Path (Join-Path $webDir 'index.html'))) { Write-Host 'Missing web\index.html'; exit 1 }

function Test-Health([string]$bind) {
    try {
        $resp = Invoke-WebRequest -UseBasicParsing -Uri ("http://" + $bind + "/api/v1/health") -TimeoutSec 2
        return ($resp.StatusCode -eq 200 -and $resp.Content -like '*"status":"ok"*')
    } catch { return $false }
}
function Find-FreeBind {
    foreach ($port in 8787..8810) {
        $candidate = "127.0.0.1:$port"
        if (Test-Health $candidate) { return $candidate }
        try {
            $listener = New-Object System.Net.Sockets.TcpListener([System.Net.IPAddress]::Loopback, $port)
            $listener.Start(); $listener.Stop(); return $candidate
        } catch { }
    }
    throw 'No free local port between 8787 and 8810.'
}
$bind = [string]$config.bind
if (-not (Test-Health $bind)) {
    $bind = Find-FreeBind
    $config.bind = $bind
    $config | ConvertTo-Json | Set-Content -Path $configPath -Encoding UTF8
}
$env:DIGILEGACY_DB = Join-Path $dataDir 'digilegacy.db'
$env:DIGILEGACY_DB_KEY_FILE = Join-Path $etcDir 'db.key'
$env:DIGILEGACY_CONFIG_KEY_FILE = Join-Path $etcDir 'config.key'
$env:DIGILEGACY_BIND = $bind
$env:DIGILEGACY_API_TOKEN = $token
$env:DIGILEGACY_WEB_DIR = $webDir
$env:RUST_LOG = 'info'
if ($config.publicUrl) { $env:DIGILEGACY_PUBLIC_URL = [string]$config.publicUrl }

if (-not (Test-Health $bind)) {
    $pidFile = Join-Path $runDir 'server.pid'
    if (Test-Path $pidFile) {
        $oldPid = (Get-Content $pidFile -Raw).Trim()
        if ($oldPid -match '^\d+$') { try { Stop-Process -Id ([int]$oldPid) -Force -ErrorAction SilentlyContinue } catch { } }
    }
    $stdout = Join-Path $logDir 'server.log'
    $stderr = Join-Path $logDir 'server.err.log'
    $startParams = @{
        FilePath = $serverExe
        WorkingDirectory = $root
        PassThru = $true
        RedirectStandardOutput = $stdout
        RedirectStandardError = $stderr
    }
    if ($env:OS -eq 'Windows_NT') { $startParams.WindowStyle = 'Hidden' }
    $proc = Start-Process @startParams
    Set-Content -Path $pidFile -Value ([string]$proc.Id) -Encoding ASCII
    $ready = $false
    for ($i = 0; $i -lt 80; $i++) {
        Start-Sleep -Milliseconds 250
        if ($proc.HasExited) { break }
        if (Test-Health $bind) { $ready = $true; break }
    }
    if (-not $ready) {
        Write-Host 'DigiLegacy server did not become ready.'
        if (Test-Path $stderr) { Get-Content $stderr -Tail 20 | ForEach-Object { Write-Host $_ } }
        if (Test-Path $stdout) { Get-Content $stdout -Tail 20 | ForEach-Object { Write-Host $_ } }
        exit 1
    }
}
$url = "http://$bind/#token=$token"
Write-Host ("DigiLegacy {0} is ready: http://{1}" -f $version, $bind)
Write-Host 'Data folder:' $homeDir
Write-Host 'Do not forward the sign-in link: it contains the local write token.'
try { Start-Process $url } catch { Write-Host 'Open this address in your browser:' $url }
