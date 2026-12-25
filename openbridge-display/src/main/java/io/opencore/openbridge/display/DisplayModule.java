package io.opencore.openbridge.display;

import android.content.Context;
import android.hardware.display.DisplayManager;
import android.view.Display;

import io.opencore.openbridge.BridgeModule;
import io.opencore.openbridge.Capability;
import io.opencore.openbridge.DisplayHandler;
import io.opencore.openbridge.DisplayInfo;
import io.opencore.openbridge.ModuleHost;

import java.util.ArrayList;
import java.util.List;

/** Dynamically loaded module that exposes Android display metadata. */
public final class DisplayModule implements BridgeModule, DisplayHandler {
    private Context context;

    @Override
    public void attach(ModuleHost host) {
        context = (Context) host.platformContext();
        host.registerHandler(Capability.DISPLAY, this);
    }

    @Override
    public void detach() {
        context = null;
    }

    @Override
    public DisplayInfo displayInfo() {
        if (context == null) {
            throw new IllegalStateException("DisplayModule is detached");
        }
        DisplayManager manager =
                (DisplayManager) context.getSystemService(Context.DISPLAY_SERVICE);
        Display display = manager == null ? null : manager.getDisplay(Display.DEFAULT_DISPLAY);
        int width = context.getResources().getDisplayMetrics().widthPixels;
        int height = context.getResources().getDisplayMetrics().heightPixels;
        int densityDpi = context.getResources().getDisplayMetrics().densityDpi;
        float refreshRate = 60.0f;
        List<Float> rates = new ArrayList<Float>();
        if (display != null) {
            Display.Mode mode = display.getMode();
            if (mode != null) {
                width = mode.getPhysicalWidth();
                height = mode.getPhysicalHeight();
                refreshRate = mode.getRefreshRate();
            }
            for (Display.Mode supported : display.getSupportedModes()) {
                float rate = supported.getRefreshRate();
                if (!containsRate(rates, rate)) {
                    rates.add(rate);
                }
            }
        }
        if (rates.isEmpty()) {
            rates.add(refreshRate);
        }
        return new DisplayInfo(width, height, densityDpi, refreshRate, rates);
    }

    private static boolean containsRate(List<Float> rates, float candidate) {
        for (float rate : rates) {
            if (Math.abs(rate - candidate) < 0.01f) {
                return true;
            }
        }
        return false;
    }
}
