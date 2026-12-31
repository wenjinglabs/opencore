package io.opencore.voxelpreview;

import static io.opencore.voxelpreview.EditableScene3DRoute.*;

/** Thin dedicated CPU port for explicit open or retired-world actions only.
 * The same exact route gates native execution. No background schedule,
 * executor creation, UI confirmation or automatic close/discard.
 */
final class EditableScene3DCpuPort {
    private final EditableScene3DRoute route;private final EditableScene3DExecution execution;
    private final Thread ui,worker;
    EditableScene3DCpuPort(EditableScene3DRoute route,EditableScene3DExecution execution,Thread worker){
        this.ui=Thread.currentThread();if(route==null||execution==null||!execution.belongsTo(route)||worker==null||worker==ui)throw new IllegalArgumentException();
        this.route=route;this.execution=execution;this.worker=worker;
    }
    EditableScene3DExecution.Reply execute(Command c){
        if(Thread.currentThread()!=worker||c==null||c.surface!=null||c.teardown)return null;
        return execution.execute(c);
    }
    boolean recoverKnown(){return Thread.currentThread()==worker&&execution.recover(null);}
    boolean cancelQueued(Command exact){return Thread.currentThread()==ui&&exact!=null&&exact.surface==null&&route.cancelQueuedMain(exact);}
    Completion takeForUi(Command exact,EditableScene3DExecution.Reply result){
        if(Thread.currentThread()!=ui||exact==null||exact.surface!=null||result==null||result.command!=exact||!result.dispatched||!result.known||result.readbackOnly||result.completion==null)return null;
        return route.takeCompletion(result.completion);
    }
}
