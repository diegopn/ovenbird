"""Copy ELF dependencies without rewriting Fedora's binaries."""
import re
import shutil
import subprocess
import sys
from pathlib import Path

appdir = Path(sys.argv[1])
library_dir = appdir / "usr/lib"
binary_dir = appdir / "usr/bin"
library_dir.mkdir(parents=True, exist_ok=True)
executables = [binary_dir / "ovenbird"]
executables.extend(Path(line) for line in Path(sys.argv[2]).read_text().splitlines())
executables.extend(Path(shutil.which(name) or name) for name in ("unzip", "bwrap"))
excluded = re.compile(
    r"^(ld-linux.*|lib(c|m|pthread|dl|rt|util|resolv|anl)\.so\..*|"
    r"libnss_.*|lib(GL.*|EGL.*|GLES.*|vulkan.*|drm.*|gbm)\.so\..*)$"
)
for executable in executables:
    output = subprocess.check_output(["ldd", str(executable)], text=True)
    for line in output.splitlines():
        if "=> not found" in line:
            raise SystemExit(f"Unresolved dependency of {executable}: {line}")
        match = re.match(r"\s*(\S+) => (/\S+)", line)
        if not match:
            continue
        name, source = match.groups()
        if not excluded.match(name) and not (library_dir / name).exists():
            shutil.copy2(source, library_dir / name)
for executable in executables[1:]:
    shutil.copy2(executable, binary_dir / executable.name)
