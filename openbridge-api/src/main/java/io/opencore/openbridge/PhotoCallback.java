package io.opencore.openbridge;

/** Result callback for {@link OpenBridge#takePhoto}. */
public interface PhotoCallback {
    /** @param jpeg JPEG bytes of the captured still image */
    void onPhoto(byte[] jpeg, int width, int height, long timestampNanos);

    /** @param code one of the {@link BridgeException} error codes */
    void onError(String code, String message);
}
