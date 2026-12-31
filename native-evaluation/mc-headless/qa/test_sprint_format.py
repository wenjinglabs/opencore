#!/usr/bin/env python3
"""Parser fixture only: no JVM, server JAR, EULA write or world access."""
import pathlib
import sys
import unittest
sys.path.insert(0,str(pathlib.Path(__file__).resolve().parents[1]))
from mc_server import SPRINT
class SprintFormat(unittest.TestCase):
    def test_vanilla_1218_format(self):
        for tps,mspt in [("180","5.53"),("200","5.00")]:
            text=f"[17:42:58] [Server thread/INFO]: Sprint completed with {tps} ticks per second, or {mspt} ms per tick"
            m=SPRINT.fullmatch(text)
            self.assertIsNotNone(m);self.assertEqual(m.groups(),(tps,mspt))
    def test_historical_fixture_format(self):
        m=SPRINT.fullmatch("[Server thread/INFO]: Sprint completed with an average of 500.00 ticks per second, or 2.00 ms per tick")
        self.assertIsNotNone(m);self.assertEqual(m.groups(),("500.00","2.00"))
    def test_reject_echo_negative_and_wrong_logger(self):
        sample="Sprint completed with 180 ticks per second, or 5.53 ms per tick"
        for line in [sample,"[Server thread/ERROR]: "+sample,"[Server thread/INFO]: echoed "+sample,
                     "[Server thread/INFO]: "+sample+" extra","[Server thread/INFO]: "+sample.replace("180","-180")]:
            self.assertIsNone(SPRINT.search(line))
if __name__=="__main__":unittest.main()
