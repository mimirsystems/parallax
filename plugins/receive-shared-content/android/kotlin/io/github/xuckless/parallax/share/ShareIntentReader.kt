// Ported from expo/expo packages/expo-sharing/android/src/main/java/expo/modules/sharing (dataParsers/ResolvingShareIntentDataParser.kt:
// `parse`, `handleSendAction`, `handleSendMultipleAction`, `extractTextPayload`, `resolveUri`, `getFileName`, `getFileSize`;
// ShareIntoFileStore.kt, `safeShareFileName`, `getParcelableExtraCompat`) @ e9871f1 (expo-sharing@58.0.24). Copyright (c) 2015-present
// 650 Industries, Inc. (aka Expo). MIT, see third_party/expo/LICENSE. Dropped: the config plugin and its React Native module, the
// network request that read a shared web link's headers (it would run on the app's main thread: a link is a `url` item), the
// `ContentType` and `ShareType` records. Changed: the result is JSON for `AppOpened`'s payload, made by an `IntentReader`.

package io.github.xuckless.parallax.share

import android.content.ContentResolver
import android.content.Intent
import android.content.Context
import android.net.Uri
import android.provider.OpenableColumns
import java.io.FileOutputStream
import android.os.Build
import android.os.Parcelable
import io.github.xuckless.parallax.AppOpenedLink
import io.github.xuckless.parallax.IntentReader
import java.io.File
import java.util.UUID
import org.json.JSONArray
import org.json.JSONObject

/** A shared item, as the Rust side's `SharedItem` reads it. */
class SharedItem(val kind: String, val value: String, val mimeType: String) {
  var name: String? = null
  var size: Long? = null

  fun json(): JSONObject =
    JSONObject().put("kind", kind).put("value", value).put("mime_type", mimeType).also { json ->
      name?.let { json.put("name", it) }
      size?.let { json.put("size", it) }
    }
}

/** A share (`ACTION_SEND`, `ACTION_SEND_MULTIPLE`): `AppOpened { by: SharedContent }`, its payload a JSON array of items, files copied into the app's cache. */
class ShareIntentReader : IntentReader {
  override fun read(context: Context, intent: Intent): String? {
    val items = try { ResolvingShareIntentDataParser.parse(context, intent) } catch (e: Exception) { return null }
    if (items.isEmpty()) return null
    return AppOpenedLink.of("shared_content", null, JSONArray(items.map { it.json() }).toString())
  }
}

class ResolvingShareIntentDataParser {
  companion object {
    fun parse(context: Context, intent: Intent): List<SharedItem> {
      val type = intent.type ?: return emptyList()
      ShareIntoFileStore(context.cacheDir).removeStaleFiles()

      return when (intent.action) {
        Intent.ACTION_SEND -> handleSendAction(context, intent, type)
        Intent.ACTION_SEND_MULTIPLE -> handleSendMultipleAction(context, intent, type)
        else -> emptyList()
      }
    }

    private fun handleSendAction(context: Context, intent: Intent, type: String): List<SharedItem> {
      return if (type == "text/plain") {
        extractTextPayload(intent)
      } else {
        val uri = intent.getParcelableExtraCompat<Uri>(Intent.EXTRA_STREAM)
        listOfNotNull(uri?.let { resolveUri(context, it, type) })
      }
    }

    private fun handleSendMultipleAction(context: Context, intent: Intent, type: String): List<SharedItem> {
      val uris = intent.getParcelableArrayListExtraCompat<Uri>(Intent.EXTRA_STREAM)
      return uris?.map { resolveUri(context, it, type) } ?: emptyList()
    }

    private fun extractTextPayload(intent: Intent): List<SharedItem> {
      val text = intent.getStringExtra(Intent.EXTRA_TEXT) ?: return emptyList()

      // A web link is a `url` item; its headers are not fetched (that would be a request on the main thread).
      val kind = if (android.util.Patterns.WEB_URL.matcher(text).matches()) "url" else "text"
      return listOf(SharedItem(kind, text, "text/plain"))
    }

    private fun resolveUri(context: Context, uri: Uri, mimeType: String): SharedItem {
      val contentResolver = context.contentResolver
      val fileName = safeShareFileName(getFileName(contentResolver, uri).orEmpty(), "unknown")
      val fileSize = getFileSize(contentResolver, uri)
      val specificMimeType = contentResolver.getType(uri) ?: mimeType
      val kind = kindOf(specificMimeType)

      // Copy to cache dir to ensure access
      val file = ShareIntoFileStore(context.cacheDir).newDestination(fileName)
      try {
        contentResolver.openInputStream(uri)?.use { input ->
          java.io.FileOutputStream(file).use { output ->
            input.copyTo(output)
          }
        }
      } catch (e: Exception) {
        e.printStackTrace()
        file.parentFile?.deleteRecursively()
      }

      // `value` is the copy's path: the app owns it, and the sender's URI may stop working.
      return SharedItem(kind, file.absolutePath, specificMimeType).apply {
        name = fileName
        size = fileSize
      }
    }

    private fun kindOf(mimeType: String) = when {
      mimeType.startsWith("image/") -> "image"
      mimeType.startsWith("video/") -> "video"
      mimeType.startsWith("audio/") -> "audio"
      else -> "file"
    }

    private fun getFileName(resolver: ContentResolver, uri: Uri): String? {
      val cursor = resolver.query(uri, null, null, null, null)
      val name = cursor?.use { cursor ->
        val nameIndex = cursor
          .takeIf { it.moveToFirst() }
          ?.getColumnIndex(OpenableColumns.DISPLAY_NAME)

        if (nameIndex != null && nameIndex != -1) {
          cursor.getString(nameIndex)
        } else {
          null
        }
      }

      return name ?: uri.lastPathSegment
    }

    private fun getFileSize(resolver: ContentResolver, uri: Uri): Long? {
      val cursor = resolver.query(uri, null, null, null, null)
        ?: return null

      return cursor.use { cursor ->
        val sizeIndex = cursor
          .takeIf { it.moveToFirst() }
          ?.getColumnIndex(OpenableColumns.SIZE)

        if (sizeIndex != null && sizeIndex != -1) {
          cursor.getLong(sizeIndex)
        } else {
          null
        }
      }
    }
  }
}

// ShareIntoFileStore.kt, `safeShareFileName` and `getParcelableExtraCompat` (ShareIntoUtils.kt).
private fun safeShareFileName(name: String = "", fallback: String): String {
  val safeName = name.replace('/', '_').replace('\\', '_').replace('\u0000', '_')
  return if (safeName.isEmpty() || safeName == "." || safeName == "..") fallback else safeName
}

private class ShareIntoFileStore(cacheDir: File) {
  val root = File(cacheDir, "parallax-shared-content")

  fun newDestination(fileName: String): File {
    val directory = File(root, UUID.randomUUID().toString())
    directory.mkdirs()
    return File(directory, fileName)
  }

  fun removeStaleFiles() {
    val threshold = System.currentTimeMillis() - 24 * 60 * 60 * 1000L
    root.listFiles()?.forEach { directory -> if (directory.lastModified() < threshold) directory.deleteRecursively() }
  }
}

private inline fun <reified T : Parcelable> Intent.getParcelableExtraCompat(name: String): T? =
  if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU) getParcelableExtra(name, T::class.java)
  else @Suppress("DEPRECATION") getParcelableExtra<T>(name)

private inline fun <reified T : Parcelable> Intent.getParcelableArrayListExtraCompat(name: String): ArrayList<T>? =
  if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU) getParcelableArrayListExtra(name, T::class.java)
  else @Suppress("DEPRECATION") getParcelableArrayListExtra<T>(name)
