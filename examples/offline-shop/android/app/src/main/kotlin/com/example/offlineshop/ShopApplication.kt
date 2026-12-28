package com.example.offlineshop

import android.app.Application
import com.everyrust.background.BackgroundPlugin
import com.everyrust.ui.prepareEveryrust

/**
 * Android can start the app only to send the bills, without the activity. The Rust app then starts
 * when the work runs.
 */
class ShopApplication : Application() {
    override fun onCreate() {
        super.onCreate()
        prepareEveryrust(LIBRARY, PLUGINS)
    }
}

const val LIBRARY = "offline_shop"
val PLUGINS = listOf(BackgroundPlugin())
