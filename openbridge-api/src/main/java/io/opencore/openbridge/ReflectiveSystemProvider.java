package io.opencore.openbridge;

import java.lang.reflect.Method;
import java.util.ArrayList;
import java.util.List;
import java.util.concurrent.atomic.AtomicBoolean;
import java.util.function.Consumer;

/**
 * Mod-class-loader view of the system class loader's {@link SystemBridge}.
 * All exchanged types are JDK bootstrap types, so Fabric/Forge loader
 * isolation never breaks the relay.
 */
final class ReflectiveSystemProvider implements BridgeProvider {
    private final Method available;
    private final Method displayInfo;
    private final Method openSensors;
    private final Method closeSensors;

    private ReflectiveSystemProvider(
            Method available,
            Method displayInfo,
            Method openSensors,
            Method closeSensors) {
        this.available = available;
        this.displayInfo = displayInfo;
        this.openSensors = openSensors;
        this.closeSensors = closeSensors;
    }

    static ReflectiveSystemProvider tryCreate() {
        try {
            Class<?> bridge = Class.forName(
                    "io.opencore.openbridge.SystemBridge",
                    true,
                    ClassLoader.getSystemClassLoader());
            return new ReflectiveSystemProvider(
                    bridge.getMethod("isAvailable", String.class),
                    bridge.getMethod("displayInfo"),
                    bridge.getMethod("openSensors", int[].class, Consumer.class),
                    bridge.getMethod("closeSensors", int.class));
        } catch (Throwable error) {
            return null;
        }
    }

    @Override
    public boolean supports(String capability) {
        try {
            Object result = available.invoke(null, capability);
            return Boolean.TRUE.equals(result);
        } catch (Throwable error) {
            return false;
        }
    }

    @Override
    public DisplayInfo displayInfo() {
        float[] data;
        try {
            data = (float[]) displayInfo.invoke(null);
        } catch (Throwable error) {
            throw new BridgeException(
                    BridgeException.NOT_AVAILABLE,
                    "display capability is not available",
                    error);
        }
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
    public SensorHandle openSensors(final SensorListener listener, SensorType... types) {
        if (listener == null) {
            throw new IllegalArgumentException("listener must not be null");
        }
        SensorType[] requested = types == null ? new SensorType[0] : types;
        final SensorType[] allTypes = SensorType.values();
        int[] ordinals = new int[requested.length];
        for (int i = 0; i < requested.length; i++) {
            if (requested[i] == null) {
                throw new IllegalArgumentException("sensor type must not be null");
            }
            ordinals[i] = requested[i].ordinal();
        }
        final int handle;
        try {
            Object result = openSensors.invoke(
                    null,
                    ordinals,
                    new Consumer<Object[]>() {
                        @Override
                        public void accept(Object[] event) {
                            try {
                                int ordinal = ((Integer) event[0]).intValue();
                                long timestamp = ((Long) event[1]).longValue();
                                float[] values = (float[]) event[2];
                                if (ordinal < 0 || ordinal >= allTypes.length) {
                                    return;
                                }
                                listener.onSensorChanged(new SensorSample(
                                        allTypes[ordinal],
                                        timestamp,
                                        values));
                            } catch (Throwable ignored) {
                                // Listener failures must not cross into the bridge.
                            }
                        }
                    });
            handle = ((Integer) result).intValue();
        } catch (Throwable error) {
            throw new BridgeException(
                    BridgeException.NOT_AVAILABLE,
                    "sensor capability is not available",
                    error);
        }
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
                    try {
                        ReflectiveSystemProvider.this.closeSensors.invoke(null, handle);
                    } catch (Throwable ignored) {
                        // Best effort close.
                    }
                }
            }
        };
    }
}
