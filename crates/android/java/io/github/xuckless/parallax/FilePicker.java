// Ported from tauri-apps/plugins-workspace
// plugins/dialog/android/src/main/java/DialogPlugin.kt (showFilePicker, createPickFilesResult,
// parseFiltersOption, saveFileDialog and their result callbacks) and FilePickerUtils.kt
// (getNameFromUri) @ dialog-v3.0.0-alpha.4. Copyright 2019-2023 Tauri Programme within The Commons
// Conservancy. Apache-2.0 OR MIT, used under Apache-2.0, see LICENSE-TAURI.
// And from expo/expo
// packages/expo-document-picker/android/src/main/java/expo/modules/documentpicker/DocumentPickerModule.kt
// (OPEN_DOCUMENT_CODE, the ACTION_OPEN_DOCUMENT intent, copyDocumentToCacheDirectory, the
// one-pick-at-a-time rule) @ expo-document-picker@58.0.5. Copyright (c) 2015-present 650 Industries,
// Inc. (aka Expo). MIT, see third_party/expo/LICENSE.
//
// Parallax changes: Kotlin -> Java, package; results go to Rust (ParallaxSurfaceView.nativePathsResult:
// paths, or null for a cancel, or an error message) through ParallaxActivity's
// ActivityResultListener instead of Tauri's @ActivityCallback / Expo's OnActivityResult; picks are
// always copied to the cache (GPUI wants paths), each into a directory of its own keeping the
// document's display name (Expo names the copy by a UUID); a save returns a cache file that is
// copied to the chosen document when Rust commits it (commitSavedFile, with the copy's error) and
// each time the app closes it after writing or renames a file onto it (a FileObserver on its
// directory), since GPUI writes to the path after the prompt returns. Dropped: Tauri's picker modes (image, video,
// media), its message dialog (DialogModule serves prompts), getPathFromUri and the file details
// (size, dates, dimensions, duration, base64 data); Expo's DocumentDetailsReader and result types.
// Ledgers: third_party/tauri/PORTED.md, third_party/expo/PORTED.md. How it fits together:
// docs/android-dialogs.md.
package io.github.xuckless.parallax;

import android.app.Activity;
import android.content.Intent;
import android.database.Cursor;
import android.net.Uri;
import android.os.Build;
import android.os.FileObserver;
import android.os.FileUtils;
import android.provider.OpenableColumns;
import android.util.Log;
import android.webkit.MimeTypeMap;
import java.io.File;
import java.io.FileInputStream;
import java.io.FileNotFoundException;
import java.io.FileOutputStream;
import java.io.IOException;
import java.io.InputStream;
import java.io.OutputStream;
import java.util.ArrayList;
import java.util.HashMap;
import java.util.LinkedHashSet;
import java.util.List;
import java.util.Map;
import java.util.Set;
import java.util.UUID;

/** GPUI's file prompts through the storage access framework, for one {@link ParallaxActivityHost}. */
final class FilePicker
    implements ParallaxActivity.ActivityResultListener, ParallaxActivity.OnDestroyListener {
  private static final String TAG = "parallax";

  // Expo's request code, and the next one for saving. Plugins pick their own.
  static final int OPEN_DOCUMENT_CODE = 4137;
  static final int CREATE_DOCUMENT_CODE = 4138;
  static final int OPEN_DOCUMENT_TREE_CODE = 4139;

  /** The one prompt open: its Rust token and request code. */
  private static final class Pending {
    final int token;
    final int requestCode;

    Pending(int token, int requestCode) {
      this.token = token;
      this.requestCode = requestCode;
    }
  }

  private final ParallaxActivityHost host;
  private final Activity activity;
  private Pending pending;

  /**
   * Saved files being written back to their documents, by the cache file's absolute path; stopped
   * when the Activity goes. Main thread only. Visible for tests.
   */
  final Map<String, WriteBack> saves = new HashMap<>();

  FilePicker(ParallaxActivityHost host) {
    this.host = host;
    activity = host.getActivity();
    host.addActivityResultListener(this);
    host.addOnDestroyListener(this);
  }

  /** ACTION_OPEN_DOCUMENT; {@code false} while another prompt is open. */
  boolean showFilePicker(int token, boolean multiple, String[] filters) {
    if (pending != null) {
      return false;
    }
    String[] parsedTypes = parseFiltersOption(filters);
    Intent intent = new Intent(Intent.ACTION_OPEN_DOCUMENT);
    intent.addCategory(Intent.CATEGORY_OPENABLE);
    intent.putExtra(Intent.EXTRA_ALLOW_MULTIPLE, multiple);
    if (parsedTypes.length == 1) {
      intent.setType(parsedTypes[0]);
    } else {
      intent.setType("*/*");
      if (parsedTypes.length > 1) {
        intent.putExtra(Intent.EXTRA_MIME_TYPES, parsedTypes);
      }
    }
    return start(token, intent, OPEN_DOCUMENT_CODE);
  }

  /** ACTION_OPEN_DOCUMENT_TREE; {@code false} while another prompt is open. */
  boolean showOpenDocumentTree(int token) {
    if (pending != null) {
      return false;
    }
    Intent intent = new Intent(Intent.ACTION_OPEN_DOCUMENT_TREE);
    intent.addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION | Intent.FLAG_GRANT_WRITE_URI_PERMISSION
        | Intent.FLAG_GRANT_PERSISTABLE_URI_PERMISSION | Intent.FLAG_GRANT_PREFIX_URI_PERMISSION);
    return start(token, intent, OPEN_DOCUMENT_TREE_CODE);
  }

  /** ACTION_CREATE_DOCUMENT; {@code false} while another prompt is open. */
  boolean showSaveDialog(int token, String fileName, String[] filters) {
    if (pending != null) {
      return false;
    }
    String[] parsedTypes = parseFiltersOption(filters);
    Intent intent = new Intent(Intent.ACTION_CREATE_DOCUMENT);
    intent.addCategory(Intent.CATEGORY_OPENABLE);
    intent.putExtra(Intent.EXTRA_TITLE, fileName == null ? "" : fileName);
    if (parsedTypes.length == 1) {
      intent.setType(parsedTypes[0]);
    } else {
      intent.setType("*/*");
      if (parsedTypes.length > 1) {
        intent.putExtra(Intent.EXTRA_MIME_TYPES, parsedTypes);
      }
    }
    return start(token, intent, CREATE_DOCUMENT_CODE);
  }

  // The prompt is pending only once the picker started: a device without one (no DocumentsUI: TV,
  // Wear, kiosk builds) throws ActivityNotFoundException, which reaches Rust as the call's error
  // and answers the prompt there, and must not leave every later prompt busy.
  private boolean start(int token, Intent intent, int requestCode) {
    host.startActivityForResult(intent, requestCode);
    pending = new Pending(token, requestCode);
    return true;
  }

  /**
   * Copies the cache file at {@code path}, which a save prompt answered, to its document now: null
   * once copied, else why not. Rust's commit_saved_file; the app calls it after writing the file.
   */
  String commitSavedFile(String path) {
    WriteBack save = saves.get(new File(path).getAbsolutePath());
    if (save == null) {
      return "no save prompt of this Activity answered " + path;
    }
    try {
      save.writeBack();
      return null;
    } catch (IOException | RuntimeException e) {
      Log.e(TAG, "cannot write " + path + " back", e);
      return String.valueOf(e.getMessage());
    }
  }

  @Override
  public boolean onActivityResult(int requestCode, int resultCode, Intent data) {
    if (pending == null || requestCode != pending.requestCode) {
      return false;
    }
    int token = pending.token;
    pending = null;
    if (resultCode != Activity.RESULT_OK || data == null) {
      ParallaxSurfaceView.nativePathsResult(token, null, null);
      return true;
    }
    try {
      String[] paths;
      if (requestCode == OPEN_DOCUMENT_CODE) {
        paths = createPickFilesResult(data);
      } else if (requestCode == OPEN_DOCUMENT_TREE_CODE) {
        Uri tree = data.getData();
        if (tree == null) {
          ParallaxSurfaceView.nativePathsResult(token, null, null);
          return true;
        }
        final int flags = (Intent.FLAG_GRANT_READ_URI_PERMISSION | Intent.FLAG_GRANT_WRITE_URI_PERMISSION)
            & data.getFlags();
        try {
          activity.getContentResolver().takePersistableUriPermission(tree, flags);
        } catch (RuntimeException ignored) {
          // Some providers do not support persistable permissions.
        }
        paths = new String[] {tree.toString()};
      } else {
        paths = new String[] {saveTarget(data.getData())};
      }
      ParallaxSurfaceView.nativePathsResult(token, paths, null);
    } catch (IOException | RuntimeException e) {
      Log.e(TAG, "file prompt failed", e);
      ParallaxSurfaceView.nativePathsResult(token, null, String.valueOf(e.getMessage()));
    }
    return true;
  }

  // A prompt still open when the Activity goes is a cancel; saved files stop being written back.
  @Override
  public void onDestroy() {
    if (pending != null) {
      ParallaxSurfaceView.nativePathsResult(pending.token, null, null);
      pending = null;
    }
    for (FileObserver save : saves.values()) {
      save.stopWatching();
    }
    saves.clear();
  }

  private String[] createPickFilesResult(Intent data) throws IOException {
    List<String> paths = new ArrayList<>();
    if (data.getClipData() == null) {
      paths.add(copyDocumentToCacheDirectory(data.getData()));
    } else {
      for (int i = 0; i < data.getClipData().getItemCount(); i++) {
        paths.add(copyDocumentToCacheDirectory(data.getClipData().getItemAt(i).getUri()));
      }
    }
    return paths.toArray(new String[0]);
  }

  // Expo's copy, into cache/DocumentPicker/<uuid>/<display name>.
  private String copyDocumentToCacheDirectory(Uri documentUri) throws IOException {
    File outputFile = cacheFile("DocumentPicker", getNameFromUri(documentUri));
    try (InputStream inputStream = activity.getContentResolver().openInputStream(documentUri)) {
      if (inputStream == null) {
        throw new FileNotFoundException("InputStream for " + documentUri + " was null.");
      }
      try (OutputStream outputStream = new FileOutputStream(outputFile)) {
        copy(inputStream, outputStream);
      }
    }
    return outputFile.getAbsolutePath();
  }

  // An empty cache file; each time the app closes it after writing, it is copied to `document`.
  private String saveTarget(Uri document) throws IOException {
    if (document == null) {
      throw new FileNotFoundException("the save prompt returned no document");
    }
    File file = cacheFile("parallax-save", getNameFromUri(document));
    if (!file.createNewFile()) {
      throw new IOException("cannot create " + file);
    }
    WriteBack save = new WriteBack(file, document);
    save.startWatching();
    saves.put(file.getAbsolutePath(), save);
    return file.getAbsolutePath();
  }

  // Watches the file's own directory, not its inode: an atomic write (a temp file renamed over the
  // path) is a MOVED_TO there and leaves the first inode behind. Each save has a directory of its
  // own, so only the file's name matters. FileObserver(File, int) is API 29; API 28 has only the
  // path form.
  @SuppressWarnings("deprecation")
  final class WriteBack extends FileObserver {
    private final File file;
    private final Uri document;

    WriteBack(File file, Uri document) {
      super(file.getParent(), FileObserver.CLOSE_WRITE | FileObserver.MOVED_TO);
      this.file = file;
      this.document = document;
    }

    // On FileObserver's own thread; an app that wants the copy's error commits the file itself.
    @Override
    public void onEvent(int event, String path) {
      if (!file.getName().equals(path)) {
        return;
      }
      try {
        writeBack();
      } catch (IOException | RuntimeException e) {
        Log.e(TAG, "cannot write " + file + " back to " + document, e);
      }
    }

    // Synchronized: a commit on the main thread and the observer's copy write the same document.
    synchronized void writeBack() throws IOException {
      try (InputStream in = new FileInputStream(file);
          OutputStream out = activity.getContentResolver().openOutputStream(document, "wt")) {
        if (out == null) {
          throw new FileNotFoundException("OutputStream for " + document + " was null.");
        }
        copy(in, out);
      }
    }
  }

  // Expo's: FileUtils.copy from API 29, a plain loop (Kotlin's copyTo) before.
  private static void copy(InputStream in, OutputStream out) throws IOException {
    if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.Q) {
      FileUtils.copy(in, out);
    } else {
      byte[] buffer = new byte[8192];
      for (int read = in.read(buffer); read >= 0; read = in.read(buffer)) {
        out.write(buffer, 0, read);
      }
    }
  }

  private File cacheFile(String directory, String name) throws IOException {
    File dir = new File(new File(activity.getCacheDir(), directory), UUID.randomUUID().toString());
    if (!dir.mkdirs()) {
      throw new IOException("cannot create " + dir);
    }
    // A display name is a name, but a provider could put a separator in it.
    return new File(dir, name.replace('/', '_'));
  }

  // FilePickerUtils.getNameFromUri.
  private String getNameFromUri(Uri uri) {
    String displayName = "";
    String[] projection = {OpenableColumns.DISPLAY_NAME};
    try (Cursor cursor = activity.getContentResolver().query(uri, projection, null, null, null)) {
      if (cursor != null && cursor.moveToFirst()) {
        int columnIdx = cursor.getColumnIndex(projection[0]);
        displayName = columnIdx < 0 ? null : cursor.getString(columnIdx);
      }
    }
    if (displayName == null || displayName.isEmpty()) {
      displayName = uri.getLastPathSegment();
    }
    return displayName == null || displayName.isEmpty() ? "document" : displayName;
  }

  // Tauri's parseFiltersOption: a filter with '/' is a MIME type, anything else an extension.
  // Parallax change: repeats are dropped (an extension and its MIME type often come together).
  static String[] parseFiltersOption(String[] filters) {
    Set<String> mimeTypes = new LinkedHashSet<>();
    for (String ext : filters) {
      if (ext.contains("/")) {
        mimeTypes.add(ext.equals("text/csv") ? "text/comma-separated-values" : ext);
      } else {
        String type = MimeTypeMap.getSingleton().getMimeTypeFromExtension(ext);
        if (type != null) {
          mimeTypes.add(type);
        }
      }
    }
    return mimeTypes.toArray(new String[0]);
  }
}
