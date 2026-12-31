package io.opencore.voxelpreview;

/** Exact checked finite-demo JNI UI facts, distinct from creative material IDs and storage. */
final class FiniteDemoContract {
    static final int SLOT=4,SLATE=1,AMBER=2;
    static final int EMPTY=0,READY=1,RECOVERY=2,CORRUPT=3,UNAVAILABLE=4,INCOMPATIBLE=5,ACTIVE=6,BUSY=7;
    static final int UNCHANGED=0,CHANGED=1,NO_STOCK=2,BLOCKED=3;
    static final int OK=0,INSUFFICIENT=13,NEEDS_REOPEN=14;
    private FiniteDemoContract(){}
    static final class Info {
        final int slate,amber,selected,lastAction;
        final boolean dirty,needsReopen;
        private Info(int slate,int amber,int selected,boolean dirty,boolean reopen,int lastAction){
            this.slate=slate;this.amber=amber;this.selected=selected;this.dirty=dirty;needsReopen=reopen;this.lastAction=lastAction;
        }
        int count(int id){return id==SLATE?slate:id==AMBER?amber:0;}
        boolean canPlace(){return !needsReopen&&count(selected)>0;}
        boolean canCraft(){return !needsReopen&&slate>=2;}
        boolean canEdit(){return !needsReopen;}
    }
    static Info checkedInfo(int[] n){
        if(n==null||n.length!=6||n[0]<0||n[0]>4||n[1]<0||n[1]>2||n[0]+2*n[1]>4||
            !validItem(n[2])||(n[3]!=0&&n[3]!=1)||(n[4]!=0&&n[4]!=1)||(n[4]==1&&n[3]==0)||n[5]<0||n[5]>3)return null;
        return new Info(n[0],n[1],n[2],n[3]==1,n[4]==1,n[5]);
    }
    static boolean validItem(int id){return id==SLATE||id==AMBER;}
    static boolean canOpen(int status){return status==READY||status==ACTIVE;}
    static boolean canCreate(int status){return status==EMPTY;}
    static String statusLabel(int status){switch(status){
        case EMPTY:return "空槽（可新建）";
        case READY:return "已验证配对存档（可打开）";
        case ACTIVE:return "本进程已有演示（可继续；不代表已保存）";
        case RECOVERY:return "未完成事务或需恢复检查；保留数据";
        case CORRUPT:return "配对存档无效；保留数据";
        case INCOMPATIBLE:return "配对存档不兼容；保留数据";
        case BUSY:return "配对存储正在使用";
        default:return "状态未确认";
    }}
    static String name(int id){return id==SLATE?"板岩":id==AMBER?"琥珀瓦":"未确认";}
    static int rgb(int id){return id==SLATE?0x495b6d:id==AMBER?0xe68d2f:0;}
    static boolean selectionConfirmed(int status,int desired,Info before,Info after){
        return status==OK&&validItem(desired)&&before!=null&&after!=null&&!before.needsReopen&&!after.needsReopen&&
            after.selected==desired&&before.slate==after.slate&&before.amber==after.amber&&before.dirty==after.dirty&&after.lastAction==UNCHANGED;
    }
    static boolean craftConfirmed(int status,Info before,Info after){
        return status==OK&&before!=null&&after!=null&&before.canCraft()&&!after.needsReopen&&after.dirty&&
            after.slate==before.slate-2&&after.amber==before.amber+1&&after.selected==before.selected&&after.lastAction==CHANGED;
    }
    static boolean saveConfirmed(int status,Info before,Info after){
        return status==OK&&before!=null&&after!=null&&!before.needsReopen&&!after.needsReopen&&!after.dirty&&
            before.slate==after.slate&&before.amber==after.amber&&before.selected==after.selected;
    }
    static boolean reloadConfirmed(int status,Info after){return status==OK&&after!=null&&!after.dirty&&!after.needsReopen&&after.selected==AMBER;}
    static String actionLabel(int actions,Info before,Info after){
        if(after==null)return "库存或编辑结果未确认";
        if(after.lastAction==NO_STOCK)return "库存不足，未确认放置";
        if(after.lastAction==BLOCKED||after.needsReopen)return "配对存档需要重新检查，动作已阻止";
        if(after.lastAction!=CHANGED)return "未确认有效编辑";
        if((actions&1)!=0){
            return before!=null&&before.slate==after.slate&&before.amber==after.amber&&after.dirty?"销毁已确认（无掉落、不返还库存）":"销毁后的库存结果待确认";
        }
        if((actions&2)!=0&&before!=null&&before.selected==after.selected&&after.dirty){
            boolean exact=after.selected==SLATE?after.slate==before.slate-1&&after.amber==before.amber:after.amber==before.amber-1&&after.slate==before.slate;
            if(exact)return "放置已确认，库存扣减 1";
        }
        return "编辑后的库存结果待确认";
    }
}
