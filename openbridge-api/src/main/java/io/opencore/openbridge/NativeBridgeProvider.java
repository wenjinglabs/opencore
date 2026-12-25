package io.opencore.openbridge;

import java.util.ArrayList;
import java.util.List;
import java.util.concurrent.atomic.AtomicBoolean;

/** Bridge provider installed in the game JVM by {@link OpenBridgeAgent}. */
final class NativeBridgeProvider implements BridgeProvider {
    @Override
    public boolean supports(String capability) {
        if (!Capability.DISPLAY.equals(capability)
                && !Capability.SENSORS.equals(capability)
                && !Capability.INPUT.equals(capability)
                && !Capability.AUDIO.equals(capability)
                && !Capability.CAMERA.equals(capability)) {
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

    @Override
    public java.util.List<InputDeviceInfo> inputDevices() {
        NativeMethods.ensureLoaded();
        String[] encoded = NativeMethods.nativeInputDevices();
        java.util.List<InputDeviceInfo> devices = new java.util.ArrayList<InputDeviceInfo>();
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
                // Skip malformed entries from a hostile/broken relay.
            }
        }
        return devices;
    }

    @Override
    public boolean hasVibrator() {
        NativeMethods.ensureLoaded();
        return NativeMethods.nativeHasVibrator();
    }

    @Override
    public void vibrate(long durationMs, int amplitude) {
        NativeMethods.ensureLoaded();
        if (!NativeMethods.nativeVibrate(durationMs, amplitude)) {
            throw new BridgeException(
                    BridgeException.DEVICE_UNSUPPORTED,
                    "vibration is not available");
        }
    }

    @Override
    public void requestPermissions(String[] permissions, PermissionCallback callback) {
        NativeMethods.ensureLoaded();
        NativeMethods.nativeRequestPermissions(permissions, callback);
    }

    @Override
    public AudioHandle openMicrophone(AudioListener listener, int sampleRate, int channels) {
        NativeMethods.ensureLoaded();
        final int handle = NativeMethods.nativeOpenMicrophone(sampleRate, channels, listener);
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
                    NativeMethods.nativeCloseMicrophone(handle);
                }
            }
        };
    }

    @Override
    public java.util.List<CameraInfo> cameraInfo() {
        NativeMethods.ensureLoaded();
        String[] encoded = NativeMethods.nativeCameraInfo();
        java.util.List<CameraInfo> cameras = new java.util.ArrayList<CameraInfo>();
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
    public void takePhoto(String cameraId, PhotoCallback callback) {
        NativeMethods.ensureLoaded();
        NativeMethods.nativeTakePhoto(cameraId, callback);
    }
}
