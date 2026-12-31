#!/usr/bin/env python3
"""Mechanical generated-only candidate; exact selected Java sources asserted by prepare."""
from pathlib import Path
import sys
root=Path(sys.argv[1])
def rep(s,a,b):assert s.count(a)==1,a[:140];return s.replace(a,b)
def patch(name,fn):
 p=root/(name+'.java');p.write_text(fn(p.read_text()))
def info(s):
 a='''    static FiniteScene3DInfo checked(long[] raw,long expected){
        if(raw==null||raw.length!=LENGTH)return null;
        long[] a=raw.clone();
        return durable(a)&&cpu(a,expected)&&rendering(a)?new FiniteScene3DInfo(a):null;
    }'''
 b='''    static FiniteScene3DInfo checked(long[] raw,long expected){
        if(raw==null||raw.length!=LENGTH)return null;
        long[] a=raw.clone();
        return durable(a)&&cpu(a,expected)&&rendering(a)?new FiniteScene3DInfo(a):null;
    }
    // Same final predicate as checked(raw), preserving arbitrary ingress
    // byte-for-byte and keeping only owned-native validation private.
    private static FiniteScene3DInfo checkedOwned(long[] a,long expected){
        if(a==null||a.length!=LENGTH)return null;
        return durable(a)&&cpu(a,expected)&&rendering(a)?new FiniteScene3DInfo(a):null;
    }
    /**
     * One-use, exact receiver/phase, same-thread transfer solely from actual native reader.
     * JNI allocates and returns a fresh Java long[]; the array is never
     * returned or accepted through this API. Arbitrary caller arrays still
     * use checked(raw,expected) and its defensive copy.
     */
    static final class NativeRead {
        private final Thread owner=Thread.currentThread();
        private final long lease;
        private final Object receiver;
        private final boolean recovery;
        private long[] owned;
        private boolean consumed;
        private NativeRead(long lease,Object receiver,boolean recovery,long[] owned){this.lease=lease;this.receiver=receiver;this.recovery=recovery;this.owned=owned;}
        boolean available(long expected,Object exact,boolean readback){return Thread.currentThread()==owner&&expected==lease&&receiver==exact&&recovery==readback&&!consumed;}
        boolean present(long expected,Object exact,boolean readback){return available(expected,exact,readback)&&owned!=null;}
        FiniteScene3DInfo take(long expected,Object exact,boolean readback){
            if(!available(expected,exact,readback))return null;
            consumed=true;long[] a=owned;owned=null;
            return checkedOwned(a,expected);
        }
    }
    static NativeRead readNative(long exactLease,Object exactReceiver,boolean readback){
        if(exactLease<=0||exactReceiver==null)throw new IllegalArgumentException("native read scope");
        return new NativeRead(exactLease,exactReceiver,readback,FiniteScene3DPreview.nativeFinite3DInfo(exactLease));
    }'''
 return rep(s,a,b)
patch('FiniteScene3DInfo',info)
def calls(s):
 a='    @Override public long[] info(long exactLease){return nativeFinite3DInfo(exactLease);}'
 return rep(s,a,a+'\n    FiniteScene3DInfo.NativeRead readNative(long exactLease,Dispatch exact,boolean readback){return FiniteScene3DInfo.readNative(exactLease,exact,readback);}')
patch('FiniteScene3DJniCalls',calls)
def route(s):
 a='''        FiniteScene3DInfo a=raw==null?null:checked(raw,id);
        if(raw!=null&&a==null||!recognized(c,status,a)){'''
 b='''        FiniteScene3DInfo a=raw==null?null:checked(raw,id);
        return settleChecked(d,status,a,raw!=null&&a==null);
    }
    synchronized Completion settleNative(Dispatch d,long status,NativeRead read){
        if(d==null||d.route!=this||inFlight!=d||Thread.currentThread()!=d.thread)return null;
        Command c=d.command;long id=c.kind==Kind.OPEN&&status>0?status:lease;
        boolean mismatch=read!=null&&!read.available(id,d,false);
        boolean present=read!=null&&read.present(id,d,false);
        FiniteScene3DInfo a=read==null||mismatch?null:read.take(id,d,false);
        return settleChecked(d,status,a,mismatch||present&&a==null);
    }
    private Completion settleChecked(Dispatch d,long status,FiniteScene3DInfo a,boolean invalid){
        Command c=d.command;
        if(invalid||!recognized(c,status,a)){'''
 s=rep(s,a,b)
 a='''        long s=knownStatus;FiniteScene3DInfo a=raw==null?null:checked(raw,lease);
        if(raw!=null&&a==null||!recognized(d.command,s,a))return false;'''
 b='''        long s=knownStatus;FiniteScene3DInfo a=raw==null?null:checked(raw,lease);
        return readbackChecked(d,s,a,raw!=null&&a==null);
    }
    synchronized boolean readbackNative(Dispatch d,NativeRead read){
        if(d==null||unresolved!=d||knownStatus==null||Thread.currentThread()!=d.thread||quarantined)return false;
        long s=knownStatus;
        boolean mismatch=read!=null&&!read.available(lease,d,true);
        boolean present=read!=null&&read.present(lease,d,true);
        FiniteScene3DInfo a=read==null||mismatch?null:read.take(lease,d,true);
        return readbackChecked(d,s,a,mismatch||present&&a==null);
    }
    private boolean readbackChecked(Dispatch d,long s,FiniteScene3DInfo a,boolean invalid){
        if(invalid||!recognized(d.command,s,a))return false;'''
 return rep(s,a,b)
patch('FiniteScene3DRoute',route)
def exec_(s):
 a='''        long[] raw=null;if(lease>0)try{raw=calls.info(lease);}catch(Throwable failure){/* known native status, missing observation */}
        Completion completion=route.settle(d,status,raw);'''
 b='''        Completion completion;
        if(calls instanceof FiniteScene3DJniCalls){
            FiniteScene3DInfo.NativeRead read=null;
            if(lease>0)try{read=((FiniteScene3DJniCalls)calls).readNative(lease,d,false);}catch(Throwable failure){/* known native status, missing observation */}
            completion=route.settleNative(d,status,read);
        }else{
            long[] raw=null;if(lease>0)try{raw=calls.info(lease);}catch(Throwable failure){/* known native status, missing observation */}
            completion=route.settle(d,status,raw);
        }'''
 s=rep(s,a,b)
 a='''        long[] raw;try{raw=calls.info(lease);}catch(Throwable failed){return false;}
        return route.readback(d,raw);'''
 b='''        if(calls instanceof FiniteScene3DJniCalls){
            FiniteScene3DInfo.NativeRead read;
            try{read=((FiniteScene3DJniCalls)calls).readNative(lease,d,true);}catch(Throwable failed){return false;}
            return route.readbackNative(d,read);
        }
        long[] raw;try{raw=calls.info(lease);}catch(Throwable failed){return false;}
        return route.readback(d,raw);'''
 return rep(s,a,b)
patch('FiniteScene3DExecution',exec_)
