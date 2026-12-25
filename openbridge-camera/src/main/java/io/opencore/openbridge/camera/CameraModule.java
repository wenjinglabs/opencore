package io.opencore.openbridge.camera;

import android.content.Context;

import io.opencore.openbridge.BridgeModule;
import io.opencore.openbridge.CameraHandler;
import io.opencore.openbridge.CameraInfo;
import io.opencore.openbridge.Capability;
import io.opencore.openbridge.ModuleHost;
import io.opencore.openbridge.PhotoCallback;

import java.util.List;

/** Dynamically loaded module that exposes camera enumeration and JPEG capture. */
public final class CameraModule implements BridgeModule, CameraHandler {
    private CameraHandlerImpl handler;

    @Override
    public void attach(ModuleHost host) {
        Context context = (Context) host.platformContext();
        handler = new CameraHandlerImpl(context);
        host.registerHandler(Capability.CAMERA, this);
    }

    @Override
    public void detach() {
        handler = null;
    }

    @Override
    public List<CameraInfo> cameraInfo() {
        if (handler == null) {
            throw new IllegalStateException("CameraModule is detached");
        }
        return handler.cameraInfo();
    }

    @Override
    public void takePhoto(String cameraId, PhotoCallback callback) {
        if (handler == null) {
            throw new IllegalStateException("CameraModule is detached");
        }
        handler.takePhoto(cameraId, callback);
    }
}
