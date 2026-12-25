package io.opencore.openbridge.input;

import android.content.Context;
import android.os.Build;
import android.os.VibrationEffect;
import android.os.Vibrator;
import android.os.VibratorManager;
import android.hardware.input.InputManager;
import android.view.InputDevice;

import io.opencore.openbridge.BridgeException;
import io.opencore.openbridge.InputDeviceInfo;
import io.opencore.openbridge.InputHandler;

import java.util.ArrayList;
import java.util.List;

/** Dynamic module handler for input device enumeration and haptics. */
final class InputHandlerImpl implements InputHandler {
    private final Context context;

    InputHandlerImpl(Context context) {
        this.context = context;
    }

    @Override
    public List<InputDeviceInfo> inputDevices() {
        List<InputDeviceInfo> result = new ArrayList<InputDeviceInfo>();
        InputManager manager = (InputManager) context.getSystemService(Context.INPUT_SERVICE);
        if (manager == null) {
            return result;
        }
        for (int id : manager.getInputDeviceIds()) {
            InputDevice device = manager.getInputDevice(id);
            if (device == null) {
                continue;
            }
            int sources = device.getSources();
            boolean gamepad = (sources & InputDevice.SOURCE_GAMEPAD) == InputDevice.SOURCE_GAMEPAD
                    || (sources & InputDevice.SOURCE_JOYSTICK) == InputDevice.SOURCE_JOYSTICK;
            result.add(new InputDeviceInfo(id, String.valueOf(device.getName()), sources, gamepad));
        }
        return result;
    }

    @Override
    public boolean hasVibrator() {
        Vibrator vibrator = vibrator();
        return vibrator != null && vibrator.hasVibrator();
    }

    @Override
    public void vibrate(long durationMs, int amplitude) {
        Vibrator vibrator = vibrator();
        if (vibrator == null || !vibrator.hasVibrator()) {
            throw new BridgeException(
                    BridgeException.DEVICE_UNSUPPORTED,
                    "vibration is not available on this device");
        }
        int effectAmplitude = amplitude < 0 ? VibrationEffect.DEFAULT_AMPLITUDE : amplitude;
        try {
            vibrator.vibrate(VibrationEffect.createOneShot(durationMs, effectAmplitude));
        } catch (SecurityException error) {
            throw new BridgeException(
                    BridgeException.PERMISSION_DENIED,
                    "VIBRATE permission is missing",
                    error);
        }
    }

    @SuppressWarnings("deprecation")
    private Vibrator vibrator() {
        if (Build.VERSION.SDK_INT >= 31) {
            VibratorManager manager =
                    (VibratorManager) context.getSystemService(Context.VIBRATOR_MANAGER_SERVICE);
            return manager == null ? null : manager.getDefaultVibrator();
        }
        return (Vibrator) context.getSystemService(Context.VIBRATOR_SERVICE);
    }
}
