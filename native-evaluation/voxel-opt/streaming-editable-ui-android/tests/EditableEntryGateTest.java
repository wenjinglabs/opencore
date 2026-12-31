package io.opencore.voxelpreview;
final class EditableEntryGateTest {
  static int checks;
  static void check(boolean b){if(!b)throw new AssertionError("entry "+checks);checks++;}
  public static void main(String[] args){
    StreamingEntryGate g=new StreamingEntryGate(),other=new StreamingEntryGate();
    for(StreamingEntryGate.Mode mode:StreamingEntryGate.Mode.values()){
      StreamingEntryGate.Entry t=g.offer(mode);check(t!=null&&g.busy());
      for(StreamingEntryGate.Mode wrong:StreamingEntryGate.Mode.values())if(wrong!=mode)check(g.claim(wrong)==null&&g.busy());
      check(g.claim(mode)==t&&g.offer()==null&&!other.finish(t)&&g.finish(t)&&!g.busy());
    }
    StreamingEntryGate.Entry e=g.offer(StreamingEntryGate.Mode.EDITABLE);check(g.claim()==null);g.cancel(e);check(!g.busy());
    System.out.println("PASS "+checks+" typed "+java.util.Arrays.toString(StreamingEntryGate.Mode.values())+" exact shared handoff checks");
  }
}
