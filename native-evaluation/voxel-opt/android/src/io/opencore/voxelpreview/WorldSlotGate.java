package io.opencore.voxelpreview;

/** Main-thread-only launcher action gate for fixed original/typed world slots.
 * It is not the native authority for file existence, occupancy, CAS or save success.
 * A process-wide worker and native store must enforce their own serialization.
 */
final class WorldSlotGate {
    static final int LEGACY = 0, FIRST_TYPED = 1, LAST_TYPED = 3, FINITE=4;
    enum State { UNKNOWN, EMPTY, READY, BLOCKED }
    enum Action { REFRESH, OPEN, CREATE, DUPLICATE, OPEN_PREVIEW }

    /** Immutable adapter output, populated only from checked native/legacy status. */
    static final class Snapshot {
        private final State[] typed;
        private final State finite;
        final boolean legacyCopyEligible;
        Snapshot(State first, State second, State third, boolean legacyCopyEligible) {
            this(first,second,third,State.UNKNOWN,legacyCopyEligible);
        }
        Snapshot(State first, State second, State third, State finite, boolean legacyCopyEligible) {
            if(first==null||second==null||third==null||finite==null)throw new IllegalArgumentException("unknown slot state");
            typed=new State[]{first,second,third};this.finite=finite;this.legacyCopyEligible=legacyCopyEligible;
        }
        State state(int slot){return typedSlot(slot)?typed[slot-FIRST_TYPED]:slot==FINITE?finite:State.UNKNOWN;}
    }
    /** A dialog proposal is not permission to act. Only confirmation in the same visit/list qualifies. */
    static final class Proposal {
        final Action action;
        final int slot;
        private final Object visit;
        private final Token checkedRefresh;
        private Proposal(Action action,int slot,Object visit,Token checkedRefresh){
            this.action=action;this.slot=slot;this.visit=visit;this.checkedRefresh=checkedRefresh;
        }
    }
    static final class Token {
        final Action action;
        final int slot; // -1 for refresh
        private final Object visit;
        private Token(Action action,int slot,Object visit){this.action=action;this.slot=slot;this.visit=visit;}
    }
    private Object visit;
    private Token pending;
    private Snapshot snapshot;
    private Token checkedRefresh;
    private Token launchReserved;

    static boolean typedSlot(int slot){return slot>=FIRST_TYPED&&slot<=LAST_TYPED;}
    static boolean validSlot(int slot){return slot==LEGACY||typedSlot(slot)||slot==FINITE;}
    private void invalidateList(){snapshot=null;checkedRefresh=null;}
    void beginVisit(){if(visit==null){visit=new Object();invalidateList();launchReserved=null;}}
    void endVisit(){visit=null;invalidateList();launchReserved=null;/* pending work must still complete */}
    boolean busy(){return pending!=null||launchReserved!=null;}
    boolean canRefresh(){return visit!=null&&!busy();}
    State state(int slot){return snapshot==null?State.UNKNOWN:snapshot.state(slot);}
    boolean canOpen(int slot){
        // Preserve the old legacy entry even if typed metadata is unavailable. Its own loader verifies VXL.
        return validSlot(slot)&&canRefresh()&&(slot==LEGACY||state(slot)==State.READY);
    }
    boolean canPropose(Action action,int slot){
        return canRefresh()&&(typedSlot(slot)||slot==FINITE)&&state(slot)==State.EMPTY&&
            (action==Action.CREATE||(typedSlot(slot)&&action==Action.DUPLICATE&&snapshot.legacyCopyEligible));
    }
    private Token start(Action action,int slot){pending=new Token(action,slot,visit);return pending;}
    Token beginRefresh(){if(!canRefresh())return null;invalidateList();return start(Action.REFRESH,-1);}
    Token beginOpen(int slot){return canOpen(slot)?start(Action.OPEN,slot):null;}
    // Read-only scene is not a save slot. Share exact launcher reservation, not slot state.
    boolean canOpenPreview(){return canRefresh();}
    Token beginOpenPreview(){return canOpenPreview()?start(Action.OPEN_PREVIEW,-1):null;}
    Proposal propose(Action action,int slot){
        return canPropose(action,slot)?new Proposal(action,slot,visit,checkedRefresh):null;
    }
    Token confirm(Proposal proposal){
        if(proposal==null||proposal.visit!=visit||proposal.checkedRefresh!=checkedRefresh||!canPropose(proposal.action,proposal.slot))return null;
        // Do not authorize another action from the old list, even if this mutation fails or is indeterminate.
        invalidateList();return start(proposal.action,proposal.slot);
    }
    private boolean matches(Token token,Action action){return token!=null&&token==pending&&token.action==action;}
    private boolean settle(Token token){pending=null;return visit!=null&&token.visit==visit;}
    boolean finishRefresh(Token token,Snapshot checked){
        if(!matches(token,Action.REFRESH))return false;
        if(!settle(token))return false;
        snapshot=checked;checkedRefresh=checked==null?null:token; // null means failed/unavailable, never guessed empty.
        return true;
    }
    boolean finishMutation(Token token){
        if(!matches(token,Action.CREATE)&&!matches(token,Action.DUPLICATE))return false;
        return settle(token); // no implied success or optimistic slot creation; refresh checked storage next.
    }
    /** Call before the startActivity side effect in the SAME main-thread callback.
     * A false result never permits starting an Activity. The exact reservation persists
     * until this visit ends, or launchFailed(token) rolls back a thrown launch.
     */
    boolean authorizeOpen(Token token){
        if(!matches(token,Action.OPEN)&&!matches(token,Action.OPEN_PREVIEW))return false;
        if(!settle(token))return false;
        launchReserved=token;
        return true;
    }
    boolean launchFailed(Token token){
        if(token==null||token!=launchReserved||token.visit!=visit)return false;
        launchReserved=null;return true;
    }
}
