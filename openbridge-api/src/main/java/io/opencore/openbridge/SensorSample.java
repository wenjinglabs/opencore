package io.opencore.openbridge;

/** One sensor reading. Values are in Android SensorManager units. */
public final class SensorSample {
    private final SensorType type;
    private final long timestampNanos;
    private final float[] values;

    public SensorSample(SensorType type, long timestampNanos, float[] values) {
        this.type = type;
        this.timestampNanos = timestampNanos;
        this.values = values == null ? new float[0] : values.clone();
    }

    public SensorType getType() {
        return type;
    }

    public long getTimestampNanos() {
        return timestampNanos;
    }

    public int getValueCount() {
        return values.length;
    }

    public float getValue(int index) {
        return values[index];
    }

    public float[] copyValues() {
        return values.clone();
    }
}
