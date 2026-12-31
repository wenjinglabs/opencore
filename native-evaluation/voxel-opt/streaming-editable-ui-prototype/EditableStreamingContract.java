package io.opencore.voxelpreview;

import java.util.Objects;

/** Isolated future original signed-world UI contract, not an implemented JNI/persistence route. */
final class EditableStreamingContract {
    static final int RADIUS=1,LAYERS=1,SECTIONS=9,MAX_CENTER=1_874_999,CELLS=SECTIONS*4096;
    private EditableStreamingContract(){}
    enum StoreStatus { UNKNOWN,EMPTY,READY,RECOVERY_REQUIRED,INVALID_OR_INCOMPATIBLE,BUSY,UNAVAILABLE }
    enum Outcome { OK,NO_CHANGE,BLOCKED_UNKNOWN,BLOCKED_UNSUPPORTED,BLOCKED_COLLISION,BLOCKED_BUDGET,CONFLICT,INDETERMINATE }
    enum Action { PLACE,REMOVE,KEEP_POSE,TELEPORT,SAVE }
    static boolean center(int x,int z){return x>=-MAX_CENTER&&x<=MAX_CENTER&&z>=-MAX_CENTER&&z<=MAX_CENTER;}
    static boolean checkedSize(int w,int h){return w>0&&h>0&&w<=8192&&h<=8192;}
    static boolean worldIdentity(String s){return s!=null&&s.matches("[0-9a-f]{32}")&&!s.equals("00000000000000000000000000000000");}
    static boolean digest(String s){return s!=null&&s.matches("[0-9a-f]{64}");}
    /** Matches isolated native Identity exactly (seed i32, generator/registry 32B, world 16B).
     * Hex models immutable checked bytes; not an identity invented or displayed by Java.
     */
    static final class Identity {
        final int seed;final String generator,registry,world;
        Identity(int seed,String generator,String registry,String world){
            if(!digest(generator)||!digest(registry)||generator.equals(ZERO_HASH)||registry.equals(ZERO_HASH)||!worldIdentity(world))throw new IllegalArgumentException("identity");
            this.seed=seed;this.generator=generator;this.registry=registry;this.world=world;
        }
        @Override public boolean equals(Object o){if(!(o instanceof Identity))return false;Identity i=(Identity)o;return seed==i.seed&&generator.equals(i.generator)&&registry.equals(i.registry)&&world.equals(i.world);}
        @Override public int hashCode(){return Objects.hash(seed,generator,registry,world);}
    }
    private static final String ZERO_HASH="0000000000000000000000000000000000000000000000000000000000000000";
    /** Exact validated primary bytes digest and persisted native delta revision. */
    static final class Durable {
        final Identity identity;final String digest;final long revision;
        Durable(Identity identity,long revision,String digest){
            if(identity==null||revision<=0||!digest(digest))throw new IllegalArgumentException("durable");
            this.identity=identity;this.revision=revision;this.digest=digest;
        }
        boolean sameWorld(Durable other){return other!=null&&identity.equals(other.identity);}
        boolean laterThan(Durable old){return sameWorld(old)&&revision>old.revision;}
        @Override public boolean equals(Object o){if(!(o instanceof Durable))return false;Durable d=(Durable)o;return sameWorld(d)&&revision==d.revision&&digest.equals(d.digest);}
        @Override public int hashCode(){return Objects.hash(identity,revision,digest);}
    }
    static final class Probe {
        final StoreStatus status;final Durable primary;
        Probe(StoreStatus status,Durable primary){
            if(status==null||(status==StoreStatus.READY)!=(primary!=null))throw new IllegalArgumentException("probe");
            this.status=status;this.primary=primary;
        }
        static Probe unknown(){return new Probe(StoreStatus.UNKNOWN,null);}
    }
    /** Actual native global pose, not a Java-proposed callback id. */
    static final class Pose {
        final double x,y,z;final float yaw,pitch;
        Pose(double x,double y,double z,float yaw,float pitch){
            if(!Double.isFinite(x)||!Double.isFinite(y)||!Double.isFinite(z)||!Float.isFinite(yaw)||!Float.isFinite(pitch)||y<0||y>=16||Math.abs(yaw)>2*Math.PI+1e-5||Math.abs(pitch)>1.55f)
                throw new IllegalArgumentException("pose");
            this.x=x;this.y=y;this.z=z;this.yaw=yaw;this.pitch=pitch;
        }
        boolean inside(int cx,int cz){return x>=cx*16.0-16&&x<cx*16.0+32&&z>=cz*16.0-16&&z<cz*16.0+32;}
        boolean sameAngles(Pose p){return p!=null&&Float.floatToRawIntBits(yaw)==Float.floatToRawIntBits(p.yaw)&&Float.floatToRawIntBits(pitch)==Float.floatToRawIntBits(p.pitch);}
        boolean same(Pose p){return sameAngles(p)&&Double.doubleToRawLongBits(x)==Double.doubleToRawLongBits(p.x)&&Double.doubleToRawLongBits(y)==Double.doubleToRawLongBits(p.y)&&Double.doubleToRawLongBits(z)==Double.doubleToRawLongBits(p.z);}
    }
    /** Exact native CPU stamp. mutation is the live native delta revision (starts at loaded primary revision, +1 exact accepted edit).
     * savedMutation is the same durable snapshot revision, not a separate invented save count.
     */
    static final class Cpu {
        final long session,mutation,savedMutation,windowRevision;final Durable durable;final int x,z;final Pose pose;
        Cpu(long session,Durable durable,long mutation,long savedMutation,long windowRevision,int x,int z,Pose pose){
            if(session<=0||durable==null||mutation<=0||savedMutation!=durable.revision||savedMutation>mutation||windowRevision<=0||!center(x,z)||pose==null||!pose.inside(x,z))
                throw new IllegalArgumentException("cpu");
            this.session=session;this.durable=durable;this.mutation=mutation;this.savedMutation=savedMutation;this.windowRevision=windowRevision;this.x=x;this.z=z;this.pose=pose;
        }
        boolean dirty(){return mutation!=savedMutation;}
        boolean sameSessionWorld(Cpu c){return c!=null&&session==c.session&&durable.sameWorld(c.durable);}
        boolean sameLogical(Cpu c){
            return sameSessionWorld(c)&&durable.equals(c.durable)&&mutation==c.mutation&&savedMutation==c.savedMutation&&windowRevision==c.windowRevision&&x==c.x&&z==c.z;
        }
        boolean exact(Cpu c){return sameLogical(c)&&pose.same(c.pose);}
        boolean nextEdit(Cpu old){
            return sameSessionWorld(old)&&durable.equals(old.durable)&&old.mutation!=Long.MAX_VALUE&&mutation==old.mutation+1&&savedMutation==old.savedMutation&&windowRevision==old.windowRevision&&x==old.x&&z==old.z&&pose.same(old.pose);
        }
        boolean nextWindow(Cpu old,int targetX,int targetZ,boolean teleport){
            return sameSessionWorld(old)&&durable.equals(old.durable)&&mutation==old.mutation&&savedMutation==old.savedMutation&&old.windowRevision!=Long.MAX_VALUE&&windowRevision==old.windowRevision+1&&x==targetX&&z==targetZ&&(teleport?pose.sameAngles(old.pose):pose.same(old.pose));
        }
        boolean afterSave(Cpu old,Durable candidate){
            return sameSessionWorld(old)&&durable.equals(candidate)&&candidate.laterThan(old.durable)&&candidate.revision==old.mutation&&mutation==old.mutation&&savedMutation==old.mutation&&windowRevision==old.windowRevision&&x==old.x&&z==old.z&&pose.same(old.pose);
        }
    }
    /** Exact native intended content digest from a sealed save plan; no Java digest of guessed data.
     * Structural model purposely assumes no storage-byte cap/encoding until native sparse delta agrees.
     */
    static final class SavePlan {
        final Cpu expected;final Durable candidate;
        SavePlan(Cpu expected,Durable candidate){
            if(expected==null||!expected.dirty()||candidate==null||!candidate.laterThan(expected.durable)||candidate.revision!=expected.mutation)throw new IllegalArgumentException("save plan");
            this.expected=expected;this.candidate=candidate;
        }
    }
    /** Read-only local actual native draw counters. Note that unknown/unsupported are not traversable. */
    static final class Frame {
        final long session,generation,windowRevision,mutation,savedMutation,completedDraws,knownFaces,deferredFaces,unsupportedCells;
        final int sections,stagedCount;final boolean ok;
        Frame(Cpu stamp,long generation,long completedDraws,boolean ok,int sections,int stagedCount,long known,long deferred,long unsupported){
            if(stamp==null||generation<=0||completedDraws<=0||!ok||sections!=SECTIONS||stagedCount!=0||known<0||deferred<0||unsupported<0||unsupported>CELLS||known>(CELLS-unsupported)*6L||deferred>(CELLS-unsupported)*6L||known+deferred>(CELLS-unsupported)*6L)
                throw new IllegalArgumentException("frame");
            session=stamp.session;this.generation=generation;windowRevision=stamp.windowRevision;mutation=stamp.mutation;savedMutation=stamp.savedMutation;this.completedDraws=completedDraws;this.ok=ok;this.sections=sections;this.stagedCount=stagedCount;knownFaces=known;deferredFaces=deferred;unsupportedCells=unsupported;
        }
        boolean matches(Cpu stamp,long generation){return ok&&stamp!=null&&session==stamp.session&&this.generation==generation&&windowRevision==stamp.windowRevision&&mutation==stamp.mutation&&savedMutation==stamp.savedMutation;}
    }
}
