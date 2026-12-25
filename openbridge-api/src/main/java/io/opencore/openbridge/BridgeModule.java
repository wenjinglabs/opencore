package io.opencore.openbridge;

/**
 * Implemented by a dynamically loaded Android-side module. The module class is
 * instantiated by openbridge and attached through {@link ModuleHost}.
 */
public interface BridgeModule {
    void attach(ModuleHost host) throws Exception;

    default void detach() {}
}
