package com.everyrust.notifications

import android.Manifest
import android.content.Context
import android.os.Build
import androidx.activity.result.contract.ActivityResultContracts.RequestPermission
import androidx.core.app.NotificationManagerCompat
import com.everyrust.ui.Plugin
import com.everyrust.ui.PluginDenied
import com.everyrust.ui.PluginRegistry
import com.everyrust.ui.askActivity
import kotlinx.serialization.Serializable

/**
 * The Android part of the crate `everyrust_notifications`:
 * `EveryrustApp(plugins = listOf(NotificationsPlugin()))`.
 */
class NotificationsPlugin : Plugin {
    override fun register(registry: PluginRegistry) {
        registry.call("everyrust_notifications.allow") { context, _: AllowNotifications ->
            context.allow()
        }
        registry.call("everyrust_notifications.remind") { context, reminder: Reminder ->
            check(reminder.moment > System.currentTimeMillis()) {
                "the time of the reminder is over"
            }
            context.allow()
            Reminders(context).plan(reminder)
        }
        registry.call("everyrust_notifications.cancel") { context, reminder: CancelReminder ->
            Reminders(context).cancel(reminder.id)
        }
    }
}

private suspend fun Context.allow() {
    val manager = NotificationManagerCompat.from(this)
    if (manager.areNotificationsEnabled()) return
    // Before Android 13, they are allowed until the user turns them off in the settings.
    val canAsk = Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU
    if (canAsk) askActivity(RequestPermission(), Manifest.permission.POST_NOTIFICATIONS)
    if (!manager.areNotificationsEnabled()) throw PluginDenied()
}

// The same names as in Rust.

@Serializable private class AllowNotifications

@Serializable private class CancelReminder(val id: String)
