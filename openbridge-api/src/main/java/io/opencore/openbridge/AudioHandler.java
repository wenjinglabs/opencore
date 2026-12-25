package io.opencore.openbridge;

/** Handler registered by a module for the {@link Capability#AUDIO} capability. */
public interface AudioHandler {
    AudioHandle openMicrophone(AudioListener listener, int sampleRate, int channels);
}
