package io.opencore.openbridge;

/** Active microphone capture; close it to stop capture and release the recorder. */
public interface AudioHandle extends AutoCloseable {
    @Override
    void close();
}
