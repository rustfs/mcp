#!/usr/bin/env python3
"""Opt-in live S3 Vectors check; starts a disposable RustFS on loopback (POSIX, Python 3.9+; validated on Linux).

python3 tests/live_vector_pagination.py --rustfs /path/to/rustfs \
    --mcp /path/to/rustfs-mcp --rustfs-commit <full-source-sha>
"""
import argparse
from contextlib import contextmanager
import hashlib
import json
import os
from pathlib import Path
import re
import secrets
import select
import socket
import subprocess
import tempfile
import time
import urllib.error
import urllib.request


def check(condition, message):
    if not condition:
        raise RuntimeError(message)


@contextmanager
def child(argv, **kwargs):
    with subprocess.Popen(argv, **kwargs) as process:
        try:
            yield process
        finally:
            if process.poll() is None:
                process.terminate()
                try:
                    process.wait(timeout=5)
                except subprocess.TimeoutExpired:
                    process.kill()
                    process.wait()


@contextmanager
def connect(exe, endpoint, env, creds, admin=False):
    argv = [exe, "--endpoint-url", endpoint, "--access-key-id", creds[0],
            "--secret-access-key", creds[1], "--region", "us-east-1"]
    if admin:
        argv.append("--enable-admin")
    with tempfile.TemporaryFile() as log, child(
        argv, env=env, stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=log, bufsize=0
    ) as p:
        serial = 0

        def rpc(method, params, notify=False):
            nonlocal serial
            serial += 1
            msg = {"jsonrpc": "2.0", "method": method, "params": params}
            if not notify:
                msg["id"] = serial
            p.stdin.write((json.dumps(msg) + "\n").encode())
            if notify:
                return None
            deadline = time.monotonic() + 45
            while True:
                check(select.select([p.stdout], [], [], max(0, deadline - time.monotonic()))[0],
                      f"MCP timed out: {method}")
                line = p.stdout.readline()
                check(line, f"MCP closed stdout: {method}")
                reply = json.loads(line)
                if reply.get("id") == serial:
                    check("result" in reply, f"MCP JSON-RPC failed: {method}")
                    return reply["result"]

        rpc("initialize", {"protocolVersion": "2025-03-26", "capabilities": {},
                           "clientInfo": {"name": "live-vector-pagination", "version": "1"}})
        rpc("notifications/initialized", {}, notify=True)

        def call(name, arguments, success=True):
            reply = rpc("tools/call", {"name": name, "arguments": arguments})
            text = "\n".join(x["text"] for x in reply["content"] if x["type"] == "text")
            if success:
                check(not reply.get("isError") and text.startswith("✅"),
                      f"{name} failed: {text.splitlines()[0] if text else 'no receipt'}")
            return text

        yield call


FENCE = chr(96) * 3


def next_page(receipt, original):
    body = re.search(r"(?ms)^" + FENCE + r"json\n(.*?)\n" + FENCE + r"$", receipt)
    check(body, "QueryVectors receipt missing the continuation block")
    args = json.loads(body[1])
    token = args.pop("next_token", None)
    check(isinstance(token, str) and token and args == original,
          "Continuation is missing the token or changed the original arguments")
    return {**args, "next_token": token}


def rows(receipt):
    result = []
    for line in receipt.splitlines():
        match = re.fullmatch(r"- \*\*(row-\d{3})\*\* — distance: ([^,]+), metadata: (.+)", line)
        if match:
            result.append((match[1], float(match[2]), json.loads(match[3])))
    return result


def smoke(admin, reader, selector):
    def vector(i, x, marker):
        return {"key": f"row-{i:03}", "data": {"float32": [x, 0.0]},
                "metadata": {"marker": marker}}

    admin("put_vectors", {**selector, "vectors": [vector(i, i, "original") for i in range(205)]})
    original = {**selector, "query_vector": {"float32": [0, 0]}, "top_k": 205,
                "return_distance": True, "return_metadata": True}
    first = reader("query_vectors", original)
    args2 = next_page(first, original)
    admin("put_vectors", {**selector, "vectors": [
        vector(200, 0.5, "replacement"), vector(250, 0.25, "new"),
    ]})
    admin("delete_vectors", {**selector, "keys": ["row-201"]})

    # Prove mutations were visible to a fresh query before reading the old snapshot.
    fresh = {key: md for key, _, md in rows(reader("query_vectors", {**original, "top_k": 5}))}
    check(fresh.get("row-200") == {"marker": "replacement"} and
          fresh.get("row-250") == {"marker": "new"}, "Fresh query did not observe the write")
    live_keys = reader("get_vectors", {**selector, "keys": ["row-201", "row-250"]})
    check("- **row-250**" in live_keys and "- **row-201**" not in live_keys,
          "Fresh read did not observe the insert and delete")
    # Reject the changed query before consuming this still-valid token.
    rejected = reader("query_vectors", {**args2, "top_k": 204}, success=False)
    lower = rejected.lower()
    check(rejected.startswith("❌") and "invalid or expired" in lower,
          "Changed top_k did not produce the neutral token rejection")
    check(not any(term in lower.replace("invalid or expired", "")
                  for term in ("expir", "ran out of time", "elapsed")),
          "Changed query was incorrectly diagnosed as expiry")

    second = reader("query_vectors", args2)
    third = reader("query_vectors", next_page(second, original))
    pages = [rows(first), rows(second), rows(third)]
    check([len(p) for p in pages] == [100, 100, 5] and FENCE + "json" not in third,
          "Expected 100/100/5 results with no final continuation")
    snapshot = sum(pages, [])
    check([key for key, _, _ in snapshot] == [f"row-{i:03}" for i in range(205)],
          "Mutations changed the old snapshot's ordered keys")
    check(all(md == {"marker": "original"} for _, _, md in snapshot),
          "Mutations changed the old snapshot's metadata")
    distances = [distance for _, distance, _ in snapshot]
    check(distances == sorted(distances), "Snapshot distances were not ordered")

    print("PASS: restricted reader; 205 pinned results (100/100/5) after mutations; "
          "changed top_k rejected without diagnosing expiry")


def main():
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument("--rustfs", required=True, type=Path)
    ap.add_argument("--mcp", required=True, type=Path)
    ap.add_argument("--rustfs-commit", required=True)
    args = ap.parse_args()
    check(os.name == "posix", "The smoke test requires POSIX subprocess pipes")
    rustfs, mcp = (str(x.resolve(strict=True)) for x in (args.rustfs, args.mcp))
    check(re.fullmatch(r"[0-9a-f]{40}", args.rustfs_commit), "Expected a full RustFS source SHA")
    env = {k: v for k, v in os.environ.items()
           if not k.startswith(("AWS_", "RUSTFS_", "MCP_"))
           and k.lower() not in ("http_proxy", "https_proxy", "all_proxy", "no_proxy")}
    env["AWS_EC2_METADATA_DISABLED"] = "true"
    version = subprocess.check_output([rustfs, "--version"], env=env, text=True)
    check(re.search(r"(?m)^git commit\s*:\s*" + args.rustfs_commit + r"\s*$", version),
          "RustFS binary does not match the requested commit")
    for label, path in (("RustFS", rustfs), ("MCP", mcp)):
        with open(path, "rb") as binary:
            digest = hashlib.sha256()
            for block in iter(lambda: binary.read(1024 * 1024), b""):
                digest.update(block)
        print(f"{label} binary SHA-256: {digest.hexdigest()}")

    root = ("root-" + secrets.token_hex(6), secrets.token_hex(16))
    guest = ("reader-" + secrets.token_hex(6), secrets.token_hex(16))
    rustfs_env = {**env, "RUSTFS_ACCESS_KEY": root[0], "RUSTFS_SECRET_KEY": root[1],
                  "RUSTFS_CONSOLE_ENABLE": "false"}
    bucket = "mcp-parity-" + secrets.token_hex(6)
    selector = {"vector_bucket_name": bucket, "index_name": "pages"}
    with socket.socket() as s:
        s.bind(("127.0.0.1", 0))
        port = s.getsockname()[1]
    address, endpoint = f"127.0.0.1:{port}", f"http://127.0.0.1:{port}"
    with tempfile.TemporaryDirectory(prefix="rustfs-vector-smoke-") as data:
        with tempfile.TemporaryFile() as log, child(
            [rustfs, "server", "--address", address, data], env=rustfs_env, stdout=log, stderr=log
        ) as server:
            opener = urllib.request.build_opener(urllib.request.ProxyHandler({}))
            for _ in range(180):
                check(server.poll() is None, "Disposable RustFS server exited during startup")
                try:
                    with opener.open(endpoint + "/health", timeout=1) as response:
                        if response.status == 200:
                            break
                except (urllib.error.URLError, TimeoutError):
                    pass
                time.sleep(0.15)
            else:
                raise RuntimeError("Disposable RustFS server did not become healthy")
            with connect(mcp, endpoint, env, root, admin=True) as admin:
                admin("create_vector_bucket", {"vector_bucket_name": bucket})
                created = admin("create_vector_index",
                                {**selector, "dimension": 2, "distance_metric": "euclidean"})
                arn = re.search(r"(?m)^\*\*ARN:\*\* (arn:[^\s]+)$", created)
                check(arn, "CreateIndex receipt did not supply an index ARN")
                policy = {"Version": "2012-10-17", "Statement": [{
                    "Effect": "Allow", "Action": ["s3vectors:QueryVectors", "s3vectors:GetVectors"],
                    "Resource": [arn[1]],
                }]}
                admin("admin_add_policy", {"name": "parity-reader", "policy": policy})
                admin("admin_add_user", {"user_name": guest[0], "secret_key": guest[1]})
                admin("admin_set_user_policy", {"policy_name": "parity-reader",
                                                 "user_or_group": guest[0]})
                with connect(mcp, endpoint, env, guest) as reader:
                    smoke(admin, reader, selector)


if __name__ == "__main__":
    main()
