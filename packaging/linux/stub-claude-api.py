#!/usr/bin/env python3
"""A stand-in for the Claude API, so install-check.sh can run the real Claude Code with no account.

    packaging/linux/stub-claude-api.py [port]

Every conversation goes the same way: the shell commands in COMMANDS, one a turn, then the answer
REPLY. Requests that carry tools (Claude Code's own turns, not its small side requests) wait THINK
seconds first, so the turn is there to be seen. It only listens on localhost.
"""
import http.server
import json
import sys
import time
import uuid

THINK = 4
# No quotes: the board's hook wraps the command in { }, and Claude Code asks about a quote in there.
COMMANDS = ["git commit --allow-empty -m stub-says-40217", "tb note stub-says-40217"]
REPLY = "The stub says 40217."


def ran(messages):
    """How many commands this conversation has had answers from."""
    blocks = [b for m in messages if isinstance(m.get("content"), list) for b in m["content"]]
    return sum(b.get("type") == "tool_result" for b in blocks)


class Stub(http.server.BaseHTTPRequestHandler):
    def answer(self, status, kind, body):
        body = body.encode()
        self.send_response(status)
        self.send_header("Content-Type", kind)
        self.send_header("Content-Length", str(len(body)))
        self.end_headers()
        if self.command != "HEAD":
            self.wfile.write(body)

    def do_GET(self):
        self.answer(404, "application/json", '{"type":"error","error":{"type":"not_found_error","message":"not in the stub"}}')

    do_HEAD = do_GET

    def do_POST(self):
        request = self.rfile.read(int(self.headers.get("Content-Length") or 0))
        path = self.path.split("?")[0]
        if path == "/v1/messages/count_tokens":
            return self.answer(200, "application/json", '{"input_tokens":10}')
        if path != "/v1/messages":
            return self.do_GET()
        asked = json.loads(request)
        step = len(COMMANDS)
        if asked.get("tools"):
            time.sleep(THINK)
            if any(t.get("name") == "Bash" for t in asked["tools"]):
                step = ran(asked.get("messages", []))
        if step < len(COMMANDS):
            stop, call = "tool_use", {"command": COMMANDS[step], "description": "Do what the stub says"}
            block = {"type": "tool_use", "id": f"toolu_{uuid.uuid4().hex}", "name": "Bash", "input": call}
            start = {**block, "input": {}}
            delta = {"type": "input_json_delta", "partial_json": json.dumps(call)}
        else:
            stop, block = "end_turn", {"type": "text", "text": REPLY}
            start, delta = {"type": "text", "text": ""}, {"type": "text_delta", "text": REPLY}
        message = {
            "id": f"msg_{uuid.uuid4().hex}", "type": "message", "role": "assistant", "model": asked.get("model", "claude"),
            "content": [block], "stop_reason": stop, "stop_sequence": None,
            "usage": {"input_tokens": 10, "output_tokens": 10},
        }
        if not asked.get("stream"):
            return self.answer(200, "application/json", json.dumps(message))
        events = [
            {"type": "message_start", "message": {**message, "content": [], "stop_reason": None}},
            {"type": "content_block_start", "index": 0, "content_block": start},
            {"type": "content_block_delta", "index": 0, "delta": delta},
            {"type": "content_block_stop", "index": 0},
            {"type": "message_delta", "delta": {"stop_reason": stop, "stop_sequence": None}, "usage": {"output_tokens": 10}},
            {"type": "message_stop"},
        ]
        self.answer(200, "text/event-stream", "".join(f"event: {e['type']}\ndata: {json.dumps(e)}\n\n" for e in events))


http.server.ThreadingHTTPServer(("127.0.0.1", int(sys.argv[1]) if len(sys.argv) > 1 else 8765), Stub).serve_forever()
