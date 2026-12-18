"""Restore only CRLF changes that reproduce the recorded original archive bytes.

Dry-run by default. Strict SHA-256 AND length checks; an unrelated change
blocks the entire repair before writing any file. Never rewrite a manifest.
"""
from __future__ import annotations

import argparse
import hashlib
import json
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]


def matches(data: bytes, entry: dict) -> bool:
    return len(data) == entry['bytes'] and hashlib.sha256(data).hexdigest() == entry['sha256']


def restore(root: Path, apply: bool = False) -> list[str]:
    root = root.resolve()
    manifest = json.loads((root / 'legacy/source-manifest.json').read_text(encoding='utf-8'))
    changes: list[tuple[Path, bytes, str]] = []
    seen: set[Path] = set()
    for entry in manifest['files']:
        p = (root / entry['path']).resolve()
        if not p.is_relative_to(root / 'legacy/vera20k') or p in seen:
            raise ValueError(f'invalid manifest path: {entry["path"]}')
        seen.add(p)
        data = p.read_bytes()
        if matches(data, entry):
            continue
        candidate = data.replace(b'\r\n', b'\n').replace(b'\n', b'\r\n')
        if not matches(candidate, entry):
            raise ValueError(f'not a manifest-verified line ending change: {entry["path"]}')
        changes.append((p, candidate, entry['path']))
    if apply:
        for p, data, _ in changes:
            p.write_bytes(data)
    return [name for _, _, name in changes]


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--apply', action='store_true')
    args = parser.parse_args()
    paths = restore(ROOT, args.apply)
    print(f'{len(paths)} manifest-verified CRLF repairs {"applied" if args.apply else "available"}')


if __name__ == '__main__':
    main()
