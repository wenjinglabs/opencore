package io.opencore.openbridge;

import java.util.List;

/** Handler registered by a module for the {@link Capability#INPUT} capability. */
public interface InputHandler {
    List<InputDeviceInfo> inputDevices();

    boolean hasVibrator();

    void vibrate(long durationMs, int amplitude);
}
