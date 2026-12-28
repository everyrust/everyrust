package com.everyrust.examples.teashop

import android.os.Bundle
import androidx.activity.ComponentActivity
import androidx.activity.compose.setContent
import androidx.activity.enableEdgeToEdge
import com.everyrust.device.DevicePlugin
import com.everyrust.files.FilesPlugin
import com.everyrust.maps.MapsPlugin
import com.everyrust.notifications.NotificationsPlugin
import com.everyrust.photos.PhotosPlugin
import com.everyrust.scan.ScanPlugin
import com.everyrust.share.SharePlugin
import com.everyrust.sound.SoundPlugin
import com.everyrust.ui.EveryrustApp
import com.everyrust.unlock.UnlockPlugin

class MainActivity : ComponentActivity() {
    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        enableEdgeToEdge()
        setContent {
            EveryrustApp(
                library = "tea_shop",
                plugins =
                    listOf(
                        SharePlugin(),
                        PhotosPlugin(),
                        DevicePlugin(),
                        FilesPlugin(),
                        NotificationsPlugin(),
                        UnlockPlugin(),
                        MapsPlugin(),
                        ScanPlugin(),
                        SoundPlugin(),
                    ),
            )
        }
    }
}
