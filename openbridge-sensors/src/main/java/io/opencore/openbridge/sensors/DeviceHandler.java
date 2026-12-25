package io.opencore.openbridge.sensors;

import android.content.Context;
import android.hardware.Sensor;
import android.hardware.SensorEvent;
import android.hardware.SensorEventListener;
import android.hardware.SensorManager;
import android.hardware.display.DisplayManager;
import android.os.Handler;
import android.os.HandlerThread;
import android.view.Display;

import io.opencore.openbridge.BridgeException;
import io.opencore.openbridge.DisplayHandler;
import io.opencore.openbridge.DisplayInfo;
import io.opencore.openbridge.SensorHandle;
import io.opencore.openbridge.SensorHandler;
import io.opencore.openbridge.SensorListener;
import io.opencore.openbridge.SensorSample;
import io.opencore.openbridge.SensorType;

import java.util.ArrayList;
import java.util.HashMap;
import java.util.LinkedHashSet;
import java.util.List;
import java.util.Map;
import java.util.Set;

/** Dynamic module handler for display metadata and device sensors. */
final class DeviceHandler implements DisplayHandler, SensorHandler {
    private final Context context;
    private final Object lock = new Object();
    private final Set<SensorSubscription> active = new LinkedHashSet<SensorSubscription>();

    DeviceHandler(Context context) {
        this.context = context;
    }

    @Override
    public DisplayInfo displayInfo() {
        DisplayManager manager =
                (DisplayManager) context.getSystemService(Context.DISPLAY_SERVICE);
        Display display = manager == null ? null : manager.getDisplay(Display.DEFAULT_DISPLAY);
        int width = context.getResources().getDisplayMetrics().widthPixels;
        int height = context.getResources().getDisplayMetrics().heightPixels;
        int densityDpi = context.getResources().getDisplayMetrics().densityDpi;
        float refreshRate = 60.0f;
        List<Float> rates = new ArrayList<Float>();
        if (display != null) {
            Display.Mode mode = display.getMode();
            if (mode != null) {
                width = mode.getPhysicalWidth();
                height = mode.getPhysicalHeight();
                refreshRate = mode.getRefreshRate();
            }
            for (Display.Mode supported : display.getSupportedModes()) {
                float rate = supported.getRefreshRate();
                if (!containsRate(rates, rate)) {
                    rates.add(rate);
                }
            }
        }
        if (rates.isEmpty()) {
            rates.add(refreshRate);
        }
        return new DisplayInfo(width, height, densityDpi, refreshRate, rates);
    }

    private static boolean containsRate(List<Float> rates, float candidate) {
        for (float rate : rates) {
            if (Math.abs(rate - candidate) < 0.01f) {
                return true;
            }
        }
        return false;
    }

    @Override
    public SensorHandle openSensors(SensorListener listener, SensorType... types) {
        if (listener == null) {
            throw new IllegalArgumentException("listener must not be null");
        }
        final SensorManager manager =
                (SensorManager) context.getSystemService(Context.SENSOR_SERVICE);
        if (manager == null) {
            throw new BridgeException(
                    BridgeException.DEVICE_UNSUPPORTED, "SensorManager is unavailable");
        }
        List<SensorType> requested = new ArrayList<SensorType>();
        if (types == null || types.length == 0) {
            for (SensorType type : SensorType.values()) {
                requested.add(type);
            }
        } else {
            for (SensorType type : types) {
                if (type != null && !requested.contains(type)) {
                    requested.add(type);
                }
            }
        }
        final Map<Integer, SensorType> byAndroidType = new HashMap<Integer, SensorType>();
        List<Sensor> sensors = new ArrayList<Sensor>();
        for (SensorType type : requested) {
            int androidType = androidType(type);
            if (androidType < 0) {
                continue;
            }
            Sensor sensor = manager.getDefaultSensor(androidType);
            if (sensor != null) {
                sensors.add(sensor);
                byAndroidType.put(androidType, type);
            }
        }
        if (sensors.isEmpty()) {
            throw new BridgeException(
                    BridgeException.DEVICE_UNSUPPORTED,
                    "no requested sensors are available on this device");
        }
        final SensorSubscription subscription =
                new SensorSubscription(manager, listener, byAndroidType);
        for (Sensor sensor : sensors) {
            subscription.register(sensor);
        }
        if (subscription.registeredCount() == 0) {
            subscription.close();
            throw new BridgeException(
                    BridgeException.DEVICE_UNSUPPORTED,
                    "could not register any requested sensor");
        }
        synchronized (lock) {
            active.add(subscription);
        }
        return new SensorHandle() {
            @Override
            public void close() {
                synchronized (lock) {
                    active.remove(subscription);
                }
                subscription.close();
            }
        };
    }

    void closeAll() {
        List<SensorSubscription> copy;
        synchronized (lock) {
            copy = new ArrayList<SensorSubscription>(active);
            active.clear();
        }
        for (SensorSubscription subscription : copy) {
            subscription.close();
        }
    }

    private static int androidType(SensorType type) {
        switch (type) {
            case ACCELEROMETER:
                return Sensor.TYPE_ACCELEROMETER;
            case GYROSCOPE:
                return Sensor.TYPE_GYROSCOPE;
            case MAGNETIC_FIELD:
                return Sensor.TYPE_MAGNETIC_FIELD;
            case ROTATION_VECTOR:
                return Sensor.TYPE_ROTATION_VECTOR;
            case GRAVITY:
                return Sensor.TYPE_GRAVITY;
            case LINEAR_ACCELERATION:
                return Sensor.TYPE_LINEAR_ACCELERATION;
            case LIGHT:
                return Sensor.TYPE_LIGHT;
            case PROXIMITY:
                return Sensor.TYPE_PROXIMITY;
            case PRESSURE:
                return Sensor.TYPE_PRESSURE;
            default:
                return -1;
        }
    }

    private static final class SensorSubscription implements SensorEventListener {
        private final SensorManager manager;
        private final SensorListener listener;
        private final Map<Integer, SensorType> byAndroidType;
        private final HandlerThread thread;
        private final Handler handler;
        private int registered;
        private volatile boolean closed;

        SensorSubscription(
                SensorManager manager,
                SensorListener listener,
                Map<Integer, SensorType> byAndroidType) {
            this.manager = manager;
            this.listener = listener;
            this.byAndroidType = byAndroidType;
            this.thread = new HandlerThread("openbridge-sensors");
            this.thread.start();
            this.handler = new Handler(thread.getLooper());
        }

        void register(Sensor sensor) {
            if (closed) {
                return;
            }
            if (manager.registerListener(this, sensor, SensorManager.SENSOR_DELAY_GAME, handler)) {
                registered++;
            }
        }

        int registeredCount() {
            return registered;
        }

        @Override
        public void onSensorChanged(SensorEvent event) {
            if (closed) {
                return;
            }
            SensorType type = byAndroidType.get(event.sensor.getType());
            if (type == null) {
                return;
            }
            try {
                listener.onSensorChanged(
                        new SensorSample(type, event.timestamp, event.values.clone()));
            } catch (Throwable ignored) {
                // A mod callback must never kill the sensor thread.
            }
        }

        @Override
        public void onAccuracyChanged(Sensor sensor, int accuracy) {}

        void close() {
            if (closed) {
                return;
            }
            closed = true;
            manager.unregisterListener(this);
            thread.quitSafely();
            registered = 0;
        }
    }
}
