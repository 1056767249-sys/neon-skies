"""Write manifest.json and CHECKSUMS into a staged package folder and zip it.

    python3 scripts/pack.py <package dir> <target>

The folder must already hold the entry that the target's package in
gizlet.toml declares, plus the license notices, and nothing else. The icon is
copied in, manifest.json and CHECKSUMS are written with LF line endings, and
the .gzl lands beside the folder as
<id>-<version>-<target>-<tier>.gzl.

Needs Python 3.11 or newer for tomllib and hashlib.file_digest.
"""

import hashlib
import json
from pathlib import Path
import shutil
import sys
import tomllib
import zipfile

# gizlet.toml's device-facing fields, then the package's own.
SPEC_KEYS = ("id", "name", "names", "version", "description", "descriptions", "runtime", "color")
PACKAGE_KEYS = ("target", "tier", "entry")


def main() -> int:
    if len(sys.argv) != 3:
        print("usage: pack.py <package dir> <target>", file=sys.stderr)
        return 2
    app = Path(sys.argv[1])
    target = sys.argv[2]

    spec = tomllib.loads(Path("gizlet.toml").read_text(encoding="utf-8"))
    packages = [package for package in spec["packages"] if package["target"] == target]
    if not packages:
        print(f"gizlet.toml declares no package for {target}", file=sys.stderr)
        return 1
    package, = packages

    entry = app / package["entry"]
    if not entry.is_file():
        print(f"{app} holds no {package['entry']}", file=sys.stderr)
        return 1

    manifest = {"schema": 1}
    for key in SPEC_KEYS:
        if key in spec:
            manifest[key] = spec[key]
    for key in PACKAGE_KEYS:
        manifest[key] = package[key]
    manifest["icon"] = "icon.png"
    shutil.copyfile(spec["icon"], app / manifest["icon"])
    (app / "manifest.json").write_text(
        json.dumps(manifest, ensure_ascii=False, indent=2) + "\n", encoding="utf-8", newline="\n"
    )

    output = app.parent / "{id}-{version}-{target}-{tier}.gzl".format(**manifest)
    checksum_path = app / "CHECKSUMS"
    paths = sorted(path for path in app.rglob("*") if path.is_file() and path != checksum_path)
    lines = []
    for path in paths:
        with path.open("rb") as source:
            digest = hashlib.file_digest(source, "sha256").hexdigest()
        lines.append(f"{digest}  {path.relative_to(app).as_posix()}\n")
    checksum_path.write_text("".join(lines), encoding="utf-8", newline="\n")

    with zipfile.ZipFile(output, "w", zipfile.ZIP_DEFLATED, allowZip64=False) as archive:
        for path in [*paths, checksum_path]:
            archive.write(path, path.relative_to(app).as_posix())
    print(output)
    return 0


if __name__ == "__main__":
    sys.exit(main())
