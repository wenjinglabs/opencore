    private void clearDiagnosticsPreview(){
        diagnosticShown=null;diagnosticPreviewOpen=false;
        if(diagnosticPreview!=null){diagnosticPreview.setText("");diagnosticPreview.setVisibility(View.GONE);}
        if(copyDiagnostics!=null)copyDiagnostics.setEnabled(false);
    }
    private void armLocalDiagnostics(){
        if(!live||visit==null||ticker==null||!ticker.running())return;
        if(scene.armDiagnostics(visit,SystemClock::elapsedRealtimeNanos,new OwnedEglPerfWindow.Clock(){
            public long wallNs(){return SystemClock.elapsedRealtimeNanos();}
            public long threadCpuNs(){return android.os.Debug.threadCpuTimeNanos();}
        }))clearDiagnosticsPreview();
        refresh();
    }
    private void abortLocalDiagnostics(){if(scene!=null&&visit!=null)scene.abortDiagnostics(visit);clearDiagnosticsPreview();}
    private void previewLocalDiagnostics(){
        if(!live||visit==null||ticker==null||!ticker.running())return;
        String sealed=scene.diagnosticsReport(visit);if(sealed==null){clearDiagnosticsPreview();return;}
        diagnosticPreviewOpen=true;diagnosticShown=sealed;diagnosticPreview.setText(sealed);diagnosticPreview.setVisibility(View.VISIBLE);refresh();
    }
    private void copyLocalDiagnostics(){
        // User explicitly pressed Copy after explicit inline preview. This
        // immutable history is available only for the current active run.
        if(!live||visit==null||ticker==null||!ticker.running()||!diagnosticPreviewOpen||diagnosticShown==null)return;
        if(scene.diagnosticsReport(visit)!=diagnosticShown){clearDiagnosticsPreview();refresh();return;}
        android.content.ClipboardManager clipboard=(android.content.ClipboardManager)getSystemService(CLIPBOARD_SERVICE);
        if(clipboard!=null)try{clipboard.setPrimaryClip(android.content.ClipData.newPlainText("OpenCore 本地EGL诊断",diagnosticShown));
            Toast.makeText(this,"已复制本次本地历史诊断",Toast.LENGTH_SHORT).show();}
        catch(RuntimeException error){Toast.makeText(this,"剪贴板不可用；没有发送报告",Toast.LENGTH_SHORT).show();}
    }
    private void refreshLocalDiagnostics(boolean playing){
        if(diagnosticStatus==null||scene==null||visit==null)return;
        if(!live||!playing){abortLocalDiagnostics();}
        scene.diagnosticsTick(visit);
        String sealed=live&&playing?scene.diagnosticsReport(visit):null;
        if(diagnosticShown!=null&&diagnosticShown!=sealed)clearDiagnosticsPreview();
        diagnosticStatus.setText(scene.diagnosticsStatus(visit));
        // Existing ticker status refresh may occur during an in-flight
        // chain, not the exact idle accepted boundary. Keep the explicit
        // attempt button usable; the session rechecks exact authority at
        // the actual click and may refuse without queuing measurement.
        armDiagnostics.setEnabled(live&&playing&&!scene.hasDiagnostics(visit));
        abortDiagnostics.setEnabled(live&&playing&&scene.hasDiagnostics(visit));
        previewDiagnostics.setEnabled(live&&playing&&sealed!=null);
        copyDiagnostics.setEnabled(live&&playing&&diagnosticPreviewOpen&&diagnosticShown!=null&&diagnosticShown==sealed);
    }
