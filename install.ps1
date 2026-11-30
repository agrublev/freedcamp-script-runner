# fsr installer for Windows.
#   irm https://fscr.one/install.ps1 | iex
# The same file is attached to every GitHub Release:
#   irm https://github.com/agrublev/freedcamp-script-runner/releases/latest/download/install.ps1 | iex
# Options (env):
#   $env:FSR_VERSION = "v7.7.4"     install that release (default: latest)
#   $env:FSR_INSTALL_DIR = "C:\bin"  install there (default: %LOCALAPPDATA%\Programs\fsr)
#   $env:FSR_SKIP_VERIFY = "1"      install even when the checksum can't be downloaded
#                                   (a checksum that does not match always stops)
$ErrorActionPreference = "Stop"
$repo = "agrublev/freedcamp-script-runner"
$version = if ($env:FSR_VERSION) { $env:FSR_VERSION } else { "latest" }
$dir = if ($env:FSR_INSTALL_DIR) { $env:FSR_INSTALL_DIR } else { Join-Path $env:LOCALAPPDATA "Programs\fsr" }
# Pick the build for this CPU: native ARM64 (Surface, Snapdragon laptops) or x64.
$arch = if ($env:PROCESSOR_ARCHITECTURE -eq "ARM64") { "arm64" } else { "x64" }
$name = "fsr-windows-$arch"
$base = if ($env:FSR_BASE_URL) { $env:FSR_BASE_URL }
        elseif ($version -eq "latest") { "https://github.com/$repo/releases/latest/download" }
        else { "https://github.com/$repo/releases/download/$version" }

$tmp = Join-Path ([IO.Path]::GetTempPath()) ("fsr-" + [guid]::NewGuid())
New-Item -ItemType Directory $tmp | Out-Null
try {
  Write-Host "Downloading $name ($version)..."
  $zip = Join-Path $tmp "$name.zip"
  Invoke-WebRequest "$base/$name.zip" -OutFile $zip -UseBasicParsing
  # Download the checksum inside try/catch (a missing file must not look like
  # a mismatch), then compare outside it so a mismatch always stops.
  # Saved to a file: GitHub serves .sha256 as octet-stream, so .Content would be
  # a byte[] on Windows PowerShell 5.1 and never match.
  $sumFile = Join-Path $tmp "$name.zip.sha256"
  $haveSum = $false
  # Plain catch: pwsh 7 throws HttpResponseException on a 404 (not WebException).
  try {
    Invoke-WebRequest "$base/$name.zip.sha256" -OutFile $sumFile -UseBasicParsing
    $haveSum = (Test-Path $sumFile) -and ((Get-Item $sumFile).Length -gt 0)
  } catch { $haveSum = $false }
  if ($haveSum) {
    $want = ((Get-Content $sumFile -Raw).Trim() -split '\s+')[0].ToLower()
    $got = (Get-FileHash $zip -Algorithm SHA256).Hash.ToLower()
    if ($want -ne $got) {
      throw "checksum mismatch (expected $want, got $got): the download is damaged or was changed, nothing was installed"
    }
    Write-Host "Checksum OK."
  } elseif ($env:FSR_SKIP_VERIFY -eq "1") {
    Write-Warning "no checksum for $name.zip, installing without the check (FSR_SKIP_VERIFY=1)"
  } else {
    throw "could not download the checksum ($base/$name.zip.sha256), so the download can't be checked. Nothing was installed. Try again, or set `$env:FSR_SKIP_VERIFY = '1' to install without the check."
  }
  Expand-Archive $zip -DestinationPath $tmp -Force
  New-Item -ItemType Directory -Force $dir | Out-Null
  Copy-Item (Join-Path $tmp "fsr.exe") (Join-Path $dir "fsr.exe") -Force
} finally { Remove-Item $tmp -Recurse -Force -ErrorAction SilentlyContinue }

$userPath = [Environment]::GetEnvironmentVariable("Path", "User")
$parts = @($userPath -split ";" | Where-Object { $_ })
if ($parts -notcontains $dir) {
  # Join only non-empty parts: an empty user PATH must not become ";C:\...".
  [Environment]::SetEnvironmentVariable("Path", (($parts + $dir) -join ";"), "User")
  $env:Path = (@($env:Path -split ";" | Where-Object { $_ }) + $dir) -join ";"
  Write-Host "Added $dir to your PATH (open a new terminal to pick it up)."
}
$exe = Join-Path $dir "fsr.exe"
Write-Host "Installed: $(& $exe --version) -> $exe" -ForegroundColor Green
# An older fsr earlier on PATH (npm's fscr, a cargo build) would still be the one that runs.
$first = Get-Command fsr -ErrorAction SilentlyContinue | Select-Object -First 1
if ($first -and ($first.Source -ne $exe)) {
  Write-Warning "another fsr comes first on your PATH: $($first.Source). Remove it (for the old npm package: npm uninstall -g fscr), or move $dir earlier in PATH."
} else {
  Write-Host "Run 'fsr init' in a project to create fscripts.md."
}
if (-not (Get-Command node -ErrorAction SilentlyContinue)) { Write-Host "note: JavaScript task blocks and plugins need Node.js (22+ for plugins); everything else works without it" }
