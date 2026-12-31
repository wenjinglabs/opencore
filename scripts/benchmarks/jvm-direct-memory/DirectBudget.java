import java.nio.ByteBuffer;
final class DirectBudget {
    static volatile int sink;
    static void makeAndDiscard() {
        var b = ByteBuffer.allocateDirect(1024 * 1024);
        b.putInt(0, 7);
        sink += b.getInt(0);
    }
    public static void main(String[] args) {
        int n = 0;
        try {
            for (; n < 12; n++) makeAndDiscard();
            System.out.println("OK allocations=" + n + " sink=" + sink);
        } catch (OutOfMemoryError oom) {
            System.out.println("FAIL allocations=" + n + ": " + oom.getMessage());
            System.exit(3);
        }
    }
}
