package io.opencore.openbridge;

/** Runtime error reported by an openbridge provider or module. */
public class BridgeException extends RuntimeException {
    public static final String NOT_AVAILABLE = "NOT_AVAILABLE";
    public static final String PERMISSION_DENIED = "PERMISSION_DENIED";
    public static final String MODULE_MISSING = "MODULE_MISSING";
    public static final String DEVICE_UNSUPPORTED = "DEVICE_UNSUPPORTED";
    public static final String DOWNLOAD_FAILED = "DOWNLOAD_FAILED";
    public static final String INVALID_MANIFEST = "INVALID_MANIFEST";
    public static final String LOAD_FAILED = "LOAD_FAILED";
    public static final String CAPTURE_FAILED = "CAPTURE_FAILED";

    private final String code;

    public BridgeException(String code, String message) {
        super(message);
        this.code = code;
    }

    public BridgeException(String code, String message, Throwable cause) {
        super(message, cause);
        this.code = code;
    }

    public String getCode() {
        return code;
    }
}
