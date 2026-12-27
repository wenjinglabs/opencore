package io.opencore.optimizer;

import java.io.*;
import java.nio.file.*;
import java.nio.file.attribute.BasicFileAttributes;
import java.security.MessageDigest;
import java.util.*;
import java.util.concurrent.ConcurrentHashMap;
import java.util.concurrent.atomic.AtomicInteger;
import java.nio.charset.StandardCharsets;

/** Private, bounded, disposable index. Class files in the game tree are never overwritten. */
final class MixinResults {
    static final int MAX = 12 << 20, CLASS_LIMIT = 1 << 20;
    private static final int MAGIC = 0x4f434d31;
    private final Path file;
    private final String scope;
    private final Map<String, Entry> previous = new HashMap<>();
    private final Map<String, Entry> next = new ConcurrentHashMap<>();
    private final AtomicInteger used = new AtomicInteger(), outputs = new AtomicInteger();
    final AtomicInteger unchanged = new AtomicInteger(), compiled = new AtomicInteger(), materialized = new AtomicInteger();
    record Entry(byte[] key, byte[] output, String session) {}

    static MessageDigest digest() {
        try { return MessageDigest.getInstance("SHA-256"); }
        catch (java.security.NoSuchAlgorithmException e) { throw new IllegalStateException(e); }
    }

    static String hex(byte[] bytes) { return HexFormat.of().formatHex(bytes); }

    static MixinResults open(Path instance) throws IOException {
        if (!instance.isAbsolute() || !instance.toRealPath().equals(instance)
                || !"instances".equals(instance.getParent().getFileName().toString())) return null;
        Path home = instance.getParent().getParent();
        Path dir = home.resolve("opencore/startup");
        Files.createDirectories(dir);
        if (!dir.toRealPath().equals(dir)) return null;
        String scope = scope(instance);
        return new MixinResults(dir.resolve(instance.getFileName() + ".mix"), scope);
    }

    // In addition to the exact class bytes, require the same local class
    // path, loader, game and mods. No launch arguments or account data.
    static String scope(Path instance) throws IOException {
        MessageDigest digest = digest();
        stamp(digest, instance.resolve("launch-profile.json"));
        stamp(digest, instance.resolve("instance.json"));
        for (String cp : System.getProperty("java.class.path", "").split(File.pathSeparator)) {
            if (!cp.isEmpty() && Files.exists(Path.of(cp))) stamp(digest, Path.of(cp));
        }
        Path mods = instance.resolve(".minecraft/mods");
        if (Files.isDirectory(mods, LinkOption.NOFOLLOW_LINKS)) {
            try (var paths = Files.list(mods)) {
                List<Path> jars = paths.filter(p -> p.toString().toLowerCase(Locale.ROOT).endsWith(".jar"))
                        .limit(4097).sorted().toList();
                if (jars.size() > 4096) throw new IOException("too many mods");
                for (Path p : jars) stamp(digest, p);
            }
        }
        digest.update(System.getProperty("java.version", "").getBytes(StandardCharsets.UTF_8));
        return hex(digest.digest());
    }

    private static void stamp(MessageDigest hash, Path p) throws IOException {
        BasicFileAttributes m = Files.readAttributes(p, BasicFileAttributes.class);
        String text = p + "\0" + m.size() + "\0" + m.lastModifiedTime() + "\0" + m.fileKey() + "\0";
        hash.update(text.getBytes(StandardCharsets.UTF_8));
    }

    MixinResults(Path file, String scope) {
        this.file = file;
        this.scope = scope;
        if (!Files.isRegularFile(file, LinkOption.NOFOLLOW_LINKS)) return;
        try {
            if (Files.size(file) > MAX) return;
            byte[] all = Files.readAllBytes(file);
            if (all.length < 32) return;
            MessageDigest h = digest();
            h.update(all, 0, all.length - 32);
            if (!Arrays.equals(h.digest(), Arrays.copyOfRange(all, all.length - 32, all.length))) return;
            try (DataInputStream in = new DataInputStream(new ByteArrayInputStream(all, 0, all.length - 32))) {
                if (in.readInt() != MAGIC || !in.readUTF().equals(scope)) return;
                int count = in.readInt();
                if (count < 0 || count > 24000) return;
                for (int i = 0; i < count; i++) {
                    String name = in.readUTF();
                    byte[] key = new byte[32];
                    in.readFully(key);
                    int len = in.readInt();
                    if (len < 0 || len > CLASS_LIMIT || len > in.available()) throw new IOException();
                    byte[] bytes = len == 0 ? null : new byte[len];
                    if (bytes != null) in.readFully(bytes);
                    previous.put(name, new Entry(key, bytes, in.readUTF()));
                }
                if (in.available() != 0) previous.clear();
            }
        } catch (IOException | RuntimeException invalid) { previous.clear(); }
    }

    Entry match(String name, byte[] key, boolean changed) {
        Entry saved = previous.get(name);
        return saved != null && (saved.output != null) == changed && Arrays.equals(key, saved.key) ? saved : null;
    }

    void remember(String name, Entry value) {
        if (name.length() > 512 || next.size() >= 24000) return;
        int len = value.output == null ? 0 : value.output.length;
        if (len > CLASS_LIMIT || len > 0 && outputs.addAndGet(len) > (9 << 20)) return;
        if (used.addAndGet(len + 100 + 3 * name.length()) > MAX - 256) return;
        next.put(name, value);
    }

    int size() { return previous.size(); }

    void publish() throws IOException {
        Map<String, Entry> copy = new HashMap<>(next);
        if (copy.isEmpty()) return;
        Path tmp = Files.createTempFile(file.getParent(), ".mixin-", ".tmp");
        try {
            MessageDigest hash = digest();
            try (OutputStream stream = new BufferedOutputStream(Files.newOutputStream(tmp));
                 DataOutputStream output = new DataOutputStream(new java.security.DigestOutputStream(stream, hash))) {
                output.writeInt(MAGIC);
                output.writeUTF(scope);
                output.writeInt(copy.size());
                for (var item : copy.entrySet()) {
                    Entry e = item.getValue();
                    output.writeUTF(item.getKey());
                    output.write(e.key);
                    output.writeInt(e.output == null ? 0 : e.output.length);
                    if (e.output != null) output.write(e.output);
                    output.writeUTF(e.session);
                }
                output.flush();
                stream.write(hash.digest());
            }
            if (Files.size(tmp) <= MAX) Files.move(tmp, file, StandardCopyOption.ATOMIC_MOVE, StandardCopyOption.REPLACE_EXISTING);
        } finally { Files.deleteIfExists(tmp); }
    }
}
