package io.opencore.game;

import com.google.gson.Gson;
import com.google.gson.JsonElement;
import com.google.gson.JsonParser;
import com.google.gson.Strictness;
import com.google.gson.stream.JsonReader;
import java.io.StringReader;
import java.io.BufferedReader;
import java.io.IOException;
import java.io.Reader;
import java.nio.ByteBuffer;
import java.nio.file.Path;
import java.util.concurrent.ConcurrentHashMap;
import java.util.concurrent.atomic.LongAdder;

import static io.opencore.openbridge.GameProtocol.*;

/** Session-scoped, startup-only preparse. Never wait for a cache load. The game
 * still picks the resource, resolves overrides, runs its adapters and bakes models. */
public final class StartupCache {
    private static final LongAdder modelReads = new LongAdder(), modelHits = new LongAdder();
    private static final LongAdder imageReads = new LongAdder(), imageHits = new LongAdder();
    private static final ThreadLocal<String> pendingModel = new ThreadLocal<>();
    private static final ThreadLocal<AssetStore.Tile> pendingImage = new ThreadLocal<>();
    private static final ThreadLocal<char[]> scratch =
            ThreadLocal.withInitial(() -> new char[AssetStore.MODEL_CHARS + 1]);
    private static final boolean models = Boolean.parseBoolean(
            System.getProperty("opencore.game.modelCache", "true"));
    private static final boolean textures = Boolean.parseBoolean(
            System.getProperty("opencore.game.textureCache", "true"));
    private static volatile StartupCache current;

    private final AssetStore observed = new AssetStore();
    private final ConcurrentHashMap<String, JsonElement> parsed = new ConcurrentHashMap<>();
    private volatile AssetStore previous;
    private final Path path;
    private volatile RgbaImages codec;
    private volatile boolean imageDisabled;

    private StartupCache(Path path) { this.path = path; }

    static {
        String directory = System.getProperty("opencore.game.cacheDir", "");
        if ((models || textures) && !directory.isEmpty()) {
            try {
                Path dir = Path.of(directory);
                if (dir.isAbsolute()) {
                    current = new StartupCache(dir);
                    background("load", current::prepare);
                }
            } catch (RuntimeException | LinkageError ignored) {
                current = null;
            }
        }
    }

    static void start() { /* triggers class initialization */ }

    private static void background(String name, Runnable job) {
        Thread task = new Thread(job, "OpenCore assets " + name);
        task.setDaemon(true);
        task.setPriority(Thread.NORM_PRIORITY - 2);
        task.start();
    }

    private void prepare() {
        try {
            AssetStore old = AssetStore.load(path);
            if (current != this) return;
            previous = old;
            if (models) {
                for (String source : old.models) {
                    if (current != this) return;
                    try {
                        JsonReader reader = new JsonReader(new StringReader(source));
                        reader.setStrictness(Strictness.STRICT);
                        JsonElement tree = JsonParser.parseReader(reader);
                        if (tree.isJsonObject()) parsed.put(source, tree);
                    } catch (RuntimeException | StackOverflowError malformed) {
                        // No speculative parsing failures should escape to resource workers.
                    }
                }
            }
        } catch (IOException | RuntimeException | LinkageError invalid) {
            System.out.println("[oc-cache] cold=" + invalid.getClass().getSimpleName());
        }
    }

    static String peek(Reader input) throws IOException {
        // Only peek predictable JDK readers. Leave mod-supplied reader semantics intact.
        if (input == null || input.getClass() != BufferedReader.class) return null;
        char[] block = scratch.get();
        input.mark(block.length + 1);
        int used = 0;
        try {
            while (used < block.length) {
                int n = input.read(block, used, block.length - used);
                if (n <= 0) break;
                used += n;
            }
        } finally {
            input.reset();
        }
        return used == 0 || used >= block.length ? null : new String(block, 0, used);
    }

    public static boolean isModel(Class<?> type) {
        if (current == null || !models || type == null) return false;
        String name = type.getName();
        return name.equals("net.minecraft.class_793") || name.equals("net.minecraft.class_1100");
    }

    public static Object model(Reader source, Gson parser, Class<?> type) {
        StartupCache cache = current;
        if (cache == null || !models) return null;
        pendingModel.remove();
        String text;
        try {
            text = peek(source);
        } catch (IOException | RuntimeException unavailable) {
            return null;
        }
        if (text == null) return null;
        modelReads.increment();
        // Consume once. No mutable tree is ever handed to two adapters.
        JsonElement tree = cache.parsed.remove(text);
        if (tree != null) {
            try {
                Object value = parser.getAdapter(type).fromJsonTree(tree);
                if (value != null) {
                    cache.observed.model(text);
                    modelHits.increment();
                    return value;
                }
            } catch (RuntimeException | LinkageError unavailable) {
                // The original reader is still at its initial position.
            }
        }
        pendingModel.set(text);
        return null;
    }

    public static void modelRead(Object value) {
        StartupCache cache = current;
        if (cache == null || !models) return;
        String text = pendingModel.get();
        pendingModel.remove();
        if (text != null && value != null) cache.observed.model(text);
    }

    private RgbaImages images() throws ReflectiveOperationException {
        RgbaImages instance = codec;
        if (instance == null) codec = instance = new RgbaImages(Class.forName("net.minecraft.class_1011"));
        return instance;
    }

    public static Object image(Object format, ByteBuffer png) {
        StartupCache cache = current;
        if (cache == null || !textures || cache.imageDisabled) return null;
        pendingImage.remove();
        if (!(format instanceof Enum<?> kind) || !"RGBA".equals(kind.name()) ||
                png == null || !png.isDirect()) return null;
        AssetStore.Tile key = AssetStore.identify(png);
        if (key == null) return null;
        imageReads.increment();
        AssetStore previous = cache.previous;
        int[] pixels = previous == null ? null : previous.textures.get(key);
        if (pixels != null) {
            try {
                Object image = cache.images().restore(key, pixels);
                if (image != null) {
                    cache.observed.texture(key, pixels);
                    imageHits.increment();
                    return image;
                }
            } catch (Throwable unavailable) {
                cache.disableImages(unavailable);
                return null;
            }
        }
        if (!cache.observed.full()) pendingImage.set(key);
        return null;
    }

    public static void imageRead(Object image) {
        StartupCache cache = current;
        if (cache == null || !textures || cache.imageDisabled) return;
        AssetStore.Tile key = pendingImage.get();
        pendingImage.remove();
        if (key == null || image == null) return;
        try {
            int[] pixels = cache.images().capture(key, image);
            if (pixels != null) cache.observed.texture(key, pixels);
        } catch (Throwable unavailable) {
            cache.disableImages(unavailable);
        }
    }

    private void disableImages(Throwable failure) {
        if (failure instanceof VirtualMachineError fatal) throw fatal;
        if (failure instanceof ThreadDeath exit) throw exit;
        imageDisabled = true;
        System.out.println("[oc-cache] decode-fallback=" + failure.getClass().getSimpleName());
    }

    static void finish() {
        StartupCache cache = current;
        if (cache == null) return;
        current = null;
        System.out.println("[oc-cache] model=" + modelHits.sum() + "/" + modelReads.sum()
                + " texture=" + imageHits.sum() + "/" + imageReads.sum()
                + " static=" + StaticShapes.hits.sum() + "/" + StaticShapes.reads.sum());
        try {
            background("save", () -> {
                try {
                    if (!cache.observed.sameInputs(cache.previous)) cache.observed.publish(cache.path);
                } catch (IOException | RuntimeException ignored) {
                    System.out.println("[oc-cache] skipped-write");
                }
            });
        } catch (RuntimeException ignored) {}
    }

    static void report(int[] report) {
        report[MODEL_HITS] = GameLoop.total(modelHits);
        report[MODEL_READS] = Math.max(report[MODEL_HITS], GameLoop.total(modelReads));
        report[TEXTURE_HITS] = GameLoop.total(imageHits);
        report[TEXTURE_READS] = Math.max(report[TEXTURE_HITS], GameLoop.total(imageReads));
    }
}
