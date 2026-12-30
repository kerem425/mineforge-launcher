#Requires -Version 5.1
<#
.SYNOPSIS
    CHANGELOG.md icinden surum notlarini (release govdesi) cikarir.

.DESCRIPTION
    ADIM 14 — CHANGELOG otomasyonu. `## [<surum>]` basligindan sonraki bolumu
    alir, basligi `## MineForge v<surum>` yapar ve "Indirme" bolumunu ekler.
    Hem `.github/workflows/release.yml` (taslak surum govdesi) hem de elle
    yayimlama icin kullanilir.

    Surum basligi CHANGELOG.md'de yoksa cikis kodu 0 ile genel bir govde
    yazilir (workflow_dispatch'te tag olmadigi icin `main` gelir; is akisi
    kirilmaz).

.PARAMETER Version
    Surum numarasi: `0.1.8` veya `v0.1.8`.

.PARAMETER OutFile
    Govdeyi bu dosyaya da yazar (UTF-8, BOM'suz, LF).

.PARAMETER NoDownloadInfo
    "Indirme" bolumunu eklemez.

.EXAMPLE
    .\scripts\release-notes.ps1 0.1.8

.EXAMPLE
    .\scripts\release-notes.ps1 v0.1.8 -OutFile release-notes.md
#>
param(
    [Parameter(Position = 0)]
    [string]$Version = "",

    [string]$OutFile = "",

    [switch]$NoDownloadInfo
)

$ErrorActionPreference = "Stop"

$root = Split-Path -Parent $PSScriptRoot
$changelogPath = Join-Path $root "CHANGELOG.md"
$utf8NoBom = New-Object System.Text.UTF8Encoding($false)

function Write-Notes([string]$text) {
    if ($OutFile) {
        $target = if ([System.IO.Path]::IsPathRooted($OutFile)) { $OutFile } else { Join-Path $root $OutFile }
        [System.IO.File]::WriteAllText($target, $text, $utf8NoBom)
    }
    Write-Output $text
}

if (-not (Test-Path -LiteralPath $changelogPath)) {
    Write-Error "CHANGELOG.md bulunamadi: $changelogPath"
    exit 1
}

$version = $Version.Trim()
if ($version -match '^[vV]') { $version = $version.Substring(1) }

# Semver degilse (orn. workflow_dispatch'te `main`) surum yok sayilir: genel
# govde yazilir, dosya adlarinda sacma bir "vmain" olusmaz.
if ($version -notmatch '^\d+\.\d+\.\d+$') { $version = "" }

$changelog = [System.IO.File]::ReadAllText($changelogPath, [System.Text.Encoding]::UTF8)

# Depo adi (CHANGELOG baglantisi icin); bulunamazsa baglanti eklenmez.
$slug = ""
$previous = $ErrorActionPreference
$ErrorActionPreference = "Continue"
try { $remoteUrl = (& git -C $root remote get-url origin 2>$null) } finally { $ErrorActionPreference = $previous }
if ($remoteUrl -and ([string]$remoteUrl -match 'github\.com[:/](?<owner>[^/]+)/(?<repo>[^/.]+)')) {
    $slug = "$($Matches['owner'])/$($Matches['repo'])"
}

function Add-DownloadInfo([string]$text) {
    if ($NoDownloadInfo) { return $text }

    $ver = if ($version) { $version } else { "X.Y.Z" }
    $lines = @(
        "",
        "### Indirme",
        "- **Windows kurulum (NSIS):** ``MineForge_${ver}_x64-setup.exe``",
        "- **Windows MSI:** ``MineForge_${ver}_x64_en-US.msi``",
        "- **Otomatik guncelleme:** ``latest.json`` (Tauri updater — uygulama ici **Ayarlar > Guncellemeler**)"
    )

    if ($slug -and $version) {
        $lines += ""
        $lines += "**Tam degisiklik kaydi:** [CHANGELOG.md](https://github.com/$slug/blob/v$ver/CHANGELOG.md)"
    }

    return ($text.TrimEnd() + "`n" + ($lines -join "`n") + "`n")
}

# Surum basligi var mi? (`## [0.1.8] — 2026-12-31`)
$body = ""
if ($version) {
    $pattern = '(?ms)^## \[' + [regex]::Escape($version) + '\][^\r\n]*\r?\n(?<body>.*?)(?=^## \[|\z)'
    $match = [regex]::Match($changelog, $pattern)
    if ($match.Success) {
        $body = $match.Groups['body'].Value
    }
}

if (-not $body -or -not $body.Trim()) {
    $title = if ($version) { "MineForge v$version" } else { "MineForge" }
    $fallback = @(
        "## $title",
        "",
        "Windows icin otomatik kurulum paketleri (NSIS ``.exe`` ve MSI) eklenmistir.",
        "",
        "- Kurulum: ``MineForge_<surum>_x64-setup.exe``",
        "- Otomatik guncelleme: uygulama ici **Ayarlar > Guncellemeler** ekrani"
    ) -join "`n"

    # Indirme bolumu fallback metninde zaten var; surum yoksa dosya adi da yok.
    Write-Notes $fallback
    exit 0
}

$notes = "## MineForge v$version`n" + ($body -replace "`r`n", "`n").TrimEnd() + "`n"

Write-Notes (Add-DownloadInfo $notes)
exit 0
