package io.opencore.game;

import java.util.ArrayList;
import static io.opencore.openbridge.GameProtocol.REUSES;

/**
 * Only the temporary uniform list in WorldRenderer#renderBlockLayers is eligible.
 * The renderer takes an independent typed array before it submits the draw pass.
 * Never pool draw lists or retain a reference to the game, a section or a buffer.
 */
final class StagingList extends ArrayList<Object> {
    private static final long serialVersionUID = 1L;
    private static final int RETAIN_LIMIT = 4096;
    private static final ThreadLocal<StagingList> spare = new ThreadLocal<>();

    static StagingList acquire() {
        StagingList result = spare.get();
        if (result == null) return new StagingList();
        spare.set(null);
        GameLoop.count(REUSES, 1);
        return result;
    }

    @Override public <T> T[] toArray(T[] dest) {
        T[] result = super.toArray(dest);
        if (size() <= RETAIN_LIMIT) {
            clear();
            spare.set(this);
        }
        return result;
    }
}
