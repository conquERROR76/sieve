"""Run with python3 linux/smoke.py after a release build. Never changes system DNS."""
from pathlib import Path
from tempfile import mkdtemp
import http.client
import json
import os
import signal
import socket
import struct
import subprocess
import time

binary = Path(__file__).resolve().parents[1] / "crates/sieve-linux/target/release/sieve-linux"
state = Path(mkdtemp(prefix="sieve-smoke-"))
assert os.geteuid() != 0, "Run as an ordinary user"
assert subprocess.check_output([binary, "--version"]).strip() == b"Sieve Linux v1.2.1"
proc = subprocess.Popen([binary, "--run"], env={**os.environ, "SIEVE_DATA_DIR": str(state)})
key = ""


def request(path, body=None, code=200, port=18090, **headers):
    conn = http.client.HTTPConnection("127.0.0.1", port, timeout=5)
    if key:
        headers["Authorization"] = "Bearer " + key
    if body is not None:
        headers["Content-Type"] = "application/json"
    conn.request("GET" if body is None else "POST", path,
                 None if body is None else json.dumps(body), headers)
    response = conn.getresponse()
    data = response.read()
    conn.close()
    assert response.status == code, (path, response.status, data[:200])
    return json.loads(data) if path.startswith("/api/") else data


try:
    for _ in range(100):
        assert proc.poll() is None, "Daemon exited"
        try:
            assert b"buymeacoffee.com/bykyo" in request("/")
            break
        except ConnectionRefusedError:
            time.sleep(.05)
    else:
        raise TimeoutError()
    assert json.loads(subprocess.check_output([binary, "--status"]))["running"]
    request("/api/stop", {}, 401)
    request("/api/start", code=405)
    request("/api/status", code=403, Host="other.invalid")
    key = (state / "panel-18090.key").read_text()
    request("/api/stop", {}, 403, Origin="https://other.invalid")
    assert b"FindProxyForURL" in request("/sieve.pac", port=18080)
    with socket.create_connection(("127.0.0.1", 18080), timeout=3) as socks:
        socks.sendall(bytes([5, 1, 0]))
        assert socks.recv(2, socket.MSG_WAITALL) == bytes([5, 0])
    query = struct.pack("!6H", 123, 256, 1, 0, 0, 0)
    for label in (b"use-application-dns", b"net"):
        query += bytes([len(label)]) + label
    query += bytes([0, 0, 1, 0, 1])
    with socket.socket(socket.AF_INET, socket.SOCK_DGRAM) as udp:
        udp.settimeout(3)
        udp.sendto(query, ("127.0.0.1", 15353))
        answer = udp.recv(512)
        assert answer[:2] == query[:2] and answer[3] & 15 == 3
    with socket.create_connection(("127.0.0.1", 15353), timeout=3) as tcp:
        tcp.sendall(struct.pack("!H", len(query)) + query)
        length, = struct.unpack("!H", tcp.recv(2, socket.MSG_WAITALL))
        assert tcp.recv(length, socket.MSG_WAITALL) == answer
    original = request("/api/export-config")
    for mode in ["crisis", "eduroam", "adblock"]:
        assert request("/api/toggle-" + mode, {"enabled": True})[mode]
    assert request("/api/import-config", original)["running"]
    assert request("/api/vlan/status")["mode"] == "idle"
    request("/api/diag-mark", {"note": "smoke"})
    assert request("/api/diag-export", {})["bytes"] > 0
    assert not request("/api/stop", {})["running"]
    assert request("/api/start", {})["running"]
    assert b"FindProxyForURL" in request("/sieve.pac", port=18080)
finally:
    if proc.poll() is None:
        proc.send_signal(signal.SIGTERM)
    assert proc.wait(timeout=10) == 0
print("Smoke OK")
