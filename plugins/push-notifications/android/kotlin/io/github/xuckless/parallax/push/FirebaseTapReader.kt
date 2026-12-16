// Written for Parallax. Firebase draws a notification message itself while the app is closed; its tap starts the launcher
// Activity with the message's data as the intent's extras (and `google.message_id`). Reads those, as the Tauri plugin's
// foreground click listener reads a tap.

package io.github.xuckless.parallax.push

import android.content.Context
import android.content.Intent
import io.github.xuckless.parallax.AppOpenedLink
import io.github.xuckless.parallax.IntentReader
import org.json.JSONObject

/** A tap on a notification Firebase drew: `AppOpened { by: Notification }`, page the message's `link` (else its id), payload its data as JSON. */
class FirebaseTapReader : IntentReader {
    override fun read(context: Context, intent: Intent): String? {
        val extras = intent.extras ?: return null
        val id = extras.getString("google.message_id") ?: return null
        val data = JSONObject()
        for (key in extras.keySet()) {
            // Firebase's own bookkeeping is not the message's data.
            if (key.startsWith("google.") || key.startsWith("gcm.") || key == "from" || key == "collapse_key") continue
            extras.get(key)?.let { data.put(key, it.toString()) }
        }
        return AppOpenedLink.of("notification", extras.getString("link") ?: id, data.toString())
    }
}
