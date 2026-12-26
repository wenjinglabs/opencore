// SPDX-License-Identifier: Apache-2.0
import io.opencore.openbridge.BridgeModule;
import io.opencore.openbridge.ModuleHost;
import java.io.File;
import java.net.URL;
import java.net.URLClassLoader;
import java.util.Arrays;
import java.util.HashMap;
import java.util.Map;
import java.util.function.BiFunction;

public final class Smoke implements ModuleHost {
    private final Map<String, Object> handlers = new HashMap<>();

    @Override public Object platformContext() { throw new AssertionError("Unexpected context request"); }
    @Override public void requestPermissions(String[] names, PermissionResult result) {
        throw new AssertionError("Unexpected permission request");
    }
    @Override public void registerHandler(String key, Object value) {
        if (handlers.putIfAbsent(key, value) != null) throw new AssertionError(key);
    }
    @Override public void unregisterHandler(String key) {
        if (handlers.remove(key) == null) throw new AssertionError(key);
    }

    @SuppressWarnings("unchecked")
    private BiFunction<Integer, byte[], byte[]> translator() {
        return (BiFunction<Integer, byte[], byte[]>) handlers.get("isa.translate");
    }

    private static void rejects(Class<? extends RuntimeException> type, Runnable action) {
        try {
            action.run();
            throw new AssertionError("Expected " + type);
        } catch (RuntimeException e) {
            if (!type.isInstance(e)) throw e;
        }
    }

    @SuppressWarnings("unchecked")
    private void checkArrays(ClassLoader loader, byte[] scalar) throws Exception {
        if (handlers.containsKey("isa.translate.array")) throw new AssertionError("Unexpected opt-in");
        BridgeModule arrays = (BridgeModule) loader.loadClass("io.opencore.openbridge.isa.ArrayModule")
                .getDeclaredConstructor().newInstance();
        arrays.attach(this);
        BiFunction<Integer, byte[], byte[]> handler =
                (BiFunction<Integer, byte[], byte[]>) handlers.get("isa.translate.array");
        byte[] x = {0x48, (byte)0x89, (byte)0xd0, 0x48, (byte)0x85, (byte)0xf6,
                0x74, 15, 0x48, (byte)0x8b, 15, 0x48, 1, (byte)0xc8,
                0x48, (byte)0x83, (byte)0xc7, 8, 0x48, (byte)0xff, (byte)0xce,
                0x75, (byte)0xf1, (byte)0xc3};
        java.nio.ByteBuffer words = java.nio.ByteBuffer.allocate(36)
                .order(java.nio.ByteOrder.LITTLE_ENDIAN);
        for (int w : new int[]{0xaa0203e3, 0xb40000c1, 0xf9400004, 0x8b040063,
                0x91002000, 0xf1000421, 0x54ffff81, 0xaa0303e0, 0xd65f03c0}) words.putInt(w);
        byte[] arm = words.array();
        if (!Arrays.equals(handler.apply(62, x), arm) || !Arrays.equals(handler.apply(183, arm), x))
            throw new AssertionError("Array translation failed");
        rejects(IllegalArgumentException.class, () -> translator().apply(62, x));
        rejects(IllegalArgumentException.class, () -> handler.apply(62, scalar));
        x[17] = 16;
        rejects(IllegalArgumentException.class, () -> handler.apply(62, x));
        arrays.detach();
        rejects(IllegalStateException.class, () -> handler.apply(183, arm));
        if (handlers.containsKey("isa.translate.array") || translator() == null)
            throw new AssertionError("Detach affected unrelated services");
    }

    public static void main(String[] args) throws Exception {
        Smoke host = new Smoke();
        Object existing = new Object();
        host.registerHandler("audio", existing);
        URL url = new File(args[0]).toURI().toURL();
        // Only openbridge-api is shared with the host, like a downloaded module.
        try (URLClassLoader loader = new URLClassLoader(new URL[]{url}, Smoke.class.getClassLoader())) {
            Class<?> entry = loader.loadClass("io.opencore.openbridge.isa.IsaModule");
            if (entry.getClassLoader() != loader) throw new AssertionError("Module on host path");
            BridgeModule module = (BridgeModule) entry.getDeclaredConstructor().newInstance();
            module.attach(host);
            BiFunction<Integer, byte[], byte[]> translate = host.translator();
            byte[] x64 = {0x48, (byte)0x89, (byte)0xf8, 0x48, 1, (byte)0xf0, (byte)0xc3};
            byte[] arm64 = {0, 0, 1, (byte)0x8b, (byte)0xc0, 3, 0x5f, (byte)0xd6};
            if (!Arrays.equals(translate.apply(62, x64), arm64)
                    || !Arrays.equals(translate.apply(183, arm64), x64))
                throw new AssertionError("Wrong translation");
            host.checkArrays(loader, x64);
            // TEST + JZ skipping ADD becomes CBZ X0, +8.
            byte[] conditional = {0x48, (byte)0x89, (byte)0xf8, 0x48, (byte)0x85,
                    (byte)0xc0, 0x74, 3, 0x48, 1, (byte)0xf0, (byte)0xc3};
            byte[] cbz = {0x40, 0, 0, (byte)0xb4, 0, 0, 1, (byte)0x8b,
                    (byte)0xc0, 3, 0x5f, (byte)0xd6};
            if (!Arrays.equals(translate.apply(62, conditional), cbz)
                    || !Arrays.equals(translate.apply(183, cbz), conditional))
                throw new AssertionError("Branch relocation failed");
            conditional[7] = 2; // Target inside ADD.
            rejects(IllegalArgumentException.class, () -> translate.apply(62, conditional));
            // 1023 forward CBZs to the final RET exceed the old 8 KiB JNI limit.
            java.nio.ByteBuffer many = java.nio.ByteBuffer.allocate(4096)
                    .order(java.nio.ByteOrder.LITTLE_ENDIAN);
            for (int left = 1023; left > 0; --left) many.putInt(0xb4000000 | (left << 5));
            many.putInt(0xd65f03c0);
            if (translate.apply(183, many.array()).length != 9107)
                throw new AssertionError("Large translation size");
            rejects(IllegalArgumentException.class, () -> translate.apply(0, x64));
            rejects(IllegalArgumentException.class, () -> translate.apply(183, x64));
            rejects(IllegalArgumentException.class, () -> translate.apply(62, new byte[4097]));
            rejects(NullPointerException.class, () -> translate.apply(62, null));
            module.detach();
            module.detach();
            module.attach(host);
            rejects(IllegalStateException.class, () -> translate.apply(62, x64));
            if (!Arrays.equals(host.translator().apply(62, x64), arm64))
                throw new AssertionError("Reattach failed");
            module.detach();
        }
        if (host.handlers.size() != 1 || host.handlers.get("audio") != existing)
            throw new AssertionError("Host handler map changed");
        System.out.println("PASS isolated scalar and array modules, JNI translation, validation, detach and reattach");
    }
}
