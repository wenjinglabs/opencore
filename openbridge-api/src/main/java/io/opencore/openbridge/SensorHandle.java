package io.opencore.openbridge;

/** Active sensor subscription; close it to stop callbacks and release resources. */
public interface SensorHandle extends AutoCloseable {
    @Override
    void close();
}
