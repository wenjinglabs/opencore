package com.wenjinglabs.opencorebench.adaptive;

import android.content.Context;
import android.content.SharedPreferences;
import android.security.keystore.KeyGenParameterSpec;
import android.security.keystore.KeyProperties;
import android.util.Base64;
import java.io.*;
import java.net.*;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.StandardCopyOption;
import java.security.KeyStore;
import java.util.*;
import javax.crypto.*;
import javax.crypto.spec.GCMParameterSpec;
import javax.net.ssl.HttpsURLConnection;
import org.json.*;

/** Explicit reports only. No listeners, scheduler, default host, data collection or device identifier. */
public final class ReportClient {
    private ReportClient() {}
    private static final int MAX=128*1024, RECORD_MAX=MAX+4096, COUNT=16;
    private static final String KEY="opencore.report.endpoint.v1", PREF="opencore.report.auth.v1";
    private static final Object DISK=new Object(), SEND=new Object();
    private static final String[] IDS=("topk_shuffled topk_descending topk_ascending topk_late_break topk_runs "
            +"topk_early_break topk_small_random topk_wide_shuffled topk_wide_descending").split(" ");
    private static final Set<String> ORDERS=new HashSet<>(Arrays.asList("ABC","ACB","BAC","BCA","CAB","CBA"));
    private static byte[] bytes(String s){return s.getBytes(StandardCharsets.UTF_8);}
    private static void require(boolean b)throws IOException{
        if(!b)throw new IOException("报告结构、配置或有效性验证失败");
    }
    public static String validateEndpoint(String input)throws IOException{
        try{
            String s=input.trim();
            URI u=new URI(s);
            if(s.length()>2048||!"https".equalsIgnoreCase(u.getScheme())||u.getRawUserInfo()!=null||
               u.getHost()==null||u.getRawFragment()!=null||u.getRawQuery()!=null||u.getPort()==0||
               u.getPort()>65535||u.getRawAuthority().endsWith(":")) throw new IllegalArgumentException();
            String path=u.getRawPath();
            if(path.isEmpty())path="/";
            if(!path.matches("/[A-Za-z0-9/_.~-]*")||path.contains("//")||Arrays.asList(path.split("/",-1)).contains(".")||Arrays.asList(path.split("/",-1)).contains(".."))
                throw new IllegalArgumentException();
            String host=u.getHost().toLowerCase(Locale.ROOT);
            if(host.contains("%"))throw new IllegalArgumentException();
            return new URI("https",null,host,u.getPort()==443?-1:u.getPort(),path,null,null).toASCIIString();
        }catch(Exception e){throw new IOException("请输入完整 HTTPS 上报地址，不含账号、查询参数或片段");}
    }
    private static SharedPreferences prefs(Context c){return c.getSharedPreferences(PREF,Context.MODE_PRIVATE);}
    private static SecretKey secret(boolean create)throws Exception{
        KeyStore k=KeyStore.getInstance("AndroidKeyStore"); k.load(null);
        if(k.containsAlias(KEY))return (SecretKey)k.getKey(KEY,null);
        if(!create)throw new IOException();
        KeyGenerator g=KeyGenerator.getInstance(KeyProperties.KEY_ALGORITHM_AES,"AndroidKeyStore");
        g.init(new KeyGenParameterSpec.Builder(KEY,KeyProperties.PURPOSE_ENCRYPT|KeyProperties.PURPOSE_DECRYPT)
             .setBlockModes(KeyProperties.BLOCK_MODE_GCM).setEncryptionPaddings(KeyProperties.ENCRYPTION_PADDING_NONE)
             .setKeySize(256).build());
        return g.generateKey();
    }
    public static synchronized void setAuth(Context c,String endpoint,String token)throws IOException{
        if(token==null||token.isEmpty()){
            if(!prefs(c).edit().clear().commit())throw new IOException("清除令牌失败");
            return;
        }
        String url=validateEndpoint(endpoint);
        if(!token.matches("[A-Za-z0-9._~+/=-]{1,1024}"))throw new IOException("令牌格式无效");
        try{
            Cipher f=Cipher.getInstance("AES/GCM/NoPadding");
            f.init(Cipher.ENCRYPT_MODE,secret(true)); f.updateAAD(bytes(url));
            String ct=Base64.encodeToString(f.doFinal(bytes(token)),Base64.NO_WRAP);
            if(!prefs(c).edit().clear().putString("url",url).putString("iv",Base64.encodeToString(f.getIV(),Base64.NO_WRAP))
                    .putString("ciphertext",ct).commit())throw new IOException();
        }catch(Exception e){throw new IOException("无法安全保存令牌");}
    }
    private static synchronized String tokenFor(Context c,String url)throws IOException{
        try{
            SharedPreferences p=prefs(c); if(!url.equals(p.getString("url","")))return "";
            Cipher f=Cipher.getInstance("AES/GCM/NoPadding");
            f.init(Cipher.DECRYPT_MODE,secret(false),new GCMParameterSpec(128,Base64.decode(p.getString("iv",""),Base64.NO_WRAP)));
            f.updateAAD(bytes(url));
            return new String(f.doFinal(Base64.decode(p.getString("ciphertext",""),Base64.NO_WRAP)),StandardCharsets.UTF_8);
        }catch(Exception e){throw new IOException("已保存令牌不可用，请重新填写");}
    }

    private static void exact(JSONObject o,String keys)throws Exception{
        String[] k=keys.split(" ");require(o.length()==k.length);for(String s:k)require(o.has(s));
    }
    private static long num(JSONObject o,String k,long min,long max)throws Exception{
        Object n=o.get(k);require(n instanceof Integer||n instanceof Long);
        long v=((Number)n).longValue();require(v>=min&&v<=max);return v;
    }
    private static String str(JSONObject o,String k,int max)throws Exception{
        Object s=o.get(k);require(s instanceof String);String v=(String)s;
        require(!v.isEmpty()&&v.length()<=max&&!v.matches("(?s).*[\\p{Cc}].*"));return v;
    }
    /** Fail closed on unexpected fields, even inside samples; never forward arbitrary JSON. */
    static JSONObject validated(String raw)throws IOException{
        try{
            require(raw!=null&&raw.length()<=MAX&&bytes(raw).length<=MAX);
            JSONObject r=new JSONObject(raw);
            exact(r,"report_schema_version app_version report_valid interrupted_foreground profile device thermal_status_start thermal_status_end benchmark elapsed_wall_ms config_version case_mask operation_multiplier");
            require(Boolean.TRUE.equals(r.get("report_valid"))&&Boolean.FALSE.equals(r.get("interrupted_foreground")));
            num(r,"report_schema_version",2,2);require(str(r,"app_version",32).matches("[0-9A-Za-z._-]+"));
            num(r,"elapsed_wall_ms",0,86400000L);num(r,"config_version",0,Long.MAX_VALUE);
            int mask=(int)num(r,"case_mask",1,511),mult=(int)num(r,"operation_multiplier",1,4);
            String profile=str(r,"profile",5);require(profile.equals("quick")||profile.equals("full"));
            int per=profile.equals("full")?2:1;
            for(String k:new String[]{"thermal_status_start","thermal_status_end"})if(!r.isNull(k))num(r,k,0,6);
            JSONObject d=r.getJSONObject("device");
            exact(d,"manufacturer model abis android_release api_level");str(d,"manufacturer",128); str(d,"model",128);
            str(d,"android_release",64);num(d,"api_level",26,1000);
            JSONArray abi=d.getJSONArray("abis");require(abi.length()>0&&abi.length()<=16);
            for(int i=0;i<abi.length();i++)require(abi.get(i) instanceof String&&abi.getString(i).matches("[A-Za-z0-9._-]{1,32}"));
            JSONObject b=r.getJSONObject("benchmark");
            exact(b,"schema_version status profile clock upstream old_candidate adaptive_candidate results case_mask operation_multiplier");
            num(b,"schema_version",2,2); require("ok".equals(b.get("status"))&&profile.equals(b.get("profile"))&&"thread_cpu_ns".equals(b.get("clock")));
            num(b,"case_mask",mask,mask);num(b,"operation_multiplier",mult,mult);
            for(String k:new String[]{"upstream","old_candidate"})require(str(b,k,40).matches("[0-9a-f]{40}"));
            require(str(b,"adaptive_candidate",80).matches("[A-Za-z0-9._-]+"));
            JSONArray a=b.getJSONArray("results");require(a.length()==Integer.bitCount(mask));int seen=0;
            for(int i=0;i<a.length();i++){
                JSONObject row=a.getJSONObject(i);
                exact(row,"id oracle_ok output_digest_hex input_size operations room key_size_bytes samples a_scratch_capacity_bytes b_scratch_capacity_bytes c_scratch_capacity_bytes");
                int idx=Arrays.asList(IDS).indexOf(row.get("id"));require(idx>=0&&(mask&(1<<idx))!=0&&(seen&(1<<idx))==0);seen|=1<<idx;
                require(Boolean.TRUE.equals(row.get("oracle_ok"))&&str(row,"output_digest_hex",16).matches("[a-f0-9]{16}"));
                int n=idx==6?256:8192,k=idx==6?32:64,width=idx>=7?48:24;
                num(row,"input_size",n,n);num(row,"room",k,k);num(row,"key_size_bytes",width,width);num(row,"operations",12*per*mult,12*per*mult);
                for(String cap:new String[]{"a_scratch_capacity_bytes","b_scratch_capacity_bytes","c_scratch_capacity_bytes"})num(row,cap,0,Long.MAX_VALUE);
                JSONArray samples=row.getJSONArray("samples");require(samples.length()==6*per);
                Map<String,Integer> freq=new HashMap<>();
                for(int j=0;j<samples.length();j++){
                    JSONObject s=samples.getJSONObject(j);exact(s,"order a_ns b_ns c_ns");
                    String order=str(s,"order",3);require(ORDERS.contains(order));freq.put(order,freq.getOrDefault(order,0)+1);
                    for(String t:new String[]{"a_ns","b_ns","c_ns"})num(s,t,1,Long.MAX_VALUE);
                }
                for(String order:ORDERS)require(freq.getOrDefault(order,0)==per);
            }
            require(seen==mask);return r;
        }catch(Exception e){throw new IOException("仅允许当前版本生成的完整、有效且未中断的报告");}
    }

    private static File dir(Context c)throws IOException{
        File d=new File(c.getNoBackupFilesDir(),"bench-report-outbox-v1");
        if(!d.isDirectory()&&!d.mkdir()&&!d.isDirectory())throw new IOException("无法打开本地待发队列");
        return d;
    }
    private static File[] records(File d)throws IOException{
        File[] f=d.listFiles((dd,n)->n.endsWith(".json"));if(f==null)throw new IOException("无法读取本地待发队列");
        Arrays.sort(f,Comparator.comparing(File::getName));return f;
    }
    private static String read(InputStream in,int max)throws IOException{
        long started=System.nanoTime();
        try(InputStream i=in;ByteArrayOutputStream out=new ByteArrayOutputStream()){
            byte[] b=new byte[4096];int n;while((n=i.read(b))!=-1){if(System.nanoTime()-started>8_000_000_000L)throw new IOException("读取超时");if(n>max-out.size())throw new IOException("大小超出限制");out.write(b,0,n);}
            return new String(out.toByteArray(),StandardCharsets.UTF_8);
        }
    }
    private static JSONObject readRecord(File f)throws Exception{return new JSONObject(read(new FileInputStream(f),RECORD_MAX));}
    public static int pending(Context c)throws IOException{synchronized(DISK){return records(dir(c)).length;}}
    public static int discardAll(Context c)throws IOException{
        synchronized(SEND){synchronized(DISK){int n=0;for(File f:records(dir(c))){if(!f.delete())throw new IOException("未能清空队列");n++;}return n;}}
    }
    private static final class QueueFull extends IOException { QueueFull(String msg){super(msg);} }
    private static File enqueue(Context c,String u,JSONObject report)throws Exception{
        synchronized(DISK){
            File d=dir(c);File[] fs=records(d);long total=0;
            for(File f:fs){
                total+=f.length();
                try{
                    JSONObject r=readRecord(f);
                    if(u.equals(r.get("endpoint"))&&report.toString().equals(r.getJSONObject("payload").getJSONObject("report").toString()))return f;
                }catch(Exception ignored){/* A damaged entry stays for explicit cleanup. */}
            }
            if(fs.length>=COUNT)throw new QueueFull("待发队列已满（16份），本次未发送；请重试或清空");
            String id=UUID.randomUUID().toString();
            JSONObject env=new JSONObject().put("schema_version",1).put("report_id",id).put("report",report);
            require(bytes(env.toString()).length<=MAX);
            byte[] content=bytes(new JSONObject().put("endpoint",u).put("payload",env).toString());
            if(content.length>RECORD_MAX||total+content.length>COUNT*(long)RECORD_MAX)throw new QueueFull("待发队列空间已满，本次未发送；请重试或清空");
            File f=new File(d,id+".json"),tmp=new File(d,"staging.tmp");
            // All writers serialize. An interrupted staging file is never considered ready for POST.
            try{
                try(FileOutputStream out=new FileOutputStream(tmp)){out.write(content);out.getFD().sync();}
                Files.move(tmp.toPath(),f.toPath(),StandardCopyOption.ATOMIC_MOVE);
            }finally{if(tmp.exists())tmp.delete();}
            return f;
        }
    }
    private static String post(Context c,String u,File f)throws Exception{
        JSONObject rec=readRecord(f);exact(rec,"endpoint payload");
        if(!u.equals(rec.get("endpoint")))return "目标不匹配";
        JSONObject payload=rec.getJSONObject("payload");exact(payload,"schema_version report_id report");num(payload,"schema_version",1,1);
        String id=payload.getString("report_id");
        require(UUID.fromString(id).version()==4&&f.getName().equals(id+".json"));
        validated(payload.getJSONObject("report").toString());
        byte[] body=bytes(payload.toString());require(body.length<=MAX);
        String token=tokenFor(c,u);
        HttpsURLConnection conn=(HttpsURLConnection)new URL(u).openConnection();
        try{
            conn.setConnectTimeout(5000);conn.setReadTimeout(8000);conn.setInstanceFollowRedirects(false);
            conn.setUseCaches(false);conn.setRequestMethod("POST");conn.setDoOutput(true);
            conn.setRequestProperty("Content-Type","application/json; charset=utf-8");conn.setRequestProperty("Idempotency-Key",id);
            if(!token.isEmpty())conn.setRequestProperty("Authorization","Bearer "+token);
            conn.setFixedLengthStreamingMode(body.length);
            try(OutputStream out=conn.getOutputStream()){out.write(body);}
            int code=conn.getResponseCode();
            if(code!=200&&code!=201)return "HTTP "+code;
            JSONObject ack=new JSONObject(read(conn.getInputStream(),4096));
            if(!id.equals(ack.opt("report_id"))||!(code==201?"stored":"duplicate").equals(ack.opt("status")))return "服务未确认接收";
            synchronized(DISK){if(!f.delete())return "服务已确认，但本地仍待清理";}
            return null;
        }finally{conn.disconnect();}
    }
    public static String submit(Context c,String endpoint,String raw)throws IOException{
        String u=validateEndpoint(endpoint);JSONObject report=validated(raw);
        synchronized(SEND){
            File f;try{f=enqueue(c,u,report);}catch(QueueFull q){return q.getMessage();}catch(IOException e){throw e;}catch(Exception e){throw new IOException("报告未能写入队列");}
            try{String why=post(c,u,f);return why==null?"报告已确认接收":"已保留待发报告："+why;}
            catch(Exception e){return "尚未确认接收，报告已保留；请检查网络、地址或令牌后重试";}
        }
    }
    public static String retry(Context c,String endpoint)throws IOException{
        String u=validateEndpoint(endpoint);int ok=0,other=0;String stopped="";
        synchronized(SEND){
            File[] fs;synchronized(DISK){fs=records(dir(c));}
            for(File f:fs){
                try{
                    if(!u.equals(readRecord(f).get("endpoint"))){other++;continue;}
                    String why=post(c,u,f);if(why!=null){stopped="；未确认："+why;break;}ok++;
                }catch(Exception e){stopped="；未确认，请检查网络、设置或清空损坏记录";break;}
            }
        }
        return "本次确认 "+ok+" 份，待发 "+pending(c)+" 份"+(other>0?"（保留其他地址的记录）":"")+stopped;
    }
}
