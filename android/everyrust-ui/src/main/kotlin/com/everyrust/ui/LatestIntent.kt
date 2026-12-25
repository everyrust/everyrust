package com.everyrust.ui

import android.app.Activity
import android.app.Application
import android.content.Context
import android.content.Intent
import android.os.Bundle
import androidx.activity.ComponentActivity
import androidx.startup.Initializer

/**
 * Keeps `activity.intent` the newest one.
 *
 * If Android ended the process of the app, a link creates the activity again with its old intent,
 * and gives it the new one before there is any UI that could listen. So this starts with the app.
 */
internal class LatestIntent : Initializer<Unit> {
    override fun create(context: Context) {
        val app = context.applicationContext as Application
        app.registerActivityLifecycleCallbacks(
            object : OnActivityCreated {
                override fun onActivityCreated(activity: Activity, state: Bundle?) {
                    if (activity !is ComponentActivity) return
                    // The user was here before, so the link of this intent was opened then.
                    val intent = activity.intent
                    if (state != null && intent?.action == Intent.ACTION_VIEW) intent.data = null
                    activity.addOnNewIntentListener { activity.intent = it }
                }
            }
        )
    }

    override fun dependencies(): List<Class<out Initializer<*>>> = emptyList()
}
