package com.wenjinglabs.opencorebench.adaptive;
import java.io.IOException;
import java.net.URI;
public class PolicyOracle {
    interface Test {void run() throws IOException;}
    static int count;
    static void reject(Test t) throws Exception{
        try {t.run();} catch(IOException e){count++;return;}
        throw new AssertionError("expected rejection");
    }
    static void ok(boolean cond) {if(!cond)throw new AssertionError();count++;}
    public static void main(String[] args) throws Exception {
        for(String s:new String[]{
            "", "http://a.example", "file:///sdcard/x.apk", "//example.org/x", "https://", "https:///x",
            "https://user@a.example", "https://user:pass@a.example",
            "https://a.example#other", "https://a.example?token=private", "https://a.example:0", "https://a.example:65536", "https://a.example:",
            "https://a.example./x\n", " https://a.example", "https://a.example ",
            "https://a.example\\evil/x", "https://a.example%00/x", "https://a.example%2f@evil.example/x",
            "https://<not-a-host>", "https://a.example/☃", "https://a.example/-\u0000"
        }) reject(()->UpdatePolicy.https(s));
        URI base=UpdatePolicy.https("HTTPS://A.example:443/man.json");
        for(String v:new String[]{
            "http://a.example/x.apk", "https://a.example:444/x.apk", "https://evil.example/x.apk",
            "https://a.example.evil.example/x.apk", "https://a.example@evil.example/x.apk",
            "https://evil.example@a.example/x.apk", "https://a.example./x.apk", "/other.apk"
        }) reject(()->UpdatePolicy.apk(base,v));
        ok(UpdatePolicy.apk(base,"https://a.example/x.apk").getPath().equals("/x.apk"));
        ok(UpdatePolicy.origin(UpdatePolicy.https("https://[::1]:443/data")).equals("https://[::1]"));
        String digest="F0123456789abcdeF0123456789abcdeF0123456789abcdeF0123456789abcde";
        ok(UpdatePolicy.digest(digest).equals(digest.toLowerCase(java.util.Locale.ROOT)));
        for(String s:new String[]{"","g".repeat(64),"a".repeat(63),"a".repeat(65)," a".repeat(32)})reject(()->UpdatePolicy.digest(s));
        for(String s:new String[]{"", " 1", "1 ", "+1", "-1", "01","0","1.0", "1e0", "NaN", "Infinity", "2147483648", "4294967296", "5110"})
            reject(()->UpdatePolicy.positiveInt(s,511));
        ok(UpdatePolicy.positiveInt("511",511)==511);
        ok(UpdatePolicy.positiveInt("2147483647",Integer.MAX_VALUE)==Integer.MAX_VALUE);
        UpdatePolicy.canApply(9,1,1,9,1,1);
        reject(()->UpdatePolicy.canApply(9,1,1,8,1,1));
        reject(()->UpdatePolicy.canApply(9,1,1,9,2,1));
        reject(()->UpdatePolicy.canApply(1,1,1,2,0,1));
        reject(()->UpdatePolicy.canApply(1,1,1,2,512,1));
        reject(()->UpdatePolicy.canApply(1,1,1,2,1,5));
        reject(()->UpdatePolicy.checkVersion(2,2,2));
        reject(()->UpdatePolicy.checkVersion(2,3,4));
        reject(()->UpdatePolicy.checkVersion(2,3,2));
        UpdatePolicy.checkVersion(2,3,3);
        System.out.println("pure release policy checks "+count);
    }
}
