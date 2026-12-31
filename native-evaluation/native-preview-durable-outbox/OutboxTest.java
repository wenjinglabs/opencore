// SPDX-License-Identifier: Apache-2.0
package io.opencore.voxelpreview;

import java.io.IOException;
import java.lang.reflect.Constructor;
import java.nio.ByteBuffer;
import java.nio.charset.StandardCharsets;
import java.nio.file.*;
import java.nio.file.attribute.PosixFilePermissions;
import java.util.*;
import java.util.concurrent.TimeUnit;
import java.util.zip.CRC32;

final class OutboxTest {
    static int checks,crashCuts,childBusy;
    static Path root;
    static final byte[] REJECT="{\"status\":\"rejected\"}".getBytes(StandardCharsets.US_ASCII);
    static void check(boolean yes){checks++;if(!yes)throw new AssertionError("outbox check "+checks);}
    interface Work {void run()throws Exception;}
    static void fails(Work w)throws Exception{
        boolean no=false;try{w.run();}catch(IOException|IllegalArgumentException|IllegalStateException expected){no=true;}check(no);
    }
    static Path dir(String prefix)throws IOException{
        return Files.createTempDirectory(root,prefix,PosixFilePermissions.asFileAttribute(PosixFilePermissions.fromString("rwx------")));
    }
    static byte[] primary(Path p)throws IOException{return Files.readAllBytes(p.resolve("outbox.oq01"));}
    static ManualFeedback.Event feedback(String v){return ManualFeedback.feedback(v,ManualFeedback.Feedback.RENDER_INCORRECT).confirm();}
    static ManualFeedback.Event marker(String v){return ManualFeedback.crash(v,ManualFeedback.Component.DIAGNOSTICS,ManualFeedback.CrashEvidence.PRIOR_RUN_UNCLEAN).confirm();}
    static byte[] ack(UUID id,String status){return ("{\"status\":\""+status+"\",\"event_id\":\""+id+"\"}").getBytes(StandardCharsets.US_ASCII);}
    static DurableOutbox.Enqueue add(DurableOutbox o,ManualFeedback.Event e)throws Exception{
        DurableOutbox.Preview p=o.previewEnqueue(e);check(p!=null&&p.body().equals(e.copyJson()));return o.enqueue(p);
    }
    static DurableOutbox.Attempt begin(DurableOutbox o,ManualFeedback.Event e)throws Exception{
        DurableOutbox.Preview p=o.previewRetry(e.id);check(p!=null&&!p.localOnly()&&p.body().equals(e.copyJson()));
        DurableOutbox.Attempt a=o.beginSimulatedAttempt(p);check(a!=null&&a.id().equals(e.id));return a;
    }
    static DurableOutbox.View view(DurableOutbox o,UUID id)throws Exception{
        for(DurableOutbox.View v:o.views())if(v.id.equals(id))return v;
        throw new AssertionError("missing view");
    }
    static void ctl(DurableOutbox o,DurableOutbox.Action action,UUID id)throws Exception{
        DurableOutbox.Control p=o.previewControl(action,id);check(p!=null&&p.action==action);check(o.confirmControl(p));check(!o.confirmControl(p));
    }
    // Reflection test-only to supply a genuinely typed Event with same UUID
    // but changed body, since production emitter does not expose UUID input.
    static ManualFeedback.Event altered(ManualFeedback.Event e,String body)throws Exception{
        Constructor<ManualFeedback.Event> c=ManualFeedback.Event.class.getDeclaredConstructor(UUID.class,String.class);
        c.setAccessible(true);return c.newInstance(e.id,body);
    }
    static void codec()throws Exception{
        check(OutboxCodec.MAX_BYTES==1560);check(OutboxCodec.MAX_ACTIVE==32);
        for(int v=17;v<=25;v++){
            String version="0."+v+".0";
            for(ManualFeedback.Feedback f:ManualFeedback.Feedback.values()){
                ManualFeedback.Event e=ManualFeedback.feedback(version,f).confirm();OutboxCodec.Row r=OutboxCodec.fromEvent(e,version);
                check(r!=null&&r.body().equals(e.copyJson())&&r.version==v&&r.code==f.ordinal()+1);
                OutboxCodec.State st=OutboxCodec.State.initial().put(r);
                byte[] encoded=OutboxCodec.encode(st);OutboxCodec.State rt=OutboxCodec.decode(encoded);
                check(Arrays.equals(encoded,OutboxCodec.encode(rt))&&rt.find(e.id).body().equals(e.copyJson())&&rt.revision==2);
            }
            ManualFeedback.Event e=marker(version);check(OutboxCodec.fromEvent(e,version).code==9);
            check(OutboxCodec.fromEvent(ManualFeedback.crash(version,ManualFeedback.Component.LAUNCHER,ManualFeedback.CrashEvidence.PRIOR_RUN_UNCLEAN).confirm(),version)==null);
            check(OutboxCodec.fromEvent(ManualFeedback.crash(version,ManualFeedback.Component.DIAGNOSTICS,ManualFeedback.CrashEvidence.JAVA_UNCAUGHT).confirm(),version)==null);
            check(OutboxCodec.offlineReviewed(v)==(v<=24));
        }
        for(String v:new String[]{null,"0.26.0","0.25","0.24.0-beta","0.24.0\n","0.16.0","0.025.0","1.0.0"})check(OutboxCodec.version(v)==0);
        ManualFeedback.Event e=feedback("0.24.0");OutboxCodec.Row r=OutboxCodec.fromEvent(e,"0.24.0");
        check(OutboxCodec.fromEvent(e,"0.25.0")==null);
        String body=e.copyJson();for(String bad:new String[]{body+" ",body.replace("\"schema_version\":1","\"schema_version\":2"),body.replace("render_incorrect","free_text"),body.replace("0.24.0","0.26.0"),body.replace("\"kind\":\"feedback\"","\"kind\":\"performance\""),body.replace("\"payload\":{","\"device\":\"bad\",\"payload\":{")})
            check(OutboxCodec.fromEvent(altered(e,bad),"0.24.0")==null);
        byte[] base=OutboxCodec.encode(OutboxCodec.State.initial().put(r));
        for(int n:new int[]{0,1,19,23,base.length-1,base.length+1,OutboxCodec.MAX_BYTES+1})fails(()->OutboxCodec.decode(Arrays.copyOf(base,n)));
        for(int off:new int[]{0,4,5,6,16,18,20+6,20+8,20+16,20+17,20+18,20+19,20+22}){
            byte[] bad=base.clone();bad[off]=(byte)255;crc(bad);fails(()->OutboxCodec.decode(bad));
        }
        byte[] bad=base.clone();Arrays.fill(bad,8,16,(byte)0);crc(bad);fails(()->OutboxCodec.decode(bad));
        byte[] dup=new byte[OutboxCodec.HEADER+2*OutboxCodec.ROW+4];
        System.arraycopy(base,0,dup,0,OutboxCodec.HEADER+OutboxCodec.ROW);
        System.arraycopy(base,OutboxCodec.HEADER,dup,OutboxCodec.HEADER+OutboxCodec.ROW,OutboxCodec.ROW);
        ByteBuffer.wrap(dup).putShort(16,(short)2);crc(dup);fails(()->OutboxCodec.decode(dup));
        byte[] broken=base.clone();broken[base.length-1]^=1;fails(()->OutboxCodec.decode(broken));
        // Terminal tombstone has zero code and version, exact UUID only plus outcome/attempts.
        OutboxCodec.Row terminal=r.transition(OutboxCodec.ACCEPTED,1);byte[] q=OutboxCodec.encode(OutboxCodec.State.initial().put(terminal));
        OutboxCodec.Row rt=OutboxCodec.decode(q).find(e.id);check(rt.body()==null&&rt.version==0&&rt.code==0&&rt.attempts==1);
        check(!new String(q,StandardCharsets.ISO_8859_1).contains("render_incorrect"));
    }
    static void crc(byte[] b){CRC32 z=new CRC32();z.update(b,0,b.length-4);ByteBuffer.wrap(b).putInt(b.length-4,(int)z.getValue());}
    static void lifecycle()throws Exception{
        Path p=dir("lifecycle");fails(()->DurableOutbox.create(p,"0.24.0",false));try(java.util.stream.Stream<Path> files=Files.list(p)){check(files.count()==0);}
        ManualFeedback.Event e=feedback("0.24.0"),f=marker("0.24.0");
        DurableOutbox.Attempt stale;
        try(DurableOutbox o=DurableOutbox.create(p,"0.24.0",true)){
            check(o.enabled()&&o.views().isEmpty()&&o.revision()==1);check(o.previewEnqueue(e)==null);o.foreground(true);
            DurableOutbox.Preview pre=o.previewEnqueue(e);o.foreground(false);check(o.enqueue(pre)==DurableOutbox.Enqueue.REFUSED);o.foreground(true);
            check(add(o,e)==DurableOutbox.Enqueue.ADDED);long r=o.revision();byte[] old=primary(p);
            check(add(o,e)==DurableOutbox.Enqueue.ALREADY_QUEUED&&o.revision()==r&&Arrays.equals(old,primary(p)));
            ManualFeedback.Event conflict=altered(e,e.copyJson().replace("render_incorrect","controls_issue"));
            check(add(o,conflict)==DurableOutbox.Enqueue.CONFLICT&&o.revision()==r&&Arrays.equals(old,primary(p)));
            check(add(o,f)==DurableOutbox.Enqueue.ADDED);
            DurableOutbox.Attempt a=begin(o,e);check(!o.finishSimulated(a,200,ack(e.id,"accepted")));check(o.abandonSimulated(a));
            check(view(o,e.id).state==OutboxCodec.NOT_SENT&&view(o,e.id).attempts==1&&o.takeSimulatedBody(a)==null);
            a=begin(o,e);check(o.takeSimulatedBody(a).equals(e.copyJson()));check(o.takeSimulatedBody(a)==null);
            check(o.finishSimulated(a,200,ack(f.id,"accepted")));check(!o.finishSimulated(a,200,ack(e.id,"accepted")));check(view(o,e.id).state==OutboxCodec.UNCERTAIN);
            a=begin(o,e);check(o.takeSimulatedBody(a).equals(e.copyJson()));check(o.finishSimulated(a,503,REJECT));check(view(o,e.id).state==OutboxCodec.RETRYABLE);
            a=begin(o,e);check(o.takeSimulatedBody(a).equals(e.copyJson()));check(o.finishSimulated(a,200,ack(e.id,"duplicate")));
            check(view(o,e.id).state==OutboxCodec.DUPLICATE&&view(o,e.id).attempts==4);check(o.previewRetry(e.id)==null);
            check(add(o,e)==DurableOutbox.Enqueue.TERMINAL_ID&&add(o,conflict)==DurableOutbox.Enqueue.TERMINAL_ID);
            check(OutboxCodec.decode(primary(p)).find(e.id).body()==null);
            stale=begin(o,f);check(o.takeSimulatedBody(stale).equals(f.copyJson()));o.foreground(false);check(!o.finishSimulated(stale,200,ack(f.id,"accepted")));
            check(view(o,f.id).state==OutboxCodec.UNCERTAIN);
        }
        try(DurableOutbox o=DurableOutbox.open(p,"0.24.0")){
            check(o.previewRetry(f.id)==null);o.foreground(true);
            check(o.views().size()==2&&view(o,e.id).terminal()&&view(o,f.id).state==OutboxCodec.UNCERTAIN);
            check(!o.finishSimulated(stale,200,ack(f.id,"accepted"))&&o.takeSimulatedBody(stale)==null);
            DurableOutbox.Attempt a=begin(o,f);check(o.takeSimulatedBody(a).equals(f.copyJson()));check(o.finishSimulated(a,409,REJECT));check(view(o,f.id).state==OutboxCodec.CONFLICT);
            ctl(o,DurableOutbox.Action.FORGET,e.id);check(o.views().size()==1);
            // Explicit forget removes tombstone dedupe horizon as documented.
            check(add(o,e)==DurableOutbox.Enqueue.ADDED);
            ctl(o,DurableOutbox.Action.DISCARD,e.id);check(view(o,e.id).state==OutboxCodec.DISCARDED&&OutboxCodec.decode(primary(p)).find(e.id).body()==null);
            check(add(o,e)==DurableOutbox.Enqueue.TERMINAL_ID);
        }
    }
    static void consentVersions()throws Exception{
        Path p=dir("consent");ManualFeedback.Event e=feedback("0.24.0");
        try(DurableOutbox o=DurableOutbox.create(p,"0.24.0",true)){o.foreground(true);check(add(o,e)==DurableOutbox.Enqueue.ADDED);
            DurableOutbox.Attempt a=begin(o,e);check(o.takeSimulatedBody(a).equals(e.copyJson()));
            DurableOutbox.Control withdraw=o.previewControl(DurableOutbox.Action.WITHDRAW,null);check(withdraw!=null);
            check(o.confirmControl(withdraw));check(!o.enabled()&&o.views().isEmpty()&&!o.finishSimulated(a,200,ack(e.id,"accepted"))&&o.takeSimulatedBody(a)==null&&o.previewEnqueue(e)==null);
            check(!o.confirmControl(withdraw)&&OutboxCodec.decode(primary(p)).rows.isEmpty());
        }
        try(DurableOutbox o=DurableOutbox.open(p,"0.25.0")){
            check(!o.enabled());o.foreground(true);ctl(o,DurableOutbox.Action.ENABLE,null);
            check(o.enabled()&&o.views().isEmpty()&&o.previewEnqueue(e)==null);
            ManualFeedback.Event x=feedback("0.25.0");DurableOutbox.Preview pre=o.previewEnqueue(x);check(pre!=null&&pre.localOnly());
            check(o.enqueue(pre)==DurableOutbox.Enqueue.ADDED&&o.previewRetry(x.id)==null&&view(o,x.id).version==25);
            check(o.previewEnqueue(ManualFeedback.crash("0.25.0",ManualFeedback.Component.DIAGNOSTICS,ManualFeedback.CrashEvidence.JAVA_UNCAUGHT).confirm())==null);
        }
        fails(()->DurableOutbox.open(p,"0.26.0"));
        try(DurableOutbox o=DurableOutbox.open(p,"0.24.0")){
            o.foreground(true);UUID id=o.views().get(0).id;check(o.previewRetry(id)==null); // never relabel old/new edition
        }
    }
    static void cap()throws Exception{
        Path p=dir("cap");List<ManualFeedback.Event> es=new ArrayList<>();
        try(DurableOutbox o=DurableOutbox.create(p,"0.24.0",true)){
            o.foreground(true);
            for(int i=0;i<32;i++){ManualFeedback.Event e=feedback("0.24.0");es.add(e);check(add(o,e)==DurableOutbox.Enqueue.ADDED);}
            byte[] old=primary(p);long rev=o.revision();check(add(o,feedback("0.24.0"))==DurableOutbox.Enqueue.FULL&&o.revision()==rev&&Arrays.equals(old,primary(p)));
            for(ManualFeedback.Event e:es)ctl(o,DurableOutbox.Action.DISCARD,e.id);
            for(int i=0;i<32;i++){ManualFeedback.Event e=marker("0.24.0");es.add(e);check(add(o,e)==DurableOutbox.Enqueue.ADDED);}
            check(primary(p).length==OutboxCodec.MAX_BYTES&&o.views().size()==64);
            old=primary(p);rev=o.revision();check(add(o,feedback("0.24.0"))==DurableOutbox.Enqueue.FULL&&o.revision()==rev&&Arrays.equals(old,primary(p)));
            // Full state can still commit a terminal ACK without needing a new slot.
            ManualFeedback.Event m=es.get(63);DurableOutbox.Attempt a=begin(o,m);check(o.takeSimulatedBody(a).equals(m.copyJson()));check(o.finishSimulated(a,200,ack(m.id,"accepted"))&&o.views().size()==64);
            check(add(o,feedback("0.24.0"))==DurableOutbox.Enqueue.FULL);
            ctl(o,DurableOutbox.Action.FORGET,es.get(0).id);check(o.views().size()==63);check(add(o,feedback("0.24.0"))==DurableOutbox.Enqueue.ADDED);
            check(primary(p).length==OutboxCodec.MAX_BYTES);ctl(o,DurableOutbox.Action.WITHDRAW,null);check(primary(p).length==24&&o.views().isEmpty());
        }
    }
    static void staticHostiles()throws Exception{
        Path p=dir("static");try(DurableOutbox o=DurableOutbox.create(p,"0.24.0",true)){
            Process childBefore=child("busy",p.toString());check(childBefore.waitFor(20,TimeUnit.SECONDS)&&childBefore.exitValue()==0);childBusy++;
            fails(()->DurableOutbox.open(p,"0.24.0"));fails(()->DurableOutbox.open(p.resolve("."),"0.24.0"));
            Process child=child("busy",p.toString());check(child.waitFor(20,TimeUnit.SECONDS)&&child.exitValue()==0);childBusy++;
        }
        Path pri=p.resolve("outbox.oq01"),stage=p.resolve("outbox.pending");byte[] original=primary(p);
        check(Files.getPosixFilePermissions(pri).equals(PosixFilePermissions.fromString("rw-------")));
        Path alias=dir("alias").resolve("link");Files.createSymbolicLink(alias,p);fails(()->DurableOutbox.open(alias,"0.24.0"));Files.delete(alias);
        Files.setPosixFilePermissions(p,PosixFilePermissions.fromString("rwxr-xr-x"));fails(()->DurableOutbox.open(p,"0.24.0"));Files.setPosixFilePermissions(p,PosixFilePermissions.fromString("rwx------"));
        Files.setPosixFilePermissions(pri,PosixFilePermissions.fromString("rw-r--r--"));fails(()->DurableOutbox.open(p,"0.24.0"));Files.setPosixFilePermissions(pri,PosixFilePermissions.fromString("rw-------"));
        Files.createLink(alias,pri);fails(()->DurableOutbox.open(p,"0.24.0"));Files.delete(alias);
        Files.createSymbolicLink(stage,pri);fails(()->DurableOutbox.open(p,"0.24.0"));check(Files.isSymbolicLink(stage));Files.delete(stage);
        Files.createLink(stage,pri);fails(()->DurableOutbox.open(p,"0.24.0"));Files.delete(stage);
        Path extra=p.resolve("unrelated");Files.write(extra,new byte[]{1});fails(()->DurableOutbox.open(p,"0.24.0"));check(Files.exists(extra));Files.delete(extra);
        Files.write(pri,new byte[OutboxCodec.MAX_BYTES+1]);fails(()->DurableOutbox.open(p,"0.24.0"));Files.write(pri,original);
        byte[] invalid=original.clone();invalid[invalid.length-1]^=1;
        Files.write(pri,invalid);Files.write(stage,original,StandardOpenOption.CREATE_NEW,StandardOpenOption.WRITE);Files.setPosixFilePermissions(stage,PosixFilePermissions.fromString("rw-------"));
        // Primary corrupt even valid pending may never promote.
        fails(()->DurableOutbox.open(p,"0.24.0"));check(Arrays.equals(invalid,primary(p))&&Arrays.equals(original,Files.readAllBytes(stage)));
        Files.write(pri,original);try(DurableOutbox o=DurableOutbox.open(p,"0.24.0")){
            check(o.recoveryRequired());o.foreground(true);check(o.previewEnqueue(feedback("0.24.0"))==null);
            DurableOutbox.Recovery rec=o.previewDiscardUnpublished();check(rec!=null);o.foreground(false);check(!o.discardUnpublished(rec));o.foreground(true);
            check(o.discardUnpublished(o.previewDiscardUnpublished())&&!o.recoveryRequired()&&Arrays.equals(primary(p),original));
        }
        // Lock path replacement by a noncooperative same-UID actor must
        // prevent a subsequent publish; no broader TOCTOU race claimed.
        try(DurableOutbox o=DurableOutbox.open(p,"0.24.0")){
            o.foreground(true);Path lock=p.resolve("outbox.lock"),saved=p.resolve("moved-lock");Files.move(lock,saved);
            Files.createFile(lock,PosixFilePermissions.asFileAttribute(PosixFilePermissions.fromString("rw-------")));
            DurableOutbox.Preview pre=o.previewEnqueue(feedback("0.24.0"));fails(()->o.enqueue(pre));check(Arrays.equals(original,primary(p)));
            Files.delete(lock);Files.move(saved,lock);
        }
        Path missing=dir("missing");fails(()->DurableOutbox.open(missing,"0.24.0"));
        // Revision and attempt exhaustion are fail-closed, no overflow.
        ManualFeedback.Event e=feedback("0.24.0");OutboxCodec.Row rr=OutboxCodec.fromEvent(e,"0.24.0").transition(OutboxCodec.RETRYABLE,OutboxCodec.MAX_ATTEMPTS);
        byte[] max=OutboxCodec.encode(new OutboxCodec.State(Long.MAX_VALUE,true,Collections.singletonList(rr)));Files.write(pri,max);
        try(DurableOutbox o=DurableOutbox.open(p,"0.24.0")){o.foreground(true);check(o.previewRetry(e.id)==null);DurableOutbox.Preview pre=o.previewEnqueue(feedback("0.24.0"));fails(()->o.enqueue(pre));check(Arrays.equals(max,primary(p)));}
    }
    static void failedWriteCleanup()throws Exception{
        for(DurableOutbox.Cut cut:new DurableOutbox.Cut[]{DurableOutbox.Cut.PENDING_FORCED,DurableOutbox.Cut.DIRECTORY_FORCED}){
            Path p=dir("iofault");ManualFeedback.Event e=feedback("0.24.0"),f=marker("0.24.0");
            try(DurableOutbox o=DurableOutbox.create(p,"0.24.0",true)){o.foreground(true);check(add(o,e)==DurableOutbox.Enqueue.ADDED);}
            byte[] old=primary(p);
            try(DurableOutbox o=DurableOutbox.testOpen(p,"0.24.0",c->{if(c==cut)throw new IOException("fixture force boundary");})){
                o.foreground(true);DurableOutbox.Preview pre=o.previewEnqueue(f);fails(()->o.enqueue(pre));fails(()->o.views());fails(()->DurableOutbox.open(p,"0.24.0"));
            }
            try(DurableOutbox o=DurableOutbox.open(p,"0.24.0")){
                check(view(o,e.id).state==OutboxCodec.QUEUED);o.foreground(true);
                if(cut==DurableOutbox.Cut.PENDING_FORCED){check(o.recoveryRequired()&&o.views().size()==1&&Arrays.equals(primary(p),old));check(o.discardUnpublished(o.previewDiscardUnpublished()));check(add(o,f)==DurableOutbox.Enqueue.ADDED);}
                else{check(!o.recoveryRequired()&&o.views().size()==2&&view(o,f.id).state==OutboxCodec.QUEUED);check(add(o,f)==DurableOutbox.Enqueue.ALREADY_QUEUED);}
            }
        }
        check(DurableOutbox.classifySimulated(200,new byte[257],UUID.randomUUID())==OutboxCodec.UNCERTAIN);
        check(DurableOutbox.classifySimulated(409,new byte[257],UUID.randomUUID())==OutboxCodec.UNCERTAIN);
        check(DurableOutbox.classifySimulated(409,"bad".getBytes(StandardCharsets.US_ASCII),UUID.randomUUID())==OutboxCodec.UNCERTAIN);
    }
    static Process child(String...args)throws IOException{
        List<String> command=new ArrayList<>();command.add(Paths.get(System.getProperty("java.home"),"bin","java").toString());command.add("-XX:ActiveProcessorCount=2");command.add("-XX:+UseSerialGC");command.add("-XX:-UsePerfData");command.add("-cp");command.add(System.getProperty("java.class.path"));command.add(OutboxTest.class.getName());command.addAll(Arrays.asList(args));
        return new ProcessBuilder(command).redirectErrorStream(true).redirectOutput(ProcessBuilder.Redirect.INHERIT).start();
    }
    static void cuts()throws Exception{
        for(String op:new String[]{"attempt","ack","withdraw"})for(DurableOutbox.Cut cut:DurableOutbox.Cut.values()){
            Path p=dir("cut");ManualFeedback.Event a=feedback("0.24.0"),b=marker("0.24.0");
            try(DurableOutbox o=DurableOutbox.create(p,"0.24.0",true)){o.foreground(true);check(add(o,a)==DurableOutbox.Enqueue.ADDED);check(add(o,b)==DurableOutbox.Enqueue.ADDED);}
            byte[] old=primary(p);Process proc=child("cut",p.toString(),cut.name(),op,a.id.toString());
            if(!proc.waitFor(25,TimeUnit.SECONDS)){proc.destroyForcibly();throw new AssertionError("cut timeout");}
            check(proc.exitValue()==77);crashCuts++;
            boolean published=cut==DurableOutbox.Cut.AFTER_RENAME||cut==DurableOutbox.Cut.DIRECTORY_FORCED;
            try(DurableOutbox o=DurableOutbox.open(p,"0.24.0")){
                if(!published)check(o.recoveryRequired());else check(!o.recoveryRequired());
                if(op.equals("withdraw")&&published){check(!o.enabled()&&o.views().isEmpty());}
                else{
                check(o.enabled()&&o.views().size()==2&&view(o,b.id).state==OutboxCodec.QUEUED);
                if(op.equals("ack")){
                    if(published)check(view(o,a.id).state==OutboxCodec.ACCEPTED&&view(o,a.id).attempts==1);
                    else check(view(o,a.id).state==OutboxCodec.UNCERTAIN&&view(o,a.id).attempts==1);
                }else if(op.equals("attempt")&&published)check(view(o,a.id).state==OutboxCodec.UNCERTAIN&&view(o,a.id).attempts==1);
                else check(view(o,a.id).state==OutboxCodec.QUEUED&&view(o,a.id).attempts==0&&Arrays.equals(primary(p),old));
                o.foreground(true);if(o.recoveryRequired())check(o.discardUnpublished(o.previewDiscardUnpublished()));
                if(!view(o,a.id).terminal()){
                    DurableOutbox.Attempt retry=begin(o,a);check(o.takeSimulatedBody(retry).equals(a.copyJson()));check(o.finishSimulated(retry,200,ack(a.id,"duplicate")));
                }else check(o.previewRetry(a.id)==null);
                check(o.views().size()==2&&view(o,a.id).terminal()&&OutboxCodec.decode(primary(p)).find(a.id).body()==null);
                }
            }
            // A second restart after the acknowledged retry retains exact terminal identity.
            try(DurableOutbox o=DurableOutbox.open(p,"0.24.0")){
                if(op.equals("withdraw")&&published)check(!o.enabled()&&o.views().isEmpty());
                else check(o.views().size()==2&&view(o,a.id).terminal());
            }
        }
    }
    static void childMain(String[] args)throws Exception{
        if(args[0].equals("busy")){
            try(DurableOutbox unexpected=DurableOutbox.open(Paths.get(args[1]),"0.24.0")){System.exit(3);}
            catch(DurableOutbox.Busy expected){return;}
        }
        Path p=Paths.get(args[1]);DurableOutbox.Cut target=DurableOutbox.Cut.valueOf(args[2]);String op=args[3];UUID id=UUID.fromString(args[4]);int wanted=op.equals("ack")?2:1;int[] commits={0};
        try(DurableOutbox o=DurableOutbox.testOpen(p,"0.24.0",cut->{if(cut==DurableOutbox.Cut.PENDING_CREATED)commits[0]++;if(cut==target&&commits[0]==wanted)Runtime.getRuntime().halt(77);})){
            o.foreground(true);
            if(op.equals("withdraw"))o.confirmControl(o.previewControl(DurableOutbox.Action.WITHDRAW,null));
            else{
                DurableOutbox.Attempt a=o.beginSimulatedAttempt(o.previewRetry(id));
                if(a==null)System.exit(4);
                if(op.equals("ack")){if(o.takeSimulatedBody(a)==null)System.exit(5);o.finishSimulated(a,200,ack(id,"accepted"));}
            }
        }
        System.exit(6); // injected process cut was not reached
    }
    public static void main(String[] args)throws Exception{
        if(args.length>0&&(args[0].equals("busy")||args[0].equals("cut"))){childMain(args);return;}
        if(args.length!=1)throw new IllegalArgumentException("isolated host fixture root required");
        root=Paths.get(args[0]);codec();lifecycle();consentVersions();cap();staticHostiles();failedWriteCleanup();cuts();
        System.out.println("PASS "+checks+" durable local queue/codec/consent/ACK/duplicate/overflow/hostile assertions; "+crashCuts+" actual subprocess crash cuts; "+childBusy+" actual cross-process lock refusal; no network or Android");
    }
}
