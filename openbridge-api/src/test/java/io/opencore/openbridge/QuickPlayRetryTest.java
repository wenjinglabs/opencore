package io.opencore.openbridge;

import org.junit.Test;
import static org.junit.Assert.*;

public final class QuickPlayRetryTest {
    public static final class Client {}
    public static final class Parent {}
    public static final class Address {
        final String host;
        final int port;
        public Address(String host, int port) { this.host = host; this.port = port; }
    }
    public static final class Data {
        final String address;
        final boolean local;
        public Data(String name, String address, boolean local) { this.address = address; this.local = local; }
    }
    public static final class Connect {
        static int starts;
        static Address target;
        static Data data;
        public static void startConnecting(Parent p, Client c, Address addr, Data info, boolean quick) {
            starts++;
            target = addr;
            data = info;
            assertTrue(quick);
        }
    }
    @Test public void optInRequiresGameAddress() {
        for (String value : new String[]{null,"","/","-Xmx","a:","a:76543","foo:0","abc:12?foo","a@b",
                "127.0.0.1:2000 -X", "[::1]:-1","a/b","${auth}"}) assertNull(value, QuickPlayRetry.target(value));
        assertFalse(QuickPlayRetry.target("localhost:25565").retry(new Client(), new Parent()));
    }

    @Test public void usesOnlyStartupAddressAndVanillaMethod() throws Exception {
        Client client = new Client();
        Parent parent = new Parent();
        Connect.starts = 0;
        QuickPlayRetry retry = QuickPlayRetry.target("[::1]:38103");
        assertFalse(retry.start(client, "other", Connect.class));
        assertFalse(retry.start(client, parent, Data.class));
        assertEquals(0, Connect.starts);
        assertTrue(retry.start(client, parent, Connect.class));
        assertEquals(1, Connect.starts);
        assertEquals("::1", Connect.target.host);
        assertEquals(38103, Connect.target.port);
        assertEquals("[::1]:38103", Connect.data.address);
        assertFalse(Connect.data.local);
        assertTrue(QuickPlayRetry.target("play.example.com").start(client, parent, Connect.class));
        assertEquals(25565, Connect.target.port);
    }
}
