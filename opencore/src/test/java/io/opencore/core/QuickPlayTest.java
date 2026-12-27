package io.opencore.core;

import org.junit.Test;
import java.util.Arrays;
import static org.junit.Assert.*;

public class QuickPlayTest {
    @Test public void defaultsAndTypedArguments() {
        assertTrue(StartupOptions.DEFAULT.quickPlay.arguments.isEmpty());
        StartupOptions.Builder builder = new StartupOptions.Builder().quickPlay(QuickPlay.world("测试 World"));
        StartupOptions saved = builder.build();
        builder.quickPlay(QuickPlay.RECORD);
        assertEquals(Arrays.asList("--quickPlayPath", QuickPlay.LOG_PATH, "--quickPlaySingleplayer", "测试 World"),
                saved.quickPlay.arguments);
        assertEquals(2, builder.build().quickPlay.arguments.size());
        for (String addr : Arrays.asList("example.org", "127.0.0.1:25565", "[::1]:1234", "localhost")) {
            assertEquals(Arrays.asList("--quickPlayPath", QuickPlay.LOG_PATH, "--quickPlayMultiplayer",addr),
                    QuickPlay.server(addr).arguments);
        }
    }

    @Test public void rejectsPathsOptionsAndTemplateExpansion() {
        for (String folder : Arrays.asList("", "..", "--demo", "name\n", "../s", "a\\b", "C:", "${auth_access_token}")) {
            assertThrows(IllegalArgumentException.class, () -> QuickPlay.world(folder));
        }
        for (String addr : Arrays.asList("", "abc:", "--demo", "abc:0", "abc:90000", "a/b", "a@host", "a?x", "name\n", "${version_name}")) {
            assertThrows(IllegalArgumentException.class, () -> QuickPlay.server(addr));
        }
    }
}
