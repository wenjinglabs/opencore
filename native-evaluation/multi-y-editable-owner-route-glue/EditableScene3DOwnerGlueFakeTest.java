package io.opencore.voxelpreview;
import java.util.Arrays;
import java.util.concurrent.*;
import static io.opencore.voxelpreview.EditableScene3DRoute.*;
import static io.opencore.voxelpreview.EditableScene3DInfoTest.*;
import static io.opencore.voxelpreview.EglOwnerLoop.*;

/** Directed fake native/driver transport, no disk, JNI or EGL operations. */
final class EditableScene3DOwnerGlueFakeTest {
    static int assertions;
    static void ok(boolean b,String why){assertions++;if(!b)throw new AssertionError(why+" @"+assertions);}
    static <T>T get(Future<T> f)throws Exception{ok(f!=null,"future");return f.get(10,TimeUnit.SECONDS);}
    static final Size SIZE=new Size(160,120);
    static final class BackendFake implements Backend<Object>{
        Thread thread;EglHandle active;Object surface;boolean refuse,partial;int creates,destroys;
        void on(){if(thread==null)thread=Thread.currentThread();ok(thread==Thread.currentThread(),"exact fake owner");}
        public Creation create(Object s,Size z){on();creates++;if(refuse)return Creation.refused("fake clean refusal");surface=s;active=new EglHandle(){};return Creation.ready(active);}
        public boolean current(EglHandle h,Object s,Size z){on();return active==h&&surface==s&&h!=null&&z.equals(SIZE);}
        public Teardown destroy(EglHandle h){on();ok(active==h&&active!=null,"exact fake cleanup");active=null;destroys++;return partial?new Teardown(true,false,"missing full fake proof"):Teardown.proved();}
    }
    static final class NativeFake implements EditableScene3DExecution.NativeCalls {
        long[] state;Kind missingFirst,throwAfter;boolean missing;
        int calls,opens,attaches,draws,presents,edits,losts,closes;
        @Override public long invoke(Command c){
            calls++;long status=0;long g=c.generation();
            switch(c.kind){
                case OPEN:opens++;state=base(0);status=11;break;
                case ATTACH:attaches++;state=renderer(0);state[2]=state[3]=g;break;
                case ACQUIRE:state=acquired(0);state[2]=state[3]=g;status=1;break;
                case DRAW:draws++;state=drawn(0);state[2]=state[3]=g;break;
                case PRESENT:presents++;state=swapped(0);state[2]=state[3]=g;break;
                case EDIT:edits++;state=edited(0);state[2]=state[3]=state[163]=g;break;
                case RETIRE:state=state.clone();state[108]=state[152]=0;Arrays.fill(state,113,132,0);break;
                case RELEASE:state=retired(state);break;
                case CONTEXT_LOST:losts++;state=retired(state);break;
                case CLOSE:closes++;state=null;break;
                default:throw new AssertionError("unexpected "+c.kind);
            }
            if(c.kind==missingFirst){missingFirst=null;missing=true;}
            if(c.kind==throwAfter){throwAfter=null;throw new IllegalStateException("unknown after fake effect");}
            return status;
        }
        @Override public long[] info(long id){if(missing){missing=false;return null;}return state==null?null:state.clone();}
    }
    static final class Fixture implements AutoCloseable{
        final ExecutorService cpu=Executors.newSingleThreadExecutor();final Thread worker;
        final EditableScene3DRoute route;final NativeFake api=new NativeFake();final EditableScene3DExecution execution;final EditableScene3DCpuPort cpuPort;
        final BackendFake backend=new BackendFake();final EglOwnerLoop<Object> loop=new EglOwnerLoop<>(backend,1);
        SurfaceLease<Object> lease;EditableScene3DOwnerPort<Object> port;OwnerToken owner;
        Fixture()throws Exception{
            worker=get(cpu.submit(Thread::currentThread));route=new EditableScene3DRoute(worker);route.foreground(true);
            execution=new EditableScene3DExecution(route,api);cpuPort=new EditableScene3DCpuPort(route,execution,worker);
        }
        void open()throws Exception{
            Command c=route.open(new Open(true,-193721,-101,-2,99,8.2f,16.001f,12.2f,0));
            EditableScene3DExecution.Reply r=get(cpu.submit(()->cpuPort.execute(c)));ok(r.status==11&&cpuPort.takeForUi(c,r)!=null,"fake exact open");
        }
        void prepare(){lease=loop.availableSurface(new Object(),SIZE);ok(lease!=null,"exact fake lease");
            port=EditableScene3DOwnerPort.prepare(route,execution,loop,lease);ok(port!=null,"exact fake port");}
        void attach()throws Exception{
            prepare();AttachOutcome a=get(port.start());ok(a.state==AttachState.ATTACHED&&port.takeAttachForUi(a)!=null,"fake exact attach");owner=a.owner;
            command(route.acquire(),1);
        }
        Completion command(Command c,long want)throws Exception{
            var f=port.submit(c);var x=get(f);ok(x.state==CommandState.RESULT&&x.value.status==want,"fake command");
            Completion done=port.takeForUi(loop,owner,c,x);ok(done!=null,"exact main delivery");return done;
        }
        void closeClean()throws Exception{
            Command c=route.close();var result=get(cpu.submit(()->cpuPort.execute(c)));
            ok(result!=null&&result.status==0&&cpuPort.takeForUi(c,result)!=null&&!route.hasLease(),"fake clean close");
        }
        Retirement drain()throws Exception{
            ok(port.revokeLease(lease),"exact revoke");Retirement r=loop.revokeAndDrain(lease);ok(r.clean()&&port.cleanScope(),"fake strict drain");return r;
        }
        @Override public void close(){cpu.shutdownNow();if(loop.canDispose())ok(loop.shutdownClean(2000),"fake stop after proof");}
    }
    static void cleanUnused()throws Exception{
        try(Fixture x=new Fixture()){
            x.open();x.backend.refuse=true;x.prepare();AttachOutcome a=get(x.port.start());
            ok(a.state==AttachState.REFUSED&&x.api.attaches==0&&x.port.takeAttachForUi(a)==null,"fake EGL clean refusal no native attach");
            ok(x.port.revokeLease(x.lease),"exact unused revoke");Retirement r=x.loop.revokeAndDrain(x.lease);
            ok(r.clean()&&r.mode==RetireMode.NO_NATIVE&&!x.port.finishCleanNoNative(Retirement.stale()),"foreign proof refused");
            ok(x.port.finishCleanNoNative(r)&&!x.port.finishCleanNoNative(r)&&x.port.cleanScope(),"one exact clean no-native proof");
            x.closeClean();
        }
        try(Fixture x=new Fixture()){
            x.open();x.prepare();ok(x.port.revokeLease(x.lease),"before start cancellation");Retirement r=x.loop.revokeAndDrain(x.lease);
            ok(r.clean()&&x.port.finishCleanNoNative(r)&&x.port.start()==null&&x.backend.creates==0&&x.api.attaches==0,"no start no native/GL side effect");
            x.closeClean();
        }
    }
    static void knownAttachLoss()throws Exception{
        try(Fixture x=new Fixture()){
            x.open();x.api.missingFirst=Kind.ATTACH;x.prepare();AttachOutcome a=get(x.port.start());
            ok(a.state!=AttachState.ATTACHED&&x.port.takeAttachForUi(a)==null&&x.api.attaches==1,"known attach lost info no fresh attach success/retry");
            Retirement r=x.loop.revokeAndDrain(x.lease);
            ok(r.clean()&&r.mode==RetireMode.KNOWN_CONTEXT_DESTROYED&&x.api.losts==1&&x.port.cleanScope(),"actual protocol order (fake backend) after known attachment readback");
            ok(x.route.state().generation()==0&&!x.route.blockedByUnknown(),"exact retained CPU owner");
            x.closeClean();
        }
    }
    static void staleDelivery()throws Exception{
        try(Fixture x=new Fixture()){
            x.open();x.attach();Command c=x.route.draw();ok(c!=null,"fake draw proposal");
            var result=get(x.port.submit(c));ok(result.state==CommandState.RESULT&&x.api.draws==1,"exact fake result");
            ok(x.port.takeForUi(x.loop,x.owner,c,CommandResult.refused())==null&&x.route.present()==null,"foreign outer result cannot mint draw");
            ok(get(x.cpu.submit(()->x.port.takeForUi(x.loop,x.owner,c,result)))==null&&x.route.present()==null,"wrong thread cannot mint draw");
            ok(x.port.takeForUi(x.loop,x.owner,c,result)!=null,"exact fresh draw");Command p=x.route.present();
            var pr=get(x.port.submit(p));x.route.foreground(false);x.route.foreground(true);
            ok(x.port.takeForUi(x.loop,x.owner,p,pr)==null&&!x.route.canEdit()&&x.route.edit(1)==null&&x.route.present()==null,"outer completed prior focus cannot mint edit");
            Command d=x.route.draw();ok(x.port.cancelUnsubmitted(d)&&!x.port.cancelUnsubmitted(d),"one exact unsubmitted cancellation");
            x.drain();x.closeClean();
        }
    }
    static void unknownEffect()throws Exception{
        try(Fixture x=new Fixture()){
            x.open();x.attach();x.command(x.route.draw(),0);x.command(x.route.present(),0);
            x.api.throwAfter=Kind.EDIT;Command c=x.route.edit(1);var result=get(x.port.submit(c));
            ok(result.state==CommandState.RESULT&&result.value!=null&&!result.value.known&&x.port.takeForUi(x.loop,x.owner,c,result)==null,"unknown native reply after effect");
            Retirement r=x.loop.revokeAndDrain(x.lease);
            ok(!r.clean()&&r.quarantined&&r.eglClean&&!r.nativeClear&&x.api.edits==1&&x.api.losts==0,"no guessed native contextLost/retry after unknown");
            ok(x.route.blockedByUnknown()&&x.route.hasLease()&&x.route.close()==null&&x.route.edit(1)==null&&x.route.prepareDiscard()==null&&x.port.cleanScope()==false&&!x.loop.canSelectSize(),"quarantined lease/scope no close/fallback");
        }
    }
    static void partialProof()throws Exception{
        try(Fixture x=new Fixture()){
            x.open();x.attach();x.backend.partial=true;ok(x.port.revokeLease(x.lease),"exact revoke");
            Retirement r=x.loop.revokeAndDrain(x.lease);
            ok(!r.clean()&&r.mode==RetireMode.UNVERIFIED&&r.nativeClear&&!r.eglClean&&x.route.state().generation()==0,"fake withholding full cleanup after verified native release");
            ok(!x.port.cleanScope()&&x.route.close()==null&&x.route.prepareRecovery()==null&&!x.loop.canSelectSize(),"no CPU release or replacement merely native generation clear");
        }
    }
    public static void main(String[] args)throws Exception{
        cleanUnused();knownAttachLoss();staleDelivery();unknownEffect();partialProof();
        System.out.println("PASS "+assertions+" dedicated fake editable owner glue checks: exact outer futures/threads/one-use, pre-start/clean no-native, known attach readback, unknown outcome quarantine, partial cleanup, stale focus; no EGL/JNI/disk");
    }
}
