// SPDX-License-Identifier: Apache-2.0
package io.opencore.voxelpreview;

import java.util.concurrent.atomic.AtomicInteger;

/**
 * Local-only process boundary probe, intended for two user-authorized
 * background samples outside renderer/tick/owner queues. Numeric units
 * explicit; no PID, model, identifiers, raw timestamps, or transport.
 */
final class PhoneProcessBoundary {
    static final long MAX_NS=120_000_000_000L;
    static final long MAX_CPU_MS=86_400_000L, MAX_KIB=16L*1024L*1024L;
    interface Reader {
        long elapsedNs();
        long processCpuMs();
        Memory memory();
        int thermal();
    }
    static final class Memory {
        final long pssKiB,nativePssKiB,privateDirtyKiB,nativeHeapAllocatedBytes;
        Memory(long p,long n,long d,long h){
            if(p < -1||p>MAX_KIB||n < -1||n>MAX_KIB||d < -1||d>MAX_KIB||
                h < -1||h>MAX_KIB*1024L)throw new IllegalArgumentException("memory range");
            pssKiB=p;nativePssKiB=n;privateDirtyKiB=d;nativeHeapAllocatedBytes=h;
        }
        static Memory unknown(){return new Memory(-1,-1,-1,-1);}
    }
    static final class Boundary {
        final long wallBefore,wallAfter,cpuBefore,cpuAfter;
        final Memory memory;
        final int thermalStatus;
        private Boundary(long wb,long wa,long cb,long ca,Memory m,int t){
            if(wb<0||wa<wb||cb<0||ca<cb||wa-wb>MAX_NS||ca-cb>MAX_CPU_MS||
               m==null||t < -1||t>6)throw new IllegalArgumentException("boundary");
            wallBefore=wb;wallAfter=wa;cpuBefore=cb;cpuAfter=ca;memory=m;thermalStatus=t;
        }
    }
    // Caller must run this off render/main. Read expensive memory at only
    // explicit boundaries; report sample cost separately.
    private static Boundary sample(Reader reader){
        if(reader==null)throw new IllegalArgumentException("reader");
        long wb=reader.elapsedNs(),cb=reader.processCpuMs();
        int t;
        try {t=reader.thermal();if(t<0||t>6)t=-1;} catch(RuntimeException unavailable){t=-1;}
        Memory mem;
        try {mem=reader.memory();if(mem==null)mem=Memory.unknown();} catch(RuntimeException unavailable){mem=Memory.unknown();}
        long ca=reader.processCpuMs(),wa=reader.elapsedNs();
        return new Boundary(wb,wa,cb,ca,mem,t);
    }
    // UI issues exact one-use sampling tickets. A worker must capture each
    // separately; an old or foreign receipt cannot mint authority even if
    // a caller supplies the currently valid scope. No scheduler here.
    static final class Ticket {
        private final Thread ui;
        private static final int ISSUED=0,CLAIMED=1,CANCELED=2;
        private final AtomicInteger state=new AtomicInteger(ISSUED);
        private Ticket(Thread ui){this.ui=ui;}
    }
    static final class Receipt {
        private final Ticket ticket;
        private final Boundary value;
        private Receipt(Ticket t,Boundary b){ticket=t;value=b;}
    }
    static Receipt capture(Ticket ticket,Reader reader){
        if(ticket==null||reader==null||Thread.currentThread()==ticket.ui||
                !ticket.state.compareAndSet(Ticket.ISSUED,Ticket.CLAIMED))return null;
        try{return new Receipt(ticket,sample(reader));}catch(RuntimeException invalid){return null;}
    }
    // Scope is local identity supplied by UI. Exact same reference only;
    // a pause, new visit or loss revokes any in-flight or stored sample.
    static final class Window {
        private final Thread ui=Thread.currentThread();
        private final Object scope;
        private Ticket ticket;
        private Boundary start;
        private boolean invalid,consumed,starting;
        Window(Object scope){if(scope==null)throw new IllegalArgumentException("scope");this.scope=scope;}
        private boolean valid(Object exact){return Thread.currentThread()==ui&&exact==scope&&!invalid&&!consumed;}
        Ticket requestStart(Object exact){
            if(!valid(exact)||ticket!=null||start!=null)return null;
            starting=true;return ticket=new Ticket(ui);
        }
        boolean acceptStart(Object exact,Receipt receipt){
            if(!valid(exact)||!starting||ticket==null||receipt==null||receipt.ticket!=ticket)return false;
            start=receipt.value;ticket=null;starting=false;return true;
        }
        Ticket requestEnd(Object exact){
            if(!valid(exact)||ticket!=null||start==null)return null;
            starting=false;return ticket=new Ticket(ui);
        }
        void fail(Object exact,Ticket failed){
            if(valid(exact)&&failed!=null&&ticket==failed)revoke(exact);
        }
        void revoke(Object exact){
            if(Thread.currentThread()==ui&&exact==scope){
                invalid=true;start=null;
                // Do not read metrics for a stale queued/unclaimed request.
                // A running capture cannot be interrupted; its exact receipt
                // is rejected after invalidation.
                if(ticket!=null)ticket.state.compareAndSet(Ticket.ISSUED,Ticket.CANCELED);
                ticket=null;
            }
        }
        Report finish(Object exact,Receipt receipt){
            if(!valid(exact)||starting||ticket==null||receipt==null||receipt.ticket!=ticket||start==null)return null;
            consumed=true;ticket=null;
            Boundary a=start,b=receipt.value;start=null;
            if(b.wallBefore<a.wallAfter||b.cpuBefore<a.cpuAfter)return null;
            long wall=b.wallBefore-a.wallAfter,cpu=b.cpuBefore-a.cpuAfter;
            if(wall<1||wall>MAX_NS||cpu>MAX_CPU_MS)return null;
            return new Report(wall,cpu,a,b);
        }
    }
    static final class Report {
        final long elapsedWallNs,processCpuMs;final Boundary start,end;
        private Report(long w,long c,Boundary a,Boundary b){elapsedWallNs=w;processCpuMs=c;start=a;end=b;}
        private static String number(long v){return v<0?"null":Long.toString(v);}
        private static String memory(Memory m){
            return "{\"pss_kib\":"+number(m.pssKiB)+",\"native_pss_kib\":"+number(m.nativePssKiB)+
                ",\"private_dirty_kib\":"+number(m.privateDirtyKiB)+",\"native_heap_allocated_bytes\":"+number(m.nativeHeapAllocatedBytes)+"}";
        }
        String json(){
            return "{\"schema_version\":1,\"kind\":\"phone_process_boundaries\",\"elapsed_wall_ns\":"+elapsedWallNs+
                ",\"process_cpu_ms\":"+processCpuMs+",\"thermal_status_start\":"+number(start.thermalStatus)+
                ",\"thermal_status_end\":"+number(end.thermalStatus)+",\"memory_start\":"+memory(start.memory)+
                ",\"memory_end\":"+memory(end.memory)+",\"sample_wall_ns_start\":"+(start.wallAfter-start.wallBefore)+
                ",\"sample_wall_ns_end\":"+(end.wallAfter-end.wallBefore)+",\"sample_cpu_ms_start\":"+(start.cpuAfter-start.cpuBefore)+
                ",\"sample_cpu_ms_end\":"+(end.cpuAfter-end.cpuBefore)+"}";
        }
    }
}
