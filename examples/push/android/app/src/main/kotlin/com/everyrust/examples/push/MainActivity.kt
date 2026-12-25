package com.everyrust.examples.push

import android.os.Bundle
import androidx.activity.ComponentActivity
import androidx.activity.compose.setContent
import androidx.activity.enableEdgeToEdge
import com.everyrust.push.PushPlugin
import com.everyrust.share.SharePlugin
import com.everyrust.ui.EveryrustApp

class MainActivity : ComponentActivity() {
    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        enableEdgeToEdge()
        setContent {
            EveryrustApp(
                library = "push_example",
                plugins = listOf(SharePlugin(), PushPlugin()),
            )
        }
    }
}
