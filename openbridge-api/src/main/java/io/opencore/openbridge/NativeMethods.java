package io.opencore.openbridge;

/**
 * HotSpot-side binding to the native openbridge relay. The library is loaded
 * from {@code -Dopencore.openbridge.library=...} and relays capability calls
 * to the Android-side runtime in the same process.
 */
final class NativeMethods {
    private static final String LIBRARY_PROPERTY = "opencore.openbridge.library";
    private static volatile boolean loaded;

    private NativeMethods() {}

    static void ensureLoaded() {
        if (loaded) {
            return;
        }
        synchronized (NativeMethods.class) {
            if (loaded) {
                return;
            }
            String library = System.getProperty(LIBRARY_PROPERTY);
            if (library == null || library.isEmpty()) {
                throw new BridgeException(
                        BridgeException.MODULE_MISSING,
                        LIBRARY_PROPERTY + " is not set");
            }
            System.load(library);
            loaded = true;
        }
    }

    static native boolean nativeAvailable(String capability);

    static native float[] nativeDisplayInfo();

    static native boolean nativeWantsScene();
    static native boolean nativeTakePublishRequest();
    static native boolean nativeTakeRetryRequest();
    static native void nativePublishScene(int mask, int lanPort);

    static native int[] nativeGameExchange(int[] report);

    static native int nativeOpenSensors(int[] typeOrdinals, SensorListener listener);

    static native void nativeCloseSensors(int handle);

    static native String[] nativeInputDevices();

    static native boolean nativeHasVibrator();

    static native boolean nativeVibrate(long durationMs, int amplitude);

    static native void nativeRequestPermissions(String[] permissions, PermissionCallback callback);

    static native int nativeOpenMicrophone(int sampleRate, int channels, AudioListener listener);

    static native void nativeCloseMicrophone(int handle);

    static native String[] nativeCameraInfo();

    static native void nativeTakePhoto(String cameraId, PhotoCallback callback);
}
