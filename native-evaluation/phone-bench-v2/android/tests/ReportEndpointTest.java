package com.wenjinglabs.opencorebench.adaptive;
import java.io.IOException;
/** Calls only the pure Java URI policy; the android.jar is for class linkage, not a device emulator. */
public final class ReportEndpointTest {
    public static void main(String[] args)throws Exception{
        String[][] valid={{"HTTPS://Receiver.Example:443/v1/reports","https://receiver.example/v1/reports"},
                {"https://receiver.example:8443/report","https://receiver.example:8443/report"},
                {"https://127.0.0.1","https://127.0.0.1/"},{"https://[::1]:443/test","https://[::1]/test"}};
        String[] invalid={"", "http://receiver.example/v1/reports", "file:///tmp/out", "//receiver.example/test",
                "https://user:token@receiver.example/r", "https://receiver.example/r?bearer=x", "https://receiver.example/r#tag",
                "https://receiver.example:65536/r","https://receiver.example:0/r","https://receiver.example:/r",
                "https://receiver.example/../r","https://receiver.example//r","https://receiver.example/x%2Fr",
                "https://receiver.example\\x/r","https:///r","https://receiver.example/r\nfoo"};
        for(String[] pair:valid)if(!pair[1].equals(ReportClient.validateEndpoint(pair[0])))throw new AssertionError();
        for(String url:invalid)try{ReportClient.validateEndpoint(url);throw new AssertionError();}catch(IOException expected){}
        System.out.println((valid.length+invalid.length)+" endpoint policy checks passed");
    }
}
