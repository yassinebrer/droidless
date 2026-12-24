"""Retain ART and the libraries its launcher loads directly or via dlopen."""
from pathlib import Path
import re
import subprocess
import sys

system = Path(sys.argv[1])
lib = system / "lib64"
tools = {"linker64", "dalvikvm64", "toybox", "dex2oat", "patchoat"}
if (system.parent / "launch.dex").exists():
    tools.add("app_process64")
pending = [system / "bin" / tool for tool in tools]
pending += [lib / ("lib" + name + ".so") for name in (
    "art", "art-compiler", "javacore", "openjdk", "openjdkjvm", "openjdkjvmti",
    "javacrypto", "nativehelper", "icuuc", "icui18n", "sigchain",
)]
keep = set()
while pending:
    file = pending.pop()
    if file in keep or not file.is_file():
        continue
    keep.add(file)
    dynamic = subprocess.check_output(["readelf", "-d", file], text=True)
    for name in re.findall(r"NEEDED.*?\[(.*?)\]", dynamic):
        pending.append(lib / name)

for folder in (system / "bin", lib):
    for file in folder.iterdir():
        if file not in keep and (file.is_symlink() or file.is_file()):
            file.unlink()

