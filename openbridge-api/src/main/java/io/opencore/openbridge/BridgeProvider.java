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
}
