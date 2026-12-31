package com.wenjinglabs.opencorebench.adaptive;

import android.app.Activity;
import android.content.ClipData;
import android.content.ComponentName;
import android.content.Context;
import android.content.Intent;
import android.content.SharedPreferences;
import android.content.pm.PackageInfo;
import android.content.pm.ResolveInfo;
import android.content.pm.ApplicationInfo;
import android.content.pm.PackageManager;
import android.content.pm.Signature;
import android.net.Uri;
import android.os.Build;
import android.os.SystemClock;
import android.provider.Settings;
import android.util.JsonReader;
import android.util.JsonToken;

import java.io.ByteArrayOutputStream;
import java.io.File;
import java.io.FileInputStream;
import java.io.FileOutputStream;
import java.io.IOException;
import java.io.InputStream;
import java.io.OutputStream;
import java.io.StringReader;
import java.net.URI;
import java.nio.ByteBuffer;
import java.nio.charset.CharacterCodingException;
import java.nio.charset.StandardCharsets;
import java.security.MessageDigest;
import java.security.NoSuchAlgorithmException;
import java.util.HashSet;
import java.util.Map;
import java.util.Set;
import javax.net.ssl.HttpsURLConnection;

@SuppressWarnings("deprecation")
public final class UpdateClient {
    private UpdateClient() {}
    private static final String HOT = "bench.hot.v1", STAGE = "bench.apk.v1";
    private static final int MANIFEST_LIMIT = 16 * 1024, APK_LIMIT = 32 * 1024 * 1024;
    public static final class Config {
        public final int version, caseMask, multiplier;
        private Config(int v, int m, int w) { version=v; caseMask=m; multiplier=w; }
    }
    public static final class Plan {
        public final int configVersion, caseMask, multiplier, latestVersion;
        public final boolean hasApk;
        public final String manifestUrl, origin, apkSha256;
        private final URI apkUri;
        private Plan(URI source, int v, int mask, int weight, int latest, URI apk, String hash) {
            manifestUrl=source.toASCIIString(); origin=UpdatePolicy.origin(source);
            configVersion=v; caseMask=mask; multiplier=weight; latestVersion=latest;
            apkUri=apk; apkSha256=hash; hasApk=apk!=null;
        }
    }
    public static void validateManifestUrl(String url) throws IOException { UpdatePolicy.https(url); }
    public static Config current(Context c) {
        SharedPreferences p=c.getSharedPreferences(HOT, Context.MODE_PRIVATE);
        Map<String,?> snapshot=p.getAll();
        Object v=snapshot.get("version"),m=snapshot.get("mask"),w=snapshot.get("multiplier");
        if(v instanceof Integer && m instanceof Integer && w instanceof Integer &&
           (Integer)v>=1 && (Integer)m>=1 && (Integer)m<=511 && (Integer)w>=1 && (Integer)w<=4)
            return new Config((Integer)v,(Integer)m,(Integer)w);
        return new Config(0,511,1);
    }
    public static synchronized void apply(Context c, Plan p) throws IOException {
        Config old=current(c);
        UpdatePolicy.canApply(old.version,old.caseMask,old.multiplier,p.configVersion,p.caseMask,p.multiplier);
        if(old.version==p.configVersion) return;
        if(!c.getSharedPreferences(HOT,Context.MODE_PRIVATE).edit().putInt("version",p.configVersion)
            .putInt("mask",p.caseMask).putInt("multiplier",p.multiplier).commit())
            throw UpdatePolicy.bad("could not persist configuration");
    }
    /** Local, explicit user action only. Manifests cannot reset their own rollback protection. */
    public static synchronized void resetConfig(Context c) throws IOException {
        if(!c.getSharedPreferences(HOT,Context.MODE_PRIVATE).edit().clear().commit())
            throw UpdatePolicy.bad("could not reset configuration");
    }
    static Plan parse(URI source, byte[] bytes) throws IOException {
        if(bytes.length>MANIFEST_LIMIT) throw UpdatePolicy.bad("manifest too large");
        final String json;
        try { json=StandardCharsets.UTF_8.newDecoder().decode(ByteBuffer.wrap(bytes)).toString(); }
        catch(CharacterCodingException e) { throw UpdatePolicy.bad("manifest is not UTF-8"); }
        int schema=0,version=0,mask=0,multiplier=0,latest=0;
        String apk=null, hash=null;
        Set<String> seen=new HashSet<>();
        try(JsonReader r=new JsonReader(new StringReader(json))) {
            r.setLenient(false);
            r.beginObject();
            while(r.hasNext()) {
                String key=r.nextName();
                if(!seen.add(key)) throw UpdatePolicy.bad("duplicate update field");
                switch(key) {
                case "schema_version": schema=number(r,1); break;
                case "config_version": version=number(r,Integer.MAX_VALUE); break;
                case "case_mask": mask=number(r,511); break;
                case "work_multiplier": multiplier=number(r,4); break;
                case "latest_version_code": latest=number(r,Integer.MAX_VALUE); break;
                case "apk_url": apk=string(r); break;
                case "apk_sha256": hash=string(r); break;
                default: throw UpdatePolicy.bad("unknown update field");
                }
            }
            r.endObject();
            if(r.peek()!=JsonToken.END_DOCUMENT || schema!=1 || version==0 || mask==0 || multiplier==0 ||
                latest==0 || (apk==null)!=(hash==null)) throw UpdatePolicy.bad("incomplete update manifest");
        } catch(IllegalStateException | NumberFormatException e) { throw UpdatePolicy.bad("invalid update manifest"); }
        return new Plan(source,version,mask,multiplier,latest,
                apk==null?null:UpdatePolicy.apk(source,apk),hash==null?null:UpdatePolicy.digest(hash));
    }
    private static int number(JsonReader r,int max) throws IOException {
        if(r.peek()!=JsonToken.NUMBER) throw UpdatePolicy.bad("expected JSON integer");
        return UpdatePolicy.positiveInt(r.nextString(),max);
    }
    private static String string(JsonReader r) throws IOException {
        if(r.peek()!=JsonToken.STRING) throw UpdatePolicy.bad("expected JSON string");
        return r.nextString();
    }
    public static Plan check(String url) throws IOException {
        URI source=UpdatePolicy.https(url);
        ByteArrayOutputStream out=new ByteArrayOutputStream();
        fetch(source,out,null,MANIFEST_LIMIT,15000);
        return parse(source,out.toByteArray());
    }
    private static void fetch(URI u, OutputStream out, MessageDigest digest, int cap, long budget) throws IOException {
        long start=SystemClock.elapsedRealtime();
        HttpsURLConnection conn=(HttpsURLConnection)u.toURL().openConnection();
        conn.setInstanceFollowRedirects(false); conn.setUseCaches(false); conn.setConnectTimeout(5000);
        conn.setReadTimeout(5000); conn.setRequestProperty("Accept-Encoding","identity");
        try {
            if(conn.getResponseCode()!=200) throw UpdatePolicy.bad("unexpected HTTP response");
            String encoding=conn.getContentEncoding();
            if(encoding!=null && !"identity".equalsIgnoreCase(encoding)) throw UpdatePolicy.bad("encoded response rejected");
            long advertised=conn.getContentLengthLong();
            if(advertised>cap || advertised==0) throw UpdatePolicy.bad("invalid response length");
            int total=0; byte[] b=new byte[8192];
            try(InputStream in=conn.getInputStream()) {
                while(true) {
                    if(SystemClock.elapsedRealtime()-start>=budget || Thread.currentThread().isInterrupted())
                        throw UpdatePolicy.bad("update transfer timed out");
                    int n=in.read(b); if(n<0) break; if(n==0) continue;
                    if(n>cap-total) throw UpdatePolicy.bad("update response too large");
                    out.write(b,0,n); if(digest!=null) digest.update(b,0,n); total+=n;
                }
            }
            if(SystemClock.elapsedRealtime()-start>=budget || total==0 || advertised>=0 && total!=advertised)
                throw UpdatePolicy.bad("incomplete update response");
        } finally { conn.disconnect(); }
    }
    static String hex(byte[] raw) {
        char[] digits="0123456789abcdef".toCharArray(), chars=new char[raw.length*2];
        for(int i=0;i<raw.length;i++){int v=raw[i]&255; chars[2*i]=digits[v>>>4]; chars[2*i+1]=digits[v&15];}
        return new String(chars);
    }
    static MessageDigest sha() {
        try { return MessageDigest.getInstance("SHA-256"); }
        catch(NoSuchAlgorithmException impossible) { throw new AssertionError(impossible); }
    }
    private static int sigFlags() { return Build.VERSION.SDK_INT>=28?PackageManager.GET_SIGNING_CERTIFICATES:PackageManager.GET_SIGNATURES; }
    private static long version(PackageInfo p) { return Build.VERSION.SDK_INT>=28?p.getLongVersionCode():p.versionCode; }
    private static PackageInfo ours(Context c) throws IOException {
        try { return c.getPackageManager().getPackageInfo(c.getPackageName(),sigFlags()); }
        catch(PackageManager.NameNotFoundException e) { throw UpdatePolicy.bad("installed package not found"); }
    }
    public static long currentVersion(Context c) throws IOException { return version(ours(c)); }
    private static Set<String> signers(PackageInfo p) throws IOException {
        Signature[] sigs=Build.VERSION.SDK_INT>=28 ? (p.signingInfo==null?null:p.signingInfo.getApkContentsSigners()) : p.signatures;
        if(sigs==null || sigs.length==0) throw UpdatePolicy.bad("missing signing certificate");
        Set<String> set=new HashSet<>();
        for(Signature s:sigs) {
            if(s==null || s.toByteArray().length==0 || !set.add(hex(sha().digest(s.toByteArray()))))
                throw UpdatePolicy.bad("invalid signing certificate");
        }
        return set;
    }
    private static void verifyPackage(Context c, Plan p, File f) throws IOException {
        PackageInfo installed=ours(c), archive=c.getPackageManager().getPackageArchiveInfo(f.getAbsolutePath(),sigFlags());
        if(archive==null || !c.getPackageName().equals(archive.packageName)) throw UpdatePolicy.bad("different or invalid APK package");
        UpdatePolicy.checkVersion(version(installed),p.latestVersion,version(archive));
        if(!signers(installed).equals(signers(archive))) throw UpdatePolicy.bad("different APK signing identities");
    }
    static File stageDir(Context c) { return new File(c.getCacheDir(),"bench-update-v1"); }
    private static String filename(String hash) { return hash+".apk"; }
    private static void verifyDigest(File f, String expected) throws IOException {
        if(!f.isFile() || f.length()<1 || f.length()>APK_LIMIT) throw UpdatePolicy.bad("invalid staged file");
        MessageDigest md=sha();
        try(InputStream in=new FileInputStream(f)) {
            byte[] buffer=new byte[16384]; int total=0,n;
            while((n=in.read(buffer))!=-1) {
                if(n>APK_LIMIT-total) throw UpdatePolicy.bad("installed file too large");
                total+=n; md.update(buffer,0,n);
            }
        }
        if(!expected.equals(hex(md.digest()))) throw UpdatePolicy.bad("APK digest mismatch");
    }
    static File published(Context c, String hash) throws IOException {
        if(hash==null || !hash.matches("[a-f0-9]{64}") ||
           !hash.equals(c.getSharedPreferences(STAGE,0).getString("sha",""))) throw UpdatePolicy.bad("APK unavailable");
        File dir=stageDir(c).getCanonicalFile();
        File file=new File(dir,filename(hash)).getCanonicalFile();
        if(!dir.equals(file.getParentFile()) || !filename(hash).equals(file.getName()) ||
            !file.isFile() || file.length()<1 || file.length()>APK_LIMIT)
            throw UpdatePolicy.bad("APK staging unavailable");
        return file;
    }
    // Network, storage and PackageManager calls: invoke on a worker, never in benchmark timings.
    public static synchronized void download(Context c, Plan plan) throws IOException {
        if(!plan.hasApk || plan.latestVersion<=currentVersion(c)) throw UpdatePolicy.bad("no newer APK");
        File dir=stageDir(c);
        if(!dir.isDirectory() && !dir.mkdirs()) throw UpdatePolicy.bad("cannot create private staging directory");
        File target=new File(dir,filename(plan.apkSha256));
        // Delete leftovers from an interrupted download, preserving only the currently verified artifact.
        String active=c.getSharedPreferences(STAGE,0).getString("sha","");
        File[] files=dir.listFiles();
        if(files!=null) for(File f:files)
            if(!f.equals(target) && !f.getName().equals(filename(active))) f.delete();
        boolean reusable=false;
        if(target.isFile()) {
            try {
                verifyDigest(target,plan.apkSha256); verifyPackage(c,plan,target); reusable=true;
            } catch(IOException invalid) {
                if(!target.delete()) throw UpdatePolicy.bad("cannot discard invalid staged APK");
                if(plan.apkSha256.equals(active) && !c.getSharedPreferences(STAGE,0).edit().remove("sha").commit())
                    throw UpdatePolicy.bad("cannot invalidate cached APK");
            }
        }
        if(!reusable) {
            File temp=File.createTempFile("incoming-",".apk",dir);
            try {
                MessageDigest md=sha();
                try(FileOutputStream out=new FileOutputStream(temp)) {
                    fetch(plan.apkUri,out,md,APK_LIMIT,90000); out.getFD().sync();
                }
                if(!plan.apkSha256.equals(hex(md.digest()))) throw UpdatePolicy.bad("APK digest mismatch");
                verifyPackage(c,plan,temp);
                if(!temp.setReadOnly() || !temp.renameTo(target)) throw UpdatePolicy.bad("cannot finalize staged APK");
            } finally { temp.delete(); }
        }
        if(!c.getSharedPreferences(STAGE,0).edit().putString("sha",plan.apkSha256).commit())
            throw UpdatePolicy.bad("cannot record verified APK");
        // Already-open read descriptors survive unlink. Future opens can address only the current digest.
        if(!plan.apkSha256.equals(active) && active.matches("[a-f0-9]{64}")) new File(dir,filename(active)).delete();
    }
    /** Call on a worker ONLY after the user elects to install. Caller launches the intent from the foreground. */
    public static synchronized Intent prepareInstaller(Context c, Plan plan) throws IOException {
        if(!c.getPackageManager().canRequestPackageInstalls()) throw UpdatePolicy.bad("installation permission required");
        if(!plan.hasApk) throw UpdatePolicy.bad("no newer APK");
        File file=published(c,plan.apkSha256);
        verifyDigest(file,plan.apkSha256); verifyPackage(c,plan,file);
        Uri uri=new Uri.Builder().scheme("content").authority(c.getPackageName()+".updatefiles")
            .appendPath("verified").appendPath(filename(plan.apkSha256)).build();
        Intent intent=new Intent(Intent.ACTION_INSTALL_PACKAGE,uri);
        intent.setClipData(ClipData.newRawUri("OpenCore update",uri));
        intent.addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION);
        // APK grants must not go to a third-party intent handler or a generic chooser.
        // The manifest exposes this one intent for package visibility on API 30+.
        for(ResolveInfo r:c.getPackageManager().queryIntentActivities(intent,
                PackageManager.MATCH_SYSTEM_ONLY | PackageManager.MATCH_DEFAULT_ONLY)) {
            if(r.activityInfo!=null && r.activityInfo.exported && r.activityInfo.applicationInfo!=null &&
               (r.activityInfo.applicationInfo.flags & (ApplicationInfo.FLAG_SYSTEM|ApplicationInfo.FLAG_UPDATED_SYSTEM_APP))!=0) {
                intent.setComponent(new ComponentName(r.activityInfo.packageName,r.activityInfo.name));
                return intent;
            }
        }
        throw UpdatePolicy.bad("system package installer unavailable");
    }
    public static void openInstallerPermission(Activity a) {
        a.startActivity(new Intent(Settings.ACTION_MANAGE_UNKNOWN_APP_SOURCES,Uri.parse("package:"+a.getPackageName())));
    }
}
