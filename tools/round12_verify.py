"""Run local compile gates, stopping on first failure."""
import pathlib, subprocess, shutil, sys
root=pathlib.Path(__file__).resolve().parents[1]
def main():
    if not shutil.which("cargo"):
        print("BLOCKED: cargo unavailable; no Rust or WASM verification")
        return 2
    commands=[["cargo","test","--locked","--all-targets"]]
    for adapter in ("vera20k-bot","vera20k-copilot"):
        commands.append(["cargo","build","--locked","--release","--target","wasm32-unknown-unknown","--manifest-path",f"adapters/{adapter}/Cargo.toml"])
    for cmd in commands:
        print(cmd,flush=True)
        result=subprocess.run(cmd,cwd=root)
        if result.returncode: return result.returncode
    return 0
if __name__=="__main__": sys.exit(main())
