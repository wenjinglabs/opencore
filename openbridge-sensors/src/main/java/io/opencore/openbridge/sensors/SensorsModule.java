package io.opencore.openbridge.sensors;

import android.content.Context;

import io.opencore.openbridge.BridgeModule;
import io.opencore.openbridge.Capability;
import io.opencore.openbridge.ModuleHost;

/** Dynamically loaded module that exposes display metadata and Android sensors. */
public final class SensorsModule implements BridgeModule {
    private DeviceHandler handler;

    @Override
    public void attach(ModuleHost host) {
        Context context = (Context) host.platformContext();
        handler = new DeviceHandler(context);
        host.registerHandler(Capability.DISPLAY, handler);
        host.registerHandler(Capability.SENSORS, handler);
    }

    @Override
    public void detach() {
        if (handler != null) {
            handler.closeAll();
            handler = null;
        }
    }
}
