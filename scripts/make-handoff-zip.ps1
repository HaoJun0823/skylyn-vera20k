#Requires -Version 5.1
<#
.SYNOPSIS
  从 GitHub 完整克隆 skylyn-vera20k（含全部提交记录）并打包为 zip，供交接/备份。

.DESCRIPTION
  脚本用 git clone（不带 --depth，保留完整 .git 提交历史），再用 .NET
  ZipArchive 打包。归档条目不带顶层目录：解压后即是仓库根（含 .git/），
  可直接 git log / git push 继续开发。

.PARAMETER RepoUrl
  要克隆的仓库地址。默认 https://github.com/HaoJun0823/skylyn-vera20k.git

.PARAMETER OutDir
  输出目录（相对或绝对路径）。默认当前目录（"."）。

.EXAMPLE
  .\scripts\make-handoff-zip.ps1
  .\scripts\make-handoff-zip.ps1 -RepoUrl https://github.com/HaoJun0823/skylyn-vera20k.git -OutDir D:\handoff

.NOTES
  代理：优先使用环境变量 HTTP_PROXY/HTTPS_PROXY（本机通常为 127.0.0.1:7890）；
  未设置时直接调用 git，由其自身配置决定。
#>
[CmdletBinding()]
param(
    [string]$RepoUrl = 'https://github.com/HaoJun0823/skylyn-vera20k.git',
    [string]$OutDir = '.'
)

Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'

if (-not (Get-Command git -ErrorAction SilentlyContinue)) {
    throw '未找到 git，请先安装并加入 PATH。'
}

# 代理：优先环境变量，未设置则交给 git 自身配置
$proxy = ''
if ($env:HTTP_PROXY) { $proxy = $env:HTTP_PROXY }
elseif ($env:http_proxy) { $proxy = $env:http_proxy }

$stamp = Get-Date -Format 'yyyyMMdd-HHmmss'
$work  = Join-Path ([System.IO.Path]::GetTempPath()) ('skylyn-handoff-' + [guid]::NewGuid().ToString('N'))
New-Item -ItemType Directory -Path $work | Out-Null
$repo    = Join-Path $work 'repo'
$zipName = 'skylyn-vera20k-full-{0}.zip' -f $stamp
$zipPath = if ([System.IO.Path]::IsPathRooted($OutDir)) {
    Join-Path $OutDir $zipName
} else {
    Join-Path (Join-Path (Get-Location) $OutDir) $zipName
}

try {
    Write-Host "[1/3] 克隆 $RepoUrl（完整历史）..."
    $gitArgs = @('clone')
    if ($proxy) { $gitArgs += @('-c', "http.proxy=$proxy", '-c', "https.proxy=$proxy") }
    $gitArgs += @('--', $RepoUrl, $repo)
    & git @gitArgs
    if ($LASTEXITCODE -ne 0) { throw "git clone 失败：exit $LASTEXITCODE" }

    Write-Host "[2/3] 打包含 .git 的完整克隆..."
    $parent = Split-Path -Parent $zipPath
    if ($parent -and -not (Test-Path $parent)) {
        New-Item -ItemType Directory -Path $parent -Force | Out-Null
    }
    if (Test-Path $zipPath) { Remove-Item -LiteralPath $zipPath -Force }

    Add-Type -AssemblyName System.IO.Compression | Out-Null
    Add-Type -AssemblyName System.IO.Compression.FileSystem | Out-Null
    $fs  = [System.IO.File]::Open($zipPath, [System.IO.FileMode]::Create)
    $zip = New-Object System.IO.Compression.ZipArchive($fs, [System.IO.Compression.ZipArchiveMode]::Create)
    try {
        $n = 0
        $files = Get-ChildItem -LiteralPath $repo -Recurse -Force -File
        foreach ($f in $files) {
            $rel  = $f.FullName.Substring($repo.Length).TrimStart([char[]]@('\','/')).Replace('\','/')
            $entry = $zip.CreateEntry($rel, [System.IO.Compression.CompressionLevel]::Optimal)
            $out   = $entry.Open()
            try {
                $in = [System.IO.File]::OpenRead($f.FullName)
                try { $in.CopyTo($out) } finally { $in.Dispose() }
            } finally { $out.Dispose() }
            $n++
        }
        Write-Host "    写入 $n 个文件 -> $zipPath"
    } finally {
        $zip.Dispose()
        $fs.Dispose()
    }

    Write-Host "[3/3] 完成：$zipPath"
    Get-Item $zipPath | Select-Object FullName, Length
}
finally {
    if (Test-Path $work) {
        Remove-Item -LiteralPath $work -Recurse -Force -ErrorAction SilentlyContinue
    }
}