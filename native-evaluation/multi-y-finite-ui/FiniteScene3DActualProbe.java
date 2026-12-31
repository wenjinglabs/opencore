// SPDX-License-Identifier: Apache-2.0
package io.opencore.voxelpreview;

/** Read-only check inserted at the frozen native-test exact Info helper.
 * Counts only synthetic controlled host reports; never saves raw arrays. */
final class FiniteScene3DActualProbe {
    private static FiniteScene3DInfo prior;
    private static int reports,attempts,disks;
    static void accept(long[] a){
        FiniteScene3DInfo s=FiniteScene3DInfo.checked(a,a[1]);if(s==null)throw new AssertionError("invalid actual F256 observation "+reports);
        reports++;
        if(prior!=null&&s.lease()==prior.lease()){
            if(s.attempts()==FiniteScene3DInfo.next(prior.attempts())){
                if(!FiniteScene3DActionProof.attempt(prior,s,(int)s.at(156),s.at(157)))throw new AssertionError("actual adjacent attempt proof "+reports);
                attempts++;
            }
            if(s.operation()==FiniteScene3DInfo.next(prior.operation())){
                if(!FiniteScene3DActionProof.disk(prior,s,s.at(193)==2,s.at(197)))throw new AssertionError("actual paired disk proof "+reports);
                disks++;
            }
        }
        prior=s;
    }
    public static void main(String[] args)throws Exception{
        if(args.length!=2)throw new IllegalArgumentException("kind + empty synthetic run dir");
        switch(args[0]){
            case "baseline":Finite3DHostTest.main(new String[]{args[1]});break;
            case "profiles":ReviewerFiniteProfiles.main(new String[]{args[1]});break;
            default:throw new IllegalArgumentException("kind");
        }
        System.out.println("PASS "+reports+" actual immutable F256 inbound reports, "+attempts+" adjacent accepted attempt proofs, "+disks+" adjacent paired disk proofs");
    }
}
