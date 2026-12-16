package io.github.xuckless.parallax;

import android.content.Context;
import android.database.Cursor;
import android.net.Uri;
import android.provider.OpenableColumns;
import java.io.File;
import java.io.FileOutputStream;
import java.io.IOException;
import java.io.InputStream;
import java.io.OutputStream;
import java.util.UUID;

/**
 * A file another app opened with this one ({@code [[app.file_types]]}, docs/cli-file-types.md): a {@code file:} path as it is,
 * a {@code content:} document copied into the cache, in a directory of its own so each keeps its name. Written after
 * FilePicker's {@code copyDocumentToCacheDirectory}.
 */
final class OpenedFiles {
  private OpenedFiles() {}

  /** The path to read, or null when the document cannot be read. */
  static String pathOf(Context context, Uri uri) {
    if ("file".equals(uri.getScheme())) return uri.getPath();
    String name = displayName(context, uri);
    File directory = new File(new File(context.getCacheDir(), "opened-files"), UUID.randomUUID().toString());
    if (!directory.mkdirs()) return null;
    File copy = new File(directory, name);
    try (InputStream in = context.getContentResolver().openInputStream(uri);
        OutputStream out = new FileOutputStream(copy)) {
      if (in == null) return null;
      byte[] buffer = new byte[64 * 1024];
      for (int read; (read = in.read(buffer)) != -1; ) out.write(buffer, 0, read);
    } catch (IOException | SecurityException e) {
      return null;
    }
    return copy.getAbsolutePath();
  }

  private static String displayName(Context context, Uri uri) {
    try (Cursor cursor = context.getContentResolver().query(uri, null, null, null, null)) {
      if (cursor != null && cursor.moveToFirst()) {
        int column = cursor.getColumnIndex(OpenableColumns.DISPLAY_NAME);
        if (column != -1 && cursor.getString(column) != null) {
          String name = cursor.getString(column).replace('/', '_').replace('\\', '_');
          if (!name.isEmpty() && !name.equals(".") && !name.equals("..")) return name;
        }
      }
    } catch (RuntimeException e) {
      // Fall through to the last path segment.
    }
    String last = uri.getLastPathSegment();
    return last == null || last.isEmpty() ? "file" : last.replace('/', '_');
  }
}
