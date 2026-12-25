package io.opencore.openbridge;

/** Result callback for {@link OpenBridge#requestPermissions}. */
public interface PermissionCallback {
    void onResult(boolean granted);
}
