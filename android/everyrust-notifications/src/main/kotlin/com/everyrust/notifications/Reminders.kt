package com.everyrust.notifications

import android.app.AlarmManager
import android.app.PendingIntent
import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import android.net.Uri
import androidx.core.app.NotificationCompat
import androidx.core.app.NotificationManagerCompat
import androidx.core.content.edit
import java.time.LocalDate
import java.time.LocalTime
import java.time.ZoneId
import kotlinx.serialization.Serializable
import kotlinx.serialization.json.Json

/** The same names as in Rust. */
@Serializable
internal class Reminder(
    val id: String,
    /** Such as `2026-12-28`. */
    val day: String,
    /** Such as `09:00`. */
    val time: String,
    val title: String,
    val text: String,
    val link: String? = null,
) {
    /** In milliseconds since 1970, where the user is now. */
    val moment: Long
        get() =
            LocalDate.parse(day)
                .atTime(LocalTime.parse(time))
                .atZone(ZoneId.systemDefault())
                .toInstant()
                .toEpochMilli()
}

private const val CHANNEL = "everyrust_reminders"
private const val SHOW = "com.everyrust.notifications.SHOW"

/** What is planned. Android keeps an alarm only until the phone is off, so this keeps it too. */
internal class Reminders(context: Context) {
    private val context = context.applicationContext
    private val saved = context.getSharedPreferences("everyrust_notifications", Context.MODE_PRIVATE)
    private val alarms = context.getSystemService(AlarmManager::class.java)
    private val shown = NotificationManagerCompat.from(context)

    fun plan(reminder: Reminder) {
        saved.edit { putString(reminder.id, Json.encodeToString(reminder)) }
        // It can be late, but an exact one needs a permission that is for clocks and calendars.
        alarms.setAndAllowWhileIdle(
            AlarmManager.RTC_WAKEUP,
            reminder.moment,
            alarm(reminder.id),
        )
    }

    /** Those whose time came while the phone was off are shown soon after. */
    fun planAll() = saved.all.keys.mapNotNull(::read).forEach(::plan)

    fun cancel(id: String) {
        saved.edit { remove(id) }
        alarms.cancel(alarm(id))
        shown.cancel(id, 0)
    }

    fun show(id: String) {
        val reminder = read(id) ?: return
        saved.edit { remove(id) }
        context.showNotification(
            id,
            reminder.title,
            reminder.text,
            reminder.link,
            CHANNEL,
            context.getString(R.string.everyrust_reminders),
            NotificationCompat.CATEGORY_REMINDER,
        )
    }

    private fun read(id: String): Reminder? =
        saved.getString(id, null)?.let { Json.decodeFromString(it) }

    private fun alarm(id: String): PendingIntent {
        val intent =
            Intent(context, ReminderReceiver::class.java)
                .setAction(SHOW)
                .setData(Uri.fromParts("reminder", id, null))
        return PendingIntent.getBroadcast(
            context,
            0,
            intent,
            PendingIntent.FLAG_UPDATE_CURRENT or PendingIntent.FLAG_IMMUTABLE,
        )
    }
}

/** Android calls it when it is time, and when the plan has to be made again. */
internal class ReminderReceiver : BroadcastReceiver() {
    override fun onReceive(context: Context, intent: Intent) {
        val reminders = Reminders(context)
        if (intent.action == SHOW) {
            intent.data?.schemeSpecificPart?.let(reminders::show)
        } else {
            reminders.planAll()
        }
    }
}
