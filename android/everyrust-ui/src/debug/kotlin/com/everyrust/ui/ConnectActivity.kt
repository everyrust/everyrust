package com.everyrust.ui

import android.app.ActivityManager
import android.content.Intent
import android.os.Bundle
import android.os.Process
import androidx.activity.ComponentActivity
import androidx.activity.compose.setContent
import androidx.compose.foundation.isSystemInDarkTheme
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.material3.darkColorScheme
import androidx.compose.material3.lightColorScheme

/**
 * Opened by the link of the page that the user scanned. Asks if the app may connect to that
 * computer, and starts the app again.
 */
class ConnectActivity : ComponentActivity() {
    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        val server = intent.data?.let { link ->
            DevServer.read(link.getQueryParameter("at"), link.getQueryParameter("key"))
        }
        if (server == null) {
            finish()
            return
        }
        setContent {
            MaterialTheme(if (isSystemInDarkTheme()) darkColorScheme() else lightColorScheme()) {
                AlertDialog(
                    onDismissRequest = ::finish,
                    title = { Text("Connect to a computer?") },
                    text = {
                        Text(
                            "This debug app will run the code from ${server.host}, which can then " +
                                "use what is saved in the app. Only do this if you scanned your " +
                                "own code."
                        )
                    },
                    confirmButton = {
                        TextButton(onClick = { connect(server) }) { Text("Connect") }
                    },
                    dismissButton = { TextButton(onClick = ::finish) { Text("Cancel") } },
                )
            }
        }
    }

    private fun connect(server: DevServer) {
        DevServer.save(this, server)
        // The app looks for a server when its process starts.
        val processes = getSystemService(ActivityManager::class.java).runningAppProcesses
        processes.orEmpty()
            .filter { it.uid == Process.myUid() && it.processName == packageName }
            .forEach { Process.killProcess(it.pid) }
        packageManager.getLaunchIntentForPackage(packageName)?.let {
            startActivity(it.addFlags(Intent.FLAG_ACTIVITY_CLEAR_TASK))
        }
        finish()
    }
}
