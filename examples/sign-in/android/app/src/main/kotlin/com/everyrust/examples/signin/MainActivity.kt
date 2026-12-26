package com.everyrust.examples.signin

import android.os.Bundle
import androidx.activity.ComponentActivity
import androidx.activity.compose.setContent
import androidx.activity.enableEdgeToEdge
import com.everyrust.signin.SignInPlugin
import com.everyrust.ui.EveryrustApp

class MainActivity : ComponentActivity() {
    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        enableEdgeToEdge()
        setContent {
            EveryrustApp(
                library = "sign_in_example",
                plugins = listOf(SignInPlugin()),
            )
        }
    }
}
