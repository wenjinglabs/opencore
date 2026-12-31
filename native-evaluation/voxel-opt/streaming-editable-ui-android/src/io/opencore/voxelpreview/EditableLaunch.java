package io.opencore.voxelpreview;

import android.app.Activity;
import android.content.Context;
import android.content.Intent;
import android.widget.Toast;

/** One app-local original editable lease. Never persists authority or user data in Intent/Bundle. */
final class EditableLaunch {
    static final class Lease {
        final StreamingEntryGate.Entry entry;final boolean create;final int x,z;final EditableRoute route;
        boolean attached,parking;
        private Lease(StreamingEntryGate.Entry entry,boolean create,int x,int z,Context app){
            this.entry=entry;this.create=create;this.x=x;this.z=z;
            route=new EditableRoute(EditableStreamingActivity.api(app));
        }
    }
    private static Lease pending,active;
    private static boolean resumePending;
    private EditableLaunch(){}
    static synchronized boolean open(Activity a,boolean create,int x,int z){
        if(a==null||a.isFinishing()||a.isDestroyed()||!EditableNativeContract.center(x,z)||pending!=null||active!=null)return false;
        StreamingEntryGate.Entry t=StreamingPreviewLaunch.GATE.offer(StreamingEntryGate.Mode.EDITABLE);
        if(t==null){Toast.makeText(a,"已有原生会话，先退出或等待清理",Toast.LENGTH_SHORT).show();return false;}
        pending=new Lease(t,create,x,z,a.getApplicationContext());
        try{a.startActivity(new Intent(a,EditableStreamingActivity.class));return true;}
        catch(RuntimeException unavailable){StreamingPreviewLaunch.GATE.cancel(t);pending=null;return false;}
    }
    static synchronized boolean canResume(){return active!=null&&!active.attached&&!active.parking&&!resumePending&&active.route.canResumeParked();}
    static synchronized boolean hasLease(){return active!=null||pending!=null;}
    static synchronized boolean resume(Activity a){
        if(a==null||a.isFinishing()||a.isDestroyed()||!canResume())return false;
        resumePending=true;try{a.startActivity(new Intent(a,EditableStreamingActivity.class));return true;}
        catch(RuntimeException unavailable){resumePending=false;return false;}
    }
    static synchronized Lease claim(){
        if(resumePending&&active!=null&&!active.attached&&!active.parking&&StreamingPreviewLaunch.GATE.active(active.entry)&&active.route.canResumeParked()){
            resumePending=false;active.attached=true;return active;
        }
        StreamingEntryGate.Entry t=StreamingPreviewLaunch.GATE.claim(StreamingEntryGate.Mode.EDITABLE);
        if(t==null)return null;Lease l=pending;pending=null;
        if(l==null||l.entry!=t){StreamingPreviewLaunch.GATE.finish(t);return null;}
        active=l;l.attached=true;return l;
    }
    static synchronized void cancelUnclaimed(){resumePending=false;if(pending!=null){StreamingPreviewLaunch.GATE.cancel(pending.entry);pending=null;}}
    static synchronized void parking(Lease l){if(l==active&&l.attached)l.parking=true;}
    static synchronized void parked(Lease l,boolean detached){if(l==active){l.parking=false;if(detached)l.attached=false;}}
    /** Exact confirmed CPU close, OR open returned no positive handle (no native CPU lease). */
    static synchronized boolean finish(Lease l,boolean noOpenLease){
        if(l==null||l!=active||(!l.route.closed()&&!(noOpenLease&&l.route.session()==0)))return false;
        if(!StreamingPreviewLaunch.GATE.finish(l.entry))return false;
        active=null;resumePending=false;return true;
    }
}
