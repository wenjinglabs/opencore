package io.opencore.voxelpreview;

/** Generation/sequence gate for native-confirmed finite inventory UI.
 * No JNI, gameplay or data persistence. Event-only synchronization; idle frames may
 * check volatile queuedSync and epoch without allocation or locking.
 */
final class FiniteInventoryGate {
    static final class Publication {
        private final FiniteInventoryGate owner;
        final long epoch,sequence;final boolean commandCompletion;
        final FiniteDemoContract.Info info;
        final String notice;
        private Publication(FiniteInventoryGate owner,long epoch,long sequence,boolean command,FiniteDemoContract.Info info,String notice){
            this.owner=owner;this.epoch=epoch;this.sequence=sequence;commandCompletion=command;this.info=info;this.notice=notice;
        }
    }
    private volatile long epoch,queuedSync,pendingCommand;
    private long issuedSequence,appliedSequence;
    synchronized long requestSync(){epoch++;queuedSync=epoch;pendingCommand=0;return epoch;}
    synchronized long beginCommand(){
        if(pendingCommand!=0)return 0;
        epoch++;pendingCommand=epoch;queuedSync=0;return epoch;
    }
    long currentEpoch(){return epoch;}
    boolean current(long token){return token>0&&epoch==token;}
    boolean pending(){return pendingCommand!=0;}
    long pollSync(){
        if(queuedSync==0)return 0;
        synchronized(this){long token=queuedSync;queuedSync=0;return current(token)?token:0;}
    }
    synchronized boolean consumeSync(long token){if(token==0||queuedSync!=token||!current(token))return false;queuedSync=0;return true;}
    synchronized Publication publication(long token,boolean command,FiniteDemoContract.Info info,String notice){
        if(!current(token)||command&&pendingCommand!=token)return null;
        return new Publication(this,token,++issuedSequence,command,info,notice);
    }
    synchronized boolean accept(Publication p){
        if(p==null||p.owner!=this||!current(p.epoch)||p.sequence<=appliedSequence)return false;
        if(p.commandCompletion){if(pendingCommand!=p.epoch)return false;pendingCommand=0;}
        else if(pendingCommand!=0)return false; // ordinary frame snapshot cannot settle command
        appliedSequence=p.sequence;return true;
    }
    synchronized boolean usable(long confirmedEpoch){return current(confirmedEpoch)&&pendingCommand==0;}
}
