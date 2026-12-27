import java.io.IOException;
import java.io.InputStream;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.Collection;
import java.util.Collections;
import java.util.HashMap;
import java.util.List;
import java.util.Map;
import java.util.jar.JarFile;
import java.util.jar.Manifest;
import net.fabricmc.api.EnvType;
import net.fabricmc.loader.impl.launch.FabricLauncherBase;
import org.objectweb.asm.ClassReader;
import org.objectweb.asm.tree.ClassNode;
import org.objectweb.asm.tree.MethodInsnNode;
import org.spongepowered.asm.launch.MixinBootstrap;
import org.spongepowered.asm.mixin.MixinEnvironment;
import org.spongepowered.asm.mixin.Mixins;
import org.spongepowered.asm.mixin.transformer.IMixinTransformer;

/**
 * Optional offline check for the exact Fabric client in docs/ARCHITECTURE.md.
 * The client's bytecode is read from an archive, never put on the JVM classpath.
 * Only inspect the in-memory result. No transformed game files are written.
 */
public final class CheckGameHooks extends FabricLauncherBase {
    private final JarFile client;

    private CheckGameHooks(JarFile client) {
        this.client = client;
        setProperties(new HashMap<>());
    }

    public static void main(String[] args) throws IOException {
        if (args.length != 1) throw new IllegalArgumentException("Expected intermediary client jar");
        try (var client = new JarFile(args[0])) {
            var audit = new CheckGameHooks(client);
            MixinBootstrap.init();
            MixinEnvironment.getDefaultEnvironment().setSide(MixinEnvironment.Side.CLIENT);
            Mixins.addConfiguration("opencore-game.mixins.json");
            finishMixinBootstrapping();
            var mixin = (IMixinTransformer) MixinEnvironment.getCurrentEnvironment().getActiveTransformer();
            audit.check(mixin, "310", List.of("1523/frame"));
            audit.check(mixin, "761", List.of("3269/beginScan", "3269/queue",
                    "62198/sortDivisor", "72157/staging"));
            audit.check(mixin, "638", List.of("2941/ambient", "2941/finishAmbientTick"));
            audit.check(mixin, "898", List.of("68834/shadow"));
            audit.check(mixin, "425", List.of("25394/ready"));
            audit.check(mixin, "3298", List.of("14482/pack"));
            audit.check(mixin, "1144$class_4009", List.of("18187/sound"));
            audit.check(mixin, "1111", List.of("4766/sound"));
        }
    }

    private void check(IMixinTransformer mixin, String id, List<String> expected) throws IOException {
        String name = "net.minecraft.class_" + id;
        byte[] source = getClassByteArray(name, false);
        if (source == null) throw new IOException("Missing intermediary class " + name);
        var node = new ClassNode();
        new ClassReader(mixin.transformClassBytes(name, name, source)).accept(node, 0);
        // A handler may be merged even when its optional injection point has vanished.
        // Check the call from the specific game method through to GameLoop.
        Map<String, String> handlers = new HashMap<>();
        for (var method : node.methods) {
            for (var instruction : method.instructions) {
                if (instruction instanceof MethodInsnNode call && (call.owner.equals("io/opencore/game/GameLoop")
                        || call.owner.equals("io/opencore/game/StartupResources"))) {
                    handlers.put(method.name + method.desc, call.name);
                }
            }
        }
        List<String> actual = new ArrayList<>();
        for (var method : node.methods) {
            if (!method.name.startsWith("method_")) continue;
            for (var instruction : method.instructions) {
                if (instruction instanceof MethodInsnNode call && call.owner.equals(node.name)) {
                    String target = handlers.get(call.name + call.desc);
                    if (target != null) actual.add(method.name.substring(7) + "/" + target);
                }
            }
        }
        Collections.sort(actual);
        if (!actual.equals(expected)) {
            throw new AssertionError(name + " expected " + expected + ", found " + actual);
        }
        System.out.println(name + " verified " + actual);
    }

    public byte[] getClassByteArray(String name, boolean transform) throws IOException {
        String file = name.replace('.', '/') + ".class";
        var entry = client.getJarEntry(file);
        try (var in = entry == null ? getResourceAsStream(file) : client.getInputStream(entry)) {
            return in == null ? null : in.readAllBytes();
        }
    }

    public EnvType getEnvironmentType() { return EnvType.CLIENT; }
    public boolean isDevelopment() { return false; }
    public String getEntrypoint() { return "net.minecraft.client.main.Main"; }
    public String getTargetNamespace() { return "intermediary"; }
    public boolean isClassLoaded(String name) { return false; }
    public ClassLoader getTargetClassLoader() { return CheckGameHooks.class.getClassLoader(); }
    public Class<?> loadIntoTarget(String name) throws ClassNotFoundException {
        return Class.forName(name, false, getTargetClassLoader());
    }
    public InputStream getResourceAsStream(String name) {
        return getTargetClassLoader().getResourceAsStream(name);
    }
    public List<Path> getClassPath() { return List.of(); }
    public Manifest getManifest(Path path) { return null; }
    public void addToClassPath(Path path, String... prefixes) { throw new UnsupportedOperationException(); }
    public void setAllowedPrefixes(Path path, String... prefixes) {}
    public void setValidParentClassPath(Collection<Path> paths) {}
}
