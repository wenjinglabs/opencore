package io.opencore.voxelpreview;

/** Exact local typed-slot JNI status contract. Unknown/malformed responses fail closed. */
final class WorldSlotContract {
    static final String EXTRA_SLOT="io.opencore.voxelpreview.requested_slot";
    static final int OK=0, INVALID=1, INACTIVE=2, MISSING=3, OCCUPIED=4,
        RECOVERY=5, INCOMPATIBLE=6, BUSY=7, CONFLICT=8, IO=9, INTERNAL=10;
    private WorldSlotContract(){}
    static final class ListResult {
        private final int[] codes;
        final int finiteCode;
        final WorldSlotGate.Snapshot gate;
        ListResult(int[] codes,boolean copyEligible,int finiteCode){
            this.codes=codes.clone();this.finiteCode=finiteCode>=0&&finiteCode<=7?finiteCode:FiniteDemoContract.UNAVAILABLE;
            WorldSlotGate.State finite=FiniteDemoContract.canOpen(this.finiteCode)?WorldSlotGate.State.READY:
                FiniteDemoContract.canCreate(this.finiteCode)?WorldSlotGate.State.EMPTY:
                this.finiteCode==FiniteDemoContract.RECOVERY||this.finiteCode==FiniteDemoContract.CORRUPT||this.finiteCode==FiniteDemoContract.INCOMPATIBLE?WorldSlotGate.State.BLOCKED:WorldSlotGate.State.UNKNOWN;
            gate=new WorldSlotGate.Snapshot(state(codes[0]),state(codes[1]),state(codes[2]),finite,copyEligible);
        }
        int code(int slot){return WorldSlotGate.typedSlot(slot)?codes[slot-1]:4;}
    }
    static ListResult checkedList(int[] nativeCodes,boolean copyEligible){
        if(nativeCodes==null||nativeCodes.length!=3)return null;
        for(int code:nativeCodes)if(code<0||code>4)return null;
        return new ListResult(nativeCodes,copyEligible,FiniteDemoContract.UNAVAILABLE);
    }
    static ListResult combinedList(int[] nativeCodes,boolean copyEligible,int finiteCode){
        ListResult checked=checkedList(nativeCodes,copyEligible);
        return new ListResult(checked==null?new int[]{4,4,4}:checked.codes,copyEligible,finiteCode);
    }
    static WorldSlotGate.State state(int code){
        switch(code){
            case 0:return WorldSlotGate.State.EMPTY;
            case 1:return WorldSlotGate.State.READY;
            case 2:case 3:return WorldSlotGate.State.BLOCKED;
            default:return WorldSlotGate.State.UNKNOWN;
        }
    }
    static String slotStatus(int code){
        switch(code){
            case 0:return "空槽（可新建）";
            case 1:return "已验证存档（可打开）";
            case 2:return "有未完成事务或需要恢复；已锁定";
            case 3:return "存档无效或不兼容；已锁定";
            default:return "状态未确认（不可创建或打开）";
        }
    }
    static String error(int code){
        switch(code){
            case INVALID:return "槽位或参数无效";
            case INACTIVE:return "未确认当前原生场景或 GL 上下文";
            case MISSING:return "存档不存在";
            case OCCUPIED:return "目标槽已存在，未覆盖";
            case RECOVERY:return "存档需要恢复检查，未自动丢弃候选";
            case INCOMPATIBLE:return "保存数据无效或不兼容";
            case BUSY:return "本地存档正在使用";
            case CONFLICT:return "存档冲突、状态已变化或另一世界尚未保存";
            case IO:return "本地读写结果未确认；请重新检查，不要盲目重试";
            case 11:return "配对存档与固定演示不兼容";
            case 12:return "配对保存结果未确认，需重新读取检查";
            case 13:return "库存不足";
            case 14:return "需明确重新读取已提交配对存档，暂不能修改或重试保存";
            default:return "原生内部操作或渲染未确认";
        }
    }
    static boolean confirmedActive(int requested,int result,int active){
        return WorldSlotGate.validSlot(requested)&&result==OK&&active==requested;
    }
    static String label(int slot){return slot==0?"原始世界（VXL1）":slot==FiniteDemoContract.SLOT?"有限合成演示（NWP1）":WorldSlotGate.typedSlot(slot)?"类型化世界 "+slot+"（VXS2）":"未确认世界";}
}
