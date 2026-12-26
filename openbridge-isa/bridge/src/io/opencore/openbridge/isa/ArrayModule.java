// SPDX-License-Identifier: Apache-2.0
package io.opencore.openbridge.isa;

public final class ArrayModule extends TranslationModule {
    public static final String CAPABILITY = "isa.translate.array";

    public ArrayModule() {
        super(CAPABILITY, ArrayModule::translate);
    }

    private static native byte[] translate(int source, byte[] input);
}
