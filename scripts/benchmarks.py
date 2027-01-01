#!/usr/bin/env python3
"""Offline Bediz regression checks. Compare identical test profiles on one host."""
import argparse
import json
import platform
import re
import statistics
import subprocess
import sys
from pathlib import Path

WORKLOADS = {
    "album": ("benchmark_album_metadata_save", "incremental save "),
    "thumbnail": ("measure_thumbnail_reuse", "cached average "),
    "library": ("measure_library_frame_cost", "recount=false, "),
    "rules": ("benchmark_smart_album_storage", "smart filter "),
    "scroll": ("benchmark_large_scroll", "finish "),
}


def binary():
    command = ["cargo", "test", "--offline", "--locked", "--bin", "myimage",
               "--no-run", "--message-format=json"]
    messages = subprocess.check_output(command, text=True)
    return next(m["executable"] for m in map(json.loads, messages.splitlines())
                if m.get("executable") and m["target"]["name"] == "myimage")


def run(executable, workload):
    key, metric = WORKLOADS[workload]
    command = [str(executable), key, "--ignored", "--nocapture", "--test-threads=1"]
    mac = sys.platform == "darwin"
    if mac:
        command = ["/usr/bin/time", "-l"] + command
    log = subprocess.check_output(command, stderr=subprocess.STDOUT, text=True)
    if "1 passed;" not in log:
        raise RuntimeError(log)
    match = re.search(re.escape(metric) + r"([0-9.]+)(ns|µs|ms|s)", log)
    if not match:
        raise RuntimeError(log)
    result = {workload + "_ms": float(match[1]) * {"s": 1000, "ms": 1, "µs": 0.001, "ns": 0.000001}[match[2]]}
    if workload == "scroll":
        retained = int(re.search(r"retained (\d+) bytes", log)[1])
        if retained > 96000000:
            raise RuntimeError(f"Scroll retained {retained} bytes")
        result["strip_bytes"] = retained
    if mac:
        rss = re.search(r"(\d+)\s+maximum resident set size", log)
        if not rss:
            raise RuntimeError("Peak memory unavailable. Run with access to process counters.")
        result[workload + "_MiB"] = int(rss[1]) / (1024 ** 2)
    return result


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("output", type=Path)
    parser.add_argument("--baseline", type=Path)
    parser.add_argument("--binary", type=Path)
    parser.add_argument("--runs", type=int, default=3)
    args = parser.parse_args()
    if args.runs < 1 or (args.baseline and args.baseline.resolve() == args.output.resolve()):
        parser.error("Use a positive run count and a separate output file")
    executable = args.binary or binary()
    env = [platform.system(), platform.machine(), platform.release()]
    samples = {}
    for _ in range(args.runs):
        for workload in WORKLOADS:
            for key, val in run(executable, workload).items():
                samples.setdefault(key, []).append(val)
    medians = {key: round(statistics.median(values), 4) for key, values in samples.items()}
    report = {"host": env, "runs": args.runs, "medians": medians, "samples": samples}
    args.output.write_text(json.dumps(report, indent=2) + "\n")
    print(medians)
    if args.baseline:
        base = json.loads(args.baseline.read_text())
        if base["host"] != env or base["runs"] != args.runs:
            parser.error("Compare matching systems and run counts")
        failed = [k for k, v in medians.items()
                  if v > base["medians"][k] * (1.20 if k.endswith("_MiB") else 1.35)]
        if failed:
            sys.exit("Recheck on an idle machine: " + ", ".join(failed))


if __name__ == "__main__":
    main()
