"""Collects the licence texts of everything that is linked into the programs."""

import json
import pathlib
import subprocess
import sys

sys.stdout.reconfigure(encoding="utf-8")
host = next(l.split()[1] for l in subprocess.check_output(["rustc", "-vV"], text=True).splitlines() if l.startswith("host:"))
meta = json.loads(subprocess.check_output(["cargo", "metadata", "--format-version", "1", "--locked", "--filter-platform", host]))
packages = {p["id"]: p for p in meta["packages"]}
nodes = {n["id"]: n for n in meta["resolve"]["nodes"]}

# Follow normal dependencies only: build tools and test helpers are not shipped.
wanted, stack = set(), [i for i, p in packages.items() if p["name"] in ("runapart", "runapart-core")]
while stack:
    current = stack.pop()
    if current in wanted:
        continue
    wanted.add(current)
    for dep in nodes[current]["deps"]:
        if any(kind["kind"] is None for kind in dep["dep_kinds"]):
            stack.append(dep["pkg"])

print("RunApart uses the software below. Each part belongs to its authors.\n")
for title, name in [("Figtree typeface", "Figtree-OFL.txt"), ("Noto Sans Arabic typeface", "NotoSansArabic-OFL.txt")]:
    text = pathlib.Path("crates/app/assets/fonts", name).read_text(encoding="utf-8")
    print("=" * 78 + f"\n{title}\n" + "=" * 78 + "\n" + text)
shipped = sorted((packages[i] for i in wanted if packages[i]["source"]), key=lambda p: p["name"])
texts = {}
for package in shipped:
    print(f'{package["name"]} {package["version"]}  {package["license"] or "see its text"}  {package["repository"] or ""}')
    folder = pathlib.Path(package["manifest_path"]).parent
    for file in sorted(folder.iterdir()):
        if file.is_file() and file.name.upper().startswith(("LICEN", "COPYING", "NOTICE", "UNLICENSE")):
            text = file.read_text(encoding="utf-8", errors="replace").strip()
            texts.setdefault(text, []).append(package["name"])
# Many parts share the same text word for word; it is printed once with all their names.
for text, names in texts.items():
    print("\n" + "=" * 78 + "\n" + ", ".join(dict.fromkeys(names)) + "\n" + "=" * 78 + "\n" + text)
