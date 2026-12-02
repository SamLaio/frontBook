$ErrorActionPreference = 'Stop'
$root = Split-Path $PSScriptRoot -Parent
$destination = Join-Path $root 'tools/epubcheck-5.4.0'
if (Test-Path -LiteralPath (Join-Path $destination 'epubcheck.jar')) { Write-Output 'EPUBCheck 已存在。'; exit 0 }
$staging = Join-Path $root ('test-results/epubcheck-setup-' + [guid]::NewGuid().ToString('N'))
New-Item -ItemType Directory -Force -Path $staging | Out-Null
$archive = Join-Path $staging 'epubcheck-5.4.0.zip'
Invoke-WebRequest -Uri 'https://github.com/w3c/epubcheck/releases/download/v5.4.0/epubcheck-5.4.0.zip' -OutFile $archive
$expected = '33350c61038e71dfb3d45a76aed04bf5481e6d5500cb780f6e98db8bbd15a28c'
if ((Get-FileHash -LiteralPath $archive -Algorithm SHA256).Hash.ToLowerInvariant() -ne $expected) { throw 'EPUBCheck SHA256 不符，停止安裝。' }
Expand-Archive -LiteralPath $archive -DestinationPath $staging
$source = [IO.Path]::GetFullPath((Join-Path $staging 'epubcheck-5.4.0'))
$workspace = [IO.Path]::GetFullPath($root).TrimEnd([char]92) + [IO.Path]::DirectorySeparatorChar
if (-not $source.StartsWith($workspace, [StringComparison]::OrdinalIgnoreCase) -or -not ([IO.Path]::GetFullPath($destination)).StartsWith($workspace, [StringComparison]::OrdinalIgnoreCase)) { throw '工具路徑超出專案。' }
if (Test-Path -LiteralPath $destination) { throw '工具目錄已存在但不完整，請先檢查。' }
Move-Item -LiteralPath $source -Destination $destination
Write-Output '已下載並核對 EPUBCheck 5.4.0，僅供開發測試使用。'
