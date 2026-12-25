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
    private final Method inputDevices;
    private final Method hasVibrator;
    private final Method vibrate;
    private final Method requestPermissionsBridge;
    private final Method openMicrophone;
    private final Method closeMicrophone;
    private final Method cameraInfo;
    private final Method takePhoto;

    private ReflectiveSystemProvider(
            Method available,
            Method displayInfo,
            Method openSensors,
            Method closeSensors,
            Method inputDevices,
            Method hasVibrator,
            Method vibrate,
            Method requestPermissionsBridge,
            Method openMicrophone,
            Method closeMicrophone,
            Method cameraInfo,
            Method takePhoto) {
        this.available = available;
        this.displayInfo = displayInfo;
        this.openSensors = openSensors;
        this.closeSensors = closeSensors;
        this.inputDevices = inputDevices;
        this.hasVibrator = hasVibrator;
        this.vibrate = vibrate;
        this.requestPermissionsBridge = requestPermissionsBridge;
        this.openMicrophone = openMicrophone;
        this.closeMicrophone = closeMicrophone;
        this.cameraInfo = cameraInfo;
        this.takePhoto = takePhoto;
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
                    bridge.getMethod("closeSensors", int.class),
                    bridge.getMethod("inputDevices"),
                    bridge.getMethod("hasVibrator"),
                    bridge.getMethod("vibrate", long.class, int.class),
                    bridge.getMethod("requestPermissions", String[].class, Consumer.class),
                    bridge.getMethod("openMicrophone", int.class, int.class, Consumer.class),
                    bridge.getMethod("closeMicrophone", int.class),
                    bridge.getMethod("cameraInfo"),
                    bridge.getMethod("takePhoto", String.class, Consumer.class));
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

    @Override
    public List<InputDeviceInfo> inputDevices() {
        String[] encoded;
        try {
            encoded = (String[]) inputDevices.invoke(null);
        } catch (Throwable error) {
            throw new BridgeException(
                    BridgeException.NOT_AVAILABLE,
                    "input capability is not available",
                    error);
        }
        List<InputDeviceInfo> devices = new ArrayList<InputDeviceInfo>();
        if (encoded == null) {
            return devices;
        }
        for (String line : encoded) {
            if (line == null) {
                continue;
            }
            String[] parts = line.split(String.valueOf((char) 0x1f), -1);
            if (parts.length < 4) {
                continue;
            }
            try {
                devices.add(new InputDeviceInfo(
                        Integer.parseInt(parts[0]),
                        parts[1],
                        Integer.parseInt(parts[2]),
                        "1".equals(parts[3])));
            } catch (NumberFormatException ignored) {
                // Skip malformed entries.
            }
        }
        return devices;
    }

    @Override
    public boolean hasVibrator() {
        try {
            Object result = hasVibrator.invoke(null);
            return Boolean.TRUE.equals(result);
        } catch (Throwable error) {
            return false;
        }
    }

    @Override
    public void vibrate(long durationMs, int amplitude) {
        boolean ok;
        try {
            ok = Boolean.TRUE.equals(vibrate.invoke(null, Long.valueOf(durationMs), Integer.valueOf(amplitude)));
        } catch (Throwable error) {
            throw new BridgeException(
                    BridgeException.DEVICE_UNSUPPORTED,
                    "vibration is not available",
                    error);
        }
        if (!ok) {
            throw new BridgeException(
                    BridgeException.DEVICE_UNSUPPORTED,
                    "vibration is not available");
        }
    }

    @Override
    public void requestPermissions(String[] permissions, final PermissionCallback callback) {
        if (callback == null) {
            return;
        }
        try {
            requestPermissionsBridge.invoke(
                    null,
                    permissions,
                    new Consumer<Boolean>() {
                        @Override
                        public void accept(Boolean granted) {
                            try {
                                callback.onResult(Boolean.TRUE.equals(granted));
                            } catch (Throwable ignored) {
                                // Listener failures stay on the mod side.
                            }
                        }
                    });
        } catch (Throwable error) {
            callback.onResult(false);
        }
    }

    @Override
    public AudioHandle openMicrophone(
            final AudioListener listener, int sampleRate, int channels) {
        if (listener == null) {
            throw new IllegalArgumentException("listener must not be null");
        }
        final int handle;
        try {
            Object result = openMicrophone.invoke(
                    null,
                    Integer.valueOf(sampleRate),
                    Integer.valueOf(channels),
                    new Consumer<Object[]>() {
                        @Override
                        public void accept(Object[] frame) {
                            try {
                                AudioChunk chunk = new AudioChunk(
                                        ((Long) frame[0]).longValue(),
                                        ((Integer) frame[1]).intValue(),
                                        ((Integer) frame[2]).intValue(),
                                        (byte[]) frame[3]);
                                listener.onAudioData(chunk);
                            } catch (Throwable ignored) {
                                // Listener failures must not cross into the bridge.
                            }
                        }
                    });
            handle = ((Integer) result).intValue();
        } catch (Throwable error) {
            throw new BridgeException(
                    BridgeException.NOT_AVAILABLE,
                    "microphone capture is not available",
                    error);
        }
        if (handle < 0) {
            throw new BridgeException(
                    BridgeException.NOT_AVAILABLE,
                    "microphone capture is not available");
        }
        final AtomicBoolean closed = new AtomicBoolean(false);
        return new AudioHandle() {
            @Override
            public void close() {
                if (closed.compareAndSet(false, true)) {
                    try {
                        ReflectiveSystemProvider.this.closeMicrophone.invoke(null, handle);
                    } catch (Throwable ignored) {
                        // Best effort close.
                    }
                }
            }
        };
    }

    @Override
    public List<CameraInfo> cameraInfo() {
        String[] encoded;
        try {
            encoded = (String[]) cameraInfo.invoke(null);
        } catch (Throwable error) {
            throw new BridgeException(
                    BridgeException.NOT_AVAILABLE,
                    "camera capability is not available",
                    error);
        }
        List<CameraInfo> cameras = new ArrayList<CameraInfo>();
        if (encoded == null) {
            return cameras;
        }
        for (String line : encoded) {
            if (line == null) {
                continue;
            }
            String[] parts = line.split(String.valueOf((char) 0x1f), -1);
            if (parts.length < 3) {
                continue;
            }
            try {
                cameras.add(new CameraInfo(
                        parts[0],
                        Integer.parseInt(parts[1]),
                        "1".equals(parts[2])));
            } catch (NumberFormatException ignored) {
                // Skip malformed entries.
            }
        }
        return cameras;
    }

    @Override
    public void takePhoto(String cameraId, final PhotoCallback callback) {
        if (callback == null) {
            return;
        }
        try {
            takePhoto.invoke(
                    null,
                    cameraId,
                    new Consumer<Object[]>() {
                        @Override
                        public void accept(Object[] result) {
                            try {
                                boolean success = Boolean.TRUE.equals(result[0]);
                                if (success) {
                                    callback.onPhoto(
                                            (byte[]) result[1],
                                            ((Integer) result[2]).intValue(),
                                            ((Integer) result[3]).intValue(),
                                            ((Long) result[4]).longValue());
                                } else {
                                    String error = String.valueOf(result[5]);
                                    int split = error.indexOf('|');
                                    String code = split < 0
                                            ? BridgeException.NOT_AVAILABLE
                                            : error.substring(0, split);
                                    String message = split < 0
                                            ? error
                                            : error.substring(split + 1);
                                    callback.onError(code, message);
                                }
                            } catch (Throwable ignored) {
                                // Listener failures stay on the mod side.
                            }
                        }
                    });
        } catch (Throwable error) {
            callback.onError(
                    BridgeException.NOT_AVAILABLE,
                    String.valueOf(error.getMessage()));
        }
    }
}
