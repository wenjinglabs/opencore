package io.opencore.openbridge;

/** One PCM audio frame captured from an Android microphone. */
public final class AudioChunk {
    private final long timestampNanos;
    private final int sampleRate;
    private final int channels;
    private final byte[] pcm;

    /**
     * @param pcm signed 16-bit little-endian PCM bytes; the array is copied
     */
    public AudioChunk(long timestampNanos, int sampleRate, int channels, byte[] pcm) {
        this.timestampNanos = timestampNanos;
        this.sampleRate = sampleRate;
        this.channels = channels;
        this.pcm = pcm == null ? new byte[0] : pcm.clone();
    }

    public long getTimestampNanos() {
        return timestampNanos;
    }

    public int getSampleRate() {
        return sampleRate;
    }

    public int getChannels() {
        return channels;
    }

    public int getByteCount() {
        return pcm.length;
    }

    public byte[] copyPcm() {
        return pcm.clone();
    }
}
