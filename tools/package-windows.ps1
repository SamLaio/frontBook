param([string]$Version = '0.1.0', [string]$DestinationRoot)
$ErrorActionPreference = 'Stop'
$root = Split-Path $PSScriptRoot -Parent
Set-Location -LiteralPath $root
$packageVersion = (Get-Content package.json -Raw -Encoding utf8 | ConvertFrom-Json).version
$tauriVersion = (Get-Content src-tauri/tauri.conf.json -Raw -Encoding utf8 | ConvertFrom-Json).version
$cargoText = Get-Content src-tauri/Cargo.toml -Raw -Encoding utf8
$cargoVersion = [regex]::Match($cargoText, '(?m)^version\s*=\s*"([^"]+)"').Groups[1].Value
if ($Version -ne $packageVersion -or $Version -ne $tauriVersion -or $Version -ne $cargoVersion) { throw '版本不一致。' }
if (-not $DestinationRoot) { $DestinationRoot = Join-Path $root "release/$Version" }
if (-not [IO.Path]::IsPathRooted($DestinationRoot)) { $DestinationRoot = Join-Path $root $DestinationRoot }
$DestinationRoot = [IO.Path]::GetFullPath($DestinationRoot)
$output = $DestinationRoot
New-Item -ItemType Directory -Force -Path $output | Out-Null
Copy-Item -LiteralPath src-tauri/target/release/frontbook.exe -Destination $output -Force
Copy-Item -LiteralPath LICENSE -Destination $output -Force
@"
frontBook $Version
Copyright (C) 2026 SamLaio
授權：GPL-3.0-or-later；完整條文見 LICENSE。
對應原始碼：https://github.com/SamLaio/frontBook/tree/v$Version
原始碼封裝：https://github.com/SamLaio/frontBook/archive/refs/tags/v$Version.zip
建置方式：原始碼內 docs/development.md。
第三方套件保留各自授權，見 third-party-licenses 與第三方授權.md。
"@ | Set-Content -Encoding utf8 (Join-Path $output 'source-info.txt')
$guide = Get-Content README.md -Raw -Encoding utf8
$guide = $guide.Replace('(docs/v1-validation.md)', '(驗證紀錄.md)').Replace('(docs/workspace-design.md)', '(工作區說明.md)').Replace('(docs/toc-and-filenames.md)', '(目錄與檔名.md)').Replace('(docs/search-and-toolbar.md)', '(工具列與搜尋.md)').Replace('(docs/format-check.md)', '(格式檢查.md)').Replace('(docs/epub-import.md)', '(EPUB匯入說明.md)').Replace('(docs/development.md)', '(開發與建置.md)')
$guide = [regex]::Replace($guide, '(?m)^\[開發與建置\].*$', '')
$guide | Set-Content -Encoding utf8 (Join-Path $output '使用說明.md')
Copy-Item -LiteralPath docs/format-check.md -Destination (Join-Path $output '格式檢查.md') -Force
Copy-Item -LiteralPath docs/v1-validation.md -Destination (Join-Path $output '驗證紀錄.md') -Force
Copy-Item -LiteralPath docs/acceptance-2026-12-02.md -Destination $output -Force
Copy-Item -LiteralPath docs/workspace-design.md -Destination (Join-Path $output '工作區說明.md') -Force
Copy-Item -LiteralPath docs/long-book-validation.md -Destination $output -Force
Copy-Item -LiteralPath docs/toc-and-filenames.md -Destination (Join-Path $output '目錄與檔名.md') -Force
Copy-Item -LiteralPath docs/search-and-toolbar.md -Destination (Join-Path $output '工具列與搜尋.md') -Force
Copy-Item -LiteralPath docs/epub-import.md -Destination (Join-Path $output 'EPUB匯入說明.md') -Force
Copy-Item -LiteralPath docs/epub-import-validation.md -Destination $output -Force
Copy-Item -LiteralPath docs/development.md -Destination (Join-Path $output '開發與建置.md') -Force
$licenseRoot = Join-Path $output 'third-party-licenses'
New-Item -ItemType Directory -Force -Path $licenseRoot | Out-Null
$notices = [Collections.Generic.List[string]]::new()
$notices.Add('# 第三方套件與授權')
$notices.Add('包含建置相依；第三方授權原文保留於各目錄。')
$metadata = cargo metadata --manifest-path src-tauri/Cargo.toml --format-version 1 --locked | ConvertFrom-Json
if ($LASTEXITCODE -ne 0) { throw '無法取得 Cargo 套件資料。' }
foreach ($package in $metadata.packages) {
    if ($package.name -eq 'frontbook') { continue }
    $notices.Add("$($package.name) $($package.version) — $($package.license) — https://crates.io/crates/$($package.name)/$($package.version)")
    $source = Split-Path $package.manifest_path -Parent
    $destination = Join-Path $licenseRoot "rust-$($package.name)-$($package.version)"
    foreach ($file in Get-ChildItem -LiteralPath $source -File | Where-Object { $_.Name -match '^(license|copying|notice)' }) {
        New-Item -ItemType Directory -Force -Path $destination | Out-Null
        Copy-Item -LiteralPath $file.FullName -Destination $destination -Force
    }
}
$packages = node tools/dependency-notices.mjs | ConvertFrom-Json
if ($LASTEXITCODE -ne 0) { throw '無法取得前端套件資料。' }
foreach ($entry in $packages) {
    $notices.Add("$($entry.name) $($entry.version) — $($entry.license)")
    $destination = Join-Path $licenseRoot ($entry.Name -replace '[/@]', '_')
    foreach ($file in Get-ChildItem -LiteralPath $entry.Name -File | Where-Object { $_.Name -match '^(license|copying|notice)' }) {
        New-Item -ItemType Directory -Force -Path $destination | Out-Null
        Copy-Item -LiteralPath $file.FullName -Destination $destination -Force
    }
}
$notices | Set-Content -Encoding utf8 (Join-Path $output '第三方授權.md')
# Cargo 原始授權可能使用 Unix epoch；ZIP 時戳須在 1980–2107 年之間。
Get-ChildItem -LiteralPath $output -Recurse | Where-Object { $_.LastWriteTime.Year -lt 1980 -or $_.LastWriteTime.Year -gt 2107 } | ForEach-Object { $_.LastWriteTime = [datetime]'2000-01-01' }
$zip = Join-Path $DestinationRoot "frontBook-$Version-windows-x86_64.zip"
$payload = Get-ChildItem -LiteralPath $output | Where-Object { $_.Extension -notin '.zip', '.sha256' }
$files = $payload | ForEach-Object { if ($_.PSIsContainer) { Get-ChildItem -LiteralPath $_.FullName -File -Recurse } else { $_ } }
Compress-Archive -LiteralPath $payload.FullName -DestinationPath $zip -Force
$check = Join-Path $root ('test-results/package-check-' + [guid]::NewGuid().ToString('N'))
Expand-Archive -LiteralPath $zip -DestinationPath $check
foreach ($file in $files) {
    $relative = $file.FullName.Substring($output.Length).TrimStart([char]92)
    $unpacked = Join-Path $check $relative
    if ((Get-FileHash -LiteralPath $file.FullName).Hash -ne (Get-FileHash -LiteralPath $unpacked).Hash) { throw "解壓核對失敗：$relative" }
}
$hash = Get-FileHash -LiteralPath $zip -Algorithm SHA256
"$($hash.Hash)  $([IO.Path]::GetFileName($zip))" | Set-Content -Encoding ascii "$zip.sha256"
$exeHash = Get-FileHash -LiteralPath (Join-Path $output 'frontbook.exe') -Algorithm SHA256
"$($exeHash.Hash)  frontbook.exe" | Set-Content -Encoding ascii (Join-Path $output 'frontbook.exe.sha256')
Write-Output "已打包並核對：$zip"
