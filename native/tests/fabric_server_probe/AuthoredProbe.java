package proof;

import java.io.IOException;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.LinkOption;
import java.nio.file.Path;
import java.nio.file.StandardOpenOption;
import net.fabricmc.api.EnvType;
import net.fabricmc.api.ModInitializer;
import net.fabricmc.loader.api.FabricLoader;
import net.fabricmc.loader.api.ModContainer;

/** Original server-only functional probe, not a game or performance mod. */
public final class AuthoredProbe implements ModInitializer {
    private static final String ID = "opencore_authored_probe";
    private static final String MARKER = "schema=1\n"
            + "mod=opencore_authored_probe\n"
            + "mod_version=1.0.0\n"
            + "loader=0.16.14\n"
            + "minecraft=1.21.8\n"
            + "environment=SERVER\n"
            + "java_feature=21\n";
    private static void require(boolean condition, String message) {
        if (!condition) throw new IllegalStateException("authored Fabric probe: " + message);
    }
    private static void exact(FabricLoader loader, String id, String expected) {
        ModContainer mod = loader.getModContainer(id)
                .orElseThrow(() -> new IllegalStateException("authored Fabric probe: missing " + id));
        require(id.equals(mod.getMetadata().getId()), "incorrect mod identity");
        require(expected.equals(mod.getMetadata().getVersion().getFriendlyString()), "incorrect " + id + " version");
    }
    @Override public void onInitialize() {
        FabricLoader loader = FabricLoader.getInstance();
        require(loader.getEnvironmentType() == EnvType.SERVER, "not a dedicated server environment");
        require(!loader.isDevelopmentEnvironment(), "unexpected development environment");
        exact(loader, "fabricloader", "0.16.14");
        exact(loader, "minecraft", "1.21.8");
        exact(loader, ID, "1.0.0");
        require(Runtime.version().feature() == 21, "incorrect Java feature");
        try {
            Path game = loader.getGameDir().toAbsolutePath().normalize();
            require(Files.isDirectory(game, LinkOption.NOFOLLOW_LINKS), "non-directory game root");
            require(game.toRealPath().equals(Path.of("").toRealPath()), "game root does not match process working directory");
            Path marker = game.resolve("opencore-authored-probe.marker");
            Files.write(marker, MARKER.getBytes(StandardCharsets.US_ASCII),
                    StandardOpenOption.CREATE_NEW, StandardOpenOption.WRITE);
            require(Files.isRegularFile(marker, LinkOption.NOFOLLOW_LINKS), "marker not regular");
        } catch (IOException e) {
            throw new IllegalStateException("authored Fabric probe: marker refused", e);
        }
        System.out.println("OC_CORE_FABRIC_AUTHORED_PROBE_OK");
    }
}
