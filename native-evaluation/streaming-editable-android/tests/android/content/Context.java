// SPDX-License-Identifier: Apache-2.0
package android.content;
// Synthetic host-only JNI framework signature fixture. NEVER APK source.
public class Context {
    private final java.io.File files;
    private final Context app;
    public Context(java.io.File f) { this(f,null); }
    public Context(java.io.File f,Context app) { this.files=f;this.app=app; }
    public Context getApplicationContext(){return app==null?this:app;}
    public java.io.File getFilesDir(){return files;}
}
