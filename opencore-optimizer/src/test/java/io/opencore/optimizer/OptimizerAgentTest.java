package io.opencore.optimizer;

public final class OptimizerAgentTest {
    @org.junit.Test
    public void parsesOptionsAndAutoParallelism() {
        OptimizerConfig parsed = OptimizerConfig.parse(
            "headless=false;lwjglNoChecks=on,parallelism=auto;verbose=true;unknown=1"
        );
        org.junit.Assert.assertFalse(parsed.headless);
        org.junit.Assert.assertTrue(parsed.lwjglNoChecks);
        org.junit.Assert.assertEquals(-1, parsed.parallelism);
        org.junit.Assert.assertTrue(parsed.verbose);
        org.junit.Assert.assertEquals(4, parsed.resolvedParallelism(8));
        org.junit.Assert.assertEquals(2, parsed.resolvedParallelism(2));
        org.junit.Assert.assertEquals(0, OptimizerConfig.parse("parallelism=off").resolvedParallelism(8));
        org.junit.Assert.assertEquals(3, OptimizerConfig.parse("parallelism=3").resolvedParallelism(8));
    }
}
