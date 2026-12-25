package io.opencore.openbridge.camera;

import android.Manifest;
import android.content.Context;
import android.content.pm.PackageManager;
import android.graphics.ImageFormat;
import android.hardware.camera2.CameraAccessException;
import android.hardware.camera2.CameraCaptureSession;
import android.hardware.camera2.CameraCharacteristics;
import android.hardware.camera2.CameraDevice;
import android.hardware.camera2.CameraManager;
import android.hardware.camera2.CaptureRequest;
import android.hardware.camera2.params.StreamConfigurationMap;
import android.media.Image;
import android.media.ImageReader;
import android.os.Handler;
import android.os.HandlerThread;
import android.util.Size;
import android.view.Surface;

import io.opencore.openbridge.BridgeException;
import io.opencore.openbridge.CameraHandler;
import io.opencore.openbridge.CameraInfo;
import io.opencore.openbridge.PhotoCallback;

import java.nio.ByteBuffer;
import java.util.ArrayList;
import java.util.Collections;
import java.util.List;
import java.util.concurrent.atomic.AtomicBoolean;

/** Dynamic module handler for camera enumeration and still JPEG capture. */
final class CameraHandlerImpl implements CameraHandler {
    private final Context context;

    CameraHandlerImpl(Context context) {
        this.context = context;
    }

    @Override
    public List<CameraInfo> cameraInfo() {
        List<CameraInfo> result = new ArrayList<CameraInfo>();
        CameraManager manager = (CameraManager) context.getSystemService(Context.CAMERA_SERVICE);
        if (manager == null) {
            return result;
        }
        try {
            for (String id : manager.getCameraIdList()) {
                CameraCharacteristics characteristics = manager.getCameraCharacteristics(id);
                Integer facing = characteristics.get(CameraCharacteristics.LENS_FACING);
                Boolean flash = characteristics.get(CameraCharacteristics.FLASH_INFO_AVAILABLE);
                result.add(new CameraInfo(
                        id,
                        facing == null ? -1 : facing.intValue(),
                        Boolean.TRUE.equals(flash)));
            }
        } catch (CameraAccessException | RuntimeException ignored) {
            // Return whatever was readable.
        }
        return result;
    }

    @Override
    public void takePhoto(String cameraId, PhotoCallback callback) {
        if (callback == null) {
            return;
        }
        if (cameraId == null || cameraId.isEmpty()) {
            callback.onError(BridgeException.DEVICE_UNSUPPORTED, "empty camera id");
            return;
        }
        if (context.checkSelfPermission(Manifest.permission.CAMERA)
                != PackageManager.PERMISSION_GRANTED) {
            callback.onError(
                    BridgeException.PERMISSION_DENIED,
                    "CAMERA permission is required");
            return;
        }
        CameraManager manager = (CameraManager) context.getSystemService(Context.CAMERA_SERVICE);
        if (manager == null) {
            callback.onError(
                    BridgeException.DEVICE_UNSUPPORTED,
                    "CameraManager is unavailable");
            return;
        }
        new PhotoSession(manager, cameraId, callback).start();
    }
}

final class PhotoSession extends CameraDevice.StateCallback {
    private static final long TIMEOUT_MS = 15000L;

    private final CameraManager manager;
    private final String cameraId;
    private final PhotoCallback callback;
    private final HandlerThread thread;
    private final Handler handler;
    private final AtomicBoolean finished = new AtomicBoolean(false);
    private final Runnable timeout = new Runnable() {
        @Override
        public void run() {
            fail(BridgeException.CAPTURE_FAILED, "camera capture timed out");
        }
    };
    private final CameraCaptureSession.StateCallback sessionCallback =
            new CameraCaptureSession.StateCallback() {
                @Override
                public void onConfigured(CameraCaptureSession captureSession) {
                    handleConfigured(captureSession);
                }

                @Override
                public void onConfigureFailed(CameraCaptureSession captureSession) {
                    captureSession.close();
                    fail(
                            BridgeException.CAPTURE_FAILED,
                            "camera capture session configuration failed");
                }
            };
    private final ImageReader.OnImageAvailableListener imageListener =
            new ImageReader.OnImageAvailableListener() {
                @Override
                public void onImageAvailable(ImageReader imageReader) {
                    handleImageAvailable(imageReader);
                }
            };

    private CameraDevice device;
    private CameraCaptureSession session;
    private ImageReader reader;
    private int width;
    private int height;

    PhotoSession(CameraManager manager, String cameraId, PhotoCallback callback) {
        this.manager = manager;
        this.cameraId = cameraId;
        this.callback = callback;
        this.thread = new HandlerThread("openbridge-camera");
        this.thread.start();
        this.handler = new Handler(thread.getLooper());
    }

    void start() {
        handler.postDelayed(timeout, TIMEOUT_MS);
        try {
            manager.openCamera(cameraId, this, handler);
        } catch (CameraAccessException | SecurityException | IllegalArgumentException error) {
            fail(BridgeException.CAPTURE_FAILED, String.valueOf(error.getMessage()));
        }
    }

    @Override
    public void onOpened(CameraDevice camera) {
        if (finished.get()) {
            camera.close();
            return;
        }
        device = camera;
        try {
            CameraCharacteristics characteristics = manager.getCameraCharacteristics(cameraId);
            StreamConfigurationMap map = characteristics.get(
                    CameraCharacteristics.SCALER_STREAM_CONFIGURATION_MAP);
            Size size = chooseSize(map == null ? null : map.getOutputSizes(ImageFormat.JPEG));
            if (size == null) {
                fail(BridgeException.DEVICE_UNSUPPORTED, "camera has no JPEG output size");
                return;
            }
            width = size.getWidth();
            height = size.getHeight();
            reader = ImageReader.newInstance(width, height, ImageFormat.JPEG, 2);
            reader.setOnImageAvailableListener(imageListener, handler);
            device.createCaptureSession(
                    Collections.singletonList(reader.getSurface()), sessionCallback, handler);
        } catch (Throwable error) {
            fail(BridgeException.CAPTURE_FAILED, String.valueOf(error.getMessage()));
        }
    }

    @Override
    public void onDisconnected(CameraDevice camera) {
        device = camera;
        fail(BridgeException.CAPTURE_FAILED, "camera disconnected");
    }

    @Override
    public void onError(CameraDevice camera, int error) {
        device = camera;
        fail(BridgeException.CAPTURE_FAILED, "camera device error " + error);
    }

    private void handleConfigured(CameraCaptureSession captureSession) {
        if (finished.get()) {
            captureSession.close();
            return;
        }
        session = captureSession;
        try {
            CaptureRequest.Builder builder =
                    device.createCaptureRequest(CameraDevice.TEMPLATE_STILL_CAPTURE);
            builder.addTarget(reader.getSurface());
            builder.set(CaptureRequest.CONTROL_MODE, CaptureRequest.CONTROL_MODE_AUTO);
            session.capture(builder.build(), null, handler);
        } catch (Throwable error) {
            fail(BridgeException.CAPTURE_FAILED, String.valueOf(error.getMessage()));
        }
    }

    private void handleImageAvailable(ImageReader imageReader) {
        Image image = null;
        try {
            image = imageReader.acquireNextImage();
            if (image == null || finished.get()) {
                return;
            }
            Image.Plane plane = image.getPlanes()[0];
            ByteBuffer buffer = plane.getBuffer();
            byte[] jpeg = new byte[buffer.remaining()];
            buffer.get(jpeg);
            int imageWidth = image.getWidth();
            int imageHeight = image.getHeight();
            if (finished.compareAndSet(false, true)) {
                cleanup();
                try {
                    callback.onPhoto(jpeg, imageWidth, imageHeight, System.nanoTime());
                } catch (Throwable ignored) {
                    // Mod callback failures stay on the mod side.
                }
                thread.quitSafely();
            }
        } catch (Throwable error) {
            fail(BridgeException.CAPTURE_FAILED, String.valueOf(error.getMessage()));
        } finally {
            if (image != null) {
                image.close();
            }
        }
    }

    private void fail(String code, String message) {
        if (!finished.compareAndSet(false, true)) {
            return;
        }
        cleanup();
        try {
            callback.onError(code, message);
        } catch (Throwable ignored) {
            // Mod callback failures stay on the mod side.
        }
        thread.quitSafely();
    }

    private void cleanup() {
        handler.removeCallbacks(timeout);
        if (session != null) {
            try {
                session.close();
            } catch (Throwable ignored) {
                // Best effort.
            }
            session = null;
        }
        if (device != null) {
            try {
                device.close();
            } catch (Throwable ignored) {
                // Best effort.
            }
            device = null;
        }
        if (reader != null) {
            try {
                reader.close();
            } catch (Throwable ignored) {
                // Best effort.
            }
            reader = null;
        }
    }

    private static Size chooseSize(Size[] sizes) {
        if (sizes == null || sizes.length == 0) {
            return null;
        }
        final long cap = 1920L * 1080L;
        Size best = null;
        long bestArea = 0L;
        Size smallest = null;
        long smallestArea = Long.MAX_VALUE;
        for (Size size : sizes) {
            if (size == null) {
                continue;
            }
            long area = (long) size.getWidth() * (long) size.getHeight();
            if (area < smallestArea) {
                smallest = size;
                smallestArea = area;
            }
            if (area <= cap && area > bestArea) {
                best = size;
                bestArea = area;
            }
        }
        return best != null ? best : smallest;
    }
}
