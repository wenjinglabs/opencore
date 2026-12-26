// SPDX-License-Identifier: Apache-2.0
package io.opencore.openbridge.isa;

import io.opencore.openbridge.BridgeModule;
import io.opencore.openbridge.ModuleHost;
import java.util.Objects;
import java.util.function.BiFunction;

/** Optional module. Keep the handler type visible across class loaders. */
public final class IsaModule implements BridgeModule {
    public static final String CAPABILITY = "isa.translate";
    private ModuleHost host;
    private Translator translator;

    @Override
    public synchronized void attach(ModuleHost host) {
        Objects.requireNonNull(host, "host");
        if (this.host != null) throw new IllegalStateException("Already attached");
        System.loadLibrary("openbridge_isa_jni");
        Translator handler = new Translator();
        host.registerHandler(CAPABILITY, handler);
        this.host = host;
        this.translator = handler;
    }

    @Override
    public synchronized void detach() {
        if (host == null) return;
        translator.active = false;
        host.unregisterHandler(CAPABILITY);
        host = null;
        translator = null;
    }

    // A new handler per attachment keeps previously released handles inactive.
    private static final class Translator implements BiFunction<Integer, byte[], byte[]> {
        private volatile boolean active = true;

        @Override
        public byte[] apply(Integer source, byte[] input) {
            if (!active) throw new IllegalStateException("Module detached");
            return translate(Objects.requireNonNull(source, "source"),
                             Objects.requireNonNull(input, "input"));
        }
    }

    private static native byte[] translate(int source, byte[] input);
}
