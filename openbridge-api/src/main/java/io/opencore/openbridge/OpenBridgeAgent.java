package io.opencore.openbridge;

/**
 * Java agent entry point. Hosts pass
 * {@code -javaagent:<openbridge-api.jar> -Dopencore.openbridge.library=<libopenbridge.so>}
 * so Minecraft mods can use the openbridge API without adding a loader-specific
 * bootstrap mod.
 */
public final class OpenBridgeAgent {
    private OpenBridgeAgent() {}

    public static void premain(String agentArgs) {
        try {
            NativeMethods.ensureLoaded();
            OpenBridge.install(new NativeBridgeProvider());
        } catch (Throwable error) {
            System.err.println("[openbridge] game bridge unavailable: " + error);
        }
    }
}
