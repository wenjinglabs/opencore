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
}
