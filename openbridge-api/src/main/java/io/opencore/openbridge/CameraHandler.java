package io.opencore.openbridge;

import java.util.List;

/** Handler registered by a module for the {@link Capability#CAMERA} capability. */
public interface CameraHandler {
    List<CameraInfo> cameraInfo();

    void takePhoto(String cameraId, PhotoCallback callback);
}
