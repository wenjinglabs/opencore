package io.opencore.openbridge;

import static org.junit.Assert.*;
import org.junit.Test;

public final class InputScenesTest {
    public static final class Client {
        public Object screen, level = new Object(), overlay;
        public Actor player = new Actor();
        public Host host;
        public Host getSingleplayerServer() { return host; }
        public Object getOverlay() { return overlay; }
    }
    public static final class Actor {
        public int hurtTime, attack;
        public Object vehicle;
        public int getLastHurtMobTimestamp() { return attack; }
        public Object getVehicle() { return vehicle; }
    }

    @Test public void recoversFromClientDiscardingQueuedTasks() {
        InputScenes.Ticket t = new InputScenes.Ticket();
        assertTrue(t.claim(1));
        assertFalse(t.claim(1_499_999_000L));
        assertTrue(t.claim(1_500_000_001L));
        assertFalse(t.claim(1_500_000_002L));
        t.completed();
        assertTrue(t.claim(1_500_000_003L));
    }

    public static final class Host {
        boolean visible;
        int port;
        public boolean isPublished() { return visible; }
        public int getPort() { return port; }
        public enum Mode { SURVIVAL }
        public Mode getDefaultGameType() { return Mode.SURVIVAL; }
        public boolean publishServer(Mode mode, boolean commands, int local) {
            if (commands || mode != Mode.SURVIVAL || visible || local < 1024) return false;
            visible = true;
            port = local;
            return true;
        }
    }
    @Test public void onlyLocalWorldAndNoCommands() {
        InputScenes.Reader reader = new InputScenes.Reader(Client.class,false);
        Client c = new Client();
        assertFalse(reader.openToLan(c));
        c.host = new Host();
        assertTrue(reader.openToLan(c));
        assertTrue(reader.publishedPort(c) >= 1024);
        assertFalse(reader.openToLan(c));
    }

    @Test public void integratedWorldMustBeExplicitlyOpened() {
        InputScenes.Reader reader = new InputScenes.Reader(Client.class, false);
        Client c = new Client();
        assertEquals(0, reader.publishedPort(c));
        c.host = new Host();
        c.host.port = 45100;
        assertEquals(0, reader.publishedPort(c));
        c.host.visible = true;
        assertEquals(45100, reader.publishedPort(c));
        c.host.port = -1;
        assertEquals(0, reader.publishedPort(c));
        c.host.port = 65536;
        assertEquals(0, reader.publishedPort(c));
        c.host.port = 45202;
        c.player = null;
        assertEquals(0, reader.publishedPort(c));
    }

    @Test public void transitionsAndTimeouts() throws Exception {
        InputScenes.Reader reader = new InputScenes.Reader(Client.class, false);
        Client c = new Client();
        c.screen = new TitleScreen();
        c.overlay = new Object();
        assertEquals(InputScenes.UNKNOWN, reader.read(c, 1));
        c.overlay = null;
        assertEquals(InputScenes.TITLE, reader.read(c, 1));
        c.screen = null;
        assertEquals(InputScenes.WALK, reader.read(c, 1));
        c.player.attack++;
        assertEquals(InputScenes.COMBAT, reader.read(c, 2));
        c.player.vehicle = new Object();
        assertEquals(InputScenes.MOUNT, reader.read(c, 3));
        c.player.vehicle = null;
        assertEquals(InputScenes.WALK, reader.read(c, 5_000_000_002L));
        c.player.hurtTime = 5;
        assertEquals(InputScenes.COMBAT, reader.read(c, 5_000_000_003L));
        c.player = null;
        assertEquals(InputScenes.UNKNOWN, reader.read(c, 5_000_000_004L));
    }

    @Test public void onlyKnownDisconnectKeysNoLiteralText() throws Exception {
        Client client = new Client();
        InputScenes.Reader reader = new InputScenes.Reader(Client.class, false);
        client.screen = new DisconnectedScreen(new Message("disconnect.loginFailedInfo",
                new Message("disconnect.loginFailedInfo.invalidSession")));
        assertEquals(InputScenes.INVALID_SESSION, reader.read(client, 0));
        client.screen = new DisconnectedScreen(new Message("multiplayer.disconnect.authservers_down"));
        assertEquals(InputScenes.AUTH_UNAVAILABLE, reader.read(client, 1));
        client.screen = new DisconnectedScreen(new Message("disconnect.loginFailedInfo.insufficientPrivileges"));
        assertEquals(InputScenes.MULTIPLAYER_RESTRICTED, reader.read(client, 2));
        client.screen = new DisconnectedScreen(new Message("disconnect.loginFailedInfo",
                "disconnect.loginFailedInfo.invalidSession"));
        assertEquals(InputScenes.DISCONNECTED, reader.read(client, 3));
        client.screen = new DisconnectedScreen(new Message("other", new Message("disconnect.loginFailedInfo.invalidSession")));
        assertEquals(InputScenes.DISCONNECTED, reader.read(client, 4));
    }

    @Test public void focusOnlyNeverContent() throws Exception {
        Client c = new Client();
        InputScenes.Reader reader = new InputScenes.Reader(Client.class, false);
        c.screen = new ChatScreen();
        assertEquals(InputScenes.MENU | InputScenes.TEXT, reader.read(c, 0));
        c.screen = new PauseScreen();
        assertEquals(InputScenes.PAUSED, reader.read(c, 1));
        AbstractContainerScreen view = new AbstractContainerScreen();
        c.screen = view;
        assertEquals(InputScenes.INVENTORY, reader.read(c, 2));
        view.focus = new EditBox();
        assertEquals(InputScenes.INVENTORY | InputScenes.TEXT, reader.read(c, 3));
        view.focus.focused = false;
        assertEquals(InputScenes.INVENTORY, reader.read(c, 4));
        assertEquals(InputScenes.UNKNOWN, new InputScenes.Reader(Object.class, false).read(new Object(), 0));
    }
}
class TitleScreen {}
class ChatScreen {}
class PauseScreen {}
class AbstractContainerScreen {
    EditBox focus;
    public Object getFocused() { return focus; }
}
class EditBox {
    boolean focused = true;
    public boolean isFocused() { return focused; }
    public String getValue() { throw new AssertionError("Input observers must never read text"); }
}

class DisconnectedScreen {
    private final Message reason;
    DisconnectedScreen(Message reason) { this.reason = reason; }
}
class Message {
    private final TranslatableContents contents;
    Message(String key, Object... args) { contents = new TranslatableContents(key, args); }
    public Object getContents() { return contents; }
    public String getString() { throw new AssertionError("Do not read literal messages"); }
}
class TranslatableContents {
    private final String key;
    private final Object[] args;
    TranslatableContents(String key, Object[] args) { this.key = key; this.args = args; }
    public String getKey() { return key; }
    public Object[] getArgs() {
        if (!"disconnect.loginFailedInfo".equals(key)) throw new AssertionError("Unknown arguments");
        return args;
    }
}
