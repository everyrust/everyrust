package com.everyrust.ui

import android.content.Context
import android.util.Log
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import androidx.compose.ui.Modifier
import java.lang.ref.WeakReference
import kotlinx.coroutines.CoroutineDispatcher
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.launch
import kotlinx.serialization.KSerializer
import kotlinx.serialization.serializer

/**
 * The Kotlin part of a library that adds native work or native views. The app gives it to
 * [EveryrustApp].
 */
interface Plugin {
    /** Say what the plugin can do, under the names that its Rust part uses. */
    fun register(registry: PluginRegistry)
}

/** Throw this if the device can't do what the app asks for. */
class PluginUnavailable : Exception()

/** Throw this if the user did not allow it, now or before. */
class PluginDenied : Exception()

/** Draws a view of a plugin. It calls the second parameter when the user does something. */
typealias PluginView<Input, Event> =
    @Composable (input: Input, send: (Event) -> Unit, modifier: Modifier) -> Unit

/** What the plugins of an app can do. */
class PluginRegistry
internal constructor(
    plugins: List<Plugin>,
    private val app: Context?,
    private val dispatcher: CoroutineDispatcher = Dispatchers.Main,
) {
    private val calls = HashMap<String, suspend (Context, String) -> String>()
    private val views =
        HashMap<String, @Composable (String, (String) -> Unit, Modifier) -> Unit>()
    private val scope by lazy { CoroutineScope(SupervisorJob() + dispatcher) }

    /** Android can create another activity at any time, so don't keep the old one alive. */
    internal var activity = WeakReference<Context>(null)

    /** The engine hears of the work in the background here. */
    internal var onBackground: (String) -> Boolean = { false }
    internal var onBackgroundEnded: (String) -> Unit = {}

    init {
        plugins.forEach { it.register(this) }
    }

    /**
     * Does the work of the Rust type with this `NAME` on the main thread, and returns the answer.
     * Return [Unit] for an `Output` of `()` in Rust. The context is the activity, if it is there.
     */
    inline fun <reified Input, reified Output> call(
        name: String,
        noinline run: suspend (Context, Input) -> Output,
    ) = call(name, serializer<Input>(), serializer<Output>(), run)

    /** The same, for a [Plugin] that chooses how its types are written. */
    fun <Input, Output> call(
        name: String,
        input: KSerializer<Input>,
        output: KSerializer<Output>,
        run: suspend (Context, Input) -> Output,
    ) {
        calls[name] = { context, text ->
            val result = run(context, json.decodeFromString(input, text))
            // Kotlin would write an object here, and Rust wants nothing.
            if (result is Unit) "null" else json.encodeToString(output, result)
        }
    }

    /** Draws the Rust type with this `NAME`. */
    inline fun <reified Input, reified Event> view(
        name: String,
        noinline content: PluginView<Input, Event>,
    ) = view(name, serializer<Input>(), serializer<Event>(), content)

    /** The same, for a [Plugin] that chooses how its types are written. */
    fun <Input, Event> view(
        name: String,
        input: KSerializer<Input>,
        event: KSerializer<Event>,
        content: PluginView<Input, Event>,
    ) {
        views[name] = { text, send, modifier ->
            val value = remember(text) { runCatching { json.decodeFromString(input, text) } }
            value
                .onSuccess { content(it, { send(json.encodeToString(event, it)) }, modifier) }
                .onFailure {
                    Log.e(TAG, "$name can't be drawn", it)
                    Text("$name can't be drawn", modifier)
                }
        }
    }

    /**
     * Tells the app that the system gives it time now for its work in the background with this
     * name. The app gets the `background` event of `export_app!`. Gives false if the app can't take
     * it, for example because it has no such event. Call it on the main thread.
     */
    fun background(name: String): Boolean = onBackground(name)

    /**
     * Tells the app that the time for its work in the background with this name is over. The app
     * gets the `background` event of `export_app!` again, so that it can stop the work. Call it on
     * the main thread.
     */
    fun backgroundEnded(name: String) = onBackgroundEnded(name)

    companion object {
        /**
         * Starts the Rust app without its UI if it is not running yet, and gives its plugins. This
         * is for a plugin that the system wakes, such as for work in the background. Gives null if
         * the app did not call [prepareEveryrust]. Call it on the main thread.
         */
        fun start(context: Context): PluginRegistry? = startPrepared(context)?.plugins

        private const val TAG = "Everyrust"
    }

    internal fun run(name: String, input: String, done: (EffectResult) -> Unit) {
        val call = calls[name]
        val context = activity.get() ?: app
        if (call == null || context == null) {
            Log.e(TAG, "No plugin does $name. Add it to EveryrustApp(plugins = ...)")
            scope.launch { done(EffectResult.Failed(FailureReason.Unavailable, "")) }
            return
        }
        scope.launch {
            val result =
                try {
                    EffectResult.Plugin(call(context, input))
                } catch (_: PluginUnavailable) {
                    EffectResult.Failed(FailureReason.Unavailable, "")
                } catch (_: PluginDenied) {
                    EffectResult.Failed(FailureReason.Denied, "")
                } catch (e: Exception) {
                    // The app decides what to do about it, and does not stop.
                    EffectResult.Failed(FailureReason.Io, e.message ?: e.toString())
                }
            done(result)
        }
    }

    @Composable
    internal fun Draw(name: String, input: String, send: (String) -> Unit, modifier: Modifier) {
        val view = views[name]
        if (view == null) {
            Log.e(TAG, "No plugin draws $name. Add it to EveryrustApp(plugins = ...)")
            Text("No plugin draws $name", modifier)
        } else {
            view(input, send, modifier)
        }
    }
}
