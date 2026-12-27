package io.opencore.core;

import org.junit.Test;
import static io.opencore.core.StartupProgress.Phase.*;
import static org.junit.Assert.*;

public class StartupProgressTest {
    @Test public void stageCountsAreLocalAndMonotone() {
        StartupProgress p = new StartupProgress(JVM).next("Loading Minecraft 1.21.8");
        assertEquals(DISCOVERY, p.phase);
        p = p.next("Fabric is preparing JARs");
        assertEquals(REMAPPING, p.phase);
        p = p.next("Loading 200 mods:").next("[STDOUT]: [oc-progress] classes 5000 0");
        assertEquals(MIXINS, p.phase);
        assertEquals(5000, p.completed);
        assertEquals(0, p.total);
        p = p.next("[oc-progress] main 2 4");
        assertEquals(COMMON_MODS, p.phase);
        assertEquals(4, p.total);
        assertSame(p, p.next("[oc-progress] main 1 4"));
        assertSame(p, p.next("[oc-progress] classes 6000 0"));
        assertSame(p, p.next("[oc-progress] client 99 5"));
        assertSame(p, p.next("[oc-progress] client 999999999999 0"));
        p = p.next("[oc-progress] client 0 39");
        assertEquals(CLIENT_MODS, p.phase);
        assertEquals(0, p.completed);
        p = p.next("Backend library: LWJGL").next("Reloading ResourceManager");
        assertEquals(RESOURCES, p.phase);
        assertEquals(0, p.total);
        assertSame(p, p.next("Loading Minecraft 1.21.8"));
        p = p.next("Starting integrated minecraft server").next("[opencore-game] stage=1 applied=1");
        assertEquals(PLAYING, p.phase);
        assertSame(p, p.next("Sound engine started"));
    }

    @Test public void forgeDirectWorldDoesNotRequireTheMenuOrGameBridge() {
        StartupProgress p = new StartupProgress(AUDIO).next("Starting integrated minecraft server");
        assertEquals(ENTERING_WORLD, p.phase);
        String login = "[Server thread/INFO] [minecraft]: Offline logged in with entity id 123";
        assertEquals(ENTERING_WORLD, p.next("[CHAT] " + login).phase);
        assertEquals(PLAYING, p.next(login).phase);
        assertEquals(AUDIO, new StartupProgress(AUDIO).next(login).phase);
    }

    @Test public void modernFixOnForgeConfirmsReadyAfterResourceLoadOnly() {
        String ready = "[11:08:29] [Render thread/INFO] [ModernFix/]: Game took 37.512 seconds to start";
        assertEquals(READY, new StartupProgress(AUDIO).next(ready).phase);
        assertEquals(JVM, new StartupProgress(JVM).next(ready).phase);
        assertEquals(AUDIO, new StartupProgress(AUDIO).next("[CHAT] " + ready).phase);
        assertEquals(AUDIO, new StartupProgress(AUDIO).next(ready + " failure").phase);
    }

    @Test public void terminalStatesIgnoreLateSignals() {
        for (StartupProgress.Phase phase : new StartupProgress.Phase[]{STOPPED, FAILED}) {
            StartupProgress p = new StartupProgress(phase);
            assertSame(p, p.next("[opencore-game] stage=1 applied=1"));
        }
    }
}
