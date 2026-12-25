package io.opencore.openbridge;

/** Receives sensor readings on the provider's callback thread. */
public interface SensorListener {
    void onSensorChanged(SensorSample sample);
}
