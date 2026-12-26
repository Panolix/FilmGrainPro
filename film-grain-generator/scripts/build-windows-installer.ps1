# Build the unified per-user Windows Inno Setup installer (with offline WebView2).
#
#   powershell -ExecutionPolicy Bypass -File scripts/build-windows-installer.ps1
#   powershell -ExecutionPolicy Bypass -File scripts/build-windows-installer.ps1 -SkipBuild

param(
    [string]$Version = "",
    [string]$OutDir = "release-assets",
    [string]$WebView2Installer = "",
    [switch]$SkipBuild
)

$ErrorActionPreference = "Stop"
$root = Split-Path $PSScriptRoot -Parent
Push-Location $root
try {
    $tauriDir = Join-Path $root "src-tauri"
    $tauriConf = Get-Content (Join-Path $tauriDir "tauri.conf.json") -Raw | ConvertFrom-Json
    $appName = "FilmGrainPro"
    $sourceExe = "filmgrainpro.exe"
    $targetExe = "FilmGrainPro.exe"
    $confVersion = "$($tauriConf.version)".Trim()
    if (-not $confVersion) { throw "Could not read version from src-tauri/tauri.conf.json" }
    if (-not $Version) {
        $Version = $confVersion
    } elseif ($Version -ne $confVersion) {
        throw "Version '$Version' does not match tauri.conf.json '$confVersion'"
    }

    if (-not $SkipBuild) {
        npx tauri build --no-bundle
        if ($LASTEXITCODE -ne 0) { throw "tauri build --no-bundle failed" }
    }

    $exePath = Join-Path $tauriDir "target\release\$sourceExe"
    if (-not (Test-Path -LiteralPath $exePath)) {
        throw "Compiled executable missing: $exePath"
    }

    $stageParent = Join-Path $root "dist"
    $stage = Join-Path $stageParent "$appName-$Version-windows-x64"
    if (Test-Path -LiteralPath $stage) { Remove-Item -Recurse -Force -LiteralPath $stage }
    New-Item -ItemType Directory -Force -Path $stage | Out-Null

    Copy-Item -LiteralPath $exePath -Destination (Join-Path $stage $targetExe)
    Copy-Item -LiteralPath (Join-Path $root "..\LICENSE") -Destination (Join-Path $stage "LICENSE")

    if ($tauriConf.bundle.resources) {
        foreach ($prop in $tauriConf.bundle.resources.PSObject.Properties) {
            $srcRel = $prop.Name
            $dstRel = $prop.Value
            $srcFull = [System.IO.Path]::GetFullPath((Join-Path $tauriDir $srcRel))
            $dstFull = [System.IO.Path]::GetFullPath((Join-Path $stage $dstRel))
            if (-not (Test-Path -LiteralPath $srcFull)) {
                throw "Missing bundled resource: $srcFull (from $srcRel)"
            }
            if ((Get-Item -LiteralPath $srcFull).PSIsContainer) {
                New-Item -ItemType Directory -Force -Path $dstFull | Out-Null
                Copy-Item -Path (Join-Path $srcFull "*") -Destination $dstFull -Recurse -Force
            } else {
                $dstDir = Split-Path -Parent $dstFull
                if ($dstDir) { New-Item -ItemType Directory -Force -Path $dstDir | Out-Null }
                Copy-Item -LiteralPath $srcFull -Destination $dstFull -Force
            }
        }
    }

    if (-not $WebView2Installer) {
        $cacheDir = Join-Path $stageParent ".cache\windows"
        New-Item -ItemType Directory -Force -Path $cacheDir | Out-Null
        $WebView2Installer = Join-Path $cacheDir "MicrosoftEdgeWebView2RuntimeInstallerX64.exe"
        if (-not (Test-Path -LiteralPath $WebView2Installer)) {
            Write-Host "Downloading Microsoft WebView2 offline x64 installer..."
            $part = "$WebView2Installer.part"
            Invoke-WebRequest -Uri "https://go.microsoft.com/fwlink/?linkid=2124701" -OutFile $part -UseBasicParsing
            Move-Item -Force -LiteralPath $part -Destination $WebView2Installer
        }
    }
    $WebView2Installer = (Resolve-Path -LiteralPath $WebView2Installer).Path
    $sig = Get-AuthenticodeSignature -LiteralPath $WebView2Installer
    if ($sig.Status -ne "Valid" -or $sig.SignerCertificate.Subject -notmatch "Microsoft Corporation") {
        throw "WebView2 offline installer Authenticode verification failed: $($sig.Status)"
    }

    $iscc = $null
    $cmd = Get-Command iscc -ErrorAction SilentlyContinue
    if ($cmd) {
        $iscc = $cmd.Source
    } else {
        foreach ($candidate in @(
            "$env:ProgramFiles\Inno Setup 7\ISCC.exe",
            "${env:ProgramFiles(x86)}\Inno Setup 7\ISCC.exe",
            "$env:LOCALAPPDATA\Programs\Inno Setup 7\ISCC.exe",
            "${env:ProgramFiles(x86)}\Inno Setup 6\ISCC.exe",
            "$env:ProgramFiles\Inno Setup 6\ISCC.exe",
            "$env:LOCALAPPDATA\Programs\Inno Setup 6\ISCC.exe"
        )) {
            if ($candidate -and (Test-Path -LiteralPath $candidate)) {
                $iscc = $candidate
                break
            }
        }
    }
    if (-not $iscc) {
        throw "Inno Setup 6 (ISCC.exe) not found."
    }

    $outPath = [System.IO.Path]::GetFullPath((Join-Path $root $OutDir))
    New-Item -ItemType Directory -Force -Path $outPath | Out-Null
    & $iscc `
        "/DAppVersion=$Version" `
        "/DStageDir=$stage" `
        "/DOutputDir=$outPath" `
        "/DWebView2Installer=$WebView2Installer" `
        (Join-Path $root "installer\windows\$appName.iss")
    if ($LASTEXITCODE -ne 0) { throw "Inno Setup compilation failed" }

    $setupName = "$appName-$Version-windows-x64-setup.exe"
    $setup = Join-Path $outPath $setupName
    $hash = (Get-FileHash -Algorithm SHA256 -LiteralPath $setup).Hash.ToLowerInvariant()
    $checksumPath = Join-Path $outPath "SHA256SUMS.txt"
    "$hash  $setupName" | Set-Content -Path $checksumPath -Encoding ascii
    Write-Host "Built installer: $setup"
    Write-Host "SHA-256: $hash"
} finally {
    Pop-Location
}
