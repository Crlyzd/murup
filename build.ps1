<#
.SYNOPSIS
    build.ps1 - Murup Unified Automation Pipeline (Dev, Live Watch, Check, Smallest x64/ARM64 Releases)
#>
param(
    [switch]$Dev, [switch]$Live, [switch]$Check, [switch]$Build, [switch]$BuildX64, [switch]$BuildArm64,
    [switch]$BuildAll, [switch]$All, [switch]$Run, [switch]$Patch, [switch]$Minor, [switch]$Major,
    [string]$TargetVersion, [string]$OutputDir = "release", [switch]$Clean, [switch]$NoSccache, [switch]$NoPause, [switch]$Help
)

$ErrorActionPreference = "Stop"; $ProjectRoot = $PSScriptRoot; Set-Location $ProjectRoot
if (Test-Path "D:\BuildTools\Rust\.cargo") {
    if (-not $env:CARGO_HOME) { $env:CARGO_HOME = "D:\BuildTools\Rust\.cargo" }
    if (-not $env:RUSTUP_HOME) { $env:RUSTUP_HOME = "D:\BuildTools\Rust\.rustup" }
    if (-not $env:SCCACHE_DIR) { $env:SCCACHE_DIR = "D:\BuildTools\Rust\sccache" }
    if (-not $env:SCCACHE_SERVER_PORT) { $env:SCCACHE_SERVER_PORT = "35422" }
    if ($env:TEMP -notmatch '^[Dd]:\\') {
        $buildTmp = "D:\BuildTools\Rust\.tmp"
        if (-not (Test-Path $buildTmp)) { New-Item -ItemType Directory -Path $buildTmp -Force | Out-Null }
        $env:TEMP = $buildTmp; $env:TMP = $buildTmp
    }
    $rustBin = "D:\BuildTools\Rust\.cargo\bin"
    $pathParts = @($env:PATH -split ';' | Where-Object { $_ })
    if ($pathParts.Count -eq 0 -or $pathParts[0] -ine $rustBin) {
        $env:PATH = (@($rustBin) + @($pathParts | Where-Object { $_ -ine $rustBin })) -join ';'
    }
}
$ReleaseDir = Join-Path $ProjectRoot $OutputDir

function Invoke-Exit([int]$code = 0) {
    if (-not $NoPause) { Write-Host ""; [void](Read-Host "Press Enter to exit...") }
    exit $code
}
function Get-AppVersion {
    $m = [regex]::Match((Get-Content -Raw (Join-Path $ProjectRoot "Cargo.toml")), '(?m)^version\s*=\s*"([^"]+)"')
    if (-not $m.Success) { throw "Could not parse version from Cargo.toml." }
    return $m.Groups[1].Value
}
function Get-NativeArch { if ($env:PROCESSOR_ARCHITECTURE -match "ARM64" -or $env:PROCESSOR_ARCHITEW6432 -match "ARM64") { "arm64" } else { "x64" } }
function Stop-ActiveProcesses { Get-Process -Name "murup" -ErrorAction SilentlyContinue | Stop-Process -Force -ErrorAction SilentlyContinue }

function Confirm-Target([string]$triple) {
    $installed = @(rustup target list --installed)
    if ($installed -notcontains $triple) {
        Write-Host "Adding Rust target $triple..." -ForegroundColor Yellow
        rustup target add $triple; if ($LASTEXITCODE -ne 0) { throw "Failed to add Rust target $triple." }
    }
}

function Invoke-Cargo([string[]]$CargoArgs) {
    if ($NoSccache) { cargo --config 'build.rustc-wrapper=\"\"' @CargoArgs } else { cargo @CargoArgs }
}

function Show-HelpGuide {
    Write-Host "Murup Unified Build Script`nUsage:`n  .\build.ps1 -> Interactive Menu | -Dev -> Run debug UI | -Live -> Auto-rebuild watcher`n  -Check -> Tests, clippy & 250-line/unwrap audit | -Build [-Run] -> Fast native build`n  -BuildX64 / -BuildArm64 -> Smallest release EXE | -BuildAll / -All -> Both x64 + ARM64 + SHA256SUMS`n  -Patch | -Minor | -Major | -TargetVersion X.Y.Z -> Bump version | -Clean -> Purge caches`n  -NoSccache -> Disable sccache (--config build.rustc-wrapper=`"`") | -NoPause -> Skip exit prompt" -ForegroundColor Cyan
}

function Invoke-CheckMode {
    Write-Host "[Check 1/3] Running cargo test..." -ForegroundColor Yellow
    Invoke-Cargo @("test"); if ($LASTEXITCODE -ne 0) { throw "cargo test failed." }
    Write-Host "[Check 2/3] Running cargo clippy..." -ForegroundColor Yellow
    Invoke-Cargo @("clippy", "--all-targets", "--", "-D", "warnings"); if ($LASTEXITCODE -ne 0) { throw "cargo clippy failed." }
    Write-Host "[Check 3/3] Auditing <= 250-line ceiling and zero unwrap/expect..." -ForegroundColor Yellow
    $over = @(Get-ChildItem -Recurse -Include *.rs,*.slint -Path src,ui,build.rs | Where-Object { (Get-Content $_.FullName).Count -gt 250 })
    if ($over.Count -gt 0) { throw "250-line ceiling exceeded: $($over.Name -join ', ')" }
    $unwraps = @(Select-String -Path (Get-ChildItem -Recurse -Include *.rs -Path src,build.rs) -Pattern '\.unwrap\(|\.expect\(')
    if ($unwraps.Count -gt 0) { throw "Found forbidden .unwrap()/.expect(): $($unwraps[0].Path):$($unwraps[0].LineNumber)" }
    Write-Host "`nAll checks and governance audits passed!" -ForegroundColor Green
}

function Invoke-DevMode {
    Stop-ActiveProcesses; Write-Host "Launching Murup (Dev Mode --ui)..." -ForegroundColor Cyan
    Invoke-Cargo @("run", "--", "--ui"); if ($LASTEXITCODE -ne 0) { throw "cargo run failed." }
}

function Invoke-LiveWatch {
    Stop-ActiveProcesses; Write-Host "Initial debug build..." -ForegroundColor Cyan
    Invoke-Cargo @("build"); if ($LASTEXITCODE -ne 0) { throw "Initial cargo build failed." }
    $exe = Join-Path $ProjectRoot "target\debug\murup.exe"
    $proc = Start-Process -FilePath $exe -ArgumentList "--ui" -PassThru
    $wSrc = New-Object System.IO.FileSystemWatcher (Join-Path $ProjectRoot "src"), "*.rs"
    $wUi  = New-Object System.IO.FileSystemWatcher (Join-Path $ProjectRoot "ui"), "*.slint"
    foreach ($w in @($wSrc, $wUi)) { $w.IncludeSubdirectories = $true; $w.EnableRaisingEvents = $true }
    $dirty = $false; $lastEv = [DateTime]::MinValue
    $onChange = { $script:dirty = $true; $script:lastEv = Get-Date }
    $subs = @(
        Register-ObjectEvent $wSrc Changed -Action $onChange
        Register-ObjectEvent $wSrc Created -Action $onChange
        Register-ObjectEvent $wUi  Changed -Action $onChange
        Register-ObjectEvent $wUi  Created -Action $onChange
    )
    Write-Host "Watching src\ and ui\ for changes. Press Ctrl+C to stop." -ForegroundColor Green
    try {
        while ($true) {
            Start-Sleep -Milliseconds 250
            if ($dirty -and (((Get-Date) - $lastEv).TotalMilliseconds -ge 400)) {
                $dirty = $false; Write-Host "`n[Live] Change detected -> rebuilding..." -ForegroundColor Yellow
                Stop-ActiveProcesses; Invoke-Cargo @("build")
                if ($LASTEXITCODE -eq 0) { $proc = Start-Process -FilePath $exe -ArgumentList "--ui" -PassThru; Write-Host "[Live] Relaunched." -ForegroundColor Green }
                else { Write-Host "[Live] Build failed; waiting for next save..." -ForegroundColor Red }
            }
        }
    } finally {
        foreach ($s in $subs) { Unregister-Event -SubscriptionId $s.Id -ErrorAction SilentlyContinue }
        $wSrc.Dispose(); $wUi.Dispose(); Stop-ActiveProcesses
    }
}

function Invoke-CompileTarget([string]$triple, [string]$label, [string]$outFile, [string]$cargoProfile = "release") {
    Stop-ActiveProcesses; Confirm-Target $triple
    Write-Host "`n>>> Compiling ($cargoProfile) for $label ($triple)..." -ForegroundColor Yellow
    $prevFlags = $env:RUSTFLAGS
    try {
        if ($cargoProfile -eq "release") {
            $linkOpts = "-C link-arg=/OPT:REF -C link-arg=/OPT:ICF"
            $env:RUSTFLAGS = if ($prevFlags) { "$prevFlags $linkOpts" } else { $linkOpts }
        }
        Invoke-Cargo @("build", "--profile", $cargoProfile, "--target", $triple)
        if ($LASTEXITCODE -ne 0) {
            if ($triple -eq "aarch64-pc-windows-msvc") { Write-Host "[HINT] ARM64 cross-compile requires Visual Studio 'MSVC v143 - VS 2022 C++ ARM64 build tools'." -ForegroundColor Yellow }
            throw "Cargo $cargoProfile build for $triple failed."
        }
    } finally { $env:RUSTFLAGS = $prevFlags }
    $srcBin = Join-Path $ProjectRoot "target\$triple\$cargoProfile\murup.exe"
    if (-not (Test-Path $srcBin)) { throw "Binary not found at $srcBin" }
    if (-not (Test-Path $ReleaseDir)) { New-Item -ItemType Directory -Path $ReleaseDir -Force | Out-Null }
    $dest = Join-Path $ReleaseDir $outFile; Copy-Item -Path $srcBin -Destination $dest -Force
    $mb = [math]::Round((Get-Item $dest).Length / 1MB, 2)
    $sha = (Get-FileHash -Path $dest -Algorithm SHA256).Hash.ToLower()
    Write-Host "Output: $dest ($mb MB) | SHA256: $sha" -ForegroundColor Green
    return $dest
}

function Write-Checksums([string]$ver) {
    $files = @(Get-ChildItem -Path $ReleaseDir -Filter "murup-v$ver-*.exe" -ErrorAction SilentlyContinue)
    if ($files.Count -eq 0) { return }
    $lines = foreach ($f in $files) { "$((Get-FileHash -Path $f.FullName -Algorithm SHA256).Hash.ToLower())  $($f.Name)" }
    $out = Join-Path $ReleaseDir "SHA256SUMS.txt"
    [System.IO.File]::WriteAllLines($out, $lines, [System.Text.UTF8Encoding]::new($false))
    Write-Host "Checksums saved: $out" -ForegroundColor Cyan
}

function Invoke-VersionBump([string]$targetVer, [bool]$isPatch, [bool]$isMinor, [bool]$isMajor) {
    $cur = Get-AppVersion; $newVer = $targetVer
    if (-not $newVer) {
        $p = $cur.Split('.'); $maj = [int]$p[0]; $min = [int]$p[1]; $pat = [int]$p[2]
        if ($isMajor) { $maj++; $min = 0; $pat = 0 } elseif ($isMinor) { $min++; $pat = 0 } else { $pat++ }
        $newVer = "$maj.$min.$pat"
    }
    if ($newVer -notmatch '^\d+\.\d+\.\d+$') { throw "Invalid SemVer: '$newVer'. Expected X.Y.Z" }
    $utf8 = [System.Text.UTF8Encoding]::new($false)
    $cargoPath = Join-Path $ProjectRoot "Cargo.toml"; $aboutPath = Join-Path $ProjectRoot "ui\about_tab.slint"
    [System.IO.File]::WriteAllText($cargoPath, ([System.IO.File]::ReadAllText($cargoPath) -replace '(?m)^version\s*=\s*"[^"]+"', "version = ""$newVer"""), $utf8)
    [System.IO.File]::WriteAllText($aboutPath, ([System.IO.File]::ReadAllText($aboutPath) -replace 'Murup v\d+\.\d+\.\d+', "Murup v$newVer"), $utf8)
    Invoke-Cargo @("check", "--quiet"); if ($LASTEXITCODE -ne 0) { throw "Cargo.lock sync failed." }
    Write-Host "Version bumped: $cur -> $newVer" -ForegroundColor Green
}

function Invoke-Clean {
    Stop-ActiveProcesses; $bytes = 0
    foreach ($p in @((Join-Path $ProjectRoot "target"), $ReleaseDir)) {
        if (Test-Path $p) {
            $s = (Get-ChildItem $p -Recurse -File -Force -ErrorAction SilentlyContinue | Measure-Object -Property Length -Sum).Sum
            if ($s) { $bytes += $s }; Remove-Item -Path $p -Recurse -Force -ErrorAction SilentlyContinue
        }
    }
    Write-Host "Cleaned target/ and $OutputDir/ (reclaimed $([math]::Round($bytes / 1MB, 2)) MB)." -ForegroundColor Green
}

function Show-InteractiveMenu {
    $ver = Get-AppVersion; $arch = Get-NativeArch
    Write-Host "`nDevelopment:" -ForegroundColor DarkCyan
    Write-Host "  [1] Dev Run (cargo run -- --ui) [Default]"
    Write-Host "  [2] Live Watch (Auto-rebuild & relaunch on src/ & ui/ save)"
    Write-Host "  [3] Run Verification Checks (Tests + Clippy + Governance Audit)"
    Write-Host "  [4] Build Fast Native ($arch) -> $OutputDir/murup-v$ver-$arch-fast.exe"
    Write-Host "  [5] Build & Launch Fast Native ($arch) Immediately"
    Write-Host "`nSmallest Releases:" -ForegroundColor DarkCyan
    Write-Host "  [6] Windows x64 Release -> $OutputDir/murup-v$ver-x64.exe"
    Write-Host "  [7] Windows ARM64 Release -> $OutputDir/murup-v$ver-arm64.exe"
    Write-Host "  [8] Build BOTH Windows x64 + ARM64 Releases + SHA256SUMS.txt"
    Write-Host "`nUtilities:" -ForegroundColor DarkCyan
    Write-Host "  [9]  Bump Version (Current: v$ver)"
    Write-Host "  [10] Clean Build Caches (target/ & $OutputDir/)"
    Write-Host "  [Q]  Exit" -ForegroundColor Gray
    $c = (Read-Host "`nSelect [1-10, Q] (Default: 1)").Trim(); return $(if ($c) { $c } else { "1" })
}

function Invoke-Pipeline([hashtable]$o) {
    if ($o.Clean) { Invoke-Clean; return }
    if ($o.Check) { Invoke-CheckMode; return }
    if ($o.TargetVersion -or $o.Patch -or $o.Minor -or $o.Major) { Invoke-VersionBump $o.TargetVersion ([bool]$o.Patch) ([bool]$o.Minor) ([bool]$o.Major); return }
    if ($o.Dev) { Invoke-DevMode; return }
    if ($o.Live) { Invoke-LiveWatch; return }
    $ver = Get-AppVersion; $arch = Get-NativeArch; $bin = $null
    if ($o.BuildAll -or $o.All) {
        [void](Invoke-CompileTarget "x86_64-pc-windows-msvc" "Windows x64" "murup-v$ver-x64.exe" "release")
        [void](Invoke-CompileTarget "aarch64-pc-windows-msvc" "Windows ARM64" "murup-v$ver-arm64.exe" "release")
        Write-Checksums $ver; return
    }
    elseif ($o.BuildArm64) { $bin = Invoke-CompileTarget "aarch64-pc-windows-msvc" "Windows ARM64" "murup-v$ver-arm64.exe" "release"; Write-Checksums $ver }
    elseif ($o.BuildX64)   { $bin = Invoke-CompileTarget "x86_64-pc-windows-msvc" "Windows x64" "murup-v$ver-x64.exe" "release"; Write-Checksums $ver }
    elseif ($o.Build) {
        $triple = if ($arch -eq "arm64") { "aarch64-pc-windows-msvc" } else { "x86_64-pc-windows-msvc" }
        $bin = Invoke-CompileTarget $triple "Fast $arch" "murup-v$ver-$arch-fast.exe" "fast"
    }
    if ($bin -and $o.Run) { Write-Host "Launching: $bin" -ForegroundColor Cyan; Start-Process -FilePath $bin -ArgumentList "--ui" }
}

try {
    if ($Help) { Show-HelpGuide; Invoke-Exit 0 }
    foreach ($cmd in "cargo", "rustup") { if (-not (Get-Command $cmd -ErrorAction SilentlyContinue)) { throw "$cmd is not installed or not in PATH." } }
    Write-Host "=== Murup - Unified Build Pipeline ===" -ForegroundColor Cyan
    if ($NoSccache) {
        $env:RUSTC_WRAPPER = ""
        Write-Host "[Build] sccache disabled (-NoSccache); using --config build.rustc-wrapper=`"`"." -ForegroundColor DarkYellow
    }
    $actionKeys = @($PSBoundParameters.Keys | Where-Object { $_ -notin @("NoPause", "NoSccache") })
    $isInteractive = ($actionKeys.Count -eq 0)
    if ($isInteractive) {
        while ($true) {
            $sel = Show-InteractiveMenu; $o = @{}
            switch ($sel) {
                "1" { $o.Dev = $true }; "2" { $o.Live = $true }; "3" { $o.Check = $true }
                "4" { $o.Build = $true }; "5" { $o.Build = $true; $o.Run = $true }
                "6" { $o.BuildX64 = $true }; "7" { $o.BuildArm64 = $true }; "8" { $o.BuildAll = $true }
                "9" {
                    $b = (Read-Host "Bump: [1] Patch [2] Minor [3] Major [4] Custom (Default: 1)").Trim()
                    if ($b -eq "2") { $o.Minor = $true } elseif ($b -eq "3") { $o.Major = $true }
                    elseif ($b -eq "4") { $v = (Read-Host "Target SemVer (e.g. 0.2.0)").Trim(); if ($v) { $o.TargetVersion = $v } else { $o.Patch = $true } }
                    else { $o.Patch = $true }
                }
                "10" { $o.Clean = $true }
                { $_ -in "q", "Q" } { Invoke-Exit 0 }
                default { Write-Host "Invalid option '$_'." -ForegroundColor Red; continue }
            }
            Invoke-Pipeline $o
            $ans = (Read-Host "`nPress Enter for menu (or 'q' to exit)").Trim(); if ($ans -in "q", "Q") { Invoke-Exit 0 }
        }
    } else {
        Invoke-Pipeline @{ Dev=$Dev; Live=$Live; Check=$Check; Build=$Build; BuildX64=$BuildX64; BuildArm64=$BuildArm64; BuildAll=$BuildAll; All=$All; Run=$Run; Patch=$Patch; Minor=$Minor; Major=$Major; TargetVersion=$TargetVersion; Clean=$Clean }
        Invoke-Exit 0
    }
} catch { Write-Host "`n[BUILD ERROR] $_" -ForegroundColor Red; Invoke-Exit 1 }
