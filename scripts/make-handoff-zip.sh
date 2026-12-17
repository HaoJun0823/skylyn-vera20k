#!/usr/bin/env bash
# make-handoff-zip.sh — 从 GitHub 完整克隆 skylyn-vera20k（含全部提交记录）并打包为 zip
#
# 用法：
#   scripts/make-handoff-zip.sh [<repo-url>] [<输出目录>]
# 默认 repo-url 为 https://github.com/HaoJun0823/skylyn-vera20k.git，输出到当前目录。
#
# 产物：
#   skylyn-vera20k-full-<YYYYmmdd-HHMMSS>.zip
#   - 内部保留 .git/（全部提交历史），解压后即是可继续 git log / git push 的完整克隆。
#   - 不浅克隆：--depth 不加，提交记录全部带走。
#
# 说明：
#   - 走代理：优先使用环境 HTTP(S)_PROXY（本机 127.0.0.1:7890）；未设置时依赖 git 全局配置。
#   - 打包用 python (zipfile)，Windows/MSYS 下无需额外 zip 工具。
set -euo pipefail

REPO_URL="${1:-https://github.com/HaoJun0823/skylyn-vera20k.git}"
OUT_DIR="${2:-.}"

command -v git >/dev/null 2>&1 || { echo "缺少 git" >&2; exit 1; }
command -v python >/dev/null 2>&1 || PY=python3 || command -v python3 >/dev/null 2>&1 || { echo "缺少 python" >&2; exit 1; }
PY="${PY:-python}"

STAMP="$(date +%Y%m%d-%H%M%S)"
WORK="$(mktemp -d)"
trap 'rm -rf "$WORK"' EXIT

echo "[1/3] 克隆 $REPO_URL（完整历史）..."
git -c "http.proxy=${HTTP_PROXY:-${http_proxy:-}}" \
    -c "https.proxy=${HTTPS_PROXY:-${https_proxy:-}}" \
    clone --quiet "$REPO_URL" "$WORK/repo"

echo "[2/3] 打包含 .git 的完整克隆..."
ZIP="$(cd "$OUT_DIR" 2>/dev/null && pwd || echo "$OUT_DIR")/skylyn-vera20k-full-$STAMP.zip"
"$PY" - "$WORK/repo" "$ZIP" <<'EOF'
import os, sys, zipfile, time

src, out = sys.argv[1], sys.argv[2]
if os.path.exists(out):
    os.remove(out)
n = 0
with zipfile.ZipFile(out, "w", zipfile.ZIP_DEFLATED, compresslevel=6) as z:
    for root, dirs, files in os.walk(src):
        for f in sorted(files):
            p = os.path.join(root, f)
            arc = os.path.relpath(p, src).replace("\\", "/")
            z.write(p, arc)
            n += 1
print(f"    写入 {n} 个文件 -> {os.path.relpath(out)}")
EOF

echo "[3/3] 完成：$ZIP"
ls -lh "$ZIP"