package io.opencore.core;

import java.io.File;
import java.nio.charset.StandardCharsets;
import java.util.Collections;
import org.junit.Test;
import static org.junit.Assert.*;

public class ClassMappingsTest {
    private static ClassMappings sample() {
        String rows = "CACHED\t1.21.8\t1.21.8+build.1\n"
                + "net.minecraft.class_1\texample.First\n"
                + "net.minecraft.class_310\tnet.minecraft.client.MinecraftClient\n"
                + "net.minecraft.class_310$class_2\texample.Client$Inner\n"
                + "net.minecraft.class_777\texample.Last\n";
        return ClassMappings.decode(rows.getBytes(StandardCharsets.US_ASCII));
    }

    private static StartupSession session(StartupOptions options) {
        return new StartupSession(options, new StartupHistory(new File("."), "demo", null, options), () -> 500L);
    }

    @Test public void lookupIsExactAndPreservesNestedClassNames() {
        ClassMappings names = sample();
        assertEquals(ClassMappings.Status.CACHED, names.status);
        assertEquals("1.21.8+build.1", names.mappingVersion);
        assertEquals(4, names.size());
        assertEquals("example.First", names.lookup("net.minecraft.class_1"));
        assertEquals("example.Last", names.lookup("net.minecraft.class_777"));
        assertEquals("example.Client$Inner", names.lookup("net/minecraft/class_310$class_2"));
        assertNull(names.lookup("net.minecraft.class_310$1"));
        assertEquals("MinecraftClient$1", names.displayName("net.minecraft.class_310$1"));
        assertEquals("Client$Inner$2", names.displayName("net.minecraft.class_310$class_2$2"));
        assertNull(names.displayName("net.minecraft.class_310$class_99"));
        assertNull(names.lookup("net.minecraft.class_31"));
        assertNull(names.lookup("net.minecraft.class_3100"));
        assertNull(names.lookup("other.class_310"));
        assertNull(ClassMappings.decode(null).lookup("net.minecraft.class_310"));
        assertEquals(ClassMappings.Status.UNAVAILABLE, ClassMappings.decode(
                "CACHED\t1\t1+build.1\ntruncated".getBytes(StandardCharsets.US_ASCII)).status);
    }

    @Test public void lateArrivalRelabelsSnapshotKeepsIdsAndRoundTrips() throws Exception {
        StartupSession session = session(StartupOptions.DEFAULT);
        session.accept("[oc-item] CLASS 77 net.minecraft.class_310");
        StartupProgress early = session.snapshot();
        assertNull(early.task.mappedClassName);
        session.loadedMappings(sample());
        StartupProgress actual = session.getProgress().getValue();
        assertEquals("MinecraftClient", actual.task.displayName);
        assertEquals("class_310", early.task.displayName);
        assertEquals(76, actual.completed);
        StartupProgress decoded = StartupHistory.decode(StartupHistory.encode(actual));
        assertEquals("net.minecraft.class_310", decoded.task.id);
        assertEquals("net.minecraft.client.MinecraftClient", decoded.task.mappedClassName);
        assertEquals(decoded.task.mappedClassName, decoded.recent.get(0).mappedClassName);
        session.finish(false);
    }

    @Test public void explicitOverridesAffectLabelsOnly() {
        StartupSession session = session(new StartupOptions.Builder().classNames(
                Collections.singletonMap("net.minecraft.class_310", "Client")).build());
        session.loadedMappings(sample());
        session.accept("[oc-item] CLASS 2 net.minecraft.class_310");
        assertEquals("Client", session.snapshot().task.displayName);
        assertEquals("net.minecraft.client.MinecraftClient", session.snapshot().task.mappedClassName);
        session.accept("[oc-item] CLASS 3 example.mod.Entry");
        assertNull(session.snapshot().task.mappedClassName);
        assertEquals("Entry", session.snapshot().task.displayName);
        session.finish(false);
    }

    @Test public void offlinePoliciesDoNotRequireNativeLibraries() {
        assertEquals(ClassMappings.Status.DISABLED, ClassMappings.prepare(new File("."), "demo",
                ClassMappings.Mode.OFF).join().status);
        StartupSession session = session(new StartupOptions.Builder().details(false).build());
        assertEquals(ClassMappings.Status.DISABLED, session.getClassMappings().getValue().status);
        session.finish(false);
    }

    @Test public void providersRespectTheirOwnNamespacesAndLateResults() {
        StartupSession s = session(StartupOptions.DEFAULT);
        s.accept("[oc-item] CLASS 13 net.minecraft.client.Minecraft");
        ClassMappings runtime = ClassMappings.decode("RUNTIME\t1.21.1\tneoforge".getBytes(StandardCharsets.US_ASCII));
        s.loadedMappings(runtime);
        assertEquals("neoforge", runtime.loader);
        assertEquals(ClassMappings.Source.RUNTIME, runtime.source);
        assertNull(runtime.lookup("net.minecraft.class_310"));
        assertNull(runtime.lookup("other.mod.Class"));
        assertEquals("net.minecraft.client.Minecraft", s.snapshot().task.mappedClassName);
        ClassMappings quilt = ClassMappings.decode(("CACHED\t1.20.1\t1.20.1+build.23\tquilt\n" +
                "net.minecraft.unmapped.C_ayfeobid\tnet.minecraft.client.MinecraftClient\n").getBytes(StandardCharsets.US_ASCII));
        assertEquals(ClassMappings.Source.QUILT, quilt.source);
        assertEquals("MinecraftClient", quilt.displayName("net/minecraft/unmapped/C_ayfeobid"));
        ClassMappings vanilla = ClassMappings.decode(("CACHED\t1.20.1\tmojang-abc\tvanilla\n" +
                "enn\tnet.minecraft.client.Minecraft\n").getBytes(StandardCharsets.US_ASCII));
        assertEquals(ClassMappings.Source.MOJANG, vanilla.source);
        assertEquals("Minecraft", vanilla.displayName("enn"));
        assertEquals(ClassMappings.Source.YARN, sample().source);
    }
}
