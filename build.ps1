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
function Stop-ActiveProcesses {
    foreach ($p in @(Get-Process -Name "murup" -ErrorAction SilentlyContinue)) {
        try {
            Stop-Process -Id $p.Id -Force -ErrorAction SilentlyContinue
            [void]$p.WaitForExit(3000)
        } catch {} finally { $p.Dispose() }
    }
    if (@(Get-Process -Name "murup" -ErrorAction SilentlyContinue).Count -gt 0) {
        throw "Cannot stop running murup.exe (may be elevated as Administrator); close it from the tray first."
    }
}

function Start-MurupDebug([string]$exe) {
    Start-Process -FilePath $exe -ArgumentList "--ui" -NoNewWindow -PassThru
}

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
    Write-Host @"
Murup Unified Build Script
Usage:
  .\build.ps1                            Interactive menu
  -Dev                                   Run debug UI ([R] rebuild / [Q] exit)
  -Live                                  Auto-rebuild watcher on src/ & ui/
  -Check                                 Tests, clippy & 250-line/unwrap audit
  -Build [-Run]                          Fast native build (outputs *-fast.exe)
  -BuildX64 / -BuildArm64 [-Run]         Smallest release EXE + SHA256SUMS.txt
  -BuildAll / -All [-Run]                Both x64 + ARM64 releases + SHA256SUMS.txt
  -Patch | -Minor | -Major               Bump version (chainable with check/build)
  -TargetVersion X.Y.Z                   Set exact SemVer (chainable with check/build)
  -OutputDir <dir>                       Output directory (default: release)
  -Clean                                 Purge target/ and output directory
  -NoSccache                             Disable sccache rustc-wrapper
  -NoPause                               Skip exit prompt
  -Help                                  Show this help message
"@ -ForegroundColor Cyan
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
    Stop-ActiveProcesses; Write-Host "Building Murup (Dev Mode --ui)..." -ForegroundColor Cyan
    Invoke-Cargo @("build"); if ($LASTEXITCODE -ne 0) { throw "Initial cargo build failed." }
    $exe = Join-Path $ProjectRoot "target\debug\murup.exe"; $proc = $null
    try {
        $proc = Start-MurupDebug $exe
        Write-Host "[Dev] Murup running (PID $($proc.Id)). [R] Rebuild & Relaunch | [Q] / [Ctrl+C] Stop & Exit" -ForegroundColor Green
        $waitingForRetry = $false
        while ($true) {
            Start-Sleep -Milliseconds 150
            if (-not [Console]::IsInputRedirected -and [Console]::KeyAvailable) {
                $key = [Console]::ReadKey($true).Key
                if ($key -eq [ConsoleKey]::R) {
                    $waitingForRetry = $false
                    Write-Host "`n[Dev] Rebuilding..." -ForegroundColor Yellow
                    if ($proc) { $proc.Dispose(); $proc = $null }
                    Stop-ActiveProcesses; Invoke-Cargo @("build")
                    while (-not [Console]::IsInputRedirected -and [Console]::KeyAvailable) { [void][Console]::ReadKey($true) }
                    if ($LASTEXITCODE -eq 0) {
                        $proc = Start-MurupDebug $exe
                        Write-Host "[Dev] Murup running (PID $($proc.Id)). [R] Rebuild & Relaunch | [Q] / [Ctrl+C] Stop & Exit" -ForegroundColor Green
                    } else {
                        $waitingForRetry = $true
                        Write-Host "[Dev] Build failed; press [R] to retry or [Q] to exit." -ForegroundColor Red
                    }
                } elseif ($key -eq [ConsoleKey]::Q -or $key -eq [ConsoleKey]::Escape) {
                    break
                }
            } elseif (-not $waitingForRetry -and $proc -and $proc.HasExited) {
                Write-Host "[Dev] Murup exited (code $($proc.ExitCode))." -ForegroundColor Cyan
                break
            }
        }
    } finally {
        if ($proc) { $proc.Dispose() }
        Stop-ActiveProcesses
    }
}

function Clear-LiveWatchEvents {
    Get-EventSubscriber -ErrorAction SilentlyContinue | Where-Object { $_.SourceIdentifier -like "MurupLive_*" } | Unregister-Event -ErrorAction SilentlyContinue
    Get-Event -ErrorAction SilentlyContinue | Where-Object { $_.SourceIdentifier -like "MurupLive_*" } | ForEach-Object {
        Remove-Event -EventIdentifier $_.EventIdentifier -ErrorAction SilentlyContinue
    }
}

function Invoke-LiveWatch {
    Stop-ActiveProcesses; Write-Host "Initial debug build..." -ForegroundColor Cyan
    Invoke-Cargo @("build"); if ($LASTEXITCODE -ne 0) { throw "Initial cargo build failed." }
    $exe = Join-Path $ProjectRoot "target\debug\murup.exe"
    $specs = @(
        @{ Name = "src";   Path = (Join-Path $ProjectRoot "src"); Filter = "*.rs";       Recursive = $true }
        @{ Name = "ui";    Path = (Join-Path $ProjectRoot "ui");  Filter = "*.slint";    Recursive = $true }
        @{ Name = "build"; Path = $ProjectRoot;                   Filter = "build.rs";   Recursive = $false }
        @{ Name = "cargo"; Path = $ProjectRoot;                   Filter = "Cargo.toml"; Recursive = $false }
    )
    $watchers = @(); $proc = $null
    try {
        Clear-LiveWatchEvents
        $proc = Start-MurupDebug $exe
        foreach ($spec in $specs) {
            $w = New-Object System.IO.FileSystemWatcher $spec.Path, $spec.Filter
            $w.IncludeSubdirectories = $spec.Recursive
            $w.NotifyFilter = [System.IO.NotifyFilters]'FileName, LastWrite, Size'
            foreach ($evName in @("Changed", "Created", "Renamed", "Deleted")) {
                [void](Register-ObjectEvent -InputObject $w -EventName $evName -SourceIdentifier "MurupLive_$($spec.Name)_$evName")
            }
            $w.EnableRaisingEvents = $true
            $watchers += $w
        }
        $dirty = $false; $lastEv = [DateTime]::MinValue
        Write-Host "[Live] Watching src\, ui\, build.rs, Cargo.toml (PID $($proc.Id)). [Q] / [Ctrl+C] Stop & Exit" -ForegroundColor Green
        while ($true) {
            Start-Sleep -Milliseconds 200
            if (-not [Console]::IsInputRedirected -and [Console]::KeyAvailable) {
                $k = [Console]::ReadKey($true).Key
                if ($k -eq [ConsoleKey]::Q -or $k -eq [ConsoleKey]::Escape) { break }
            }
            $events = @(Get-Event -ErrorAction SilentlyContinue | Where-Object { $_.SourceIdentifier -like "MurupLive_*" })
            if ($events.Count -gt 0) {
                $dirty = $true; $lastEv = Get-Date
                foreach ($ev in $events) { Remove-Event -EventIdentifier $ev.EventIdentifier -ErrorAction SilentlyContinue }
            }
            if ($dirty -and (((Get-Date) - $lastEv).TotalMilliseconds -ge 400)) {
                $dirty = $false; Write-Host "`n[Live] Change detected -> rebuilding..." -ForegroundColor Yellow
                if ($proc) { $proc.Dispose(); $proc = $null }
                Stop-ActiveProcesses; Invoke-Cargo @("build")
                if ($LASTEXITCODE -eq 0) {
                    $proc = Start-MurupDebug $exe
                    Write-Host "[Live] Relaunched (PID $($proc.Id))." -ForegroundColor Green
                } else {
                    Write-Host "[Live] Build failed; waiting for next save..." -ForegroundColor Red
                }
            }
        }
    } finally {
        foreach ($w in $watchers) { $w.EnableRaisingEvents = $false }
        Clear-LiveWatchEvents
        foreach ($w in $watchers) { $w.Dispose() }
        if ($proc) { $proc.Dispose() }
        Stop-ActiveProcesses
    }
}

function Test-Arm64MsvcTools {
    if ($env:VCToolsInstallDir -and (Test-Path (Join-Path $env:VCToolsInstallDir "lib\arm64"))) { return $true }
    $roots = @($env:ProgramFiles, ${env:ProgramFiles(x86)}) | Where-Object { $_ }
    foreach ($root in $roots) {
        if (Test-Path (Join-Path $root "Microsoft Visual Studio\*\*\VC\Tools\MSVC\*\lib\arm64")) { return $true }
    }
    $vswhere = if (${env:ProgramFiles(x86)}) { Join-Path ${env:ProgramFiles(x86)} "Microsoft Visual Studio\Installer\vswhere.exe" } else { $null }
    if ($vswhere -and (Test-Path $vswhere)) {
        $installPaths = @(& $vswhere -all -products * -property installationPath 2>$null)
        if ($LASTEXITCODE -eq 0) {
            foreach ($p in $installPaths) {
                if ($p -and (Test-Path (Join-Path $p "VC\Tools\MSVC\*\lib\arm64"))) { return $true }
            }
        }
    }
    return $false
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
            if ($triple -eq "aarch64-pc-windows-msvc" -and -not (Test-Arm64MsvcTools)) {
                Write-Host "[HINT] ARM64 cross-compile requires Visual Studio 'MSVC v143 - VS 2022 C++ ARM64 build tools'." -ForegroundColor Yellow
            }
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
    $pattern = "^murup-v$([regex]::Escape($ver))-(x64|arm64)\.exe$"
    $files = @(Get-ChildItem -Path $ReleaseDir -File -ErrorAction SilentlyContinue | Where-Object { $_.Name -match $pattern } | Sort-Object Name)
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
    $cargoPath = Join-Path $ProjectRoot "Cargo.toml"
    $cargoText = [System.IO.File]::ReadAllText($cargoPath)
    $cargoRegex = [regex]'(?m)^version\s*=\s*"[^"]+"'
    if (-not $cargoRegex.IsMatch($cargoText)) { throw "Could not find package version in Cargo.toml." }
    [System.IO.File]::WriteAllText($cargoPath, $cargoRegex.Replace($cargoText, "version = ""$newVer""", 1), $utf8)
    $readmePath = Join-Path $ProjectRoot "README.md"
    if (Test-Path $readmePath) {
        $readmeText = [System.IO.File]::ReadAllText($readmePath)
        $readmeUpdated = $readmeText -replace 'Version-v\d+\.\d+\.\d+', "Version-v$newVer" -replace 'alt="Version v\d+\.\d+\.\d+"', "alt=""Version v$newVer"""
        [System.IO.File]::WriteAllText($readmePath, $readmeUpdated, $utf8)
    }
    Invoke-Cargo @("update", "-p", "murup", "--offline"); if ($LASTEXITCODE -ne 0) { throw "Cargo.lock sync failed." }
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
    Write-Host "  [1] Dev Run (Debug UI + [R] Rebuild / [Q] Exit) [Default]"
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
    $hasBuildTarget = [bool]($o.Build -or $o.BuildX64 -or $o.BuildArm64 -or $o.BuildAll -or $o.All)
    if ($o.Run -and -not $hasBuildTarget) {
        throw "-Run requires a build switch (-Build, -BuildX64, -BuildArm64, or -BuildAll)."
    }
    if ($o.Clean) { Invoke-Clean; return }
    $hasAction = [bool]($o.Check -or $o.Dev -or $o.Live -or $hasBuildTarget)
    if ($o.TargetVersion -or $o.Patch -or $o.Minor -or $o.Major) {
        Invoke-VersionBump $o.TargetVersion ([bool]$o.Patch) ([bool]$o.Minor) ([bool]$o.Major)
        if (-not $hasAction) { return }
    }
    if ($o.Check) { Invoke-CheckMode; return }
    if ($o.Dev) { Invoke-DevMode; return }
    if ($o.Live) { Invoke-LiveWatch; return }
    $ver = Get-AppVersion; $arch = Get-NativeArch; $bin = $null
    if ($o.BuildAll -or $o.All) {
        $x64Bin = Invoke-CompileTarget "x86_64-pc-windows-msvc" "Windows x64" "murup-v$ver-x64.exe" "release"
        $arm64Bin = Invoke-CompileTarget "aarch64-pc-windows-msvc" "Windows ARM64" "murup-v$ver-arm64.exe" "release"
        Write-Checksums $ver
        $bin = if ($arch -eq "arm64") { $arm64Bin } else { $x64Bin }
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
    if ($Help) { Show-HelpGuide; exit 0 }
    foreach ($cmd in "cargo", "rustup") { if (-not (Get-Command $cmd -ErrorAction SilentlyContinue)) { throw "$cmd is not installed or not in PATH." } }
    Write-Host "=== Murup - Unified Build Pipeline ===" -ForegroundColor Cyan
    if ($NoSccache) {
        $env:RUSTC_WRAPPER = ""
        Write-Host "[Build] sccache disabled (-NoSccache); using --config build.rustc-wrapper=`"`"." -ForegroundColor DarkYellow
    }
    $actionKeys = @($PSBoundParameters.Keys | Where-Object { $_ -notin @("NoPause", "NoSccache", "OutputDir") })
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
