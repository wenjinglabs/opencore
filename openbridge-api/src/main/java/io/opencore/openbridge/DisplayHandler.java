package io.opencore.openbridge;

/** Handler registered by a module for the {@link Capability#DISPLAY} capability. */
public interface DisplayHandler {
    DisplayInfo displayInfo();
}
