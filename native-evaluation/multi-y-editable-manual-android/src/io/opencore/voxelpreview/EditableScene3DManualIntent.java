package io.opencore.voxelpreview;

/** Pure bounded one-request UI sequencing; no native calls, timer, replay,
 * automatic placement/movement/save or indefinite drawing. Current route
 * and coordinator remain the only actual receipt authority. */
final class EditableScene3DManualIntent {
    enum Next { WAIT,DRAW,PRESENT,STAGE,DONE,STOP }
    private enum Phase { AFTER_ACTION, BEFORE_DRAW, AFTER_DRAW, AFTER_PRESENT, STAGING }
    private final Object visit;
    private final long lease,generation,ticket;
    private long route;
    private final boolean acquire;
    private Phase phase;
    private int staged,total;
    private boolean startedStage,terminal;
    private EditableScene3DManualIntent(Object visit,long lease,long gen,long route,long ticket,Phase p,boolean acquire,int staged,int total){
        this.visit=visit;this.lease=lease;generation=gen;this.route=route;this.ticket=ticket;phase=p;this.acquire=acquire;this.staged=staged;this.total=total;
    }
    static EditableScene3DManualIntent frame(Object visit,EditableScene3DInfo s,boolean afterAction,boolean acquire){
        if(visit==null||s==null||s.generation()<=0||s.fault()!=0||!s.route()&&!acquire||acquire&&(!afterAction||s.route()))return null;
        return new EditableScene3DManualIntent(visit,s.lease(),s.generation(),s.routeId(),0,afterAction?Phase.AFTER_ACTION:Phase.BEFORE_DRAW,acquire,0,0);
    }
    static EditableScene3DManualIntent stages(Object visit,EditableScene3DInfo s){
        if(visit==null||s==null||s.generation()<=0||!s.pending()||s.ticket()<=0||s.staged()>=s.total()||s.total()>18)return null;
        return new EditableScene3DManualIntent(visit,s.lease(),s.generation(),s.routeId(),s.ticket(),Phase.STAGING,false,s.staged(),s.total());
    }
    boolean awaitingAction(){return !terminal&&phase==Phase.AFTER_ACTION;}
    private Next done(Next n){terminal=true;return n;}
    // Called only by UI after explicit request / coordinator refresh.
    // "pending" does not establish receipt; exact drawReady is required.
    Next next(Object current,EditableScene3DInfo s,boolean live,boolean currentGl,boolean blocked,boolean pending,
              boolean canDraw,boolean drawReady,boolean canPresent,boolean canStage){
        if(terminal||visit!=current||!live||!currentGl||blocked||s==null||s.lease()!=lease||s.generation()!=generation||s.fault()!=0)return done(Next.STOP);
        if(pending)return Next.WAIT;
        if(phase==Phase.STAGING){
            if(!s.pending()||s.ticket()!=ticket||s.total()!=total||s.routeId()!=route)return done(Next.STOP);
            if(startedStage){if(s.staged()!=staged+1)return done(Next.STOP);staged++;}
            else if(s.staged()!=staged)return done(Next.STOP);
            if(staged==total)return done(Next.DONE);
            if(!canStage)return done(Next.STOP);
            startedStage=true;return Next.STAGE;
        }
        if(acquire&&phase==Phase.AFTER_ACTION&&route==0){if(!s.route())return done(Next.STOP);route=s.routeId();}
        if(!s.route()||s.routeId()!=route)return done(Next.STOP);
        if(phase==Phase.AFTER_ACTION||phase==Phase.BEFORE_DRAW){if(!canDraw)return done(Next.STOP);phase=Phase.AFTER_DRAW;return Next.DRAW;}
        if(phase==Phase.AFTER_DRAW){if(!drawReady||!canPresent)return done(Next.STOP);phase=Phase.AFTER_PRESENT;return Next.PRESENT;}
        // Present's native receipt may be refused; caller reads coordinator
        // notice/current canEdit. DONE only means this one-shot ended.
        return done(Next.DONE);
    }
}
