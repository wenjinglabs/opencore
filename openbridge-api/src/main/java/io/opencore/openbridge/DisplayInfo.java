package io.opencore.openbridge;

import java.util.ArrayList;
import java.util.Collections;
import java.util.List;

/** Snapshot of the current Android display. */
public final class DisplayInfo {
    private final int widthPx;
    private final int heightPx;
    private final int densityDpi;
    private final float refreshRateHz;
    private final List<Float> supportedRefreshRatesHz;

    public DisplayInfo(
            int widthPx,
            int heightPx,
            int densityDpi,
            float refreshRateHz,
            List<Float> supportedRefreshRatesHz) {
        this.widthPx = widthPx;
        this.heightPx = heightPx;
        this.densityDpi = densityDpi;
        this.refreshRateHz = refreshRateHz;
        this.supportedRefreshRatesHz = Collections.unmodifiableList(
                supportedRefreshRatesHz == null
                        ? new ArrayList<Float>()
                        : new ArrayList<Float>(supportedRefreshRatesHz));
    }

    public int getWidthPx() {
        return widthPx;
    }

    public int getHeightPx() {
        return heightPx;
    }

    public int getDensityDpi() {
        return densityDpi;
    }

    public float getRefreshRateHz() {
        return refreshRateHz;
    }

    public List<Float> getSupportedRefreshRatesHz() {
        return supportedRefreshRatesHz;
    }
}
