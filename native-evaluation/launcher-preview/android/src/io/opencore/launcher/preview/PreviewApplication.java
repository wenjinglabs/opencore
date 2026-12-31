package io.opencore.launcher.preview;

import android.app.Activity;
import android.app.Application;
import android.os.Bundle;
import android.os.Handler;
import android.os.Looper;
import java.io.IOException;

/** Tracks foreground process visits across all preview and diagnostic Activities. */
public final class PreviewApplication extends Application implements Application.ActivityLifecycleCallbacks {
    private final Handler timer=new Handler(Looper.getMainLooper());
    private DiagnosticStore store;
    private int started;
    private boolean foreground;
    private volatile String component="launcher";
    private final Runnable stopped=()->{
        if(started!=0)return;
        if(store!=null)try{store.endForeground();}catch(IOException ignored){}
        foreground=false;
    };
    @Override public void onCreate(){
        super.onCreate();
        try {store=DiagnosticStore.open(this);}catch(IOException ignored){}
        registerActivityLifecycleCallbacks(this);
        final Thread.UncaughtExceptionHandler previous=Thread.getDefaultUncaughtExceptionHandler();
        Thread.setDefaultUncaughtExceptionHandler((thread,error)->{
            try{if(store!=null)store.noteJavaFatal(component);}catch(Throwable ignored){}
            finally {
                if(previous!=null)previous.uncaughtException(thread,error);
                else {android.os.Process.killProcess(android.os.Process.myPid());System.exit(10);}
            }
        });
    }
    private String area(Activity a){return a.getClass().getName().startsWith("io.opencore.rendererbench.")?"diagnostics":"launcher";}
    @Override public void onActivityStarted(Activity a) {
        timer.removeCallbacks(stopped); started++; component=area(a);
        if(!foreground){
            foreground=true;
            if(store!=null)try{store.beginForeground(component);}catch(IOException ignored){}
        }
    }
    @Override public void onActivityResumed(Activity a){component=area(a);}
    @Override public void onActivityStopped(Activity a){
        if(started>0)started--;
        // A transition/configuration change can briefly have no started Activity.
        // Debounce. Kills during such a window may leave an "unclean exit", never a known crash.
        if(started==0){timer.removeCallbacks(stopped);timer.postDelayed(stopped,400);}
    }
    @Override public void onActivityCreated(Activity a,Bundle state){}
    @Override public void onActivityPaused(Activity a){}
    @Override public void onActivitySaveInstanceState(Activity a,Bundle state){}
    @Override public void onActivityDestroyed(Activity a){}
}
