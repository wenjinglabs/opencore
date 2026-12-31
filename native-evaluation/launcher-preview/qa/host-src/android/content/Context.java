// JDK test-only minimal Android context shape; never included in APK.
package android.content;
import java.io.File;
public abstract class Context {
    public abstract File getNoBackupFilesDir();
    public Context getApplicationContext(){return this;}
}
