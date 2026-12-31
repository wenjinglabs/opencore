package io.opencore.voxelpreview;

/** One explicit launcher handoff. No Intent/Bundle path, seed or old session state accepted. */
final class StreamingEntryGate {
    static final class Entry {private final StreamingEntryGate owner;private Entry(StreamingEntryGate owner){this.owner=owner;}}
    private Entry pending,active;
    synchronized Entry offer(){if(pending!=null||active!=null)return null;pending=new Entry(this);return pending;}
    synchronized Entry claim(){if(active!=null||pending==null)return null;active=pending;pending=null;return active;}
    synchronized void cancel(Entry expected){if(expected!=null&&expected.owner==this&&pending==expected)pending=null;}
    synchronized void cancelUnclaimed(){pending=null;}
    synchronized boolean active(Entry expected){return expected!=null&&expected.owner==this&&active==expected;}
    synchronized boolean finish(Entry expected){if(!active(expected))return false;active=null;return true;}
}
