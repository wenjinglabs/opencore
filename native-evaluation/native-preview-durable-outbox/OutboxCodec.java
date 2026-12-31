// SPDX-License-Identifier: Apache-2.0
package io.opencore.voxelpreview;

import java.nio.ByteBuffer;
import java.nio.ByteOrder;
import java.util.ArrayList;
import java.util.Collections;
import java.util.Comparator;
import java.util.List;
import java.util.UUID;
import java.util.zip.CRC32;

/** Fixed, bounded OQ01 local storage. No arbitrary JSON input, actual endpoint,
 * raw report, timestamp, device/installation identifier or credential.
 * Canonical typed event bytes are reconstructed only for active local drafts.
 * Terminal receipts retain UUID, outcome and attempt count, never event body. */
final class OutboxCodec {
    static final int MAX_ACTIVE=32,MAX_RECORDS=64,MAX_ATTEMPTS=65535;
    static final int HEADER=20,ROW=24,MAX_BYTES=HEADER+MAX_RECORDS*ROW+4;
    static final int QUEUED=1,PENDING=2,UNCERTAIN=3,RETRYABLE=4,
            ACCEPTED=5,DUPLICATE=6,REJECTED=7,CONFLICT=8,DISCARDED=9,NOT_SENT=10;
    // Codes and versions are closed, wire-stable literals. The current .25
    // emitter remains local-only; .26 and unknown aliases are not admitted.
    private static final String[] FEEDBACK={
        "{\"category\":\"bug\",\"code\":\"render_incorrect\"}",
        "{\"category\":\"bug\",\"code\":\"controls_issue\"}",
        "{\"category\":\"bug\",\"code\":\"window_move_failed\"}",
        "{\"category\":\"performance\",\"code\":\"slow_render\"}",
        "{\"category\":\"performance\",\"code\":\"stutter\"}",
        "{\"category\":\"performance\",\"code\":\"memory_pressure\"}",
        "{\"category\":\"performance\",\"code\":\"startup_slow\"}",
        "{\"category\":\"other\",\"code\":\"other\"}"
    };
    private static final String MARKER="{\"component\":\"diagnostics\",\"error_code\":\"prior_run_unclean\",\"fatal\":false}";
    static int version(String v){
        for(int k=17;k<=25;k++)if(("0."+k+".0").equals(v))return k;
        return 0;
    }
    static String versionText(int v){return v>=17&&v<=25?"0."+v+".0":null;}
    static boolean offlineReviewed(int v){return v>=17&&v<=24;}
    static boolean terminal(int state){return state>=ACCEPTED&&state<=DISCARDED;}
    static boolean uuid(UUID x){return x!=null&&x.version()==4&&x.variant()==2;}
    static final Comparator<UUID> ORDER=(a,b)->{
        int n=Long.compareUnsigned(a.getMostSignificantBits(),b.getMostSignificantBits());
        return n!=0?n:Long.compareUnsigned(a.getLeastSignificantBits(),b.getLeastSignificantBits());
    };
    static final class Row {
        final UUID id;final int state,version,code,attempts;
        Row(UUID id,int state,int version,int code,int attempts){
            if(!uuid(id)||state<QUEUED||state>NOT_SENT||attempts<0||attempts>MAX_ATTEMPTS
                    ||(terminal(state)?version!=0||code!=0:versionText(version)==null||code<1||code>9)
                    ||(state==QUEUED&&attempts!=0)||(state!=QUEUED&&state!=DISCARDED&&attempts==0))
                throw new IllegalArgumentException("row schema");
            this.id=id;this.state=state;this.version=version;this.code=code;this.attempts=attempts;
        }
        String body(){
            if(terminal(state))return null;
            return envelope(id,version,code);
        }
        Row transition(int next,int attempt){
            return terminal(next)?new Row(id,next,0,0,attempt):new Row(id,next,version,code,attempt);
        }
    }
    static String envelope(UUID id,int v,int code){
        if(!uuid(id)||versionText(v)==null||code<1||code>9)throw new IllegalArgumentException("event schema");
        String kind=code==9?"crash":"feedback";String payload=code==9?MARKER:FEEDBACK[code-1];
        return "{\"schema_version\":1,\"event_id\":\""+id+"\",\"kind\":\""+kind+"\",\"app_version\":\""+versionText(v)+"\",\"payload\":"+payload+"}";
    }
    /** Only typed final emitter object, actual declared installed version, exact
     * known canonical shape. No public string import/deserialization route. */
    static Row fromEvent(ManualFeedback.Event event,String installed){
        int v=version(installed);
        if(v==0||!ManualFeedback.supportsLocalVersion(installed)||event==null||!uuid(event.id))return null;
        String body=event.copyJson();if(body==null||body.length()>384)return null;
        for(int c=1;c<=9;c++)if(body.equals(envelope(event.id,v,c)))return new Row(event.id,QUEUED,v,c,0);
        return null;
    }
    static final class State {
        final long revision;final boolean enabled;final List<Row> rows;
        State(long revision,boolean enabled,List<Row> rows){
            if(revision<=0||rows==null||rows.size()>MAX_RECORDS||!enabled&&!rows.isEmpty())throw new IllegalArgumentException("state schema");
            int active=0;UUID prior=null;
            for(Row r:rows){
                if(r==null||(prior!=null&&ORDER.compare(prior,r.id)>=0))throw new IllegalArgumentException("state ordering");
                if(!terminal(r.state))active++;
                prior=r.id;
            }
            if(active>MAX_ACTIVE)throw new IllegalArgumentException("active cap");
            this.revision=revision;this.enabled=enabled;this.rows=Collections.unmodifiableList(new ArrayList<>(rows));
        }
        static State initial(){return new State(1,true,Collections.emptyList());}
        int active(){int n=0;for(Row r:rows)if(!terminal(r.state))n++;return n;}
        Row find(UUID id){if(id==null)return null;for(Row r:rows)if(r.id.equals(id))return r;return null;}
        private long next(){if(revision==Long.MAX_VALUE)throw new IllegalStateException("revision exhausted");return revision+1;}
        State put(Row row){
            List<Row> rs=new ArrayList<>(rows);Row prev=find(row.id);if(prev!=null)rs.remove(prev);rs.add(row);rs.sort((a,b)->ORDER.compare(a.id,b.id));
            return new State(next(),enabled,rs);
        }
        State remove(UUID id){List<Row> rs=new ArrayList<>(rows);Row old=find(id);if(old==null)throw new IllegalArgumentException("missing row");rs.remove(old);return new State(next(),enabled,rs);}
        State optIn(boolean consent){return new State(next(),consent,Collections.emptyList());}
    }
    static byte[] encode(State s){
        int len=HEADER+s.rows.size()*ROW+4;ByteBuffer b=ByteBuffer.allocate(len).order(ByteOrder.BIG_ENDIAN);
        b.putInt(0x4f513031).put((byte)1).put((byte)(s.enabled?1:0)).putShort((short)0).putLong(s.revision).putShort((short)s.rows.size()).putShort((short)0);
        for(Row r:s.rows)b.putLong(r.id.getMostSignificantBits()).putLong(r.id.getLeastSignificantBits())
                .put((byte)r.state).put((byte)r.version).put((byte)r.code).put((byte)0).putShort((short)r.attempts).putShort((short)0);
        CRC32 crc=new CRC32();crc.update(b.array(),0,len-4);b.putInt((int)crc.getValue());return b.array();
    }
    static State decode(byte[] bytes){
        if(bytes==null||bytes.length<HEADER+4||bytes.length>MAX_BYTES)throw new IllegalArgumentException("wire length");
        CRC32 crc=new CRC32();crc.update(bytes,0,bytes.length-4);
        ByteBuffer b=ByteBuffer.wrap(bytes).order(ByteOrder.BIG_ENDIAN);
        if(b.getInt(bytes.length-4)!=(int)crc.getValue()||b.getInt()!=0x4f513031||b.get()!=1)throw new IllegalArgumentException("wire envelope");
        int enabled=b.get()&255;
        if(enabled>1||b.getShort()!=0)throw new IllegalArgumentException("wire flags");
        long rev=b.getLong();int n=b.getShort()&65535;
        if(b.getShort()!=0||n>MAX_RECORDS||bytes.length!=HEADER+n*ROW+4)throw new IllegalArgumentException("wire count");
        List<Row> rows=new ArrayList<>(n);
        for(int i=0;i<n;i++){
            UUID id=new UUID(b.getLong(),b.getLong());int state=b.get()&255,v=b.get()&255,code=b.get()&255;
            if(b.get()!=0)throw new IllegalArgumentException("wire reserved");
            int attempts=b.getShort()&65535;if(b.getShort()!=0)throw new IllegalArgumentException("wire reserved");
            rows.add(new Row(id,state,v,code,attempts));
        }
        return new State(rev,enabled==1,rows);
    }
}
