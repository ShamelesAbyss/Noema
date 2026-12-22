package com.shamelesabyss.noema.android;

import android.app.Activity;
import android.content.ActivityNotFoundException;
import android.content.ContentResolver;
import android.content.Intent;
import android.net.Uri;
import android.os.Bundle;
import android.os.Handler;
import android.os.Looper;

import java.io.ByteArrayOutputStream;
import java.io.IOException;
import java.io.InputStream;
import java.io.OutputStream;
import java.lang.ref.WeakReference;
import java.util.concurrent.atomic.AtomicReference;

/** One user-initiated document chooser and one bounded stream. No persisted URI grants. */
public final class DocumentActivity extends Activity {
    private static final int PICK_DOCUMENT = 8201;
    private static final int LIMIT = 256 * 1024;
    private static final int CANCELLED = 0;
    private static final int IMPORTED = 1;
    private static final int EXPORTED = 2;
    private static final int IMPORT_ERROR = 3;
    private static final int EXPORT_ERROR = 4;
    private static final byte[] EMPTY = new byte[0];
    private static final Handler UI = new Handler(Looper.getMainLooper());
    // Retain only a pending operation in this process across configuration activity recreation,
    // not across process death. Never restore selected URIs from saved instance state.
    private static final AtomicReference<Request> LIVE = new AtomicReference<>();

    static {
        System.loadLibrary("noema_android");
    }

    private static native void complete(long request, int status, byte[] payload);

    // These fields are only read/written on the Android UI thread.
    private static final class Request {
        final long id;
        final boolean exporting;
        final byte[] payload;
        boolean selected;
        boolean completed;
        WeakReference<DocumentActivity> owner;

        Request(long id, boolean exporting, byte[] payload, DocumentActivity owner) {
            this.id = id;
            this.exporting = exporting;
            this.payload = payload;
            this.owner = new WeakReference<>(owner);
        }

        int error() {
            return exporting ? EXPORT_ERROR : IMPORT_ERROR;
        }
    }

    private Request request;

    @Override
    public void onCreate(Bundle savedInstanceState) {
        super.onCreate(savedInstanceState);
        Intent origin = getIntent();
        long id = origin.getLongExtra("request", 0);
        if (savedInstanceState != null) {
            Request pending = LIVE.get();
            if (pending != null && pending.id == id && !pending.completed) {
                request = pending;
                request.owner = new WeakReference<>(this);
            } else {
                finish();
            }
            return;
        }
        if (id <= 0) {
            finish();
            return;
        }

        Request pending = LIVE.get();
        String operation = origin.getStringExtra("operation");
        boolean exporting = "export".equals(operation);
        if (pending != null) {
            // A second launch of the same operation cannot cancel the original chooser.
            if (pending.id != id) {
                complete(id, exporting ? EXPORT_ERROR : IMPORT_ERROR, EMPTY);
            }
            finish();
            return;
        }
        if (!exporting && !"import".equals(operation)) {
            complete(id, IMPORT_ERROR, EMPTY);
            finish();
            return;
        }

        byte[] output = exporting ? origin.getByteArrayExtra("payload") : EMPTY;
        String title = exporting ? origin.getStringExtra("filename") : null;
        if (exporting && (output == null || output.length == 0 || output.length > LIMIT
                || !validName(title))) {
            complete(id, EXPORT_ERROR, EMPTY);
            finish();
            return;
        }

        Request next = new Request(id, exporting, output, this);
        // Activity starts and lifecycle callbacks are serialized on the UI thread.
        LIVE.set(next);
        request = next;

        Intent picker = new Intent(exporting
                ? Intent.ACTION_CREATE_DOCUMENT : Intent.ACTION_OPEN_DOCUMENT);
        picker.addCategory(Intent.CATEGORY_OPENABLE);
        if (exporting) {
            picker.setType("application/json");
            picker.putExtra(Intent.EXTRA_TITLE, title);
            picker.addFlags(Intent.FLAG_GRANT_WRITE_URI_PERMISSION);
        } else {
            // Some providers advertise valid JSON saves as octet-stream or plain text.
            // Rust verifies the format after the bounded read.
            picker.setType("*/*");
            picker.addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION);
        }
        try {
            startActivityForResult(picker, PICK_DOCUMENT);
        } catch (ActivityNotFoundException | SecurityException unavailable) {
            finishRequest(next, next.error(), EMPTY);
        }
    }

    private static boolean validName(String name) {
        if (name == null || name.length() > 128 || !name.endsWith(".json") || name.length() <= 5
                || name.startsWith(".")) {
            return false;
        }
        for (int i = 0; i < name.length(); i++) {
            char ch = name.charAt(i);
            if (ch == '/' || ch == '\\' || Character.isISOControl(ch)) {
                return false;
            }
        }
        return true;
    }

    @Override
    protected void onActivityResult(int requestCode, int resultCode, Intent data) {
        super.onActivityResult(requestCode, resultCode, data);
        Request next = request;
        if (requestCode != PICK_DOCUMENT || next == null || next != LIVE.get()
                || next.selected || next.completed) {
            return;
        }
        if (resultCode == RESULT_CANCELED) {
            finishRequest(next, CANCELLED, EMPTY);
            return;
        }
        Uri selected = data == null ? null : data.getData();
        if (resultCode != RESULT_OK || selected == null
                || !ContentResolver.SCHEME_CONTENT.equals(selected.getScheme())) {
            finishRequest(next, next.error(), EMPTY);
            return;
        }
        next.selected = true;
        ContentResolver resolver = getApplicationContext().getContentResolver();
        // Hold only the resolver and the immutable request inputs for stream I/O.
        new Thread(() -> transfer(resolver, selected, next), "noema-document-transfer").start();
    }

    private static void transfer(ContentResolver resolver, Uri selected, Request next) {
        int status;
        byte[] payload = EMPTY;
        try {
            if (next.exporting) {
                // ACTION_CREATE_DOCUMENT obtains a newly named destination.
                // Request truncation explicitly; unsupported providers fail closed.
                try (OutputStream out = resolver.openOutputStream(selected, "wt")) {
                    if (out == null) {
                        throw new IOException("No writable document stream");
                    }
                    out.write(next.payload);
                    out.flush();
                }
                status = EXPORTED;
            } else {
                try (InputStream in = resolver.openInputStream(selected)) {
                    if (in == null) {
                        throw new IOException("No readable document stream");
                    }
                    payload = readBounded(in);
                }
                status = IMPORTED;
            }
        } catch (IOException | RuntimeException failed) {
            status = next.error();
            payload = EMPTY;
        }
        final int outcome = status;
        final byte[] bytes = payload;
        UI.post(() -> finishRequest(next, outcome, bytes));
    }

    private static byte[] readBounded(InputStream in) throws IOException {
        ByteArrayOutputStream result = new ByteArrayOutputStream(8192);
        byte[] buffer = new byte[8192];
        for (;;) {
            int count = in.read(buffer);
            if (count < 0) {
                break;
            }
            if (count == 0 || count > LIMIT - result.size()) {
                throw new IOException("Invalid or oversized document");
            }
            result.write(buffer, 0, count);
        }
        if (result.size() == 0) {
            throw new IOException("Empty document");
        }
        return result.toByteArray();
    }

    private static void finishRequest(Request next, int status, byte[] data) {
        if (next.completed) {
            return;
        }
        next.completed = true;
        LIVE.compareAndSet(next, null);
        try {
            complete(next.id, status, data);
        } finally {
            DocumentActivity owner = next.owner.get();
            if (owner != null && !owner.isFinishing()) {
                owner.finish();
            }
        }
    }

    @Override
    protected void onDestroy() {
        Request next = request;
        if (next != null && next.owner.get() == this && isFinishing() && !next.selected
                && !next.completed) {
            finishRequest(next, CANCELLED, EMPTY);
        }
        super.onDestroy();
    }
}
