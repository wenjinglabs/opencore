# opencore consumer ProGuard/R8 rules (shipped inside the AAR).

# JNI bridge surface (native symbols bind to these class/method names).
-keep class io.opencore.core.Native { *; }
-keep class io.opencore.core.GamepadInput { *; }
-keep interface io.opencore.core.FileProgress { *; }
-keepclassmembers class * implements io.opencore.core.FileProgress {
    public boolean update(long, long, int);
}

# TTS shim callback invoked from libflite.so / libfliteWrapper.so via JNI.
-keep class io.opencore.core.FliteTts {
    *;
}
-keepclassmembers class io.opencore.core.FliteTts {
    public static void onNativeSpeak(java.lang.String);
}
