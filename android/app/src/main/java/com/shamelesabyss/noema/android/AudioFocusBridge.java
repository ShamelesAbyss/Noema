package com.shamelesabyss.noema.android;

import android.app.Activity;
import android.content.BroadcastReceiver;
import android.content.Context;
import android.content.Intent;
import android.content.IntentFilter;
import android.media.AudioAttributes;
import android.media.AudioFocusRequest;
import android.media.AudioManager;
import android.os.Build;
import android.os.Handler;
import android.os.Looper;

import java.lang.ref.WeakReference;

/** UI-thread owner for OS media focus; all synthesis remains native Rust. */
final class AudioFocusBridge {
    private static final Handler UI = new Handler(Looper.getMainLooper());
    private static WeakReference<AudioFocusBridge> active = new WeakReference<>(null);
    private static boolean wanted;
    private static native void setNativeAudioFocus(boolean allowed);

    private final Activity activity;
    private final AudioManager manager;
    private AudioFocusRequest request;
    private boolean resumed;
    private boolean routeHold;
    private boolean focusHold;
    private boolean receiverRegistered;
    private int generation;

    private final BroadcastReceiver noisy = new BroadcastReceiver() {
        @Override public void onReceive(Context context, Intent intent) {
            if (resumed && AudioManager.ACTION_AUDIO_BECOMING_NOISY.equals(intent.getAction())) {
                // Never automatically jump from disconnected headphones to speaker.
                routeHold = true;
                abandon();
            }
        }
    };

    AudioFocusBridge(Activity activity) {
        this.activity = activity;
        manager = activity.getSystemService(AudioManager.class);
    }

    // Called through the app class loader from the Rust render thread.
    static void setPlaybackWanted(boolean next, boolean retry) {
        UI.post(() -> {
            wanted = next;
            AudioFocusBridge owner = active.get();
            if (owner == null) return;
            if (!next) {
                owner.abandon();
                return;
            }
            if (retry) {
                owner.routeHold = false;
                owner.focusHold = false;
                // If a transient focus delay is pending, do not leave two listeners live.
                owner.abandon();
            }
            owner.maybeRequest();
        });
    }

    void resume() {
        resumed = true;
        routeHold = false;
        focusHold = false;
        active = new WeakReference<>(this);
        IntentFilter filter = new IntentFilter(AudioManager.ACTION_AUDIO_BECOMING_NOISY);
        if (Build.VERSION.SDK_INT >= 33) {
            activity.registerReceiver(noisy, filter, Context.RECEIVER_NOT_EXPORTED);
        } else {
            activity.registerReceiver(noisy, filter);
        }
        receiverRegistered = true;
        maybeRequest();
    }

    // Android 15+ may deny requests before the Activity actually gains top focus.
    void windowFocusGained() {
        maybeRequest();
    }

    void pause() {
        resumed = false;
        abandon();
        if (active.get() == this) active.clear();
        if (receiverRegistered) {
            activity.unregisterReceiver(noisy);
            receiverRegistered = false;
        }
    }

    private void maybeRequest() {
        if (!resumed || !wanted || routeHold || focusHold || request != null
                || manager == null || !activity.hasWindowFocus()) return;
        int attempt = ++generation;
        AudioAttributes attributes = new AudioAttributes.Builder()
                .setUsage(AudioAttributes.USAGE_GAME)
                .setContentType(AudioAttributes.CONTENT_TYPE_MUSIC)
                .build();
        request = new AudioFocusRequest.Builder(AudioManager.AUDIOFOCUS_GAIN)
                .setAudioAttributes(attributes)
                .setAcceptsDelayedFocusGain(true)
                .setWillPauseWhenDucked(true)
                .setOnAudioFocusChangeListener(change -> onFocus(attempt, change), UI)
                .build();
        int result = manager.requestAudioFocus(request);
        switch (result) {
            case AudioManager.AUDIOFOCUS_REQUEST_GRANTED:
                setNativeAudioFocus(true);
                break;
            case AudioManager.AUDIOFOCUS_REQUEST_DELAYED:
                setNativeAudioFocus(false);
                break;
            default:
                abandon();
        }
    }

    private void onFocus(int attempt, int change) {
        if (attempt != generation || !resumed || request == null) return;
        if (change == AudioManager.AUDIOFOCUS_GAIN) {
            setNativeAudioFocus(wanted && !routeHold && !focusHold);
        } else if (change == AudioManager.AUDIOFOCUS_LOSS) {
            focusHold = true;
            abandon();
        } else {
            // Transient loss or duck request; only the matching gain may reopen audio.
            setNativeAudioFocus(false);
        }
    }

    private void abandon() {
        ++generation;
        setNativeAudioFocus(false);
        if (manager != null && request != null) {
            manager.abandonAudioFocusRequest(request);
        }
        request = null;
    }
}
