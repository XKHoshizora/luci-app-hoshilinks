# SPDX-License-Identifier: GPL-3.0-only
"""Drive the real detached guard against a Unix-only, synthetic Mihomo API."""
import json
import os
from pathlib import Path
import shutil
import socketserver
import subprocess
import sys
import tempfile
import threading
import time
from http.server import BaseHTTPRequestHandler


class Core(BaseHTTPRequestHandler):
    def log_message(self, *_args):
        pass

    def answer(self, value, status=200):
        self.send_response(status)
        self.end_headers()
        self.wfile.write(json.dumps(value).encode())

    def do_GET(self):
        if self.path == "/proxies/HoshiLinks":
            self.answer({"type": "Selector", "all": ["Fixture"], "now": "Fixture"})
        elif self.path == "/providers/proxies/HoshiFeed":
            self.answer({"proxies": [{"name": "Fixture", "type": "Vless"}]})
        elif self.path.startswith("/dns/query?"):
            self.answer({"Status": 2} if self.server.fail == "dns" else {"Status": 0, "Answer": [{"type": 1}]})
        elif "/healthcheck?" in self.path:
            self.answer({} if self.server.fail == "proxy" else {"delay": 42})
        else:
            self.answer({}, 404)

    def do_PUT(self):
        if self.path != "/configs?force=false":
            return self.answer({}, 400)
        payload = json.loads(self.rfile.read(int(self.headers["content-length"])))
        self.server.config = json.loads(payload["payload"])
        reject = self.server.fail == "apply" and self.server.config["tun"]["mtu"] == 1320
        self.answer({}, 400 if reject else 200)


def verify(root, core):
    def call(op, ok=True, **args):
        result = subprocess.run([root / "hlctl"], timeout=6, capture_output=True,
                                input=json.dumps(dict(op=op, rev=0, **args)).encode(),
                                env=dict(os.environ, HOSHILINKS_TEST_CORE=shutil.which("true")))
        value = json.loads(result.stdout)
        assert value["ok"] == ok, (op, value.get("error"))
        return value.get("data")

    def wait(phase, limit=6):
        end = time.monotonic() + limit
        while time.monotonic() < end:
            status = call("advancedProgress")
            if status and status["phase"] == phase:
                return status
            time.sleep(.12)
        raise AssertionError((phase, status and status["phase"]))

    template = root / "router.json"
    before = call("advancedInfo")["current"]
    original = template.read_bytes()
    next_values = dict(before, mtu=1320, stack="mixed", dns=["tls://dns.google"])
    flag = root / "run-test" / "active"
    flag.unlink()
    call("advancedCheck", False)
    call("advancedTry", False, before=before, settings=next_values)
    assert call("advancedInfo")["current"] == before
    flag.touch()
    store = root / "store.json"
    store.write_text(json.dumps(dict(rev=0, seq=0, local=[], feeds=[], rules=[], labels={}, hidden={},
                                     metered={"Fixture": "HoshiFeed"})))
    call("advancedCheck", False)
    call("advancedTry", False, before=before, settings=next_values)
    store.unlink()
    assert call("advancedCheck")["passed"]
    call("advancedTry", False, before=next_values, settings=before)
    call("advancedTry", False, before=before, settings=dict(before, mtu=1279))
    call("advancedTry", False, before=before, settings=before)
    assert not (root / "advanced-backup.json").exists()
    for failure in ("dns", "proxy", "apply", "cancel", "backup"):
        core.fail = failure
        a = call("advancedTry", before=before, settings=next_values)
        if failure in ("cancel", "backup"):
            status = wait("confirm")
            assert 0 < status["remaining"] <= 60
            assert template.read_bytes() == original and core.config["tun"]["mtu"] == 1320
            call("advancedKeep", False, id="stale", browser=True)
            call("advancedKeep", False, id=a["id"])
            call("advancedTry", False, before=before, settings=next_values)
            call("select", False, id="Fixture")
            if failure == "backup":
                (root / "advanced-backup.json").mkdir()
                call("advancedKeep", id=a["id"], browser=True)
            else:
                call("advancedUndo", id=a["id"])
        assert wait("rolledBack")["id"] == a["id"]
        if failure == "backup":
            (root / "advanced-backup.json").rmdir()
        assert template.read_bytes() == original and core.config["tun"]["mtu"] == before["mtu"]
        assert not (root / "advanced-backup.json").exists()
        print("restored after", failure, flush=True)
    core.fail = None
    for src, dest in [(before, next_values), (next_values, before)]:
        a = call("advancedTry", before=src, settings=dest)
        wait("confirm")
        call("advancedKeep", id=a["id"], browser=True)
        assert wait("saved")["id"] == a["id"]
        book = call("advancedInfo")
        assert book["current"] == dest and book["backup"]["settings"] == src
        assert json.loads(template.read_bytes())["dns"]["nameserver-policy"] == {"local": "system"}
        assert (root / "advanced-backup.json").stat().st_mode & 0o077 == 0
        assert "fixture-secret" not in json.dumps(book)
        assert "fixture-secret" not in (root / "advanced-backup.json").read_text()
        call("advancedKeep", False, id=a["id"], browser=True)
    print("confirmed and restored the previous settings", flush=True)
    backup = root / "advanced-backup.json"
    saved_backup = backup.read_bytes()
    (root / "router.pending").mkdir()
    a = call("advancedTry", before=before, settings=next_values)
    wait("confirm")
    call("advancedKeep", id=a["id"], browser=True)
    assert wait("rolledBack")["id"] == a["id"]
    assert call("advancedInfo")["current"] == before and backup.read_bytes() == saved_backup
    (root / "router.pending").rmdir()
    print("failed final write preserved previous backup", flush=True)
    # Emulate an abrupt service interruption, with only RAM state left behind.
    run = root / "run-test"
    interrupted = dict(id="789", deadline=1, rev=0, previous=dict(at=1, settings=before),
                       candidate=next_values, node="Fixture", provider="HoshiFeed", phase="confirm")
    (run / "advanced-trial.json").write_text(json.dumps(interrupted))
    (run / "advanced-789.vote").write_text("keep")
    subprocess.run([root / "hlctl", "prepare"], check=True, capture_output=True, timeout=5)
    assert wait("rolledBack")["id"] == "789"
    assert call("advancedInfo")["current"] == before
    assert not (run / "advanced-789.vote").exists()
    assert json.loads((run / "runtime.json").read_bytes())["tun"]["mtu"] == before["mtu"]
    print("service restart discarded an interrupted trial", flush=True)
    if "--expiry" in sys.argv:
        a = call("advancedTry", before=before, settings=next_values)
        wait("confirm")
        time.sleep(61)
        assert wait("rolledBack")["id"] == a["id"]
        assert core.config["tun"]["mtu"] == before["mtu"]
        assert call("advancedInfo")["current"] == before
        print("unattended timeout reverted successfully", flush=True)


def main():
    with tempfile.TemporaryDirectory(dir="/tmp", prefix="hl-guard-") as d:
        root = Path(d)
        shutil.copy2(sys.argv[1], root / "hlctl")
        run = root / "run-test"
        run.mkdir()
        (run / "active").touch()
        (root / "router.json").write_text(json.dumps({
            "proxy-groups": [{"type": "select", "name": "HoshiLinks", "use": ["HoshiFeed"]}],
            "proxy-providers": {"HoshiFeed": {"url": "fixture-secret"}},
            "tun": {"mtu": 1400, "stack": "gvisor"},
            "dns": {"nameserver": ["https://dns.google/dns-query"], "nameserver-policy": {"local": "system"}},
        }))
        with socketserver.UnixStreamServer(str(run / "control.sock"), Core) as core:
            core.fail = None
            thread = threading.Thread(target=core.serve_forever, daemon=True)
            thread.start()
            try:
                verify(root, core)
            finally:
                core.shutdown()


if __name__ == "__main__":
    main()
