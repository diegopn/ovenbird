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
# Ship the matching loader and glibc from the build environment. Keep them
# separate so host shell utilities never load the bundled C library.
glibc_dir = library_dir / "ovenbird-glibc"
glibc_dir.mkdir(exist_ok=True)
system_ldd = subprocess.check_output(["ldd", "/usr/bin/true"], text=True)
loader = re.search(r"^\s*(/\S*/ld-linux[^\s]+)\s+\(", system_ldd, re.MULTILINE)
libc = re.search(r"libc\.so\.6 => (/\S+)", system_ldd)
if not loader or not libc:
    raise SystemExit("Cannot locate the system glibc and dynamic loader")
system_lib_dir = Path(libc.group(1)).parent
loader_path = Path(loader.group(1))
shutil.copy2(loader_path, glibc_dir / loader_path.name)
(glibc_dir / "ld.so").symlink_to(loader_path.name)
for name in ("libc.so.6", "libm.so.6", "libmvec.so.1", "libdl.so.2",
             "libpthread.so.0", "librt.so.1", "libresolv.so.2", "libutil.so.1",
             "libanl.so.1", "libnss_files.so.2", "libnss_dns.so.2"):
    source = system_lib_dir / name
    if source.is_file():
        shutil.copy2(source, glibc_dir / name)
if not (glibc_dir / "libc.so.6").is_file():
    raise SystemExit("Failed to stage libc")

# Start bundled helper executables with the same loader as the application.
# Shell scripts remain runnable with the host's interpreter.
helper_dir = appdir / "usr/libexec/ovenbird"
helper_dir.mkdir(parents=True, exist_ok=True)
seen = set()
for executable in executables[1:]:
    name = executable.name
    if name in seen:
        raise SystemExit(f"Duplicate helper name: {name}")
    seen.add(name)
    shutil.copy2(executable, helper_dir / name)
    wrapper = binary_dir / name
    wrapper.write_text(
        '#!/bin/sh\nset -eu\n'
        'exec "$APPDIR/usr/lib/ovenbird-glibc/ld.so" '
        '--library-path "$APPDIR/usr/lib/ovenbird-glibc:$APPDIR/usr/lib" '
        f'"$APPDIR/usr/libexec/ovenbird/{name}" "$@"\n'
    )
    wrapper.chmod(0o755)
