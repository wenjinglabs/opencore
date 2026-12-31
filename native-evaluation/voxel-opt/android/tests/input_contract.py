#!/usr/bin/env python3
"""Exercises the actual Java input-only helper on a host JVM; not Android event or GL execution."""
from pathlib import Path
import subprocess,tempfile
src=Path(__file__).resolve().parents[1]/"src/io/opencore/voxelpreview/MainActivity.java"
s=src.read_text(encoding='utf-8')
flags=s[s.index('    private static final int MOVE_LEFT'):s.index('    private final Input input')]
helper=s[s.index('    static final class Input {'):s.index('    private final class GameView')]
test = r"""
    static void check(boolean v){if(!v)throw new AssertionError();}
    public static void main(String[] unused){
        Input i=new Input();float[] f=new float[4];int[] a=new int[1];
        i.consume(f,a);check(f[0]==0&&f[1]==0&&a[0]==0);
        i.hold(MOVE_FORWARD,true);i.hold(MOVE_RIGHT,true);
        i.look(0.2f,0.3f);i.pulse(ACTION_REMOVE);i.pulse(ACTION_JUMP);
        i.consume(f,a);check(f[0]>0.70f&&f[1]>0.70f&&f[2]==0.2f&&f[3]==0.3f&&a[0]==5);
        i.consume(f,a);check(f[0]>0.70f&&f[1]>0.70f&&f[2]==0&&f[3]==0&&a[0]==0);
        i.hold(MOVE_RIGHT,false);i.consume(f,a);check(f[0]==0&&f[1]==1);
        i.hold(MOVE_BACK,true);i.consume(f,a);check(f[1]==0);
        i.look(-100f,100f);i.consume(f,a);check(f[2]==-1.5f&&f[3]==1.5f);
        i.pulse(ACTION_PLACE);check(i.hasPending(ACTION_PLACE)&&!i.hasPending(ACTION_REMOVE));
        i.consume(f,a);check(a[0]==ACTION_PLACE&&!i.hasPending(ACTION_PLACE));
        i.pulse(ACTION_PLACE);i.clear();i.consume(f,a);check(f[0]==0&&f[1]==0&&f[2]==0&&f[3]==0&&a[0]==0);
        System.out.println("PASS input hold/release, normalized diagonal, opposite gestures, bounded drag, one-frame pulses, clear");
    }
"""
with tempfile.TemporaryDirectory() as t:
    file=Path(t)/"Fixture.java"
    file.write_text("public class Fixture {\n"+flags+helper+test+"}\n",encoding='utf-8')
    subprocess.run(["java",str(file)],check=True)
