package io.opencore.game;

import java.io.*;
import java.nio.ByteBuffer;
import java.nio.ByteOrder;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.Arrays;
import org.junit.Rule;
import org.junit.Test;
import org.junit.rules.TemporaryFolder;

import static org.junit.Assert.*;

public class AssetStoreTest {
    @Rule public TemporaryFolder temp = new TemporaryFolder();

    private static ByteBuffer image(int width, int height) {
        ByteBuffer b = ByteBuffer.allocateDirect(77);
        b.position(5);
        b.putLong(0x89504e470d0a1a0aL).putInt(13).putInt(0x49484452).putInt(width).putInt(height);
        b.position(38).putInt(8).putInt(0x49444154).putLong(0).putInt(0);
        b.putInt(0).putInt(0x49454e44).putInt(0xae426082);
        return b.position(5).order(ByteOrder.LITTLE_ENDIAN);
    }

    @Test public void fullContentKeyHonorsSliceAndPreservesPosition() {
        ByteBuffer b = image(16, 16);
        var key = AssetStore.identify(b);
        assertNotNull(key);
        assertEquals(16, key.width());
        assertEquals(5, b.position());
        assertEquals(ByteOrder.LITTLE_ENDIAN, b.order());
        assertEquals(key, AssetStore.identify(b.slice().asReadOnlyBuffer()));
        b.put(0, (byte) 88);
        assertEquals(key, AssetStore.identify(b));
        b.put(76, (byte) 2);
        assertEquals(key, AssetStore.identify(b));
        b.put(52, (byte) 1);
        assertNotEquals(key, AssetStore.identify(b));
        assertNull(AssetStore.identify(image(16, 16).limit(69)));
        assertNull(AssetStore.identify(image(16, 16).putInt(38, -1)));
        assertNull(AssetStore.identify(image(100, 100)));
        assertNull(AssetStore.identify(image(-1, 16)));
        assertNull(AssetStore.identify(image(Integer.MAX_VALUE, 16)));
        assertNull(AssetStore.identify(ByteBuffer.allocate(11)));
    }

    @Test public void snapshotIsAtomicAndRejectsCorruptionOrTruncation() throws Exception {
        Path dir = temp.newFolder().toPath();
        var store = new AssetStore();
        var key = AssetStore.identify(image(2, 2));
        int[] pixels = {0x7fffffff, 0x80123456, 0x00000000, 0xff123456};
        assertTrue(store.model("{\"parent\":\"测试\"}"));
        assertFalse(store.model("{\"parent\":\"测试\"}"));
        assertTrue(store.texture(key, pixels));
        assertFalse(store.texture(key, pixels));
        assertFalse(store.texture(AssetStore.identify(image(3, 2)), pixels));
        store.publish(dir);
        store.publish(dir);
        var loaded = AssetStore.load(dir);
        assertEquals(store.models, loaded.models);
        assertTrue(store.sameInputs(loaded));
        assertFalse(store.sameInputs(null));
        loaded.model("{\"parent\":\"other\"}");
        assertFalse(store.sameInputs(loaded));
        assertArrayEquals(pixels, loaded.textures.get(key));
        Path f;
        try (var files = Files.list(dir)) { f = files.findFirst().orElseThrow(); }
        byte[] bytes = Files.readAllBytes(f);
        bytes[bytes.length - 6] ^= 2;
        Files.write(f, bytes);
        assertThrows(IOException.class, () -> AssetStore.load(dir));
        Files.write(f, Arrays.copyOf(bytes, 8));
        assertThrows(IOException.class, () -> AssetStore.load(dir));
        Files.write(f, ByteBuffer.allocate(8).putInt(0x4f435031).putInt(Integer.MAX_VALUE).array());
        assertThrows(IOException.class, () -> AssetStore.load(dir));
        store.publish(dir);
        assertArrayEquals(pixels, AssetStore.load(dir).textures.get(key));
    }

    @Test public void oversizedInputFallsThroughWithoutConsumingReader() throws Exception {
        String model = "{\"parent\":\"demo\"}";
        var input = new BufferedReader(new StringReader(model));
        assertEquals(model, StartupCache.peek(input));
        assertEquals(model, input.readLine());
        String big = "1".repeat(AssetStore.MODEL_CHARS + 100);
        var large = new BufferedReader(new StringReader(big));
        assertNull(StartupCache.peek(large));
        assertEquals(big, large.readLine());
        assertNull(StartupCache.peek(new StringReader(model)));
        assertFalse(new AssetStore().model(big));
    }

    @Test public void storageLimitsAndChangingPacksDoNotGrowWithoutBound() {
        var store = new AssetStore();
        int[] pixels = new int[1024];
        for (int i = 0; i < 1024; ++i) {
            var key = AssetStore.identify(image(32, 32).putInt(48, i));
            assertTrue(store.texture(key, pixels));
        }
        assertTrue(store.full());
        assertFalse(store.texture(AssetStore.identify(image(1, 1)), new int[1]));
        assertFalse(store.model(""));
    }

    public static class ImageDouble {
        private final int[] pixels;
        private final int width, height;
        static int closed;
        static boolean fail;
        public ImageDouble(int w, int h, boolean clear) {
            width = w;
            height = h;
            pixels = new int[w * h];
        }
        public void method_4305(int x, int y, int color) {
            if (fail) throw new IllegalArgumentException();
            pixels[y * width + x] = color;
        }
        public int[] method_48463() { return pixels.clone(); }
        public int method_4307() { return width; }
        public int method_4323() { return height; }
        public void close() { ++closed; }
    }

    @Test public void restoredPixelsHaveIndependentOwnershipAndReleaseOnFailure() throws Throwable {
        var codec = new RgbaImages(ImageDouble.class);
        var key = AssetStore.identify(image(2, 2));
        int[] pixels = {0x88102030, 0xc00000aa, -1, 0};
        Object result = codec.restore(key, pixels);
        assertArrayEquals(pixels, codec.capture(key, result));
        assertNull(codec.capture(AssetStore.identify(image(1, 4)), result));
        ((ImageDouble) result).method_4305(1, 1, 5);
        assertEquals(0, pixels[3]);
        assertNull(codec.restore(key, new int[2]));
        ImageDouble.closed = 0;
        ImageDouble.fail = true;
        try {
            assertThrows(IllegalArgumentException.class, () -> codec.restore(key, pixels));
            assertEquals(1, ImageDouble.closed);
        } finally {
            ImageDouble.fail = false;
        }
    }
}
