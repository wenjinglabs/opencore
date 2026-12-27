package io.opencore.game;

import java.io.*;
import java.nio.ByteBuffer;
import java.nio.ByteOrder;
import java.nio.charset.StandardCharsets;
import java.nio.file.*;
import java.security.MessageDigest;
import java.security.NoSuchAlgorithmException;
import java.util.*;
import java.util.zip.CRC32;
import java.util.zip.CheckedInputStream;
import java.util.zip.CheckedOutputStream;

/** A bounded, reconstructible startup plan. Never persist Java objects, file paths,
 * native pointers or identifiers supplied by a resource pack. */
final class AssetStore {
    private static final int MAGIC = 0x4f435031; // OCP1
    private static final int MAX_MODELS = 4096, MAX_TEXTURES = 4096;
    private static final int MAX_TEXT = 1024 * 1024, MAX_PIXELS = 1024 * 1024;
    static final int MODEL_CHARS = 8190, TILE_PIXELS = 4096;
    private static final int MAX_FILE = 6 * 1024 * 1024;
    private static final String FILE = "fabric-1.21.8-rgba-v1.bin";

    record Tile(String hash, int width, int height) {
        boolean valid() {
            return width > 0 && height > 0 && width <= 128 && height <= 128
                    && width * height <= TILE_PIXELS;
        }
    }

    private static final ThreadLocal<MessageDigest> sha = ThreadLocal.withInitial(() -> {
        try { return MessageDigest.getInstance("SHA-256"); }
        catch (NoSuchAlgorithmException impossible) { throw new AssertionError(impossible); }
    });

    static Tile identify(ByteBuffer encoded) {
        if (encoded == null || encoded.remaining() < 33 || encoded.remaining() > 65536) return null;
        ByteBuffer input = encoded.slice().order(ByteOrder.BIG_ENDIAN);
        if (input.getLong(0) != 0x89504e470d0a1a0aL || input.getInt(8) != 13
                || input.getInt(12) != 0x49484452) return null;
        int width = input.getInt(16), height = input.getInt(20);
        if (width < 1 || height < 1 || width > 128 || height > 128 || width * height > TILE_PIXELS) return null;
        // Some resource readers rewind a native allocation without trimming
        // unused capacity. Hash every PNG chunk, including CRCs, through IEND.
        // Never hash the uninitialized bytes after the encoded image.
        int pos = 8, size = input.remaining();
        while (true) {
            if (size - pos < 12) return null;
            int length = input.getInt(pos);
            if (length < 0 || length > size - pos - 12) return null;
            int type = input.getInt(pos + 4);
            pos += 12 + length;
            if (type == 0x49454e44) {
                if (length != 0 || input.getInt(pos - 4) != 0xae426082) return null;
                input.limit(pos);
                break;
            }
        }
        MessageDigest digest = sha.get();
        digest.reset();
        digest.update(input);
        return new Tile(HexFormat.of().formatHex(digest.digest()), width, height);
    }

    final Set<String> models = new LinkedHashSet<>();
    final Map<Tile, int[]> textures = new LinkedHashMap<>();
    private int textBytes, pixels, largePixels;

    synchronized boolean model(String source) {
        if (source.isEmpty() || source.length() > MODEL_CHARS || models.size() >= MAX_MODELS
                || models.contains(source)) return false;
        int bytes = source.getBytes(StandardCharsets.UTF_8).length;
        if (bytes > MAX_TEXT - textBytes) return false;
        textBytes += bytes;
        return models.add(source);
    }

    synchronized boolean texture(Tile tile, int[] rgba) {
        if (!tile.valid() || rgba.length != tile.width * tile.height || textures.size() >= MAX_TEXTURES
                || pixels + rgba.length > MAX_PIXELS || textures.containsKey(tile)) return false;
        if (rgba.length > 1024) {
            // Reserve most of the budget for small block and item atlas sprites.
            if (largePixels + rgba.length > MAX_PIXELS / 4) return false;
            largePixels += rgba.length;
        }
        pixels += rgba.length;
        textures.put(tile, rgba);
        return true;
    }

    synchronized boolean full() {
        return textures.size() >= MAX_TEXTURES || pixels >= MAX_PIXELS;
    }

    static AssetStore load(Path directory) throws IOException {
        Path file = directory.resolve(FILE);
        if (!Files.isRegularFile(file, LinkOption.NOFOLLOW_LINKS)) return new AssetStore();
        if (Files.size(file) > MAX_FILE) throw new IOException("cache size");
        CRC32 checksum = new CRC32();
        AssetStore data = new AssetStore();
        try (DataInputStream in = new DataInputStream(new CheckedInputStream(
                new BufferedInputStream(Files.newInputStream(file), 65536), checksum))) {
            if (in.readInt() != MAGIC) throw new IOException("cache schema");
            int n = in.readInt();
            if (n < 0 || n > MAX_MODELS) throw new IOException("model count");
            for (int i = 0; i < n; ++i) {
                int length = in.readInt();
                if (length < 1 || length > MODEL_CHARS * 3) throw new IOException("model length");
                byte[] utf8 = new byte[length];
                in.readFully(utf8);
                if (!data.model(new String(utf8, StandardCharsets.UTF_8))) throw new IOException("model budget");
            }
            n = in.readInt();
            if (n < 0 || n > MAX_TEXTURES) throw new IOException("texture count");
            byte[] digest = new byte[32];
            byte[] scratch = new byte[TILE_PIXELS * 4];
            for (int i = 0; i < n; ++i) {
                in.readFully(digest);
                Tile tile = new Tile(HexFormat.of().formatHex(digest), in.readInt(), in.readInt());
                if (!tile.valid()) throw new IOException("tile dimensions");
                int[] values = new int[tile.width * tile.height];
                in.readFully(scratch, 0, values.length * 4);
                ByteBuffer.wrap(scratch).asIntBuffer().get(values);
                if (!data.texture(tile, values)) throw new IOException("pixel budget");
            }
            int actual = (int) checksum.getValue();
            if (actual != in.readInt() || in.read() != -1) throw new IOException("cache checksum");
        }
        return data;
    }

    synchronized boolean sameInputs(AssetStore old) {
        // A matching record was already checksummed. Every warm read still
        // validates the current resource contents separately.
        return old != null && models.equals(old.models)
                && textures.keySet().equals(old.textures.keySet());
    }

    synchronized void publish(Path directory) throws IOException {
        if (textures.isEmpty() && models.isEmpty()) return;
        Files.createDirectories(directory);
        Path temp = Files.createTempFile(directory, "staging-", ".tmp");
        try {
            CRC32 checksum = new CRC32();
            try (DataOutputStream out = new DataOutputStream(new CheckedOutputStream(
                    new BufferedOutputStream(Files.newOutputStream(temp), 65536), checksum))) {
                out.writeInt(MAGIC);
                out.writeInt(models.size());
                for (String source : models) {
                    byte[] bytes = source.getBytes(StandardCharsets.UTF_8);
                    out.writeInt(bytes.length);
                    out.write(bytes);
                }
                out.writeInt(textures.size());
                byte[] scratch = new byte[TILE_PIXELS * 4];
                for (var item : textures.entrySet()) {
                    Tile tile = item.getKey();
                    out.write(HexFormat.of().parseHex(tile.hash));
                    out.writeInt(tile.width);
                    out.writeInt(tile.height);
                    int[] rgba = item.getValue();
                    ByteBuffer.wrap(scratch).asIntBuffer().put(rgba);
                    out.write(scratch, 0, rgba.length * 4);
                }
                out.writeInt((int) checksum.getValue());
            }
            Files.move(temp, directory.resolve(FILE), StandardCopyOption.ATOMIC_MOVE,
                    StandardCopyOption.REPLACE_EXISTING);
        } finally {
            Files.deleteIfExists(temp);
        }
    }
}
