"""Run isolated cold boots and summarize host memory at each checkpoint."""
import argparse
import json
import pathlib
import statistics
import subprocess
import sys

parser = argparse.ArgumentParser()
parser.add_argument("kernel")
parser.add_argument("initrd")
parser.add_argument("mib", type=int)
parser.add_argument("--runs", type=int, default=3)
parser.add_argument("--phase", default="workload")
parser.add_argument("--binary", default="target/release/droidless-vm")
parser.add_argument("--out", type=pathlib.Path, default=pathlib.Path("images/results.json"))
args = parser.parse_args()
if not 1 <= args.runs <= 20:
    parser.error("choose 1 to 20 runs")
results = []
for i in range(args.runs):
    command = [args.binary, args.kernel, args.initrd, str(args.mib), "pci=off rootfstype=ramfs cma=0"]
    proc = subprocess.run(command, timeout=60, capture_output=True)
    points = {}
    for line in proc.stderr.splitlines():
        if line.startswith(b"{"):
            point = json.loads(line)
            points[point["phase"].removeprefix("DROIDLESS:")] = point
    if proc.returncode or args.phase not in points or "done" not in points:
        sys.stderr.buffer.write(proc.stdout[-5000:] + proc.stderr)
        sys.exit("guest did not complete benchmark")
    results.append(points)
    print(json.dumps(points[args.phase]), flush=True)
summary = {
    "phase": args.phase, "guest_limit_mib": args.mib, "runs": args.runs,
    "median_rss_mib": statistics.median(r[args.phase]["host_rss_kib"] for r in results) / 1024,
    "median_pss_mib": statistics.median(r[args.phase]["host_pss_kib"] for r in results) / 1024,
    "max_peak_rss_mib": max(max(p["host_peak_rss_kib"], p["host_rss_kib"]) for r in results for p in r.values()) / 1024,
    "median_elapsed_ms": statistics.median(r[args.phase]["elapsed_ms"] for r in results),
}
print(json.dumps(summary))
args.out.write_text(json.dumps({"summary": summary, "boots": results}, indent=2) + "\n")

