#Requires -Version 5.1
<#
.SYNOPSIS
    MineForge — gercek pencere (E2E) smoke testi.

.DESCRIPTION
    Uygulamayi WebView2 uzak hata ayiklama portu acik olarak baslatir ve
    `scripts/e2e/scenarios/*.js` senaryolarini CDP uzerinden kosar.
    Tum senaryolar gecerse cikis kodu 0, aksi halde 1 olur.

    ONEMLI — exe once su sekilde derlenmelidir (arayuz exe'ye gomulur,
    vite dev sunucusu gerekmez):
        cd src-tauri
        cargo build --release --features tauri/custom-protocol

.PARAMETER ExePath
    Test edilecek uygulama (varsayilan: debug derlemesi).

.PARAMETER Port
    WebView2 remote debugging portu (varsayilan 9222).

.EXAMPLE
    powershell -ExecutionPolicy Bypass -File scripts\e2e\smoke.ps1

.EXAMPLE
    powershell -ExecutionPolicy Bypass -File scripts\e2e\smoke.ps1 `
        -ExePath src-tauri\target\release\mineforge-launcher.exe
#>
param(
    [string]$ExePath = "",
    [int]$Port = 9222,
    [int]$StartupTimeoutSeconds = 90
)

$ErrorActionPreference = "Stop"

$e2eDir = $PSScriptRoot
$repoRoot = Split-Path -Parent (Split-Path -Parent $e2eDir)
$cdpScript = Join-Path $e2eDir "cdp.mjs"
$scenarioDir = Join-Path $e2eDir "scenarios"

if (-not $ExePath) {
    $ExePath = Join-Path $repoRoot "src-tauri\target\debug\mineforge-launcher.exe"
}

if (-not (Test-Path -LiteralPath $ExePath)) {
    Write-Host "HATA: uygulama bulunamadi: $ExePath" -ForegroundColor Red
    Write-Host "  Once derleyin: cargo build (src-tauri) veya npm run tauri:build" -ForegroundColor Yellow
    exit 1
}

if (-not (Get-Command node -ErrorAction SilentlyContinue)) {
    Write-Host "HATA: node bulunamadi (senaryolar node ile kosar)." -ForegroundColor Red
    exit 1
}

# Ayni portta baska bir oturum var mi?
try {
    Invoke-WebRequest -Uri "http://127.0.0.1:$Port/json/list" -UseBasicParsing -TimeoutSec 3 | Out-Null
    Write-Host "HATA: $Port portunda zaten bir CDP oturumu var (uygulama acik mi?)." -ForegroundColor Red
    exit 1
}
catch {
    # beklenen: port bos
}

# NOT: wry, WebView2 argumanlarini her zaman kendisi set eder; bu yuzden
# WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS ortam degiskeni yok sayilir.
# Uygulama MINEFORGE_CDP_PORT degiskenini okuyup pencereyi
# `--remote-debugging-port` ile olusturur (bkz. src-tauri/src/lib.rs).
$env:MINEFORGE_CDP_PORT = "$Port"

$appStderr = Join-Path $env:TEMP "mineforge-smoke-app.err.log"
Remove-Item $appStderr -ErrorAction SilentlyContinue

$app = Start-Process -FilePath $ExePath -PassThru -RedirectStandardError $appStderr

$failed = 0
$passed = 0

function Invoke-Cdp {
    param([Parameter(Mandatory = $true)][string[]]$CdpArgs)

    $output = & node $cdpScript @CdpArgs 2>&1
    return ($output | Out-String).Trim()
}

function Test-Scenario {
    param(
        [Parameter(Mandatory = $true)][string]$Name,
        [Parameter(Mandatory = $true)][string]$File
    )

    $path = Join-Path $scenarioDir $File
    $result = Invoke-Cdp -CdpArgs @("eval", $path)

    if ($result -match '"ok":\s*true') {
        $script:passed += 1
        Write-Host ("  [PASS] {0}" -f $Name) -ForegroundColor Green
        return $true
    }

    $script:failed += 1
    Write-Host ("  [FAIL] {0}" -f $Name) -ForegroundColor Red
    Write-Host ("         {0}" -f ($result -replace "`r?`n", " ")) -ForegroundColor DarkGray
    return $false
}

try {
    # --- CDP hazir olana kadar bekle ---
    $deadline = (Get-Date).AddSeconds($StartupTimeoutSeconds)
    $ready = $false

    while ((Get-Date) -lt $deadline) {
        if ($app.HasExited) {
            break
        }

        try {
            Invoke-WebRequest -Uri "http://127.0.0.1:$Port/json/list" -UseBasicParsing -TimeoutSec 3 | Out-Null
            $ready = $true
            break
        }
        catch {
            Start-Sleep -Milliseconds 700
        }
    }

    if (-not $ready) {
        Write-Host "HATA: uygulama CDP portunu acmadi ($Port)." -ForegroundColor Red

        # --- Teshis ---
        $exited = $false
        try { $app.Refresh(); $exited = $app.HasExited } catch { }
        Write-Host "  uygulama erken kapandi : $exited" -ForegroundColor Yellow
        if ($exited) {
            try { Write-Host "  cikis kodu             : $($app.ExitCode)" -ForegroundColor Yellow } catch { }
        }
        Write-Host "  exe                    : $ExePath"
        Write-Host "  baslatma ortami        : MINEFORGE_CDP_PORT=$env:MINEFORGE_CDP_PORT"

        if (Test-Path $appStderr) {
            $errText = (Get-Content $appStderr -Raw -ErrorAction SilentlyContinue)
            if ($errText) { Write-Host "  uygulama stderr        : $($errText.Trim())" -ForegroundColor DarkGray }
        }

        $dataDir = Join-Path $env:LOCALAPPDATA "com.mineforge.launcher"
        Write-Host "  veri dizini            : $dataDir (var: $(Test-Path $dataDir))"
        if (Test-Path $dataDir) {
            Get-ChildItem $dataDir -ErrorAction SilentlyContinue | ForEach-Object {
                Write-Host ("    {0}  {1}" -f $_.Name, $(if ($_.PSIsContainer) { "<dir>" } else { "$($_.Length) B" })) -ForegroundColor DarkGray
            }
        }

        $webviews = Get-Process msedgewebview2 -ErrorAction SilentlyContinue
        Write-Host "  msedgewebview2 sureci  : $(@($webviews).Count)"
        $listening = Get-NetTCPConnection -LocalPort $Port -State Listen -ErrorAction SilentlyContinue
        Write-Host "  $Port dinleyen         : $(@($listening).Count)"

        exit 1
    }

    # Sayfanin cizilmesi icin kisa bekleme.
    Start-Sleep -Seconds 3

    Write-Host ""
    Write-Host "MineForge E2E smoke" -ForegroundColor Cyan
    Write-Host "  exe  : $ExePath"
    Write-Host "  port : $Port"
    Write-Host ""

    [void](Test-Scenario -Name "Ana sayfa render" -File "01-home.js")
    [void](Test-Scenario -Name "Dil TR<->EN + localStorage" -File "02-language.js")
    [void](Test-Scenario -Name "Surum ekle modali + manifest" -File "03-version-modal.js")

    # --- Cilt surukleme: iki adim (olcum -> fare -> karsilastir) ---
    $skinLogin = Invoke-Cdp -CdpArgs @("eval", (Join-Path $scenarioDir "04-skin-login.js"))

    if ($skinLogin -match '"ok":\s*true') {
        if ($skinLogin -match '"drag":"([^"]+)"') {
            $coords = $Matches[1]
            [void](Invoke-Cdp -CdpArgs @("mouse", $coords))
            Start-Sleep -Milliseconds 400
            [void](Test-Scenario -Name "Cilt surukleme (aci degisti)" -File "04-skin-check.js")
        }
        else {
            $script:failed += 1
            Write-Host "  [FAIL] Cilt surukleme (koordinat alinamadi)" -ForegroundColor Red
        }
    }
    else {
        $script:failed += 1
        Write-Host "  [FAIL] Cilt onizleme hazirligi" -ForegroundColor Red
        Write-Host ("         {0}" -f ($skinLogin -replace "`r?`n", " ")) -ForegroundColor DarkGray
    }

    [void](Test-Scenario -Name "Guncelleme kontrolu (uygulama ayakta)" -File "05-updater.js")
    [void](Test-Scenario -Name "Sistem tepsisi anahtari" -File "06-tray-switch.js")

    Write-Host ""
    Write-Host ("Sonuc: {0} gecti, {1} basarisiz" -f $passed, $failed) -ForegroundColor Cyan
}
finally {
    if ($app -and -not $app.HasExited) {
        & taskkill /PID $app.Id /T /F 2>$null | Out-Null
    }
}

if ($failed -gt 0) {
    exit 1
}

exit 0
