package io.opencore.openbridge;

/** Host installed provider used by mods through {@link OpenBridge}. */
public interface BridgeProvider {
    boolean supports(String capability);

    default DisplayInfo displayInfo() {
        throw new BridgeException(
                BridgeException.NOT_AVAILABLE,
                "display capability is not available");
    }

    default SensorHandle openSensors(SensorListener listener, SensorType... types) {
        throw new BridgeException(
                BridgeException.NOT_AVAILABLE,
                "sensor capability is not available");
    }

    default java.util.List<InputDeviceInfo> inputDevices() {
        throw new BridgeException(
                BridgeException.NOT_AVAILABLE,
                "input capability is not available");
    }

    default boolean hasVibrator() {
        throw new BridgeException(
                BridgeException.NOT_AVAILABLE,
                "input capability is not available");
    }

    default void vibrate(long durationMs, int amplitude) {
        throw new BridgeException(
                BridgeException.NOT_AVAILABLE,
                "input capability is not available");
    }

    default void requestPermissions(String[] permissions, PermissionCallback callback) {
        throw new BridgeException(
                BridgeException.NOT_AVAILABLE,
                "permission broker is not available");
    }

    default AudioHandle openMicrophone(AudioListener listener, int sampleRate, int channels) {
        throw new BridgeException(
                BridgeException.NOT_AVAILABLE,
                "audio capability is not available");
    }

    default java.util.List<CameraInfo> cameraInfo() {
        throw new BridgeException(
                BridgeException.NOT_AVAILABLE,
                "camera capability is not available");
    }

    default void takePhoto(String cameraId, PhotoCallback callback) {
        throw new BridgeException(
                BridgeException.NOT_AVAILABLE,
                "camera capability is not available");
    }
}
