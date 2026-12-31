#!/usr/bin/env python3
"""Plan an OpenCore bench object locally by default. Never deploy a Worker."""
import argparse
import contextlib
import hashlib
import json
import os
import re
import stat
import subprocess
import sys
import tempfile
from dataclasses import dataclass
from pathlib import Path

PACKAGE = "com.wenjinglabs.opencorebench.adaptive"
PIN = "78fde09a8754e07f49b2cb82d87d25c546da4b65b8ef5be9e0bdfb4c051ee940"
BOOT_HASH = "3fc0e7867133537b4a5395501ec2e6fa36fdca5d90348f0eaf2c44b176f0d824"
PREFIX = "opencore-bench/releases/"
MIME = "application/vnd.android.package-archive"
LIMIT = 32 * 1024 * 1024
MAX_VERSION = 2**31 - 1


class Refusal(Exception):
    pass


def need(condition, why):
    if not condition:
        raise Refusal(why)


@dataclass(frozen=True)
class Plan:
    bucket: str
    version: int
    size: int
    sha256: str
    bootstrap: bool

    @property
    def key(self):
        return f"{PREFIX}v{self.version}/{self.sha256}.apk"

    @property
    def confirmation(self):
        return f"{self.bucket}/{self.key}"

    @property
    def metadata(self):
        return {"sha256": self.sha256, "version": str(self.version)}


def run_tool(args):
    # No credentials/secrets passed through to Android tools, no untrusted tool output echoed.
    env = {k: os.environ[k] for k in ("PATH", "HOME", "JAVA_HOME", "SYSTEMROOT") if k in os.environ}
    env["LC_ALL"] = "C"
    try:
        return subprocess.run(args, env=env, stdin=subprocess.DEVNULL, capture_output=True,
                              text=True, check=True, timeout=45).stdout
    except (OSError, subprocess.SubprocessError, UnicodeError):
        raise Refusal(f"{args[0]} unavailable or verification failed") from None


def validate(badging, verification, digest, size, bucket, current, bootstrap):
    need(re.fullmatch(r"(?=.{3,63}$)[a-z0-9](?:[a-z0-9-]*[a-z0-9])?", bucket), "invalid bucket name")
    need(0 < size <= LIMIT and re.fullmatch(r"[0-9a-f]{64}", digest), "invalid artifact")
    need(type(current) is int and 2 <= current <= MAX_VERSION, "invalid last accepted version")
    pkg = re.findall(r"^package: name='([^']+)' versionCode='([0-9]{1,10})'[^\n]*$", badging, re.M)
    need(len(pkg) == 1 and pkg[0][0] == PACKAGE, "package mismatch")
    need(not re.search(r"^package: .* (?:split|versionCodeMajor)=", badging, re.M), "split APK/long version not supported")
    need(re.findall(r"^native-code:\s*([^\n]*)$", badging, re.M) == ["'arm64-v8a'"], "expected arm64-v8a only")
    need(re.findall(r"^(?:minSdkVersion|sdkVersion):'([0-9]+)'$", badging, re.M) == ["26"], "expected Android API 26 minimum")
    targets = re.findall(r"^targetSdkVersion:'([0-9]{1,3})'$", badging, re.M)
    need(len(targets) == 1 and int(targets[0]) >= 35, "targetSdkVersion lower than existing release or absent")
    need(re.findall(r"^Number of signers: ([0-9]+)$", verification, re.M) == ["1"], "expected one signer")
    need(re.findall(r"^Signer #\d+ certificate SHA-256 digest: ([0-9a-fA-F]{64})$", verification, re.M)
         in ([PIN], [PIN.upper()]), "signer differs from the installed release")
    need(re.search(r"^Verified using v[23] scheme \([^\n()]+\): true$", verification, re.M), "expected v2/v3 APK signature")
    version = int(pkg[0][1])
    if bootstrap:
        need(version == 2 and digest == BOOT_HASH, "bootstrap only accepts the exact released v2 bytes")
    else:
        need(current < version <= MAX_VERSION, "version must increase over the last accepted release")
    return Plan(bucket, version, size, digest, bootstrap)


@contextlib.contextmanager
def inspected(path, bucket, current, bootstrap=False, runner=run_tool):
    # The private snapshot is the only file inspected and supplied to PUT. Never reopen user's APK.
    with os.fdopen(os.open(path, os.O_RDONLY | os.O_NOFOLLOW | os.O_NONBLOCK), "rb") as original:
        need(stat.S_ISREG(os.fstat(original.fileno()).st_mode), "APK is not a regular file")
        data = original.read(LIMIT + 1)
    need(0 < len(data) <= LIMIT, "APK empty or exceeds 32 MiB")
    with tempfile.TemporaryDirectory() as tmp:
        snap = Path(tmp) / "release.apk"
        snap.write_bytes(data)
        verification = runner(["apksigner", "verify", "--verbose", "--print-certs", "--min-sdk-version", "26", str(snap)])
        badging = runner(["aapt2", "dump", "badging", str(snap)])
        plan = validate(badging, verification, hashlib.sha256(data).hexdigest(), len(data), bucket, current, bootstrap)
    yield plan, data


def private_config(path, bucket):
    # No shell sourcing. Require a private, unlinked-from-elsewhere, non-symlink regular file.
    flags = os.O_RDONLY | os.O_NOFOLLOW | os.O_NONBLOCK
    with os.fdopen(os.open(path, flags), "rb") as f:
        info = os.fstat(f.fileno())
        need(stat.S_ISREG(info.st_mode) and info.st_uid == os.geteuid() and info.st_nlink == 1
             and not (info.st_mode & 0o077) and info.st_size <= 8192, "credential file must be small, owner-only, regular")
        raw = f.read(8193)
        need(len(raw) <= 8192, "invalid credential file")
    allowed = {"R2_ENDPOINT", "R2_REGION", "R2_BUCKET", "R2_ACCESS_KEY_ID", "R2_SECRET_ACCESS_KEY"}
    cfg = {}
    for line in raw.decode("ascii").splitlines():
        if not line or line.startswith("#"):
            continue
        k, eq, v = line.partition("=")
        need(eq and k in allowed and k not in cfg and v and not any(c.isspace() for c in v), "invalid credential file")
        cfg[k] = v
    need(set(cfg) == allowed and cfg["R2_BUCKET"] == bucket and cfg["R2_REGION"] == "auto", "R2 bucket/region mismatch")
    need(re.fullmatch(r"https://[0-9a-f]{32}(?:\.(?:eu|fedramp))?\.r2\.cloudflarestorage\.com", cfg["R2_ENDPOINT"]), "invalid R2 endpoint")
    return cfg


def new_client(path, bucket):
    cfg = private_config(path, bucket)
    try:
        import boto3
        from botocore.config import Config
    except ImportError:
        raise Refusal("publish requires boto3/botocore supporting PutObject.IfNoneMatch; no fallback") from None
    # Explicit endpoint, credentials, and TLS. Absence of the conditional-write API is fatal.
    client = boto3.session.Session().client("s3", endpoint_url=cfg["R2_ENDPOINT"], region_name="auto",
        aws_access_key_id=cfg["R2_ACCESS_KEY_ID"], aws_secret_access_key=cfg["R2_SECRET_ACCESS_KEY"], verify=True,
        config=Config(signature_version="s3v4", retries={"total_max_attempts": 1}, connect_timeout=10, read_timeout=60,
                      s3={"addressing_style": "path"}, proxies={}, request_checksum_calculation="when_required",
                      response_checksum_validation="when_required"))
    need("IfNoneMatch" in client.meta.service_model.operation_model("PutObject").input_shape.members,
         "SDK lacks atomic create; refusing to upload")
    return client


def status(response):
    return response.get("ResponseMetadata", {}).get("HTTPStatusCode")


def publish(plan, data, confirm, path, factory=new_client, *, access_confirmation=None):
    need(access_confirmation in ("private-confirmed", "public-accepted"),
         "verify bucket is private or get explicit permission for existing public exposure")
    need(confirm == plan.confirmation and path, "publish requires an exact bucket/full-key confirmation and credentials file")
    need(len(data) == plan.size and hashlib.sha256(data).hexdigest() == plan.sha256, "local bytes changed")
    client = factory(path, plan.bucket)
    where = {"Bucket": plan.bucket, "Key": plan.key}
    result = "created"
    try:
        response = client.put_object(**where, Body=data, ContentLength=plan.size, ContentType=MIME,
                                     Metadata=plan.metadata, IfNoneMatch="*")
        need(status(response) == 200, "unconfirmed PUT: no activation")
    except Exception as e:
        # Only an explicit precondition failure is eligible for reuse, and only after full GET verification.
        if status(getattr(e, "response", {})) != 412:
            raise Refusal("conditional PUT failed or uncertain: no activation, no overwrite retry") from None
        result = "already-present"
    def matches(obj):
        return (status(obj) == 200 and obj.get("ContentLength") == plan.size and obj.get("ContentType") == MIME
                and obj.get("Metadata") == plan.metadata)
    head = client.head_object(**where)
    etag = head.get("ETag")
    need(matches(head) and isinstance(etag, str) and etag, "stored object metadata differs: no activation")
    get = client.get_object(**where, IfMatch=etag)
    with contextlib.closing(get["Body"]) as stream:
        need(matches(get) and get.get("ETag") == etag, "stored object changed: no activation")
        # A metadata checksum or ETag is not a substitute for hashing the actual retrieved bytes.
        digest = hashlib.sha256()
        used = 0
        while True:
            chunk = stream.read(min(1024 * 1024, plan.size - used + 1))
            if not chunk:
                break
            used += len(chunk)
            need(used <= plan.size, "stored object too large: no activation")
            digest.update(chunk)
        need(used == plan.size and digest.hexdigest() == plan.sha256, "stored content differs: no activation")
    out = {"object_result": result, "remote_bytes_verified": True, "key": plan.key, "worker_deployed": False,
           "bucket_exposure_checked_by_tool": False, "operator_access_confirmation": access_confirmation}
    if not plan.bootstrap:
        # Do not emit APK_ENABLED=true or perform any deployment. Operator must authorize public serving separately.
        out["inactive_worker_vars"] = {"APK_ENABLED": "false", "APK_VERSION": str(plan.version),
                                       "APK_SHA256": plan.sha256, "APK_SIZE": str(plan.size)}
    return out


def main(argv=None):
    p = argparse.ArgumentParser(description=__doc__, allow_abbrev=False)
    p.add_argument("apk")
    p.add_argument("--bucket", required=True)
    p.add_argument("--current-version", required=True, type=int, help="last versionCode accepted/released to this cohort")
    p.add_argument("--bootstrap", action="store_true", help="private archival copy of the exact shipped v2 only; no release vars")
    p.add_argument("--publish", action="store_true", help="create one immutable object, never change exposure or activate a route")
    p.add_argument("--access-confirmation", choices=("private-confirmed", "public-accepted"),
                   help="owner confirmed no existing public access, or explicitly accepts possible existing exposure")
    p.add_argument("--confirm-object", help="exact bucket/key printed by the prior dry run")
    p.add_argument("--credentials-file", help="owner-only R2 KEY=value file; only accepted with --publish")
    args = p.parse_args(argv)
    need(args.publish or not (args.confirm_object or args.credentials_file or args.access_confirmation), "dry run does not accept credentials or confirmation")
    with inspected(args.apk, args.bucket, args.current_version, args.bootstrap) as (plan, data):
        if args.publish:
            out = publish(plan, data, args.confirm_object, args.credentials_file, access_confirmation=args.access_confirmation)
        else:
            out = {"dry_run": True, "bucket_object": plan.confirmation, "version": plan.version, "size": plan.size,
                   "sha256": plan.sha256, "bootstrap": plan.bootstrap, "signer_sha256": PIN, "network_used": False}
        print(json.dumps(out, indent=2))


if __name__ == "__main__":
    try:
        main()
    except Refusal as error:
        sys.exit(str(error))
    except Exception:
        # Avoid leaking SDK responses, paths, env values or other private data in diagnostics.
        sys.exit("operation failed; no activation performed (check tools/permissions/R2 status locally)")
