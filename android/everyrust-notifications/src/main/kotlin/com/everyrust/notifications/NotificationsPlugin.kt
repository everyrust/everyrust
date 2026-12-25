package com.everyrust.notifications

import com.everyrust.ui.Plugin
import com.everyrust.ui.PluginRegistry
import kotlinx.serialization.Serializable

/**
 * The Android part of the crate `everyrust_notifications`:
 * `EveryrustApp(plugins = listOf(NotificationsPlugin()))`.
 */
class NotificationsPlugin : Plugin {
    override fun register(registry: PluginRegistry) {
        registry.call("everyrust_notifications.allow") { context, _: AllowNotifications ->
            context.allowNotifications()
        }
        registry.call("everyrust_notifications.remind") { context, reminder: Reminder ->
            check(reminder.moment > System.currentTimeMillis()) {
                "the time of the reminder is over"
            }
            context.allowNotifications()
            Reminders(context).plan(reminder)
        }
        registry.call("everyrust_notifications.cancel") { context, reminder: CancelReminder ->
            Reminders(context).cancel(reminder.id)
        }
    }
}

// The same names as in Rust.

@Serializable private class AllowNotifications

@Serializable private class CancelReminder(val id: String)
