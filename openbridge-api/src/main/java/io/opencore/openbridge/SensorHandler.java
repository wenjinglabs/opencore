package io.opencore.openbridge;

/** Handler registered by a module for the {@link Capability#SENSORS} capability. */
public interface SensorHandler {
    SensorHandle openSensors(SensorListener listener, SensorType... types);
}
