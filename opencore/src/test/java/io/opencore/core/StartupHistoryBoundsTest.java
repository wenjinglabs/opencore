package io.opencore.core;

import java.io.*;
import java.nio.ByteBuffer;
import java.nio.channels.SeekableByteChannel;
import java.nio.file.*;
import org.junit.Rule;
import org.junit.Test;
import org.junit.rules.TemporaryFolder;
import static io.opencore.core.StartupProgress.Phase.*;
import static org.junit.Assert.*;

public class StartupHistoryBoundsTest {
    @Rule public TemporaryFolder temp = new TemporaryFolder();

    private static final int MAX = 256 * 1024;
    private static final class FakeChannel implements SeekableByteChannel {
        final long advertised; final byte[] payload; final boolean zero; final int maxChunk;
        int cursor; int readBytes;
        FakeChannel(long advertised, byte[] payload, boolean zero) {
            this(advertised,payload,zero,Integer.MAX_VALUE);
        }
        FakeChannel(long advertised, byte[] payload, boolean zero, int maxChunk) {
            this.advertised=advertised; this.payload=payload; this.zero=zero; this.maxChunk=maxChunk;
        }
        @Override public long size() { return advertised; }
        @Override public int read(ByteBuffer dst) {
            if (zero) return 0;
            if (cursor==payload.length) return -1;
            int n=Math.min(maxChunk,Math.min(dst.remaining(),payload.length-cursor));
            dst.put(payload,cursor,n); cursor+=n; readBytes+=n; return n;
        }
        @Override public long position() { return cursor; }
        @Override public SeekableByteChannel position(long n) { throw new UnsupportedOperationException(); }
        @Override public int write(ByteBuffer src) { throw new UnsupportedOperationException(); }
        @Override public SeekableByteChannel truncate(long n) { throw new UnsupportedOperationException(); }
        @Override public boolean isOpen() { return true; }
        @Override public void close() {}
    }

    @Test public void openedReadUsesAnExactBoundEvenDuringGrowth() throws Exception {
        byte[] valid={1,2,3};
        FakeChannel stable=new FakeChannel(3,valid,false,1);
        try (DataInputStream in=StartupHistory.readBounded(stable)) {
            byte[] actual=new byte[3]; in.readFully(actual);
            assertArrayEquals(valid,actual); assertEquals(-1,in.read());
        }
        FakeChannel maxStable=new FakeChannel(MAX,new byte[MAX],false,1024);
        try (DataInputStream in=StartupHistory.readBounded(maxStable)) {
            assertEquals(MAX,in.skipBytes(MAX)); assertEquals(-1,in.read());
        }
        assertEquals(MAX,maxStable.readBytes);
        assertThrows(IOException.class,()->StartupHistory.readBounded(new FakeChannel(-1,new byte[0],false)));
        FakeChannel growth=new FakeChannel(3,new byte[MAX+100],false);
        assertThrows(IOException.class,()->StartupHistory.readBounded(growth));
        assertEquals(4,growth.readBytes);
        FakeChannel fullGrowth=new FakeChannel(MAX,new byte[MAX+100],false);
        assertThrows(IOException.class,()->StartupHistory.readBounded(fullGrowth));
        assertEquals(MAX+1,fullGrowth.readBytes);
        FakeChannel tooLarge=new FakeChannel(MAX+1,new byte[0],false);
        assertThrows(IOException.class,()->StartupHistory.readBounded(tooLarge));
        assertEquals(0,tooLarge.readBytes);
        assertThrows(IOException.class,()->StartupHistory.readBounded(new FakeChannel(4,valid,false)));
        assertThrows(IOException.class,()->StartupHistory.readBounded(new FakeChannel(3,valid,true)));
    }

    @Test public void lastRejectsTrailingAndOversizedOrLinkedFile() throws Exception {
        File root=temp.getRoot();
        File dir=temp.newFolder("opencore","startup");
        Path latest=dir.toPath().resolve("demo.last");
        byte[] valid=StartupHistory.encode(new StartupProgress(CHECKING));
        Files.write(latest,valid);
        assertEquals(CHECKING,StartupHistory.last(root,"demo").phase);
        Files.write(latest,new byte[]{0},StandardOpenOption.APPEND);
        assertNull(StartupHistory.last(root,"demo"));
        Files.write(latest,new byte[MAX+1]);
        assertNull(StartupHistory.last(root,"demo"));
        Path other=temp.newFile("outside-last").toPath();
        Files.write(other,valid);
        Files.delete(latest);
        Files.createSymbolicLink(latest,other);
        assertNull(StartupHistory.last(root,"demo"));
        assertArrayEquals(valid,Files.readAllBytes(other));
    }

    @Test public void decodeRejectsDuplicatePhaseInAnOtherwiseReadableRecord() throws Exception {
        ByteArrayOutputStream bytes=new ByteArrayOutputStream();
        try (DataOutputStream out=new DataOutputStream(bytes)) {
            out.writeInt(0x4f435303);
            out.writeUTF(JVM.name());out.writeInt(0);out.writeInt(0);
            out.writeLong(10);out.writeLong(5);out.writeLong(0);out.writeLong(-1);
            out.writeInt(0);out.writeBoolean(false);
            out.writeByte(2);
            out.writeUTF(JVM.name());out.writeLong(5);
            out.writeUTF(JVM.name());out.writeLong(4);
            out.writeBoolean(false);out.writeByte(0);
        }
        assertNull(StartupHistory.decode(bytes.toByteArray()));
    }

    @Test public void etaRejectsTrailingDataWithoutLosingValidHistoryBehavior() throws Exception {
        StartupOptions options=StartupOptions.DEFAULT;
        File root=temp.getRoot();
        StartupHistory history=new StartupHistory(root,"demo",null,options);
        history.load();
        java.util.EnumMap<StartupProgress.Phase,Long> times=new java.util.EnumMap<>(StartupProgress.Phase.class);
        times.put(JVM,10L);times.put(READY,0L);
        history.learn(new StartupProgress(READY,0,0,10,0,0,-1,0,false,null,
                java.util.Collections.emptyList(),times));
        StartupHistory valid=new StartupHistory(root,"demo",null,options);
        valid.load();assertEquals(1,valid.samples());
        Path eta=root.toPath().resolve("opencore/startup/demo.eta");
        Files.write(eta,new byte[]{0},StandardOpenOption.APPEND);
        StartupHistory invalid=new StartupHistory(root,"demo",null,options);
        invalid.load();assertEquals(0,invalid.samples());
    }
    private static byte[] legacyProgress(int format) throws IOException {
        ByteArrayOutputStream bytes=new ByteArrayOutputStream();
        try (DataOutputStream out=new DataOutputStream(bytes)) {
            out.writeInt(format);
            out.writeUTF(MIXINS.name());out.writeInt(1);out.writeInt(0);
            out.writeLong(10);out.writeLong(5);out.writeLong(0);out.writeLong(-1);
            out.writeInt(0);out.writeBoolean(false);
            out.writeByte(1);out.writeUTF(MIXINS.name());out.writeLong(5);
            out.writeBoolean(true);out.writeUTF("CLASS");out.writeUTF("legacy.Test");out.writeUTF("Test");
            out.writeLong(3);out.writeLong(-1);out.writeUTF(MIXINS.name());out.writeInt(1);out.writeInt(0);
            if(format==0x4f435302){out.writeBoolean(true);out.writeUTF("legacy.Mapped");}
            out.writeByte(0);
        }
        return bytes.toByteArray();
    }

    @Test public void validOldRecordVersionsRemainReadable() throws Exception {
        File root=temp.getRoot();
        Path latest=temp.newFolder("opencore","startup").toPath().resolve("demo.last");
        for(int format:new int[]{0x4f435301,0x4f435302}) {
            byte[] bytes=legacyProgress(format);
            StartupProgress decoded=StartupHistory.decode(bytes);
            assertNotNull(decoded);assertEquals(MIXINS,decoded.phase);
            assertEquals("legacy.Test",decoded.task.id);
            assertEquals(format==0x4f435302?"legacy.Mapped":null,decoded.task.mappedClassName);
            Files.write(latest,bytes);
            assertNotNull(StartupHistory.last(root,"demo"));
        }
    }

    @Test public void etaDuplicateSecondRunDoesNotRetainFirstRun() throws Exception {
        StartupOptions options=StartupOptions.DEFAULT;
        File root=temp.getRoot();
        StartupHistory history=new StartupHistory(root,"demo",null,options);
        history.load();
        java.util.EnumMap<StartupProgress.Phase,Long> times=new java.util.EnumMap<>(StartupProgress.Phase.class);
        times.put(JVM,10L);times.put(READY,0L);
        history.learn(new StartupProgress(READY,0,0,10,0,0,-1,0,false,null,
                java.util.Collections.emptyList(),times));
        Path eta=root.toPath().resolve("opencore/startup/demo.eta");
        byte[] first=Files.readAllBytes(eta);
        assertEquals(1,first[36]);first[36]=2;
        ByteArrayOutputStream bytes=new ByteArrayOutputStream();
        bytes.write(first);
        try(DataOutputStream out=new DataOutputStream(bytes)) {
            out.writeByte(2);out.writeUTF(JVM.name());out.writeLong(9);
            out.writeUTF(JVM.name());out.writeLong(8);
        }
        Files.write(eta,bytes.toByteArray());
        StartupHistory invalid=new StartupHistory(root,"demo",null,options);
        invalid.load();assertEquals(0,invalid.samples());
    }
}
