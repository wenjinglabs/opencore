package io.opencore.voxelpreview;

/** One explicit launcher handoff. No Intent/Bundle path, seed or old session state accepted. */
final class StreamingEntryGate {
    enum Mode { ROAM,BENCHMARK,EDITABLE,SCENE3D,EDITABLE3D,FINITE3D }
    static final class Entry {private final StreamingEntryGate owner;private final Mode mode;private Entry(StreamingEntryGate owner,Mode mode){this.owner=owner;this.mode=mode;}}
    private Entry pending,active;
    synchronized Entry offer(){return offer(Mode.ROAM);}
    synchronized Entry offer(Mode mode){if(mode==null||pending!=null||active!=null)return null;pending=new Entry(this,mode);return pending;}
    synchronized Entry claim(){return claim(Mode.ROAM);}
    synchronized Entry claim(Mode mode){if(mode==null||active!=null||pending==null||pending.mode!=mode)return null;active=pending;pending=null;return active;}
    synchronized boolean busy(){return pending!=null||active!=null;}
    synchronized void cancel(Entry expected){if(expected!=null&&expected.owner==this&&pending==expected)pending=null;}
    synchronized void cancelUnclaimed(){pending=null;}
    synchronized boolean active(Entry expected){return expected!=null&&expected.owner==this&&active==expected;}
    synchronized boolean finish(Entry expected){if(!active(expected))return false;active=null;return true;}
}
