package com.everyrust.ui

import android.app.Activity
import android.content.Context
import android.content.ContextWrapper
import android.content.Intent
import android.content.pm.ApplicationInfo
import android.net.ConnectivityManager
import android.net.Network
import android.os.Build
import android.os.Handler
import android.os.Looper
import androidx.activity.ComponentActivity
import androidx.compose.foundation.isSystemInDarkTheme
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.material3.ColorScheme
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.SnackbarDuration
import androidx.compose.material3.SnackbarHostState
import androidx.compose.material3.SnackbarResult
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.material3.darkColorScheme
import androidx.compose.material3.dynamicDarkColorScheme
import androidx.compose.material3.dynamicLightColorScheme
import androidx.compose.material3.lightColorScheme
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.SideEffect
import androidx.compose.runtime.remember
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.compositeOver
import androidx.compose.ui.graphics.lerp
import androidx.compose.ui.layout.onSizeChanged
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.platform.LocalView
import androidx.core.util.Consumer
import androidx.lifecycle.compose.LifecycleStartEffect
import java.lang.ref.WeakReference

// Rust has one instance of the app in each process, so the engine is kept for as
// long. It then survives when Android recreates the activity, for example on rotation.
private var engine: Engine? = null

/**
 * The whole UI of a Rust app.
 *
 * @param library the name of the Rust library, without `lib` and `.so`.
 * @param plugins the Kotlin parts of the plugins that the Rust code uses.
 */
@Composable
fun EveryrustApp(library: String, plugins: List<Plugin> = emptyList()) {
    val screen = LocalContext.current
    val engine = startEngine(screen, library, plugins)
    SideEffect { engine.plugins.activity = WeakReference(screen) }
    val density = LocalDensity.current
    FastestScreen()
    PhaseEffect(engine)
    OnlineEffect(engine)
    LinkEffect(engine)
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
                val messages = remember { SnackbarHostState() }
                MessageEffect(engine, messages)
                CompositionLocalProvider(
                    LocalEngine provides engine,
                    LocalMessages provides messages,
                ) {
                    engine.root?.let { NodeView(it) }
                }
            }
        }
    }
}

/** The Rust app of [prepareEveryrust]. */
private var prepared: Pair<String, List<Plugin>>? = null

/**
 * Lets a plugin start the Rust app without its UI, such as for work in the background. Call it in
 * `Application.onCreate`, with the same parameters as [EveryrustApp].
 *
 * Nothing starts yet. The Rust app starts when its UI opens, or when the system gives a plugin
 * time without the activity. Both use the same app, whichever comes first.
 */
fun prepareEveryrust(library: String, plugins: List<Plugin> = emptyList()) {
    prepared = library to plugins
}

internal fun startPrepared(context: Context): Engine? {
    engine?.let { return it }
    val (library, plugins) = prepared ?: return null
    // Nobody sees it. When the activity starts, PhaseEffect says that the app is on screen.
    return startEngine(context, library, plugins).also { it.changePhase(foreground = false) }
}

private fun startEngine(context: Context, library: String, plugins: List<Plugin>): Engine {
    val app = context.applicationContext
    return engine
        ?: Engine(transport(app, library), PluginRegistry(plugins, app), NativeEffects(app)).also {
            engine = it
        }
}

/** The Rust code in the app, or in a debug build that of `everyrust dev`, if it is there. */
private fun transport(context: Context, library: String): Transport {
    val isDebug = context.applicationInfo.flags and ApplicationInfo.FLAG_DEBUGGABLE != 0
    val dev = if (isDebug) DevTransport.connect(context, library) { RustTransport(library) } else null
    return dev ?: RustTransport(library)
}

/**
 * Asks for the fastest rate of the screen, such as 120 Hz. Some phones draw an app at 60 Hz
 * until it asks. The user's own limit, such as a battery saver, still comes first.
 */
@Composable
private fun FastestScreen() {
    val view = LocalView.current
    LaunchedEffect(view) {
        val window = view.context.activity()?.window ?: return@LaunchedEffect
        val display = view.display ?: return@LaunchedEffect
        val wanted = window.attributes
        // The app can choose one itself.
        if (wanted.preferredDisplayModeId != 0) return@LaunchedEffect
        val now = display.mode
        val fastest =
            display.supportedModes
                .filter {
                    it.physicalWidth == now.physicalWidth && it.physicalHeight == now.physicalHeight
                }
                .maxByOrNull { it.refreshRate } ?: return@LaunchedEffect
        wanted.preferredDisplayModeId = fastest.modeId
        window.attributes = wanted
    }
}

internal tailrec fun Context.activity(): Activity? =
    when (this) {
        is Activity -> this
        is ContextWrapper -> baseContext.activity()
        else -> null
    }

/** Tells the app when the user leaves it, and when they come back. */
@Composable
private fun PhaseEffect(engine: Engine) {
    val activity = LocalContext.current.activity()
    LifecycleStartEffect(engine) {
        engine.changePhase(foreground = true)
        onStopOrDispose {
            // Android only creates the activity again, for example on rotation.
            if (activity?.isChangingConfigurations != true) engine.changePhase(foreground = false)
        }
    }
}

/** Tells the app when the device loses its network, and when it has one again. */
@Composable
private fun OnlineEffect(engine: Engine) {
    val context = LocalContext.current.applicationContext
    DisposableEffect(engine) {
        val manager = context.getSystemService(ConnectivityManager::class.java)
        val callback =
            object : ConnectivityManager.NetworkCallback() {
                override fun onAvailable(network: Network) = engine.changeOnline(true)

                override fun onLost(network: Network) = engine.changeOnline(false)
            }
        // Android calls it now if there is a network, but not if there is none.
        if (manager.activeNetwork == null) engine.changeOnline(false)
        manager.registerDefaultNetworkCallback(callback, Handler(Looper.getMainLooper()))
        onDispose { manager.unregisterNetworkCallback(callback) }
    }
}

/** Tells the app about the link that started its activity, and about later ones. */
@Composable
private fun LinkEffect(engine: Engine) {
    val activity = LocalContext.current.activity() as? ComponentActivity ?: return
    DisposableEffect(activity, engine) {
        fun open(intent: Intent) {
            val url = intent.dataString
            if (intent.action != Intent.ACTION_VIEW || url == null) return
            // So that it is not opened again. `LatestIntent` has the rest of this.
            intent.data = null
            // The user came back with the list of recent apps, and not with the link.
            val isOld = intent.flags and Intent.FLAG_ACTIVITY_LAUNCHED_FROM_HISTORY != 0
            if (!isOld) engine.open(url)
        }
        val listener = Consumer<Intent>(::open)
        activity.addOnNewIntentListener(listener)
        activity.intent?.let(::open)
        onDispose { activity.removeOnNewIntentListener(listener) }
    }
}

/** Shows the short message of the app in the snackbar of its screen. */
@Composable
private fun MessageEffect(engine: Engine, messages: SnackbarHostState) {
    val message = engine.message
    LaunchedEffect(message) {
        if (message == null) return@LaunchedEffect
        // Material makes it longer for users who need more time.
        val duration =
            if (message.action == null) SnackbarDuration.Short else SnackbarDuration.Long
        val result = messages.showSnackbar(message.text, message.action, duration = duration)
        engine.close(message, pressed = result == SnackbarResult.ActionPerformed)
    }
}

/**
 * Material 3, with the app's accent color, or else with the user's own colours on Android
 * 12 and later.
 */
@Composable
internal fun EveryrustTheme(
    theme: Theme?,
    dark: Boolean = isSystemInDarkTheme(),
    content: @Composable () -> Unit,
) {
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
        // The button of a snackbar, which is dark in light mode and light in dark mode. It is
        // closer to the middle than any screen, so the text needs more contrast.
        inversePrimary =
            if (dark) lerp(accent.light.toColor(), Color.Black, 0.3f)
            else lerp(accent.dark.toColor(), Color.White, 0.3f),
    )
}

private fun Int.toColor() = Color(0xFF000000 or toLong())
