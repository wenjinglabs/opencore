#!/usr/bin/env python3
"""Local reference receiver. No default remote host, analytics, access log or public data API."""
import argparse
import collections
import hmac
import http.server
import json
import os
from pathlib import Path
import re
import socket
import stat
import tempfile
import threading
import time
import uuid

MAX = 128 * 1024
MAX_REPORTS = 1000
IDS = ("topk_shuffled topk_descending topk_ascending topk_late_break topk_runs "
       "topk_early_break topk_small_random topk_wide_shuffled topk_wide_descending").split()
ORDERS = set("ABC ACB BAC BCA CAB CBA".split())


class BadRequest(ValueError):
    pass


def check(ok):
    if not ok:
        raise BadRequest("invalid report")


def exact(o, fields):
    check(type(o) is dict and set(o) == set(fields.split()))


def number(o, k, lo=0, hi=2**63-1):
    n = o[k]
    check(type(n) is int and lo <= n <= hi)
    return n


def string(o, k, limit, pattern=None):
    v = o[k]
    check(type(v) is str and 1 <= len(v) <= limit and v.isprintable())
    check(pattern is None or re.fullmatch(pattern, v))
    return v


def strict_pairs(args):
    d = {}
    for k, v in args:
        check(k not in d)
        d[k] = v
    return d


def valid_id(s):
    check(type(s) is str and len(s) == 36)
    i = uuid.UUID(s)
    check(str(i) == s and i.version == 4)
    return s


def validate(e, request_id):
    exact(e, 'schema_version report_id report')
    number(e, 'schema_version', 1, 1)
    check(valid_id(e['report_id']) == valid_id(request_id))
    r = e['report']
    exact(r, 'report_schema_version app_version report_valid interrupted_foreground profile device thermal_status_start thermal_status_end benchmark elapsed_wall_ms config_version case_mask operation_multiplier')
    number(r, 'report_schema_version', 2, 2)
    check(r['report_valid'] is True and r['interrupted_foreground'] is False)
    string(r, 'app_version', 32, r'[0-9A-Za-z._-]+')
    number(r, 'elapsed_wall_ms', 0, 86400000)
    number(r, 'config_version')
    mask, mult = number(r, 'case_mask', 1, 511), number(r, 'operation_multiplier', 1, 4)
    profile = r['profile']
    check(profile in ('quick', 'full'))
    per = 2 if profile == 'full' else 1
    for n in ('thermal_status_start', 'thermal_status_end'):
        if r[n] is not None:
            number(r, n, 0, 6)
    d = r['device']
    exact(d, 'manufacturer model abis android_release api_level')
    string(d, 'manufacturer', 128)
    string(d, 'model', 128)
    string(d, 'android_release', 64)
    number(d, 'api_level', 26, 1000)
    abis = d['abis']
    check(type(abis) is list and 0 < len(abis) <= 16)
    for a in abis:
        check(type(a) is str and re.fullmatch(r'[A-Za-z0-9._-]{1,32}', a))
    b = r['benchmark']
    exact(b, 'schema_version status profile clock upstream old_candidate adaptive_candidate results case_mask operation_multiplier')
    number(b, 'schema_version', 2, 2)
    check(b['profile'] == profile and b['status'] == 'ok' and b['clock'] == 'thread_cpu_ns')
    number(b, 'case_mask', mask, mask)
    number(b, 'operation_multiplier', mult, mult)
    for k in ('upstream', 'old_candidate'):
        string(b, k, 40, r'[0-9a-f]{40}')
    string(b, 'adaptive_candidate', 80, r'[A-Za-z0-9._-]+')
    rows = b['results']
    check(type(rows) is list and len(rows) == bin(mask).count('1'))
    seen = 0
    for row in rows:
        exact(row, 'id oracle_ok output_digest_hex input_size operations room key_size_bytes samples a_scratch_capacity_bytes b_scratch_capacity_bytes c_scratch_capacity_bytes')
        idx = IDS.index(row['id'])
        bit = 1 << idx
        check(mask & bit and not seen & bit and row['oracle_ok'] is True)
        seen |= bit
        string(row, 'output_digest_hex', 16, '[a-f0-9]{16}')
        for k, expected in (('input_size', 256 if idx == 6 else 8192), ('room', 32 if idx == 6 else 64),
                            ('key_size_bytes', 48 if idx >= 7 else 24), ('operations', 12*per*mult)):
            number(row, k, expected, expected)
        for k in ('a_scratch_capacity_bytes', 'b_scratch_capacity_bytes', 'c_scratch_capacity_bytes'):
            number(row, k)
        samples = row['samples']
        check(type(samples) is list and len(samples) == 6*per)
        counts = collections.Counter()
        for s in samples:
            exact(s, 'order a_ns b_ns c_ns')
            order = string(s, 'order', 3)
            check(order in ORDERS)
            counts[order] += 1
            for k in ('a_ns', 'b_ns', 'c_ns'):
                number(s, k, 1)
        check(all(counts[o] == per for o in ORDERS))
    check(seen == mask)


def store(directory, key, payload, limit):
    # Called under the receiver's lock. Link is atomic even against another process on the same filesystem.
    dst = directory / (key + '.json')
    if dst.exists():
        return 'duplicate' if dst.read_bytes() == payload else 'conflict'
    if sum(1 for _ in directory.glob('*.json')) >= limit:
        return 'full'
    with tempfile.NamedTemporaryFile(prefix='.incoming-', dir=directory, delete=False) as tmp:
        tmp_path = Path(tmp.name)
        try:
            tmp.write(payload)
            tmp.flush()
            os.fsync(tmp.fileno())
            try:
                os.link(tmp_path, dst)
            except FileExistsError:
                return 'duplicate' if dst.read_bytes() == payload else 'conflict'
            directory_fd = os.open(directory, os.O_DIRECTORY | os.O_RDONLY)
            try:
                os.fsync(directory_fd)
            finally:
                os.close(directory_fd)
            return 'stored'
        finally:
            tmp_path.unlink(missing_ok=True)


class Receiver(http.server.BaseHTTPRequestHandler):
    server_version = 'BenchReceiver'
    sys_version = ''
    protocol_version = 'HTTP/1.0'

    def setup(self):
        super().setup()
        self.connection.settimeout(5)

    def log_message(self, *_):
        pass  # No client IP, headers, URL paths, report data or tokens.

    def reply(self, code, body):
        out = json.dumps(body, separators=(',', ':')).encode()
        self.send_response(code)
        self.send_header('Content-Type', 'application/json')
        self.send_header('Cache-Control', 'no-store')
        self.send_header('Connection', 'close')
        self.send_header('Content-Length', str(len(out)))
        self.end_headers()
        self.wfile.write(out)
        self.close_connection = True

    def send_error(self, code, *args, **kwargs):
        self.reply(code, {'status': 'rejected'})

    def do_POST(self):
        if self.path != '/v1/reports':
            return self.send_error(404)
        auth = self.headers.get_all('Authorization', [])
        if len(auth) != 1 or not hmac.compare_digest(auth[0].encode('latin-1'), self.server.bearer):
            return self.send_error(401)
        if self.headers.get_all('Transfer-Encoding') or self.headers.get_all('Content-Encoding'):
            return self.send_error(400)
        if self.headers.get_content_type() != 'application/json':
            return self.send_error(415)
        lengths = self.headers.get_all('Content-Length', [])
        if not lengths:
            return self.send_error(411)
        if len(lengths) != 1 or not re.fullmatch(r'[0-9]{1,12}', lengths[0]):
            return self.send_error(400)
        length = int(lengths[0])
        if length == 0 or length > MAX:
            return self.send_error(413)
        ids = self.headers.get_all('Idempotency-Key', [])
        if len(ids) != 1:
            return self.send_error(400)
        try:
            key = valid_id(ids[0])
            body = bytearray()
            deadline = time.monotonic()+8
            while len(body) < length:
                remaining = deadline - time.monotonic()
                if remaining <= 0:
                    raise TimeoutError()
                self.connection.settimeout(min(remaining, 5))
                chunk = self.rfile.read1(min(16384, length-len(body)))
                if not chunk:
                    raise BadRequest()
                body.extend(chunk)
            envelope = json.loads(body.decode('utf-8'), object_pairs_hook=strict_pairs,
                                  parse_constant=lambda _: check(False))
            validate(envelope, key)
            # Canonicalize object keys/whitespace for idempotent retransmission across JSON serializers.
            payload = json.dumps(envelope, ensure_ascii=False, sort_keys=True, separators=(',', ':')).encode('utf-8')
            check(len(payload) <= MAX)
            with self.server.data_lock:
                result = store(self.server.data_dir, key, payload, self.server.limit)
        except (KeyError, TypeError, ValueError, RecursionError, OverflowError):
            return self.send_error(400)
        except (socket.timeout, TimeoutError):
            return self.send_error(408)
        except OSError:
            return self.send_error(503)
        if result == 'full':
            return self.send_error(507)
        if result == 'conflict':
            return self.send_error(409)
        self.reply(201 if result == 'stored' else 200, {'status': result, 'report_id': key})


class LocalServer(http.server.ThreadingHTTPServer):
    # Loopback only. Put a TLS-authenticating reverse proxy in front for authorized phone use.
    def __init__(self, port, directory, token, limit=MAX_REPORTS):
        if type(token) is not str or not re.fullmatch('[A-Za-z0-9._~+/=-]{24,1024}', token):
            raise ValueError('Set BENCH_REPORT_TOKEN (24+ bearer-safe characters); never put it in a URL.')
        directory = Path(directory)
        directory.mkdir(mode=0o700, parents=True, exist_ok=True)
        meta = directory.lstat()
        if not stat.S_ISDIR(meta.st_mode) or meta.st_mode & 0o077 or meta.st_uid != os.geteuid():
            raise ValueError('Report directory must be private and owned by the process user (mode 0700).')
        self.bearer = b'Bearer '+token.encode('ascii')
        self.data_dir, self.limit = directory, limit
        self.data_lock = threading.Lock()
        self.slots = threading.BoundedSemaphore(8)
        super().__init__(('127.0.0.1', port), Receiver)

    def process_request(self, request, client_address):
        if not self.slots.acquire(False):
            self.shutdown_request(request)
            return
        try:
            super().process_request(request, client_address)
        except BaseException:
            self.slots.release()
            raise

    def process_request_thread(self, *args):
        try:
            super().process_request_thread(*args)
        finally:
            self.slots.release()

    def handle_error(self, *_):
        pass  # No exception dumps with client addresses.


if __name__ == '__main__':
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument('--port', type=int, default=8771)
    p.add_argument('--data-dir', default='./private-reports')
    args = p.parse_args()
    try:
        with LocalServer(args.port, args.data_dir, os.environ.get('BENCH_REPORT_TOKEN', '')) as server:
            print(f'Local bench receiver on 127.0.0.1:{server.server_port}; no public listener.', flush=True)
            server.serve_forever()
    except (ValueError, OSError) as e:
        p.exit(2, f'Cannot start receiver: {e}\n')
