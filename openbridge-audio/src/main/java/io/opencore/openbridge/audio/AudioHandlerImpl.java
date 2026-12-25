package io.opencore.openbridge.audio;

import android.Manifest;
import android.content.Context;
import android.content.pm.PackageManager;
import android.media.AudioFormat;
import android.media.AudioRecord;
import android.media.MediaRecorder;

import io.opencore.openbridge.AudioChunk;
import io.opencore.openbridge.AudioHandle;
import io.opencore.openbridge.AudioHandler;
import io.opencore.openbridge.AudioListener;
import io.opencore.openbridge.BridgeException;

import java.util.ArrayList;
import java.util.Arrays;
import java.util.LinkedHashSet;
import java.util.List;
import java.util.Set;

/** Dynamic module handler for microphone capture. */
final class AudioHandlerImpl implements AudioHandler {
    private final Context context;
    private final Object lock = new Object();
    private final Set<MicrophoneSubscription> active =
            new LinkedHashSet<MicrophoneSubscription>();

    AudioHandlerImpl(Context context) {
        this.context = context;
    }

    @Override
    public AudioHandle openMicrophone(AudioListener listener, int sampleRate, int channels) {
        if (listener == null) {
            throw new IllegalArgumentException("listener must not be null");
        }
        if (sampleRate < 8000 || sampleRate > 192000) {
            throw new IllegalArgumentException("sampleRate must be in 8000..192000");
        }
        if (channels != 1 && channels != 2) {
            throw new IllegalArgumentException("channels must be 1 or 2");
        }
        if (context.checkSelfPermission(Manifest.permission.RECORD_AUDIO)
                != PackageManager.PERMISSION_GRANTED) {
            throw new BridgeException(
                    BridgeException.PERMISSION_DENIED,
                    "RECORD_AUDIO permission is required");
        }
        int channelMask = channels == 1
                ? AudioFormat.CHANNEL_IN_MONO
                : AudioFormat.CHANNEL_IN_STEREO;
        int minBuffer = AudioRecord.getMinBufferSize(
                sampleRate, channelMask, AudioFormat.ENCODING_PCM_16BIT);
        if (minBuffer <= 0) {
            throw new BridgeException(
                    BridgeException.DEVICE_UNSUPPORTED,
                    "unsupported microphone configuration");
        }
        int bufferSize = Math.max(minBuffer * 2, 4096);
        AudioRecord recorder;
        try {
            recorder = new AudioRecord(
                    MediaRecorder.AudioSource.DEFAULT,
                    sampleRate,
                    channelMask,
                    AudioFormat.ENCODING_PCM_16BIT,
                    bufferSize);
        } catch (SecurityException error) {
            throw new BridgeException(
                    BridgeException.PERMISSION_DENIED,
                    "RECORD_AUDIO permission is required",
                    error);
        }
        if (recorder.getState() != AudioRecord.STATE_INITIALIZED) {
            recorder.release();
            throw new BridgeException(
                    BridgeException.DEVICE_UNSUPPORTED,
                    "microphone could not be initialized");
        }
        try {
            recorder.startRecording();
        } catch (IllegalStateException error) {
            recorder.release();
            throw new BridgeException(
                    BridgeException.DEVICE_UNSUPPORTED,
                    "microphone could not start",
                    error);
        }
        if (recorder.getRecordingState() != AudioRecord.RECORDSTATE_RECORDING) {
            recorder.release();
            throw new BridgeException(
                    BridgeException.DEVICE_UNSUPPORTED,
                    "microphone did not enter recording state");
        }
        final MicrophoneSubscription subscription = new MicrophoneSubscription(
                recorder,
                listener,
                sampleRate,
                channels,
                Math.max(channels * 2 * 512, 2048));
        subscription.start();
        synchronized (lock) {
            active.add(subscription);
        }
        return new AudioHandle() {
            @Override
            public void close() {
                synchronized (lock) {
                    active.remove(subscription);
                }
                subscription.close();
            }
        };
    }

    void closeAll() {
        List<MicrophoneSubscription> copy;
        synchronized (lock) {
            copy = new ArrayList<MicrophoneSubscription>(active);
            active.clear();
        }
        for (MicrophoneSubscription subscription : copy) {
            subscription.close();
        }
    }

    private static final class MicrophoneSubscription {
        private final AudioRecord recorder;
        private final AudioListener listener;
        private final int sampleRate;
        private final int channels;
        private final int chunkBytes;
        private final Thread thread;
        private volatile boolean closed;

        MicrophoneSubscription(
                AudioRecord recorder,
                AudioListener listener,
                int sampleRate,
                int channels,
                int chunkBytes) {
            this.recorder = recorder;
            this.listener = listener;
            this.sampleRate = sampleRate;
            this.channels = channels;
            this.chunkBytes = chunkBytes;
            this.thread = new Thread(this::readLoop, "openbridge-microphone");
            this.thread.setDaemon(true);
        }

        void start() {
            thread.start();
        }

        private void readLoop() {
            byte[] buffer = new byte[chunkBytes];
            try {
                while (!closed) {
                    int read = recorder.read(buffer, 0, buffer.length, AudioRecord.READ_BLOCKING);
                    if (read <= 0) {
                        break;
                    }
                    if (closed) {
                        break;
                    }
                    try {
                        listener.onAudioData(new AudioChunk(
                                System.nanoTime(),
                                sampleRate,
                                channels,
                                Arrays.copyOf(buffer, read)));
                    } catch (Throwable ignored) {
                        // A mod callback must never break microphone capture.
                    }
                }
            } catch (Throwable ignored) {
                // Recorder stopped or released while reading.
            }
        }

        void close() {
            if (closed) {
                return;
            }
            closed = true;
            try {
                if (recorder.getRecordingState() == AudioRecord.RECORDSTATE_RECORDING) {
                    recorder.stop();
                }
            } catch (Throwable ignored) {
                // Best effort stop.
            }
            thread.interrupt();
            try {
                thread.join(500L);
            } catch (InterruptedException ignored) {
                Thread.currentThread().interrupt();
            }
            try {
                recorder.release();
            } catch (Throwable ignored) {
                // Best effort release.
            }
        }
    }
}
