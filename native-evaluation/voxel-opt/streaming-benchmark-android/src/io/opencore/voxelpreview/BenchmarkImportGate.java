package io.opencore.voxelpreview;

/** Exact one-use picker/read/validated-plan handoff; Activity recreation loses unclaimed plan. */
final class BenchmarkImportGate {
    static final class Ticket {private final BenchmarkImportGate owner;private Ticket(BenchmarkImportGate owner){this.owner=owner;}}
    private Ticket picker,reading;
    private BenchmarkPlan ready;
    synchronized Ticket choose(){
        if(picker!=null||reading!=null)return null;ready=null;return picker=new Ticket(this);
    }
    synchronized boolean beginRead(Ticket t){if(t==null||t.owner!=this||picker!=t||reading!=null)return false;picker=null;reading=t;return true;}
    synchronized boolean cancelPicker(Ticket t){if(t==null||picker!=t)return false;picker=null;return true;}
    synchronized boolean finishRead(Ticket t,BenchmarkPlan plan){
        if(t==null||reading!=t)return false;reading=null;ready=plan;return true;
    }
    synchronized BenchmarkPlan ready(){return ready;}
    synchronized boolean consume(BenchmarkPlan exact){if(exact==null||ready!=exact)return false;ready=null;return true;}
    synchronized boolean busy(){return picker!=null||reading!=null;}
    /** Preserve only explicit in-flight document picker across its expected Activity pause. */
    synchronized void pause(){if(picker==null){reading=null;ready=null;}}
    synchronized void destroy(){picker=reading=null;ready=null;}
}
