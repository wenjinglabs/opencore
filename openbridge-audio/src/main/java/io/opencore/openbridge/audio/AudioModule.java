package io.opencore.openbridge.audio;

import android.content.Context;

import io.opencore.openbridge.AudioHandle;
import io.opencore.openbridge.AudioHandler;
import io.opencore.openbridge.AudioListener;
import io.opencore.openbridge.BridgeModule;
import io.opencore.openbridge.Capability;
import io.opencore.openbridge.ModuleHost;

/** Dynamically loaded module that exposes microphone capture. */
public final class AudioModule implements BridgeModule, AudioHandler {
    private AudioHandlerImpl handler;

    @Override
    public void attach(ModuleHost host) {
        Context context = (Context) host.platformContext();
        handler = new AudioHandlerImpl(context);
        host.registerHandler(Capability.AUDIO, this);
    }

    @Override
    public void detach() {
        if (handler != null) {
            handler.closeAll();
            handler = null;
        }
    }

    @Override
    public AudioHandle openMicrophone(AudioListener listener, int sampleRate, int channels) {
        if (handler == null) {
            throw new IllegalStateException("AudioModule is detached");
        }
        return handler.openMicrophone(listener, sampleRate, channels);
    }
}
