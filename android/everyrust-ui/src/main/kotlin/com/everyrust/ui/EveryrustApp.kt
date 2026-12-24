package com.everyrust.ui

import android.os.Build
import androidx.compose.foundation.isSystemInDarkTheme
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.material3.ColorScheme
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.material3.darkColorScheme
import androidx.compose.material3.dynamicDarkColorScheme
import androidx.compose.material3.dynamicLightColorScheme
import androidx.compose.material3.lightColorScheme
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.compositeOver
import androidx.compose.ui.layout.onSizeChanged
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalDensity

// Rust has one instance of the app in each process, so the engine is kept for as
// long. It then survives when Android recreates the activity, for example on rotation.
private var engine: Engine? = null

/**
 * The whole UI of a Rust app.
 *
 * @param library the name of the Rust library, without `lib` and `.so`.
 */
@Composable
fun EveryrustApp(library: String) {
    val context = LocalContext.current.applicationContext
    val engine =
        engine ?: Engine(RustTransport(library), NativeEffects(context)).also { engine = it }
    val density = LocalDensity.current
    EveryrustTheme(engine.theme) {
        Surface(
            Modifier.fillMaxSize().onSizeChanged { size ->
                engine.resize(with(density) { size.width.toDp().value.toInt() })
            },
            color = MaterialTheme.colorScheme.background,
        ) {
            val failure = engine.failure
            if (failure != null) {
                Text("The app stopped: $failure")
            } else {
                CompositionLocalProvider(LocalEngine provides engine) {
                    engine.root?.let { NodeView(it) }
                }
            }
        }
    }
}

/**
 * Material 3, with the app's accent color, or else with the user's own colours on Android
 * 12 and later.
 */
@Composable
private fun EveryrustTheme(theme: Theme?, content: @Composable () -> Unit) {
    val dark = isSystemInDarkTheme()
    val context = LocalContext.current
    val accent = theme?.accent
    val colors =
        when {
            accent != null -> accentColors(accent, dark)
            Build.VERSION.SDK_INT >= Build.VERSION_CODES.S ->
                if (dark) dynamicDarkColorScheme(context) else dynamicLightColorScheme(context)
            dark -> darkColorScheme()
            else -> lightColorScheme()
        }
    MaterialTheme(colorScheme = colors) {
        CompositionLocalProvider(LocalTheme provides theme, content = content)
    }
}

private fun accentColors(accent: Accent, dark: Boolean): ColorScheme {
    val base = if (dark) darkColorScheme() else lightColorScheme()
    val text = (if (dark) accent.dark else accent.light).toColor()
    return base.copy(
        // For text and lines. Primary buttons have the exact color.
        primary = text,
        onPrimary = base.surface,
        primaryContainer = accent.fill.toColor(),
        onPrimaryContainer = accent.onFill.toColor(),
        // Behind the icon of the chosen tab.
        secondaryContainer = text.copy(alpha = 0.2f).compositeOver(base.surface),
        onSecondaryContainer = base.onSurface,
        surfaceTint = text,
    )
}

private fun Int.toColor() = Color(0xFF000000 or toLong())
