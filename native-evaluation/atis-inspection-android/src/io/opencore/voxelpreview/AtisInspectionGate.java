// SPDX-License-Identifier: Apache-2.0
package io.opencore.voxelpreview;

import java.util.concurrent.atomic.AtomicInteger;

/** Instance/visit-bound picker and exact one-worker read. No URI retained in
 * this gate. Revocation never means an already-claimed provider returned. */
final class AtisInspectionGate {
    private static final AtomicInteger REQUEST=new AtomicInteger(0x5100);
    static final class Ticket {
        final int request;
        private final AtisInspectionGate gate;
        private Thread worker;
        private boolean revoked,decode,done;
        private Ticket(AtisInspectionGate gate,int request){this.gate=gate;this.request=request;}
    }
    private final Thread ui=Thread.currentThread();
    private Ticket picker,ready,work;
    private boolean active,dead;
    private void ui(){if(Thread.currentThread()!=ui)throw new IllegalStateException("main thread");}
    private boolean exact(Ticket t){return t!=null&&t.gate==this;}
    synchronized boolean live(){ui();return active&&!dead;}
    synchronized boolean busy(){ui();return picker!=null||ready!=null||work!=null;}
    synchronized void foreground(boolean now){
        ui();if(dead)return;if(active==now)return;active=now;
        if(!now){ready=null;revokeWork();}
        // Preserve only exact outstanding picker across its expected takeover/pause.
    }
    private void revokeWork(){if(work!=null){work.revoked=true;if(work.done)work=null;}}
    synchronized Ticket choose(){
        ui();if(!active||dead||busy())return null;
        int code=REQUEST.getAndUpdate(x->x>=0x7fff?0x8000:x+1);
        if(code>0x7fff)return null; // no request id reuse in process
        return picker=new Ticket(this,code);
    }
    synchronized boolean cancelPicker(Ticket t){
        ui();if(!exact(t)||picker!=t)return false;picker=null;return true;
    }
    synchronized boolean matchesPicker(int request){ui();return picker!=null&&picker.request==request&&!dead;}
    synchronized Ticket result(int request,boolean selected){
        ui();if(!matchesPicker(request))return null;
        Ticket t=picker;picker=null;
        if(!selected||dead)return null;
        return ready=t;
    }
    synchronized boolean ready(Ticket t){ui();return active&&!dead&&exact(t)&&ready==t;}
    synchronized boolean dispatch(Ticket t){
        ui();if(!ready(t)||work!=null)return false;ready=null;work=t;return true;
    }
    synchronized boolean rejectSubmission(Ticket t){
        ui();if(!exact(t)||work!=t||t.worker!=null||t.done)return false;work=null;return true;
    }
    private boolean worker(Ticket t){return exact(t)&&work==t&&Thread.currentThread()!=ui&&t.worker==Thread.currentThread();}
    synchronized boolean claim(Ticket t){
        if(Thread.currentThread()==ui||!exact(t)||work!=t||t.worker!=null||t.done)return false;
        // Mark actual runner even when canceled while queued: only its
        // completion may clear the old work reservation.
        t.worker=Thread.currentThread();
        return active&&!dead&&!t.revoked;
    }
    synchronized boolean allowed(Ticket t){return worker(t)&&active&&!dead&&!t.revoked&&!t.decode&&!t.done;}
    synchronized boolean authorizeDecode(Ticket t){if(!allowed(t))return false;t.decode=true;return true;}
    synchronized boolean complete(Ticket t){
        if(!worker(t)||t.done)return false;
        t.done=true;if(t.revoked||dead||!active)work=null;
        return true;
    }
    synchronized boolean take(Ticket t){
        ui();if(!exact(t)||work!=t||!t.done||t.revoked||!active||dead)return false;
        work=null;return true;
    }
    synchronized void pause(){ui();if(dead)return;active=false;ready=null;revokeWork();}
    synchronized void cancelCurrent(){ui();picker=ready=null;revokeWork();}
    synchronized void destroy(){
        ui();dead=true;active=false;picker=ready=null;revokeWork();
    }

    /** Separate explicit internal Activity launch handoff; no Intent payload. */
    static final class Launch {
        static final class Entry {private Entry(){}}
        private final Thread ui=Thread.currentThread();
        private Entry pending,active;
        private void check(){if(Thread.currentThread()!=ui)throw new IllegalStateException("main thread");}
        Entry offer(){check();if(pending!=null||active!=null)return null;return pending=new Entry();}
        Entry claim(){check();if(pending==null||active!=null)return null;active=pending;pending=null;return active;}
        boolean cancel(Entry e){check();if(e==null||e!=pending)return false;pending=null;return true;}
        void cancelUnclaimed(){check();pending=null;}
        boolean finish(Entry e){check();if(e==null||active!=e)return false;active=null;return true;}
    }
}
