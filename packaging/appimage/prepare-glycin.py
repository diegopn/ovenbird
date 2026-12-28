"""Stage Fedora's Glycin loader configuration for a relocatable AppImage."""
import re
import shutil
import sys
from pathlib import Path

appdir = Path(sys.argv[1])
configs = sorted(Path("/usr/share/glycin-loaders").glob("*/conf.d/*.conf"))
if not configs:
    raise SystemExit("Glycin loader configuration not found")
executables = set()
for config in configs:
    contents = config.read_text()

    def relocate(match):
        executable = Path(match.group(1).strip())
        if not executable.is_absolute() or not executable.is_file():
            raise ValueError(f"Invalid loader executable: {executable}")
        executables.add(executable)
        return f"Exec=@APPDIR@/usr/bin/{executable.name}"

    contents = re.sub(r"^Exec\s*=\s*(.+)$", relocate, contents, flags=re.MULTILINE)
    target = appdir / "usr/share/ovenbird/glycin-templates" / config.parent.parent.name / "conf.d" / config.name
    target.parent.mkdir(parents=True, exist_ok=True)
    target.write_text(contents)
for executable in sorted(executables):
    print(executable)
