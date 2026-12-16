"""Verify archived bytes and active dependency boundary. Does not compile Rust."""
import argparse
import hashlib
import json
import pathlib
import sys
import tomllib
import zipfile

ROOT = pathlib.Path(__file__).resolve().parents[1]
MANIFEST = ROOT / "legacy/source-manifest.json"

def digest(data):
    return hashlib.sha256(data).hexdigest()

def main():
    parser=argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--original-zip",type=pathlib.Path)
    args=parser.parse_args()
    manifest=json.loads(MANIFEST.read_text(encoding="utf-8"))
    entries=manifest["files"]
    paths=set()
    for entry in entries:
        p=ROOT / entry["path"]
        assert p.is_file(), p
        assert entry["path"] not in paths, p
        paths.add(entry["path"])
        data=p.read_bytes()
        assert len(data)==entry["bytes"],p
        assert digest(data)==entry["sha256"],p
    print(f"PASS: {len(entries)} legacy files match recorded SHA-256 and lengths")
    if args.original_zip:
        with zipfile.ZipFile(args.original_zip) as z:
            prefix=z.namelist()[0].split("/")[0]+"/"
            for entry in entries:
                assert digest(z.read(prefix+entry["source"]))==entry["sha256"],entry["source"]
        print("PASS: archived bytes match original ZIP for every selected path")
    cargo=tomllib.loads((ROOT/"Cargo.toml").read_text(encoding="utf-8"))
    assert cargo["package"]["name"]=="skylyn"
    assert not cargo.get("dependencies"), "Core must not depend on SDK/engine"
    guest=tomllib.loads((ROOT/"adapters/vera20k-copilot/Cargo.toml").read_text(encoding="utf-8"))
    assert guest["dependencies"]["skylyn"]["path"]=="../.."
    assert guest["dependencies"]["vera20k-sdk"]["rev"]=="83628381d659f7b490ebba450504f7770864b642"
    for p in (ROOT/"src").rglob("*.rs"):
        source=p.read_text(encoding="utf-8")
        assert "use vera20k_core" not in source,p
        assert "use vera20k_sdk" not in source,p
        assert "Client::order(" not in source,p
    print("PASS: Cargo manifests and active-source import/command boundary")
    assert (ROOT/"src/ra2/l0/combat.rs").is_file()
    print("NOTE: Rust compile, tests, WASM loading and gameplay are not covered by this check.")
    return 0
if __name__=="__main__":
    sys.exit(main())
