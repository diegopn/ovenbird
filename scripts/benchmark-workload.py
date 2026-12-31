#!/usr/bin/env python3
"""Measure a local Linux workload, including available DRM counters."""

import argparse
import importlib.util
import json
from pathlib import Path
import resource
import subprocess
import sys
import time


sys.dont_write_bytecode = True
spec = importlib.util.spec_from_file_location(
    "benchmark_performance", Path(__file__).with_name("benchmark-performance.py")
)
metrics = importlib.util.module_from_spec(spec)
spec.loader.exec_module(metrics)


def process_tree(root):
    pending = [root]
    seen = set()
    while pending:
        pid = pending.pop()
        if pid in seen:
            continue
        seen.add(pid)
        yield pid
        try:
            for task in Path(f"/proc/{pid}/task").iterdir():
                try:
                    children = (task / "children").read_text().split()
                    pending.extend(map(int, children))
                except (OSError, ValueError):
                    pass
        except OSError:
            pass


def run_workload(command, interval, include_children):
    usage_before = resource.getrusage(resource.RUSAGE_CHILDREN)
    started = time.monotonic()
    process = subprocess.Popen(command)
    peak_rss = None
    peak_drm = None
    engines = {}
    try:
        while process.poll() is None:
            pids = process_tree(process.pid) if include_children else (process.pid,)
            rss_total = drm_total = 0
            engine_totals = {}
            sampled = has_drm = False
            for pid in pids:
                try:
                    _, rss, counters, resident = metrics.sample(pid)
                except (OSError, ValueError, StopIteration):
                    continue
                sampled = True
                rss_total += rss
                drm_total += resident
                has_drm |= bool(counters or resident)
                for engine, value in counters.items():
                    engine_totals[engine] = engine_totals.get(engine, 0) + value
            if sampled:
                peak_rss = max(peak_rss or 0, rss_total)
            if has_drm:
                peak_drm = max(peak_drm or 0, drm_total)
            for engine, value in engine_totals.items():
                engines[engine] = max(engines.get(engine, 0), value)
            try:
                process.wait(timeout=interval)
            except subprocess.TimeoutExpired:
                pass
        exit_code = process.wait()
    finally:
        if process.poll() is None:
            process.terminate()
            try:
                process.wait(timeout=3)
            except subprocess.TimeoutExpired:
                process.kill()
                process.wait()
    elapsed = time.monotonic() - started
    usage_after = resource.getrusage(resource.RUSAGE_CHILDREN)
    cpu = (usage_after.ru_utime + usage_after.ru_stime
           - usage_before.ru_utime - usage_before.ru_stime)
    return {
        "exit_code": exit_code,
        "wall_ms": round(elapsed * 1000, 1),
        "cpu_ms": round(cpu * 1000, 1),
        "peak_rss_kib": peak_rss,
        "drm_peak_resident_kib": peak_drm,
        "drm_engine_max_observed_ns": engines or None,
    }


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--runs", type=int, default=3)
    parser.add_argument("--interval", type=float, default=0.05)
    parser.add_argument("--include-children", action="store_true")
    parser.add_argument("command", nargs=argparse.REMAINDER)
    args = parser.parse_args()
    command = args.command[1:] if args.command[:1] == ["--"] else args.command
    if args.runs < 1 or args.interval <= 0 or not command:
        parser.error("provide a command, positive run count and sampling interval")
    results = [run_workload(command, args.interval, args.include_children) for _ in range(args.runs)]
    print(json.dumps(results, indent=2), file=sys.stderr)
    if any(result["exit_code"] != 0 for result in results):
        sys.exit(1)


if __name__ == "__main__":
    main()
