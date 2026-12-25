package io.opencore.openbridge;

/** Receives microphone PCM chunks on the audio capture thread. */
public interface AudioListener {
    void onAudioData(AudioChunk chunk);
}
