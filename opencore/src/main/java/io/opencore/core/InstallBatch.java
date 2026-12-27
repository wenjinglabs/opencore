package io.opencore.core;

/** Immutable snapshot of the current install stage. Zero totals mean unknown. */
public final class InstallBatch {
    public enum Stage { CHECKING, GAME, PACK, EXTRACTING, RUNTIME }
    public final Stage stage;
    public final int completedFiles, totalFiles, activeFiles;
    public final long readyBytes, totalBytes, fileBytes, fileTotal;

    private InstallBatch(String[] row) {
        stage = Stage.valueOf(row[1]);
        completedFiles = Integer.parseInt(row[2]);
        totalFiles = Integer.parseInt(row[3]);
        readyBytes = Long.parseLong(row[4]);
        totalBytes = Long.parseLong(row[5]);
        activeFiles = Integer.parseInt(row[6]);
        fileBytes = Long.parseLong(row[7]);
        fileTotal = Long.parseLong(row[8]);
    }

    /** Fraction for this stage only. File counts are the fallback for unsized files. */
    public Float getFraction() {
        if (totalFiles == 0) return null;
        if (completedFiles == totalFiles) return 1f;
        double ratio = totalBytes > 0 ? (double) readyBytes / totalBytes : (double) completedFiles / totalFiles;
        return (float) Math.min(0.9999, Math.max(0, ratio));
    }

    static InstallEvent.Progress decode(String record) {
        String[] row = record.split("\t", 10);
        InstallBatch batch = new InstallBatch(row);
        InstallEvent.Phase phase = switch (batch.stage) {
            case GAME -> InstallEvent.Phase.LIBRARIES;
            case PACK, EXTRACTING -> InstallEvent.Phase.MODPACK;
            case RUNTIME -> InstallEvent.Phase.RUNTIME_PACK;
            case CHECKING -> InstallEvent.Phase.MANIFEST;
        };
        return new InstallEvent.Progress(phase, row[9].isEmpty() ? null : row[9],
                Long.parseLong(row[0]), null, batch);
    }
}
