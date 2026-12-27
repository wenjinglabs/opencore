package io.opencore.core;

import org.junit.Test;
import static org.junit.Assert.*;

public class InstallBatchTest {
    @Test public void sessionTrafficAndLogicalStageAreIndependent() {
        InstallEvent.Progress p = InstallBatch.decode("99\tPACK\t1\t6\t200\t400\t2\t150\t350\t模组.jar");
        assertEquals(99L, p.getDownloadedBytes());
        assertNull(p.getTotalBytes());
        assertEquals(InstallEvent.Phase.MODPACK, p.getPhase());
        assertEquals("模组.jar", p.getCurrentFile());
        assertEquals(2, p.getBatch().activeFiles);
        assertEquals(0.5f, p.getBatch().getFraction(), 0f);
        assertEquals(350L, p.getBatch().fileTotal);
    }
    @Test public void unknownSizesUseFileCountsAndUnmeasuredStagesDoNotGuess() {
        InstallEvent.Progress p = InstallBatch.decode("12\tGAME\t1\t4\t72\t0\t1\t0\t0\t");
        assertEquals(0.25f, p.getBatch().getFraction(), 0f);
        assertNull(p.getCurrentFile());
        assertNull(InstallBatch.decode("12\tEXTRACTING\t0\t0\t0\t0\t0\t0\t0\t").getBatch().getFraction());
        assertTrue(InstallBatch.decode("1\tPACK\t0\t1\t1\t1\t1\t1\t1\tx").getBatch().getFraction() < 1f);
        assertEquals(1f, InstallBatch.decode("1\tPACK\t1\t1\t1\t1\t0\t0\t0\t").getBatch().getFraction(), 0f);
    }
}
