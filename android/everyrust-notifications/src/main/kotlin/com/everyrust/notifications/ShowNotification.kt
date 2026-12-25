package com.everyrust.notifications

import android.Manifest
import android.annotation.SuppressLint
import android.app.PendingIntent
import android.content.Context
import android.content.Intent
import android.os.Build
import androidx.activity.result.contract.ActivityResultContracts.RequestPermission
import androidx.core.app.NotificationChannelCompat
import androidx.core.app.NotificationCompat
import androidx.core.app.NotificationManagerCompat
import androidx.core.net.toUri
import com.everyrust.ui.PluginDenied
import com.everyrust.ui.askActivity

/**
 * For the call of a plugin: asks the user if the app may show notifications, if nobody has asked
 * yet. It throws [PluginDenied] if they don't want them.
 */
suspend fun Context.allowNotifications() {
    val manager = NotificationManagerCompat.from(this)
    if (manager.areNotificationsEnabled()) return
    // Before Android 13, they are allowed until the user turns them off in the settings.
    val canAsk = Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU
    if (canAsk) askActivity(RequestPermission(), Manifest.permission.POST_NOTIFICATIONS)
    if (!manager.areNotificationsEnabled()) throw PluginDenied()
}

/**
 * Shows a notification now. One with the same [id] goes away. The user sees [channelName] in the
 * settings of the app, and can turn off each [channel] there.
 *
 * @param link what a tap opens, in the same way as a link of another app.
 */
// Without the permission, Android shows nothing.
@SuppressLint("MissingPermission")
fun Context.showNotification(
    id: String,
    title: String,
    text: String,
    link: String?,
    channel: String,
    channelName: String,
    category: String? = null,
) {
    val manager = NotificationManagerCompat.from(this)
    manager.createNotificationChannel(
        NotificationChannelCompat.Builder(channel, NotificationManagerCompat.IMPORTANCE_HIGH)
            .setName(channelName)
            .build()
    )
    val notification =
        NotificationCompat.Builder(this, channel)
            .setSmallIcon(R.drawable.everyrust_notification)
            .setContentTitle(title)
            .setContentText(text)
            .setStyle(NotificationCompat.BigTextStyle().bigText(text))
            .setCategory(category)
            .setPriority(NotificationCompat.PRIORITY_HIGH)
            .setAutoCancel(true)
            .setContentIntent(tap(link))
            .build()
    manager.notify(id, 0, notification)
}

private fun Context.tap(link: String?): PendingIntent? {
    val start = packageManager.getLaunchIntentForPackage(packageName)
    val intent =
        if (link == null) start
        else
            Intent(Intent.ACTION_VIEW, link.toUri())
                .setComponent(start?.component)
                .addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
    return intent?.let {
        val flags = PendingIntent.FLAG_UPDATE_CURRENT or PendingIntent.FLAG_IMMUTABLE
        PendingIntent.getActivity(this, 0, it, flags)
    }
}
