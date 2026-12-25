# SPDX-License-Identifier: GPL-3.0-only
import hashlib
import json
from pathlib import Path
import shutil
import subprocess
import sys
import tarfile
import tempfile
import unittest

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / "tools"))
import package
import preview


class BundleTest(unittest.TestCase):
    def test_empty_template(self):
        config = package.profile()
        self.assertEqual(config["proxy-providers"], {})
        self.assertEqual(config["proxy-groups"][0]["use"], [])
        self.assertEqual(config["rules"], ["MATCH,HoshiLinks"])
        self.assertFalse(config["allow-lan"])
        self.assertFalse(config["tun"]["auto-route"])
        self.assertEqual(config["external-controller-unix"], "control.sock")
        self.assertFalse(set(config) & {"external-controller", "mixed-port", "port", "socks-port"})

    def test_standalone_views(self):
        prod = package.render()
        self.assertEqual(prod.count("function renderGraph("), 1)
        self.assertIn("pcdata(csrf)", prod)
        self.assertNotIn("demoState", prod)
        self.assertIn("function showAdvanced()", prod)
        self.assertIn("function advTrialView()", prod)
        self.assertIn("function clientProbe()", prod)
        self.assertIn("credentials:'omit'", prod)
        self.assertIn("referrerPolicy:'no-referrer'", prod)
        self.assertIn(".advWrap", prod)
        self.assertIn("advancedInfo", preview.preview().decode())
        self.assertNotIn("script src=", prod)
        for html in (prod, preview.preview().decode(), preview.preview(True).decode()):
            js = html.split("<script>")[1].split("</script>")[0]
            subprocess.run(["node", "--check"], input=js.encode(), check=True)
        self.assertNotIn(b"fetch(", preview.preview())
        self.assertNotIn(b"pcdata", preview.preview())

    def test_scripts(self):
        for p in (ROOT / "service").iterdir():
            if p.is_file():
                subprocess.run(["sh", "-n", p], check=True)
        policy = package.policy()
        self.assertNotIn("@SPECIAL_NETWORKS@", policy)
        self.assertNotIn("route flush", policy)
        subprocess.run(["sh", "-n"], input=policy.encode(), check=True)
        for script in (ROOT / "ui").glob("*.js"):
            subprocess.run(["node", "--check", script], check=True)
        luac = shutil.which("luac5.1") or shutil.which("luac")
        if luac:
            subprocess.run([luac, "-p", ROOT / "luci/hoshilinks.lua"], check=True)

    def test_allowlisted_reproducible_archive(self):
        expected = {"hlctl", "hoshilinks.htm", "hoshilinks.lua", "router.json", "policy",
                    "LICENSE", "VERSION", "run", "fw-include", "hoshilinks.init", "install.sh", "manifest"}
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            exe = root / "stand-in"
            exe.write_bytes(b"invalid")
            with self.assertRaises(ValueError):
                package.files(exe)
            exe.write_bytes(b"\x7fELF\x02\x01" + bytes(12) + b"\xb7\x00")
            (root / "store.json").write_text("not for packaging")
            bundle = package.files(exe)
            self.assertEqual(set(bundle), expected)
            self.assertEqual(json.loads(bundle["router.json"]), package.profile())
            tar1 = package.archive(bundle, root / "a")
            tar2 = package.archive(bundle, root / "b")
            self.assertEqual(tar1.read_bytes(), tar2.read_bytes())
            with tarfile.open(tar1) as reader:
                for item in reader:
                    self.assertTrue(item.isfile() and item.mode & 0o077 == 0)
                    self.assertEqual(item.name.split("/")[:-1], [package.NAME])
                    self.assertIn(Path(item.name).name, expected)
            for line in bundle["manifest"].decode().splitlines():
                digest, name = line.split()
                self.assertEqual(hashlib.sha256(bundle[name]).hexdigest(), digest)


if __name__ == "__main__":
    unittest.main()
