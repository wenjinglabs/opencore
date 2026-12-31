// SPDX-License-Identifier: Apache-2.0
package io.opencore.voxelpreview;

import java.io.ByteArrayOutputStream;
import java.nio.charset.StandardCharsets;
import java.nio.file.*;
import java.util.Base64;
import java.util.UUID;

/** Process-boundary fixture only, driving the existing local Worker function
 * in a separate Node test. No real transport implementation. */
final class OutboxWorkerFixture {
    private static void check(boolean yes){if(!yes)throw new AssertionError("local Worker outbox fixture");}
    private static String line(int cap)throws Exception{
        ByteArrayOutputStream out=new ByteArrayOutputStream();
        for(int n;(n=System.in.read())>=0;){if(n=='\n')return new String(out.toByteArray(),StandardCharsets.US_ASCII);if(n<32||n>126||out.size()>=cap)throw new IllegalArgumentException("bounded fixture input");out.write(n);}
        throw new IllegalArgumentException("missing fixture input");
    }
    public static void main(String[] args)throws Exception{
        Path p=Paths.get(args[1]);
        if(args[0].equals("first")){
            try(DurableOutbox o=DurableOutbox.create(p,"0.24.0",true)){
                o.foreground(true);ManualFeedback.Event e=ManualFeedback.feedback("0.24.0",ManualFeedback.Feedback.STUTTER).confirm();
                check(o.enqueue(o.previewEnqueue(e))==DurableOutbox.Enqueue.ADDED);
                DurableOutbox.Attempt a=o.beginSimulatedAttempt(o.previewRetry(e.id));check(a!=null);
                String body=o.takeSimulatedBody(a);check(body.equals(e.copyJson()));
                System.out.println(body);System.out.flush();
                // Intentionally no receipt delivered to this local process.
                // Reopen must preserve exact UUID and uncertain state.
            }
        }else if(args[0].equals("retry")){
            try(DurableOutbox o=DurableOutbox.open(p,"0.24.0")){
                check(o.views().size()==1);DurableOutbox.View row=o.views().get(0);
                check(row.state==OutboxCodec.UNCERTAIN&&row.attempts==1);o.foreground(true);
                DurableOutbox.Attempt a=o.beginSimulatedAttempt(o.previewRetry(row.id));check(a!=null);
                String body=o.takeSimulatedBody(a);check(body!=null);
                System.out.println(body);System.out.flush();
                int status=Integer.parseInt(line(3));byte[] ack=Base64.getDecoder().decode(line(344));
                check(ack.length<=ManualReportTransport.MAX_ACK_BYTES&&o.finishSimulated(a,status,ack));
                check(o.views().size()==1&&o.views().get(0).state==OutboxCodec.DUPLICATE&&o.views().get(0).attempts==2);
                System.out.println("RECEIPT_STORED");System.out.flush();
            }
        }else if(args[0].equals("verify")){
            UUID expected=UUID.fromString(args[2]);
            try(DurableOutbox o=DurableOutbox.open(p,"0.24.0")){
                check(o.views().size()==1);DurableOutbox.View row=o.views().get(0);
                check(row.id.equals(expected)&&row.state==OutboxCodec.DUPLICATE&&row.version==0&&row.attempts==2);
                o.foreground(true);check(o.previewRetry(expected)==null);
                byte[] raw=Files.readAllBytes(p.resolve("outbox.oq01"));OutboxCodec.Row persisted=OutboxCodec.decode(raw).find(expected);
                check(raw.length==48&&persisted.body()==null&&persisted.version==0&&persisted.code==0);
                System.out.println("RECEIPT_REOPENED_WITHOUT_BODY");
            }
        }else throw new IllegalArgumentException("fixture mode");
    }
}
