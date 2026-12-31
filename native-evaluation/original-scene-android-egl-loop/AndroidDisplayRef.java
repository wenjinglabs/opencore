// SPDX-License-Identifier: Apache-2.0
package io.opencore.voxelpreview;

/** Android META-EGL balances successful initialize references. Never infer
 * ownership from a failed/throwing operation and never retry unknown release. */
final class AndroidDisplayRef {
    enum State {NONE,ACQUIRING,OWNED,RELEASING,UNCERTAIN}
    private State state=State.NONE;
    boolean beginAcquire(){if(state!=State.NONE)return false;state=State.ACQUIRING;return true;}
    boolean finishAcquire(boolean success){if(state!=State.ACQUIRING)return false;state=success?State.OWNED:State.UNCERTAIN;return success;}
    boolean beginRelease(boolean objectsGone){if(state!=State.OWNED||!objectsGone)return false;state=State.RELEASING;return true;}
    boolean finishRelease(boolean success){if(state!=State.RELEASING)return false;state=success?State.NONE:State.UNCERTAIN;return success;}
    boolean clear(){return state==State.NONE;}
    State state(){return state;}
}
