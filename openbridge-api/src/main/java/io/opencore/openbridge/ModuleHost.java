package io.opencore.openbridge;

/** Services provided by the Android openbridge host to a dynamic module. */
public interface ModuleHost {
    /** Android Context (as Object to keep openbridge-api free of Android types). */
    Object platformContext();

    /** Registers a module implementation for a capability such as Capability.CAMERA. */
    void registerHandler(String capability, Object handler);

    void unregisterHandler(String capability);

    /** Requests runtime permissions through the host Activity, if one is attached. */
    void requestPermissions(String[] permissions, PermissionResult callback);

    interface PermissionResult {
        void onResult(boolean granted);
    }
}
