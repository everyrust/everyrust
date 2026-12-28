package com.everyrust.push

import android.content.Context
import android.util.Log
import com.everyrust.notifications.NotificationsPlugin
import com.everyrust.notifications.allowNotifications
import com.everyrust.notifications.showNotification
import com.everyrust.ui.Plugin
import com.everyrust.ui.PluginRegistry
import com.everyrust.ui.PluginUnavailable
import com.google.android.gms.tasks.Task
import com.google.firebase.FirebaseApp
import com.google.firebase.messaging.FirebaseMessaging
import com.google.firebase.messaging.FirebaseMessagingService
import com.google.firebase.messaging.RemoteMessage
import java.util.concurrent.CopyOnWriteArrayList
import kotlinx.coroutines.CompletableDeferred
import kotlinx.serialization.Serializable

/**
 * The Android part of the crate `everyrust_push`: `EveryrustApp(plugins = listOf(PushPlugin()))`.
 * It has all of [NotificationsPlugin].
 */
class PushPlugin : Plugin {
    override fun register(registry: PluginRegistry) {
        NotificationsPlugin().register(registry)
        registry.call("everyrust_push.start") { context, _: StartPush ->
            val messaging = context.messaging()
            context.allowNotifications()
            Address(service = "firebase", id = Registration.start(messaging))
        }
        registry.call("everyrust_push.stop") { context, _: StopPush ->
            context.messaging().unregister().await()
            Unit
        }
    }
}

private fun Context.messaging(): FirebaseMessaging {
    if (FirebaseApp.getApps(this).isEmpty()) {
        Log.e("Everyrust", "The app has no google-services.json, so it can't get push notifications")
        throw PluginUnavailable()
    }
    return FirebaseMessaging.getInstance()
}

/** Firebase gives the id only to the service. */
private object Registration {
    private val waiting = CopyOnWriteArrayList<CompletableDeferred<String>>()

    suspend fun start(messaging: FirebaseMessaging): String {
        val id = CompletableDeferred<String>()
        waiting += id
        try {
            messaging.register().await()
            return id.await()
        } finally {
            waiting -= id
        }
    }

    fun finish(id: String) = waiting.forEach { it.complete(id) }
}

private suspend fun <T> Task<T>.await(): T {
    val done = CompletableDeferred<T>()
    addOnCompleteListener {
        val error = it.exception
        if (error == null) done.complete(it.result) else done.completeExceptionally(error)
    }
    return done.await()
}

/** Firebase starts it, also when the app is closed. */
internal class PushService : FirebaseMessagingService() {
    override fun onRegistered(installationId: String) = Registration.finish(installationId)

    override fun onMessageReceived(message: RemoteMessage) {
        val data = message.data
        // Firebase shows a message with a `notification` itself, but not while the app is open.
        val title = data["title"] ?: message.notification?.title ?: return
        showNotification(
            id = data["id"] ?: message.messageId ?: title,
            title = title,
            text = data["text"] ?: message.notification?.body.orEmpty(),
            link = data["link"],
            channel = "everyrust_messages",
            channelName = getString(R.string.everyrust_messages),
        )
    }
}

// The same names as in Rust.

@Serializable private class StartPush

@Serializable private class StopPush

@Serializable private class Address(val service: String, val id: String)
