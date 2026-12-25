package io.opencore.openbridge.input;

import android.content.Context;

import io.opencore.openbridge.BridgeModule;
import io.opencore.openbridge.Capability;
import io.opencore.openbridge.ModuleHost;

/** Dynamically loaded module that exposes Android input devices and haptics. */
public final class InputModule implements BridgeModule {
    private InputHandlerImpl handler;

    @Override
    public void attach(ModuleHost host) {
        Context context = (Context) host.platformContext();
        handler = new InputHandlerImpl(context);
        host.registerHandler(Capability.INPUT, handler);
    }

    @Override
    public void detach() {
        handler = null;
    }
}
