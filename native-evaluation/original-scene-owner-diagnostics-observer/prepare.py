#!/usr/bin/env python3
"""Isolated opt-in observer study over exact 0.21 owner/route/perf sources."""
import argparse,hashlib,shutil
from pathlib import Path
R=Path(__file__).resolve().parent;N=R.parent;UI=N/'voxel-opt/android/src/io/opencore/voxelpreview'
PERF=N/'original-scene-owned-perf-report/src/io/opencore/voxelpreview'
PINS={
 UI/'EglOwnerLoop.java':'ac26d42b3a5f62dafb145ff13cf123a49f47c03587e033507a87c2f2ba4f818b',
 UI/'Scene3DOwnerRoutePort.java':'01d6a2e25d4605ca4ab04a55c0c6c947d9fc1e3493aa6f8d33473af1d22173aa',
 UI/'Scene3DRoute.java':'1b8475288572de6aae53b2639870912dca1e72dccda5f84010d8190c9ea5138f',
 UI/'Scene3DPresentInfo.java':'571969b18582d45e480612f9fdcf9cc20b6fcfeeda877636b6559caf1b9483ec',
 UI/'Scene3DInfo.java':'0d087786f49b4b4deccf42c77bad45fd0ca3e0164c04e8ce2ce5f6f64fa78eb1',
 UI/'Scene3DPresentJniAdapter.java':'40fcf2515c854828ddbf30a758c44872e800bffc3182b25764143dfe6c6e647a',
 PERF/'OwnedEglPerfWindow.java':'1ae3ed21f41515536781393278a276b17d3f58c92e5096f0d9ad86160024eb46',
}
def splice(s,old,new):
 if s.count(old)!=1:raise SystemExit('pinned owner splice mismatch')
 return s.replace(old,new)
p=argparse.ArgumentParser();p.add_argument('directory',type=Path);o=p.parse_args().directory.resolve()
if o.exists():raise SystemExit('fresh isolated output only')
o.mkdir(parents=True)
for f,h in PINS.items():
 if hashlib.sha256(f.read_bytes()).hexdigest()!=h:raise SystemExit('source pin mismatch '+f.name)
 shutil.copyfile(f,o/f.name)
f=o/'EglOwnerLoop.java';s=f.read_text()
s=splice(s,'    interface OwnerCommand<T>{CommandReply<T> execute();}','''    interface OwnerCommand<T>{
        CommandReply<T> execute();
        // Internal opt-in observer seam. No additional task or EGL/native call.
        default boolean observesOwnerResult(){return false;}
        default void beforeMeasuredOwnerExecute(){}
        default void afterMeasuredOwnerExecute(CommandReply<T> raw){}
        default void afterMeasuredOwnerResult(CommandResult<T> finalResult,boolean exactCurrentOwner){}
        // May be called on UI/retirement thread, never measure clocks here.
        default void measuredRefusedBeforeExecution(){}
    }''')
old='''    <T>CompletableFuture<CommandResult<T>> command(OwnerToken token,OwnerCommand<T> command){
        CompletableFuture<CommandResult<T>> f=new CompletableFuture<>();
        synchronized(monitor){if(command==null||run==null||run.owner!=token||token==null||token.loop!=this||phase!=Phase.ACTIVE||run.stop||run.surface.revoked||quarantine||shutdown||queue.size()>=queueCap)return CompletableFuture.completedFuture(CommandResult.refused());
            Run r=run;queue.add(new Task(){void execute(){commandOwner(r,command,f);}void cancel(){f.complete(CommandResult.refused());}});monitor.notifyAll();return f;}
    }'''
new='''    <T>CompletableFuture<CommandResult<T>> command(OwnerToken token,OwnerCommand<T> command){
        CompletableFuture<CommandResult<T>> f=new CompletableFuture<>();
        synchronized(monitor){if(!(command==null||run==null||run.owner!=token||token==null||token.loop!=this||phase!=Phase.ACTIVE||run.stop||run.surface.revoked||quarantine||shutdown||queue.size()>=queueCap)){
            Run r=run;queue.add(new Task(){void execute(){commandOwner(r,command,f);}void cancel(){measuredRefused(command);f.complete(CommandResult.refused());}});monitor.notifyAll();return f;}}
        // Observer notification outside monitor; not an owner operation.
        measuredRefused(command);return CompletableFuture.completedFuture(CommandResult.refused());
    }
    private static boolean measured(OwnerCommand<?> c){try{return c!=null&&c.observesOwnerResult();}catch(Throwable ignored){return false;}}
    private static void measuredRefused(OwnerCommand<?> c){if(measured(c))try{c.measuredRefusedBeforeExecution();}catch(Throwable ignored){/* observer cannot control actual owner */}}
    private static void measuredBefore(OwnerCommand<?> c){if(measured(c))try{c.beforeMeasuredOwnerExecute();}catch(Throwable ignored){measuredRefused(c);}}
    private static <T>void measuredRaw(OwnerCommand<T> c,CommandReply<T> r){if(measured(c))try{c.afterMeasuredOwnerExecute(r);}catch(Throwable ignored){measuredRefused(c);}}
    private static <T>void measuredFinal(OwnerCommand<T> c,CommandResult<T> r,boolean current){if(measured(c))try{c.afterMeasuredOwnerResult(r,current);}catch(Throwable ignored){measuredRefused(c);}}
    private static <T>void refuseOwner(OwnerCommand<T> c,CompletableFuture<CommandResult<T>> f){measuredRefused(c);f.complete(CommandResult.refused());}
    private static <T>void finishOwner(OwnerCommand<T> c,CompletableFuture<CommandResult<T>> f,CommandResult<T> r,boolean current){
        // Dedicated actual owner-thread seam before public Future completion,
        // never an inline/asynchronous continuation on arbitrary callers.
        measuredFinal(c,r,current);f.complete(r);
    }'''
s=splice(s,old,new)
# Exact commandOwner source exchange, preserve all original actual owner/EGL gates.
old='''    private <T> void commandOwner(Run r,OwnerCommand<T> command,CompletableFuture<CommandResult<T>> f){
        if(!stillUsable(r)){f.complete(CommandResult.refused());return;}
        if(!checkCurrent(r)){failAttach(r,AttachState.STALE_AFTER_EXECUTION,"EGL no longer exact before command",false,true);f.complete(CommandResult.refused());return;}
        if(!stillUsable(r)){f.complete(CommandResult.refused());return;}
        CommandReply<T> reply;try{reply=command.execute();}catch(Throwable e){failAttach(r,AttachState.QUARANTINED,"native command outcome unknown",true,true);f.complete(new CommandResult<>(CommandState.UNKNOWN_AFTER_EXECUTION,null));return;}
        if(reply==null){failAttach(r,AttachState.QUARANTINED,"native command returned no authority",true,true);f.complete(new CommandResult<>(CommandState.UNKNOWN_AFTER_EXECUTION,null));return;}
        if(!checkCurrent(r)){failAttach(r,AttachState.STALE_AFTER_EXECUTION,"EGL no longer exact after command",false,true);f.complete(new CommandResult<>(CommandState.STALE_AFTER_EXECUTION,null));return;}
        if(!stillUsable(r)){f.complete(new CommandResult<>(CommandState.STALE_AFTER_EXECUTION,null));return;}
        if(reply.after!=AfterCommand.KEEP){List<Task> tasks;synchronized(monitor){tasks=stopLocked(r,reply.after==AfterCommand.RETIRE_UNCERTAIN);}cancel(tasks);}
        // RESULT means the closure ran under exact owner, not native success.
        // UI route still filters its one-use visit/context/receipt before publish.
        f.complete(new CommandResult<>(CommandState.RESULT,reply.value));
    }'''
new='''    private <T> void commandOwner(Run r,OwnerCommand<T> command,CompletableFuture<CommandResult<T>> f){
        if(!stillUsable(r)){refuseOwner(command,f);return;}
        if(!checkCurrent(r)){failAttach(r,AttachState.STALE_AFTER_EXECUTION,"EGL no longer exact before command",false,true);refuseOwner(command,f);return;}
        if(!stillUsable(r)){refuseOwner(command,f);return;}
        measuredBefore(command);
        // The optional local observation cannot extend dispatch authority
        // across an intervening lifecycle stop. Recheck existing owner
        // scope (no extra EGL query) before actual native command.
        if(measured(command)&&!stillUsable(r)){refuseOwner(command,f);return;}
        CommandReply<T> reply;try{reply=command.execute();}catch(Throwable e){failAttach(r,AttachState.QUARANTINED,"native command outcome unknown",true,true);finishOwner(command,f,new CommandResult<>(CommandState.UNKNOWN_AFTER_EXECUTION,null),false);return;}
        if(reply==null){failAttach(r,AttachState.QUARANTINED,"native command returned no authority",true,true);finishOwner(command,f,new CommandResult<>(CommandState.UNKNOWN_AFTER_EXECUTION,null),false);return;}
        measuredRaw(command,reply);
        if(!checkCurrent(r)){failAttach(r,AttachState.STALE_AFTER_EXECUTION,"EGL no longer exact after command",false,true);finishOwner(command,f,new CommandResult<>(CommandState.STALE_AFTER_EXECUTION,null),false);return;}
        if(!stillUsable(r)){finishOwner(command,f,new CommandResult<>(CommandState.STALE_AFTER_EXECUTION,null),false);return;}
        if(reply.after!=AfterCommand.KEEP){List<Task> tasks;synchronized(monitor){tasks=stopLocked(r,reply.after==AfterCommand.RETIRE_UNCERTAIN);}cancel(tasks);}
        // Exact same RESULT object reaches observer and then UI Future.
        // Native negative status still cannot be measured as success.
        finishOwner(command,f,new CommandResult<>(CommandState.RESULT,reply.value),reply.after==AfterCommand.KEEP);
    }'''
s=splice(s,old,new);f.write_text(s)
f=o/'Scene3DOwnerRoutePort.java';s=f.read_text()
s=splice(s,'    private volatile Context context;','''    private volatile Context context;
    private volatile OwnedRouteDiagnostics<S> diagnostics;
    private Completion lastUiCompletion;private Kind lastUiKind;private Command lastUiCommand;private CommandResult<Reply> lastUiResult;''')
s=splice(s,'        revoked.set(true);return route.revokeSurface(surface);','        revokeDiagnostics();revoked.set(true);return route.revokeSurface(surface);')
s=splice(s,'    /** Exact previously prepared command. This closure calls route once and','''    /** Explicit user request only, after UI consumed exact current warm-up
     * accepted swap. No owner work queued and no native Info query. */
    synchronized OwnedRouteDiagnostics<S> armDiagnostics(OwnerToken owner,Object visit,Completion warmup,OwnedEglPerfWindow.Config config,OwnedEglPerfWindow.Clock clock){
        if(Thread.currentThread()!=ui||revoked.get()||owner==null||visit==null||warmup==null||warmup!=lastUiCompletion||lastUiKind!=Kind.PRESENT_DEFAULT||
            warmup.status!=0||warmup.snapshot!=route.authoritative()||route.busy()||!route.hasFreshAcceptedSwap()||context==null||!loop.currentOwner(owner)||diagnostics!=null)return null;
        return diagnostics=new OwnedRouteDiagnostics<>(route,loop,this,context,owner,ui,visit,warmup.snapshot,config,clock);
    }
    private void revokeDiagnostics(){OwnedRouteDiagnostics<S> d=diagnostics;if(d!=null)d.revoke();}
    /** Required at foreground/focus/visit invalidation even if actual EGL
     * lease still awaits mandatory retirement. */
    boolean revokeDiagnosticsVisit(Object visit){
        OwnedRouteDiagnostics<S> d=diagnostics;return Thread.currentThread()==ui&&d!=null&&d.revokeVisit(visit);
    }
    synchronized boolean clearDiagnostics(OwnedRouteDiagnostics<S> d,Object visit){
        if(Thread.currentThread()!=ui||diagnostics!=d||d==null||!d.matchesVisit(visit))return false;
        d.revoke();diagnostics=null;return true;
    }
    boolean diagnosticsCurrent(){return !revoked.get();}
    boolean diagnosticsUiConsumed(Command c,CommandResult<Reply> r,Completion used){
        return Thread.currentThread()==ui&&c==lastUiCommand&&r==lastUiResult&&used==lastUiCompletion&&used!=null;
    }
    /** Exact previously prepared command. This closure calls route once and''')
s=splice(s,'        return ()->{\n            Context c=context;','        OwnerCommand<Reply> actual=()->{\n            Context c=context;')
s=splice(s,'if(route.blocked()||s==null||s.fault()==2){revoked.set(true);return CommandReply.retire(new Reply(command,result),true);}','if(route.blocked()||s==null||s.fault()==2){revoked.set(true);return CommandReply.retire(new Reply(command,result),true);}') # preserve actual route result; observer raw/final invalidates
s=splice(s,'            return CommandReply.keep(new Reply(command,result));\n        };\n    }','''            return CommandReply.keep(new Reply(command,result));
        };
        OwnedRouteDiagnostics<S> d=diagnostics;
        return d!=null&&d.measuring()?d.observe(command,actual):actual;
    }''')
s=splice(s,'        return accepted;\n    }\n}','        lastUiCompletion=accepted;lastUiKind=command.action.kind;lastUiCommand=command;lastUiResult=result;return accepted;\n    }\n}')
f.write_text(s)
for f in (R/'src/io/opencore/voxelpreview').glob('*.java'):shutil.copyfile(f,o/f.name)
