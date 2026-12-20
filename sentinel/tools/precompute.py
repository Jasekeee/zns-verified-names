#!/usr/bin/env python3
"""Precompute everything ZNS Sentinel shows, with the real zns-verifier.

Read-only. Nothing on the site is computed in the browser: it only displays
the JSON written here.

1. Registry: `zns-verifier verify --json` syncs the mainnet registry from the
   chain (pinned registry viewing key) and audits the public name server.
   With --cross-check, every Name Note transaction and the verified block's
   hash are fetched from two other lightwalletd servers and must match.
   `zns-verifier resolve <name> --json` gives each name's chain record.
   Per-transaction verdicts of the two admission checks are read from the
   verifier's own database (table transition_checks).
2. Attack Lab: a local lying name server (this file, LyingServer) copies the
   real public list and lies in one of three ways; the real verifier is run
   against it for every name:
   - substitute: the name points to a synthetic attacker address;
   - replay: the name points to its previous on-chain address (only names
     whose address really changed on chain have one);
   - fake: the server invents "<name>official", which the chain never saw.
   The attacker address is synthetic on purpose: it is not anybody's wallet.

Usage (repository root, after `cargo build --release` in zns-verifier/):
    python3 sentinel/tools/precompute.py
"""
import concurrent.futures
import datetime
import http.server
import json
import os
import sqlite3
import subprocess
import threading
import urllib.request

HERE = os.path.dirname(os.path.abspath(__file__))
SITE = os.path.dirname(HERE)
ROOT = os.path.dirname(SITE)
ZV = os.path.join(ROOT, "zns-verifier")
BIN = os.environ.get("BIN", os.path.join(ZV, "target/release/zns-verifier"))
NET = os.environ.get("NET", "mainnet")
DB = os.environ.get("DB", os.path.join(ZV, f".run/sentinel-{NET}.sqlite"))
DATA = os.path.join(SITE, "data")
PORT = int(os.environ.get("PORT", "8093"))
# --cross-check servers: every Name Note transaction and the verified block's
# hash must match on each of them (zns-verifier refuses otherwise).
CROSS_CHECK = os.environ.get(
    "CROSS_CHECK", "https://zec.rocks:443 https://us.zec.stardust.rest:443").split()
ATTACKER = "u1simulatedattackeraddress0notarealwallet0doesnotexist"
EXPLORER = {"mainnet": "https://mainnet.zcashexplorer.app/transactions/",
            "testnet": "https://testnet.zcashexplorer.app/transactions/"}


def now():
    return datetime.datetime.now(datetime.timezone.utc).replace(microsecond=0).isoformat()


def cli(*args, sync=False):
    cmd = [BIN, "--network", NET, "--db", DB] + ([] if sync else ["--no-sync"]) + list(args)
    p = subprocess.run(cmd, capture_output=True, text=True, timeout=3600)
    out = p.stdout.strip()
    return p.returncode, (json.loads(out) if out.startswith("{") else None), p.stderr.strip()


def rpc(url, method, params=None):
    body = {"jsonrpc": "2.0", "id": 1, "method": method}
    if params is not None:
        body["params"] = params
    req = urllib.request.Request(url, json.dumps(body).encode(), {"content-type": "application/json",
                                                                 "user-agent": "zns-sentinel"})
    with urllib.request.urlopen(req, timeout=60) as r:
        return json.load(r)["result"]


def public_list(url):
    status = rpc(url, "status")
    records, page = [], 0
    while True:
        chunk = rpc(url, "resolve", ["", 100, page * 100])
        records += chunk
        if len(chunk) < 100:
            return status, records
        page += 1


class LyingServer(http.server.ThreadingHTTPServer):
    """POST /<scenario>/<name>: the real list with one lie in it."""

    def __init__(self, status, records, history):
        super().__init__(("127.0.0.1", PORT), Handler)
        self.status, self.records, self.history = status, records, history

    def served(self, scenario, name):
        out = [dict(r) for r in self.records]
        if scenario == "substitute":
            for r in out:
                if r["name"] == name:
                    r["address"] = ATTACKER
        elif scenario == "replay":
            old = self.history.get(name)
            for r in out:
                if r["name"] == name and old:
                    r.update(old)
        elif scenario == "fake":
            out.append({"name": name + "official", "address": ATTACKER, "txid": "00" * 32,
                        "height": self.status.get("synced_height", 0), "last_action": "claim",
                        "expires_at": "none"})
        return out


class Handler(http.server.BaseHTTPRequestHandler):
    def log_message(self, *a):
        pass

    def handle(self):
        try:
            super().handle()
        except (BrokenPipeError, ConnectionResetError):
            pass  # the verifier gave up on a slow answer; it retries

    def do_POST(self):
        _, scenario, name = self.path.split("/", 2)
        req = json.loads(self.rfile.read(int(self.headers["content-length"])))
        if req["method"] == "status":
            result = self.server.status
        else:
            _, limit, offset = req["params"]
            result = self.server.served(scenario, name)[offset:offset + limit]
        body = json.dumps({"jsonrpc": "2.0", "id": req.get("id", 1), "result": result}).encode()
        self.send_response(200)
        self.send_header("content-type", "application/json")
        self.send_header("content-length", str(len(body)))
        self.end_headers()
        self.wfile.write(body)


def txid_hex(blob):
    return bytes(blob)[::-1].hex()


def history_and_checks():
    c = sqlite3.connect(DB)
    checks = {}
    for txid, name, action, height, engine, zv in c.execute(
            "select txid, name, action, height, engine, zns_verify from transition_checks"):
        checks[txid_hex(txid)] = {"engine": bool(engine), "zns_verify": bool(zv)}
    history = {}
    for name, in c.execute("select name from name_events group by name having count(distinct ua) > 1"):
        rows = c.execute("select height, action, ua, expires_at, txid from name_events where name=? "
                         "order by height", (name,)).fetchall()
        h, action, ua, exp, txid = rows[-2]  # the record before the current one
        history[name] = {"address": ua, "height": h, "last_action": action, "expires_at": exp,
                         "txid": txid_hex(txid) if isinstance(txid, bytes) else txid}
    return checks, history


def slim(answer):
    """Keep what the site shows; drop nothing that changes the verdict."""
    return answer


def main():
    os.makedirs(DATA, exist_ok=True)
    xc = [a for url in CROSS_CHECK for a in ("--cross-check", url)]
    code, audit, err = cli(*xc, "verify", "--json", sync=True)
    assert audit is not None, f"verify failed ({code}): {err[-300:]}"
    cross = audit.get("cross_check")
    assert cross and cross["agrees"], f"cross-check did not pass: {json.dumps(audit)[:600]}"
    checked_at = now()
    status, served = public_list(audit["resolver"])
    checks, history = history_and_checks()
    names = sorted(r["name"] for r in served)
    entries = {e["name"]: e for e in audit["entries"]}

    def resolve_plain(n):
        return n, cli("resolve", n, "--json")

    with concurrent.futures.ThreadPoolExecutor(8) as pool:
        plain = dict(pool.map(resolve_plain, names))
    registry = []
    for n in names:
        rc, ans, _ = plain[n]
        rec = {"name": n, "chain": ans if rc == 0 else None,
               "resolver_status": entries.get(n, {}).get("status", "missing")}
        if ans and ans.get("txid") in checks:
            rec["two_checks"] = checks[ans["txid"]]
        registry.append(rec)

    server = LyingServer(status, served, history)
    threading.Thread(target=server.serve_forever, daemon=True).start()
    base = f"http://127.0.0.1:{PORT}"

    def attack(job):
        scenario, n = job
        lookup = n + "official" if scenario == "fake" else n
        for _ in range(5):  # the verifier answers from the chain if the server times out;
            rc, ans, err = cli("resolve", lookup, "--resolver", f"{base}/{scenario}/{n}", "--json")
            if not (rc == 0 and ans and ans.get("resolver_agrees") is None):
                break  # the server was consulted (or the run refused)
        lie = next((r for r in server.served(scenario, n) if r["name"] == lookup), None)
        return scenario, n, {"server_response": lie, "exit_code": rc, "verifier": slim(ans),
                             "stderr": err[-300:] if ans is None else None}

    jobs = [("substitute", n) for n in names] + [("fake", n) for n in names] + \
           [("replay", n) for n in names if n in history]
    attacks = {}
    with concurrent.futures.ThreadPoolExecutor(4) as pool:
        for scenario, n, res in pool.map(attack, jobs):
            attacks.setdefault(n, {})[scenario] = res
    server.shutdown()

    counts = {"names": len(names),
              "verified": sum(1 for e in audit["entries"] if e["status"] == "verified"),
              "alarms": sum(1 for e in audit["entries"]
                            if e["status"] not in ("verified", "ahead_of_local_sync")),
              "pending": sum(1 for e in audit["entries"] if e["status"] == "ahead_of_local_sync")}
    meta = {"network": NET, "checked_at": checked_at, "verified_to": audit["local_height"],
            "resolver": audit["resolver"], "resolver_height": audit["resolver_height"],
            "viewing_key_matches_pinned": audit["viewing_key_matches_pinned"],
            "transitions_checked": audit["transitions_checked"],
            "disputed": audit["disputed"], "counts": counts,
            "explorer_tx_url": EXPLORER[NET], "attacker_address": ATTACKER,
            "replay_names": sorted(history), "tool": "zns-verifier",
            "cross_check": {k: cross[k] for k in ("servers", "height", "block_hash", "transactions", "agrees")},
            "source_commit": subprocess.run(["git", "-C", ROOT, "rev-parse", "HEAD"],
                                            capture_output=True, text=True).stdout.strip()}
    for fname, obj in (("meta.json", meta), ("registry.json", registry), ("attacks.json", attacks)):
        with open(os.path.join(DATA, fname), "w", encoding="utf-8") as f:
            json.dump(obj, f, separators=(",", ":"))
    blocked = sum(1 for a in attacks.values() for r in a.values() if r["exit_code"] == 1)
    total = sum(len(a) for a in attacks.values())
    print(f"checked_at {checked_at} block {meta['verified_to']} names {counts} "
          f"attacks blocked {blocked}/{total}")


if __name__ == "__main__":
    main()
