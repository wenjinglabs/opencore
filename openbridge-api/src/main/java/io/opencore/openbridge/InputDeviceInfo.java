package io.opencore.openbridge;

/** One Android input device visible to mods (touch screen, keyboard, mouse, gamepad, ...). */
public final class InputDeviceInfo {
    private final int id;
    private final String name;
    private final int sources;
    private final boolean gamepad;

    public InputDeviceInfo(int id, String name, int sources, boolean gamepad) {
        this.id = id;
        this.name = name == null ? "" : name;
        this.sources = sources;
        this.gamepad = gamepad;
    }

    public int getId() {
        return id;
    }

    public String getName() {
        return name;
    }

    /** Android {@code InputDevice#getSources()} bitmask. */
    public int getSources() {
        return sources;
    }

    public boolean isGamepad() {
        return gamepad;
    }
}
