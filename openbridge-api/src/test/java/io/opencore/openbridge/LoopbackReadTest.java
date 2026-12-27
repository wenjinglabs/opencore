package io.opencore.openbridge;

import java.net.InetSocketAddress;
import org.junit.Test;
import static org.junit.Assert.*;

public final class LoopbackReadTest {
    static final class Screen { private final Connection connection = new Connection(); }
    static final class Connection { private final Local channel = new Local(); }
    public static final class Local {
        int reads;
        boolean active = true, auto = true;
        InetSocketAddress target = new InetSocketAddress("127.0.0.1", 24711);
        public InetSocketAddress remoteAddress() { return target; }
        public boolean isActive() { return active; }
        public boolean isAutoRead() { return auto; }
        public Local config() { return this; }
        public void read() { ++reads; }
        public void setAutoRead(boolean value) { throw new AssertionError("Must preserve policy"); }
    }

    @Test public void onlyAnUninterruptedConnectAndOnlyOnce() {
        Screen screen = new Screen();
        LoopbackRead guard = new LoopbackRead(24711);
        guard.sample(screen, 1);
        guard.sample(null, 2_000_000_000L);
        guard.sample(screen, 4_000_000_000L);
        guard.sample(screen, 6_999_999_999L);
        assertEquals(0, screen.connection.channel.reads);
        guard.sample(screen, 7_000_000_000L);
        guard.sample(screen, 11_000_000_000L);
        assertEquals(1, screen.connection.channel.reads);
    }

    private void ignored(Screen screen, int port) {
        LoopbackRead guard = new LoopbackRead(port);
        guard.sample(screen, 0L);
        guard.sample(screen, 5_000_000_000L);
        assertEquals(0, screen.connection.channel.reads);
    }

    @Test public void waitsForSlowClientAndGivesUpOnExpiredScreen() {
        Screen screen = new Screen();
        LoopbackRead guard = new LoopbackRead(24711);
        screen.connection.channel.active = false;
        guard.sample(screen, 0L);
        guard.sample(screen, 3_500_000_000L);
        assertEquals(0, screen.connection.channel.reads);
        screen.connection.channel.active = true;
        guard.sample(screen, 4_500_000_000L);
        assertEquals(1, screen.connection.channel.reads);
        LoopbackRead old = new LoopbackRead(24711);
        old.sample(screen, 0L);
        old.sample(screen, 14_000_000_000L);
        assertEquals(1, screen.connection.channel.reads);
    }

    @Test public void ignoreRemoteWrongPortInactiveAndManualReads() {
        Screen screen = new Screen();
        ignored(screen, 24712);
        ignored(screen, 0);
        screen.connection.channel.active = false;
        ignored(screen, 24711);
        screen.connection.channel.active = true;
        screen.connection.channel.auto = false;
        ignored(screen, 24711);
        screen.connection.channel.auto = true;
        screen.connection.channel.target = new InetSocketAddress("192.0.2.1", 24711);
        ignored(screen, 24711);
        screen.connection.channel.target = InetSocketAddress.createUnresolved("localhost", 24711);
        ignored(screen, 24711);
    }
}
