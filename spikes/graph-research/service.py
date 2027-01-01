"""Disposable: `target serve` measured from outside.

    python3 -I service.py latency BINARY DATA THREADS REQUESTS WHATIF_REQUESTS
    python3 -I service.py refresh BINARY|image:NAME CATALOG.json THREADS MEMORY_MB idle|busy REFRESHES

`latency`: no catalog to refresh from, one request at a time on a connection of its own, as
`mise run bench` does.
`refresh`: a stand-in catalog of this script whose first entity changes at every refresh, so that
every refresh stores and analyses a new snapshot. MEMORY_MB 0 is no limit, and is the only value
for a binary. An image gets `--cpus THREADS`, a binary the whole machine: compare images with images.
GR_ENV=NAME=VALUE is given to the container. `busy` adds two clients: one asks what-ifs with betweenness, the other lists
targets and dossiers, without a pause. Peak: `VmHWM` of the process, and `memory.peak` of the
cgroup for a container, which counts the page cache too.
CATALOG.json: the entities of a catalog, one JSON object a line (`yaml2json.py`).
"""
import http.client, http.server, json, os, re, signal, socket, subprocess, sys, tempfile, threading, time, urllib.parse

def free_port():
    with socket.socket() as s:
        s.bind(("127.0.0.1", 0)); return s.getsockname()[1]

def get(port, path):
    start = time.monotonic()
    c = http.client.HTTPConnection("127.0.0.1", port, timeout=300)
    c.request("GET", path); r = c.getresponse(); body = r.read(); c.close()
    return (time.monotonic() - start) * 1e3, r.status, body

def status_kb(pid, key):
    for line in open(f"/proc/{pid}/status"):
        if line.startswith(key + ":"):
            return int(line.split()[1])

def wait_ready(port, alive):
    start = time.monotonic()
    while time.monotonic() - start < 300:
        try:
            if get(port, "/readyz")[1] == 200: return True
        except OSError: pass
        if not alive(): return False
        time.sleep(0.005)
    return False

def percentile(v, p):
    v = sorted(v); return v[max(-(-len(v) * p // 100), 1) - 1]

def routes(port):
    first = json.loads(get(port, "/api/v1/targets?limit=1")[2])
    ref = urllib.parse.quote(first["data"]["targets"][0]["ref"], safe="")
    return {"targets.limit=50": "/api/v1/targets?limit=50", "dossier": f"/api/v1/dossier?ref={ref}",
            "neighborhood.depth=2": f"/api/v1/graph/neighborhood?ref={ref}&depth=2",
            "whatif": f"/api/v1/whatif?remove={ref}",
            "whatif.recompute-betweenness": f"/api/v1/whatif?remove={ref}&recomputeBetweenness=true"}

def clean_env():
    return {k: v for k, v in os.environ.items() if not k.startswith("TARGET_")}

def latency(binary, data, threads, requests, whatifs):
    port = free_port()
    start = time.monotonic()
    p = subprocess.Popen([binary, "serve", "--listen", f"127.0.0.1:{port}", "--data-dir", data, "--threads", threads],
                         stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL, env=clean_env())
    try:
        assert wait_ready(port, lambda: p.poll() is None), "not ready"
        print(f"# {binary} on {data}, --threads {threads}; load {os.getloadavg()[0]:.2f}")
        print(f"serve.ready wall_ms={(time.monotonic()-start)*1e3:.1f} rss_kb={status_kb(p.pid,'VmRSS')} peak_rss_kb={status_kb(p.pid,'VmHWM')}", flush=True)
        for name, path in routes(port).items():
            n = int(whatifs if name.startswith("whatif") else requests)
            got = [get(port, path) for _ in range(n)]
            assert all(g[1] == 200 for g in got), name
            t = [g[0] for g in got]
            print(f"serve.{name} requests={n} p50_ms={percentile(t,50):.2f} p95_ms={percentile(t,95):.2f} max_ms={max(t):.2f} body_bytes={len(got[0][2])}", flush=True)
        print(f"serve.after-requests rss_kb={status_kb(p.pid,'VmRSS')} peak_rss_kb={status_kb(p.pid,'VmHWM')}")
    finally:
        p.terminate(); p.wait()

class Catalog(http.server.ThreadingHTTPServer):
    daemon_threads = True
    def __init__(self, path):
        self.full, self.short, self.kinds = [], [], []
        for i, line in enumerate(open(path)):
            e = json.loads(line); e["metadata"]["etag"] = f"e{i}"
            self.kinds.append(e["kind"].lower()); self.full.append(json.dumps(e, separators=(",", ":")).encode())
            self.short.append(json.dumps({"kind": e["kind"], "metadata": {k: e["metadata"][k] for k in ("name", "namespace", "etag")}}).encode())
        self.first, self.generation = json.loads(self.full[0]), 0
        super().__init__(("127.0.0.1", 0), Handler)

class Handler(http.server.BaseHTTPRequestHandler):
    def log_message(self, *_): pass
    def do_GET(self):
        s = self.server; q = urllib.parse.parse_qs(urllib.parse.urlsplit(self.path).query)
        if "cursor" in q:
            at, kinds = q["cursor"][0].split("|")
            at, kinds = int(at), set(kinds.split(",")) - {""}
        else:
            at, kinds = 0, {f.removeprefix("kind=").lower() for f in q.get("filter", [])}
            if kinds:
                s.generation += 1
                e = s.first; e["metadata"]["etag"] = f"g{s.generation}"; e["spec"]["lifecycle"] = f"generation-{s.generation}"
                s.full[0] = json.dumps(e).encode()
                s.short[0] = json.dumps({"kind": e["kind"], "metadata": {k: e["metadata"][k] for k in ("name", "namespace", "etag")}}).encode()
        rows = s.short if "fields" in q else s.full
        ix = range(len(rows)) if not kinds else [i for i, k in enumerate(s.kinds) if k in kinds]
        end = min(len(ix), at + int(q.get("limit", ["500"])[0]))
        info = json.dumps({"nextCursor": f"{end}|{','.join(sorted(kinds))}"} if end < len(ix) else {}).encode()
        body = b'{"items":[' + b",".join(rows[i] for i in ix[at:end]) + b'],"totalItems":%d,"pageInfo":%s}' % (len(ix), info)
        self.send_response(200); self.send_header("Content-Type", "application/json"); self.send_header("Content-Length", str(len(body))); self.end_headers()
        self.wfile.write(body)

def refresh(program, catalog_file, threads, memory, mode, refreshes):
    catalog = Catalog(catalog_file); threading.Thread(target=catalog.serve_forever, daemon=True).start()
    port, url, wanted = free_port(), f"http://127.0.0.1:{catalog.server_address[1]}", int(refreshes)
    args = ["serve", "--listen", f"127.0.0.1:{port}", "--threads", threads, "--catalog-url", url, "--refresh-interval", "1"]
    log = tempfile.TemporaryFile("w+"); container = None; pid = None
    with tempfile.TemporaryDirectory() as data:
        if program.startswith("image:"):
            os.chown(data, 65532, 65532); container = f"gr-service-{os.getpid()}"
            limit = ["--memory", f"{memory}m", "--memory-swap", f"{memory}m"] if int(memory) else []
            subprocess.run(["docker", "run", "-d", "--name", container, "--network", "host", "--read-only", "--cpus", threads, *limit,
                            "-e", "TARGET_CATALOG_TOKEN=stand-in", *(["-e", os.environ["GR_ENV"]] if "GR_ENV" in os.environ else []), "-v", f"{data}:/data", program[6:], *args], check=True, stdout=subprocess.DEVNULL)
            inspect = lambda f: subprocess.run(["docker", "inspect", "-f", f, container], capture_output=True, text=True).stdout.strip()
            pid = int(inspect("{{.State.Pid}}")); alive = lambda: os.path.exists(f"/proc/{pid}/status")
            cgroup = "/sys/fs/cgroup" + open(f"/proc/{pid}/cgroup").read().split("::")[1].strip()
            def logs():
                r = subprocess.run(["docker", "logs", container], capture_output=True, text=True)
                return re.sub(r"\x1b\[[0-9;]*m", "", r.stdout + r.stderr)
        else:
            p = subprocess.Popen([program, *args, "--data-dir", data], stdout=log, stderr=log, env=clean_env() | {"TARGET_CATALOG_TOKEN": "stand-in"})
            pid, alive, cgroup = p.pid, lambda: p.poll() is None, None
            logs = lambda: re.sub(r"\x1b\[[0-9;]*m", "", open(f"/proc/self/fd/{log.fileno()}").read())
        peaks = lambda: f"rss_kb={status_kb(pid,'VmRSS')} peak_rss_kb={status_kb(pid,'VmHWM')}" + (f" cgroup_peak_kb={int(open(cgroup+'/memory.peak').read())//1024}" if cgroup and os.path.exists(cgroup + '/memory.peak') else "")
        stop, served, refused = threading.Event(), [], []
        def client(paths):
            while not stop.is_set():
                for path in paths:
                    if stop.is_set(): return
                    try:
                        ms, status, _ = get(port, path); (served if status == 200 else refused).append(ms)
                    except OSError:
                        return
        try:
            print(f"# {program} on {os.path.basename(catalog_file)}, --threads {threads}, memory limit {memory} MB, {mode}, a refresh one second after the other" + (f", {os.environ['GR_ENV']}" if "GR_ENV" in os.environ else ""), flush=True)
            died = not wait_ready(port, alive); last = "never ready"
            if not died:
                last = peaks(); print(f"first-snapshot {last}", flush=True)
                if mode == "busy":
                    r = routes(port)
                    for paths in ([r["whatif.recompute-betweenness"]], [r["targets.limit=50"], r["dossier"]]):
                        threading.Thread(target=client, args=(paths,), daemon=True).start()
                deadline = time.monotonic() + 280
                while time.monotonic() < deadline:
                    if not alive(): died = True; break
                    try: last = peaks()
                    except (OSError, TypeError): died = True; break
                    if logs().count("promoted") >= wanted: break
                    time.sleep(0.5)
            stop.set(); text = logs()
            ms = [int(m) for m in re.findall(r"promoted.*?duration_ms\"?[=:](\d+)", text)]
            print(f"refreshes done={len(ms)} duration_ms={ms} requests_answered={len(served)} requests_refused={len(refused)}")
            if served: print(f"requests p50_ms={percentile(served,50):.1f} p95_ms={percentile(served,95):.1f} max_ms={max(served):.1f}")
            print(f"{'KILLED at ' if died else 'end '}{last}")
            if container: print("container", inspect("oom_killed={{.State.OOMKilled}} exit={{.State.ExitCode}} status={{.State.Status}}"))
            if not ms: print(text[-800:])
        finally:
            stop.set()
            if container: subprocess.run(["docker", "rm", "-f", container], stdout=subprocess.DEVNULL)
            else: p.terminate(); p.wait()

{"latency": latency, "refresh": refresh}[sys.argv[1]](*sys.argv[2:])
