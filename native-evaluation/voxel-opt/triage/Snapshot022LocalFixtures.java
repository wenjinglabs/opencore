package io.opencore.voxelpreview;
import static io.opencore.voxelpreview.StreamingNativeContract.*;

/** Actual prospective local-only encoder with explicit 0.22 version argument, synthetic
 * native boundary only. No user/device data or version string rewrite. */
final class Snapshot022LocalFixtures {
    public static void main(String[] args){
        var fake=new StreamingRouteContractTest.Fake();
        var route=new StreamingRoute(fake);
        if(route.openWorker()!=OK)throw new AssertionError();
        var ctx=StreamingRouteContractTest.first(route);
        var snapshot=StreamingSnapshot.json(route.diagnosticSnapshot(ctx),"0.22.0",30);
        if(snapshot==null||!snapshot.contains("\"app_version\": \"0.22.0\""))throw new AssertionError();
        System.out.print(snapshot);
    }
}
