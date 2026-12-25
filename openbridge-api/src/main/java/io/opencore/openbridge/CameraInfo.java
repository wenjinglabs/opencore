package io.opencore.openbridge;

/** One Android camera device visible to mods. */
public final class CameraInfo {
    private final String id;
    private final int lensFacing;
    private final boolean flash;

    public CameraInfo(String id, int lensFacing, boolean flash) {
        this.id = id == null ? "" : id;
        this.lensFacing = lensFacing;
        this.flash = flash;
    }

    public String getId() {
        return id;
    }

    /** Android {@code CameraCharacteristics#LENS_FACING} value (0 front, 1 back, 2 external). */
    public int getLensFacing() {
        return lensFacing;
    }

    public boolean hasFlash() {
        return flash;
    }
}
