package io.opencore.openbridge;

import java.util.ArrayList;
import java.util.List;
import java.util.concurrent.atomic.AtomicBoolean;

/** Bridge provider installed in the game JVM by {@link OpenBridgeAgent}. */
final class NativeBridgeProvider implements BridgeProvider {
    @Override
    public boolean supports(String capability) {
        if (!Capability.DISPLAY.equals(capability) && !Capability.SENSORS.equals(capability)) {
            return false;
        }
        try {
            NativeMethods.ensureLoaded();
            return NativeMethods.nativeAvailable(capability);
        } catch (Throwable error) {
            return false;
        }
    }

    @Override
    public DisplayInfo displayInfo() {
        NativeMethods.ensureLoaded();
        float[] data = NativeMethods.nativeDisplayInfo();
        if (data == null || data.length < 5) {
            throw new BridgeException(
                    BridgeException.NOT_AVAILABLE,
                    "display capability is not available");
        }
        int count = Math.max(0, Math.min((int) data[4], data.length - 5));
        List<Float> rates = new ArrayList<Float>(count);
        for (int i = 0; i < count; i++) {
            rates.add(data[5 + i]);
        }
        return new DisplayInfo(
                (int) data[0],
                (int) data[1],
                (int) data[2],
                data[3],
                rates);
    }

    @Override
    public SensorHandle openSensors(SensorListener listener, SensorType... types) {
        if (listener == null) {
            throw new IllegalArgumentException("listener must not be null");
        }
        NativeMethods.ensureLoaded();
        SensorType[] requested = types == null ? new SensorType[0] : types;
        int[] ordinals = new int[requested.length];
        for (int i = 0; i < requested.length; i++) {
            SensorType type = requested[i];
            if (type == null) {
                throw new IllegalArgumentException("sensor type must not be null");
            }
            ordinals[i] = type.ordinal();
        }
        final int handle = NativeMethods.nativeOpenSensors(ordinals, listener);
        if (handle < 0) {
            throw new BridgeException(
                    BridgeException.NOT_AVAILABLE,
                    "sensor capability is not available");
        }
        final AtomicBoolean closed = new AtomicBoolean(false);
        return new SensorHandle() {
            @Override
            public void close() {
                if (closed.compareAndSet(false, true)) {
                    NativeMethods.nativeCloseSensors(handle);
                }
            }
        };
    }
}
