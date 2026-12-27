package io.opencore.optimizer;

import java.lang.reflect.Method;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.Map;
import java.util.zip.ZipFile;

/**
 * Entry point of the disposable processor JVM. Only the pinned loader, ASM
 * and mappings are on the tool class path. The game is a data input.
 */
public final class FabricRemapper {
    private FabricRemapper() {}

    public static void main(String[] args) throws Exception {
        if (args.length != 2) throw new IllegalArgumentException("client and staging directory required");
        Path client = Path.of(args[0]);
        Path staging = Path.of(args[1]);
        Class<?> env = Class.forName("net.fabricmc.api.EnvType");
        Class<?> launcher = Class.forName("net.fabricmc.loader.impl.launch.FabricLauncher");
        Object knot = Class.forName("net.fabricmc.loader.impl.launch.knot.Knot")
                .getConstructor(env).newInstance(env.getField("CLIENT").get(null));
        Method remap = Class.forName("net.fabricmc.loader.impl.game.GameProviderHelper")
                .getMethod("deobfuscate", Map.class, String.class, String.class, Path.class, launcher, String.class);
        Object result = remap.invoke(null, Map.of("client", client), "minecraft", "1.21.8", staging, knot, "official");
        Path file = (Path) ((Map<?, ?>) result).get("client");
        if (file == null || !file.toRealPath().startsWith(staging.toRealPath()) || Files.isSameFile(client, file)) {
            throw new IllegalStateException("no remap output");
        }
        try (ZipFile zip = new ZipFile(file.toFile())) {
            if (zip.getEntry("net/minecraft/class_310.class") == null
                    || zip.getEntry("net/minecraft/client/main/Main.class") == null) {
                throw new IllegalStateException("missing remapped client");
            }
        }
        System.out.println("[opencore-start] mapped");
    }
}
