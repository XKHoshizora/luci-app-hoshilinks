# SPDX-License-Identifier: GPL-3.0-only
"""Build a source-only project into an offline bundle for one supported router."""
from __future__ import annotations

import argparse
import gzip
import hashlib
import io
import ipaddress
import json
import os
from pathlib import Path
import subprocess
import tarfile
import tomllib

ROOT = Path(__file__).resolve().parents[1]
TARGET = "aarch64-unknown-linux-musl"
VERSION = tomllib.loads((ROOT / "Cargo.toml").read_text())["package"]["version"]
NAME = f"luci-app-hoshilinks-{VERSION}-{TARGET}"
JS = ("common", "chart", "stats", "views", "manual", "dialogs", "advanced")


def render() -> str:
    html = (ROOT / "luci/hoshilinks.htm").read_text()
    css = (ROOT / "ui/style.css").read_text() + "\n" + (ROOT / "ui/advanced.css").read_text() + "\n"
    js = "\n;\n".join((ROOT / f"ui/{name}.js").read_text() for name in JS)
    # Bind events only after every view and action handler is defined.
    js += "\n\n;\n" + (ROOT / "ui/actions.js").read_text()
    if "<%" in css + js or "</script>" in js or "</style>" in css:
        raise ValueError("Unexpected template delimiter")
    for kind, content in (("CSS", css), ("JS", js)):
        placeholder = f"/* PANEL_{kind} */"
        if html.count(placeholder) != 1:
            raise ValueError("UI template is incomplete")
        html = html.replace(placeholder, content)
    return html


def profile() -> dict:
    # No default server. hlctl composes this template with the local node store.
    return {
        "mode": "rule", "allow-lan": False, "log-level": "silent", "ipv6": True,
        "find-process-mode": "off", "external-controller-unix": "control.sock",
        "profile": {"store-selected": True}, "proxy-providers": {},
        "proxy-groups": [{"name": "HoshiLinks", "type": "select", "use": []}],
        "rules": ["MATCH,HoshiLinks"],
        "dns": {
            "enable": True, "enhanced-mode": "redir-host", "ipv6": True,
            "respect-rules": True,
            "nameserver": ["https://dns.google/dns-query", "https://cloudflare-dns.com/dns-query"],
            "proxy-server-nameserver": ["system"],
            "nameserver-policy": {"+.lan": "system", "+.local": "system", "+.arpa": "system",
                                  "console.gl-inet.com": "system"},
        },
        "tun": {
            "enable": True, "device": "hl-tun", "stack": "gvisor", "mtu": 1500,
            "auto-route": False, "auto-redirect": False, "auto-detect-interface": False,
            "dns-hijack": ["any:53", "tcp://any:53"],
        },
    }


def policy() -> str:
    # The destinations are documentation-only networks (RFC 5737 and RFC 3849).
    # They are intercepted inside the TUN, never used as public resolvers.
    doc4 = ipaddress.IPv4Network((bytes([192, 0, 2, 0]), 24))
    doc6 = ipaddress.IPv6Network("2001:db8::/32")
    # RFC 6890 local, shared, loopback, link-local, multicast and reserved space.
    ranges = (("0", 8), ("10", 8), ("100.64", 10), ("127", 8), ("169.254", 16),
              ("172.16", 12), ("192.168", 16), ("224", 4), ("240", 4))
    bypass = [ipaddress.IPv4Network((prefix + ".0" * (3 - prefix.count(".")), bits))
              for prefix, bits in ranges]
    settings = [
        f"dns4='{doc4[53]}'", f"dns6='{doc6[53]}'", "global6='2000::/3'",
        "bypass4='" + " ".join(str(net) for net in bypass) + "'",
    ]
    source = (ROOT / "service/policy").read_text()
    if source.count("# @SPECIAL_NETWORKS@") != 1:
        raise ValueError("Missing network configuration placeholder")
    return source.replace("# @SPECIAL_NETWORKS@", "\n".join(settings))


def files(binary: Path) -> dict[str, bytes]:
    payload = binary.read_bytes()
    if not (payload.startswith(b"\x7fELF\x02\x01") and payload[18:20] == b"\xb7\x00"):
        raise ValueError("Expected a little-endian AArch64 ELF")
    bundle = {
        "hlctl": payload,
        "hoshilinks.htm": render().encode(),
        "hoshilinks.lua": (ROOT / "luci/hoshilinks.lua").read_bytes(),
        "router.json": (json.dumps(profile(), indent=2) + "\n").encode(),
        "policy": policy().encode(),
        "LICENSE": (ROOT / "LICENSE").read_bytes(),
        "VERSION": (VERSION + "\n").encode(),
    }
    for name in ("run", "fw-include", "hoshilinks.init", "install.sh"):
        bundle[name] = (ROOT / "service" / name).read_bytes()
    bundle["manifest"] = "".join(
        f"{hashlib.sha256(data).hexdigest()}  {name}\n" for name, data in sorted(bundle.items())
    ).encode()
    return bundle


def archive(bundle: dict[str, bytes], dest: Path) -> Path:
    dest.mkdir(parents=True, exist_ok=True)
    out = dest / (NAME + ".tar.gz")
    # Explicit entries only. Never package working directories, git metadata or credentials.
    executable = {"hlctl", "run", "policy", "fw-include", "hoshilinks.init", "install.sh"}
    with out.open("wb") as raw, gzip.GzipFile(filename="", mode="wb", fileobj=raw, mtime=0) as gz:
        with tarfile.open(mode="w", fileobj=gz) as tar:
            for filename, data in sorted(bundle.items()):
                entry = tarfile.TarInfo(f"{NAME}/{filename}")
                entry.size = len(data)
                entry.mode = 0o700 if filename in executable else 0o600
                tar.addfile(entry, io.BytesIO(data))
    digest = hashlib.sha256(out.read_bytes()).hexdigest()
    (dest / (out.name + ".sha256")).write_text(f"{digest}  {out.name}\n")
    return out


def release_environment() -> dict[str, str]:
    """Keep local filesystem paths out of panic locations in distributed ELFs."""
    env = os.environ.copy()
    flags = env.get("CARGO_ENCODED_RUSTFLAGS")
    parts = flags.split("\x1f") if flags else env.get("RUSTFLAGS", "").split()
    paths = [(Path.home(), "/build/home"),
             (Path(env.get("CARGO_HOME", Path.home() / ".cargo")), "/build/cargo"),
             (ROOT, "/build/hoshilinks")]
    for base, label in paths:
        if base.is_absolute() and len(base.parts) > 1:
            parts.append(f"--remap-path-prefix={base}={label}")
    env["CARGO_ENCODED_RUSTFLAGS"] = "\x1f".join(parts)
    return env


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--out", type=Path, default=ROOT / "dist")
    args = parser.parse_args()
    os.umask(0o077)
    os.chdir(ROOT)
    subprocess.run(["cargo", "build", "--locked", "--release", "--target", TARGET],
                   check=True, env=release_environment())
    target = Path(os.environ.get("CARGO_TARGET_DIR", ROOT / "target"))
    bundle = files(target / TARGET / "release" / "hlctl")
    for path in (Path.home(), ROOT):
        if len(path.parts) > 1 and os.fsencode(str(path) + os.sep) in bundle["hlctl"]:
            raise ValueError("Local build path in binary. Review compiler path remapping.")
    out = archive(bundle, args.out.resolve())
    print("Created", out.name, "and its SHA-256 checksum.")


if __name__ == "__main__":
    main()
