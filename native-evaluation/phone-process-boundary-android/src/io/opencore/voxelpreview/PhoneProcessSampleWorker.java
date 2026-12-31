// SPDX-License-Identifier: Apache-2.0
package io.opencore.voxelpreview;

import java.util.concurrent.ArrayBlockingQueue;
import java.util.concurrent.ThreadPoolExecutor;
import java.util.concurrent.RejectedExecutionException;
import java.util.concurrent.TimeUnit;
import java.util.concurrent.atomic.AtomicReference;

/** One dedicated process sample worker, lazy on explicit request;
 * bounded one running + one queued, no owner/render/CPU engine executor. */
final class PhoneProcessSampleWorker implements PhoneProcessBoundaryFlow.Worker {
    static final PhoneProcessSampleWorker INSTANCE=new PhoneProcessSampleWorker();
    private final AtomicReference<Thread> identity=new AtomicReference<>();
    private final ThreadPoolExecutor executor=new ThreadPoolExecutor(1,1,0,TimeUnit.MILLISECONDS,
        new ArrayBlockingQueue<Runnable>(1),job->{
            Thread t=new Thread(job,"OpenCore-ProcessBoundary-Sample");t.setDaemon(true);
            return identity.compareAndSet(null,t)?t:null; // never silently substitute worker identity
        },new ThreadPoolExecutor.AbortPolicy());
    private PhoneProcessSampleWorker(){}
    public void execute(Runnable job){
        Thread before=identity.get();
        if(before!=null&&!before.isAlive())throw new RejectedExecutionException("sample owner terminated");
        executor.execute(job);
        // A fatal worker termination is not authority to replace the
        // known sample owner. Refuse a detectably stranded queued request.
        Thread after=identity.get();
        if(after==null||!after.isAlive()){
            executor.remove(job);throw new RejectedExecutionException("sample owner unavailable");
        }
    }
    public boolean currentThread(){return Thread.currentThread()==identity.get();}
}
