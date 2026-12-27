package io.opencore.core;

import java.io.File;
import java.nio.file.Files;
import java.util.concurrent.atomic.AtomicLong;
import org.junit.Rule;
import org.junit.Test;
import org.junit.rules.TemporaryFolder;
import static org.junit.Assert.*;
import static io.opencore.core.StartupProgress.Phase.*;

public class StartupSessionTest {
    @Rule public TemporaryFolder temp = new TemporaryFolder();
    private final AtomicLong time = new AtomicLong();
    private static final String ENTRY = "[STDOUT]: [oc-item] MOD client 26 39 modmenu TW9kIE1lbnU";

    private StartupHistory history(StartupOptions options) {
        return new StartupHistory(temp.getRoot(), "demo", null, options);
    }

    private StartupSession session(StartupOptions options) {
        return new StartupSession(options, history(options), time::get);
    }

    @Test public void namedEntrySurvivesUnrelatedSignalsAndExposesStall() {
        StartupSession s = session(StartupOptions.DEFAULT);
        s.accept("[oc-item] CLASS 4001 net.minecraft.class_310");
        assertEquals("net.minecraft.class_310", s.snapshot().task.id);
        assertEquals(4000, s.snapshot().completed);
        time.set(300);
        s.accept(ENTRY);
        assertEquals("Mod Menu", s.snapshot().task.displayName);
        assertEquals(CLIENT_MODS, s.snapshot().phase);
        assertEquals(26, s.snapshot().completed);
        s.accept("[oc-item] DONE main 27 500");
        s.accept("[oc-item] CLASS 5000 demo.Late");
        s.accept("[oc-item] SOUND test:sounds/music.ogg");
        time.set(3299);
        assertFalse(s.snapshot().stalled);
        time.incrementAndGet();
        s.tick();
        assertTrue(s.getProgress().getValue().stalled);
        assertTrue(s.snapshot().task.isActive());
        s.accept("[oc-item] DONE client 27 3000010");
        assertFalse(s.snapshot().stalled);
        assertEquals(27, s.snapshot().completed);
        assertEquals(3000010, s.snapshot().task.durationUs);
        assertEquals(2, s.snapshot().recent.size());
        s.accept("[oc-item] READY");
        time.set(50000);
        assertFalse(s.snapshot().stalled);
        s.accept("Starting integrated minecraft server");
        s.accept("[opencore-game] stage=1 applied=1");
        assertEquals(PLAYING, s.getProgress().getValue().phase);
        s.finish(false);
        assertEquals(STOPPED, s.snapshot().phase);
    }

    @Test public void snapshotsAreBoundedAndOptOutWorks() {
        StartupSession s = session(new StartupOptions.Builder().recentLimit(2).stallMs(0).build());
        s.accept("Reloading ResourceManager");
        s.accept("[oc-item] PACK vanilla");
        s.accept("[oc-item] SOUND_EVENT minecraft:entity.cat.ambient");
        s.accept("[oc-item] SOUND minecraft:sounds/mob/cat/meow.ogg");
        StartupProgress p = s.snapshot();
        assertEquals(2, p.recent.size());
        assertEquals(StartupTask.Kind.SOUND, p.task.kind);
        s.accept("Created: 1024x512x0 minecraft:textures/atlas/gui.png-atlas");
        assertEquals(StartupTask.Kind.TEXTURE, s.snapshot().task.kind);
        assertEquals("minecraft:textures/atlas/gui.png", s.snapshot().task.id);
        s.accept("[oc-item] PACK file/../../private.txt");
        assertEquals(StartupTask.Kind.TEXTURE, s.snapshot().task.kind);
        assertEquals(StartupTask.Kind.SOUND_EVENT, p.recent.get(0).kind);
        s.finish(false);
        s = session(new StartupOptions.Builder().details(false).build());
        s.accept(ENTRY);
        s.accept("[oc-progress] client 27 39");
        assertNull(s.snapshot().task);
        assertEquals(27, s.snapshot().completed);
        s.finish(false);
    }

    @Test public void interruptedLaunchRetainsLastObservedTaskWithoutClaimingCause() throws Exception {
        StartupHistory h = history(StartupOptions.DEFAULT);
        StartupSession s = session(StartupOptions.DEFAULT);
        s.accept(ENTRY);
        h.checkpoint(s.snapshot());
        StartupProgress saved = StartupHistory.last(temp.getRoot(), "demo");
        assertEquals("modmenu", saved.task.id);
        assertEquals("Mod Menu", saved.recent.get(0).displayName);
        assertTrue(saved.task.isActive());
        s.finish(true);
        assertEquals(FAILED, s.snapshot().phase);
        assertEquals("modmenu", s.snapshot().task.id);
        assertNull(StartupHistory.last(temp.getRoot(), "../demo"));
        Files.write(new File(temp.getRoot(), "opencore/startup/demo.last").toPath(), new byte[]{1,2,3});
        assertNull(StartupHistory.last(temp.getRoot(), "demo"));
    }

    @Test public void estimateLearnsOnlyFromReadyAndExcludesUserTime() throws Exception {
        File mods = temp.newFolder("instances","demo",".minecraft","mods");
        StartupSession s = session(StartupOptions.DEFAULT);
        StartupHistory h = history(StartupOptions.DEFAULT);
        h.load();
        time.set(2000);
        s.accept("Loading Minecraft 1.21.8");
        h.learn(s.snapshot());
        assertEquals(-1, h.remaining(DISCOVERY, 0));
        time.set(5000);
        s.accept("[oc-item] READY");
        h.learn(s.snapshot());
        time.set(60000);
        s.finish(false);
        StartupHistory next = history(StartupOptions.DEFAULT);
        next.load();
        assertEquals(1, next.samples());
        assertEquals(2000, next.remaining(DISCOVERY, 1000));
        assertEquals(-1, next.remaining(DISCOVERY, 4000));
        assertEquals(-1, next.remaining(ENTERING_WORLD, 0));
        Files.write(new File(mods, "new.jar").toPath(), new byte[]{1});
        StartupHistory changed = history(StartupOptions.DEFAULT);
        changed.load();
        assertEquals(0, changed.samples());
    }

    @Test public void hostCanMapNamesAdjustTimersAndRelaySnapshots() throws Exception {
        StartupOptions options = new StartupOptions.Builder().classNames(
                java.util.Collections.singletonMap("net.minecraft.class_310", "MinecraftClient")).build();
        StartupSession s = session(options);
        s.setStallMs(750);
        s.setRefreshMs(200);
        assertEquals(200, s.getRefreshMs());
        s.accept("[oc-item] CLASS 4001 net.minecraft.class_310");
        time.set(800);
        byte[] encoded = StartupHistory.encode(s.snapshot());
        StartupProgress decoded = StartupHistory.decode(encoded);
        assertTrue(decoded.stalled);
        assertEquals("MinecraftClient", decoded.task.displayName);
        assertEquals("net.minecraft.class_310", decoded.task.id);
        assertEquals(4000, decoded.completed);
        assertNull(StartupHistory.decode(java.util.Arrays.copyOf(encoded, encoded.length - 1)));
        assertNull(StartupHistory.decode(new byte[262145]));
        s.finish(false);
    }
}
