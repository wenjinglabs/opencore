package io.opencore.voxelpreview;
import java.util.Random;
import static io.opencore.voxelpreview.EditableScene3DInfoTest.*;
import static io.opencore.voxelpreview.FiniteScene3DInfoTest.finite;
import static io.opencore.voxelpreview.FiniteScene3DManualIntent.Next;
import static io.opencore.voxelpreview.FiniteScene3DInfo.*;

final class FiniteScene3DManualFormIntentTest {
    static int checks;
    static void yes(boolean b){checks++;if(!b)throw new AssertionError("form/intent "+checks);}
    static void refusal(Runnable x){try{x.run();throw new AssertionError("unexpected admitted form");}catch(IllegalArgumentException proper){checks++;}}
    static FiniteScene3DInfo check(long[] a){FiniteScene3DInfo b=checked(finite(a),11);yes(b!=null);return b;}
    static FiniteScene3DInfo pending(int staged,int total,int targetX,int targetY,int targetZ){
        long[] a=acquired(0);a[7]=1;a[8]=staged;a[9]=total;a[10]=1;a[28]=targetX;a[29]=targetY;a[30]=targetZ;
        long planned=18+total;a[32]=a[35]=a[47]=planned*HOT;a[33]=a[36]=a[46]=planned;
        a[42]=staged;a[44]=staged*HOT;a[45]=(18L+staged)*HOT;a[86]=a[87]=1;a[88]=staged;
        return check(a);
    }
    static Next next(FiniteScene3DManualIntent i,Object scope,FiniteScene3DInfo a,boolean live,boolean gl,boolean block,boolean wait,boolean draw,boolean fresh,boolean present,boolean stage){return i.next(scope,a,live,gl,block,wait,draw,fresh,present,stage);}
    static void forms(){
        FiniteScene3DRoute.Open o=FiniteScene3DForm.open(true,"-193721","-101","-2","99","8.2","16.001","12.2",0);
        yes(o.create&&o.seed==-193721&&o.x==-101&&o.y==-2&&o.z==99&&Float.floatToRawIntBits(o.fx)==Float.floatToRawIntBits(8.2f));
        yes(FiniteScene3DForm.integer("-2147483648")==Integer.MIN_VALUE&&FiniteScene3DForm.integer("2147483647")==Integer.MAX_VALUE);
        yes(FiniteScene3DForm.decimal(".5")==.5f&&FiniteScene3DForm.decimal(" -0.25 ")==-.25f);
        for(String bad:new String[]{null,"","+1","-","2147483648","-2147483649","1e2","0x10","1.5","1 2","−1","１２","1\n2","foo","99999999999999999"})refusal(()->FiniteScene3DForm.integer(bad));
        for(String bad:new String[]{null,"","+1","-","NaN","Infinity","-Infinity","1e-3","0x1p1","1,5","1.","1.0000001","123456","-."," 1,2 ","1\n2","１.２"})refusal(()->FiniteScene3DForm.decimal(bad));
        for(int p=0;p<3;p++){
            yes(FiniteScene3DForm.open(false,"0","-1874999","-64","1874999",".29","0","47.71",p).profile==p);
        }
        refusal(()->FiniteScene3DForm.open(false,"0","0","0","0","1","1","1",3));
        refusal(()->FiniteScene3DForm.target("1875000","0","0","1","1","1"));
        refusal(()->FiniteScene3DForm.target("0","63","0","1","1","1"));
        refusal(()->FiniteScene3DForm.target("0","0","-1875000","1","1","1"));
        refusal(()->FiniteScene3DForm.localFeet("0.28","1","1"));
        refusal(()->FiniteScene3DForm.localFeet("1","30.23","1"));
        refusal(()->FiniteScene3DForm.localFeet("1","1","47.72"));
        Random rng=new Random(20270105);
        for(int i=0;i<10000;i++){
            int v=rng.nextInt();yes(FiniteScene3DForm.integer(Integer.toString(v))==v);
            refusal(()->FiniteScene3DForm.integer(Integer.toString(v)+"x"));
        }
    }
    static void frames(){
        Object scope=new Object();FiniteScene3DInfo start=check(acquired(0)),drawn=check(drawn(0)),swapped=check(swapped(0));
        FiniteScene3DManualIntent i=FiniteScene3DManualIntent.frame(scope,start,false,false);yes(i!=null);
        yes(next(i,scope,start,true,true,false,false,true,false,false,false)==Next.DRAW);
        yes(next(i,scope,start,true,true,false,true,false,false,false,false)==Next.WAIT);
        yes(next(i,scope,drawn,true,true,false,false,false,true,true,false)==Next.PRESENT);
        yes(next(i,scope,drawn,true,true,false,true,false,false,false,false)==Next.WAIT);
        yes(next(i,scope,swapped,true,true,false,false,true,false,false,false)==Next.DONE);
        yes(next(i,scope,swapped,true,true,false,false,true,true,true,false)==Next.STOP);
        i=FiniteScene3DManualIntent.frame(scope,start,true,false);yes(i.awaitingAction());
        yes(next(i,scope,start,true,true,false,true,false,false,false,false)==Next.WAIT);
        yes(next(i,scope,start,true,true,false,false,true,false,false,false)==Next.DRAW);
        // Metadata reports private front but current UI never accepted it.
        yes(next(i,scope,drawn,true,true,false,false,false,false,true,false)==Next.STOP);
        i=FiniteScene3DManualIntent.frame(scope,check(renderer(0)),true,true);yes(i!=null);
        yes(next(i,scope,start,true,true,false,false,true,false,false,false)==Next.DRAW);
        long[] otherRoute=drawn(0);otherRoute[114]=2;
        yes(next(i,scope,check(otherRoute),true,true,false,false,true,true,true,false)==Next.STOP);
        long[] otherGen=acquired(0);otherGen[2]=otherGen[3]=2;
        i=FiniteScene3DManualIntent.frame(scope,start,false,false);
        yes(next(i,scope,check(otherGen),true,true,false,false,true,false,false,false)==Next.STOP);
        i=FiniteScene3DManualIntent.frame(scope,start,false,false);
        yes(next(i,new Object(),start,true,true,false,false,true,true,true,false)==Next.STOP);
        for(boolean[] f:new boolean[][]{{false,true,false},{true,false,false},{true,true,true}}){
            i=FiniteScene3DManualIntent.frame(scope,start,false,false);
            yes(next(i,scope,start,f[0],f[1],f[2],false,true,true,true,false)==Next.STOP);
        }
        yes(FiniteScene3DManualIntent.frame(scope,check(renderer(0)),false,false)==null);
        yes(FiniteScene3DManualIntent.frame(scope,start,true,true)==null);
        long[] wrong=swapped(0);wrong[1]=12;FiniteScene3DInfo foreign=checked(finite(wrong),12);
        i=FiniteScene3DManualIntent.frame(scope,start,false,false);yes(next(i,scope,foreign,true,true,false,false,true,true,true,false)==Next.STOP);
        // 1000 repeatedly canceled, mismatched-generation or mismatched-route requests never yield extra draw/present.
        for(int n=0;n<1000;n++){
            i=FiniteScene3DManualIntent.frame(scope,start,false,false);yes(next(i,scope,start,true,true,false,false,true,true,true,false)==Next.DRAW);
            yes(next(i,new Object(),drawn,true,true,false,false,true,true,true,false)==Next.STOP);
            yes(next(i,scope,drawn,true,true,false,false,true,true,true,false)==Next.STOP);
        }
    }
    static void finiteCraftFrame(){
        Object scope=new Object();
        long[] before=finite(swapped(0)),after=FiniteScene3DInfoTest.action(before,3,0);
        FiniteScene3DInfo original=checked(before,11),craft=checked(after,11);
        yes(original.slate()==8&&original.amber()==0);
        yes(craft.slate()==6&&craft.amber()==1&&craft.live()==2&&craft.deltaRevision()==1);
        FiniteScene3DManualIntent i=FiniteScene3DManualIntent.frame(scope,craft,false,false); // deliberate fresh refresh after craft
        yes(next(i,scope,craft,true,true,false,false,true,false,false,false)==Next.DRAW);
        FiniteScene3DInfo refreshed=checked(FiniteScene3DInfoTest.frame(after),11);
        yes(refreshed!=null&&next(i,scope,refreshed,true,true,false,false,false,true,true,false)==Next.PRESENT);
        yes(next(i,scope,refreshed,true,true,false,false,true,true,true,false)==Next.DONE);
        yes(next(i,scope,refreshed,true,true,false,false,true,true,true,false)==Next.STOP);
    }
    static void stages(){
        Object scope=new Object();FiniteScene3DInfo p=pending(0,6,-100,-2,99);FiniteScene3DManualIntent i=FiniteScene3DManualIntent.stages(scope,p);
        yes(i!=null);yes(next(i,scope,p,true,true,false,false,false,false,false,true)==Next.STAGE);
        yes(next(i,scope,p,true,true,false,true,false,false,false,false)==Next.WAIT);
        for(int n=1;n<=6;n++){FiniteScene3DInfo a=pending(n,6,-100,-2,99);yes(next(i,scope,a,true,true,false,false,false,false,false,true)==(n==6?Next.DONE:Next.STAGE));}
        yes(next(i,scope,p,true,true,false,false,true,true,true,true)==Next.STOP);
        i=FiniteScene3DManualIntent.stages(scope,p);yes(next(i,scope,p,true,true,false,false,false,false,false,true)==Next.STAGE);
        yes(next(i,scope,p,true,true,false,false,false,false,false,true)==Next.STOP); // refusal/no count progress, no retry
        i=FiniteScene3DManualIntent.stages(scope,p);yes(next(i,scope,p,true,true,false,false,false,false,false,true)==Next.STAGE);
        yes(next(i,scope,pending(2,6,-100,-2,99),true,true,false,false,false,false,false,true)==Next.STOP); // skip count
        i=FiniteScene3DManualIntent.stages(scope,p);yes(next(i,new Object(),p,true,true,false,false,true,true,true,true)==Next.STOP);
        // Max 18 explicit stages, never a COMMIT or additional action.
        FiniteScene3DInfo far=pending(0,18,101,62,-101);i=FiniteScene3DManualIntent.stages(scope,far);
        for(int n=0;n<18;n++){FiniteScene3DInfo a=pending(n,18,101,62,-101);yes(next(i,scope,a,true,true,false,false,false,false,false,true)==Next.STAGE);}
        yes(next(i,scope,pending(18,18,101,62,-101),true,true,false,false,false,false,false,true)==Next.DONE);
        yes(FiniteScene3DManualIntent.stages(scope,pending(18,18,101,62,-101))==null);
    }
    public static void main(String[] args){forms();frames();finiteCraftFrame();stages();System.out.println("PASS "+checks+" pure explicit signed form, one-shot frame/receipt/stale-scope and bounded stage-intent checks");}
}
