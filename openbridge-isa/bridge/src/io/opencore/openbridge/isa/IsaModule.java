// SPDX-License-Identifier: Apache-2.0
package io.opencore.openbridge.isa;

public final class IsaModule extends TranslationModule {
    public static final String CAPABILITY = "isa.translate";

    public IsaModule() {
        super(CAPABILITY, IsaModule::translate);
    }

    private static native byte[] translate(int source, byte[] input);
}
