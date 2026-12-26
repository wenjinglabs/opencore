// SPDX-License-Identifier: Apache-2.0
package io.opencore.openbridge.isa;

import io.opencore.openbridge.BridgeModule;
import io.opencore.openbridge.ModuleHost;
import java.util.Objects;
import java.util.function.BiFunction;

/** Shared lifecycle only. Each public entry point opts into exactly one ABI. */
abstract class TranslationModule implements BridgeModule {
    private final String capability;
    private final BiFunction<Integer, byte[], byte[]> operation;

    TranslationModule(String capability, BiFunction<Integer, byte[], byte[]> operation) {
        this.capability = capability;
        this.operation = operation;
    }

    private ModuleHost host;
    private Translator translator;

    @Override
    public synchronized void attach(ModuleHost host) {
        Objects.requireNonNull(host, "host");
        if (this.host != null) throw new IllegalStateException("Already attached");
        System.loadLibrary("openbridge_isa_jni");
        Translator handler = new Translator(operation);
        host.registerHandler(capability, handler);
        this.host = host;
        this.translator = handler;
    }

    @Override
    public synchronized void detach() {
        if (host == null) return;
        translator.active = false;
        host.unregisterHandler(capability);
        host = null;
        translator = null;
    }

    // A new handler per attachment keeps previously released handles inactive.
    private static final class Translator implements BiFunction<Integer, byte[], byte[]> {
        private final BiFunction<Integer, byte[], byte[]> operation;
        private volatile boolean active = true;

        Translator(BiFunction<Integer, byte[], byte[]> operation) {
            this.operation = operation;
        }

        @Override
        public byte[] apply(Integer source, byte[] input) {
            if (!active) throw new IllegalStateException("Module detached");
            return operation.apply(Objects.requireNonNull(source, "source"),
                                   Objects.requireNonNull(input, "input"));
        }
    }
}
