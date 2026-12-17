#!/usr/bin/env python3
"""Install the opt-in native smoke bridge into a NEW copy of the supplied v4 ZIP.
Python 3.11+. --check only verifies original hashes, patch anchors and manifests.
Never modifies the input ZIP or an existing engine directory.
"""
from __future__ import annotations
import argparse
import hashlib
from pathlib import Path, PurePosixPath
import shutil
import stat
import sys
import tempfile
import tomllib
import zipfile

ROOT = Path(__file__).resolve().parents[1]
PREFIX = "vera20k-autoplay-v4-cd3087b954"
BASE = {
    "Cargo.toml": "ceb26209529f3aa45255bd40952bd0928ea7f27156399469da6e4e7b1572d29c",
    "Cargo.lock": "cc5f9931b4030933f97bdb523d01a4111be92f795f26b914fd3578b00c0fcd73",
    "autoplay/Cargo.toml": "5c90ed0406ca6b57c808fc9f3fbbb5226e0bdb953874ef44ed5aa5e87da32194",
    "autoplay/src/bin/match.rs": "5b92f31f121f9b41f55f094e766960ab13d494aa1fb01b982aa7db9d9b61f0b4",
}
BRIDGE = "autoplay/src/skylyn_bridge.rs"
CORE = "_skylyn_native"

def sha(b: bytes) -> str:
    return hashlib.sha256(b).hexdigest()

def replace_once(text: str, old: str, new: str) -> str:
    if text.count(old) != 1:
        raise ValueError(f"expected exactly one patch anchor: {old[:120]!r}")
    return text.replace(old, new, 1)

def patches(original: dict[str, bytes]) -> dict[str, bytes]:
    for path, expected in BASE.items():
        if sha(original[path]) != expected:
            raise ValueError(f"baseline SHA-256 mismatch: {path}; refusing to patch")
    # Input files use CRLF; keep line endings.
    files = {k: v.decode("utf-8").replace("\r\n", "\n") for k, v in original.items()}
    files["Cargo.toml"] = replace_once(files["Cargo.toml"],
        'exclude = ["sdk", "integrations/launcher/src-tauri"]',
        'exclude = ["sdk", "integrations/launcher/src-tauri", "_skylyn_native"]')
    files["autoplay/Cargo.toml"] = replace_once(files["autoplay/Cargo.toml"],
        '[dependencies]\nvera20k-core = { path = "../src" }',
        '[dependencies]\nskylyn = { path = "../_skylyn_native" }\nvera20k-core = { path = "../src" }')
    # Dependency-free path package. Preserve the baseline resolution instead of
    # silently refreshing the engine's hundreds of external dependencies.
    lock = files["Cargo.lock"]
    lock = replace_once(lock, '[[package]]\nname = "slab"',
        '[[package]]\nname = "skylyn"\nversion = "0.1.0-alpha.1"\n\n[[package]]\nname = "slab"')
    lock = replace_once(lock,
        'name = "vera20k-autoplay"\nversion = "0.1.0"\ndependencies = [\n "log",\n "serde_json",\n "vera20k-core",',
        'name = "vera20k-autoplay"\nversion = "0.1.0"\ndependencies = [\n "log",\n "serde_json",\n "skylyn",\n "vera20k-core",')
    files["Cargo.lock"] = lock
    main = files["autoplay/src/bin/match.rs"]
    main = replace_once(main, 'mod scale_receipt;',
        'mod scale_receipt;\n\n#[path = "../skylyn_bridge.rs"]\nmod skylyn_bridge;')
    main = replace_once(main,
        'if brain != "retail" && brain != "v2" {\n                    return Err(format!("unknown brain {brain}: retail or v2"));',
        'if brain != "retail" && brain != "v2" && brain != "skylyn-smoke" {\n                    return Err(format!("unknown brain {brain}: retail, v2 or skylyn-smoke"));')
    main = replace_once(main, '  --map <file>       the map to load (default Death.mmx)',
        '  --map <file>       the map to load (default Death.mmx)\n'
        '  --brain <name>     retail | v2 | skylyn-smoke (offline one-move smoke)')
    main = replace_once(main,
        'let chosen: Box<dyn Brain> = match args.brain.as_str() {\n        "v2"',
        'let chosen: Box<dyn Brain> = match args.brain.as_str() {\n'
        '        "skylyn-smoke" => Box::new(skylyn_bridge::SkyLynSmoke::default()),\n        "v2"')
    # Set only Forces in smoke mode. Other brains and their work domains unchanged.
    main = replace_once(main,
        'let mut host = AutoPlayHost::new(chosen, local, args.per_frame);',
        'let mut host = AutoPlayHost::new(chosen, local, args.per_frame);\n'
        '    if args.brain == "skylyn-smoke" {\n'
        '        host.set_domains(vera20k_core::sim::autoplay::AutoPlayDomains {\n'
        '            forces: true, ..vera20k_core::sim::autoplay::AutoPlayDomains::NONE\n'
        '        });\n    }')
    files["autoplay/src/bin/match.rs"] = main
    result = {k: v.replace("\n", "\r\n").encode("utf-8") for k, v in files.items()}
    validate_manifest(result)
    return result

def validate_manifest(files: dict[str, bytes]) -> None:
    manifest = tomllib.loads((ROOT / "Cargo.toml").read_text(encoding="utf-8"))
    package = manifest["package"]
    if package["name"] != "skylyn" or package["version"] != "0.1.0-alpha.1" or manifest.get("dependencies"):
        raise ValueError("SkyLyn package resolution changed")
    engine = tomllib.loads(files["Cargo.toml"].decode())
    policy = tomllib.loads(files["autoplay/Cargo.toml"].decode())
    lock = tomllib.loads(files["Cargo.lock"].decode())
    if CORE not in engine["workspace"]["exclude"] or policy["dependencies"]["skylyn"]["path"] != "../" + CORE:
        raise ValueError("native workspace dependency mismatch")
    sky = [p for p in lock["package"] if p["name"] == "skylyn"]
    autoplay = [p for p in lock["package"] if p["name"] == "vera20k-autoplay"]
    if sky != [{"name": "skylyn", "version": package["version"]}] or len(autoplay) != 1 or "skylyn" not in autoplay[0]["dependencies"]:
        raise ValueError("lockfile dependency mismatch")

def entries(z: zipfile.ZipFile):
    """Reject traversal, links, unsafe Windows names and conflicting entries."""
    seen = set()
    for info in z.infolist():
        raw = info.filename
        p = PurePosixPath(raw)
        if not p.parts or p.parts[0] != PREFIX or "\\" in raw or any(t in ("..", ".") or ":" in t for t in p.parts):
            raise ValueError(f"unsafe or unexpected ZIP entry: {raw!r}")
        rel = PurePosixPath(*p.parts[1:])
        if str(rel) == ".":
            if not info.is_dir(): raise ValueError("invalid root")
            continue
        mode = info.external_attr >> 16
        if stat.S_IFMT(mode) not in (0, stat.S_IFREG, stat.S_IFDIR):
            raise ValueError(f"non-regular ZIP entry: {raw!r}")
        if str(rel) in seen:
            raise ValueError(f"duplicate ZIP entry: {raw!r}")
        seen.add(str(rel))
        if str(rel) == BRIDGE or rel.parts[0] == CORE:
            raise ValueError(f"overlay path already exists: {rel}")
        yield info, rel

def install(z: zipfile.ZipFile, patched: dict[str, bytes], dest: Path) -> None:
    dest = dest.resolve()
    if dest.exists():
        raise ValueError(f"destination already exists: {dest}")
    dest.parent.mkdir(parents=True, exist_ok=True)
    # Use a sibling staging directory; any error leaves the input and
    # requested destination untouched. Only this new temp tree is cleaned.
    stage = Path(tempfile.mkdtemp(prefix=".skylyn-stage-", dir=dest.parent))
    try:
        for info, rel in entries(z):
            target = stage.joinpath(*rel.parts)
            if info.is_dir():
                target.mkdir(parents=True, exist_ok=True)
            else:
                target.parent.mkdir(parents=True, exist_ok=True)
                with z.open(info) as src, target.open("xb") as out:
                    shutil.copyfileobj(src, out)
                if (info.external_attr >> 16) & 0o111:
                    target.chmod(0o755)
        for path, content in patched.items():
            (stage / path).write_bytes(content)
        shutil.copy2(ROOT / "adapters/vera20k-native/skylyn_bridge.rs", stage / BRIDGE)
        core = stage / CORE
        core.mkdir()
        for f in ["Cargo.toml", "Cargo.lock", "LICENSE"]:
            shutil.copy2(ROOT / f, core / f)
        for directory in ["src", "tests", "data"]:
            shutil.copytree(ROOT / directory, core / directory)
        if dest.exists():
            raise ValueError(f"destination appeared during install: {dest}")
        stage.rename(dest)
    finally:
        if stage.exists(): shutil.rmtree(stage)

def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--engine-zip", required=True, type=Path)
    mode = parser.add_mutually_exclusive_group(required=True)
    mode.add_argument("--check", action="store_true")
    mode.add_argument("--dest", type=Path, help="NEW engine output directory")
    args = parser.parse_args()
    try:
        with zipfile.ZipFile(args.engine_zip) as z:
            count = sum(1 for _ in entries(z))
            originals = {name: z.read(PREFIX + "/" + name) for name in BASE}
            patched = patches(originals)
            print(f"PASS baseline: {len(BASE)} exact hashes, {count} safe ZIP entries, patch anchors and TOML resolution")
            for name, payload in patched.items():
                print(f"  overlay {name} sha256={sha(payload)}")
            if args.dest:
                install(z, patched, args.dest)
                print(f"PASS overlay installed into NEW directory: {args.dest.resolve()}")
            else:
                print("CHECK ONLY: no engine files written")
        print("NOTE: preparation does not compile or run the engine.")
        return 0
    except (ValueError, OSError, KeyError, zipfile.BadZipFile) as e:
        print(f"FAIL: {e}", file=sys.stderr)
        return 1
if __name__ == "__main__":
    raise SystemExit(main())
