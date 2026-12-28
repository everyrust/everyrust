package com.example.offlineshop

import android.app.Application
import com.everyrust.background.BackgroundPlugin
import com.everyrust.ui.startEveryrust

/** Android can start the app only to send the bills, without the activity. */
class ShopApplication : Application() {
    override fun onCreate() {
        super.onCreate()
        startEveryrust(this, LIBRARY, PLUGINS)
    }
}

const val LIBRARY = "offline_shop"
val PLUGINS = listOf(BackgroundPlugin())
