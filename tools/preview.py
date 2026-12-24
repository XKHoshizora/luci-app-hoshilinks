# SPDX-License-Identifier: GPL-3.0-only
"""Loopback-only, read-only preview with synthetic data and no LuCI connection."""
from __future__ import annotations

import argparse
from http.server import BaseHTTPRequestHandler, HTTPServer
from package import ROOT, render


def preview(empty: bool = False) -> bytes:
    html = render().replace("<%=pcdata(back)%>", "#nodes")
    html = html.replace("<%=pcdata(dest)%>", "").replace("<%=pcdata(csrf)%>", "")
    first = html.index("async function api(")
    last = html.index("const filter=", first)
    mock = (ROOT / "tools/demo.js").read_text()
    html = html[:first] + "const demoEmpty=" + str(empty).lower() + ";\n" + mock + "\n" + html[last:]
    html = html.replace('id="back">返回 LuCI', 'id="back">离线演示')
    html = html.replace("返回 LuCI", "离线演示").replace("ic('back')", "ic('info')")
    html = html.replace("if(changed||force)render()", "if(!samples.length&&state.active)seedDemo();if(changed||force)render()")
    if "<%" in html or "fetch(" in html:
        raise ValueError("Refusing a demo containing dynamic network calls or LuCI variables")
    return html.encode()


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--port", type=int, default=8765)
    parser.add_argument("--empty", action="store_true")
    args = parser.parse_args()
    body = preview(args.empty)

    class Preview(BaseHTTPRequestHandler):
        def log_message(self, *_args):
            pass

        def do_GET(self):
            if self.path != "/":
                return self.send_error(404)
            self.send_response(200)
            self.send_header("Content-Type", "text/html; charset=utf-8")
            self.send_header("Cache-Control", "no-store")
            self.send_header("Content-Length", str(len(body)))
            self.send_header("Content-Security-Policy", "default-src 'none'; script-src 'unsafe-inline'; "
                             "style-src 'unsafe-inline'; base-uri 'none'; form-action 'none'; frame-ancestors 'none'")
            self.end_headers()
            self.wfile.write(body)

    with HTTPServer(("localhost", args.port), Preview) as server:
        print(f"Read-only preview at http://localhost:{server.server_port}/ • Ctrl+C to quit", flush=True)
        try:
            server.serve_forever()
        except KeyboardInterrupt:
            pass


if __name__ == "__main__":
    main()
