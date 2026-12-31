package io.opencore.launcher.preview;
import javax.net.ssl.HttpsURLConnection;
import java.security.cert.Certificate;
import java.io.*;
import java.net.*;
import java.nio.charset.StandardCharsets;
public class TransportQA {
    static final String ID="12345678-1234-4abc-8abc-123456789abc";
    static final String URL_OK="https://unit-test.invalid/v1/launcher-preview/events";
    static final String EVENT="{\"schema_version\":1,\"event_id\":\""+ID+"\",\"kind\":\"feedback\",\"app_version\":\"0.1.0\",\"payload\":{\"category\":\"other\",\"message\":\"synthetic test\"}}";
    static String body,type;static int code,count;static Fake current;
    static class Fake extends HttpsURLConnection {
        final ByteArrayOutputStream sent=new ByteArrayOutputStream();
        Fake(URL u){super(u);}
        @Override public void connect(){throw new AssertionError("socket disabled");}
        @Override public void disconnect(){}
        @Override public boolean usingProxy(){return false;}
        @Override public String getCipherSuite(){return "MOCK";}
        @Override public Certificate[] getLocalCertificates(){return null;}
        @Override public Certificate[] getServerCertificates(){return new Certificate[0];}
        @Override public OutputStream getOutputStream(){return sent;}
        @Override public InputStream getInputStream(){return new ByteArrayInputStream(body.getBytes(StandardCharsets.UTF_8));}
        @Override public int getResponseCode(){return code;}
        @Override public String getContentType(){return type;}
    }
    static void need(boolean x,String m){if(!x)throw new AssertionError(m);}
    static void trial(int c,String ct,String data,boolean ok,boolean retry){
        code=c;type=ct;body=data;int before=count;
        PreviewTransport.Result r=PreviewTransport.submit(URL_OK,EVENT);
        need(count==before+1,"exactly one explicit request");
        need(ok==r.accepted&&retry==r.retryable,"ACK acceptance/retry "+c+" "+data.substring(0,Math.min(30,data.length())));
        need(EVENT.equals(current.sent.toString(StandardCharsets.UTF_8)),"payload changed");
        need("POST".equals(current.getRequestMethod()),"POST");
        need(!current.getInstanceFollowRedirects()&&!current.getUseCaches(),"redirect/cache");
        need(current.getConnectTimeout()==8000&&current.getReadTimeout()==8000,"time limits");
        need(current.getRequestProperty("Authorization")==null&&current.getRequestProperty("Cookie")==null,"no credentials");
    }
    static String ack(String status,String id){return "{\"status\":\""+status+"\",\"event_id\":\""+id+"\"}";}
    public static void main(String[] args)throws Exception{
        URL.setURLStreamHandlerFactory(protocol->protocol.equals("https")?new URLStreamHandler(){
            protected URLConnection openConnection(URL u){count++;return current=new Fake(u);}
        }:null);
        String[] bad={null,"","http://x.invalid/v1/launcher-preview/events","file:///v1/launcher-preview/events",
             "//x.invalid/v1/launcher-preview/events","https:///v1/launcher-preview/events",
             URL_OK+"#frag",URL_OK+"?secret=one",URL_OK+"/","https://user:secret@unit-test.invalid/v1/launcher-preview/events",
             "https://x.invalid:444/v1/launcher-preview/events","https://x.invalid:65536/v1/launcher-preview/events",
             "https://x.invalid/v1/launcher-preview/../launcher-preview/events","https://x.invalid/v1/launcher-preview/%65vents",
             " "+URL_OK,URL_OK+" ","https://x.invalid/v1/launcher-preview/events\n","https://x.invalid\\v1/launcher-preview/events"};
        for(String s:bad){need(!PreviewTransport.isValidEndpoint(s),"invalid endpoint accepted "+s);need(!PreviewTransport.submit(s,EVENT).accepted,"bad endpoint sent");}
        for(String s:new String[]{URL_OK,"https://unit-test.invalid:443/v1/launcher-preview/events","HTTPS://UNIT-TEST.INVALID/v1/launcher-preview/events"})
            need(PreviewTransport.isValidEndpoint(s),"valid endpoint "+s);
        for(String payload:new String[]{null,"","{","{\"event_id\":\"invalid\"}","a".repeat(65537)})
            need(!PreviewTransport.submit(URL_OK,payload).accepted,"bad payload accepted");
        need(count==0,"validation unexpectedly connected");
        trial(200,"application/json",ack("accepted",ID),true,false);
        trial(200,"application/json; charset=utf-8",ack("duplicate",ID),true,false);
        trial(200,"application/json",ack("accepted","00000000-0000-4000-8000-000000000000"),false,true);
        trial(200,"application/json",ack("unknown",ID),false,true);
        trial(200,"application/json","{}",false,true);
        trial(200,"text/html",ack("accepted",ID),false,true);
        trial(200,"application/json"," ".repeat(4097),false,true);
        trial(200,"application/json","{",false,true);
        for(int c:new int[]{301,302,307,308,400,409,413})trial(c,"application/json","{}",false,false);
        for(int c:new int[]{429,500,503})trial(c,"application/json","{}",false,true);
        System.out.println("PASS endpoint/payload prevalidation no connection; "+count+" mock HTTPS submissions: exact ACK, no redirects, bounded responses, retry status");
    }
}
