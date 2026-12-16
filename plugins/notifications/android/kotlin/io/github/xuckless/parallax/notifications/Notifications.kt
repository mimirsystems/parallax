// Ported from Choochmeque/tauri-plugin-notifications android/src/main/java/app/tauri/notification @ c542e20:
// TauriNotificationManager.kt (`buildNotification`, `createActionIntents`, `triggerScheduledNotification`,
// `setExactIfPossible`, `cancel`, `areNotificationsEnabled`, `TimedNotificationPublisher`) and ChannelManager.kt
// (`createChannel`). Copyright (c) 2025 Vladimir Pankratov. MIT, see third_party/tauri-notifications/LICENSE. Dropped:
// Tauri's plugin, `Invoke`, `Logger`, Jackson and its `NotificationSchedule` kinds (`Interval`, repeating `At`), the
// stored notifications' database (a scheduled one's JSON is kept in SharedPreferences instead), attachments, groups, big text and inbox styles, sounds, icon
// colours, the dismiss receiver, the action groups. Changed: platform classes instead of AndroidX; a tap is a link
// (`parallax-notification:<id>`, app_opened.rs) and a button a broadcast, so a button runs with no window; answers go to
// Rust's pointer, as text. Restoring after a restart is `LocalNotificationRestoreReceiver` (a past `at` fires 15 seconds
// after the boot, as it does).

package io.github.xuckless.parallax.notifications

import android.app.Activity
import android.app.AlarmManager
import android.app.Notification
import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.app.RemoteInput
import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import android.net.Uri
import android.os.Build
import io.github.xuckless.parallax.ParallaxStartWithoutWindow
import io.github.xuckless.parallax.permissions.Permissions
import org.json.JSONObject

internal object Notifications {
    private const val POST_NOTIFICATIONS = "android.permission.POST_NOTIFICATIONS"
    internal const val ID = "parallax.id"
    internal const val ACTION = "parallax.action"
    internal const val REPLY_KEY = "parallax.reply"
    internal const val NOTIFICATION = "parallax.notification"

    /** Events from before Rust listened (a button on a cold start), sent by [watch]. */
    private val held = mutableListOf<Pair<String, String>>()
    private var listening = false

    /** `show`, `cancel`, `permission`, `ask_permission` or `set_badge`; `reply` is Rust's pointer, given back once. Main thread only. */
    @JvmStatic
    fun call(context: Context, reply: Long, name: String, argument: String) {
        try {
            when (name) {
                "show" -> show(context, JSONObject(argument)).also { answer(reply, null, "done") }
                "cancel" -> cancel(context, argument).also { answer(reply, null, "done") }
                "permission" -> answer(reply, null, permission(context))
                "ask_permission" -> askPermission(context, reply)
                "set_badge" -> answer(reply, "unsupported", "Android has no badge number to set")
                else -> answer(reply, "failed", "unknown call")
            }
        } catch (e: NotAllowed) {
            answer(reply, "not_allowed", "the person has not allowed notifications")
        } catch (e: Exception) {
            answer(reply, "failed", e.message ?: e.toString())
        }
    }

    /** Sends what was held, and what comes from now on. */
    @JvmStatic
    fun watch(context: Context) {
        listening = true
        held.toList().also { held.clear() }.forEach { (name, json) -> nativeEvent(name, json) }
    }

    /** From a receiver: to Rust now, or when it listens. The app is started with no window to hear it. */
    internal fun tell(context: Context, name: String, json: JSONObject) {
        if (listening) nativeEvent(name, json.toString()) else held.add(name to json.toString())
        ParallaxStartWithoutWindow.start(context)
    }

    private class NotAllowed : Exception()

    private fun manager(context: Context) = context.getSystemService(Context.NOTIFICATION_SERVICE) as NotificationManager

    private fun idOf(id: String) = id.hashCode()

    private fun permission(context: Context): String {
        if (manager(context).areNotificationsEnabled()) return "allowed"
        // Asked and refused, or never asked (Android 13 and later): the permission's own word. Before it, only settings turn them on.
        return if (Build.VERSION.SDK_INT >= 33 && context is Activity) Permissions.check(context, POST_NOTIFICATIONS) else "blocked"
    }

    private fun askPermission(context: Context, reply: Long) {
        if (manager(context).areNotificationsEnabled()) return answer(reply, null, "allowed")
        if (Build.VERSION.SDK_INT < 33 || context !is Activity) return answer(reply, null, "blocked")
        Permissions.ask(context, POST_NOTIFICATIONS) { word -> answer(reply, null, word) }
    }

    /** ChannelManager.createChannel: one channel per id, made once. */
    private fun channel(context: Context, id: String) {
        val channel = NotificationChannel(id, id, NotificationManager.IMPORTANCE_DEFAULT)
        manager(context).createNotificationChannel(channel)
    }

    private fun immutable() = if (Build.VERSION.SDK_INT >= 23) PendingIntent.FLAG_IMMUTABLE else 0

    private fun mutable() = if (Build.VERSION.SDK_INT >= 31) PendingIntent.FLAG_MUTABLE else 0

    private fun show(context: Context, json: JSONObject) {
        if (!manager(context).areNotificationsEnabled()) throw NotAllowed()
        val id = json.getString("id")
        val channel = json.optString("channel", "default")
        channel(context, channel)
        val builder = Notification.Builder(context, channel)
            .setContentTitle(json.optString("title"))
            .setContentText(json.optString("body"))
            .setSmallIcon(context.applicationInfo.icon.takeIf { it != 0 } ?: android.R.drawable.ic_dialog_info)
            .setAutoCancel(true)
        // A tap opens the app with a link that says which notification (app_opened.rs, OPENED_BY_PREFIX).
        val open = context.packageManager.getLaunchIntentForPackage(context.packageName)
            ?.setAction(Intent.ACTION_VIEW)
            ?.setData(Uri.parse("parallax-notification:$id"))
            ?.addFlags(Intent.FLAG_ACTIVITY_SINGLE_TOP or Intent.FLAG_ACTIVITY_CLEAR_TOP)
        if (open != null) builder.setContentIntent(PendingIntent.getActivity(context, idOf(id), open, PendingIntent.FLAG_UPDATE_CURRENT or immutable()))
        val buttons = json.optJSONArray("buttons")
        for (i in 0 until (buttons?.length() ?: 0)) {
            val button = buttons!!.getJSONObject(i)
            val intent = Intent(context, ActionReceiver::class.java).putExtra(ID, id).putExtra(ACTION, button.getString("id"))
            val pending = PendingIntent.getBroadcast(context, idOf(id) + button.getString("id").hashCode(), intent, PendingIntent.FLAG_UPDATE_CURRENT or immutable())
            builder.addAction(Notification.Action.Builder(null, button.getString("title"), pending).build())
        }
        if (!json.isNull("reply")) {
            val label = json.getString("reply")
            val intent = Intent(context, ActionReceiver::class.java).putExtra(ID, id)
            // Android fills the typed text in: the intent must be mutable.
            val pending = PendingIntent.getBroadcast(context, idOf(id), intent, PendingIntent.FLAG_UPDATE_CURRENT or mutable())
            val input = RemoteInput.Builder(REPLY_KEY).setLabel(label).build()
            builder.addAction(Notification.Action.Builder(null, label, pending).addRemoteInput(input).build())
        }
        val built = builder.build()
        val at = if (json.isNull("at")) null else json.getLong("at")
        val every = if (json.isNull("every")) null else json.getLong("every")
        if (at == null && every == null) return manager(context).notify(idOf(id), built)
        schedule(context, id, built, at, every)
        scheduled(context).edit().putString(id, json.toString()).apply()
    }

    private fun scheduled(context: Context) = context.getSharedPreferences("parallax_scheduled_notifications", Context.MODE_PRIVATE)

    /** A one-time notification posted: it needs no restore. */
    internal fun posted(context: Context, id: String) {
        val kept = scheduled(context).getString(id, null) ?: return
        if (JSONObject(kept).isNull("every")) scheduled(context).edit().remove(id).apply()
    }

    /** LocalNotificationRestoreReceiver: after a restart the alarms are gone, so every kept notification is scheduled again. */
    internal fun restore(context: Context) {
        val now = System.currentTimeMillis()
        for (kept in scheduled(context).all.values) {
            val json = JSONObject(kept as? String ?: continue)
            // Missed while the device was off: shown shortly after it starts.
            if (!json.isNull("at") && json.getLong("at") < now) json.put("at", now + 15_000)
            try {
                show(context, json)
            } catch (e: Exception) {
                // Notifications no longer allowed: nothing to restore.
            }
        }
    }

    /** triggerScheduledNotification: an alarm that has the notification posted, once or on and on. */
    private fun schedule(context: Context, id: String, built: Notification, at: Long?, every: Long?) {
        val alarms = context.getSystemService(Context.ALARM_SERVICE) as AlarmManager
        val intent = Intent(context, PublisherReceiver::class.java).putExtra(ID, id).putExtra(NOTIFICATION, built)
        val pending = PendingIntent.getBroadcast(context, idOf(id), intent, PendingIntent.FLAG_CANCEL_CURRENT or immutable())
        if (every != null) return alarms.setRepeating(AlarmManager.RTC, System.currentTimeMillis() + every, every, pending)
        val time = at ?: return
        // setExactIfPossible: exact only where the person allowed it (Android 12 and later).
        if (Build.VERSION.SDK_INT >= 31 && !alarms.canScheduleExactAlarms()) alarms.set(AlarmManager.RTC, time, pending)
        else alarms.setExact(AlarmManager.RTC, time, pending)
    }

    private fun cancel(context: Context, id: String) {
        manager(context).cancel(idOf(id))
        val alarms = context.getSystemService(Context.ALARM_SERVICE) as AlarmManager
        scheduled(context).edit().remove(id).apply()
        val intent = Intent(context, PublisherReceiver::class.java)
        PendingIntent.getBroadcast(context, idOf(id), intent, PendingIntent.FLAG_NO_CREATE or immutable())?.let(alarms::cancel)
    }

    private fun answer(reply: Long, errorName: String?, text: String?) = nativeAnswer(reply, errorName, text)

    @JvmStatic private external fun nativeAnswer(reply: Long, errorName: String?, text: String?)

    @JvmStatic private external fun nativeEvent(name: String, json: String)
}

/** TimedNotificationPublisher: the alarm went off, so show the notification. */
class PublisherReceiver : BroadcastReceiver() {
    @Suppress("DEPRECATION")
    override fun onReceive(context: Context, intent: Intent) {
        val notification = if (Build.VERSION.SDK_INT >= 33) intent.getParcelableExtra(Notifications.NOTIFICATION, Notification::class.java)
        else intent.getParcelableExtra<Notification>(Notifications.NOTIFICATION)
        val id = intent.getStringExtra(Notifications.ID) ?: return
        notification?.`when` = System.currentTimeMillis()
        if (notification != null) (context.getSystemService(Context.NOTIFICATION_SERVICE) as NotificationManager).notify(id.hashCode(), notification)
        Notifications.posted(context, id)
    }
}

/** The device started again: scheduled notifications are scheduled again. */
class LocalNotificationRestoreReceiver : BroadcastReceiver() {
    override fun onReceive(context: Context, intent: Intent) {
        // Storage is locked until the person unlocks the device after a restart.
        if (Build.VERSION.SDK_INT >= 24 && context.getSystemService(android.os.UserManager::class.java)?.isUserUnlocked != true) return
        Notifications.restore(context)
    }
}

/** A button or a reply: told to Rust, which runs the action. The notification goes away, as a tap's does. */
class ActionReceiver : BroadcastReceiver() {
    override fun onReceive(context: Context, intent: Intent) {
        val id = intent.getStringExtra(Notifications.ID) ?: return
        (context.getSystemService(Context.NOTIFICATION_SERVICE) as NotificationManager).cancel(id.hashCode())
        val typed = RemoteInput.getResultsFromIntent(intent)?.getCharSequence(Notifications.REPLY_KEY)
        val event = JSONObject().put("id", id)
        if (typed != null) Notifications.tell(context, "reply", event.put("text", typed.toString()))
        else Notifications.tell(context, "action", event.put("action", intent.getStringExtra(Notifications.ACTION) ?: ""))
    }
}
