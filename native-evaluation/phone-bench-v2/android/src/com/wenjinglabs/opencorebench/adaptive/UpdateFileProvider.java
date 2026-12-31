package com.wenjinglabs.opencorebench.adaptive;

import android.content.ContentProvider;
import android.content.ContentValues;
import android.content.Context;
import android.database.Cursor;
import android.database.MatrixCursor;
import android.net.Uri;
import android.os.ParcelFileDescriptor;
import android.provider.OpenableColumns;
import java.io.File;
import java.io.FileNotFoundException;
import java.io.IOException;

/** Exposes one digest-addressed, verified APK to the system installer via a temporary read grant. */
public final class UpdateFileProvider extends ContentProvider {
    private static final String START="/verified/", TYPE="application/vnd.android.package-archive";
    @Override public boolean onCreate() { return true; }
    private File resolve(Uri u) throws FileNotFoundException {
        Context c=getContext();
        if(c==null || u==null || !"content".equals(u.getScheme()) ||
           !(c.getPackageName()+".updatefiles").equals(u.getEncodedAuthority()) ||
           u.getEncodedQuery()!=null || u.getEncodedFragment()!=null) throw new FileNotFoundException();
        String path=u.getEncodedPath();
        if(path==null || !path.matches("/verified/[a-f0-9]{64}\\.apk")) throw new FileNotFoundException();
        try { return UpdateClient.published(c,path.substring(START.length(), START.length()+64)); }
        catch(IOException ex) { throw new FileNotFoundException(); }
    }
    @Override public ParcelFileDescriptor openFile(Uri uri, String mode) throws FileNotFoundException {
        if(!"r".equals(mode)) throw new FileNotFoundException();
        return ParcelFileDescriptor.open(resolve(uri),ParcelFileDescriptor.MODE_READ_ONLY);
    }
    @Override public String getType(Uri uri) {
        try { resolve(uri); return TYPE; } catch(FileNotFoundException ignored) { return null; }
    }
    @Override public Cursor query(Uri uri,String[] projection,String selection,String[] args,String orderBy) {
        File f;
        try { f=resolve(uri); } catch(FileNotFoundException ex) { throw new IllegalArgumentException("invalid update URI"); }
        String[] cols=projection==null?new String[]{OpenableColumns.DISPLAY_NAME,OpenableColumns.SIZE}:projection;
        MatrixCursor out=new MatrixCursor(cols,1);
        Object[] row=new Object[cols.length];
        for(int i=0;i<cols.length;i++) {
            if(OpenableColumns.DISPLAY_NAME.equals(cols[i])) row[i]="OpenCore-update.apk";
            else if(OpenableColumns.SIZE.equals(cols[i])) row[i]=f.length();
        }
        out.addRow(row);
        return out;
    }
    @Override public Uri insert(Uri u,ContentValues v) { throw new UnsupportedOperationException("read-only"); }
    @Override public int update(Uri u,ContentValues v,String s,String[] a) { throw new UnsupportedOperationException("read-only"); }
    @Override public int delete(Uri u,String s,String[] a) { throw new UnsupportedOperationException("read-only"); }
}
