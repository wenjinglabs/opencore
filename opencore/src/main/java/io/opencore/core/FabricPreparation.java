package io.opencore.core;

import android.content.Context;
import android.util.Log;

import org.json.JSONObject;

import java.io.File;
import java.io.InputStream;
import java.nio.channels.FileChannel;
import java.nio.channels.FileLock;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.LinkOption;
import java.nio.file.Path;
import java.nio.file.StandardOpenOption;
import java.security.MessageDigest;
import java.util.ArrayList;
import java.util.List;
import java.util.zip.ZipFile;

/** Stages Fabric's own output privately, never exposing partially written JARs. */
final class FabricPreparation implements AutoCloseable {
    static final String MAIN = "io.opencore.optimizer.FabricRemapper";
    private static final String CLIENT = "versions/1.21.8/1.21.8.jar";
    private static final String RESULT =
            ".fabric/remappedJars/minecraft-1.21.8-0.16.14/client-intermediary.jar";
    private static final String CLIENT_SHA = "ea74e9c5e92d01f95f3d39196ddb734e19a077a58b4c433c34109487d600276f";
    // Before Play, never put games, mods, arbitrary instance libraries or a
    // user-specified main class on the tool's class path.
    private static final String[][] TOOLS = {
        {"net/fabricmc/fabric-loader/0.16.14/fabric-loader-0.16.14.jar",
         "9ed7b7f4197153ad97d71b4b9cd9148989e8f0c600934b035ce45f3ef003efc0"},
        {"net/fabricmc/intermediary/1.21.8/intermediary-1.21.8.jar",
         "6e20d89719a0239ef93e9ee2548f1e45b61b186676d615127015474b06647395"},
        {"org/ow2/asm/asm/9.8/asm-9.8.jar",
         "876eab6a83daecad5ca67eb9fcabb063c97b5aeb8cf1fca7a989ecde17522051"},
        {"org/ow2/asm/asm-analysis/9.8/asm-analysis-9.8.jar",
         "e640732fbcd3c6271925a504f125e38384688f4dfbbf92c8622dfcee0d09edb9"},
        {"org/ow2/asm/asm-commons/9.8/asm-commons-9.8.jar",
         "3301a1c1cb4c59fcc5292648dac1d7c5aed4c0f067dfbe88873b8cdfe77404f4"},
        {"org/ow2/asm/asm-tree/9.8/asm-tree-9.8.jar",
         "14b7880cb7c85eed101e2710432fc3ffb83275532a6a894dc4c4095d49ad59f1"},
        {"org/ow2/asm/asm-util/9.8/asm-util-9.8.jar",
         "8ba0460ecb28fd0e2980e5f3ef3433a513a457bc077f81a53bdc75b587a08d15"},
    };
    final String javaBinary;
    final String[] classpath;
    final String[] args;
    final String workingDirectory;
    private final Path game, staging;
    private final FileChannel channel;
    private final FileLock lock;

    private FabricPreparation(Path game, Path staging, Path java, List<String> tools,
                              FileChannel channel, FileLock lock) {
        this.game = game;
        this.staging = staging;
        this.channel = channel;
        this.lock = lock;
        javaBinary = java.toString();
        workingDirectory = staging.toString();
        classpath = tools.toArray(new String[0]);
        args = new String[] {game.resolve(CLIENT).toString(), workingDirectory};
    }

    static Path instance(File files, String version) throws Exception {
        if (version.isEmpty() || version.equals(".") || version.equals("..")
                || version.contains("/") || version.contains("\\")) return null;
        Path root = files.getCanonicalFile().toPath();
        Path home = root.resolve("instances").resolve(version);
        Path game = home.resolve(".minecraft");
        if (!game.equals(game.toRealPath()) || Files.exists(game.resolve(RESULT), LinkOption.NOFOLLOW_LINKS))
            return null;
        Path meta = home.resolve("instance.json");
        if (!Files.isRegularFile(meta, LinkOption.NOFOLLOW_LINKS) || Files.size(meta) > 1048576) return null;
        JSONObject data = new JSONObject(new String(Files.readAllBytes(meta), StandardCharsets.UTF_8));
        if (!version.equals(data.optString("id")) || !"fabric".equals(data.optString("loader"))
                || !"0.16.14".equals(data.optString("loaderVersion")) ||
                !"1.21.8".equals(data.optString("mcVersion"))) return null;
        return game;
    }

    private static Path lockPath(Path game) {
        return game.getParent().resolve(".opencore-remap.lock");
    }

    static boolean busy(Path game) {
        if (game == null || !Files.isRegularFile(lockPath(game), LinkOption.NOFOLLOW_LINKS)) return false;
        try (FileChannel f = FileChannel.open(lockPath(game), StandardOpenOption.WRITE, LinkOption.NOFOLLOW_LINKS);
             FileLock test = f.tryLock()) {
            return test == null;
        } catch (java.nio.channels.OverlappingFileLockException busy) {
            return true;
        } catch (Exception unavailable) {
            return false;
        }
    }

    static FabricPreparation begin(Context context, String version) throws Exception {
        Path game = instance(context.getFilesDir(), version);
        if (game == null) return null;
        Path root = context.getFilesDir().getCanonicalFile().toPath();
        Path java = root.resolve("runtime/extracted/jre-21/bin/java");
        if (!Files.isRegularFile(java, LinkOption.NOFOLLOW_LINKS) || !java.equals(java.toRealPath())) return null;
        FileChannel channel = FileChannel.open(lockPath(game), StandardOpenOption.CREATE,
                StandardOpenOption.WRITE, LinkOption.NOFOLLOW_LINKS);
        boolean handedOff = false;
        try {
            FileLock lock = channel.tryLock();
            if (lock == null || Files.exists(game.resolve(RESULT))) return null;
            ArrayList<String> cp = new ArrayList<>();
            cp.add(Optimizer.ensureAgent(context).getAbsolutePath());
            for (String[] tool : TOOLS) {
                Path jar = game.resolve("libraries").resolve(tool[0]);
                if (!verified(jar, tool[1])) return null;
                cp.add(jar.toString());
            }
            if (!verified(game.resolve(CLIENT), CLIENT_SHA)) return null;
            Path stage = Files.createTempDirectory(context.getCacheDir().toPath(), "oc-remap-");
            FabricPreparation job = new FabricPreparation(game, stage, java, cp, channel, lock);
            handedOff = true;
            return job;
        } finally {
            if (!handedOff) channel.close();
        }
    }

    static boolean verified(Path file, String expected) throws Exception {
        if (!Files.isRegularFile(file, LinkOption.NOFOLLOW_LINKS) || Files.size(file) > 64L << 20
                || !file.equals(file.toRealPath())) return false;
        MessageDigest hash = MessageDigest.getInstance("SHA-256");
        try (InputStream stream = Files.newInputStream(file)) {
            byte[] bytes = new byte[65536];
            for (int n; (n = stream.read(bytes)) > 0;) hash.update(bytes, 0, n);
        }
        byte[] digest = hash.digest();
        for (int i = 0; i < digest.length; i++) {
            if ((digest[i] & 255) != Integer.parseInt(expected.substring(2*i, 2*i+2), 16)) return false;
        }
        return true;
    }

    void publish() throws Exception {
        Path output = staging.resolve(RESULT);
        if (!Files.isRegularFile(output, LinkOption.NOFOLLOW_LINKS) || !game.equals(game.toRealPath())) return;
        try (ZipFile zip = new ZipFile(output.toFile())) {
            if (zip.getEntry("net/minecraft/class_310.class") == null) return;
        }
        Path dest = game.resolve(RESULT);
        Path cursor = game;
        for (Path part : game.relativize(dest.getParent())) {
            cursor = cursor.resolve(part);
            if (!Files.exists(cursor, LinkOption.NOFOLLOW_LINKS)) Files.createDirectory(cursor);
            if (!Files.isDirectory(cursor, LinkOption.NOFOLLOW_LINKS)) return;
        }
        // Hard link publishes atomically and fails if Fabric already won the race.
        if (!Files.exists(dest, LinkOption.NOFOLLOW_LINKS)) Files.createLink(dest, output);
        Log.i("OpenCorePrep", "Fabric remap ready");
    }

    @Override public void close() throws java.io.IOException {
        try {
            lock.release();
        } finally {
            channel.close();
            try (var files = Files.walk(staging)) {
                files.sorted(java.util.Comparator.reverseOrder()).forEach(p -> {
                    try { Files.deleteIfExists(p); } catch (java.io.IOException ignored) {}
                });
            }
        }
    }
}
