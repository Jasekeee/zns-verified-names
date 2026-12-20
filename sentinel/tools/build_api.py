#!/usr/bin/env python3
"""Write ZNS Sentinel's read-only API from the saved zns-verifier report.

No new verification happens here: every value is copied from data/*.json,
which tools/precompute.py wrote by running the real zns-verifier.

Output (static files, served as-is by GitHub Pages):
  api/v1/index.json          snapshot metadata and every name with its record
  api/v1/names/<name>.json   one proof per name (also the site's "Download proof")
"""
import json
import os
import shutil

SITE = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
DATA = os.path.join(SITE, "data")
OUT = os.path.join(SITE, "api", "v1")
REPO = "https://github.com/Jasekeee/zns-verified-names"


def load(name):
    with open(os.path.join(DATA, name), encoding="utf-8") as f:
        return json.load(f)


def main():
    meta = load("meta.json")
    registry = [r for r in load("registry.json") if r.get("chain")]
    snapshot = {
        "network": meta["network"],
        "block": meta["verified_to"],
        "checked_at": meta["checked_at"],
        "name_server": meta["resolver"],
        "registry_key_matches_pinned": meta["viewing_key_matches_pinned"],
        "name_note_transactions": meta["transitions_checked"],
        "disputed": meta["disputed"],
        "cross_check": meta.get("cross_check"),
        "produced_by": "zns-verifier (" + REPO + ")",
        "note": ("A saved snapshot, not a live lookup. Values are what zns-verifier found "
                 "at this block. To check the chain yourself, run zns-verifier."),
    }
    if os.path.isdir(OUT):
        shutil.rmtree(OUT)
    os.makedirs(os.path.join(OUT, "names"))
    index = []
    for r in registry:
        c = r["chain"]
        record = {k: c.get(k) for k in ("address", "last_action", "height", "txid",
                                         "claimed_at", "expires_at")}
        proof = {
            "schema": "zns-sentinel.proof/v1",
            "name": r["name"] + ".zec",
            "record": record,
            "safe_to_pay": c.get("safe_to_pay"),
            "admission_checks": {
                "zns_resolver_engine": (r.get("two_checks") or {}).get("engine"),
                "zns_verify_authorized_transition": (r.get("two_checks") or {}).get("zns_verify"),
            },
            "name_server_status": r.get("resolver_status"),
            "explorer": meta["explorer_tx_url"] + c["txid"],
            "snapshot": snapshot,
        }
        with open(os.path.join(OUT, "names", r["name"] + ".json"), "w", encoding="utf-8") as f:
            json.dump(proof, f, indent=2)
        index.append({"name": r["name"], **record,
                      "checks_agree": (r.get("two_checks") or {}).get("engine") is True
                      and (r.get("two_checks") or {}).get("zns_verify") is True})
    with open(os.path.join(OUT, "index.json"), "w", encoding="utf-8") as f:
        json.dump({"snapshot": snapshot, "count": len(index), "names": index}, f,
                  separators=(",", ":"))
    print(f"api/v1: {len(index)} names, snapshot block {meta['verified_to']}")


if __name__ == "__main__":
    main()
