# nami 配布パッケージ作成スクリプト
# 使い方: .\dist.ps1 [-Version "0.1.0"]
param(
    [string]$Version = "0.1.0"
)

$ErrorActionPreference = "Stop"
$PackageName = "nami-v$Version-windows-x64"
$DistDir = "dist\$PackageName"

Write-Host "==> cargo build --release" -ForegroundColor Cyan
cargo build --release
if ($LASTEXITCODE -ne 0) { exit 1 }

Write-Host "==> パッケージディレクトリを作成: $DistDir" -ForegroundColor Cyan
if (Test-Path "dist") { Remove-Item "dist" -Recurse -Force }
New-Item -ItemType Directory -Path $DistDir | Out-Null

Write-Host "==> ファイルをコピー" -ForegroundColor Cyan
Copy-Item "target\release\nami.exe" "$DistDir\nami.exe"
Copy-Item "LICENSE"                 "$DistDir\LICENSE"
Copy-Item "README.md"               "$DistDir\README.md"
Copy-Item "README.ja.md"            "$DistDir\README.ja.md"
Copy-Item "CHANGELOG.md"            "$DistDir\CHANGELOG.md"

Write-Host "==> zip 圧縮" -ForegroundColor Cyan
$ZipPath = "dist\$PackageName.zip"
Compress-Archive -Path $DistDir -DestinationPath $ZipPath -Force

$SizeKB = [math]::Round((Get-Item $ZipPath).Length / 1KB)
Write-Host "==> 完了: $ZipPath ($SizeKB KB)" -ForegroundColor Green
