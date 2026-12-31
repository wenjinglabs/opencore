final class Request {
    static volatile byte[][] keep;
    public static void main(String[] args) {
        byte[][] live = new byte[64][];
        for (int i = 0; i < live.length; i++) {
            live[i] = new byte[128*1024]; live[i][0]=(byte)i;
        }
        keep = live;
        System.out.println("request.begin");
        System.gc();
        System.out.println("request.end bytes=" + live.length * live[0].length);
    }
}
