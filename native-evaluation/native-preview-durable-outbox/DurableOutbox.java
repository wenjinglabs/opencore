// SPDX-License-Identifier: Apache-2.0
package io.opencore.voxelpreview;

import java.io.IOException;
import java.nio.ByteBuffer;
import java.nio.channels.FileChannel;
import java.nio.channels.FileLock;
import java.nio.channels.OverlappingFileLockException;
import java.nio.charset.StandardCharsets;
import java.nio.file.*;
import java.nio.file.attribute.BasicFileAttributes;
import java.nio.file.attribute.PosixFilePermission;
import java.nio.file.attribute.PosixFilePermissions;
import java.nio.file.attribute.UserPrincipal;
import java.util.*;

/** Isolated host POSIX local-only candidate. Dedicated pre-existing private
 * directory, cooperative lock, exact primary, atomic same-directory rename,
 * file and directory force. No Android/framework integration, endpoint,
 * HTTP client, scheduler, automatic enqueue/retry/send or actual remote ACK.
 * No malicious same-UID concurrent rename claim; directory is trusted and
 * static hostile entries fail closed. */
final class DurableOutbox implements AutoCloseable {
    private static final String LOCK="outbox.lock",PRIMARY="outbox.oq01",PENDING_FILE="outbox.pending";
    private static final Set<PosixFilePermission> PRIVATE_FILE=PosixFilePermissions.fromString("rw-------");
    // POSIX record locks may be released by closing ANY descriptor for the
    // same inode in the same process. Never open a second lock channel
    // (even a refused FileLock attempt) while this exact directory is held.
    // Same trusted classloader/process plus cooperative external processes.
    private static final Set<Object> OPEN_DIRECTORIES=new HashSet<>();
    private static synchronized boolean reserveDirectory(Object k){return OPEN_DIRECTORIES.add(k);}
    private static synchronized void releaseDirectory(Object k){OPEN_DIRECTORIES.remove(k);}

    static final class Busy extends IOException {Busy(){super("outbox busy");}}
    static final class Indeterminate extends IOException {Indeterminate(){super("outbox publication unverified; reopen exact primary");}}
    enum Cut { PENDING_CREATED,PENDING_FORCED,BEFORE_RENAME,AFTER_RENAME,DIRECTORY_FORCED }
    interface Fault {void at(Cut cut)throws IOException;}
    private static final Fault NONE=cut->{};
    private final Path dir,lockPath,primary,pendingFile;
    private final Object dirKey,lockKey;private final UserPrincipal owner;
    private final FileChannel lockChannel;private final FileLock lock;
    private final int installedVersion;private final Fault fault;
    private OutboxCodec.State state;private byte[] authoritative,unpublished;
    private boolean closed,poisoned;
    private Object visit;private Preview currentPreview;private Attempt liveAttempt;
    private Control currentControl;private Recovery currentRecovery;

    private DurableOutbox(Path supplied,String installed,boolean create,boolean explicit,Fault fault)throws IOException{
        int v=OutboxCodec.version(installed);
        if(v==0||!ManualFeedback.supportsLocalVersion(installed)||create&&!explicit)throw new IllegalArgumentException("explicit reviewed local version");
        this.installedVersion=v;this.fault=fault==null?NONE:fault;
        dir=supplied.toAbsolutePath().normalize();lockPath=dir.resolve(LOCK);primary=dir.resolve(PRIMARY);pendingFile=dir.resolve(PENDING_FILE);
        BasicFileAttributes da=Files.readAttributes(dir,BasicFileAttributes.class,LinkOption.NOFOLLOW_LINKS);
        if(!da.isDirectory()||da.fileKey()==null||Files.isSymbolicLink(dir)||!dir.toRealPath().equals(dir)||mode(dir)!=0700)
            throw new IOException("dedicated private directory required");
        dirKey=da.fileKey();owner=Files.getOwner(dir,LinkOption.NOFOLLOW_LINKS);
        if(create){try(DirectoryStream<Path> entries=Files.newDirectoryStream(dir)){if(entries.iterator().hasNext())throw new IOException("explicit create requires empty directory");}}
        if(!reserveDirectory(dirKey))throw new Busy();
        FileChannel lc=null;FileLock l=null;
        try{
            if(create)lc=FileChannel.open(lockPath,EnumSet.of(StandardOpenOption.CREATE_NEW,StandardOpenOption.READ,StandardOpenOption.WRITE),PosixFilePermissions.asFileAttribute(PRIVATE_FILE));
            else{
                checkFile(lockPath,0,0);
                lc=FileChannel.open(lockPath,StandardOpenOption.READ,StandardOpenOption.WRITE,LinkOption.NOFOLLOW_LINKS);
            }
            Object lk=checkFile(lockPath,0,0);
            try{l=lc.tryLock();}catch(OverlappingFileLockException busy){throw new Busy();}
            if(l==null)throw new Busy();
            lockChannel=lc;lock=l;lockKey=lk;checkAuthority();checkNames();
            if(create){
                if(Files.exists(primary,LinkOption.NOFOLLOW_LINKS)||Files.exists(pendingFile,LinkOption.NOFOLLOW_LINKS))throw new IOException("create conflict");
                lc.force(true);forceDir();
                // Initial publication has no prior authoritative file;
                // it is acknowledged only after exact readback + dir force.
                publish(OutboxCodec.State.initial(),true);
            }else{
                authoritative=readFile(primary,24,OutboxCodec.MAX_BYTES);
                state=decode(authoritative);
                if(Files.exists(pendingFile,LinkOption.NOFOLLOW_LINKS))unpublished=readFile(pendingFile,0,OutboxCodec.MAX_BYTES);
            }
        }catch(IOException|RuntimeException|Error e){
            boolean retired=true;
            if(l!=null)try{l.release();}catch(IOException|RuntimeException unavailable){retired=false;}
            if(lc!=null)try{lc.close();}catch(IOException|RuntimeException unavailable){retired=false;}
            if(retired)releaseDirectory(dirKey); // otherwise fail closed until process retirement
            throw e;
        }
    }
    static DurableOutbox create(Path dir,String version,boolean explicitConsent)throws IOException{return new DurableOutbox(dir,version,true,explicitConsent,NONE);}
    static DurableOutbox open(Path dir,String version)throws IOException{return new DurableOutbox(dir,version,false,false,NONE);}
    /** Package-private deterministic fault hook for this source-only host test. */
    static DurableOutbox testOpen(Path dir,String version,Fault fault)throws IOException{return new DurableOutbox(dir,version,false,false,fault);}
    private static int mode(Path p)throws IOException{return ((Number)Files.getAttribute(p,"unix:mode",LinkOption.NOFOLLOW_LINKS)).intValue()&07777;}
    private static long nlink(Path p)throws IOException{return ((Number)Files.getAttribute(p,"unix:nlink",LinkOption.NOFOLLOW_LINKS)).longValue();}
    private Object checkFile(Path p,int min,int max)throws IOException{
        BasicFileAttributes a=Files.readAttributes(p,BasicFileAttributes.class,LinkOption.NOFOLLOW_LINKS);
        if(!a.isRegularFile()||a.fileKey()==null||a.size()<min||a.size()>max||mode(p)!=0600||nlink(p)!=1||!owner.equals(Files.getOwner(p,LinkOption.NOFOLLOW_LINKS)))throw new IOException("private bounded regular file required");
        return a.fileKey();
    }
    private void checkAuthority()throws IOException{
        BasicFileAttributes a=Files.readAttributes(dir,BasicFileAttributes.class,LinkOption.NOFOLLOW_LINKS);
        if(!a.isDirectory()||!dirKey.equals(a.fileKey())||mode(dir)!=0700||!owner.equals(Files.getOwner(dir,LinkOption.NOFOLLOW_LINKS))||!lock.isValid()||!lockKey.equals(checkFile(lockPath,0,0)))
            throw new IOException("outbox authority changed");
    }
    private void checkNames()throws IOException{
        try(DirectoryStream<Path> entries=Files.newDirectoryStream(dir)){
            for(Path p:entries){String n=p.getFileName().toString();if(!LOCK.equals(n)&&!PRIMARY.equals(n)&&!PENDING_FILE.equals(n))throw new IOException("unexpected dedicated directory entry");}
        }
    }
    private byte[] readFile(Path p,int min,int max)throws IOException{
        Object key=checkFile(p,min,max);
        try(FileChannel f=FileChannel.open(p,StandardOpenOption.READ,LinkOption.NOFOLLOW_LINKS)){
            long n=f.size();if(n<min||n>max)throw new IOException("file bound");
            byte[] bytes=new byte[(int)n];ByteBuffer b=ByteBuffer.wrap(bytes);
            while(b.hasRemaining())if(f.read(b)<=0)throw new IOException("short exact read");
            if(f.size()!=n||!key.equals(checkFile(p,min,max)))throw new IOException("file changed");
            return bytes;
        }
    }
    private static OutboxCodec.State decode(byte[] bytes)throws IOException{
        try{return OutboxCodec.decode(bytes);}catch(IllegalArgumentException malformed){throw new IOException("invalid authoritative primary");}
    }
    private void forceDir()throws IOException{
        try(FileChannel d=FileChannel.open(dir,StandardOpenOption.READ)){d.force(true);}
    }
    private void usable()throws IOException{
        if(closed||poisoned)throw new IOException("outbox not usable; close/reopen exact primary");
    }
    private void exactOld()throws IOException{
        checkAuthority();checkNames();
        if(!Arrays.equals(authoritative,readFile(primary,24,OutboxCodec.MAX_BYTES)))throw new IOException("primary changed");
    }
    /** Commit linearizes at atomic rename, but success is returned only after
     * directory force and exact readback. Any failure poisons this handle;
     * no retry/adoption/fallback through an ambiguous stage. */
    private void publish(OutboxCodec.State next,boolean first)throws IOException{
        try{
            checkAuthority();checkNames();
            if(!first)exactOld();else if(Files.exists(primary,LinkOption.NOFOLLOW_LINKS))throw new IOException("create conflict");
            if(unpublished!=null||Files.exists(pendingFile,LinkOption.NOFOLLOW_LINKS))throw new IOException("unpublished stage requires explicit handling");
            byte[] bytes=OutboxCodec.encode(next);
            try(FileChannel f=FileChannel.open(pendingFile,EnumSet.of(StandardOpenOption.CREATE_NEW,StandardOpenOption.WRITE),PosixFilePermissions.asFileAttribute(PRIVATE_FILE))){
                fault.at(Cut.PENDING_CREATED);
                ByteBuffer b=ByteBuffer.wrap(bytes);while(b.hasRemaining())if(f.write(b)<=0)throw new IOException("short exact write");
                f.force(true);fault.at(Cut.PENDING_FORCED);
            }
            if(!Arrays.equals(bytes,readFile(pendingFile,24,OutboxCodec.MAX_BYTES)))throw new IOException("stage differs");
            if(!first)exactOld();else if(Files.exists(primary,LinkOption.NOFOLLOW_LINKS))throw new IOException("create conflict");
            fault.at(Cut.BEFORE_RENAME);
            // ATOMIC_MOVE required; no non-atomic fallback and no old backup
            // promotion. Cooperative process lock excludes concurrent writers.
            Files.move(pendingFile,primary,StandardCopyOption.ATOMIC_MOVE,StandardCopyOption.REPLACE_EXISTING);
            fault.at(Cut.AFTER_RENAME);forceDir();fault.at(Cut.DIRECTORY_FORCED);
            checkAuthority();checkNames();
            byte[] got=readFile(primary,24,OutboxCodec.MAX_BYTES);
            if(!Arrays.equals(bytes,got)||Files.exists(pendingFile,LinkOption.NOFOLLOW_LINKS))throw new IOException("published bytes differ");
            state=next;authoritative=got;
        }catch(IOException|RuntimeException e){poisoned=true;invalidate();throw new Indeterminate();}
        catch(Error e){poisoned=true;invalidate();throw e;}
    }
    private void invalidate(){currentPreview=null;currentControl=null;currentRecovery=null;liveAttempt=null;}
    synchronized void foreground(boolean active){
        if(closed||poisoned)return;
        if(!active){invalidate();visit=null;}
        else if(visit==null)visit=new Object();
    }
    private boolean active(){return !closed&&!poisoned&&visit!=null;}
    private boolean ordinary(){return active()&&unpublished==null&&state!=null;}
    private boolean chosen(){return ordinary()&&state.enabled&&liveAttempt==null;}
    private void clearChoices(){currentPreview=null;currentControl=null;currentRecovery=null;}
    static final class View {
        final UUID id;final int state,version,attempts;
        View(OutboxCodec.Row r,boolean exactLive){id=r.id;state=r.state==OutboxCodec.PENDING&&!exactLive?OutboxCodec.UNCERTAIN:r.state;version=r.version;attempts=r.attempts;}
        boolean terminal(){return OutboxCodec.terminal(state);}
    }
    synchronized List<View> views()throws IOException{
        usable();List<View> rows=new ArrayList<>();
        for(OutboxCodec.Row r:state.rows)rows.add(new View(r,liveAttempt!=null&&liveAttempt.id.equals(r.id)));
        return Collections.unmodifiableList(rows);
    }
    synchronized boolean enabled()throws IOException{usable();return state.enabled;}
    synchronized long revision()throws IOException{usable();return state.revision;}
    synchronized boolean recoveryRequired()throws IOException{usable();return unpublished!=null;}

    enum Enqueue { ADDED,ALREADY_QUEUED,TERMINAL_ID,CONFLICT,FULL,REFUSED }
    static final class Preview {
        private final DurableOutbox root;private final Object visit;private final long revision;
        private final OutboxCodec.Row row;private final boolean retry;
        private Preview(DurableOutbox root,OutboxCodec.Row row,boolean retry){this.root=root;this.visit=root.visit;this.revision=root.state.revision;this.row=row;this.retry=retry;}
        String body(){return row.body();}
        boolean localOnly(){return !OutboxCodec.offlineReviewed(row.version);}
    }
    synchronized Preview previewEnqueue(ManualFeedback.Event event)throws IOException{
        usable();if(!chosen())return null;OutboxCodec.Row r=OutboxCodec.fromEvent(event,OutboxCodec.versionText(installedVersion));
        if(r==null)return null;clearChoices();return currentPreview=new Preview(this,r,false);
    }
    private boolean exactPreview(Preview p,boolean retry){return chosen()&&p!=null&&p==currentPreview&&p.root==this&&p.visit==visit&&p.revision==state.revision&&p.retry==retry;}
    synchronized Enqueue enqueue(Preview p)throws IOException{
        usable();if(!exactPreview(p,false))return Enqueue.REFUSED;clearChoices();
        OutboxCodec.Row previous=state.find(p.row.id);
        if(previous!=null){
            if(OutboxCodec.terminal(previous.state))return Enqueue.TERMINAL_ID; // no body retained; never infer equality
            return previous.version==p.row.version&&previous.code==p.row.code?Enqueue.ALREADY_QUEUED:Enqueue.CONFLICT;
        }
        if(state.active()==OutboxCodec.MAX_ACTIVE||state.rows.size()==OutboxCodec.MAX_RECORDS)return Enqueue.FULL;
        publish(state.put(p.row),false);return Enqueue.ADDED;
    }

    static final class Attempt {
        private final DurableOutbox root;private final Object visit;private final long revision;private final UUID id;private final int attempt;
        private final String body;private boolean exposed;
        private Attempt(DurableOutbox root,OutboxCodec.Row r){this.root=root;visit=root.visit;revision=root.state.revision;id=r.id;attempt=r.attempts;body=r.body();}
        UUID id(){return id;}
    }
    /** Explicit preview of exact previously durable event; old-version or .25
     * local-only rows may be viewed/dropped but never admitted to simulated
     * transport in this build. No automatic retry after recovery. */
    synchronized Preview previewRetry(UUID id)throws IOException{
        usable();if(!chosen())return null;OutboxCodec.Row r=state.find(id);
        if(r==null||OutboxCodec.terminal(r.state)||r.version!=installedVersion||!OutboxCodec.offlineReviewed(r.version)||r.attempts>=OutboxCodec.MAX_ATTEMPTS)return null;
        clearChoices();return currentPreview=new Preview(this,r,true);
    }
    /** Persist attempt boundary BEFORE giving simulated request body. A death
     * after persistence recovers same UUID with uncertain outcome; caller
     * must explicitly preview again. */
    synchronized Attempt beginSimulatedAttempt(Preview p)throws IOException{
        usable();if(!exactPreview(p,true))return null;clearChoices();OutboxCodec.Row old=state.find(p.row.id);
        if(old!=p.row||OutboxCodec.terminal(old.state)||old.version!=installedVersion||!OutboxCodec.offlineReviewed(old.version)||old.attempts>=OutboxCodec.MAX_ATTEMPTS)return null;
        OutboxCodec.Row next=old.transition(OutboxCodec.PENDING,old.attempts+1);
        publish(state.put(next),false);return liveAttempt=new Attempt(this,next);
    }
    private boolean exactAttempt(Attempt a){
        if(!ordinary()||!state.enabled||a==null||a!=liveAttempt||a.root!=this||a.visit!=visit||a.revision!=state.revision)return false;
        OutboxCodec.Row r=state.find(a.id);
        return r!=null&&r.state==OutboxCodec.PENDING&&r.attempts==a.attempt;
    }
    /** Exact one-use local fixture permit. No real adapter/call occurs here.
     * Revocation before this method prevents exposure; once immutable bytes
     * were returned they cannot be retracted, even though this is simulation. */
    synchronized String takeSimulatedBody(Attempt a)throws IOException{
        usable();if(!exactAttempt(a)||a.exposed)return null;a.exposed=true;return a.body;
    }
    // Only an OFFLINE fixture outcome. Existing exact tiny ACK parser reused;
    // non-200 requires exact bounded rejected body, not arbitrary text.
    static int classifySimulated(int status,byte[] bytes,UUID id){
        if(bytes==null||bytes.length==0||bytes.length>ManualReportTransport.MAX_ACK_BYTES)return OutboxCodec.UNCERTAIN;
        // Defensive bounded immutable local receipt sample, never retained.
        bytes=bytes.clone();
        if(status==200){
            ManualReportTransport.Outcome o=ManualReportTransport.ack(bytes,id);
            return o==ManualReportTransport.Outcome.ACCEPTED?OutboxCodec.ACCEPTED:o==ManualReportTransport.Outcome.DUPLICATE?OutboxCodec.DUPLICATE:OutboxCodec.UNCERTAIN;
        }
        if(bytes==null||!Arrays.equals(bytes,"{\"status\":\"rejected\"}".getBytes(StandardCharsets.US_ASCII)))return OutboxCodec.UNCERTAIN;
        if(status==409)return OutboxCodec.CONFLICT;
        if(status==408||status==425||status==429||status>=500&&status<=599)return OutboxCodec.RETRYABLE;
        if(status>=400&&status<=499)return OutboxCodec.REJECTED;
        return OutboxCodec.UNCERTAIN;
    }
    synchronized boolean finishSimulated(Attempt a,int status,byte[] response)throws IOException{
        usable();if(!exactAttempt(a)||!a.exposed)return false;
        OutboxCodec.Row old=state.find(a.id);int outcome=classifySimulated(status,response,a.id);
        liveAttempt=null;publish(state.put(old.transition(outcome,old.attempts)),false);return true;
    }
    synchronized boolean abandonSimulated(Attempt a)throws IOException{
        usable();if(!exactAttempt(a))return false;
        OutboxCodec.Row old=state.find(a.id);liveAttempt=null;publish(state.put(old.transition(a.exposed?OutboxCodec.UNCERTAIN:OutboxCodec.NOT_SENT,old.attempts)),false);return true;
    }

    enum Action { DISCARD,FORGET,WITHDRAW,ENABLE }
    static final class Control {
        private final DurableOutbox root;private final Object visit;private final long revision;
        final Action action;final UUID id;final int count;
        private Control(DurableOutbox root,Action action,UUID id){this.root=root;visit=root.visit;revision=root.state.revision;this.action=action;this.id=id;count=root.state.rows.size();}
    }
    /** Explicit local preview of exact state-changing deletion/opt-in. No
     * arbitrary file path, no deletion outside dedicated primary. */
    synchronized Control previewControl(Action action,UUID id)throws IOException{
        usable();if(!ordinary()||action==null)return null;OutboxCodec.Row r=state.find(id);
        boolean allowed;
        switch(action){
            case DISCARD:allowed=state.enabled&&liveAttempt==null&&r!=null&&!OutboxCodec.terminal(r.state);break;
            case FORGET:allowed=state.enabled&&liveAttempt==null&&r!=null&&OutboxCodec.terminal(r.state);break;
            case WITHDRAW:allowed=state.enabled&&id==null;break;
            case ENABLE:allowed=!state.enabled&&id==null;break;
            default:allowed=false;
        }
        if(!allowed)return null;clearChoices();return currentControl=new Control(this,action,id);
    }
    synchronized boolean confirmControl(Control p)throws IOException{
        usable();if(!ordinary()||p==null||p!=currentControl||p.root!=this||p.visit!=visit||p.revision!=state.revision)return false;
        clearChoices();OutboxCodec.Row r=state.find(p.id);OutboxCodec.State next;
        switch(p.action){
            case DISCARD:if(r==null||OutboxCodec.terminal(r.state)||liveAttempt!=null)return false;next=state.put(r.transition(OutboxCodec.DISCARDED,r.attempts));break;
            case FORGET:if(r==null||!OutboxCodec.terminal(r.state)||liveAttempt!=null)return false;next=state.remove(r.id);break;
            case WITHDRAW:if(!state.enabled)return false;liveAttempt=null;next=state.optIn(false);break;
            case ENABLE:if(state.enabled)return false;next=state.optIn(true);break;
            default:return false;
        }
        publish(next,false);return true;
    }
    static final class Recovery {
        private final DurableOutbox root;private final Object visit;private final long revision;final int bytes;
        private Recovery(DurableOutbox root){this.root=root;visit=root.visit;revision=root.state.revision;bytes=root.unpublished.length;}
    }
    /** Pending stage was never authoritative. Explicitly discard only that
     * exact bounded residue with exact intact primary; never promote it. */
    synchronized Recovery previewDiscardUnpublished()throws IOException{
        usable();if(!active()||unpublished==null)return null;clearChoices();return currentRecovery=new Recovery(this);
    }
    synchronized boolean discardUnpublished(Recovery r)throws IOException{
        usable();if(!active()||unpublished==null||r==null||r!=currentRecovery||r.root!=this||r.visit!=visit||r.revision!=state.revision)return false;
        clearChoices();
        try{
            exactOld();if(!Arrays.equals(unpublished,readFile(pendingFile,0,OutboxCodec.MAX_BYTES)))throw new IOException("unpublished changed");
            Files.delete(pendingFile);forceDir();exactOld();unpublished=null;return true;
        }catch(IOException|RuntimeException e){poisoned=true;invalidate();throw new Indeterminate();}
    }
    @Override public synchronized void close()throws IOException{
        if(closed)return;closed=true;invalidate();visit=null;
        boolean retired=false;
        try{try{lock.release();}finally{lockChannel.close();}retired=true;}
        finally{if(retired)releaseDirectory(dirKey);}
    }
}
