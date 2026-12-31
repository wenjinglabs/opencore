package io.opencore.voxelpreview;

/** Single bounded process-memory handoff between validated inspector and internal viewer. */
final class TypedPreviewHandoff {
    static final class Payload {
        private final byte[] section;
        final int knownFaces,deferredFaces;
        final int x,y,z;
        private Payload(byte[] section,int known,int deferred,int x,int y,int z){
            this.section=section.clone();knownFaces=known;deferredFaces=deferred;this.x=x;this.y=y;this.z=z;
        }
        byte[] copyForNative(){return section.clone();}
    }
    // Never persisted in Intent/Bundle/files. Native revalidates even this verified input.
    private static Payload pending,active;
    private TypedPreviewHandoff(){}
    static Payload fromVerified(byte[] bytes,int[] report){
        if(bytes==null||bytes.length!=TypedSectionInspector.FILE_BYTES||report==null||
                report.length!=TypedSectionInspector.WORDS||report[1]!=0||report[2]!=0||
                report[14]<0||report[14]>24576||report[15]<0||report[15]>1536)
            return null;
        return new Payload(bytes,report[14],report[15],report[3],report[4],report[5]);
    }
    static synchronized boolean offer(Payload payload){
        if(payload==null||pending!=null||active!=null)return false;
        pending=payload;return true;
    }
    static synchronized Payload claim(){
        if(active!=null||pending==null)return null;
        active=pending;pending=null;return active;
    }
    static synchronized void cancelPending(Payload expected){
        if(pending==expected)pending=null;
    }
    static synchronized void cancelUnclaimed(){pending=null;}
    static synchronized void finish(Payload expected){
        if(active==expected)active=null;
    }
}
