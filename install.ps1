$ErrorActionPreference = "Stop"

$Repo = "AndroZa0812/FoileShtik"
$Version = if ($env:VERSION) { $env:VERSION } else { "latest" }
$InstallDir = if ($env:INSTALL_DIR) { $env:INSTALL_DIR } else { Join-Path $env:LOCALAPPDATA "Programs\foileshtik" }
$Asset = "foileshtik-windows-x86_64.zip"

if ($Version -eq "latest") {
    $Url = "https://github.com/$Repo/releases/latest/download/$Asset"
    $SumsUrl = "https://github.com/$Repo/releases/latest/download/checksums.txt"
} else {
    $Url = "https://github.com/$Repo/releases/download/$Version/$Asset"
    $SumsUrl = "https://github.com/$Repo/releases/download/$Version/checksums.txt"
}

$TmpDir = Join-Path ([System.IO.Path]::GetTempPath()) ("foileshtik-" + [System.Guid]::NewGuid().ToString("N"))
New-Item -ItemType Directory -Force -Path $TmpDir | Out-Null

try {
    $ZipPath = Join-Path $TmpDir $Asset
    Write-Host "Downloading $Asset ($Version)..."
    Invoke-WebRequest -Uri $Url -OutFile $ZipPath

    try {
        $SumsPath = Join-Path $TmpDir "checksums.txt"
        Invoke-WebRequest -Uri $SumsUrl -OutFile $SumsPath
        $ExpectedLine = (Get-Content $SumsPath | Select-String -Pattern "\s$([regex]::Escape($Asset))$").Line
        if ($ExpectedLine) {
            $Expected = ($ExpectedLine -split "\s+")[0].ToLower()
            $Actual = (Get-FileHash -Path $ZipPath -Algorithm SHA256).Hash.ToLower()
            if ($Actual -ne $Expected) {
                throw "Checksum mismatch for $Asset!"
            }
        }
    } catch {
        if ($_.Exception.Message -like "*Checksum mismatch*") { throw }
    }

    New-Item -ItemType Directory -Force -Path $InstallDir | Out-Null
    Expand-Archive -Path $ZipPath -DestinationPath $InstallDir -Force
    Write-Host "Installed foileshtik.exe to $InstallDir\foileshtik.exe"

    $UserPath = [Environment]::GetEnvironmentVariable("Path", "User")
    if ($UserPath -notlike "*$InstallDir*") {
        Write-Host "Add $InstallDir to your PATH, then run: foileshtik init --global"
    } else {
        Write-Host "Run 'foileshtik init --global' to set up your gate, verifier, and API keys."
    }
} finally {
    Remove-Item -Recurse -Force $TmpDir -ErrorAction SilentlyContinue
}
