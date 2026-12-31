package io.opencore.voxelpreview;

import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Paths;
import java.util.UUID;
import static io.opencore.voxelpreview.ManualReportTransport.*;

/** Actual encoder and exact ACK parser parity against local Worker fixtures only. */
final class WorkerAckFixture {
    public static void main(String[] args)throws Exception{
        if(args.length==1&&args[0].equals("emit")){
            for(String v:new String[]{"0.17.0","0.18.0","0.19.0","0.20.0","0.21.0","0.22.0","0.23.0","0.24.0"}){
                System.out.println(ManualFeedback.feedback(v,ManualFeedback.Feedback.RENDER_INCORRECT).confirm().copyJson());
                System.out.println(ManualFeedback.crash(v,ManualFeedback.Component.DIAGNOSTICS,ManualFeedback.CrashEvidence.PRIOR_RUN_UNCLEAN).confirm().copyJson());
            }
            return;
        }
        int n=0,accepted=0,duplicate=0,conflict=0,retry=0,rejected=0;
        for(String row:Files.readAllLines(Paths.get(args[0]),StandardCharsets.UTF_8)){
            String[] f=row.split("\t",-1);
            if(f.length!=6)throw new AssertionError("fixture shape");
            UUID id=UUID.fromString(f[0]);int status=Integer.parseInt(f[1]);Outcome expected=Outcome.valueOf(f[2]);
            Response response=new Response(status,"https://native-preview.invalid"+PATH,false,f[3],f[4].isEmpty()?null:f[4],f[5].getBytes(StandardCharsets.UTF_8));
            Outcome actual=classify(response,"https://native-preview.invalid"+PATH,id);
            if(actual!=expected)throw new AssertionError("actual Worker ACK parser mismatch");
            n++;
            if(actual==Outcome.ACCEPTED)accepted++;else if(actual==Outcome.DUPLICATE)duplicate++;else if(actual==Outcome.CONFLICT)conflict++;
            else if(actual==Outcome.RETRYABLE)retry++;else if(actual==Outcome.REJECTED)rejected++;
        }
        if(n!=66||accepted!=16||duplicate!=16||conflict!=16||retry!=16||rejected!=2)throw new AssertionError("actual local Worker fixture count");
        System.out.println("PASS "+n+" actual in-memory local Worker ACK/error bodies: "+accepted+" accepted, "+duplicate+" duplicate, "+conflict+" conflict, "+retry+" disabled/retryable, "+rejected+" unreviewed version/kind rejects; no network");
    }
}
