package io.opencore.openbridge;

import static org.junit.Assert.assertEquals;
import static org.junit.Assert.assertFalse;
import static org.junit.Assert.assertThrows;
import static org.junit.Assert.assertTrue;

import java.util.ArrayList;
import java.util.Arrays;
import java.util.List;
import org.junit.After;
import org.junit.Test;

public class OpenBridgeTest {
    @After
    public void tearDown() {
        OpenBridge.uninstall(currentProvider);
        currentProvider = null;
    }

    private BridgeProvider currentProvider;

    private static final class FakeProvider implements BridgeProvider {
        boolean sensorClosed;

        @Override
        public boolean supports(String capability) {
            return Capability.DISPLAY.equals(capability) || Capability.SENSORS.equals(capability);
        }

        @Override
        public DisplayInfo displayInfo() {
            return new DisplayInfo(1080, 2400, 420, 120.0f, Arrays.asList(60.0f, 120.0f));
        }

        @Override
        public SensorHandle openSensors(SensorListener listener, SensorType... types) {
            return new SensorHandle() {
                @Override
                public void close() {
                    sensorClosed = true;
                }
            };
        }
    }

    @Test
    public void callsFailGracefullyWithoutProvider() {
        assertFalse(OpenBridge.isAvailable(Capability.DISPLAY));
        BridgeException error = assertThrows(BridgeException.class, OpenBridge::displayInfo);
        assertEquals(BridgeException.NOT_AVAILABLE, error.getCode());
    }

    @Test
    public void delegatesToInstalledProvider() {
        FakeProvider provider = new FakeProvider();
        currentProvider = provider;
        OpenBridge.install(provider);

        assertTrue(OpenBridge.isAvailable(Capability.DISPLAY));
        DisplayInfo info = OpenBridge.displayInfo();
        assertEquals(1080, info.getWidthPx());
        assertEquals(120.0f, info.getRefreshRateHz(), 0.001f);
        assertEquals(Arrays.asList(60.0f, 120.0f), info.getSupportedRefreshRatesHz());

        final List<SensorSample> samples = new ArrayList<SensorSample>();
        SensorHandle handle = OpenBridge.openSensors(samples::add, SensorType.ACCELEROMETER);
        handle.close();
        assertTrue(provider.sensorClosed);
        assertEquals(0, samples.size());
    }

    @Test
    public void rejectsNullListenerAndUninstallsProvider() {
        FakeProvider provider = new FakeProvider();
        currentProvider = provider;
        OpenBridge.install(provider);
        assertThrows(IllegalArgumentException.class, () -> OpenBridge.openSensors(null));

        OpenBridge.uninstall(provider);
        assertFalse(OpenBridge.isAvailable(Capability.SENSORS));
    }

    @Test
    public void displayInfoDefensivelyCopiesRefreshRates() {
        List<Float> rates = new ArrayList<Float>();
        rates.add(90.0f);
        DisplayInfo info = new DisplayInfo(1, 2, 3, 90.0f, rates);
        rates.add(120.0f);
        assertEquals(1, info.getSupportedRefreshRatesHz().size());
    }

    @Test
    public void delegatesInputHapticsAndValidatesArguments() {
        final long[] vibrated = new long[2];
        BridgeProvider provider = new BridgeProvider() {
            @Override
            public boolean supports(String capability) {
                return Capability.INPUT.equals(capability);
            }

            @Override
            public List<InputDeviceInfo> inputDevices() {
                return Arrays.asList(new InputDeviceInfo(7, "Gamepad", 0x401, true));
            }

            @Override
            public boolean hasVibrator() {
                return true;
            }

            @Override
            public void vibrate(long durationMs, int amplitude) {
                vibrated[0] = durationMs;
                vibrated[1] = amplitude;
            }
        };
        currentProvider = provider;
        OpenBridge.install(provider);

        assertTrue(OpenBridge.isAvailable(Capability.INPUT));
        List<InputDeviceInfo> devices = OpenBridge.inputDevices();
        assertEquals(1, devices.size());
        assertEquals("Gamepad", devices.get(0).getName());
        assertTrue(devices.get(0).isGamepad());
        assertTrue(OpenBridge.hasVibrator());
        OpenBridge.vibrate(120L, 128);
        assertEquals(120L, vibrated[0]);
        assertEquals(128L, vibrated[1]);
        assertThrows(IllegalArgumentException.class, () -> OpenBridge.vibrate(0L, 128));
        assertThrows(IllegalArgumentException.class, () -> OpenBridge.vibrate(10L, 256));
    }

    @Test
    public void delegatesPermissionsAndMicrophone() {
        final PermissionCallback[] permissionCallback = new PermissionCallback[1];
        final AudioListener[] audioListener = new AudioListener[1];
        final boolean[] closed = new boolean[1];
        BridgeProvider provider = new BridgeProvider() {
            @Override
            public boolean supports(String capability) {
                return Capability.AUDIO.equals(capability);
            }

            @Override
            public void requestPermissions(String[] permissions, PermissionCallback callback) {
                assertEquals(1, permissions.length);
                assertEquals(Permissions.RECORD_AUDIO, permissions[0]);
                permissionCallback[0] = callback;
            }

            @Override
            public AudioHandle openMicrophone(AudioListener listener, int sampleRate, int channels) {
                assertEquals(16000, sampleRate);
                assertEquals(1, channels);
                audioListener[0] = listener;
                return new AudioHandle() {
                    @Override
                    public void close() {
                        closed[0] = true;
                    }
                };
            }
        };
        currentProvider = provider;
        OpenBridge.install(provider);

        final boolean[] granted = new boolean[1];
        OpenBridge.requestPermission(Permissions.RECORD_AUDIO, result -> granted[0] = result);
        permissionCallback[0].onResult(true);
        assertTrue(granted[0]);

        final AudioChunk[] received = new AudioChunk[1];
        AudioHandle handle = OpenBridge.openMicrophone(chunk -> received[0] = chunk, 16000, 1);
        audioListener[0].onAudioData(new AudioChunk(123L, 16000, 1, new byte[] {1, 2, 3, 4}));
        assertEquals(123L, received[0].getTimestampNanos());
        assertEquals(4, received[0].getByteCount());
        assertEquals(4, received[0].copyPcm().length);
        handle.close();
        assertTrue(closed[0]);

        assertThrows(IllegalArgumentException.class, () -> OpenBridge.openMicrophone(chunk -> {}, 4000, 1));
        assertThrows(IllegalArgumentException.class, () -> OpenBridge.openMicrophone(chunk -> {}, 44100, 3));
        assertThrows(IllegalArgumentException.class, () -> OpenBridge.requestPermissions(new String[0], result -> {}));
    }

    @Test
    public void delegatesCameraInfoAndPhotoCapture() {
        final PhotoCallback[] captured = new PhotoCallback[1];
        BridgeProvider provider = new BridgeProvider() {
            @Override
            public boolean supports(String capability) {
                return Capability.CAMERA.equals(capability);
            }

            @Override
            public List<CameraInfo> cameraInfo() {
                return Arrays.asList(new CameraInfo("0", 1, true));
            }

            @Override
            public void takePhoto(String cameraId, PhotoCallback callback) {
                assertEquals("0", cameraId);
                captured[0] = callback;
            }
        };
        currentProvider = provider;
        OpenBridge.install(provider);

        List<CameraInfo> cameras = OpenBridge.cameras();
        assertEquals(1, cameras.size());
        assertEquals("0", cameras.get(0).getId());
        assertEquals(1, cameras.get(0).getLensFacing());
        assertTrue(cameras.get(0).hasFlash());

        final byte[][] jpeg = new byte[1][];
        final String[] error = new String[1];
        OpenBridge.takePhoto("0", new PhotoCallback() {
            @Override
            public void onPhoto(byte[] bytes, int width, int height, long timestampNanos) {
                jpeg[0] = bytes;
                assertEquals(640, width);
                assertEquals(480, height);
                assertEquals(42L, timestampNanos);
            }

            @Override
            public void onError(String code, String message) {
                error[0] = code;
            }
        });
        captured[0].onPhoto(new byte[] {9, 8, 7}, 640, 480, 42L);
        assertEquals(3, jpeg[0].length);
        assertEquals(null, error[0]);

        assertThrows(IllegalArgumentException.class, () -> OpenBridge.takePhoto("", new PhotoCallback() {
            @Override
            public void onPhoto(byte[] jpeg, int width, int height, long timestampNanos) {}

            @Override
            public void onError(String code, String message) {}
        }));
        assertThrows(IllegalArgumentException.class, () -> OpenBridge.takePhoto("0", null));
    }
}
