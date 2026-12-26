package io.opencore.openbridge;

import java.util.ArrayList;
import java.util.List;
import java.util.Map;
import java.util.concurrent.ConcurrentHashMap;
import java.util.concurrent.atomic.AtomicInteger;
import java.util.function.Consumer;

/**
 * Raw-type facade loaded by the system class loader. Mod class loaders (Fabric
 * Knot, Forge) can call these methods reflectively without sharing API class
 * identities or loading the native library into their own class loader.
 */
public final class SystemBridge {
    private static final Map<Integer, SensorHandle> HANDLES =
            new ConcurrentHashMap<Integer, SensorHandle>();
    private static final AtomicInteger NEXT_HANDLE = new AtomicInteger(0);
    private static final Map<Integer, AudioHandle> AUDIO_HANDLES =
            new ConcurrentHashMap<Integer, AudioHandle>();
    private static final AtomicInteger NEXT_AUDIO_HANDLE = new AtomicInteger(0);

    private SystemBridge() {}

    public static boolean isAvailable(String capability) {
        return OpenBridge.isAvailable(capability);
    }

    /** Called through the system class loader by the game adapter. */
    public static int[] gameExchange(int[] report) {
        if (report == null || report.length != GameProtocol.REPORT_SIZE
                || report[GameProtocol.ABI] != GameProtocol.VERSION) return null;
        NativeMethods.ensureLoaded();
        return NativeMethods.nativeGameExchange(report);
    }

    public static float[] displayInfo() {
        try {
            DisplayInfo info = OpenBridge.displayInfo();
            List<Float> rates = info.getSupportedRefreshRatesHz();
            float[] data = new float[5 + rates.size()];
            data[0] = info.getWidthPx();
            data[1] = info.getHeightPx();
            data[2] = info.getDensityDpi();
            data[3] = info.getRefreshRateHz();
            data[4] = rates.size();
            for (int i = 0; i < rates.size(); i++) {
                data[5 + i] = rates.get(i);
            }
            return data;
        } catch (Throwable error) {
            return null;
        }
    }

    public static int openSensors(int[] typeOrdinals, final Consumer<Object[]> callback) {
        if (callback == null) {
            return -1;
        }
        final SensorType[] allTypes = SensorType.values();
        List<SensorType> types = new ArrayList<SensorType>();
        if (typeOrdinals != null) {
            for (int ordinal : typeOrdinals) {
                if (ordinal < 0 || ordinal >= allTypes.length) {
                    return -1;
                }
                types.add(allTypes[ordinal]);
            }
        }
        final int handleId = NEXT_HANDLE.incrementAndGet();
        try {
            SensorHandle handle = OpenBridge.openSensors(
                    new SensorListener() {
                        @Override
                        public void onSensorChanged(SensorSample sample) {
                            try {
                                callback.accept(new Object[] {
                                        Integer.valueOf(sample.getType().ordinal()),
                                        Long.valueOf(sample.getTimestampNanos()),
                                        sample.copyValues(),
                                });
                            } catch (Throwable ignored) {
                                // A mod listener must never break the sensor thread.
                            }
                        }
                    },
                    types.toArray(new SensorType[0]));
            HANDLES.put(handleId, handle);
            return handleId;
        } catch (Throwable error) {
            return -1;
        }
    }

    public static void closeSensors(int handle) {
        SensorHandle active = HANDLES.remove(handle);
        if (active != null) {
            try {
                active.close();
            } catch (Throwable ignored) {
                // Best effort close.
            }
        }
    }

    public static String[] inputDevices() {
        try {
            List<InputDeviceInfo> devices = OpenBridge.inputDevices();
            String[] encoded = new String[devices.size()];
            for (int i = 0; i < devices.size(); i++) {
                InputDeviceInfo device = devices.get(i);
                encoded[i] = device.getId() + "\u001f" + device.getName()
                        + "\u001f" + device.getSources()
                        + "\u001f" + (device.isGamepad() ? "1" : "0");
            }
            return encoded;
        } catch (Throwable error) {
            return new String[0];
        }
    }

    public static boolean hasVibrator() {
        try {
            return OpenBridge.hasVibrator();
        } catch (Throwable error) {
            return false;
        }
    }

    public static boolean vibrate(long durationMs, int amplitude) {
        try {
            OpenBridge.vibrate(durationMs, amplitude);
            return true;
        } catch (Throwable error) {
            return false;
        }
    }

    public static void requestPermissions(String[] permissions, final Consumer<Boolean> callback) {
        if (callback == null) {
            return;
        }
        try {
            OpenBridge.requestPermissions(permissions, new PermissionCallback() {
                @Override
                public void onResult(boolean granted) {
                    callback.accept(Boolean.valueOf(granted));
                }
            });
        } catch (Throwable error) {
            callback.accept(Boolean.FALSE);
        }
    }

    public static int openMicrophone(
            int sampleRate, int channels, final Consumer<Object[]> callback) {
        if (callback == null) {
            return -1;
        }
        final int handleId = NEXT_AUDIO_HANDLE.incrementAndGet();
        try {
            AudioHandle handle = OpenBridge.openMicrophone(
                    new AudioListener() {
                        @Override
                        public void onAudioData(AudioChunk chunk) {
                            try {
                                callback.accept(new Object[] {
                                        Long.valueOf(chunk.getTimestampNanos()),
                                        Integer.valueOf(chunk.getSampleRate()),
                                        Integer.valueOf(chunk.getChannels()),
                                        chunk.copyPcm(),
                                });
                            } catch (Throwable ignored) {
                                // A mod listener must never break the capture thread.
                            }
                        }
                    },
                    sampleRate,
                    channels);
            AUDIO_HANDLES.put(handleId, handle);
            return handleId;
        } catch (Throwable error) {
            return -1;
        }
    }

    public static void closeMicrophone(int handle) {
        AudioHandle active = AUDIO_HANDLES.remove(handle);
        if (active != null) {
            try {
                active.close();
            } catch (Throwable ignored) {
                // Best effort close.
            }
        }
    }

    public static String[] cameraInfo() {
        try {
            List<CameraInfo> cameras = OpenBridge.cameras();
            String[] encoded = new String[cameras.size()];
            for (int i = 0; i < cameras.size(); i++) {
                CameraInfo camera = cameras.get(i);
                encoded[i] = camera.getId() + "\u001f" + camera.getLensFacing()
                        + "\u001f" + (camera.hasFlash() ? "1" : "0");
            }
            return encoded;
        } catch (Throwable error) {
            return new String[0];
        }
    }

    public static void takePhoto(String cameraId, final Consumer<Object[]> callback) {
        if (callback == null) {
            return;
        }
        try {
            OpenBridge.takePhoto(cameraId, new PhotoCallback() {
                @Override
                public void onPhoto(byte[] jpeg, int width, int height, long timestampNanos) {
                    callback.accept(new Object[] {
                            Boolean.TRUE,
                            jpeg,
                            Integer.valueOf(width),
                            Integer.valueOf(height),
                            Long.valueOf(timestampNanos),
                            null,
                    });
                }

                @Override
                public void onError(String code, String message) {
                    callback.accept(new Object[] {
                            Boolean.FALSE,
                            null,
                            Integer.valueOf(0),
                            Integer.valueOf(0),
                            Long.valueOf(0L),
                            String.valueOf(code) + "|" + String.valueOf(message),
                    });
                }
            });
        } catch (Throwable error) {
            callback.accept(new Object[] {
                    Boolean.FALSE,
                    null,
                    Integer.valueOf(0),
                    Integer.valueOf(0),
                    Long.valueOf(0L),
                    BridgeException.NOT_AVAILABLE + "|" + String.valueOf(error.getMessage()),
            });
        }
    }
}
