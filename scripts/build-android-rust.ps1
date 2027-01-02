param(
    [string[]]$Targets = @("x86_64-linux-android", "aarch64-linux-android", "i686-linux-android", "armv7-linux-androideabi")
)

$ErrorActionPreference = "Stop"

$repoRoot = Split-Path -Parent $PSScriptRoot
$ndkBase = Join-Path $env:LOCALAPPDATA "Android\Sdk\ndk"
$ndkVersion = Get-ChildItem $ndkBase -Directory | Sort-Object Name -Descending | Select-Object -First 1
if (-not $ndkVersion) {
    throw "Android NDK not found under $ndkBase"
}

$toolchainBin = Join-Path $ndkVersion.FullName "toolchains\llvm\prebuilt\windows-x86_64\bin"
$jniLibsRoot = Join-Path $repoRoot "android\app\src\main\jniLibs"
$manifestPath = Join-Path $repoRoot "crates\sieve-android\Cargo.toml"

Write-Host "Using NDK: $($ndkVersion.FullName)"

$targetMap = @{
    "x86_64-linux-android"    = @{ abi = "x86_64";      clang = "x86_64-linux-android26-clang.cmd";      envKey = "X86_64_LINUX_ANDROID";    ccKey = "x86_64_linux_android" }
    "aarch64-linux-android"   = @{ abi = "arm64-v8a";   clang = "aarch64-linux-android26-clang.cmd";     envKey = "AARCH64_LINUX_ANDROID";   ccKey = "aarch64_linux_android" }
    "i686-linux-android"      = @{ abi = "x86";         clang = "i686-linux-android26-clang.cmd";        envKey = "I686_LINUX_ANDROID";      ccKey = "i686_linux_android" }
    "armv7-linux-androideabi" = @{ abi = "armeabi-v7a"; clang = "armv7a-linux-androideabi26-clang.cmd";  envKey = "ARMV7_LINUX_ANDROIDEABI"; ccKey = "armv7_linux_androideabi" }
}

$arPath = Join-Path $toolchainBin "llvm-ar.exe"
$installedTargets = (& rustup target list --installed) -split "`r?`n"

foreach ($t in $Targets) {
    $info = $targetMap[$t]
    if (-not $info) { throw "Unsupported target: $t" }

    if ($installedTargets -notcontains $t) {
        Write-Host "=== Installing Rust target $t ==="
        & rustup target add $t
        if ($LASTEXITCODE -ne 0) {
            throw "Failed to install Rust target $t"
        }
    }

    $clangCmd = Join-Path $toolchainBin $info.clang
    if (-not (Test-Path $clangCmd)) {
        throw "NDK clang wrapper not found: $clangCmd"
    }

    [Environment]::SetEnvironmentVariable("CARGO_TARGET_$($info.envKey)_LINKER", $clangCmd, "Process")
    [Environment]::SetEnvironmentVariable("CARGO_TARGET_$($info.envKey)_RUSTFLAGS", "-C link-arg=-Wl,-z,max-page-size=16384", "Process")
    [Environment]::SetEnvironmentVariable("CC_$($info.ccKey)", $clangCmd, "Process")
    [Environment]::SetEnvironmentVariable("AR_$($info.ccKey)", $arPath, "Process")

    Write-Host "=== Building sieve-android for $t ($($info.abi), 16KB aligned) ==="
    & cargo build --manifest-path $manifestPath --target $t --release
    if ($LASTEXITCODE -ne 0) {
        throw "Cargo build failed for $t"
    }

    $targetDir = if ($env:CARGO_TARGET_DIR) { $env:CARGO_TARGET_DIR } else { Join-Path $repoRoot "crates\sieve-android\target" }
    $soSrc = Join-Path $targetDir "$t\release\libsieve_android.so"
    $abiDir = Join-Path $jniLibsRoot $info.abi
    New-Item -ItemType Directory -Force -Path $abiDir | Out-Null
    Copy-Item -Force $soSrc (Join-Path $abiDir "libsieve_android.so")
    Write-Host "Copied $soSrc -> $(Join-Path $abiDir 'libsieve_android.so')"
}

Write-Host "=== All Android Rust JNI libraries built successfully! ==="
