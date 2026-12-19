"""Build and package the Windows Inspector from a locked Rust workspace."""
import json
from pathlib import Path
import shutil
import subprocess
import os

os.chdir(Path(__file__).resolve().parent)
target = "x86_64-pc-windows-gnu"
dist = Path("dist")
dist.mkdir(exist_ok=True)
subprocess.run(["cargo","build","--locked","--release","--target",target,
                "-p","pengvin-inspector"],check=True)
meta = json.loads(subprocess.check_output(["cargo","metadata","--locked",
                  "--format-version","1","--filter-platform",target]))
binary = Path(meta["target_directory"])/target/"release"/"pengvin-inspector.exe"
shutil.copyfile(binary, dist/binary.name)
with (dist/"NOTICES.txt").open("w",encoding="utf-8") as out:
    print("PengVIn Windows Inspector | GPL-3.0-or-later\nWorkspace dependency notices",file=out)
    for package in meta["packages"]:
        if not package["source"]:
            continue
        print(package["name"],package["version"],package["license"],file=out)
        root = Path(package["manifest_path"]).parent
        files = [p for p in sorted(root.iterdir()) if p.is_file()
                 and p.name.lower().startswith(("license","notice","copyright"))]
        if not files:
            raise RuntimeError(f"Check license files for {root.name}")
        for path in files:
            print(path.read_text(encoding="utf-8"),file=out)
subprocess.run(["makensis","-V2","installer.nsi"],check=True)
