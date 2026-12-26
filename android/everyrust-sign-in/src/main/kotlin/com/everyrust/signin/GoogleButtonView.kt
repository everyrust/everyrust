package com.everyrust.signin

import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.Image
import androidx.compose.foundation.isSystemInDarkTheme
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.unit.dp
import kotlinx.coroutines.launch

/**
 * Google has no button for Compose. This is the Material 3 one, with the logo, colours and spaces
 * of https://developers.google.com/identity/branding-guidelines, which the app's theme can't
 * change.
 */
@Composable
internal fun GoogleButtonView(button: GoogleButton, send: (Outcome) -> Unit, modifier: Modifier) {
    val context = LocalContext.current
    val scope = rememberCoroutineScope()
    var isOpen by remember { mutableStateOf(false) }
    val isDark = isSystemInDarkTheme()
    OutlinedButton(
        onClick = {
            if (!isOpen) {
                isOpen = true
                scope.launch {
                    try {
                        context.signInWithGoogle(button)?.let(send)
                    } finally {
                        isOpen = false
                    }
                }
            }
        },
        modifier,
        colors =
            ButtonDefaults.outlinedButtonColors(
                containerColor = if (isDark) Color(0xFF131314) else Color.White,
                contentColor = if (isDark) Color(0xFFE3E3E3) else Color(0xFF1F1F1F),
            ),
        border = BorderStroke(1.dp, if (isDark) Color(0xFF8E918F) else Color(0xFF747775)),
        contentPadding = PaddingValues(horizontal = 12.dp),
    ) {
        Image(painterResource(R.drawable.everyrust_google), null, Modifier.size(20.dp))
        Spacer(Modifier.width(10.dp))
        Text(
            stringResource(
                when (button.label) {
                    "sign_up" -> R.string.everyrust_sign_up_with_google
                    "continue" -> R.string.everyrust_continue_with_google
                    else -> R.string.everyrust_sign_in_with_google
                }
            )
        )
    }
}
