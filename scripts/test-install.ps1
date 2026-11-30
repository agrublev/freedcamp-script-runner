# Checks install.ps1 against a local "release" (CI, Windows): a matching
# checksum installs, a wrong or missing one stops.
#   pwsh scripts/test-install.ps1 -Exe target/debug/fsr.exe
param([Parameter(Mandatory)][string]$Exe)
$ErrorActionPreference = "Stop"
$root = Split-Path -Parent $PSScriptRoot
$arch = if ($env:PROCESSOR_ARCHITECTURE -eq "ARM64") { "arm64" } else { "x64" }
$name = "fsr-windows-$arch"
$work = Join-Path ([IO.Path]::GetTempPath()) ("fsr-install-test-" + [guid]::NewGuid())
$rel = Join-Path $work "release"
New-Item -ItemType Directory -Force $rel | Out-Null
Copy-Item $Exe (Join-Path $rel "fsr.exe")
Compress-Archive -Path (Join-Path $rel "fsr.exe") -DestinationPath (Join-Path $rel "$name.zip")
Remove-Item (Join-Path $rel "fsr.exe")
$sum = Join-Path $rel "$name.zip.sha256"
$good = (Get-FileHash (Join-Path $rel "$name.zip") -Algorithm SHA256).Hash.ToLower()

$port = 8765
$server = Start-Process python -ArgumentList "-m", "http.server", "$port", "--directory", $rel -PassThru -WindowStyle Hidden
Start-Sleep -Seconds 2
$env:FSR_BASE_URL = "http://127.0.0.1:$port"
$failures = 0

function Run-Install([string]$case, [bool]$shouldInstall) {
  $dir = Join-Path $work ("bin-" + $case)
  $env:FSR_INSTALL_DIR = $dir
  # A child process: install.ps1 changes PATH and may throw.
  $out = & pwsh -NoProfile -File (Join-Path $root "install.ps1") 2>&1 | Out-String
  $installed = Test-Path (Join-Path $dir "fsr.exe")
  if ($installed -ne $shouldInstall) {
    Write-Host "FAIL [$case] installed=$installed, expected $shouldInstall`n$out" -ForegroundColor Red
    $script:failures++
  } else {
    Write-Host "ok   [$case] installed=$installed" -ForegroundColor Green
  }
  return $out
}

try {
  "$good  $name.zip" | Out-File -Encoding ascii $sum
  $null = Run-Install "good-checksum" $true

  ("0" * 64) + "  $name.zip" | Out-File -Encoding ascii $sum
  $out = Run-Install "wrong-checksum" $false
  if ($out -notmatch "checksum mismatch") { Write-Host "FAIL [wrong-checksum] no mismatch message`n$out" -ForegroundColor Red; $failures++ }

  $env:FSR_SKIP_VERIFY = "1"
  $null = Run-Install "wrong-checksum-skip-verify" $false
  Remove-Item Env:FSR_SKIP_VERIFY

  Remove-Item $sum
  $out = Run-Install "missing-checksum" $false
  if ($out -notmatch "could not download the checksum") { Write-Host "FAIL [missing-checksum] wrong message`n$out" -ForegroundColor Red; $failures++ }

  $env:FSR_SKIP_VERIFY = "1"
  $null = Run-Install "missing-checksum-skip-verify" $true
  Remove-Item Env:FSR_SKIP_VERIFY
} finally {
  Stop-Process -Id $server.Id -Force -ErrorAction SilentlyContinue
  # install.ps1 adds each test folder to the user PATH; take them out again.
  $userPath = [Environment]::GetEnvironmentVariable("Path", "User")
  $kept = @($userPath -split ";" | Where-Object { $_ -and (-not $_.StartsWith($work)) })
  [Environment]::SetEnvironmentVariable("Path", ($kept -join ";"), "User")
  Remove-Item $work -Recurse -Force -ErrorAction SilentlyContinue
}
if ($failures -gt 0) { Write-Error "$failures installer check(s) failed"; exit 1 }
Write-Host "install.ps1: all checks passed"
