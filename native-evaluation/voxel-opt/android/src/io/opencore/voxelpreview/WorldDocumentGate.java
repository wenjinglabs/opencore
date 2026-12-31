package io.opencore.voxelpreview;

/** Main-thread-only game picker token; cancellation never grants export or save mutations. */
final class WorldDocumentGate {
    private static final int NONE=0, EXPORT=1, INSPECT=2;
    private int pending;
    private byte[] snapshot;

    boolean busy(){return pending!=NONE;}
    boolean suppressAutosave(boolean preparing){return preparing||busy();}
    boolean startExport(byte[] validated){
        if(busy())return false;
        try{WorldBackup.inspect(validated);}catch(WorldBackup.Invalid bad){return false;}
        // Source validated on the GL thread and here; copy once at explicit user export.
        snapshot=validated.clone();pending=EXPORT;return true;
    }
    boolean startInspection(){
        if(busy())return false;
        snapshot=null;pending=INSPECT;return true;
    }
    byte[] finishExport(boolean accepted){
        if(pending!=EXPORT)return null;
        byte[] result=accepted?snapshot:null;clear();return result;
    }
    boolean finishInspection(boolean accepted){
        if(pending!=INSPECT)return false;
        clear();return accepted;
    }
    void clear(){pending=NONE;snapshot=null;}
}
