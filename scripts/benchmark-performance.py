#!/usr/bin/env python3
"""Measure an Ovenbird executable in an isolated Linux desktop session."""

import argparse
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile
import time
import uuid


BUS_CONFIG = """<!DOCTYPE busconfig PUBLIC "-//freedesktop//DTD D-BUS Bus Configuration 1.0//EN" "http://www.freedesktop.org/standards/dbus/1.0/busconfig.dtd">
<busconfig><type>session</type><listen>unix:abstract=ovenbird-benchmark-{name}</listen><auth>EXTERNAL</auth>
<policy context="default"><deny user="*"/><allow user="{uid}"/><allow send_destination="*"/><allow receive_sender="*"/><allow own="*"/></policy></busconfig>
"""
APP_ID = "io.github.diegopn.ovenbird"
WINDOW_PATH = "/io/github/diegopn/ovenbird/window/1"


def window_call(method, *arguments):
    return subprocess.run(
        ["gdbus", "call", "--session", "--dest", APP_ID, "--object-path", WINDOW_PATH,
         "--method", "org.gtk.Actions." + method, *arguments],
        stdout=subprocess.PIPE, stderr=subprocess.PIPE, text=True, timeout=2, check=False,
    )


def sample(pid):
    process = Path(f"/proc/{pid}")
    stat = (process / "stat").read_text().rsplit(")", 1)[1].split()
    status = (process / "status").read_text().splitlines()
    rss = int(next(line.split()[1] for line in status if line.startswith("VmRSS:")))
    clients = {}
    for fd in (process / "fdinfo").iterdir():
        try:
            fields = dict(line.split(":", 1) for line in fd.read_text().splitlines() if ":" in line)
        except (OSError, ProcessLookupError):
            continue
        if "drm-client-id" not in fields:
            continue
        key = (fields.get("drm-pdev", "").strip(), fields["drm-client-id"].strip())
        engines = {name.removeprefix("drm-engine-"): int(value.split()[0])
                   for name, value in fields.items()
                   if name.startswith("drm-engine-") and not name.startswith("drm-engine-capacity-")
                   and value.split() and value.split()[0].isdigit()}
        resident = sum(int(value.split()[0]) for name, value in fields.items()
                       if name.startswith("drm-resident-") and value.split() and value.split()[0].isdigit())
        clients[key] = (engines, resident)
    engines = {}
    for counters, _ in clients.values():
        for engine, value in counters.items():
            engines[engine] = engines.get(engine, 0) + value
    return int(stat[11]) + int(stat[12]), rss, engines, sum(value[1] for value in clients.values())


def run_once(executable, directory, idle_seconds):
    env = os.environ.copy()
    env.pop("FLATPAK_ID", None)
    env.update(XDG_CONFIG_HOME=str(directory / "config"), XDG_DATA_HOME=str(directory / "data"),
               XDG_CACHE_HOME=str(directory / "cache"), GSETTINGS_BACKEND="memory",
               GTK_A11Y="none", GTK_USE_PORTAL="0", GIO_USE_VFS="local")
    with (directory / "stderr.log").open("w+") as errors:
        start = time.monotonic()
        app = subprocess.Popen([executable], env=env, stdout=subprocess.DEVNULL, stderr=errors)
        try:
            while time.monotonic() - start < 30 and app.poll() is None:
                if window_call("List").returncode == 0:
                    break
                time.sleep(0.02)
            else:
                errors.seek(0)
                raise RuntimeError("Window did not become ready: " + errors.read()[-1500:])
            startup_ms = (time.monotonic() - start) * 1000
            # Let initial layout and background loading settle before measuring idle use.
            time.sleep(2)
            before = sample(app.pid)
            idle_start = time.monotonic()
            time.sleep(idle_seconds)
            after = sample(app.pid)
            elapsed = time.monotonic() - idle_start
            cpu_percent = (after[0] - before[0]) / os.sysconf("SC_CLK_TCK") / elapsed * 100
            gpu = {engine: round((value - before[2].get(engine, value)) / elapsed / 1e7, 2)
                   for engine, value in after[2].items()}
            closing = time.monotonic()
            result = window_call("Activate", "quit", "[]", "{}")
            if result.returncode:
                raise RuntimeError("Could not close window: " + result.stderr)
            app.wait(timeout=10)
            return {"startup_dbus_ms": round(startup_ms, 1), "shutdown_ms": round((time.monotonic() - closing) * 1000, 1),
                    "idle_cpu_percent": round(cpu_percent, 2), "rss_kib": after[1],
                    "drm_engine_percent": gpu or None, "drm_resident_kib": after[3] or None}
        finally:
            if app.poll() is None:
                app.terminate()
                try:
                    app.wait(timeout=3)
                except subprocess.TimeoutExpired:
                    app.kill()
                    app.wait()


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("executable", type=Path)
    parser.add_argument("--runs", type=int, default=3)
    parser.add_argument("--idle-seconds", type=float, default=3)
    parser.add_argument("--worker", type=Path, help=argparse.SUPPRESS)
    args = parser.parse_args()
    if args.runs < 1 or args.idle_seconds <= 0:
        parser.error("runs and idle-seconds must be positive")
    executable = str(args.executable.resolve())
    if args.worker:
        results = []
        for index in range(args.runs):
            directory = args.worker / str(index)
            directory.mkdir()
            results.append(run_once(executable, directory, args.idle_seconds))
        print(json.dumps(results, indent=2))
        return
    with tempfile.TemporaryDirectory(prefix="ovenbird-benchmark-") as temp:
        config = Path(temp) / "bus.conf"
        config.write_text(BUS_CONFIG.format(name=uuid.uuid4().hex, uid=os.getuid()))
        subprocess.run(["dbus-run-session", "--config-file=" + str(config), "--", sys.executable,
                        str(Path(__file__).resolve()), executable, "--runs", str(args.runs),
                        "--idle-seconds", str(args.idle_seconds), "--worker", temp], check=True)


if __name__ == "__main__":
    main()
