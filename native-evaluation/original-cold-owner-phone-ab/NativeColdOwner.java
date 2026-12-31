package io.opencore.coldownerbench;

import java.nio.charset.StandardCharsets;
import java.util.Objects;

/** Isolated one-shot native benchmark. No auto-start, persistence or network.
 * Must run only in the dedicated benchmark scope, not concurrent gameplay.
 */
public final class NativeColdOwner {
    public enum Profile { QUICK(1), FULL(2); final int code; Profile(int c){code=c;} }
    private static volatile boolean loaded;
    private static synchronized void ensureLoaded() {
        if(!loaded){System.loadLibrary("coldowner_ab");loaded=true;}
    }
    private static native byte[] nativeRun(int profile);
    private NativeColdOwner(){}
    /** Caller owns execution worker. Native fails closed if another run active. */
    public static String runExplicit(Profile profile){
        Objects.requireNonNull(profile);
        ensureLoaded();
        byte[] data=nativeRun(profile.code);
        if(data==null||data.length==0||data.length>65536)
            throw new IllegalStateException("no complete cold owner report");
        // Native output is fixed ASCII JSON, no caller-supplied strings.
        for(byte x:data) if(x<0) throw new IllegalStateException("invalid native report encoding");
        return new String(data,StandardCharsets.US_ASCII);
    }
}
