"""Disposable: wall time and peak memory of every command of one `target` binary.

    python3 -I commands.py BINARY DATA CATALOG RUNS [COMMAND,COMMAND]

One process per run, its standard output read through a pipe and hashed. Prints the shortest and
the longest wall time, the largest peak resident set (`ru_maxrss` of the child) and the SHA-256
of the output, so that two binaries or two thread counts can be compared.
"""
import hashlib, json, os, subprocess, sys, tempfile, time

binary, data, catalog, runs = sys.argv[1], sys.argv[2], sys.argv[3], int(sys.argv[4])
only = sys.argv[5].split(",") if len(sys.argv) > 5 else None

def once(args):
    start = time.monotonic()
    p = subprocess.Popen([binary, *args], stdout=subprocess.PIPE, stderr=subprocess.PIPE)
    digest, size = hashlib.sha256(), 0
    while chunk := p.stdout.read(1 << 20):
        digest.update(chunk); size += len(chunk)
    error = p.stderr.read()
    _, status, usage = os.wait4(p.pid, 0)
    ms = (time.monotonic() - start) * 1e3
    p.returncode = status
    if status:
        sys.exit(f"{args}: {error.decode()[-400:]}")
    return ms, usage.ru_maxrss, size, digest.hexdigest()[:12]

def measure(name, args):
    if only and not any(name.startswith(o) for o in only):
        return
    got = [once(args() if callable(args) else args) for _ in range(runs)]
    print(f"{name} min_ms={min(g[0] for g in got):.1f} max_ms={max(g[0] for g in got):.1f} "
          f"peak_rss_kb={max(g[1] for g in got)} output_bytes={got[0][2]} sha256={got[0][3]}", flush=True)

on = ["--data-dir", data, "--format", "json"]
top = json.loads(subprocess.run([binary, "targets", *on], capture_output=True, check=True).stdout)
target = top["data"]["targets"][0]["ref"]
drafted = next(t["ref"] for t in top["data"]["targets"] if t["kind"] != "api" and any(l["id"] == "potential-spof" for l in t["labels"]))
ids = [i for i in os.listdir(os.path.join(data, "snapshots"))]
print(f"# {binary} on {data}: {target}; load {os.getloadavg()[0]:.2f}")
with tempfile.TemporaryDirectory() as tmp:
    n = iter(range(99))
    measure("ingest", lambda: ["ingest", "--from-file", catalog, "--data-dir", f"{tmp}/{next(n)}"])
measure("coverage", ["coverage", *on])
for threads in "124":
    measure(f"targets.threads={threads}", ["targets", "--threads", threads, *on])
measure("dossier", ["dossier", target, *on])
measure("whatif", ["whatif", "--remove", target, *on])
measure("whatif.recompute-betweenness", ["whatif", "--remove", target, "--recompute-betweenness", *on])
if len(ids) > 1:
    a, b = sorted(i.removesuffix(".json") for i in ids)[:2]
    measure("diff", ["diff", a, b, *on])
measure("proposal.draft", ["proposal", "draft", drafted, "--data-dir", data])
