#!/usr/bin/env python3
import pathlib, tempfile, unittest
import xml.etree.ElementTree as ET
from run import verify_report
def xml(names, bad=None, tick=20):
    root=ET.Element("testsuite");suite=ET.SubElement(root,"testsuite")
    for name,fail in names:
        t=ET.SubElement(suite,"testcase",name="opencore:"+name,classname="opencore:"+name)
        if fail:
            ET.SubElement(t,"failure",message=f"(1, -59, -2) Didn't succeed or fail within {tick} ticks")
        if bad:
            bad(t)
    return ET.tostring(root)
class TestReport(unittest.TestCase):
    def test_controls_and_rejections(self):
        with tempfile.TemporaryDirectory() as tmp:
            p=pathlib.Path(tmp)/"r.xml"; wanted={"good":0,"bad":1}
            good=xml([("good",False),("bad",True)])
            p.write_bytes(good)
            self.assertEqual(verify_report(p,1,wanted,20),wanted)
            fixtures=[(good,0),(xml([("good",False)]),1),
                      (xml([("good",False),("good",False)]),1),
                      (xml([("good",False),("alien",True)]),1),
                      (xml([("good",False),("bad",True)],tick=40),1),
                      (xml([("good",False),("bad",True)],lambda t:t.set("classname","wrong")),1),
                      (xml([("good",False),("bad",True)],lambda t:ET.SubElement(t,"skipped")),1),
                      (xml([("good",False),("bad",True)],lambda t:ET.SubElement(t,"error")),1),
                      (good.replace(b"within 20 ticks",b"within 20 ticks extra"),1),
                      (good.replace(b"<testsuite",b"<other",1).replace(b"</testsuite>",b"</other>",1),1),
                      (good+b" "*17000,1)]
            for data,code in fixtures:
                p.write_bytes(data)
                with self.assertRaises((RuntimeError,ET.ParseError)): verify_report(p,code,wanted,20)
            p.unlink();p.symlink_to(pathlib.Path(tmp)/"missing")
            with self.assertRaises(RuntimeError): verify_report(p,1,wanted,20)
if __name__=="__main__":unittest.main()
