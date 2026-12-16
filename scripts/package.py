"""Assemble an x64 desktop package from a release binary."""
import argparse
import shutil
import tempfile
import tomllib
from pathlib import Path

root = Path(__file__).resolve().parents[1]
parser = argparse.ArgumentParser(description=__doc__)
parser.add_argument("platform", choices=("linux", "windows"))
parser.add_argument("binary", type=Path)
args = parser.parse_args()
version = tomllib.loads((root / "Cargo.toml").read_text())["package"]["version"]
name = f"WhyNoMe-{version}-{args.platform}-x64"
dist = root / "target" / "dist"
dist.mkdir(parents=True, exist_ok=True)
with tempfile.TemporaryDirectory() as temp:
    bundle = Path(temp) / name
    bundle.mkdir()
    windows = args.platform == "windows"
    shutil.copy2(args.binary, bundle / ("whynome.exe" if windows else "whynome"))
    shutil.copy2(root / "packaging/INSTALL.md", bundle)
    shutil.copytree(root / "licenses", bundle / "licenses")
    (bundle / "docs").mkdir()
    for doc in ["create-app-toml.md", "create-app-toml.en.md", "shortcut-format.md"]:
        shutil.copy2(root / "docs" / doc, bundle / "docs")
    if not windows:
        shutil.copy2(root / "examples/whynome.kdl", bundle)
        shutil.copy2(root / "packaging/whynome.desktop", bundle)
    print(shutil.make_archive(str(dist / name), "zip" if windows else "gztar", temp, name))
