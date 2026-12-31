"""Optional: actual S3 client + botocore Stubber, no network or real secrets."""
import io
import tempfile
import unittest
from pathlib import Path
from publish_apk import MIME, new_client, publish
from test_publish_apk import BYTES
import test_publish_apk

try:
    from botocore.stub import Stubber
    from botocore.response import StreamingBody
except ImportError:
    Stubber = None


@unittest.skipIf(Stubber is None, "requires requirements-publish.txt; other tests are stdlib-only")
class SDK(unittest.TestCase):
    def test_bound_conditional_s3_calls(self):
        plan = test_publish_apk.Tests().make()
        # Non-routable account identity, synthetic keys, stubbed before ANY service operation.
        with tempfile.TemporaryDirectory() as d:
            path = Path(d) / "fixture"
            path.write_text("R2_ENDPOINT=https://" + "0"*32 + ".r2.cloudflarestorage.com\n"
                            "R2_BUCKET=test-bucket\nR2_REGION=auto\nR2_ACCESS_KEY_ID=fixture\nR2_SECRET_ACCESS_KEY=fixture\n")
            path.chmod(0o600)
            client = new_client(path, plan.bucket)
        where = {"Bucket": plan.bucket, "Key": plan.key}
        success = {"ResponseMetadata": {"HTTPStatusCode": 200}}
        common = dict(success, ETag='"dummy"', ContentLength=plan.size, ContentType=MIME, Metadata=plan.metadata)
        with Stubber(client) as stub:
            stub.add_response("put_object", success, dict(where, Body=BYTES, ContentLength=plan.size,
                              ContentType=MIME, Metadata=plan.metadata, IfNoneMatch="*"))
            stub.add_response("head_object", common, where)
            stub.add_response("get_object", dict(common, Body=StreamingBody(io.BytesIO(BYTES), len(BYTES))),
                              dict(where, IfMatch='"dummy"'))
            output = publish(plan, BYTES, plan.confirmation, "fake", lambda *a: client, access_confirmation="private-confirmed")
            self.assertTrue(output["remote_bytes_verified"])
            self.assertFalse(output["worker_deployed"])
            stub.assert_no_pending_responses()
