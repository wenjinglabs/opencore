// SPDX-License-Identifier: Apache-2.0
package io.opencore.voxelpreview;

import android.content.Context;
import android.os.Debug;
import android.os.Looper;
import android.os.PowerManager;
import android.os.SystemClock;

/** Android API29+ adapter. Caller provides app context; explicit two-sample
 * use only. Refuse the main thread before any metrics are collected.
 * No report scheduling, file access, identifiers, listeners or network.
 */
final class AndroidPhoneProcessReader implements PhoneProcessBoundary.Reader {
    private final PowerManager power;
    AndroidPhoneProcessReader(Context context){
        if(context==null||context.getApplicationContext()==null)throw new IllegalArgumentException("app context");
        power=context.getApplicationContext().getSystemService(PowerManager.class);
    }
    private void worker(){if(Looper.myLooper()==Looper.getMainLooper())throw new IllegalStateException("background sample only");}
    public long elapsedNs(){worker();return SystemClock.elapsedRealtimeNanos();}
    public long processCpuMs(){worker();return android.os.Process.getElapsedCpuTime();}
    private static long available(int value){return value>0?value:-1;}
    public PhoneProcessBoundary.Memory memory(){
        worker();Debug.MemoryInfo info=new Debug.MemoryInfo();Debug.getMemoryInfo(info);
        long heap=Debug.getNativeHeapAllocatedSize();
        return new PhoneProcessBoundary.Memory(available(info.getTotalPss()),available(info.nativePss),
                available(info.getTotalPrivateDirty()),heap>=0?heap:-1);
    }
    public int thermal(){worker();return power==null?-1:power.getCurrentThermalStatus();}
}
