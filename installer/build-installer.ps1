$ErrorActionPreference = "Stop"

$repoRoot = Split-Path -Parent $PSScriptRoot
Set-Location $repoRoot

# Read version dynamically from workspace Cargo.toml
$cargoText = Get-Content (Join-Path $repoRoot "Cargo.toml") -Raw
$verMatch = [regex]::Match($cargoText, '(?m)^\s*version\s*=\s*"([^"]+)"')
if (-not $verMatch.Success) {
    throw "Cargo.toml icinden surum okunamadi."
}
$buildNumber = [uint16](Get-Content (Join-Path $repoRoot "BUILD_NUMBER") -Raw).Trim()
$rawVer = $verMatch.Groups[1].Value.Trim()
$shortVer = if ($rawVer.EndsWith(".0")) { $rawVer.Substring(0, $rawVer.Length - 2) } else { $rawVer }
$ver = "v$shortVer"

# Strip local user/repo paths from panic/debug strings and link MSVC CRT statically for clean Win10/11 launches
$prevEncodedFlags = $env:CARGO_ENCODED_RUSTFLAGS
$sep = [char]0x1f
$encodedParts = @(
    "-C", "target-feature=+crt-static",
    "--remap-path-prefix=$env:USERPROFILE=/src",
    "--remap-path-prefix=$repoRoot=/sieve"
)
if ([string]::IsNullOrWhiteSpace($prevEncodedFlags)) {
    $env:CARGO_ENCODED_RUSTFLAGS = ($encodedParts -join $sep)
} else {
    $env:CARGO_ENCODED_RUSTFLAGS = "$prevEncodedFlags$sep$($encodedParts -join $sep)"
}

try {
    Write-Host "[Sieve $ver] Release derleniyor (cargo build --locked --release --workspace)..." -ForegroundColor Cyan
    cargo build --locked --release --workspace
    if ($LASTEXITCODE -ne 0) {
        throw "Cargo build basarisiz oldu (kod $LASTEXITCODE)."
    }
} finally {
    $env:CARGO_ENCODED_RUSTFLAGS = $prevEncodedFlags
}

$stageDir = Join-Path $repoRoot "dist\v1"
if (-not (Test-Path $stageDir)) {
    New-Item -ItemType Directory -Path $stageDir -Force | Out-Null
}

Copy-Item (Join-Path $repoRoot "target\release\sieve-service.exe") (Join-Path $stageDir "sieve-service.exe") -Force
Copy-Item (Join-Path $repoRoot "target\release\sieve-ui.exe") (Join-Path $stageDir "sieve-ui.exe") -Force

# Verify neither release binary imports VCRUNTIME140.dll / VCRUNTIME140_1.dll
function Test-PeNoVcRuntime {
    param([string]$ExePath)
    $bytes = [System.IO.File]::ReadAllBytes($ExePath)
    $pe = [System.BitConverter]::ToInt32($bytes, 0x3C)
    $numSec = [System.BitConverter]::ToUInt16($bytes, $pe + 6)
    $optSz = [System.BitConverter]::ToUInt16($bytes, $pe + 20)
    $magic = [System.BitConverter]::ToUInt16($bytes, $pe + 24)
    $ddOff = $pe + 24 + $(if ($magic -eq 0x20B) { 112 } else { 96 })
    $impRva = [System.BitConverter]::ToUInt32($bytes, $ddOff + 8)
    $secOff = $pe + 24 + $optSz
    $secs = @()
    for ($i = 0; $i -lt $numSec; $i++) {
        $s = $secOff + ($i * 40)
        $vsz = [System.BitConverter]::ToUInt32($bytes, $s + 8)
        $va = [System.BitConverter]::ToUInt32($bytes, $s + 12)
        $rsz = [System.BitConverter]::ToUInt32($bytes, $s + 16)
        $ra = [System.BitConverter]::ToUInt32($bytes, $s + 20)
        $secs += [pscustomobject]@{ VA = $va; Size = [Math]::Max($vsz, $rsz); RA = $ra }
    }
    $rvaToOff = {
        param([uint32]$Rva)
        foreach ($sec in $secs) {
            if ($Rva -ge $sec.VA -and $Rva -lt ($sec.VA + $sec.Size)) {
                return [int]($sec.RA + ($Rva - $sec.VA))
            }
        }
        return -1
    }
    $off = & $rvaToOff $impRva
    $found = @()
    while ($off -ge 0 -and ($off + 20) -le $bytes.Length) {
        $nameRva = [System.BitConverter]::ToUInt32($bytes, $off + 12)
        if ($nameRva -eq 0) { break }
        $no = & $rvaToOff $nameRva
        if ($no -lt 0) { break }
        $end = $no
        while ($end -lt $bytes.Length -and $bytes[$end] -ne 0) { $end++ }
        $dll = [System.Text.Encoding]::ASCII.GetString($bytes, $no, $end - $no)
        if ($dll -match '^vcruntime140') {
            $found += $dll
        }
        $off += 20
    }
    if ($found.Count -gt 0) {
        throw "PE import kontrolu basarisiz: $ExePath hala $($found -join ', ') bagimliligi iceriyor!"
    }
}

Test-PeNoVcRuntime (Join-Path $stageDir "sieve-service.exe")
Test-PeNoVcRuntime (Join-Path $stageDir "sieve-ui.exe")
Write-Host "[OK] Statik CRT dogrulandi (VCRUNTIME140 bagimliligi yok)." -ForegroundColor Green

Write-Host "[OK] Ikililer hazir: $stageDir" -ForegroundColor Green

$isccCandidates = @(
    (Get-Command iscc -ErrorAction SilentlyContinue | Select-Object -ExpandProperty Source -ErrorAction SilentlyContinue),
    "C:\Program Files (x86)\Inno Setup 6\ISCC.exe",
    "C:\Program Files\Inno Setup 6\ISCC.exe",
    "$env:LOCALAPPDATA\Programs\Inno Setup 6\ISCC.exe"
) | Where-Object { $_ -and (Test-Path $_) }

$iscc = $isccCandidates | Select-Object -First 1
if (-not $iscc) {
    Write-Error "Inno Setup 6 (ISCC.exe) bu makinede kurulu degil. Kurmak icin: winget install JRSoftware.InnoSetup"
    exit 1
}

Write-Host "[Sieve $ver] Inno Setup derleniyor: $iscc" -ForegroundColor Cyan
& $iscc "/DMyAppVersion=$ver" "/DBuildNumber=$buildNumber" (Join-Path $repoRoot "installer\Sieve.iss")
if ($LASTEXITCODE -ne 0) {
    throw "Inno Setup derlemesi basarisiz oldu (kod $LASTEXITCODE)."
}

$setupPath = Join-Path $repoRoot "dist\SieveSetup-$ver.exe"
if (-not (Test-Path $setupPath)) {
    throw "Beklenen kurulum dosyasi uretilmedi: $setupPath"
}

$sums = @()
foreach ($f in @($setupPath, (Join-Path $stageDir "sieve-service.exe"), (Join-Path $stageDir "sieve-ui.exe"))) {
    $hash = (Get-FileHash -Path $f -Algorithm SHA256).Hash.ToLower()
    $name = Split-Path -Leaf $f
    $sums += "$hash  $name"
}
$sumsPath = Join-Path $repoRoot "dist\SHA256SUMS.txt"
$sums | Set-Content -Path $sumsPath -Encoding ASCII
Write-Host "[OK] Kurulum dosyasi hazir: $setupPath" -ForegroundColor Green
Write-Host "[OK] SHA256 ozeti: $sumsPath" -ForegroundColor Green
Get-Content $sumsPath


# The local signing key is DPAPI-protected and is never copied into dist.
if (Test-Path (Join-Path $env:LOCALAPPDATA "SieveRelease\update-key.dpapi")) {
    cargo run --locked -p sieve-ui --example sign_update -- sign
    if ($LASTEXITCODE -ne 0) { throw "Guncelleme imzasi dogrulanamadi." }
} else {
    Write-Host "Yerel yayin anahtari yok. Kurulum olusturuldu, guncelleme bildirimi imzalanmadi."
}
