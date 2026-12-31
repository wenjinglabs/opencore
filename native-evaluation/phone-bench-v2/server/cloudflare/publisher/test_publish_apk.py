import contextlib
import hashlib
import io
import os
import tempfile
import unittest
from pathlib import Path
from unittest.mock import patch

import publish_apk as m

BYTES = b"synthetic APK; not a signed binary"
DIGEST = hashlib.sha256(BYTES).hexdigest()
BADGING = f"package: name='{m.PACKAGE}' versionCode='3' versionName='0.3'\nminSdkVersion:'26'\ntargetSdkVersion:'35'\nnative-code: 'arm64-v8a'\n"
SIGNER = f"Verified using v2 scheme (APK Signature Scheme v2): true\nNumber of signers: 1\nSigner #1 certificate SHA-256 digest: {m.PIN}\n"


class Conflict(Exception):
    def __init__(self, code):
        self.response = {"ResponseMetadata": {"HTTPStatusCode": code}}


class LocalStore:
    def __init__(self):
        self.db = {}
        self.log = []
        self.fail_with = None
        self.read_override = None

    def put_object(self, Bucket, Key, Body, ContentType, ContentLength, Metadata, IfNoneMatch):
        assert IfNoneMatch == "*"
        loc = (Bucket, Key)
        self.log.append(("put", loc))
        if self.fail_with:
            raise Conflict(self.fail_with)
        if loc in self.db:
            raise Conflict(412)
        assert len(Body) == ContentLength
        self.db[loc] = (Body, ContentType, dict(Metadata))
        return {"ResponseMetadata": {"HTTPStatusCode": 200}}

    def result(self, loc):
        b, typ, meta = self.db[loc]
        return {"ContentLength": len(b), "ContentType": typ, "Metadata": meta,
                "ETag": '"test-etag"', "ResponseMetadata": {"HTTPStatusCode": 200}}

    def head_object(self, Bucket, Key):
        self.log.append(("head", (Bucket, Key)))
        return self.result((Bucket, Key))

    def get_object(self, Bucket, Key, IfMatch):
        assert IfMatch == '"test-etag"'
        self.log.append(("get", (Bucket, Key)))
        return dict(self.result((Bucket, Key)), Body=io.BytesIO(
            self.db[(Bucket, Key)][0] if self.read_override is None else self.read_override))


class Tests(unittest.TestCase):
    def setUp(self):
        self.p = self.make()
        self.s = LocalStore()
        self.where = ("test-bucket", self.p.key)

    def make(self, b=BADGING, s=SIGNER, d=DIGEST, size=len(BYTES), bucket="test-bucket", v=2, bootstrap=False):
        return m.validate(b, s, d, size, bucket, v, bootstrap)

    def publish(self):
        return m.publish(self.p, BYTES, self.p.confirmation, "fixture", lambda *args: self.s, access_confirmation="private-confirmed")

    def test_key(self):
        self.assertEqual(self.p.key, f"opencore-bench/releases/v3/{DIGEST}.apk")

    def test_wrong_app_abi_or_signer(self):
        for b, s in [(BADGING.replace(m.PACKAGE, "unrelated.app"), SIGNER),
                     (BADGING.replace("arm64-v8a", "x86"), SIGNER),
                     (BADGING.replace("'arm64-v8a'", "'arm64-v8a' 'armeabi-v7a'"), SIGNER),
                     (BADGING.replace("minSdkVersion:'26'", "minSdkVersion:'27'"), SIGNER),
                     (BADGING.replace("targetSdkVersion:'35'", "targetSdkVersion:'21'"), SIGNER),
                     (BADGING.replace("versionName", "split"), SIGNER),
                     (BADGING.replace("versionName", "versionCodeMajor"), SIGNER),
                     (BADGING, SIGNER.replace(m.PIN, "0"*64)),
                     (BADGING, SIGNER.replace("signers: 1", "signers: 2")),
                     (BADGING, SIGNER.replace("true", "false")),
                     (BADGING, SIGNER + "Signer #2 certificate SHA-256 digest: "+"0"*64+"\n")]:
            with self.subTest(b=b, s=s), self.assertRaises(m.Refusal):
                self.make(b, s)

    def test_current_or_older_rejected(self):
        for old in [1, 3, 4, 2**31]:
            with self.subTest(old=old), self.assertRaises(m.Refusal):
                self.make(v=old)

    def test_size_bucket(self):
        for size, bucket in [(0, "abc"), (m.LIMIT + 1, "abc"), (1, "../prod"), (1, "ab"), (1, "a"*64)]:
            with self.subTest(size=size, bucket=bucket), self.assertRaises(m.Refusal):
                self.make(size=size, bucket=bucket)

    def test_verify_private_snapshot(self):
        with tempfile.TemporaryDirectory() as d:
            orig = Path(d) / "a.apk"
            orig.write_bytes(BYTES)
            seen = []
            def runner(cmd):
                snapshot = Path(cmd[-1])
                seen.append(snapshot)
                self.assertNotEqual(orig, snapshot)
                self.assertEqual(snapshot.read_bytes(), BYTES)
                orig.write_bytes(b"changed")
                return SIGNER if cmd[0] == "apksigner" else BADGING
            with m.inspected(orig, "test-bucket", 2, runner=runner) as (plan, data):
                self.assertEqual((plan, data), (self.p, BYTES))
            self.assertEqual(len(seen), 2)
            self.assertEqual(*seen)
            self.assertFalse(seen[0].exists())

    def test_no_credential_or_network_in_plan(self):
        with patch.object(m, "inspected", return_value=contextlib.nullcontext((self.p, BYTES))), \
             patch.object(m, "publish", side_effect=AssertionError), contextlib.redirect_stdout(io.StringIO()) as out:
            m.main(["x.apk", "--bucket", "test-bucket", "--current-version", "2"])
            self.assertIn('"network_used": false', out.getvalue())
        with self.assertRaises(m.Refusal):
            m.main(["x.apk", "--bucket", "test-bucket", "--current-version", "2", "--credentials-file", "not-read"])

    def test_access_decision_required(self):
        for attestation in [None, "", "different"]:
            with self.assertRaises(m.Refusal):
                m.publish(self.p, BYTES, self.p.confirmation, "fixture", lambda *a: self.fail("client opened"),
                          access_confirmation=attestation)

    def test_wrong_confirmation_no_client(self):
        for confirmation, path in [(self.p.key, "fixture"), ("wrong/"+self.p.key, "fixture"), (self.p.confirmation, None)]:
            with self.subTest(confirmation=confirmation), self.assertRaises(m.Refusal):
                m.publish(self.p, BYTES, confirmation, path, lambda *args: self.fail("client opened"), access_confirmation="private-confirmed")
        with self.assertRaises(m.Refusal):
            m.publish(self.p, b"changed", self.p.confirmation, "test", lambda *args: self.fail("client opened"), access_confirmation="private-confirmed")

    def test_conditional_create_reuse_and_scope(self):
        unrelated = ("test-bucket", "other/assets.apk")
        self.s.db[unrelated] = (b"unchanged", "x", {})
        out = self.publish()
        self.assertEqual(out["object_result"], "created")
        self.assertFalse(out["worker_deployed"])
        self.assertEqual(out["inactive_worker_vars"], dict(APK_ENABLED="false", APK_VERSION="3",
                         APK_SIZE=str(len(BYTES)), APK_SHA256=DIGEST))
        self.assertEqual(self.publish()["object_result"], "already-present")
        self.assertEqual([op for op, loc in self.s.log], ["put", "head", "get"] * 2)
        self.assertEqual({loc for op,loc in self.s.log}, {self.where})
        self.assertEqual(self.s.db[unrelated], (b"unchanged", "x", {}))

    def test_public_accepted_not_represented_as_private(self):
        out = m.publish(self.p, BYTES, self.p.confirmation, "fixture", lambda *a: self.s,
                        access_confirmation="public-accepted")
        self.assertEqual(out["operator_access_confirmation"], "public-accepted")
        self.assertFalse(out["bucket_exposure_checked_by_tool"])
        self.assertNotIn("private_object", out)
        self.assertFalse(out["worker_deployed"])

    def test_metadata_and_actual_readback_required(self):
        for data, mime, meta in [(b"X"*len(BYTES), m.MIME, self.p.metadata), (b"bad", m.MIME, self.p.metadata),
                                 (BYTES, m.MIME, {}), (BYTES, "other", self.p.metadata)]:
            self.s.db[self.where] = (data, mime, meta)
            with self.subTest(mime=mime, data=data), self.assertRaises(m.Refusal):
                self.publish()
            self.assertEqual(self.s.db[self.where], (data, mime, meta))
        self.s.db[self.where] = (BYTES, m.MIME, self.p.metadata)
        for response_body in [BYTES[:-1], BYTES + b"x"]:
            self.s.read_override = response_body
            with self.assertRaises(m.Refusal):
                self.publish()

    def test_no_unconditional_retry(self):
        for code in [403, 409, 500, 503]:
            self.s.log.clear()
            self.s.fail_with = code
            with self.subTest(code=code), self.assertRaises(m.Refusal):
                self.publish()
            self.assertEqual(self.s.log, [("put", self.where)])

    def test_private_bootstrap_no_update(self):
        old = BADGING.replace("versionCode='3'", "versionCode='2'")
        with self.assertRaises(m.Refusal):
            self.make(old, bootstrap=True)
        with self.assertRaises(m.Refusal):
            self.make(d=m.BOOT_HASH, bootstrap=True)
        # Test only the exact-byte policy boundary using a mocked published digest; no real signature or APK.
        with patch.object(m, "BOOT_HASH", DIGEST):
            self.p = self.make(old, bootstrap=True)
            out = self.publish()
        self.assertNotIn("inactive_worker_vars", out)
        self.assertFalse(out["worker_deployed"])

    def test_credential_file_fails_closed(self):
        # Synthetic endpoint and values only. No boto3 client is constructed.
        raw = ("R2_ENDPOINT=https://" + "0"*32 + ".r2.cloudflarestorage.com\nR2_REGION=auto\n"
               "R2_BUCKET=test-bucket\nR2_ACCESS_KEY_ID=fixture-id\nR2_SECRET_ACCESS_KEY=fixture-secret\n")
        with tempfile.TemporaryDirectory() as d:
            path = Path(d)/"sample"
            path.write_text(raw)
            path.chmod(0o600)
            self.assertEqual(m.private_config(path, "test-bucket")["R2_REGION"], "auto")
            with self.assertRaises(m.Refusal):
                m.private_config(path, "other-bucket")
            for malformed in [raw + "R2_REGION=auto\n", raw.replace(".r2.cloudflarestorage.com", ".invalid.example")]:
                path.write_text(malformed)
                with self.assertRaises(m.Refusal):
                    m.private_config(path, "test-bucket")
            path.write_text(raw)
            path.chmod(0o644)
            with self.assertRaises(m.Refusal):
                m.private_config(path, "test-bucket")
            link = Path(d)/"link"
            link.symlink_to(path)
            with self.assertRaises(OSError):
                m.private_config(link, "test-bucket")


if __name__ == "__main__":
    unittest.main()
