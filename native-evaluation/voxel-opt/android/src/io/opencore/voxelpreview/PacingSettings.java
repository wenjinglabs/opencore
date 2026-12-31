package io.opencore.voxelpreview;

import android.content.Context;

/** User-selected local render callback request target. No adaptive policy, no network. */
final class PacingSettings {
    private static final String PREF="voxel.pacing.v1", KEY="callback_target";
    private PacingSettings(){}
    static int read(Context c){
        try{return CallbackPacer.normalize(c.getSharedPreferences(PREF,Context.MODE_PRIVATE).getInt(KEY,0));}
        catch(RuntimeException corrupted){return 0;}
    }
    static void write(Context c,int target){
        c.getSharedPreferences(PREF,Context.MODE_PRIVATE).edit().putInt(KEY,CallbackPacer.normalize(target)).apply();
    }
    static String describe(int target){
        return target==30?"30 次/秒请求目标":target==60?"60 次/秒请求目标":"连续回调（原默认）";
    }
}
