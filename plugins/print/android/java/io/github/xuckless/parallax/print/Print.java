// Ported from expo/expo packages/expo-print/android/src/main/java/expo/modules/print/PrintDocumentAdapter.kt, PrintModule.kt
// (`printAsync`) and FileUtils.kt (`copyToOutputStream`) @ e9e324c, Kotlin to Java. Copyright (c) 2015-present 650
// Industries, Inc. (aka Expo). MIT, see third_party/expo/LICENSE. Dropped: ExpoModulesCore, HTML rendering with a WebView
// (`PrintPDFRenderTask`), data and content URIs, remote URLs, the printer picker. Changed: the document is a file path, and
// the answer goes to Rust's pointer.

package io.github.xuckless.parallax.print;

import android.app.Activity;
import android.content.Context;
import android.os.Bundle;
import android.os.CancellationSignal;
import android.os.ParcelFileDescriptor;
import android.print.PageRange;
import android.print.PrintAttributes;
import android.print.PrintDocumentAdapter;
import android.print.PrintDocumentInfo;
import android.print.PrintManager;

import java.io.File;
import java.io.FileInputStream;
import java.io.FileOutputStream;
import java.io.InputStream;

/** One print job. {@code reply} is Rust's pointer (src/android.rs), given back once. Main thread only. */
public final class Print {
    private Print() {}

    /** {@code print_pdf}; the argument is the path, a newline, the job name. */
    public static void call(Activity activity, long reply, String name, String argument) {
        if (!name.equals("print_pdf")) {
            nativeAnswer(reply, "failed", "unknown call");
            return;
        }
        int line = argument.indexOf('\n');
        File file = new File(argument.substring(0, line));
        String jobName = argument.substring(line + 1);
        if (!file.isFile()) {
            nativeAnswer(reply, "bad_file", "no file at " + file);
            return;
        }
        PrintManager manager = (PrintManager) activity.getSystemService(Context.PRINT_SERVICE);
        manager.print(jobName, new Adapter(file, jobName, reply), null);
    }

    private static final class Adapter extends PrintDocumentAdapter {
        private final File file;
        private final String jobName;
        private long reply;

        Adapter(File file, String jobName, long reply) {
            this.file = file;
            this.jobName = jobName;
            this.reply = reply;
        }

        /** Once: a second answer would reach freed memory. */
        private void answer(String errorName, String text) {
            long pointer = reply;
            if (pointer == 0) return;
            reply = 0;
            nativeAnswer(pointer, errorName, text);
        }

        @Override
        public void onWrite(PageRange[] pages, ParcelFileDescriptor destination, CancellationSignal cancellationSignal,
                WriteResultCallback callback) {
            new Thread(() -> {
                try (InputStream in = new FileInputStream(file);
                        FileOutputStream out = new FileOutputStream(destination.getFileDescriptor())) {
                    byte[] buffer = new byte[16 * 1024];
                    for (int n; (n = in.read(buffer)) > 0; ) out.write(buffer, 0, n);
                    callback.onWriteFinished(new PageRange[] {PageRange.ALL_PAGES});
                    answer(null, "ok");
                } catch (Exception e) {
                    callback.onWriteFailed(e.getLocalizedMessage());
                    answer("failed", String.valueOf(e.getLocalizedMessage()));
                }
            }).start();
        }

        @Override
        public void onLayout(PrintAttributes oldAttributes, PrintAttributes newAttributes,
                CancellationSignal cancellationSignal, LayoutResultCallback callback, Bundle extras) {
            if (cancellationSignal.isCanceled()) {
                callback.onLayoutCancelled();
                return;
            }
            callback.onLayoutFinished(new PrintDocumentInfo.Builder(jobName)
                    .setContentType(PrintDocumentInfo.CONTENT_TYPE_DOCUMENT).build(), true);
        }

        /** The system is done with the job: if nothing was written, the person closed the dialog. */
        @Override
        public void onFinish() {
            answer("cancelled", null);
        }
    }

    private static native void nativeAnswer(long reply, String errorName, String text);
}
