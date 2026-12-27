package io.opencore.optimizer;

import org.junit.Rule;
import org.junit.Test;
import org.junit.rules.TemporaryFolder;
import org.objectweb.asm.ClassWriter;
import org.objectweb.asm.Opcodes;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.UUID;
import static org.junit.Assert.*;

public class MixinResultsTest {
    @Rule public TemporaryFolder temp = new TemporaryFolder();

    @Test public void checksScopeInputKindAndCorruption() throws Exception {
        Path f = temp.getRoot().toPath().resolve("fixture.mix");
        byte[] key = new byte[32];
        MixinResults cache = new MixinResults(f, "alpha");
        cache.remember("a", new MixinResults.Entry(key, null, ""));
        cache.remember("b", new MixinResults.Entry(key, new byte[]{1, 2}, "abc"));
        cache.remember("c", new MixinResults.Entry(key, new byte[MixinResults.CLASS_LIMIT + 1], ""));
        cache.publish();
        MixinResults next = new MixinResults(f, "alpha");
        assertEquals(2, next.size());
        assertNotNull(next.match("a", key, false));
        assertNull(next.match("a", key, true));
        assertArrayEquals(new byte[]{1, 2}, next.match("b", key, true).output());
        key[7] = 3;
        assertNull(next.match("b", key, true));
        assertEquals(0, new MixinResults(f, "beta").size());
        byte[] bytes = Files.readAllBytes(f);
        bytes[12] ^= 1;
        Files.write(f, bytes);
        assertEquals(0, new MixinResults(f, "alpha").size());
        Files.write(f, new byte[3]);
        assertEquals(0, new MixinResults(f, "alpha").size());
    }

    @Test public void addingOrReplacingModsInvalidatesScope() throws Exception {
        Path root = temp.newFolder("instances", "local").toPath().toRealPath();
        Files.writeString(root.resolve("launch-profile.json"), "{}");
        Files.writeString(root.resolve("instance.json"), "{}");
        Path mods = Files.createDirectories(root.resolve(".minecraft/mods"));
        String first = MixinResults.scope(root);
        Files.writeString(mods.resolve("mod.jar"), "first");
        String second = MixinResults.scope(root);
        assertNotEquals(first, second);
        Files.writeString(mods.resolve("mod.jar"), "different");
        assertNotEquals(second, MixinResults.scope(root));
        assertNotNull(MixinResults.open(root));
        assertNull(MixinResults.open(mods));
    }

    @Test public void onlyRewritesExactSessionConstants() {
        String a = UUID.randomUUID().toString(), b = UUID.randomUUID().toString();
        byte[] result = fixture(a, a);
        MixinReuse.session(result, a, b);
        assertArrayEquals(fixture(b, a), result);
    }

    private static byte[] fixture(String id, String literal) {
        ClassWriter writer = new ClassWriter(0);
        writer.visit(Opcodes.V17, Opcodes.ACC_PUBLIC, "demo/Test", null, "java/lang/Object", null);
        writer.newUTF8(id);
        writer.newUTF8("embedded:" + literal);
        writer.visitEnd();
        return writer.toByteArray();
    }
}
