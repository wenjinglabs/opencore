import io.opencore.launcher.preview.PreviewTransport;
public final class TransportPolicyTest {
    private static void need(boolean b) { if (!b) throw new AssertionError(); }
    public static void main(String[] args) {
        String route="/v1/launcher-preview/events";
        String[] ok={"https://example.com"+route,"https://example.com:443"+route,
                     "https://worker.example.workers.dev"+route};
        String[] bad={null,"","http://example.com"+route,"https://example.com",
            "https://example.com"+route+"?token=test","https://example.com"+route+"#frag",
            "https://user:secret@example.com"+route,"https://example.com:444"+route,
            " https://example.com"+route,"https://example.com"+route+"/",
            "https://example.com/v1/launcher-preview/%65vents","https:///v1/launcher-preview/events",
            "https://example.com/foo/../v1/launcher-preview/events","file:///tmp/report",
            "https://example.com\\evil"+route,"https://example.com:bad"+route};
        for(String s:ok) need(PreviewTransport.isValidEndpoint(s));
        for(String s:bad) need(!PreviewTransport.isValidEndpoint(s));
        System.out.println("PASS "+ok.length+" permitted endpoint shapes and "+bad.length+" rejected endpoint shapes; no HTTPS request made");
    }
}
