package io.opencore.voxelpreview;
import io.opencore.voxelpreview.FiniteDemoContract.Info;
import io.opencore.voxelpreview.FiniteInventoryGate.Publication;
final class FiniteContractTest {
    static int checks;static void check(boolean b){if(!b)throw new AssertionError("check "+checks);checks++;}
    static Info info(int s,int a,int selected,int dirty,int reopen,int action){return FiniteDemoContract.checkedInfo(new int[]{s,a,selected,dirty,reopen,action});}
    public static void main(String[] args){
        for(int s=-1;s<=5;s++)for(int a=-1;a<=3;a++)for(int selected=0;selected<=3;selected++)for(int dirty=-1;dirty<=2;dirty++)for(int reopen=-1;reopen<=2;reopen++)for(int action=-1;action<=4;action++){
            Info i=info(s,a,selected,dirty,reopen,action);boolean valid=s>=0&&s<=4&&a>=0&&a<=2&&s+2*a<=4&&(selected==1||selected==2)&&(dirty==0||dirty==1)&&(reopen==0||reopen==1)&&(reopen==0||dirty==1)&&action>=0&&action<=3;
            check((i!=null)==valid);
            if(i!=null){check(i.canPlace()==(reopen==0&&(selected==1?s:a)>0));check(i.canCraft()==(reopen==0&&s>=2));check(i.canEdit()==(reopen==0));}
        }
        for(int[] malformed:new int[][]{null,{}, {4,0,1,0,0}, {4,0,1,0,0,0,0}, {Integer.MAX_VALUE,Integer.MAX_VALUE,1,0,0,0}})check(FiniteDemoContract.checkedInfo(malformed)==null);
        for(int s=-2;s<=9;s++){check(FiniteDemoContract.canOpen(s)==(s==1||s==6));check(FiniteDemoContract.canCreate(s)==(s==0));}
        check(FiniteDemoContract.rgb(1)==0x495b6d&&FiniteDemoContract.rgb(2)==0xe68d2f);
        Info before=info(4,0,2,0,0,0),crafted=info(2,1,2,1,0,1),placed=info(2,0,2,1,0,1),saved=info(2,0,2,0,0,1),slate=info(2,0,1,1,0,0);
        for(int status=-1;status<=15;status++){
            check(FiniteDemoContract.craftConfirmed(status,before,crafted)==(status==0));
            check(FiniteDemoContract.selectionConfirmed(status,1,placed,slate)==(status==0));
            check(FiniteDemoContract.saveConfirmed(status,placed,saved)==(status==0));
            check(FiniteDemoContract.reloadConfirmed(status,saved)==(status==0));
        }
        check(info(2,0,1,0,1,3)==null);
        check(!FiniteDemoContract.craftConfirmed(0,before,before)&&!FiniteDemoContract.craftConfirmed(0,placed,crafted));
        check(!FiniteDemoContract.selectionConfirmed(0,1,placed,placed)&&!FiniteDemoContract.selectionConfirmed(0,2,placed,saved));
        check(!FiniteDemoContract.saveConfirmed(0,placed,placed)&&!FiniteDemoContract.reloadConfirmed(0,placed));
        check(FiniteDemoContract.actionLabel(2,crafted,placed).contains("扣减 1"));
        check(FiniteDemoContract.actionLabel(3,placed,placed).contains("无掉落")); // remove priority
        check(!FiniteDemoContract.actionLabel(2,placed,placed).contains("扣减 1"));
        FiniteInventoryGate g=new FiniteInventoryGate();check(g.pollSync()==0&&!g.current(0));
        long sync=g.requestSync();check(g.pollSync()==sync&&g.usable(sync));
        Publication first=g.publication(sync,false,before,"");check(g.accept(first));
        long command=g.beginCommand();check(command!=sync&&g.pending()&&g.beginCommand()==0&&!g.usable(command));
        check(!g.accept(first));Publication normal=g.publication(command,false,before,"");check(!g.accept(normal)&&g.pending());
        Publication done=g.publication(command,true,crafted,"");check(g.accept(done)&&!g.pending()&&g.usable(command));
        check(!g.accept(normal)&&!g.accept(done));
        Publication a=g.publication(command,false,crafted,""),b=g.publication(command,false,placed,"");check(g.accept(b)&&!g.accept(a));
        long oldCommand=g.beginCommand();Publication stale=g.publication(oldCommand,true,placed,"");long newer=g.requestSync();
        check(!g.accept(stale)&&g.pollSync()==newer&&!g.pending());
        FiniteInventoryGate other=new FiniteInventoryGate();long foreignEpoch=other.requestSync();Publication foreign=other.publication(foreignEpoch,false,placed,"");check(foreign!=null&&!g.accept(foreign));
        long newerCommand=g.beginCommand();check(g.publication(newer,true,slate,"")==null);
        check(g.accept(g.publication(newerCommand,true,null,"未确认"))&&!g.pending());
        long formerSync=g.requestSync(),laterSync=g.requestSync();check(!g.consumeSync(formerSync)&&g.consumeSync(laterSync)&&g.pollSync()==0);
        System.out.println("PASS "+checks+" finite stock/status/command consistency and stale UI gate assertions");
    }
}
