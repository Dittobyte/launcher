# SPDX-License-Identifier: GPL-3.0-or-later
"""A stand-in for the few calls of GitHub's API that the launcher and intake.py use, on 127.0.0.1. For the tests here."""
import datetime
import json
import re
import threading
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from urllib.parse import parse_qs, urlparse

BODY_MAX = 65_536


class FakeGitHub:
    def __init__(self):
        self.issues, self.comments, self.next = {}, {}, 1
        self.lock = threading.Lock()
        fake = self

        class Handler(BaseHTTPRequestHandler):
            def log_message(self, *args):
                pass

            def handle_call(self):
                length = int(self.headers.get("Content-Length") or 0)
                data = json.loads(self.rfile.read(length)) if length else {}
                with fake.lock:
                    code, answer = fake.call(self.command, self.path, data, self.headers.get("Authorization"))
                body = b"" if answer is None else json.dumps(answer).encode()
                self.send_response(code)
                self.send_header("Content-Length", str(len(body)))
                self.end_headers()
                self.wfile.write(body)

            do_GET = do_POST = do_PATCH = do_DELETE = handle_call

        self.server = ThreadingHTTPServer(("127.0.0.1", 0), Handler)
        self.url = f"http://127.0.0.1:{self.server.server_port}"
        threading.Thread(target=self.server.serve_forever, daemon=True).start()

    def close(self):
        self.server.shutdown()
        self.server.server_close()

    def open_issue(self, body, title="report", age=0):
        number, self.next = self.next, self.next + 1
        made = datetime.datetime.now(datetime.timezone.utc) - datetime.timedelta(hours=age)
        self.issues[number] = {"number": number, "title": title, "body": body, "state": "open", "labels": [], "created_at": made.strftime("%Y-%m-%dT%H:%M:%SZ")}
        return number

    def comment(self, number, body):
        key, self.next = self.next, self.next + 1
        self.comments[key] = {"id": key, "body": body, "issue_url": f"{self.url}/repos/test/reports/issues/{number}"}
        return key

    def of(self, number):
        return [c for c in self.comments.values() if c["issue_url"].endswith(f"/{number}")]

    def call(self, method, path, data, auth):
        if auth != "Bearer test-token":
            return 401, {}
        url = urlparse(path)
        query = {k: v[0] for k, v in parse_qs(url.query).items()}
        path = url.path.removeprefix("/repos/test/reports/")
        if len(data.get("body") or "") > BODY_MAX:
            return 422, {"message": "body is too long"}

        def page(items):
            size, at = int(query["per_page"]), int(query["page"])
            return 200, list(items)[(at - 1) * size:at * size]

        if path == "issues" and method == "POST":
            return 201, self.issues[self.open_issue(data["body"], data["title"])]
        if path == "issues":
            return page(i for i in reversed(self.issues.values()) if query["state"] in ("all", i["state"]))
        if path == "issues/comments":
            return page(self.comments.values())
        if m := re.fullmatch(r"issues/comments/(\d+)", path):
            return (204, None) if self.comments.pop(int(m[1]), None) else (404, {})
        if m := re.fullmatch(r"issues/(\d+)(/comments)?", path):
            number = int(m[1])
            if number not in self.issues:
                return 404, {}
            if m[2] and method == "POST":
                return 201, self.comments[self.comment(number, data["body"])]
            if m[2]:
                return page(self.of(number))
            if method == "PATCH":
                self.issues[number].update(data)
            return 200, self.issues[number]
        return 404, {}
