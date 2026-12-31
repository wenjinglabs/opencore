// SPDX-License-Identifier: Apache-2.0
package io.opencore.voxelpreview;
import java.util.concurrent.*;
import java.util.concurrent.atomic.AtomicReference;
/** Lazy dedicated one worker. Never engine or EGL/renderer worker. */
final class ColdOwnerBenchmarkWorker implements ColdOwnerBenchmarkFlow.Worker {
    static final ColdOwnerBenchmarkWorker INSTANCE=new ColdOwnerBenchmarkWorker();
    private final AtomicReference<Thread> identity=new AtomicReference<>();
    private final ThreadPoolExecutor executor=new ThreadPoolExecutor(1,1,0,TimeUnit.MILLISECONDS,new ArrayBlockingQueue<Runnable>(1),job->{
        Thread t=new Thread(job,"OpenCore-ColdOwner-Only");t.setDaemon(true);return identity.compareAndSet(null,t)?t:null;
    },new ThreadPoolExecutor.AbortPolicy());
    private ColdOwnerBenchmarkWorker(){}
    public void execute(Runnable job){
        Thread before=identity.get();if(before!=null&&!before.isAlive())throw new RejectedExecutionException("benchmark worker terminated");
        executor.execute(job);Thread after=identity.get();
        if(after==null||!after.isAlive()){executor.remove(job);throw new RejectedExecutionException("benchmark worker unavailable");}
    }
    public boolean currentThread(){return Thread.currentThread()==identity.get();}
}
