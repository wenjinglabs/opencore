package io.opencore.voxelpreview;

/**
 * Experimental advisory only. Never mutates the renderer, settings, callback
 * timing, graphics quality, simulation or a diagnostic run. One owner calls it
 * outside the GL hot path with completed disjoint same-scene windows.
 */
final class CallbackAdvisor {
    static final long SECOND=1_000_000_000L, MIN_WINDOW=10*SECOND, MAX_WINDOW=20*SECOND;
    static final long COOLDOWN=30*SECOND, MAX_GAP=2*SECOND;
    enum Advice { HOLD, SUGGEST_30, SUGGEST_60 }
    static final class Sample {
        final Object scope;
        final long start,end,wall95Upper,interval95Upper;
        final int callbacks,sampled,thermal;
        final boolean valid;
        Sample(Object scope,long start,long end,long wall95Upper,long interval95Upper,int callbacks,int sampled,int thermal,boolean valid){
            this.scope=scope;this.start=start;this.end=end;this.wall95Upper=wall95Upper;
            this.interval95Upper=interval95Upper;this.callbacks=callbacks;this.sampled=sampled;this.thermal=thermal;this.valid=valid;
        }
    }
    private Object scope;
    private int current,ceiling,hot,over,cool;
    private long end,lastAccepted;
    CallbackAdvisor(){}
    void configure(Object newScope,int callbackTarget,int userCeiling,long now) {
        if(newScope==null||(callbackTarget!=30&&callbackTarget!=60)||(userCeiling!=30&&userCeiling!=60)||callbackTarget>userCeiling||now<=0)throw new IllegalArgumentException("explicit scope / target");
        scope=newScope;current=callbackTarget;ceiling=userCeiling;end=lastAccepted=now;hot=over=cool=0;
    }
    void reset(){scope=null;current=ceiling=hot=over=cool=0;end=lastAccepted=0;}
    private void clearEvidence(){hot=over=cool=0;}
    Advice sample(Sample s){
        if(s==null||scope==null||s.scope!=scope)return Advice.HOLD; // foreign never resets current scope
        if(s.start<end||s.end<=s.start)return Advice.HOLD; // stale never consumes evidence
        if(s.start-end>MAX_GAP){clearEvidence();}
        long duration=s.end-s.start;
        end=s.end;
        if(!s.valid||duration<MIN_WINDOW||duration>MAX_WINDOW||
           s.callbacks<1||s.callbacks>2400||s.sampled<32||s.sampled>s.callbacks||
           s.wall95Upper<=0||s.wall95Upper>duration||
           s.interval95Upper<=0||s.interval95Upper>duration||
           s.thermal< -1||s.thermal>6){
            clearEvidence();return Advice.HOLD;
        }
        // Readings are explicit optional Android Thermal API statuses: -1 unknown.
        // SEVERE(3) or worse is not a reason to experiment with a higher rate.
        boolean serious=s.thermal>=3;
        boolean knownCool=s.thermal==0||s.thermal==1;
        long period=SECOND/current;
        // Thresholds are hypotheses for controlled test, not Android guarantees.
        // Overload uses both wall work and observed callback interval evidence,
        // or sustained severe thermal, never a displayed-FPS inference.
        boolean expensive=s.wall95Upper>=period*9/10&&s.interval95Upper>period*5/4;
        hot=serious?Math.min(hot+1,2):0;
        over=expensive?Math.min(over+1,2):0;
        // At 30 Hz, prove headroom against a *60 Hz work* budget, not 30 Hz.
        boolean canTrial=knownCool&&s.wall95Upper<=SECOND/60*7/10&&
            s.interval95Upper<=period*11/10&&s.callbacks*SECOND>=duration*(current-3);
        cool=canTrial?Math.min(cool+1,3):0;
        if(end-lastAccepted<COOLDOWN)return Advice.HOLD;
        if(current==60&&(hot>=2||over>=2))return Advice.SUGGEST_30;
        if(current==30&&ceiling==60&&cool>=3)return Advice.SUGGEST_60;
        return Advice.HOLD;
    }
    /** Only an explicit caller/user application can update state. Reconfigure
     * scope for actual mode change; no advice can change the setting itself. */
}
