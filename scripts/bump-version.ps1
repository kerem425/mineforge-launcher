#Requires -Version 5.1
<#
.SYNOPSIS
    MineForge Launcher surum yukseltme (bump) betigi.

.DESCRIPTION
    Surum numarasini 5 dosyada hizalayip (package.json, package-lock.json,
    src-tauri/Cargo.toml, src-tauri/Cargo.lock, src-tauri/tauri.conf.json)
    CHANGELOG.md taslagi ekler, dogrulama komutlarini (npm run build,
    cargo check, cargo test --lib) calistirir, Conventional Commit + annotated
    tag atar ve (istenirse) push'lar. Tag push'u GitHub Actions release akisini
    tetikler; olusan taslak surum elle yayimlanir.

.EXAMPLE
    .\scripts\bump-version.ps1 -DryRun
    .\scripts\bump-version.ps1 0.1.3
    .\scripts\bump-version.ps1 patch -Notes "kucuk duzeltmeler"
    .\scripts\bump-version.ps1 minor -SkipVerify -NoPush
#>
[CmdletBinding()]
param(
    [Parameter(Position = 0)]
    [string]$Version = "",

    [switch]$DryRun,
    [switch]$SkipVerify,
    [switch]$NoPush,
    [string]$Notes = "",

    # Her dogrulama komutu icin zaman asimi (saniye). Surekli bekleme yok.
    [int]$VerifyTimeoutSeconds = 900
)

$ErrorActionPreference = "Stop"

# --- Betik kok dizini -------------------------------------------------------
$root = Split-Path -Parent $PSScriptRoot
Set-Location $root

$utf8NoBom = New-Object System.Text.UTF8Encoding($false)

function Read-Text([string]$relativePath) {
    return [System.IO.File]::ReadAllText((Join-Path $root $relativePath), [System.Text.Encoding]::UTF8)
}

function Write-Text([string]$relativePath, [string]$text) {
    [System.IO.File]::WriteAllText((Join-Path $root $relativePath), $text, $utf8NoBom)
}

function Fail([string]$message) {
    Write-Host ""
    Write-Host "HATA: $message" -ForegroundColor Red
    exit 1
}

function Info([string]$message) { Write-Host $message -ForegroundColor Cyan }
function Ok([string]$message) { Write-Host $message -ForegroundColor Green }
function Warn([string]$message) { Write-Host $message -ForegroundColor Yellow }

<#
    Git komutlarini calistirir ve cikis kodunu dondurur.

    Neden sarmalayici? Windows PowerShell 5.1'de git'in stderr'e yazdigi zararsiz
    uyarilar (orn. "LF will be replaced by CRLF") $ErrorActionPreference = "Stop"
    ile birlikte betigi kesen bir hata gibi davranir. Burada stderr yakalanip
    normal cikti olarak basiliyor; hata karari yalnizca cikis koduna gore verilir.
#>
function Invoke-Git {
    param([Parameter(Mandatory = $true)][string[]]$GitArgs)

    $previous = $ErrorActionPreference
    $ErrorActionPreference = "Continue"
    try {
        & git @GitArgs 2>&1 | ForEach-Object {
            $line = if ($_ -is [System.Management.Automation.ErrorRecord]) { $_.ToString() } else { [string]$_ }
            if ($line -and $line.Trim()) { Write-Host "    $line" }
        }
    }
    finally {
        $ErrorActionPreference = $previous
    }
    return $(if ($null -eq $LASTEXITCODE) { 0 } else { $LASTEXITCODE })
}

# --- 1) Mevcut surum --------------------------------------------------------
$packageJsonText = Read-Text "package.json"
if ($packageJsonText -notmatch '"version"\s*:\s*"(\d+\.\d+\.\d+)"') {
    Fail "package.json icinde surum alani bulunamadi."
}
$current = $Matches[1]
Info "Mevcut surum : $current"

# --- 2) Hedef surumu hesapla ------------------------------------------------
$parts = $current.Split('.')
$curMajor = [int]$parts[0]
$curMinor = [int]$parts[1]
$curPatch = [int]$parts[2]

$target = ""
$requested = $Version.Trim()
if (-not $requested -and $DryRun) { $requested = "patch" }

switch -Regex ($requested) {
    '^v?(\d+\.\d+\.\d+)$' { $target = $Matches[1]; break }
    '(?i)^patch$' { $target = "$curMajor.$curMinor.$($curPatch + 1)"; break }
    '(?i)^minor$' { $target = "$curMajor.$($curMinor + 1).0"; break }
    '(?i)^major$' { $target = "$($curMajor + 1).0.0"; break }
    default {
        Fail "Kullanim: .\scripts\bump-version.ps1 <x.y.z|patch|minor|major> [-DryRun] [-SkipVerify] [-NoPush] [-Notes ""...""]"
    }
}

if ([version]$target -le [version]$current) {
    Fail "Hedef surum ($target) mevcut surumden ($current) buyuk olmalidir."
}

Info "Hedef surum  : $target"

# --- 3) On kontroller -------------------------------------------------------
if ((& git tag -l "v$target" 2>$null)) {
    Fail "'v$target' etiketi zaten var."
}

$dirty = (& git status --porcelain 2>$null)
if ($dirty -and -not $DryRun) {
    Fail "Calisma agaci temiz degil. Once commit/stash edin:`n$dirty"
}

# --- 4) Dosya degisiklik plani ---------------------------------------------
# Yalnizca hedeflenen konumlar degistirilir:
#   - package.json / tauri.conf.json : ilk "version": "<current>"
#   - package-lock.json              : ilk 2 "version": "<current>" (kok + "")
#   - Cargo.toml                     : ilk version = "<current>" ([package])
#   - Cargo.lock                     : yalnizca mineforge-launcher paket girdisi

function Replace-First([string]$text, [string]$needle, [string]$replacement, [int]$count) {
    $result = $text
    $searchFrom = 0
    $changed = 0
    for ($i = 0; $i -lt $count; $i++) {
        $pos = $result.IndexOf($needle, $searchFrom, [System.StringComparison]::Ordinal)
        if ($pos -lt 0) { break }
        $result = $result.Substring(0, $pos) + $replacement + $result.Substring($pos + $needle.Length)
        $searchFrom = $pos + $replacement.Length
        $changed++
    }
    return @{ Text = $result; Changed = $changed }
}

$plans = @()

# package.json
$pkg = Replace-First $packageJsonText ('"version": "' + $current + '"') ('"version": "' + $target + '"') 1
$plans += @{ File = "package.json"; Text = $pkg.Text; Changed = $pkg.Changed; Expected = 1 }

# package-lock.json (kok + packages[""])
$lockText = Read-Text "package-lock.json"
$lock = Replace-First $lockText ('"version": "' + $current + '"') ('"version": "' + $target + '"') 2
$plans += @{ File = "package-lock.json"; Text = $lock.Text; Changed = $lock.Changed; Expected = 2 }

# tauri.conf.json
$confText = Read-Text "src-tauri/tauri.conf.json"
$conf = Replace-First $confText ('"version": "' + $current + '"') ('"version": "' + $target + '"') 1
$plans += @{ File = "src-tauri/tauri.conf.json"; Text = $conf.Text; Changed = $conf.Changed; Expected = 1 }

# Cargo.toml ([package] version)
$cargoText = Read-Text "src-tauri/Cargo.toml"
$cargo = Replace-First $cargoText ('version = "' + $current + '"') ('version = "' + $target + '"') 1
$plans += @{ File = "src-tauri/Cargo.toml"; Text = $cargo.Text; Changed = $cargo.Changed; Expected = 1 }

# Cargo.lock (yalnizca mineforge-launcher girdisi)
$cargoLockText = Read-Text "src-tauri/Cargo.lock"
$pattern = '(name = "mineforge-launcher"\r?\nversion = ")[^"]+(")'
$cargoLockNew = [regex]::Replace($cargoLockText, $pattern, ('${1}' + $target + '${2}'), 1)
$lockChanged = 0
if ($cargoLockNew -ne $cargoLockText) { $lockChanged = 1 }
$plans += @{ File = "src-tauri/Cargo.lock"; Text = $cargoLockNew; Changed = $lockChanged; Expected = 1 }

foreach ($plan in $plans) {
    if ($plan.Changed -ne $plan.Expected) {
        Fail ("{0}: beklenen {1} degisiklik, bulunan {2}. Surum alanlari beklenen bicimde degil." -f $plan.File, $plan.Expected, $plan.Changed)
    }
}

# --- 5) CHANGELOG notlari (ADIM 14) -----------------------------------------
# Surum notlari commit gecmisinden uretilir (Conventional Commits):
#   feat -> Eklenenler · fix -> Duzeltmeler · perf/refactor/style/build -> Degisenler
#   docs/chore/test/ci/revert -> Diger
# Commit yoksa (ilk surum vb.) bos taslak birakilir; elle doldurulur.
function Get-LastTag {
    $previous = $ErrorActionPreference
    $ErrorActionPreference = "Continue"
    try { $tag = (& git describe --tags --abbrev=0 2>$null) } finally { $ErrorActionPreference = $previous }
    if (-not $tag) { return "" }
    return ([string]$tag).Trim()
}

function New-ChangelogSection([string]$version, [string]$date, [string]$fromTag) {
    $range = if ($fromTag) { "$fromTag..HEAD" } else { "HEAD" }

    $previous = $ErrorActionPreference
    $ErrorActionPreference = "Continue"
    try {
        $subjects = & git log $range --no-merges --pretty=format:"%s" 2>$null
    }
    finally { $ErrorActionPreference = $previous }

    $added = New-Object System.Collections.ArrayList
    $fixed = New-Object System.Collections.ArrayList
    $changed = New-Object System.Collections.ArrayList
    $other = New-Object System.Collections.ArrayList

    foreach ($raw in @($subjects)) {
        $line = ([string]$raw).Trim()
        if (-not $line) { continue }
        # Surum commitleri ve merge'ler notlara girmez.
        if ($line -match '^chore\(release\):') { continue }
        if ($line -match '^Merge ') { continue }

        if ($line -notmatch '^(?<type>[a-zA-Z]+)(?:\((?<scope>[^)]+)\))?!?:\s*(?<text>.+)$') {
            [void]$other.Add("- $line")
            continue
        }

        $type = $Matches['type'].ToLowerInvariant()
        $scope = $Matches['scope']
        $text = $Matches['text'].Trim()
        $entry = if ($scope) { "- **${scope}:** $text" } else { "- $text" }

        switch ($type) {
            'feat' { [void]$added.Add($entry) }
            'fix' { [void]$fixed.Add($entry) }
            'perf' { [void]$changed.Add($entry) }
            'refactor' { [void]$changed.Add($entry) }
            'style' { [void]$changed.Add($entry) }
            'build' { [void]$changed.Add($entry) }
            default { [void]$other.Add($entry) }
        }
    }

    $total = $added.Count + $fixed.Count + $changed.Count + $other.Count

    $builder = New-Object System.Text.StringBuilder
    [void]$builder.Append("## [$version] — $date`n")

    if ($total -eq 0) {
        # Gecmis bulunamadi: eski bos taslak (elle doldurulur).
        [void]$builder.Append("`n### Eklenenler`n- `n`n### Düzeltmeler`n- `n`n### Değişenler`n- `n`n")
        return @{ Text = $builder.ToString(); Count = 0 }
    }

    $sections = @(
        @{ Title = "Eklenenler"; Items = $added },
        @{ Title = "Düzeltmeler"; Items = $fixed },
        @{ Title = "Değişenler"; Items = $changed },
        @{ Title = "Diğer"; Items = $other }
    )

    foreach ($part in $sections) {
        if ($part.Items.Count -eq 0) { continue }
        [void]$builder.Append("`n### $($part.Title)`n")
        foreach ($item in $part.Items) { [void]$builder.Append("$item`n") }
    }
    [void]$builder.Append("`n")

    return @{ Text = $builder.ToString(); Count = $total }
}

$today = Get-Date -Format "yyyy-MM-dd"
$lastTag = Get-LastTag
$generated = New-ChangelogSection $target $today $lastTag
$section = $generated.Text
if ($generated.Count -gt 0) {
    Ok ("CHANGELOG notlari uretildi: {0} commit ({1} -> HEAD)" -f $generated.Count, $lastTag)
}
else {
    Warn "Commit bulunamadi (son tag: $lastTag); CHANGELOG bos taslak olarak birakildi."
}

$changelogText = Read-Text "CHANGELOG.md"
# Dosyanin kendi satir sonunu kullan: CRLF/LF karisikligi git uyarisi uretmesin.
$nl = if ($changelogText -match "`r`n") { "`r`n" } else { "`n" }
$section = ($section -replace "`r`n", "`n") -replace "`n", $nl
$firstHeading = [regex]::Match($changelogText, '(?m)^## \[')
if (-not $firstHeading.Success) {
    Fail "CHANGELOG.md icinde '## [' baslik bulunamadi."
}
$newChangelog = $changelogText.Substring(0, $firstHeading.Index) + $section + $changelogText.Substring($firstHeading.Index)

# Link referansi (alt kisim): [x.y.z]: https://github.com/<owner>/<repo>/releases/tag/vX.Y.Z
$remoteUrl = ""
try { $remoteUrl = (& git remote get-url origin 2>$null) } catch { $remoteUrl = "" }
$repoSlug = ""
if ($remoteUrl -match 'github\.com[:/](?<owner>[^/]+)/(?<repo>[^/.]+)') {
    $repoSlug = "$($Matches['owner'])/$($Matches['repo'])"
}
if ($repoSlug) {
    $linkLine = "[$target]: https://github.com/$repoSlug/releases/tag/v$target"
    $firstLink = [regex]::Match($newChangelog, '(?m)^\[\d+\.\d+\.\d+\]:')
    if ($firstLink.Success) {
        $newChangelog = $newChangelog.Substring(0, $firstLink.Index) + $linkLine + $nl + $newChangelog.Substring($firstLink.Index)
    }
    else {
        $newChangelog = $newChangelog.TrimEnd() + $nl + $linkLine + $nl
    }
}
else {
    Warn "git remote 'github.com' bicimi degil; CHANGELOG link referansi eklenmedi."
}

$plans += @{ File = "CHANGELOG.md"; Text = $newChangelog; Changed = 1; Expected = 1 }

# --- 6) DryRun: yalnizca plani yazdir --------------------------------------
if ($DryRun) {
    Info ""
    Info "DRY RUN - hicbir dosya degistirilmedi."
    foreach ($plan in $plans) {
        Write-Host ("  degisecek: {0} ({1} degisiklik)" -f $plan.File, $plan.Changed)
    }
    Info ""
    Info "CHANGELOG bolumu:"
    Write-Host $section
    Info "Calistirilacak komutlar:"
    Write-Host "  npm run build"
    Write-Host "  cargo fmt --all -- --check"
    Write-Host "  cargo check"
    Write-Host "  cargo test --lib"
    Write-Host "  git add ... / git commit (chore(release): v$target surum yukseltmesi)"
    Write-Host "  git tag -a v$target"
    Write-Host "  git push origin main"
    Write-Host "  git push origin v$target"
    exit 0
}

# --- 7) Dosyalari yaz ------------------------------------------------------
foreach ($plan in $plans) {
    Write-Text $plan.File $plan.Text
}
Ok "5 surum dosyasi + CHANGELOG.md guncellendi."

# --- 8) Dogrulama ----------------------------------------------------------
function Revert-Changes {
    & git checkout -- package.json package-lock.json src-tauri/Cargo.toml src-tauri/Cargo.lock src-tauri/tauri.conf.json CHANGELOG.md 2>$null | Out-Null
}

function Invoke-Verify([string]$label, [string]$cmdLine, [string]$workDir) {
    Info "Dogrulama: $label"

    # Zaman asimi sinirli bekleme: cargo/rustc uzun surebilir, sonsuz bekleme yok.
    $token = [guid]::NewGuid().ToString("N")
    $outLog = Join-Path $env:TEMP "mf-bump-verify-$token.out.log"
    $errLog = Join-Path $env:TEMP "mf-bump-verify-$token.err.log"

    # cmd.exe KENDI yonlendirmesini kullanir (> out 2> err).
    #
    # Neden: `Start-Process -RedirectStandardOutput -Wait` .NET boru (pipe)
    # tanitaclari olusturur; alt surecler (rustc, node ...) bu tanitaci miras
    # alip yasamaya devam ederse akis EOF'a ulasmaz ve -Wait HIC DONMEZ.
    # v0.1.4 cikisinda `cargo check` sonrasi tam bu yuzden askida kaldi.
    # cmd yonlendirmesi dosya tanitaci kullanir; kimse beklemez.
    $fullCommand = "cd /d `"$workDir`" && $cmdLine > `"$outLog`" 2> `"$errLog`""

    $proc = Start-Process -FilePath "cmd.exe" -ArgumentList "/c", $fullCommand -NoNewWindow -PassThru

    $timedOut = $false
    try {
        Wait-Process -InputObject $proc -Timeout $VerifyTimeoutSeconds -ErrorAction Stop
    }
    catch {
        $timedOut = $true
    }

    if ($timedOut) {
        # Alt surecler dahil oldur, degisiklikleri geri al.
        & taskkill /PID $proc.Id /T /F 2>$null | Out-Null

        Write-Host "--- cikti (son 10 satir) ---"
        Write-Host ((Get-Content $outLog -Tail 10 -ErrorAction SilentlyContinue) -join "`n")
        Write-Host ((Get-Content $errLog -Tail 10 -ErrorAction SilentlyContinue) -join "`n")
        Remove-Item $outLog, $errLog -ErrorAction SilentlyContinue
        Revert-Changes
        Fail "$label zaman asimina ugradi ($VerifyTimeoutSeconds sn). Degisiklikler geri alindi."
    }

    $exitCode = 0
    try {
        $proc.Refresh()
        if ($null -ne $proc.ExitCode) { $exitCode = [int]$proc.ExitCode }
    }
    catch {
        # Cikis kodu okunamazsa guvenli tarafta kal.
        $exitCode = 1
    }

    if ($exitCode -ne 0) {
        Write-Host "--- cikti (son 10 satir) ---"
        Write-Host ((Get-Content $outLog -Tail 10 -ErrorAction SilentlyContinue) -join "`n")
        Write-Host ((Get-Content $errLog -Tail 10 -ErrorAction SilentlyContinue) -join "`n")
        Remove-Item $outLog, $errLog -ErrorAction SilentlyContinue
        Revert-Changes
        Fail "$label basarisiz (cikis kodu $exitCode). Degisiklikler geri alindi."
    }

    Ok "  $label tamam"
    Remove-Item $outLog, $errLog -ErrorAction SilentlyContinue
}

if (-not $SkipVerify) {
    $cargoBin = Join-Path $env:USERPROFILE ".cargo\bin"
    if (Test-Path $cargoBin) { $env:Path = "$cargoBin;$env:Path" }

    Invoke-Verify "npm run build" "npm run build" $root
    Invoke-Verify "cargo fmt --all -- --check" "cargo fmt --all -- --check" (Join-Path $root "src-tauri")
    Invoke-Verify "cargo check" "cargo check" (Join-Path $root "src-tauri")
    Invoke-Verify "cargo test --lib" "cargo test --lib" (Join-Path $root "src-tauri")
}
else {
    Warn "-SkipVerify: dogrulama komutlari atlandi."
}

# --- 9) Commit + annotated tag ---------------------------------------------
$files = @(
    "package.json",
    "package-lock.json",
    "src-tauri/Cargo.toml",
    "src-tauri/Cargo.lock",
    "src-tauri/tauri.conf.json",
    "CHANGELOG.md"
)

$code = Invoke-Git -GitArgs (@("add") + $files)
if ($code -ne 0) { Fail "git add basarisiz." }

$changelogNote = if ($generated.Count -gt 0) {
    "CHANGELOG: v$target notlari commitlerden uretildi ($($generated.Count) commit)"
}
else {
    "CHANGELOG: v$target bos taslagi eklendi (elle doldurulacak)"
}

$commitMsg = @"
chore(release): v$target surum yukseltmesi

- Surum $current -> $target (package.json, package-lock.json, Cargo.toml,
  Cargo.lock, tauri.conf.json)
- $changelogNote
"@
if ($Notes) { $commitMsg += "- $Notes`n" }

$msgFile = Join-Path $env:TEMP "mf-bump-commit-msg.txt"
[System.IO.File]::WriteAllText($msgFile, $commitMsg, $utf8NoBom)
$commitCode = Invoke-Git -GitArgs @("commit", "-F", $msgFile)
Remove-Item $msgFile -ErrorAction SilentlyContinue
if ($commitCode -ne 0) { Fail "git commit basarisiz." }

$tagMsg = "v$target - MineForge surum yukseltmesi"
if ($Notes) { $tagMsg += "`n`n$Notes" }
$code = Invoke-Git -GitArgs @("tag", "-a", "v$target", "-m", $tagMsg)
if ($code -ne 0) { Fail "git tag basarisiz." }
Ok "Commit + tag olusturuldu: v$target"

# --- 10) Push --------------------------------------------------------------
if ($NoPush) {
    Warn "-NoPush: uzaga gonderilmedi. Elle: git push origin main ; git push origin v$target"
}
else {
    Info "Uzaga gonderiliyor (main + v$target)..."
    $code = Invoke-Git -GitArgs @("push", "origin", "main")
    if ($code -ne 0) { Fail "git push origin main basarisiz." }

    $code = Invoke-Git -GitArgs @("push", "origin", "v$target")
    if ($code -ne 0) { Fail "git push origin v$target basarisiz." }

    Ok "Push tamam: GitHub Actions release akisi tetiklendi."
    if ($repoSlug) {
        Write-Host ""
        Info "Sonraki adim: Actions tamamlaninca taslak surumu yayimlayin:"
        Write-Host "  https://github.com/$repoSlug/releases"
    }
}

# --- 11) Ozet --------------------------------------------------------------
Write-Host ""
Ok "===== Surum yukseltme tamamlandi ====="
Write-Host "  Surum : $current -> $target"
Write-Host "  Tag   : v$target"

