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

    @Test public void parallelEntriesUseCompletionOrderAndKeepTheOldestActive() throws Exception {
        StartupSession s = session(StartupOptions.DEFAULT);
        s.accept("[oc-item] AGENT neoforge");
        s.accept("[oc-item] BEGIN 7 neoforge construct alpha QWxwaGE 1.2.3");
        s.accept("[oc-item] BEGIN 9 neoforge construct beta QmV0YQ 2.0+mc1.21.1");
        s.accept("[oc-item] BEGIN 9 neoforge construct ignored QmV0YQ -");
        StartupDiagnostics both = s.getDiagnostics().getValue();
        assertEquals("neoforge", both.agentLoader);
        assertEquals(2, both.activeMods.size());
        assertEquals("alpha", s.snapshot().task.id);
        assertEquals(0, s.snapshot().completed);
        assertEquals(0, s.snapshot().total);
        s.accept("[oc-item] END 9 580 java.lang.IllegalArgumentException");
        s.accept("[oc-item] END 9 1000 -");
        s.accept("[oc-item] END 7 200 /tmp/foo");
        assertEquals(1, s.snapshot().completed);
        assertEquals("alpha", s.snapshot().task.id);
        s.accept("Backend library: LWJGL");
        assertEquals("alpha", s.snapshot().task.id);
        s.accept("[oc-item] END 7 1200 -");
        StartupDiagnostics d = s.getDiagnostics().getValue();
        assertEquals(2, both.activeMods.size());
        assertTrue(d.activeMods.isEmpty());
        assertEquals(2, d.completedCount);
        assertEquals(1, d.failedCount);
        assertEquals("beta", d.failedMods.get(0).id);
        assertEquals("alpha", d.slowestMods.get(0).id);
        assertEquals(1200, d.slowestMods.get(0).durationUs);
        assertEquals(GRAPHICS, s.snapshot().phase);
        StartupProgress restored = StartupHistory.decode(StartupHistory.encode(s.snapshot()));
        assertEquals("construct", restored.task.stage);
        assertEquals(7, restored.task.token);
        assertEquals("neoforge", restored.task.loader);
        assertEquals("2.0+mc1.21.1", restored.recent.get(0).modVersion);
        assertEquals("java.lang.IllegalArgumentException", restored.recent.get(0).errorClass);
    }

    @Test public void fmlPhasesCountObservedEntriesAndKeepStageKeys() {
        StartupSession s = session(StartupOptions.DEFAULT);
        s.accept("[oc-item] AGENT forge");
        s.accept("[oc-item] BEGIN 1 neoforge construct other RGVtbw 1.0");
        assertTrue(s.getDiagnostics().getValue().activeMods.isEmpty());
        s.accept("[oc-item] BEGIN 1 forge common_setup demo RGVtbw 1.0");
        s.accept("[oc-item] END 1 450 -");
        assertEquals(1, s.snapshot().completed);
        s.accept("[oc-item] BEGIN 2 forge client_setup demo RGVtbw 1.0");
        assertEquals(0, s.snapshot().completed);
        assertEquals(CLIENT_MODS, s.snapshot().phase);
        assertEquals("client_setup", s.snapshot().task.stage);
        s.finish(true);
        assertTrue(s.getDiagnostics().getValue().activeMods.isEmpty());
        assertEquals(0, s.getDiagnostics().getValue().failedCount);
    }

    @Test public void boundedReportsAndOptOut() {
        StartupSession s = session(new StartupOptions.Builder().recentLimit(0).build());
        for (int i = 1; i <= 50; i++) {
            s.accept("[oc-item] BEGIN " + i + " forge construct demo RGVtbw -");
            s.accept("[oc-item] END " + i + " " + i + " java.lang.RuntimeException");
        }
        StartupDiagnostics d = s.getDiagnostics().getValue();
        assertEquals(50, d.failedCount);
        assertEquals(32, d.failedMods.size());
        assertEquals(32, d.slowestMods.size());
        assertEquals(50, d.slowestMods.get(0).durationUs);
        assertEquals(19, d.slowestMods.get(31).durationUs);
        assertEquals(50, s.snapshot().completed);
        assertTrue(s.snapshot().recent.isEmpty());
        s = session(new StartupOptions.Builder().details(false).build());
        s.accept("[oc-item] AGENT forge");
        s.accept("[oc-item] BEGIN 1 forge construct demo RGVtbw 1.0");
        assertNull(s.getDiagnostics().getValue().agentLoader);
        assertTrue(s.getDiagnostics().getValue().activeMods.isEmpty());
    }

    @Test public void quiltAndFabricKeepVersionAndResourceSamples() {
        StartupSession s = session(StartupOptions.DEFAULT);
        s.accept("[oc-item] BEGIN 1 quilt client_init demo RGVtbw 0.30.2");
        assertEquals(CLIENT_MODS, s.snapshot().phase);
        s.accept("[oc-item] END 1 100 -");
        s.accept("[oc-item] MODEL demo:models/item/test.json");
        assertEquals(StartupTask.Kind.MODEL, s.snapshot().task.kind);
        s.accept("[oc-item] IMAGE demo:textures/item/test.png");
        s.accept("[oc-item] RESOURCE demo:../private");
        assertEquals(StartupTask.Kind.IMAGE, s.snapshot().task.kind);
        assertTrue(s.getDiagnostics().getValue().observed.contains(StartupTask.Kind.MODEL));
        s = session(StartupOptions.DEFAULT);
        s.accept(ENTRY + " 10.0.0-beta.1");
        s.accept("[oc-item] DONE client 27 1354");
        assertEquals("10.0.0-beta.1", s.snapshot().task.modVersion);
        assertEquals("fabric", s.snapshot().task.loader);
        assertEquals(1, s.getDiagnostics().getValue().completedCount);
        s.accept("[oc-item] UNAVAILABLE RESOURCE");
        assertTrue(s.getDiagnostics().getValue().unavailable.contains(StartupTask.Kind.RESOURCE));
    }
}
